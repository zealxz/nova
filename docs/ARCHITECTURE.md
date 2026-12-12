# Nova Architecture Guide

Nova is a self-hosted, single-binary personal AI companion written in Rust 2024. It unifies a four-tier bi-temporal memory engine, a kernel-enforced execution sandbox, a two-phase lazy MCP client pool, a multi-channel delivery state machine, and an embedded interactive Web Studio PWA inside one lightweight executable.

## 1. Design Principles

1. **Single-Binary Low-Footprint Runtime**: Target ~10–15 MiB idle RSS on a 2 vCPU / 3.6 GiB VPS with zero Python or Node.js runtime dependencies in production.
2. **Immutable Hot Prefix for Prompt Cache Efficiency**: `SOUL.md`, `USER.md`, and `MEMORY.md` stay concise and static across turns so upstream reasoning models (such as Z.AI `glm-5.4` with preserved `reasoning_content`) achieve high KV cache hit rates. Dynamic recalled memory attaches ephemerally right before the current user turn.
3. **Human-Inspectable Four-Tier Memory (`nova-memory`)**:
   - **L0 Episodic**: lossless SQLite transcripts (`messages`) and DAG compaction archive (`context_dag_nodes`).
   - **L1 Bi-Temporal Atoms + Structured Domain Tables**: typed atoms (`fact`, `constraint`, `preference`, `experience`, `foresight`) and 8 structured tables (`media`, `products`, `places`, `preferences`, `projects`, `decisions`, `fables`, `notes`) with `valid_from`, `valid_to`, `recorded_at`, `superseded_by`, `salience`, `decay_exempt`, `visibility`, `provenance_json`, and `supersession_log`.
   - **L2 Living Scenes (`memory_scenes` + `memory_edges`)**: coherent thematic cards addressed by `nova://` URIs with three disclosure levels (`abstract` -> `overview` -> `detail`).
   - **L3 Hot Persona**: human-owned Markdown files updated solely through explicit review proposals.
4. **Defense-in-Depth Safety (`nova-sandbox`)**:
   - OS kernel read-only enforcement via Linux `Landlock LSM` + `PR_SET_NO_NEW_PRIVS` (and cross-platform `SandboxDriver` abstractions).
   - Turn-level provenance taint tracking (`taintgate`): once untrusted external payloads enter a turn, sensitive mutations and external side effects automatically escalate to explicit Human-in-the-Loop approval (`ASK`).
5. **Resilient Multi-Channel Delivery (`nova-channels`)**:
   - Canonical Main Thread shared across WeChat iLink, Telegram, and Nova Studio Web PWA, plus explicit branch threads (`/new`).
   - Built-in `DeliveryRouter` state machine handling long-form archiving to PWA deep links, instant Telegram fallback when WeChat `context_token` expires, and atomic single-digest flushing upon the next inbound WeChat message.
6. **Restrained High-SNR Proactivity (`nova-scheduler`)**:
   - SQLite durable job queue with three isolated execution lanes (`interactive`, `cron`, `sleep`).
   - Native `SILENT_OK` zero-noise drop, `quiet_hours` deferral, deterministic zero-token health checks, and memory `foresight` one-shot wakeups.

## 2. Crate Dependency Graph

```mermaid
flowchart LR
    CLI["nova-cli"] --> CH["nova-channels"]
    CLI --> SCH["nova-scheduler"]
    CLI --> TOOLS["nova-tools"]
    CLI --> MEM["nova-memory"]
    CLI --> CORE["nova-core"]
    CH --> CORE
    CH --> MEM
    CH --> TOOLS
    SCH --> CORE
    SCH --> MEM
    SCH --> CH
    TOOLS --> CORE
    TOOLS --> MEM
    TOOLS --> SBX["nova-sandbox"]
    MEM --> CORE
```

## 3. Data & Privacy Boundary (`NOVA_HOME`)

All user data stays outside the repository inside `NOVA_HOME` (default `~/.nova`, `0700`):

```text
~/.nova/
├── config.toml           # Non-secret runtime configuration
├── .env                  # Credentials and tokens (chmod 600)
├── SOUL.md               # Identity and hard boundaries
├── USER.md               # Concise human-curated profile
├── MEMORY.md             # Concise system & topic index
├── nova_memory.sqlite    # Unified WAL database (L0-L2, traces, scheduler, delivery state)
├── skills/               # Local Markdown skills
└── artifacts/            # Archived long-form reports, diagrams, and spilled tool outputs
```
