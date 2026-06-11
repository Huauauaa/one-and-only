use std::collections::HashMap;
use std::env;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const DEFAULT_BIND_ADDR: &str = "127.0.0.1:8080";

#[derive(Debug, Clone, PartialEq, Eq)]
struct GitCodeStats {
    author: String,
    start_date: String,
    end_date: String,
    repository: String,
    commits: u64,
    files_changed: u64,
    insertions: u64,
    deletions: u64,
}

fn main() {
    let bind_addr = env::var("TOOLBOX_BIND_ADDR").unwrap_or_else(|_| DEFAULT_BIND_ADDR.to_string());
    let listener = TcpListener::bind(&bind_addr).unwrap_or_else(|error| {
        panic!("failed to bind {bind_addr}: {error}");
    });

    println!("toolbox backend listening on http://{bind_addr}");

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => handle_connection(stream),
            Err(error) => eprintln!("failed to accept connection: {error}"),
        }
    }
}

fn handle_connection(mut stream: TcpStream) {
    let mut buffer = [0; 8192];
    let bytes_read = match stream.read(&mut buffer) {
        Ok(bytes_read) => bytes_read,
        Err(error) => {
            eprintln!("failed to read request: {error}");
            return;
        }
    };

    let request = String::from_utf8_lossy(&buffer[..bytes_read]);
    let response = route_request(&request);

    if let Err(error) = stream.write_all(response.as_bytes()) {
        eprintln!("failed to write response: {error}");
    }
}

fn route_request(request: &str) -> String {
    let Some(request_line) = request.lines().next() else {
        return json_response(400, r#"{"error":"empty request"}"#);
    };

    let mut request_parts = request_line.split_whitespace();
    let method = request_parts.next().unwrap_or_default();
    let target = request_parts.next().unwrap_or_default();

    if method == "OPTIONS" {
        return empty_response(204);
    }

    if method != "GET" {
        return json_response(405, r#"{"error":"method not allowed"}"#);
    }

    let (path, query) = split_target(target);
    match path {
        "/" => json_response(
            200,
            r#"{"name":"toolbox-backend","routes":["/api/defaults","/api/git-code-stats"]}"#,
        ),
        "/api/defaults" => defaults_response(),
        "/api/git-code-stats" => git_code_stats_response(query),
        _ => json_response(404, r#"{"error":"not found"}"#),
    }
}

fn defaults_response() -> String {
    let today = today_utc();
    let start_date = format!("{:04}-01-01", today.year);
    let end_date = format!("{:04}-{:02}-{:02}", today.year, today.month, today.day);
    let author = default_git_author().unwrap_or_default();

    json_response(
        200,
        &format!(
            "{{\"author\":\"{}\",\"startDate\":\"{}\",\"endDate\":\"{}\"}}",
            escape_json(&author),
            start_date,
            end_date
        ),
    )
}

fn git_code_stats_response(query: Option<&str>) -> String {
    let params = parse_query(query.unwrap_or_default());
    let today = today_utc();
    let fallback_start = format!("{:04}-01-01", today.year);
    let fallback_end = format!("{:04}-{:02}-{:02}", today.year, today.month, today.day);
    let author = params
        .get("author")
        .filter(|value| !value.trim().is_empty())
        .cloned()
        .or_else(default_git_author)
        .unwrap_or_default();
    let start_date = params
        .get("start")
        .filter(|value| !value.trim().is_empty())
        .cloned()
        .unwrap_or(fallback_start);
    let end_date = params
        .get("end")
        .filter(|value| !value.trim().is_empty())
        .cloned()
        .unwrap_or(fallback_end);
    let repository = params
        .get("repo")
        .filter(|value| !value.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| ".".to_string());

    if author.trim().is_empty() {
        return json_response(
            400,
            r#"{"error":"author is required when git config user.name is empty"}"#,
        );
    }

    if !is_valid_iso_date(&start_date) || !is_valid_iso_date(&end_date) {
        return json_response(400, r#"{"error":"dates must use YYYY-MM-DD format"}"#);
    }

    match collect_git_code_stats(&repository, &author, &start_date, &end_date) {
        Ok(stats) => json_response(200, &stats_to_json(&stats)),
        Err(error) => json_response(400, &format!("{{\"error\":\"{}\"}}", escape_json(&error))),
    }
}

fn collect_git_code_stats(
    repository: &str,
    author: &str,
    start_date: &str,
    end_date: &str,
) -> Result<GitCodeStats, String> {
    if !Path::new(repository).exists() {
        return Err(format!("repository path does not exist: {repository}"));
    }

    let repo_root = git_output(repository, &["rev-parse", "--show-toplevel"])?;
    let since = format!("{start_date} 00:00:00");
    let until = format!("{end_date} 23:59:59");
    let output = git_output(
        repository,
        &[
            "log",
            "--no-merges",
            "--numstat",
            "--format=commit:%H",
            &format!("--author={author}"),
            &format!("--since={since}"),
            &format!("--until={until}"),
        ],
    )?;
    let (commits, files_changed, insertions, deletions) = parse_numstat(&output);

    Ok(GitCodeStats {
        author: author.to_string(),
        start_date: start_date.to_string(),
        end_date: end_date.to_string(),
        repository: repo_root.trim().to_string(),
        commits,
        files_changed,
        insertions,
        deletions,
    })
}

fn git_output(repository: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repository)
        .args(args)
        .output()
        .map_err(|error| format!("failed to execute git: {error}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(stderr.trim().to_string());
    }

    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

fn default_git_author() -> Option<String> {
    git_config_value("user.name")
        .or_else(|| git_config_value("user.email"))
        .or_else(|| env::var("GIT_AUTHOR_NAME").ok())
        .or_else(|| env::var("USER").ok())
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn git_config_value(key: &str) -> Option<String> {
    Command::new("git")
        .args(["config", "--get", key])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .filter(|value| !value.is_empty())
}

fn parse_numstat(output: &str) -> (u64, u64, u64, u64) {
    let mut commits = 0;
    let mut files_changed = 0;
    let mut insertions = 0;
    let mut deletions = 0;

    for line in output.lines() {
        if line.starts_with("commit:") {
            commits += 1;
            continue;
        }

        let mut columns = line.split('\t');
        let Some(added) = columns.next() else {
            continue;
        };
        let Some(removed) = columns.next() else {
            continue;
        };
        let Some(_path) = columns.next() else {
            continue;
        };

        files_changed += 1;
        insertions += added.parse::<u64>().unwrap_or(0);
        deletions += removed.parse::<u64>().unwrap_or(0);
    }

    (commits, files_changed, insertions, deletions)
}

fn split_target(target: &str) -> (&str, Option<&str>) {
    match target.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (target, None),
    }
}

fn parse_query(query: &str) -> HashMap<String, String> {
    let mut params = HashMap::new();

    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let (raw_key, raw_value) = pair.split_once('=').unwrap_or((pair, ""));
        params.insert(percent_decode(raw_key), percent_decode(raw_value));
    }

    params
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        match bytes[index] {
            b'+' => {
                decoded.push(b' ');
                index += 1;
            }
            b'%' if index + 2 < bytes.len() => {
                let hex = &value[index + 1..index + 3];
                if let Ok(byte) = u8::from_str_radix(hex, 16) {
                    decoded.push(byte);
                    index += 3;
                } else {
                    decoded.push(bytes[index]);
                    index += 1;
                }
            }
            byte => {
                decoded.push(byte);
                index += 1;
            }
        }
    }

    String::from_utf8_lossy(&decoded).to_string()
}

fn is_valid_iso_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit())
}

fn stats_to_json(stats: &GitCodeStats) -> String {
    format!(
        concat!(
            "{{",
            "\"author\":\"{}\",",
            "\"startDate\":\"{}\",",
            "\"endDate\":\"{}\",",
            "\"repository\":\"{}\",",
            "\"commits\":{},",
            "\"filesChanged\":{},",
            "\"insertions\":{},",
            "\"deletions\":{},",
            "\"totalChanged\":{}",
            "}}"
        ),
        escape_json(&stats.author),
        escape_json(&stats.start_date),
        escape_json(&stats.end_date),
        escape_json(&stats.repository),
        stats.commits,
        stats.files_changed,
        stats.insertions,
        stats.deletions,
        stats.insertions + stats.deletions
    )
}

fn json_response(status: u16, body: &str) -> String {
    let reason = reason_phrase(status);
    format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: application/json; charset=utf-8\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Access-Control-Allow-Methods: GET, OPTIONS\r\n\
         Access-Control-Allow-Headers: Content-Type\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\
         \r\n\
         {body}",
        body.as_bytes().len()
    )
}

fn empty_response(status: u16) -> String {
    let reason = reason_phrase(status);
    format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Access-Control-Allow-Methods: GET, OPTIONS\r\n\
         Access-Control-Allow-Headers: Content-Type\r\n\
         Content-Length: 0\r\n\
         Connection: close\r\n\
         \r\n"
    )
}

fn reason_phrase(status: u16) -> &'static str {
    match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Internal Server Error",
    }
}

fn escape_json(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());

    for character in value.chars() {
        match character {
            '"' => escaped.push_str("\\\""),
            '\\' => escaped.push_str("\\\\"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            character if character.is_control() => {
                escaped.push_str(&format!("\\u{:04x}", character as u32));
            }
            character => escaped.push(character),
        }
    }

    escaped
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Date {
    year: i32,
    month: u32,
    day: u32,
}

fn today_utc() -> Date {
    let days_since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        / 86_400;

    civil_from_days(days_since_epoch as i64)
}

fn civil_from_days(days_since_unix_epoch: i64) -> Date {
    let z = days_since_unix_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    let year = y + if month <= 2 { 1 } else { 0 };

    Date {
        year: year as i32,
        month: month as u32,
        day: day as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_numstat_output() {
        let output = "\
commit:abc
10\t2\tsrc/main.rs
-\t-\tassets/logo.png
commit:def
3\t0\tREADME.md
";

        assert_eq!(parse_numstat(output), (2, 3, 13, 2));
    }

    #[test]
    fn decodes_query_parameters() {
        let params = parse_query("author=Jane+Doe&repo=%2Ftmp%2Fproject&empty=");

        assert_eq!(params.get("author"), Some(&"Jane Doe".to_string()));
        assert_eq!(params.get("repo"), Some(&"/tmp/project".to_string()));
        assert_eq!(params.get("empty"), Some(&"".to_string()));
    }

    #[test]
    fn validates_iso_dates() {
        assert!(is_valid_iso_date("2026-01-01"));
        assert!(!is_valid_iso_date("2026-1-1"));
        assert!(!is_valid_iso_date("2026/01/01"));
    }

    #[test]
    fn converts_unix_days_to_calendar_dates() {
        assert_eq!(
            civil_from_days(0),
            Date {
                year: 1970,
                month: 1,
                day: 1
            }
        );
        assert_eq!(
            civil_from_days(20_615),
            Date {
                year: 2026,
                month: 6,
                day: 11
            }
        );
    }
}
