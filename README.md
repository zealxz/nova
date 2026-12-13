<div align="center">

# Nova

**Start with Nova. One AI that outlives models—and dares to stop you.**

Ignite years of ChatGPT or Claude history locally · Shed outdated habits live as SUPERSEDED · Survive every model swap across 7+ providers · One ~11 MiB double-click private app

[**Experience Nova Awakening (Zero-Key Sandbox)**](https://zealxz.github.io/nova/) · [**Quick Start**](#-quick-start) · [**Architecture**](docs/ARCHITECTURE.md) · [**简体中文**](README_ZH.md)

[![CI](https://github.com/zealxz/nova/actions/workflows/ci.yml/badge.svg)](https://github.com/zealxz/nova/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/zealxz/nova?color=14b8a6)](https://github.com/zealxz/nova/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

</div>

---

Old-gen AI lives in rented cloud chatboxes that flatter every impulse and wipe your context whenever a better model drops. **Nova** gives your personal AI a permanent local rebirth:
- **Ritual I · Ignition (1-Click Local Import)**: Drop ChatGPT/Claude `conversations.json` or Markdown into Nova Studio (or run `nova import conversations.json`). Fast deterministic local extraction (0 bytes uploaded) wakes dormant logs into durable habits, pinned guardrails, and auto-superseded history.
- **Ritual II · Shedding (Live `SUPERSEDED` + Candid Pushback)**: Change your mind mid-chat and watch stale nodes dim into dashed amber `SUPERSEDED` history in `< 1 ms`. Propose something that clashes with a saved allergy, health boundary, or dated postmortem—Nova pulls your receipt and pushes back.
- **Ritual III · Survival (Swap Any Model, Keep Your Soul)**: Hot-switch **GPT-6.3**, **Claude 5.5**, **Gemini 4**, **Z.AI GLM-5.4**, **DeepSeek V4.1**, **OpenRouter**, or **local Ollama** per turn over one unified **Web / WeChat / Telegram** timeline inside a standalone double-click executable (`~10.1 MiB` Win / `~11.8 MiB` Linux, **11.1 MiB active Linux RSS**, OS-kernel **Linux Landlock**).

<p align="center">
  <img src="docs/media/nova-studio-demo.gif" alt="Nova Studio v0.4.1 — Nova Shedding Ring, 1-Click Local Import, Live SUPERSEDED Evolution, and Warm Paper Light Reader" width="100%" />
</p>

<p align="center">
  <img src="docs/media/nova-studio-chat-dark.png" alt="Nova Studio v0.4.1 — Streaming Chat with Candid Pushback & Live Memory Pulse Sync" width="49%" />
  &nbsp;
  <img src="docs/media/nova-studio-brain-dark.png" alt="Nova Studio v0.4.1 — Living Memory Graph with Dashed-Amber SUPERSEDED Evolution" width="49%" />
</p>

<p align="center">
  <img src="docs/media/nova-studio-library-light.png" alt="Nova Studio — Warm Paper Light Editorial Reader with Custom Base-Themed Mermaid" width="72%" />
  &nbsp;
  <img src="docs/media/nova-studio-mobile.png" alt="Nova Studio — Responsive Mobile Neural Glass View" width="24%" />
</p>

---

## Measured Benchmarks (v0.4.1)

Every figure below is measured directly on release builds (`opt-level = "z"`, `lto = "thin"`, `strip = "symbols"`) and live single-VPS deployment (`Ubuntu 24.04`, `2 vCPU / 3.6 GiB RAM`, `Linux 6.8`):

| Metric | Measured Result | Verification Method |
| :--- | :--- | :--- |
| **Linux Runtime Memory (RSS)** | **10.3 MiB idle / 11.1 MiB active** | `ps -o rss` on live `systemd --user` deployment (`nova.service`) |
| **Single Executable Size** (incl. embedded Web Studio + Mermaid + highlight.js + SQLite + `sqlite-vec v0.1.9`) | **~10.1 MiB** (Windows x86_64) / **~11.8 MiB** (Linux x86_64) | `cargo build --release -p nova-cli` |
| **Four-Way Memory Recall Accuracy & Latency** | **6 / 6 (100.0%)**, **p50 < 1 ms**, **p95 < 1 ms** | `nova bench memory --dataset benchmarks/memory_eval_dataset.json --strict` |
| **Idle MCP Daemon Overhead** | **0 processes / 0 MiB** | Two-phase lazy MCP pool (`LazyMcpPool`) with automatic idle reaping |
| **Kernel Filesystem Sandbox** | **`kernel_enforced: true`** (`linux_landlock`) | Verified via `nova doctor` on Linux 6.8 with `PR_SET_NO_NEW_PRIVS` |
| **Automated Test Suite** | **40 / 40 passing**, zero Clippy / fmt warnings | `cargo test --workspace` (real SQLite, ChatGPT/Claude importer, loopback HTTP/SSE, zero mocks) |

---

## Key Capabilities

### 1. Four-Tier Bi-Temporal Memory Pyramid (`nova-memory`)
- **Zero-Keyword-Overlap Semantic Recall**: When you ask *"Any dinner recommendations for a Thai restaurant tonight?"*, Nova traverses its L2 living scene graph (`nova://scenes/...`) and L1 bi-temporal atoms in `< 1 ms` to surface your severe peanut/tree-nut allergy hard constraint (`decay_exempt = true`) — with zero keyword overlap and zero decay over time.
- **Non-Destructive Bi-Temporal Evolution**: Replacing an outdated engineering decision (for example moving from `2025Q4 Python FastAPI` to `2026Q2 Rust Axum + SQLite`) automatically retires the superseded fact from active FTS retrieval while preserving an auditable snapshot in `supersession_log`.
- **4-Signal Parallel Fusion + 0 ms Chitchat Gate**: Casual greetings skip retrieval in `0 ms` with zero prompt bloat. Substantive queries fuse `FTS5 trigram + CJK bigram`, `sqlite-vec` dense vectors (with graceful fallback when no embedding API is configured), 1–2 hop concept graphs, and active `foresight` temporal windows via `RRF × Salience` under a strict token budget.
- **Human-Curated L3 Hot Persona**: `SOUL.md`, `USER.md`, and `MEMORY.md` form a byte-stable prompt prefix to maximize upstream LLM KV Prompt Cache hit rates. Sleep-cycle `Reflect` proposes updates for your explicit approval.
- **Visibility-Scoped Read-Only Memory MCP**: `nova mcp-memory` exposes only `visibility = "shared"` records to external MCP clients while blocking private personal constraints at the SQL query boundary.

### 2. Multi-Provider Model Switching & Zero-Restart Hot Reload (`nova-core`)
- **7 Built-In Provider Templates + Custom OpenAI-Compatible**: Pre-configured presets aligned with current frontier lineups — **OpenAI** (`gpt-6.3-astra`, `gpt-6.2-sol`, `gpt-6.1-terra`, `gpt-6-luna` via native **Responses API** `/v1/responses` or Chat Completions with `max_completion_tokens`), **Anthropic Claude** (`claude-opus-5-5`, `claude-sonnet-5-5`, `claude-haiku-5-5`, `claude-fable-5-2` via **Messages API `2026-10-21`** with adaptive thinking & `output_config.effort`), **Google Gemini** (`gemini-4-hydrogen`, `gemini-4-neon`, `gemini-4-argon`, `gemini-3.8-flash`), **Z.AI / Zhipu GLM** (`glm-5.4`, `glm-5.3`, `glm-5.3-flash`, `glm-5v-turbo`), **DeepSeek** (`deepseek-flash`, `deepseek-v4-pro` with 1M context & vision), **OpenRouter**, **Ollama Local** (`qwen3.8:27b`, `qwen3.5:9b`, `gemma4:12b`, `deepseek-r1:14b`), and any custom OpenAI-compatible gateway.
- **Native SSE Streaming Across All Three Wire Protocols**: Real-time token and reasoning-delta streaming for OpenAI Chat Completions, OpenAI Responses (`response.output_text.delta`), and Anthropic Messages (`thinking_delta` + `text_delta`).
- **Live Settings CRUD & Connection Probe**: Add, edit, test (`Test Connection` with real latency measurement), set default, or remove models directly inside Nova Studio — hot-reloading `TieredModelRouter` in memory with zero restart while keeping API keys strictly isolated inside `~/.nova/.env` (`chmod 600`).

### 3. Flagship Nova Studio Workbench (`web/` embedded via `rust-embed`)
- **Editorial Craft × Neural Glass Canvas**: Full-bleed hero Living Memory Graph rendered with frosted HTML Neural Glass cards (complete untruncated titles, spring-coupled neighbor dragging, clustered trigger pills, and glowing Bezier energy pulses) paired with a sliding Floating Inspector Drawer.
- **Chat × Live Memory Pulse Synchronization**: Every chat turn illuminates the companion right-pane Mini Living Memory Graph in `< 1 ms`. First-run `--seed-demo` works zero-key with real SQLite recall and clearly badged `Demo Preview` streaming before switching seamlessly to live LLM streaming once any key or local Ollama is connected.
- **Obsidian Dark & Warm Paper Light + Instant EN / 中文**: Full bidirectional bilingual localization (defaults to English and persists your preference), Framer Motion spring navigation, and a global `Cmd/Ctrl+K` Command Palette.
- **Editorial Reader & Custom Base-Themed Diagrams**: Full GFM Markdown with serif editorial typography, top reading progress bar, `highlight.js` code blocks, custom `theme: 'base'` **Mermaid SVG** diagrams with click-to-zoom lightbox, and a sandboxed HTML artifact preview (`sandbox="allow-scripts"`, excluding `allow-same-origin`).
- **Complete Daily Workbench**: Multimodal image & text/code file attachments, in-flight stream stop (`POST /api/threads/{id}/cancel`), regenerate, branch thread rename/delete, visual L1 memory CRUD & pinned safeguard toggles, live L3 Markdown editor with character budget bar, Scheduler `Run now` / Enable-Pause controls, visual Lazy MCP CRUD + `Inspect Tools`, and Skills browser.
- **Clean by Default, Deep on Demand**: Primary views speak clear natural language; toggling **Developer X-Ray** (`Eye` icon) reveals per-turn 4-signal `RRF` score breakdowns, `nova://` URIs, token audits, and Prompt Cache hit rates.

### 4. Kernel Sandbox, Taint Gate & Resilient Multi-Channel Delivery
- **Linux Landlock LSM + Cross-Platform `PolicyEngine`**: Enforces kernel-level read-only zones (`sandbox.readonly_zones`) and denied paths (`sandbox.denied_paths`) so Nova can coexist safely on the same VPS as production sites or sensitive bots.
- **`taintgate` Provenance Escalation**: Once external untrusted web content enters a turn, local mutations and outbound side effects automatically escalate to explicit Human-in-the-Loop approval inside Nova Studio.
- **Canonical Main Thread + `DeliveryRouter`**: Unifies Web Studio, Telegram (including Telegram Mini App `initData` HMAC verification), and WeChat iLink into one timeline — archiving long-form reports to Library deep links, falling back instantly to Telegram when WeChat `context_token` expires, and flushing a single atomic digest on the next inbound message.
- **Three-Lane Durable Scheduler (`nova-scheduler`)**: SQLite-backed `interactive` / `cron` / `sleep` lanes supporting `SILENT_OK` suppression, `quiet_hours` deferral, deterministic zero-token health checks, and one-shot `foresight` wakeups.

---

## Quick Start

### Option 1: Double-Click Desktop Launch (Zero Terminal)

1. Download the latest archive for your OS from [**GitHub Releases**](https://github.com/zealxz/nova/releases/latest) and extract `nova`.
2. **Double-click `nova`** (or run `./nova` with no arguments): Nova auto-initializes `~/.nova`, starts on the first open local port, and opens **Nova Studio** in your browser automatically.
3. Click **Import ChatGPT / Claude** inside Nova Studio to bring in your past `conversations.json` or test the built-in 2-year sample.

### Option 2: One-Line Installer (Linux x86_64 & macOS Apple Silicon)

Downloads the latest signed release archive, verifies its SHA-256 checksum, and installs `nova` into `~/.local/bin`:

```bash
curl -fsSL https://raw.githubusercontent.com/zealxz/nova/main/scripts/install.sh | sh
nova import conversations.json   # optional: import ChatGPT/Claude history via CLI
```

Initialize an isolated data directory (`~/.nova`) with the interactive showcase dataset and launch Nova Studio:

```bash
nova init --seed-demo
nova doctor
nova serve --bind 127.0.0.1:18780 --seed-demo
```

Open **`http://127.0.0.1:18780/hub/`** in your browser. You can explore the interactive Living Memory Graph immediately or add your preferred LLM API key inside **Settings -> Models**.

### Option 3: Docker Compose

```bash
git clone https://github.com/zealxz/nova.git
cd nova
docker compose up -d
```

Visit **`http://127.0.0.1:18780/hub/`**. Persistent state is stored in the `nova_home` volume mounted at `/data`.

### Option 4: Build from Source

Prerequisites: **Rust 1.88+ (Edition 2024)** and **Node.js 20+** (build-time only; the compiled `nova` executable has zero runtime dependencies).

```bash
git clone https://github.com/zealxz/nova.git
cd nova
cd web && npm install && npm run build && cd ..
cargo build --release -p nova-cli

./target/release/nova --home ./demo-home init --seed-demo
./target/release/nova --home ./demo-home serve --bind 127.0.0.1:18780 --seed-demo
```

### Reproducible Benchmarks & Read-Only Migration

```bash
# Run the strict 6-scenario memory recall benchmark
nova bench memory --dataset benchmarks/memory_eval_dataset.json --strict

# Dry-run or execute a read-only migration from an existing Hermes installation
nova migrate --from-hermes ~/.hermes --dry-run
nova migrate --from-hermes ~/.hermes
```

---

## Repository Layout

```text
nova/
├── crates/
│   ├── nova-core/         # Config, SecretString, prompt prefix, LCM DAG compaction, hot-reload LLM router, OTel traces
│   ├── nova-memory/       # 4-tier bi-temporal SQLite + sqlite-vec engine, 4-way RRF recall, Reflect, migration, read-only MCP
│   ├── nova-sandbox/      # Linux Landlock LSM driver, PolicyEngine path guards, taintgate HITL escalation
│   ├── nova-tools/        # Markdown SKILL.md loader, pure-Rust web extraction cascade, two-phase LazyMcpPool
│   ├── nova-scheduler/    # 3-lane SQLite durable scheduler, SILENT_OK, quiet_hours, foresight wakeups
│   ├── nova-channels/     # WeChat iLink, Telegram Bot/TMA, DeliveryRouter state machine, embedded Axum Web Studio
│   └── nova-cli/          # Single-binary CLI entrypoint (init / doctor / serve / memory / migrate / bench / mcp-memory)
├── web/                   # Nova Studio frontend (React 19 + TypeScript + Tailwind CSS + Framer Motion + Mermaid + highlight.js)
├── site/                  # Zero-API-key interactive GitHub Pages showcase (https://zealxz.github.io/nova/)
├── benchmarks/            # Reproducible memory evaluation suite (memory_eval_dataset.json)
├── scripts/               # SHA-256 verified POSIX installer (install.sh)
├── skills-examples/       # Sanitized example Markdown skills (deep-research / personal-kb / thinking-partner)
├── docs/                  # Architecture guide & verified Studio screenshots
└── .github/workflows/     # Multi-OS CI (Ubuntu + macOS), GitHub Pages deploy, and release pipeline
```

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the crate dependency graph and `NOVA_HOME` isolation specification.

---

## Privacy & Security

- **Physical Data Isolation**: All credentials, SQLite memories, personas, and archived artifacts live strictly inside `NOVA_HOME` (default `~/.nova`, `0700`) and `~/.nova/.env` (`0600`), physically separated from the source repository.
- **Secret Redaction**: Every credential is wrapped in `SecretString`, redacted in `Debug` / `Display` logs, and never returned to browser clients.
- See [SECURITY.md](SECURITY.md) for vulnerability disclosure and least-privilege hardening guidance, and [CONTRIBUTING.md](CONTRIBUTING.md) for contribution guidelines.

---

## Managed Cloud & 1-on-1 Setup (Optional)

Nova's full self-hosted core is MIT open source and stays free forever. If you prefer zero server setup or hands-on archive migration while Founding Cohort #1 is open:

- **1-on-1 Private Setup & Memory Migration ($99 founding, first 10 spots)**: 30-min remote setup on your own laptop or private VPS, local ChatGPT/Claude archive migration, and WeChat/Telegram + 7-provider routing — [Details & DM Template](https://zealxz.github.io/nova/#founding).
- **Nova Cloud BYOK Waitlist ($9/mo locked founding rate)**: Dedicated isolated 11 MiB 24/7 instance with your own API keys, encrypted vault backups, and always-on multi-channel sync — [Join Founding Waitlist](https://zealxz.github.io/nova/#founding).

## License

[MIT](LICENSE)
