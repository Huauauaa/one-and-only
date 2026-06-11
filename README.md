# one-and-only

Rust + React Native 工具集合应用。

## 功能

- 工具集合首页
- Git 代码量统计工具
  - author 默认读取 `git config user.name`
  - 时间范围默认是当前年 1 月 1 日到当天
  - 通过 `git log --numstat` 统计提交数、变更文件数、新增行、删除行和总变更行

## 结构

```text
.
├── App.tsx              # React Native/Expo 前端
├── backend              # Rust 后端服务
│   └── src/main.rs
├── package.json
└── Cargo.toml
```

## 启动 Rust 后端

```bash
cargo run -p toolbox-backend
```

默认监听 `127.0.0.1:8080`。如需修改地址：

```bash
TOOLBOX_BIND_ADDR=0.0.0.0:8080 cargo run -p toolbox-backend
```

接口：

- `GET /api/defaults`
- `GET /api/git-code-stats?author=<author>&start=YYYY-MM-DD&end=YYYY-MM-DD&repo=.`

`repo` 是可选参数，默认是 Rust 服务当前工作目录。

## 启动 React Native 前端

```bash
npm install
npm run start
```

如果在真机或模拟器上访问后端，请把 Rust 服务绑定到可访问地址，并设置：

```bash
EXPO_PUBLIC_API_BASE_URL=http://<your-host-ip>:8080 npm run start
```

## 验证

```bash
cargo test
npm run typecheck
```
