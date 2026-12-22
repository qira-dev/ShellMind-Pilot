# M7 — Release Hardening, Supply Chain & Verification Audit

**Project:** ShellMind Pilot (`smp`)
**Version:** `2.0.2`
**Branch:** `main`
**Baseline Commit (pre-report):** `e3c2883` (`feat(m6): feature-gated pure-Rust voice pipeline, RMS VAD, and barge-in kill-switch wiring`)
**Date:** 2026-12-22

---

## 1. Milestone Completion Summary (M0–M6)

| Milestone | Commit | Scope | Status |
|---|---|---|---|
| **M0** | `f1d97e2` | Workspace `Cargo.toml`, 12 `smp-*` skeleton crates, MIT license, static vendored audit (`docs/audits/m0-vendored-static-audit.md`), 3-OS GitHub Actions CI | Completed (local green) |
| **M1** | `58ee45c`, `047638e` | Headless core (`smp-proto`, `smp-db`, `smp-policy`, `smp-grammar`, `smp-daemon`), `SmpPaths` isolation, `SQLite` WAL + hash-chained `audit_events`, secret redaction, `rusqlite` upgraded to `0.41.1` | Completed, CI 5/5 green (`50903348673`) |
| **M2** | `5157537` | `smp-kill`: dedicated OS thread `Esc×2` kill-switch (`<5 ms`), monotonic detector, `Q076` Wayland fail-closed guard, panic hook | Completed, Format/Linux/Windows green |
| **M3** | `4a51d74` | `smp-brain`: TOML profile loader, `cli_harness` (argv-only, env allowlist, output cap), BYOK HTTP (`rustls-tls`, redirect-origin guard), compact A11y serializer, atomic `TokenBudget` | Completed, local green |
| **M4** | `e1043bc` | `smp-kernel`: `KernelError` over exact `VisionError` (`Q004`), `catch_unwind` isolation (`Q140`), OCR anomaly filter (`Q074`), bounded `UndoJournal` (`Q158–Q162`), `ClipboardGuard` (`Q148–Q152`), SHA-256 `SignedPlaybook` (`Q052`, `Q054`), `ActionKernel` | Completed, local green |
| **M5** | `7ac7f8c` | `smp-overlay` (`OverlayBackend`, frame cap), `smp-ui` (`Wgpu` + `TinySkiaCpuFallback`, `400 ms` confirm debounce `Q104`, crash-deny `Q009`, `remote_transmitting` `Q147`), `smp-app` (`smp` CLI: `--version`, `status`, `doctor`, `parse`, `serve-mcp` loopback guard `Q068`, `uninstall` `Q179`) | Completed, local green |
| **M6** | `e3c2883` | `smp-voice`: feature-gated pure-Rust pipeline (`default = []`, `external-stt = []`, `Q106`), allocation-free `RmsVad`, `VoicePipeline` barge-in wired to `KillSwitch::trigger_abort` | Completed, Format/Linux green |

---

## 2. Local Verification Gate Results

Executed against the workspace at `e3c2883`:

- **`cargo fmt --all -- --check`:** PASS
- **`cargo clippy --workspace --all-targets -- -D warnings`:** PASS
- **`cargo test --workspace`:** **111 passed, 0 failed**
  - Vendored crates (66 tests):
    - `shellmind-core`: 18
    - `shellmind-platform`: 1
    - `shellmind-platform-linux`: 8
    - `shellmind-platform-macos`: 5
    - `shellmind-platform-windows`: 3
    - `shellmind-vision`: 24 unit + 7 golden
  - `smp-*` crates (45 tests):
    - `smp-app`: 2
    - `smp-brain`: 6
    - `smp-daemon`: 1
    - `smp-db`: 4
    - `smp-grammar`: 3
    - `smp-kernel`: 7
    - `smp-kill`: 4
    - `smp-overlay`: 3
    - `smp-policy`: 5
    - `smp-proto`: 5
    - `smp-ui`: 3
    - `smp-voice`: 2
- **Safety Invariants:**
  - All 12 `smp-*` crates enforce `#![forbid(unsafe_code)]` and `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]` in production code.
  - `AppPaths::resolve()` remains confined strictly to immutable vendored `crates/shellmind-platform-linux/src/portal_input.rs:378` (never called from `smp-*`).
  - Zero telemetry emitted (`Q181`).
  - `--no-default-features` build of `smp-voice` keeps zero C++/audio symbols (`Q106`).

---

## 3. Supply-Chain & Advisory Verification

- **`cargo deny check`:** PASS (`advisories ok, bans ok, licenses ok, sources ok`).
  - Non-blocking warnings remain for duplicate transitive crate versions and an unused `Unicode-DFS-2016` license entry in `deny.toml`.
- **Resolved Vulnerability:**
  - `RUSTSEC-2026-0459` / `CVE-2026-119375` in `libsqlite3-sys 0.33.0` (pulled via `rusqlite 0.35.0`).
  - Remediated in `58ee45c` by upgrading root `Cargo.toml` to `rusqlite = { version = "0.41", features = ["bundled"] }` (`rusqlite v0.41.1`, `libsqlite3-sys v0.39.1`).

---

## 4. CI Matrix Status (`.github/workflows/ci.yml`)

The repository runs a consolidated 5-job workflow covering **all 6 target triples**:
1. `Format` (`ubuntu-latest`)
2. `Supply Chain & SBOM` (`cargo deny check` + `cargo metadata` SBOM artifact, `Q182`)
3. `Linux x86_64 (+ aarch64 check)` (`x86_64-unknown-linux-gnu` test + `aarch64-unknown-linux-gnu` pure-Rust check)
4. `Windows x86_64 (+ aarch64 check)` (`x86_64-pc-windows-msvc` test + `aarch64-pc-windows-msvc` check)
5. `macOS arm64 (+ x86_64 check)` (`aarch64-apple-darwin` test + `x86_64-apple-darwin` check in one runner job to avoid duplicate macOS queue timeouts)

Verified green baseline before v2.0.2 bump:
- Run `50905775956` (`e7c9660`, M7): **5/5 jobs passed**.
- Local `smp-app` supports `smp doctor --export-bundle <path>` with atomic write (`0600` on Unix).
- Local `smp-policy` exposes `KeyringBackend` and `select_platform_keyring_backend()`.

---

## 5. Honest Deferred / Empirical Items (Not Claimed Complete)

To preserve strict factual accuracy per the roadmap exit-gate rule, the following platform-native and empirical items are **not** yet implemented or verified and remain open for follow-up hardening before public v1.0 tagging:

1. **Native OS Keyring Backend:** `SecretStore` currently provides `MemorySecretStore` and `UnavailableKeyringStore`; platform keyring backends (Secret Service, Windows Credential Manager, macOS Keychain) are not yet wired.
2. **Windows Named Pipe Listener:** `smp-daemon` implements Unix domain sockets with peer credential checks; the Windows Named Pipe listener with owner SDDL DACL is deferred.
3. **Live `iced` GPU Rendering & Bengali/RTL Shaping (`Q175`):** State machine and fallback enums exist in `smp-ui`, but real GPU/CPU rendering and Bengali/RTL shaping empirical tests have not been executed.
4. **Real Bengali/Arabic/RTL OCR Benchmark (`Q037`):** Golden benchmark comparing `ONNX PP-OCR`, `Tesseract`, `Apple Vision`, and `WinRT OCR` is deferred.
5. **Voice Audio Capture (`cpal`) & External STT:** `smp-voice` provides the pure-Rust VAD and barge-in wiring behind feature gates; live `cpal` capture and external STT backend integration are deferred.
6. **6-Target CI Runners & Release Packaging:** `aarch64` Linux and `aarch64` Windows CI runners, RHEL 9/AlmaLinux 9 glibc floor verification, offline-first OCR packaging with SBOM (`Q182`), signed binaries, and `smp doctor --export-bundle` remain to be wired.
