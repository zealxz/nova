<div align="center">

# Nova

**约 11 MiB 单文件本地双时态 AI 记忆库——跨模型热切换不失忆，历史偏好与决策非破坏性演化可追溯。**

本地 SQLite + `sqlite-vec` 记忆 · 非破坏性 `SUPERSEDED` 时间线 · 两阶段 ChatGPT / Claude 历史导入 · 面向外部编程工具的只读 `nova mcp-memory`

[**浏览器在线交互预览**](https://zealxz.github.io/nova/) · [**快速开始**](#快速开始) · [**架构说明**](docs/ARCHITECTURE.md) · [**English**](README.md)

[![CI](https://github.com/zealxz/nova/actions/workflows/ci.yml/badge.svg)](https://github.com/zealxz/nova/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/zealxz/nova?color=14b8a6)](https://github.com/zealxz/nova/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

</div>

---

每次前沿模型换代，锁在单一云端聊天框里的个人习惯与历史记录都很难带走；而手写 Markdown 记忆文件要么越积越脏，要么直接覆盖导致旧决策依据彻底丢失。**Nova** 把个人长期记忆装进一个零外部依赖的 Rust 单文件可执行程序与内嵌 Web Studio：

- **非破坏性双时态记忆时间线**：每条记忆在 `~/.nova/nova_memory.sqlite` 中记录 `valid_from`、`valid_to` 与 `superseded_by`。当你更新某项偏好或架构决策时，旧条目退出活跃检索并保留快照至 `supersession_log`，避免新旧偏好冲突，也不会抹掉历史脉络。硬约束（`kind = constraint`、`decay_exempt = true`）严格并列累加——新增一条过敏或安全底线绝不会覆盖既有底线。
- **两阶段历史导入（ChatGPT / Claude / Markdown）**：
  - **阶段 1（100% 本地离线，零 API 调用）**：沿 ChatGPT 有效主分支（`current_node -> parent`，跳过已放弃的重生成分支）、Claude 导出或 Markdown 笔记解析，在单次 SQLite 事务内将全部有效用户消息无损归档至 L0 并建立 FTS5 全文检索索引。
  - **阶段 2（按需勾选）**：通过 `--llm-extract` 或 Studio 勾选开关（附输入 Token 预估），使用你配置的模型或本地 Ollama 从近期对话中提炼结构化 L1 记忆。
- **跨模型延续与权限隔离的 `nova mcp-memory`**：单轮对话随时热切换 **OpenAI**、**Anthropic Claude**、**Google Gemini**、**智谱 GLM**、**DeepSeek**、**OpenRouter** 或 **本地 Ollama**。在界面中按条目切换 `Private`（默认）与 `Shared`，通过 `nova mcp-memory` 让 Claude Code、Codex、Cursor 仅只读共享工程记忆，私密记录在 SQL 查询边界严格隔离。
- **单文件低开销**：Rust 2024 编译集成 `rusqlite`、`sqlite-vec` 与内嵌 React 19 Web Studio，单文件约 `10–12 MiB`，无需 Node.js 或 Python 运行时。

<p align="center">
  <img src="docs/media/nova-studio-demo.gif" alt="Nova Studio — 活记忆图谱、本地导入、双时态覆写与浅色阅读视图" width="100%" />
</p>

<p align="center">
  <img src="docs/media/nova-studio-chat-dark.png" alt="Nova Studio — 流式对话与记忆同步" width="49%" />
  &nbsp;
  <img src="docs/media/nova-studio-brain-dark.png" alt="Nova Studio — 双时态活记忆图谱与已覆写轨迹" width="49%" />
</p>

<p align="center">
  <img src="docs/media/nova-studio-library-light.png" alt="Nova Studio — 暖纸浅色阅读器与 Mermaid 图表" width="72%" />
  &nbsp;
  <img src="docs/media/nova-studio-mobile.png" alt="Nova Studio — 移动端自适应视图" width="24%" />
</p>

---

## 实测运行开销（v0.5.0）

以下指标基于 Release 构建（`opt-level = "z"`、`lto = "thin"`、`strip = "symbols"`）及 Ubuntu 24.04 单机实测（`2 vCPU / 3.6 GiB RAM`、`Linux 6.8`）：

| 指标 | 实测结果 | 验证方式 |
| :--- | :--- | :--- |
| **Linux 常驻内存（RSS）** | **10.3 MiB 空闲 / 11.1 MiB 活跃** | `systemd --user`（`nova.service`）下 `ps -o rss` 实测 |
| **单文件体积**（含内嵌 Web Studio + Mermaid + highlight.js + SQLite + `sqlite-vec`） | **~10.4 MiB**（Windows x86_64）/ **~11.8 MiB**（Linux x86_64） | `cargo build --release -p nova-cli` |
| **闲置 MCP 常驻开销** | **0 进程 / 0 MiB** | 两阶段懒加载 MCP 池（`LazyMcpPool`）+ 空闲自动回收 |
| **Linux 内核文件系统沙箱** | **`kernel_enforced: true`**（`linux_landlock`） | Linux 6.8 下通过 `nova doctor` 验证（`PR_SET_NO_NEW_PRIVS`） |
| **工作区自动化测试** | **51 / 51 通过**，Clippy 与 `rustfmt` 零告警 | `cargo test --workspace`（真实 SQLite、导入器、沙箱策略与回环 HTTP/SSE，零 Mock） |

> **关于记忆召回评测的诚实说明**：仓库内置的 `benchmarks/memory_eval_dataset.json`（`nova bench memory --strict`）用于 CI 确定性回归验证（FTS5 + 索引图谱遍历 + 双时态覆写）。面向公开长程记忆评测集（LongMemEval / LoCoMo 子集）的外部跑分已列入后续路线图，此处不以内部小样本自标准确率。

---

## 当前可用能力与后续路线图

| 模块 | `v0.5.0` 状态 | 说明 |
| :--- | :--- | :--- |
| **四层双时态记忆引擎（`L0–L3`）** | 已可用 | 无损 L0 归档 + FTS5、L1 双时态原子（`supersession_log`）、L2 场景（`nova://`）、L3 静态人格文件（`SOUL.md` / `USER.md` / `MEMORY.md`） |
| **内嵌 Nova Studio Web 工作台** | 已可用 | 流式对话、记忆图谱、`Private / Shared` 可见性切换、L3 编辑器、懒加载 MCP 管理、技能浏览、中英双语与深浅主题 |
| **两阶段历史记录导入** | 已可用 | 阶段 1 本地无损归档（ChatGPT 有效主分支、Claude 导出、Markdown）+ 阶段 2 可选模型/Ollama 提炼与 Token 预估 |
| **只读共享记忆 MCP（`nova mcp-memory`）** | 已可用 | 通过 JSON-RPC stdio 仅返回 `visibility = "shared"` 记录，私密底线与 L0 归档在 SQL 边界阻断 |
| **7+ 主流模型提供方热切换** | 已可用 | OpenAI Responses & Chat、Anthropic Messages、Gemini、智谱 GLM、DeepSeek、OpenRouter、本地 Ollama 及自定义兼容接口 |
| **安全边界与沙箱防线** | 已可用 | Linux Landlock LSM（Linux 5.13+）、`PolicyEngine` 禁读 `~/.nova/.env` 与 SQLite 库、独立 `~/.nova/workspace`、`taintgate` 审批、`Host` 头白名单防 DNS rebinding、非回环绑定强制鉴权 |
| **个人微信 iLink 与 Telegram 后台轮询** | 路线图（`v0.6`） | 外发投递与状态机模块已在 `nova-channels` 就绪；常驻入站轮询与扫码登录将在下个版本接通 |
| **定时调度后台执行器与公开基准集** | 路线图（`v0.6`） | Studio 已支持手动触发与任务管理；常驻后台调度循环及 LongMemEval/LoCoMo 公开跑分脚本列为下一阶段交付 |

---

## 快速开始

### 方式一：下载预编译单文件（推荐）

> **下载指引**：请前往 [**GitHub Releases**](https://github.com/zealxz/nova/releases/latest) 下载对应系统的预编译压缩包，**不要**下载 GitHub 自动生成的 `Source code` 源码包（除非自行编译）：
> - **Windows x86_64**：`nova-windows-x86_64.zip`（`nova.exe`）
> - **macOS Apple Silicon**：`nova-macos-arm64.tar.gz`（`nova`）
> - **Linux x86_64**：`nova-linux-x86_64.tar.gz`（`nova`）

1. 解压后**直接双击 `nova` / `nova.exe`**（或无参数执行 `./nova`）：Nova 会自动初始化 `~/.nova`，绑定本机空闲回环端口（`18780–18799`）并自动打开 **Nova Studio**。
   > **macOS 首次运行放行提示**：开源预编译包未做 Apple 公证签名，右键点击 `nova` → **打开** 放行一次，或在终端运行 `xattr -d com.apple.quarantine ./nova`。
2. 在 **设置 → 模型** 中填入任意提供方 API Key（或连接本机 **Ollama**），或点击 **导入历史** 将 ChatGPT / Claude 导出离线归档至本地。
3. 如需先用样本体验，可运行 `nova serve --seed-demo --open`，体验后随时点击界面 **清除演示数据** 或执行 `nova memory purge-demo` 清理样本且不影响真实个人记录。

### 方式二：一键安装脚本（Linux x86_64 与 macOS Apple Silicon）

自动拉取最新 Release 并校验 SHA-256 哈希，安装至 `~/.local/bin/nova`：

```bash
curl -fsSL https://raw.githubusercontent.com/zealxz/nova/main/scripts/install.sh | sh
nova import conversations.json                 # 阶段 1：100% 本地无损归档至 L0 FTS5
nova import conversations.json --llm-extract   # 阶段 2：可选使用已配置模型/Ollama 提炼结构化记忆
nova doctor
nova serve --open
```

### 方式三：Docker Compose

容器内绑定 `0.0.0.0` 时强制要求配置访问密码（`NOVA_WEB_PASSWORD` 或 `NOVA_WEB_PASSWORD_HASH`），防止 Web Studio 与 MCP 管理接口无鉴权暴露：

```bash
git clone https://github.com/zealxz/nova.git
cd nova
NOVA_WEB_PASSWORD="请替换为高强度密码" docker compose up -d
```

访问 **`http://127.0.0.1:18780/hub/`**，数据持久化在挂载至 `/data` 的 `nova_data` 数据卷中。

### 方式四：接入外部编程工具（`nova mcp-memory`）

1. 在 Nova Studio 中将需要共享给编程代理的工程规范切换为 **Shared**（或使用 CLI：`nova memory retain --kind constraint --subject "Postgres Indexing" --content "Always use CREATE INDEX CONCURRENTLY" --visibility shared`）。
2. 在 Claude Code、Codex 或 Cursor 的 MCP 配置中加入只读 stdio 服务：

```json
{
  "mcpServers": {
    "nova-memory": {
      "command": "nova",
      "args": ["mcp-memory"]
    }
  }
}
```

### 方式五：从源码构建

构建依赖：**Rust 1.88+（Edition 2024）** 与 **Node.js 20+**（仅构建阶段需要）。

```bash
git clone https://github.com/zealxz/nova.git
cd nova
cd web && npm ci && npm run build && cd ..
cargo build --release -p nova-cli

./target/release/nova --home ./demo-home serve --seed-demo --open
```

---

## 数据流向、隐私与安全边界

- **本地存储范围**：所有 SQLite 记忆、L0 归档聊天记录、FTS5 索引、密钥文件（`~/.nova/.env`，权限 `0600`）与阶段 1 离线导入均保存在本机 `NOVA_HOME` 目录（默认 `~/.nova`，权限 `0700`）内。
- **模型请求透明说明**：本地存储不等于云端模型离线运行。选择云端模型进行对话或主动勾选阶段 2 `--llm-extract` 时，当轮提示词与命中的上下文会发往你自行配置的模型服务商；如需全链路离线，请在模型设置中选择本机 **Ollama**。
- **纵深安全防线**：
  - `PolicyEngine` 强制禁止文件与 Shell 工具访问 `~/.nova/.env` 及 `nova_memory.sqlite*`，工具默认工作目录隔离在 `~/.nova/workspace`。
  - 绑定非回环地址（如 `0.0.0.0`）且未配置访问密码时拒绝启动。
  - HTTP `Host` 请求头白名单校验防御 DNS rebinding 攻击。
  - 内核级只读防线（**Linux Landlock LSM**）适用于 Linux 5.13+；macOS 与 Windows 依托 `PolicyEngine` 路径守卫与 `taintgate` 人工审批。
  - 漏洞披露与协作规范请参阅 [SECURITY.md](SECURITY.md) 与 [CONTRIBUTING.md](CONTRIBUTING.md)。

---

## 仓库目录结构

```text
nova/
├── crates/
│   ├── nova-core/         # 配置、SecretString、静态提示前缀、LCM DAG 压缩、多提供方热重载路由、OTel 追踪
│   ├── nova-memory/       # 四层双时态 SQLite + sqlite-vec 引擎、索引图谱与 FTS5 召回、两阶段导入器、只读 MCP
│   ├── nova-sandbox/      # Linux Landlock 驱动、PolicyEngine 路径守卫、taintgate 人工审批升级
│   ├── nova-tools/        # Markdown SKILL.md 加载器、纯 Rust 网页抽取级联、两阶段懒加载 MCP 池
│   ├── nova-scheduler/    # SQLite 持久化任务存储、SILENT_OK、夜间静默与 foresight 唤醒
│   ├── nova-channels/     # 内嵌 Axum Web Studio（Host 白名单与鉴权）、AgentOrchestrator、投递状态机与渠道适配
│   └── nova-cli/          # 单文件 CLI 入口（init / doctor / serve / import / memory / migrate / bench / mcp-memory）
├── web/                   # Nova Studio 前端（React 19 + TypeScript + Tailwind CSS + Framer Motion + Mermaid + highlight.js）
├── site/                  # 零 Key 可交互 GitHub Pages 预览页（https://zealxz.github.io/nova/）
├── benchmarks/            # CI 确定性记忆回归夹具（memory_eval_dataset.json）
├── scripts/               # 含 SHA-256 校验的 POSIX 一键安装脚本（install.sh）
├── skills-examples/       # 脱敏示例 Markdown 技能
├── docs/                  # 架构文档与工作台截图
└── .github/workflows/     # CI、GitHub Pages 自动部署与 Linux / macOS / Windows 发布流水线
```

模块依赖关系与 `NOVA_HOME` 目录隔离说明见 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)。

## 开源许可

[MIT](LICENSE)
