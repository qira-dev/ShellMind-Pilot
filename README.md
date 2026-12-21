# ShellMind Pilot (`smp`)

100% Pure-Rust (`edition = "2024"`, MSRV `1.92`) standalone native desktop voice + screen automation agent.

- **Architecture:** Split headless daemon (`smp-daemon`) + separate OS-native click-through overlay (`smp-overlay`) + event-driven native UI (`smp-ui`, `iced` with `wgpu` + `tiny-skia` CPU fallback).
- **Zero MCP Overhead:** Reuses 6 immutable `ShellMind-Vision` (`v4.0.0`) crates in-process.
- **Vendor-Agnostic Brain:** Generic CLI harness adapter (argv-only), BYOK streaming APIs, local HTTP, and optional `--serve-mcp` bridge (`stdio` or authenticated `127.0.0.1`).
- **Safety:** `L0 → L1 → L2 → L3 (Fail-Closed)` transactional loop, dedicated `Esc×2` kill-switch (`<5 ms`, monotonic `Instant`), RAII `InputGuard`, `SQLite` WAL hash-chained tamper-evident audit log, OS Keyring secret storage, client-side PII/secret redaction.
- **Targets:** Linux (`x86_64`, `aarch64`), Windows (`x86_64`, `aarch64`), macOS (`aarch64` Apple Silicon + `x86_64` Intel).

## Documentation
- Blueprint: `docs/blueprint/01-architecture-blueprint.md` (`v1.1 Audit-Locked`)
- Roadmap: `docs/roadmap/01-phase-roadmap.md` (`M0–M7`)
- Execution Plan: `docs/planning/01-execution-plan.md`
- Forensic Audits (`d1.3-ultra`, `182` zero-duplicate questions): `docs/audits/`

## License
MIT (with vendored `shellmind-*` crates under Apache-2.0 — see `NOTICE.md`)
