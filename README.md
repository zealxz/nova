<div align="center">

# Nova

**A ~11 MiB single-binary local bi-temporal AI memory vault — keep a non-destructive timeline of your habits, decisions, and guardrails across every model switch.**

Local SQLite + `sqlite-vec` memory · Non-destructive `SUPERSEDED` history · Lossless ChatGPT/Claude archive + opt-in LLM extraction · Read-only `nova mcp-memory` for external coding agents

[**Interactive Browser Preview**](https://zealxz.github.io/nova/) · [**Quick Start**](#quick-start) · [**Architecture**](docs/ARCHITECTURE.md) · [**简体中文**](README_ZH.md)

[![CI](https://github.com/zealxz/nova/actions/workflows/ci.yml/badge.svg)](https://github.com/zealxz/nova/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/zealxz/nova?color=14b8a6)](https://github.com/zealxz/nova/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

</div>

---

Every time a better model drops, vendor-locked chat histories stay behind—and flat Markdown memory files either go stale silently or wipe out your past reasoning when overwritten. **Nova** puts your personal memory into one standalone Rust executable with an embedded Web Studio:

- **Non-Destructive Bi-Temporal Timeline**: Preferences, facts, and decisions track `valid_from`, `valid_to`, and `superseded_by` inside `~/.nova/nova_memory.sqlite`. When your preference changes, the older entry retires from active FTS retrieval and moves into `supersession_log` instead of disappearing or contradicting your current rule. Hard constraints (`kind = constraint`, `decay_exempt = true`) stay strictly additive—adding a new allergy or safety rule never overwrites an existing one.
- **Two-Stage ChatGPT / Claude / Markdown Import**:
  - **Stage 1 (100% local, zero API calls)**: Parses ChatGPT active `current_node -> parent` branches (skipping abandoned regenerations), Claude exports, or Markdown/text notes, archiving every valid user turn losslessly into SQLite L0 + FTS5 full-text search in a single transaction.
  - **Stage 2 (opt-in)**: Run your configured model or local Ollama (`--llm-extract` or the Studio checkbox, with upfront token estimation) over recent user turns to extract structured L1 memories.
- **Cross-Model Continuity + Scoped `nova mcp-memory`**: Switch between **OpenAI**, **Anthropic Claude**, **Google Gemini**, **Z.AI GLM**, **DeepSeek**, **OpenRouter**, or **local Ollama** per turn without losing your vault. Toggle individual memories between `Private` (default) and `Shared`, then connect external coding agents (Claude Code, Codex, Cursor) via `nova mcp-memory` to read **only** `visibility = "shared"` records over stdio JSON-RPC.
- **Single-Binary Low Footprint**: Compiles Rust 2024 + bundled SQLite + `sqlite-vec` + embedded React 19 Web Studio into one ~10–12 MiB executable with zero Node.js or Python runtime dependencies.

<p align="center">
  <img src="docs/media/nova-studio-demo.gif" alt="Nova Studio — Living Memory Graph, Local Import, Bi-Temporal SUPERSEDED Evolution, and Warm Paper Light Reader" width="100%" />
</p>

<p align="center">
  <img src="docs/media/nova-studio-chat-dark.png" alt="Nova Studio — Streaming Chat & Real-Time Memory Pulse Sync" width="49%" />
  &nbsp;
  <img src="docs/media/nova-studio-brain-dark.png" alt="Nova Studio — Living Memory Graph with Dashed-Amber SUPERSEDED Evolution" width="49%" />
</p>

<p align="center">
  <img src="docs/media/nova-studio-library-light.png" alt="Nova Studio — Warm Paper Light Reader with Mermaid Diagrams" width="72%" />
  &nbsp;
  <img src="docs/media/nova-studio-mobile.png" alt="Nova Studio — Responsive Mobile View" width="24%" />
</p>

---

## Measured Runtime Footprint (v0.5.0)

Figures below reflect release builds (`opt-level = "z"`, `lto = "thin"`, `strip = "symbols"`) and live single-VPS operation (`Ubuntu 24.04`, `2 vCPU / 3.6 GiB RAM`, `Linux 6.8`):

| Metric | Measured Result | Verification Method |
| :--- | :--- | :--- |
| **Linux Runtime Memory (RSS)** | **10.3 MiB idle / 11.1 MiB active** | `ps -o rss` on `systemd --user` (`nova.service`) |
| **Single Executable Size** (embedded Web Studio + Mermaid + highlight.js + SQLite + `sqlite-vec`) | **~10.4 MiB** (Windows x86_64) / **~11.8 MiB** (Linux x86_64) | `cargo build --release -p nova-cli` |
| **Idle MCP Daemon Overhead** | **0 processes / 0 MiB** | Two-phase lazy MCP pool (`LazyMcpPool`) with idle reaping |
| **Linux Kernel Filesystem Sandbox** | **`kernel_enforced: true`** (`linux_landlock`) | Verified via `nova doctor` on Linux 6.8 (`PR_SET_NO_NEW_PRIVS`) |
| **Workspace Verification** | **51 / 51 tests passing**, zero Clippy / `rustfmt` warnings | `cargo test --workspace` (real SQLite, importer, sandbox policy, loopback HTTP/SSE; zero mocks) |

> **Honest note on recall benchmarks**: Nova includes a deterministic regression harness (`benchmarks/memory_eval_dataset.json`, `nova bench memory --strict`) to verify FTS5 + indexed graph traversal + bi-temporal supersession in CI. Public long-term memory benchmark runs (LongMemEval / LoCoMo subsets) are tracked on the roadmap rather than claiming accuracy percentages from small internal fixtures.

---

## What Works Today vs. Roadmap

| Capability | Status in `v0.5.0` | Notes |
| :--- | :--- | :--- |
| **Four-Tier Bi-Temporal Memory (`L0–L3`)** | Ready | Lossless L0 archive + FTS5, L1 bi-temporal atoms (`supersession_log`), L2 scenes (`nova://`), L3 static `SOUL.md` / `USER.md` / `MEMORY.md` |
| **Embedded Nova Studio Web UI** | Ready | Streaming chat, live memory graph, Private/Shared visibility toggle, L3 editor, Lazy MCP manager, Skills browser, EN/ZH + Dark/Light |
| **Two-Stage History Import** | Ready | Stage 1 lossless local L0 archive (ChatGPT active branch, Claude, Markdown) + opt-in Stage 2 LLM/Ollama extraction with token estimate |
| **Read-Only Shared Memory MCP (`nova mcp-memory`)** | Ready | Exposes strictly `visibility = "shared"` records over JSON-RPC stdio; private constraints & L0 archives are blocked at the SQL boundary |
| **7+ Built-In Model Providers** | Ready | OpenAI Responses & Chat, Anthropic Messages, Gemini, Z.AI GLM, DeepSeek, OpenRouter, Ollama Local, custom OpenAI-compatible |
| **Security & Sandbox Guards** | Ready | Linux Landlock LSM (`Linux 5.13+`), `PolicyEngine` protecting `~/.nova/.env` & SQLite DB, isolated `~/.nova/workspace`, `taintgate` HITL approvals, `Host` header DNS-rebinding guard, mandatory auth on non-loopback binds |
| **WeChat iLink & Telegram Background Polling Daemons** | Roadmap (`v0.6`) | Outbound delivery/state-machine modules exist in `nova-channels`; live inbound polling loops & QR onboarding are planned for the next release |
| **Background Cron Runner & Public Benchmark Suite** | Roadmap (`v0.6`) | Manual scheduler trigger & job store are live in Studio; autonomous daemon loop and LongMemEval/LoCoMo benchmark scripts are next |

---

## Quick Start

### Option 1: Download Pre-Built Binary (Recommended)

> **What to download**: Grab the archive for your OS from [**GitHub Releases**](https://github.com/zealxz/nova/releases/latest) — do **not** download GitHub's auto-generated `Source code` archives unless you plan to compile from source.
> - **Windows x86_64**: `nova-windows-x86_64.zip` (`nova.exe`)
> - **macOS Apple Silicon**: `nova-macos-arm64.tar.gz` (`nova`)
> - **Linux x86_64**: `nova-linux-x86_64.tar.gz` (`nova`)

1. Extract and **double-click `nova` / `nova.exe`** (or run `./nova` with no arguments). Nova initializes `~/.nova`, binds to `127.0.0.1` on the first free port (`18780–18799`), and opens **Nova Studio** in your browser.
   > **macOS first-run Gatekeeper note**: Release binaries are not Apple-notarized. Right-click `nova` → **Open** once, or run `xattr -d com.apple.quarantine ./nova`.
2. Add any API key (or point to local **Ollama**) inside **Settings → Models**, or click **Import History** to archive your ChatGPT/Claude export locally.
3. Want to explore with sample memories first? Run `nova serve --seed-demo --open`, and remove sample records anytime via the **Clear Demo** button or `nova memory purge-demo`.

### Option 2: One-Line Installer (Linux x86_64 & macOS Apple Silicon)

Downloads the latest release archive, verifies its SHA-256 checksum, and installs `nova` into `~/.local/bin`:

```bash
curl -fsSL https://raw.githubusercontent.com/zealxz/nova/main/scripts/install.sh | sh
nova import conversations.json                 # Stage 1: 100% local lossless L0 archive
nova import conversations.json --llm-extract   # Stage 2: optional LLM/Ollama structured extraction
nova doctor
nova serve --open
```

### Option 3: Docker Compose

Binding `0.0.0.0` inside Docker requires setting `NOVA_WEB_PASSWORD` (or `NOVA_WEB_PASSWORD_HASH`) so Web Studio and MCP management endpoints are never exposed unauthenticated:

```bash
git clone https://github.com/zealxz/nova.git
cd nova
NOVA_WEB_PASSWORD="choose-a-strong-password" docker compose up -d
```

Open **`http://127.0.0.1:18780/hub/`**. Persistent state lives in the `nova_data` Docker volume mounted at `/data`.

### Option 4: Connect External Coding Agents (`nova mcp-memory`)

1. Mark any engineering rule or decision as **Shared** in Nova Studio (or via CLI: `nova memory retain --kind constraint --subject "Postgres Indexing" --content "Always use CREATE INDEX CONCURRENTLY" --visibility shared`).
2. Point Claude Code, Codex, or Cursor to the read-only stdio MCP server:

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

### Option 5: Build from Source

Prerequisites: **Rust 1.88+ (Edition 2024)** and **Node.js 20+** (build-time only).

```bash
git clone https://github.com/zealxz/nova.git
cd nova
cd web && npm ci && npm run build && cd ..
cargo build --release -p nova-cli

./target/release/nova --home ./demo-home serve --seed-demo --open
```

---

## Data Flow, Privacy & Security

Be clear about what stays local and what leaves your machine:

- **100% Local on Disk**: All SQLite memories, L0 archived chat logs, FTS5 indexes, credentials (`~/.nova/.env`, mode `0600`), and Stage 1 history imports stay strictly on your own machine inside `NOVA_HOME` (default `~/.nova`, mode `0700`).
- **Model Requests**: Local storage does **not** mean cloud models run offline. When you chat with a cloud model (OpenAI, Anthropic, Gemini, DeepSeek, Z.AI, OpenRouter) or opt in to Stage 2 `--llm-extract`, the active prompt and recalled context for that turn are sent to the provider you configured. Select **local Ollama** if you want full end-to-end offline inference.
- **Hardened Boundaries**:
  - `~/.nova/.env` and `nova_memory.sqlite*` are non-bypassably denied inside `PolicyEngine` for file and shell tools, and tool execution defaults to `~/.nova/workspace`.
  - Non-loopback `--bind` addresses refuse to start unless authentication (`NOVA_WEB_PASSWORD` or `NOVA_WEB_PASSWORD_HASH`) is configured.
  - HTTP `Host` header allowlisting blocks DNS rebinding attacks against local sessions.
  - OS-kernel read-only zones via **Linux Landlock LSM** apply on Linux 5.13+; macOS and Windows rely on `PolicyEngine` path guards and `taintgate` HITL approval prompts.
  - See [SECURITY.md](SECURITY.md) for vulnerability reporting and [CONTRIBUTING.md](CONTRIBUTING.md) for contribution guidelines.

---

## Repository Layout

```text
nova/
├── crates/
│   ├── nova-core/         # Config, SecretString, prompt prefix, LCM DAG compaction, hot-reload LLM router, OTel traces
│   ├── nova-memory/       # 4-tier bi-temporal SQLite + sqlite-vec engine, indexed graph + FTS5 recall, 2-stage importer, read-only MCP
│   ├── nova-sandbox/      # Linux Landlock LSM driver, PolicyEngine path guards, taintgate HITL escalation
│   ├── nova-tools/        # Markdown SKILL.md loader, pure-Rust web extraction cascade, two-phase LazyMcpPool
│   ├── nova-scheduler/    # SQLite durable job store, SILENT_OK, quiet_hours, foresight wakeups
│   ├── nova-channels/     # Embedded Axum Web Studio (Host guard + auth), AgentOrchestrator, DeliveryRouter & IM adapters
│   └── nova-cli/          # Single-binary CLI entrypoint (init / doctor / serve / import / memory / migrate / bench / mcp-memory)
├── web/                   # Nova Studio frontend (React 19 + TypeScript + Tailwind CSS + Framer Motion + Mermaid + highlight.js)
├── site/                  # Zero-key interactive GitHub Pages preview (https://zealxz.github.io/nova/)
├── benchmarks/            # Deterministic CI memory recall regression fixture (memory_eval_dataset.json)
├── scripts/               # SHA-256 verified POSIX installer (install.sh)
├── skills-examples/       # Sanitized example Markdown skills
├── docs/                  # Architecture guide & Studio screenshots
└── .github/workflows/     # CI, GitHub Pages deploy, and Linux / macOS / Windows release pipeline
```

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the crate dependency graph and `NOVA_HOME` directory layout.

## License

[MIT](LICENSE)
