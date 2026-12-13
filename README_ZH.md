<div align="center">

# Nova

**把你在 ChatGPT 和 Claude 里养了几年的记忆带回家。**

一键导入旧 AI 聊天记录 · 7+ 家前沿模型随切不失忆 · 当场自我纠偏与翻旧账拦截 · 11 MiB 私有单文件应用

[**在线体验 3 秒记忆唤醒**](https://zealxz.github.io/nova/) · [**快速开始**](#-快速开始) · [**架构说明**](docs/ARCHITECTURE.md) · [**English**](README.md)

[![CI](https://github.com/zealxz/nova/actions/workflows/ci.yml/badge.svg)](https://github.com/zealxz/nova/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/zealxz/nova?color=14b8a6)](https://github.com/zealxz/nova/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

</div>

---

大模型每季度洗一次牌，但你攒了几年的偏好、教训和生活上下文却一直被锁在各家云端 App 里——每换一家模型，都要从头自我介绍一遍。

**Nova** 给你的长期个人记忆建一座只属于你自己的本地保险库：
- **一键带走旧 AI 记忆（ChatGPT / Claude / Markdown）**：把官方导出的 `conversations.json` 或个人笔记直接拖进 Nova Studio（或执行 `nova import conversations.json`），全程本地解析不上传云端，自动提炼长期习惯与底线，并把过时旧结论自动标记为 `SUPERSEDED` 归档。
- **大模型只是可更换芯片，懂你的灵魂始终不变**：每轮对话随时零重启切换 **GPT-6.3**、**Claude 5.5**、**Gemini 4**、**Z.AI GLM-5.4**、**DeepSeek V4.1**、**OpenRouter** 或 **本地 Ollama**，同一份活记忆星图 100% 延续。
- **当场改口纠偏 + 敢翻旧账拦住你**：对话里改口推翻旧习惯时，右侧图谱肉眼可见标灰旧节点并连出琥珀色演化弧线；当你快要重复踩坑时，Nova 直接亮出你带日期的过往教训反驳你，拒绝盲目迎合。
- **双击即用，保险库级安全**：单个约 10–12 MiB 可执行文件（Linux 实测 **11.1 MiB 常驻内存**），零 Python、零 Node、零 Docker；下载后直接双击即可自动打开浏览器工作台，Linux 服务器默认启用内核级 **Landlock** 只读隔离。

<p align="center">
  <img src="docs/media/nova-studio-demo.gif" alt="Nova Studio v0.3.0 — 对话实时记忆脉冲、主角神经玻璃图谱与暖纸编辑级阅读器" width="100%" />
</p>

<p align="center">
  <img src="docs/media/nova-studio-chat-dark.png" alt="Nova Studio — 流式对话与右侧实时记忆脉冲联动" width="49%" />
  &nbsp;
  <img src="docs/media/nova-studio-brain-dark.png" alt="Nova Studio — 主角级神经玻璃活体记忆画布" width="49%" />
</p>

<p align="center">
  <img src="docs/media/nova-studio-library-light.png" alt="Nova Studio — 暖纸日间编辑级阅读器与定制主题 Mermaid 架构图" width="72%" />
  &nbsp;
  <img src="docs/media/nova-studio-mobile.png" alt="Nova Studio — 移动端响应式毛玻璃视图" width="24%" />
</p>

---

## 实测工程指标（v0.4.0）

以下数据均采集自 `release` 编译产物（`opt-level = "z"`, `lto = "thin"`, `strip = "symbols"`）与单机 VPS 真实运行环境（`Ubuntu 24.04`，`2 vCPU / 3.6 GiB RAM`，`Linux 6.8`）：

| 指标 | 实测结果 | 验证方法 |
| :--- | :--- | :--- |
| **Linux 运行态常驻内存（RSS）** | **10.3 MiB 空闲 / 11.1 MiB 活跃** | `systemd --user` 实跑 `nova.service` 后通过 `ps -o rss` 采集 |
| **单文件可执行体大小**（含内置 Web Studio + Mermaid + highlight.js + SQLite + `sqlite-vec v0.1.9`） | **~10.1 MiB**（Windows x86_64）/ **~11.8 MiB**（Linux x86_64） | `cargo build --release -p nova-cli` |
| **四路并行记忆召回精度与延迟** | **6 / 6（100.0%）**，**p50 < 1 ms**，**p95 < 1 ms** | `nova bench memory --dataset benchmarks/memory_eval_dataset.json --strict` |
| **闲置 MCP 常驻开销** | **0 进程 / 0 MiB** | 两阶段懒加载 MCP 进程池（`LazyMcpPool`）+ 空闲自动回收 |
| **内核文件系统沙箱** | **`kernel_enforced: true`**（`linux_landlock`） | Linux 6.8 下通过 `nova doctor` 验证，启用 `PR_SET_NO_NEW_PRIVS` |
| **工作区自动化测试与静态检查** | **40 / 40 通过**，Clippy 与 `cargo fmt` 零告警 | `cargo test --workspace`（全真实 SQLite、导入器与回环 HTTP/SSE，零 Mock） |

---

## 核心能力亮点

### 1. 四层双时态记忆金字塔（`nova-memory`）
- **零词面重叠的语义桥接召回**：当你随口问「今晚想约朋友吃顿泰餐，有什么推荐吗？」时，Nova 在 `< 1 ms` 内穿越 L2 活体场景图谱（`nova://scenes/...`）与 L1 双时态记忆原子，自动唤起花生与坚果重度过敏硬约束（`decay_exempt = true`），免疫时间衰减。
- **非破坏性双时态演进**：当工程架构结论从 `2025Q4 Python FastAPI` 演进为 `2026Q2 Rust Axum + SQLite` 时，旧记录自动退出活跃 FTS 检索并在 `supersession_log` 保留完整历史快照。
- **四路并行融合与 0 ms 闲聊跳过**：纯打招呼直接以 `0 ms` 快速跳过检索，保持基础提示词极简；正常问题并行融合 `FTS5 trigram + 中文二字回退`、`sqlite-vec` 稠密向量检索（未配置向量 API 时自动平滑回退）、1–2 跳概念触发图谱与 `foresight` 时间窗四路信号，经 `RRF × Salience` 排序后装入严格 Token 预算。
- **人类主权 L3 热记忆**：`SOUL.md`、`USER.md`、`MEMORY.md` 构成字节稳定的静态系统前缀，维持上游推理模型的高 Prompt Cache 命中率；睡眠期 `Reflect` 仅生成变更提案，经人工点击批准后写入。
- **按可见性隔离的只读记忆 MCP**：`nova mcp-memory` 仅向外部 MCP 客户端暴露 `visibility = "shared"` 记录，个人隐私约束在 SQL 查询层直接拦截。

### 2. 多供应商前沿模型热切换与三大原生流式协议（`nova-core`）
- **内置 7 大主流供应商最新预设 + 自定义 OpenAI 兼容端点**：全面同步当前主流旗舰模型——**OpenAI**（`gpt-6.3-astra`、`gpt-6.2-sol`、`gpt-6.1-terra`、`gpt-6-luna`，原生支持 **Responses API `/v1/responses`** 与带 `max_completion_tokens` 的 Chat Completions）、**Anthropic Claude**（`claude-opus-5-5`、`claude-sonnet-5-5`、`claude-haiku-5-5`、`claude-fable-5-2`，适配 **Messages API `2026-10-21`** 自适应思考与 `output_config.effort`）、**Google Gemini**（`gemini-4-hydrogen`、`gemini-4-neon`、`gemini-4-argon`、`gemini-3.8-flash`）、**Z.AI / 智谱 GLM**（`glm-5.4`、`glm-5.3`、`glm-5.3-flash`、`glm-5v-turbo`）、**DeepSeek**（`deepseek-flash`、`deepseek-v4-pro`，1M 上下文与原生视觉）、**OpenRouter** 与 **Ollama 本地模型**（`qwen3.8:27b`、`qwen3.5:9b`、`gemma4:12b`、`deepseek-r1:14b`）。
- **三协议全原生 SSE 流式输出**：完整支持 OpenAI Chat Completions、OpenAI Responses（`response.output_text.delta`）与 Anthropic Messages（`thinking_delta` + `text_delta`）双通道思考与正文流式解析。
- **可视化模型管理与连通性实测**：在设置页直接新增、编辑、设为主模型、删除配置或点击 **测试连通性** 获取真实延迟，保存时即时在内存中热重载 `TieredModelRouter` 无需重启服务，所有 API Key 严格持久化于 `~/.nova/.env`（`chmod 600`）。

### 3. 旗舰级 Nova Studio 交互工作台（`web/` 通过 `rust-embed` 内嵌）
- **Editorial Craft × Neural Glass 主角画布**：采用磨砂 HTML 神经玻璃节点（完整无截断多行标题、邻域弹簧拖拽跟随、聚类无交叉触发词胶囊与贝塞尔能量脉冲），搭配右缘滑入式浮动检查器抽屉，让记忆画布占据视觉主角。
- **对话 × 实时记忆脉冲联动**：每轮对话在 `< 1 ms` 内同步点亮右侧实时迷你记忆图谱；未配置 API Key 时 `--seed-demo` 即可执行真实 SQLite 召回并呈现清晰标注 `Demo Preview` 的流式示范回放，填入任意模型密钥或连接本地 Ollama 后自动无缝切入真实流式推理。
- **暗夜午夜墨黑 / 暖纸日间双主题与完整双向中英切换**：首次打开默认英文并持久化用户切换偏好，内置 Framer Motion 共享元素弹簧过渡与全局 `Cmd/Ctrl+K` 命令面板。
- **编辑级阅读器与定制主题 Mermaid**：支持衬线排版韵律、顶部阅读进度条、`highlight.js` 代码高亮、与深浅双主题深度融合的 `theme: 'base'` **Mermaid SVG** 架构图（支持点击全屏灯箱缩放），以及严格隔离的 HTML 产物预览沙箱（`sandbox="allow-scripts"`，严禁同源权限）。
- **完整日常重度工作台操作**：支持图片与文本/代码附件上传、流式回复即时中止（`POST /api/threads/{id}/cancel`）、重新生成、分支线程重命名与删除、L1 记忆原子增删改与免疫遗忘固定、L3 热记忆实时编辑与字符预算提示、定时任务手动立即触发与启停开关、Lazy MCP 服务增删改与工具探测、以及本地技能浏览。
- **默认去术语化 + 开发者 X-Ray 开关**：主视图使用清晰直观的自然语言呈现；点击左侧 **开发者透视（眼睛图标）** 即可展开每轮四路 `RRF` 打分细项、`nova://` URI、Token 审计与 Prompt Cache 命中率。

### 4. 内核沙箱、污点门控与高可靠多端投递
- **Linux Landlock LSM + 跨平台 `PolicyEngine`**：通过内核级只读禁区（`sandbox.readonly_zones`）与禁止路径保护同机部署的个人网站或生产服务。
- **`taintgate` 污点升级**：单轮对话摄入外部网页正文后，后续本地写入与外部副作用自动升级为人工审批（HITL），在工作台实时确认。
- **统一主时间线与 `DeliveryRouter`**：Web Studio、Telegram（支持 Telegram Mini App `initData` HMAC 验签）与微信 iLink 共享同一条主时间线；长文自动归档至阅读中心并下发短摘要深链，微信令牌失效时即时切流至 Telegram 并在下次对话合并补发单条摘要。
- **三泳道持久化调度器（`nova-scheduler`）**：SQLite 持久化 `interactive` / `cron` / `sleep` 三条隔离泳道，原生支持 `SILENT_OK` 静默丢弃、夜间静默窗口延迟、确定性 0-Token 巡检与 `foresight` 到期单次唤醒。

---

## 快速开始

### 方式一：下载后直接双击启动（零命令行）

1. 前往 [**GitHub Releases**](https://github.com/zealxz/nova/releases/latest) 下载对应系统的预编译包并解压出 `nova`。
2. **直接双击 `nova`**（或无参数运行 `./nova`）：Nova 会自动初始化 `~/.nova`、自动选择本机空闲端口并拉起默认浏览器进入 **Nova Studio**。
3. 在界面点击 **导入 ChatGPT / Claude**，直接拖入旧聊天记录或运行内置 2 年样本体验活记忆星图。

### 方式二：一键安装脚本（Linux x86_64 与 macOS Apple Silicon）

自动拉取最新 Release 预编译包并校验 SHA-256 哈希，安装至 `~/.local/bin/nova`：

```bash
curl -fsSL https://raw.githubusercontent.com/zealxz/nova/main/scripts/install.sh | sh
nova import conversations.json   # 可选：通过命令行直接导入 ChatGPT / Claude 历史记录
```

初始化独立数据目录（`~/.nova`）并启动内置交互演示数据：

```bash
nova init --seed-demo
nova doctor
nova serve --bind 127.0.0.1:18780 --seed-demo
```

浏览器打开 **`http://127.0.0.1:18780/hub/`** 即可交互体验活体记忆图谱与全功能工作台，或在 **设置 -> 模型配置** 中填入你的任意模型 API Key 开始真实对话。

### 方式二：Docker Compose

```bash
git clone https://github.com/zealxz/nova.git
cd nova
docker compose up -d
```

访问 **`http://127.0.0.1:18780/hub/`**，所有持久化记忆与配置保存在挂载至 `/data` 的 `nova_home` 数据卷中。

### 方式三：从源码构建

前置依赖：**Rust 1.88+（Edition 2024）** 与 **Node.js 20+**（仅前端打包阶段需要，运行产物无需 Node.js）。

```bash
git clone https://github.com/zealxz/nova.git
cd nova
cd web && npm install && npm run build && cd ..
cargo build --release -p nova-cli

./target/release/nova --home ./demo-home init --seed-demo
./target/release/nova --home ./demo-home serve --bind 127.0.0.1:18780 --seed-demo
```

### 运行可复现记忆评测与只读迁移

```bash
# 运行严格 6 场景记忆召回评测
nova bench memory --dataset benchmarks/memory_eval_dataset.json --strict

# 只读导入现有 Hermes 资产（完整保留人格、life_index 与解耦技能，自动跳过交易专属技能）
nova migrate --from-hermes ~/.hermes --dry-run
nova migrate --from-hermes ~/.hermes
```

---

## 仓库目录结构

```text
nova/
├── crates/
│   ├── nova-core/         # 配置、密钥脱敏、稳定前缀、LCM DAG 压缩、多供应商热重载路由、OTel 追踪
│   ├── nova-memory/       # 四层双时态 SQLite + sqlite-vec 引擎、四路 RRF 召回、Reflect、迁移与只读 MCP
│   ├── nova-sandbox/      # Linux Landlock LSM 驱动、PolicyEngine 路径守卫、taintgate 人工审批门控
│   ├── nova-tools/        # Markdown SKILL.md 加载器、纯 Rust 网页抽取级联、两阶段懒加载 MCP 池
│   ├── nova-scheduler/    # 三泳道 SQLite 持久化调度器、SILENT_OK、夜间静默与 foresight 唤醒
│   ├── nova-channels/     # 微信 iLink、Telegram Bot/TMA、DeliveryRouter 状态机与内嵌 Axum Web Studio
│   └── nova-cli/          # 单二进制 CLI 入口（init / doctor / serve / memory / migrate / bench / mcp-memory）
├── web/                   # Nova Studio 前端（React 19 + TypeScript + Tailwind CSS + Framer Motion + Mermaid + highlight.js）
├── site/                  # 零 API Key 可交互 GitHub Pages 演示页（https://zealxz.github.io/nova/）
├── benchmarks/            # 可复现记忆评测数据集（memory_eval_dataset.json）
├── scripts/               # 含 SHA-256 校验的 POSIX 一键安装脚本（install.sh）
├── skills-examples/       # 公开脱敏示例技能（deep-research / personal-kb / thinking-partner）
├── docs/                  # 架构文档与实机高分辨率工作台截图
└── .github/workflows/     # 多系统 CI（Ubuntu + macOS）、GitHub Pages 自动部署与跨平台 Release 流水线
```

详细模块依赖与 `NOVA_HOME` 目录隔离说明请参阅 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)。

---

## 隐私隔离与安全边界

- **物理数据隔离**：全部密钥、SQLite 记忆库、人格设定与归档产物严格存放在 `NOVA_HOME`（默认 `~/.nova`，`0700`）与 `~/.nova/.env`（`0600`），与代码仓库完全物理隔离。
- **密钥零泄露**：所有敏感凭据经 `SecretString` 包装并在日志输出中强制脱敏，绝不向浏览器前端返回明文密钥。
- 安全报告与最小权限配置请参阅 [SECURITY.md](SECURITY.md)，贡献规范请参阅 [CONTRIBUTING.md](CONTRIBUTING.md)。

## License

[MIT](LICENSE)
