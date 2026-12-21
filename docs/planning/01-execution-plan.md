# ShellMind Pilot (`smp`) — Execution Plan v1.1 (Audit-Locked)

## 1. Verified Workspace & Audit State
- Workspace root: `/home/km-abdullah/Work_Project/ShellMind_Pilot/`
- Vendored crates (immutable snapshot, SHA-256 `56/56`, `0` mismatches, source `~/Work_Project/ShellMind_Vision` untouched):
  - `crates/shellmind-core` (`0` unsafe, `23` unwrap/expect)
  - `crates/shellmind-platform` (`0` unsafe, `6` unwrap/expect)
  - `crates/shellmind-platform-linux` (`0` unsafe, `14` unwrap/expect)
  - `crates/shellmind-platform-macos` (`66` unsafe, `4` unwrap/expect)
  - `crates/shellmind-platform-windows` (`41` unsafe, `0` unwrap/expect)
  - `crates/shellmind-vision` (`0` unsafe, `29` unwrap/expect)
- Reference files: `reference_vision/{Cargo.toml,Cargo.lock,LICENSE,rustfmt.toml,deny.toml}`
- Completed Pre-Code Audits (`d1.3-ultra`, proof ledger `chain_ok: true`, `head_seq = 14`, `0` flips, `0` errors):
  - Round 1 (`Q001–Q122`): `docs/audits/d13-precode-audit-2026-12-22.{md,json}` (`seq 10–12`)
  - Round 2 (`Q123–Q182`): `docs/audits/d13-precode-audit-r2-2026-12-22.{md,json}` (`seq 13–14`)
  - Total: **`182` zero-duplicate forensic questions** (`18` `CONSENSUS` choices, `158` `YES`, `6` `UNCERTAIN`)

---

## 2. Locked Code-Audit Findings (Must Be Enforced in M0–M4)
1. **`shellmind-core/src/paths.rs:30`** hardcodes `com.ShellMind.ShellMindVision` → `smp` uses **`SmpPaths` (`com.ShellMind.ShellMindPilot`)** + **`isolated_cache`** (`Q123–Q124`).
2. **`shellmind-vision/src/ocr/models.rs`** hardcodes `www.modelscope.cn`, `onnxruntime v1.20.1`, `tessdata_fast` → **offline-first**, SHA-256 verified downloads only, mirror/local import, zip-slip/bomb protection (`Q128–Q132`).
3. **`107` vendored `unsafe` lines** (`macos: 66`, `windows: 41`) → `#![forbid(unsafe_code)]` on all non-FFI `smp-*` crates + mandatory `// SAFETY:` proofs in `smp-kill`/`smp-overlay` (`Q133–Q134`).
4. **`76` vendored `unwrap`/`expect` calls** → M0 static triage (test vs runtime) + `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]` in `smp-*` production code + `catch_unwind` guard at `smp-kernel` boundary (`Q138–Q142`).

---

## 3. Target Workspace Layout (M0 Scaffold)
```
ShellMind_Pilot/
├── Cargo.toml
├── deny.toml
├── rustfmt.toml
├── crates/
│   ├── shellmind-core/             # immutable vendored
│   ├── shellmind-platform/         # immutable vendored
│   ├── shellmind-platform-linux/   # immutable vendored
│   ├── shellmind-platform-macos/   # immutable vendored
│   ├── shellmind-platform-windows/ # immutable vendored
│   ├── shellmind-vision/           # immutable vendored
│   ├── smp-proto/
│   ├── smp-db/
│   ├── smp-policy/
│   ├── smp-kill/
│   ├── smp-grammar/
│   ├── smp-brain/
│   ├── smp-kernel/
│   ├── smp-voice/                  # optional feature
│   ├── smp-overlay/                # separate OS process
│   ├── smp-ui/
│   ├── smp-daemon/
│   └── smp-app/
├── docs/
│   ├── blueprint/01-architecture-blueprint.md   # v1.1 Locked
│   ├── roadmap/01-phase-roadmap.md              # v1.1 Locked
│   ├── planning/01-execution-plan.md            # v1.1 Locked
│   ├── planning/02-d13-audit-questions.md       # Q001–Q122
│   ├── planning/03-d13-audit-round2-questions.md # Q123–Q182
│   └── audits/d13-precode-audit*{.md,.json}
└── reference_vision/
```

---

## 4. Dependency Discipline & Performance Budgets
- Pin shared crate versions directly from `reference_vision/Cargo.toml` (`edition = "2024"`, `rust-version = "1.92"`, `tokio 1.44`, `serde 1.0`, `reqwest 0.12` with `rustls-tls`, `parking_lot 0.12`, `thiserror 2.0`, `tracing 0.1`, `zbus 5`, `x11rb 0.13`, `windows 0.58`, `objc2 0.6`).
- New deps only in `smp-*`: `rusqlite` (bundled WAL), `keyring`, `iced` (`wgpu` + `tiny-skia`), `cpal` (voice), optional `whisper-rs` (feature-gated per `Q106`), `evdev` (Linux kill-switch optional).
- Budgets (to be benchmarked, never assumed):
  - `smp-grammar` parse: `< 1 ms` p99
  - `smp-kill` emergency abort: `< 5 ms` (monotonic `Instant`)
  - Verified playbook replay (L0/L1): `< 50 ms` per step
  - Idle `smp-daemon`: `0%` GPU, `< 35 MB` RSS (without STT weights)
  - Compact A11y tree vs raw PNG: `~85–90%` token reduction

---

## 5. Verification Gate Commands (Every Milestone)
```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
```
