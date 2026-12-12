# Security Policy

## Core Security Invariants

Nova is engineered as a local-first, single-binary personal AI companion with explicit defense-in-depth boundaries:

1. **Code and Privacy Air-Gap**: All personal memory, credentials, chat histories, and host-specific read-only zone configurations live exclusively inside `NOVA_HOME` (default `~/.nova`, mode `0700`). Never commit real keys, tokens, `.env` files, or `.sqlite` databases.
2. **OS Kernel Sandbox (`nova-sandbox`)**: Shell and external tool subprocesses run under `SandboxDriver`:
   - Linux 5.13+ / 6.8+: unprivileged `Landlock LSM` + `PR_SET_NO_NEW_PRIVS` enforcing configured `readonly_zones` at kernel level (writes return `EACCES`).
   - macOS: Seatbelt profile abstraction.
   - Cross-platform fallback: strict canonical-path & policy enforcement when kernel LSM is unavailable, explicitly reported by `nova doctor`.
3. **Turn-Level Provenance Taint Tracking (`taintgate`)**: Any turn that ingests untrusted external payloads (web fetch, external email, third-party files) transitions to `tainted = true`. While tainted, non-read-only mutations and all external side effects (sending email, pushing git, public publishing) automatically escalate to explicit Human-in-the-Loop approval (`ASK`).
4. **Secret Hygiene**: Secret fields are stored via environment variable references or redacted wrappers and never emitted into error messages, traces, or logs.

## Reporting a Vulnerability

Please report security issues privately via GitHub Security Advisories rather than opening a public issue. Include reproduction steps, affected crate/version, and impact scope.
