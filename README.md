# Nova

**Nova** 是一个独立、轻量、单二进制运行的个人 AI 伙伴运行时与交互工作台，面向 2 vCPU / 4 GiB 级别低配单机 VPS 长期自用与开源展示而设计。

整个系统使用 **Rust 2024** 构建为 7 个职责清晰的工作区 crate，将 **SQLite（FTS5 trigram + 静态链接 `sqlite-vec`）** 与 **Nova Studio（React + TypeScript + Tailwind CSS PWA）** 通过 `rust-embed` 编译进同一个可执行文件中，运行期零 Python、零 Node.js、零外部数据库进程依赖。

---

## 实测工程指标

以下数据来自本机 `release` 编译产物（`opt-level = "z"`, `lto = "thin"`, `strip = "symbols"`）与端到端实测：

| 指标 | 实测结果 | 测量方法 |
| :--- | :--- | :--- |
| 单文件可执行体大小（含内置 PWA + SQLite + `sqlite-vec v0.1.9`） | **7.79 MiB**（8,163,840 bytes） | `cargo build --release -p nova-cli`（Windows x86_64 GNU） |
| 服务运行态内存占用（含 Web Studio + SSE + SQLite） | 私有内存 **4.99–5.45 MiB** / 工作集 **16.38–17.27 MiB** | `nova serve --seed-demo` 完成 50+ 次实时 API 请求后采集 |
| 记忆召回基准评测（6 类核心场景） | **6 / 6（100.0%）**，**p50 < 1 ms（0 ms）**，**p95 1 ms** | `nova bench memory --dataset benchmarks/memory_eval_dataset.json --strict` |
| 闲置 MCP 常驻开销 | **0 进程 / 0 MiB** | 两阶段懒加载进程池（`LazyMcpPool`）+ 空闲自动回收 |
| 工作区自动化测试与静态检查 | **33 / 33 通过**，`cargo clippy -- -D warnings` 与 `cargo fmt --check` 零告警 | `cargo test --workspace`（全真实 SQLite / 回环 HTTP，零 Mock） |

---

## 核心架构特性

### 1. 四层双时态记忆金字塔（`nova-memory`）
- **L0 原始会话与无损压缩 DAG**：完整保留原始消息与工具输出落盘引用，通过锚定迭代 LCM DAG 折叠超长上下文并保留约束锚点。
- **L1 双时态原子与领域知识库**：支持 `fact` / `constraint` / `preference` / `experience` / `foresight` 五类原子，兼容 `life_index.sqlite` 8 张个人知识表；每次事实更新在 `supersession_log` 留下可审计快照并自动退出旧 FTS 索引。
- **L2 活体场景卡（`MemScenes`）**：使用 `nova://scenes/...` URI 聚合相关原子与触发概念，通过 1–2 跳 SQLite 图谱遍历跨越零词面重叠的语义断层（例如聊到「今晚想去操场跑个 5 公里」时，自动命中健康防护场景并逐字保留 `decay_exempt = true` 的胆碱能性荨麻疹应对硬约束）。
- **L3 人工审批热记忆**：`SOUL.md` / `USER.md` / `MEMORY.md` 作为字节稳定的静态系统前缀，维持主流推理模型（如 `glm-5.4`）的 Prompt Cache 高命中率；睡眠期 `Reflect` 仅生成变更提案，经人工点击批准后才合入。
- **四路并行召回与 Ebbinghaus 遗忘衰减**：对话前 0 ms 闲聊快速跳过门控；正常问题并行执行 `FTS5 trigram + 中文二字回退`、`sqlite-vec` 稠密向量检索（未配置向量 API 时平滑回退）、1–2 跳触发概念图谱与 `foresight` 时间窗四路检索，经 `RRF × Salience` 融合装入严格 Token 预算。硬约束免疫遗忘衰减。
- **按可见性隔离的只读记忆 MCP 导出**：`nova mcp-memory` 仅向外部客户端暴露 `visibility = "shared"` 记录，私有健康与财务记忆在数据库查询层直接拦截。

### 2. 多供应商路由与上下文治理（`nova-core`）
- 统一适配 **OpenAI Chat Completions**、**OpenAI Responses** 与 **Anthropic Messages** 三类协议。
- 针对 Z.AI Coding Plan `glm-5.4` 保持深度思考链（保留 `reasoning_content`、`clear_thinking: false`、支持 `reasoning_effort` 调节），仅在明确允许非思考模式的快速档位（`allow_disable_thinking = true`）下传递 `thinking.type = "disabled"`。
- 内置熔断器 `TieredModelRouter`、超大工具输出即时落盘摘要与本地 OTel GenAI 追踪表（`traces` / `spans` / `token_audits`），在工作台直接展示 Prompt Cache 命中率与每轮 `Turn X-Ray`。

### 3. 多端统一主时间线与高可靠投递（`nova-channels`）
- **Canonical Main Thread**：微信 iLink、Telegram 与 Web Studio 默认共享同一条主时间线，支持按需创建独立分支线程。
- **`DeliveryRouter` 投递状态机**：
  - 长文自动归档至 Nova Studio 阅读中心，向即时通讯端发送短摘要与 `#article/{id}` 深链。
  - 微信 `context_token` 失效时自动即时切流至 Telegram 兜底，并将紧凑摘要排入待补发队列；待用户下次发来微信消息刷新令牌后，原子合并为单条紧凑摘要一次性补发。
- **Web Studio & Telegram Mini App**：支持独立口令登录（常时比较校验 + 7 天有效期 HMAC-SHA256 `HttpOnly` Cookie）与 Telegram Mini App `initData` HMAC-SHA256 免密验签；提供支持 `Last-Event-ID` 断点续传的 AG-UI SSE 事件流。

### 4. OS 级安全沙箱与工具运行时（`nova-sandbox`、`nova-tools`）
- **Linux Landlock LSM + 跨平台 `PolicyEngine`**：在 Linux 5.13+/6.8 主机自动激活内核 Landlock 文件系统限制与 `PR_SET_NO_NEW_PRIVS`，强制保护 `readonly_zones`（如个人网站与实盘交易目录）与 `denied_paths`。
- **`taintgate` 污点追踪**：当单轮对话摄入网页抓取等外部不可信内容后，后续本地写入与外部副作用自动升级为人工审批（HITL），在工作台侧栏或移动端抽屉实时确认。
- **纯 Rust 网页抽取与技能加载**：`SearXNG` / `Exa` 检索与 `dom_smoothie + htmd` / `r.jina.ai` 正文抽取级联；兼容纯 Markdown `SKILL.md` 声明式技能。

### 5. 克制高信噪比三泳道调度器（`nova-scheduler`）
- SQLite 持久化任务队列，严格隔离 `interactive` / `cron` / `sleep` 三条泳道，默认关闭盲目周期心跳。
- 内置 5 类核心维护与主动任务：每日寓言（知识库去重）、大周期宏观指标周报、Dalio 新内容追踪、睡眠期 `Reflect` 记忆巩固、确定性 0-Token 每周只读健康与记忆巡检，同时支持 `foresight` 记忆一次性到期唤醒、`SILENT_OK` 静默丢弃与夜间静默窗口延迟。

---

## 仓库目录结构

```text
nova/
├── crates/
│   ├── nova-core/         # 配置、密钥脱敏、Prompt 稳定前缀、LCM DAG 压缩、多供应商 LLM 路由、OTel 追踪
│   ├── nova-memory/       # 四层双时态 SQLite + sqlite-vec 引擎、四路召回、Reflect 巩固、Hermes 只读迁移、评测与只读 MCP
│   ├── nova-sandbox/      # Linux Landlock LSM 驱动、PolicyEngine 路径守卫、taintgate 污点门控
│   ├── nova-tools/        # SKILL.md 加载器、纯 Rust 网页抽取级联、两阶段懒加载 MCP 进程池、工具注册表
│   ├── nova-scheduler/    # 三泳道 SQLite 持久化调度器、SILENT_OK、quiet_hours 与 foresight 唤醒
│   ├── nova-channels/     # 微信 iLink、Telegram Bot/TMA、DeliveryRouter 状态机、Agent 编排器与内嵌 Axum Web Studio
│   └── nova-cli/          # 单二进制 CLI 入口（init / doctor / serve / memory / migrate / bench / mcp-memory）
├── web/                   # Nova Studio 前端（React 19 + TypeScript + Tailwind CSS + Framer Motion）
├── site/                  # 零 API Key 可交互 GitHub Pages 架构演示页
├── benchmarks/            # 可复现记忆评测数据集（memory_eval_dataset.json）
├── skills-examples/       # 公开脱敏示例技能（deep-research / personal-kb / thinking-partner）
├── docs/                  # 架构设计文档（ARCHITECTURE.md）
└── .github/workflows/     # CI（格式、Clippy、全量测试、严格评测、前端构建）与 Linux 静态发布流水线
```

详细架构与数据流说明见 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)。

---

## 快速开始

### 前置依赖
- Rust 1.88+（Edition 2024）
- Node.js 20+（仅编译嵌入前端时需要，运行生成的 `nova` 二进制无需 Node.js）

### 1. 构建前端与单文件二进制

```bash
cd web && npm install && npm run build && cd ..
cargo build --release -p nova-cli
```

### 2. 初始化独立数据目录并体验演示数据

配置与私有记忆严格存放在 `NOVA_HOME`（默认 `~/.nova`），与代码仓库完全物理隔离：

```bash
./target/release/nova --home ./demo-home init --seed-demo
./target/release/nova --home ./demo-home doctor
./target/release/nova --home ./demo-home serve --bind 127.0.0.1:18780 --seed-demo
```

打开浏览器访问 `http://127.0.0.1:18780/hub/`，即可在 **工作台**、**记忆大脑（实时图谱与召回探针）**、**阅读中心** 与 **系统与审计** 之间交互体验。

### 3. 配置模型与通道密钥

参考 [.env.example](.env.example) 与 [config.example.toml](config.example.toml)，在 `$NOVA_HOME/.env` 中写入你的密钥（例如 `NOVA_PRIMARY_API_KEY`），并在 `$NOVA_HOME/config.toml` 配置供应商与 `sandbox.readonly_zones`。

### 4. 运行可复现记忆评测与只读迁移

```bash
# 运行严格记忆评测（含语义桥接、双时态取代、时间窗、闲聊零膨胀跳过）
./target/release/nova bench memory --dataset benchmarks/memory_eval_dataset.json --strict

# 只读导入现有 Hermes 资产（完整保留人格文件、life_index.sqlite 与解耦技能，自动跳过交易 Bot 专属技能）
./target/release/nova migrate --from-hermes ~/.hermes --dry-run
./target/release/nova migrate --from-hermes ~/.hermes
```

---

## 隐私隔离与安全边界

- `.gitignore` 默认拦截所有 `*.sqlite`、`.env`、`SOUL.md`、`USER.md`、`MEMORY.md` 及个人知识导出文件，确保仓库内仅含通用脱敏代码、示例与合成评测数据。
- 所有密钥经由 `SecretString` 包装并在 `Debug` / `Display` 输出中强制脱敏。
- 安全报告与最小权限配置指南见 [SECURITY.md](SECURITY.md)，贡献规范见 [CONTRIBUTING.md](CONTRIBUTING.md)。

## License

[MIT](LICENSE)
