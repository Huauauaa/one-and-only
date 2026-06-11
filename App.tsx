import { useCallback, useEffect, useMemo, useState } from "react";
import {
  ActivityIndicator,
  Pressable,
  SafeAreaView,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View
} from "react-native";

declare const process: {
  env?: {
    EXPO_PUBLIC_API_BASE_URL?: string;
  };
};

const API_BASE_URL =
  process.env?.EXPO_PUBLIC_API_BASE_URL ?? "http://127.0.0.1:8080";

type DefaultsResponse = {
  author: string;
  startDate: string;
  endDate: string;
};

type GitCodeStats = {
  author: string;
  startDate: string;
  endDate: string;
  repository: string;
  commits: number;
  filesChanged: number;
  insertions: number;
  deletions: number;
  totalChanged: number;
};

type ApiError = {
  error: string;
};

function todayDateRange(): Pick<DefaultsResponse, "startDate" | "endDate"> {
  const today = new Date();
  const year = today.getFullYear();
  const endDate = toInputDate(today);

  return {
    startDate: `${year}-01-01`,
    endDate
  };
}

function toInputDate(date: Date): string {
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");

  return `${year}-${month}-${day}`;
}

async function fetchJson<T>(path: string): Promise<T> {
  const response = await fetch(`${API_BASE_URL}${path}`);
  const data = (await response.json()) as T;

  if (!response.ok) {
    const apiError = data as ApiError;
    throw new Error(apiError.error ?? "request failed");
  }

  return data;
}

function buildStatsPath(
  author: string,
  startDate: string,
  endDate: string,
  repositoryPath: string
): string {
  const params = new URLSearchParams({
    author,
    start: startDate,
    end: endDate
  });

  if (repositoryPath.trim()) {
    params.set("repo", repositoryPath.trim());
  }

  return `/api/git-code-stats?${params.toString()}`;
}

export default function App() {
  const fallbackDates = useMemo(todayDateRange, []);
  const [author, setAuthor] = useState("");
  const [startDate, setStartDate] = useState(fallbackDates.startDate);
  const [endDate, setEndDate] = useState(fallbackDates.endDate);
  const [repositoryPath, setRepositoryPath] = useState(".");
  const [stats, setStats] = useState<GitCodeStats | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [isLoadingDefaults, setIsLoadingDefaults] = useState(true);
  const [isSubmitting, setIsSubmitting] = useState(false);

  useEffect(() => {
    let isMounted = true;

    fetchJson<DefaultsResponse>("/api/defaults")
      .then((defaults) => {
        if (!isMounted) {
          return;
        }

        setAuthor(defaults.author);
        setStartDate(defaults.startDate);
        setEndDate(defaults.endDate);
      })
      .catch((loadError: Error) => {
        if (isMounted) {
          setError(`无法读取默认 git 用户：${loadError.message}`);
        }
      })
      .finally(() => {
        if (isMounted) {
          setIsLoadingDefaults(false);
        }
      });

    return () => {
      isMounted = false;
    };
  }, []);

  const runQuery = useCallback(async () => {
    setIsSubmitting(true);
    setError(null);

    try {
      const nextStats = await fetchJson<GitCodeStats>(
        buildStatsPath(author, startDate, endDate, repositoryPath)
      );
      setStats(nextStats);
    } catch (queryError) {
      setStats(null);
      setError(queryError instanceof Error ? queryError.message : "查询失败");
    } finally {
      setIsSubmitting(false);
    }
  }, [author, endDate, repositoryPath, startDate]);

  return (
    <SafeAreaView style={styles.safeArea}>
      <ScrollView contentContainerStyle={styles.container}>
        <View style={styles.header}>
          <Text style={styles.eyebrow}>One and Only</Text>
          <Text style={styles.title}>工具集合</Text>
          <Text style={styles.subtitle}>
            当前工具：根据 author 和时间范围统计 git 代码量。
          </Text>
        </View>

        <View style={styles.toolCard}>
          <Text style={styles.toolTitle}>Git 代码量统计</Text>
          <Text style={styles.toolDescription}>
            默认 author 来自 Rust 服务读取的 git 配置，默认时间范围为当前年 1 月 1
            日到今天。
          </Text>

          {isLoadingDefaults ? (
            <View style={styles.loadingRow}>
              <ActivityIndicator />
              <Text style={styles.loadingText}>正在读取默认值...</Text>
            </View>
          ) : null}

          <Field
            label="Author"
            value={author}
            onChangeText={setAuthor}
            placeholder="git config user.name"
          />
          <Field
            label="开始日期"
            value={startDate}
            onChangeText={setStartDate}
            placeholder="YYYY-MM-DD"
          />
          <Field
            label="结束日期"
            value={endDate}
            onChangeText={setEndDate}
            placeholder="YYYY-MM-DD"
          />
          <Field
            label="仓库路径"
            value={repositoryPath}
            onChangeText={setRepositoryPath}
            placeholder="."
          />

          <Pressable
            accessibilityRole="button"
            disabled={isSubmitting}
            onPress={runQuery}
            style={({ pressed }) => [
              styles.button,
              pressed || isSubmitting ? styles.buttonPressed : null
            ]}
          >
            <Text style={styles.buttonText}>
              {isSubmitting ? "查询中..." : "查询代码量"}
            </Text>
          </Pressable>

          {error ? <Text style={styles.errorText}>{error}</Text> : null}
        </View>

        {stats ? <StatsCard stats={stats} /> : null}
      </ScrollView>
    </SafeAreaView>
  );
}

type FieldProps = {
  label: string;
  value: string;
  onChangeText: (value: string) => void;
  placeholder: string;
};

function Field({ label, value, onChangeText, placeholder }: FieldProps) {
  return (
    <View style={styles.field}>
      <Text style={styles.label}>{label}</Text>
      <TextInput
        autoCapitalize="none"
        autoCorrect={false}
        onChangeText={onChangeText}
        placeholder={placeholder}
        style={styles.input}
        value={value}
      />
    </View>
  );
}

function StatsCard({ stats }: { stats: GitCodeStats }) {
  return (
    <View style={styles.resultCard}>
      <Text style={styles.resultTitle}>统计结果</Text>
      <Text style={styles.resultMeta}>
        {stats.author} · {stats.startDate} 至 {stats.endDate}
      </Text>
      <Text style={styles.repository}>{stats.repository}</Text>

      <View style={styles.metricGrid}>
        <Metric label="总变更行" value={stats.totalChanged} />
        <Metric label="新增行" value={stats.insertions} />
        <Metric label="删除行" value={stats.deletions} />
        <Metric label="提交数" value={stats.commits} />
        <Metric label="文件变更" value={stats.filesChanged} />
      </View>
    </View>
  );
}

function Metric({ label, value }: { label: string; value: number }) {
  return (
    <View style={styles.metric}>
      <Text style={styles.metricValue}>{value.toLocaleString()}</Text>
      <Text style={styles.metricLabel}>{label}</Text>
    </View>
  );
}

const styles = StyleSheet.create({
  safeArea: {
    flex: 1,
    backgroundColor: "#f6f7fb"
  },
  container: {
    gap: 20,
    padding: 20
  },
  header: {
    gap: 8,
    paddingTop: 16
  },
  eyebrow: {
    color: "#5260ff",
    fontSize: 13,
    fontWeight: "700",
    letterSpacing: 1,
    textTransform: "uppercase"
  },
  title: {
    color: "#111827",
    fontSize: 34,
    fontWeight: "800"
  },
  subtitle: {
    color: "#4b5563",
    fontSize: 16,
    lineHeight: 24
  },
  toolCard: {
    backgroundColor: "#ffffff",
    borderRadius: 20,
    gap: 14,
    padding: 18,
    shadowColor: "#000000",
    shadowOffset: { width: 0, height: 8 },
    shadowOpacity: 0.08,
    shadowRadius: 18
  },
  toolTitle: {
    color: "#111827",
    fontSize: 22,
    fontWeight: "800"
  },
  toolDescription: {
    color: "#6b7280",
    fontSize: 14,
    lineHeight: 21
  },
  loadingRow: {
    alignItems: "center",
    flexDirection: "row",
    gap: 10
  },
  loadingText: {
    color: "#6b7280"
  },
  field: {
    gap: 8
  },
  label: {
    color: "#374151",
    fontSize: 14,
    fontWeight: "700"
  },
  input: {
    backgroundColor: "#f9fafb",
    borderColor: "#d1d5db",
    borderRadius: 12,
    borderWidth: 1,
    color: "#111827",
    fontSize: 16,
    paddingHorizontal: 14,
    paddingVertical: 12
  },
  button: {
    alignItems: "center",
    backgroundColor: "#5260ff",
    borderRadius: 14,
    paddingVertical: 14
  },
  buttonPressed: {
    opacity: 0.7
  },
  buttonText: {
    color: "#ffffff",
    fontSize: 16,
    fontWeight: "800"
  },
  errorText: {
    color: "#dc2626",
    fontSize: 14,
    lineHeight: 20
  },
  resultCard: {
    backgroundColor: "#111827",
    borderRadius: 20,
    gap: 12,
    padding: 18
  },
  resultTitle: {
    color: "#ffffff",
    fontSize: 22,
    fontWeight: "800"
  },
  resultMeta: {
    color: "#d1d5db",
    fontSize: 14
  },
  repository: {
    color: "#9ca3af",
    fontSize: 13
  },
  metricGrid: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: 12,
    paddingTop: 8
  },
  metric: {
    backgroundColor: "#1f2937",
    borderRadius: 16,
    minWidth: 120,
    padding: 14
  },
  metricValue: {
    color: "#ffffff",
    fontSize: 24,
    fontWeight: "800"
  },
  metricLabel: {
    color: "#d1d5db",
    fontSize: 13,
    marginTop: 4
  }
});
