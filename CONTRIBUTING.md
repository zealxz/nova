# Contributing to Nova

## Workspace Layout

Nova is a Rust 2024 Cargo Workspace paired with an embedded TypeScript Web Studio PWA (`web/`) and a standalone GitHub Pages showcase (`site/`).

- `crates/nova-core`: domain types, multi-provider LLM wire normalization, Prompt Cache builder, lossless DAG context compaction, local OTel SQLite tracing.
- `crates/nova-memory`: L0–L3 bi-temporal hybrid memory engine (`rusqlite` + `sqlite-vec` + FTS5 trigram), `Retain/Recall/Reflect`, Ebbinghaus salience decay, Hermes read-only importer, optional local ACL MCP server.
- `crates/nova-sandbox`: `SandboxDriver` (`Landlock` / `PR_SET_NO_NEW_PRIVS` / cross-platform policy guard) and `taintgate` turn provenance tracking.
- `crates/nova-tools`: native tools, two-phase lazy `rmcp` process pool, `dom_smoothie` + `htmd` + SearXNG + Jina Reader web cascade, Markdown skill loader.
- `crates/nova-channels`: WeChat iLink adapter, Telegram Bot/Mini App adapter, `DeliveryRouter` state machine, Axum + `rust-embed` Nova Studio server with AG-UI resumable SSE.
- `crates/nova-scheduler`: SQLite durable job queue, three-lane executor (`interactive`/`cron`/`sleep`), `SILENT_OK`, `quiet_hours`, and `foresight` wakeups.
- `crates/nova-cli`: single binary entrypoint (`serve`, `init`, `doctor`, `bench`, `migrate`, `memory`).

## Local Checks

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p nova-cli -- bench memory
```

## Privacy Guardrail

Never include personal prompts, private paths, real chat IDs, API keys, or local `.sqlite` snapshots in commits or test fixtures. All tests and benchmarks must use synthetic, anonymized data.
