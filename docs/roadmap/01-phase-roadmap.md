# ShellMind Pilot (`smp`) — Phase Roadmap v1.1 (Audit-Locked)

**Status:** **LOCKED** (`d1.3-ultra` Round 1 + Round 2 complete: `182` questions, `chain_ok: true`, `seq 10–14`).
**Rule:** No phase advances until every exit gate passes on real tests (no skipped checks, no mocked-only platform claims).

---

## M0 — Static Vendored Audit & Workspace Foundation
- Static audit of all `76` vendored `unwrap`/`expect` sites (test vs production) and `107` `unsafe` lines (`macos: 66`, `windows: 41`).
- Verify `SmpPaths` isolation (`never` calls `shellmind_core::AppPaths::resolve()`).
- Create root `Cargo.toml` integrating the 6 immutable vendored `shellmind-*` crates + 12 `smp-*` skeleton crates (`#![forbid(unsafe_code)]` + `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]` where applicable).
- **Exit Gate:** `cargo check --workspace` green; `cargo clippy --workspace --all-targets -- -D warnings` clean; `unsafe` confined strictly to FFI modules.

## M1 — Headless Core (`smp-proto`, `smp-db`, `smp-policy`, `smp-grammar`, `smp-daemon`)
- Single-instance atomic lock, versioned IPC (UDS `0600` + `SO_PEERCRED` / Win Named Pipe owner SDDL DACL + session CSPRNG token), bounded binary/SHM side-channel descriptor (`Q020`).
- `SmpPaths` + isolated OCR model cache (`Q124`) + `SQLite` WAL (`0600` on create, `foreign_keys=ON`, `trusted_schema=OFF`) + hash-chained `audit_events` (`seq` + monotonic `run_offset_ms` + `ts_utc`).
- Fail-closed stop on `SQLITE_FULL`/DB corruption (`Q091`).
- `smp-policy` blocklist, multilingual confirm gates, PII/secret redaction (`Q143–Q146`), OS Keyring wrapper, anti-self-click dialog exclusion (`Q072`).
- `smp-grammar` `<1 ms` parser + reversible `undo last action`.
- **Exit Gate:** `smp-grammar` p99 `< 1 ms`; hash-chain tamper test detects 1-byte edit/reorder/delete; zero plaintext secrets in DB/logs; IPC rejects spoofed/oversized frames.

## M2 — Kill-Switch & Safety Kernel (`smp-kill`)
- Dedicated high-priority `Esc×2` thread using monotonic `std::time::Instant` (`<5 ms` budget), independent of Tokio/UI/LLM.
- Linux (`evdev`/XInput2), Windows (`WH_KEYBOARD_LL` lock-free), macOS (`CGEventTap` auto-reenable on timeout).
- Wayland without `evdev` and without X11 fallback refuses `drive` mode (`Q076`, `Fail-Closed`).
- Panic hook + `InputGuard` release guarantee.
- **Exit Gate:** Emergency abort `<5 ms` under simulated Tokio deadlock; zero stuck modifier keys; compile-verified on Win/macOS targets.

## M3 — Universal Brain Layer (`smp-brain`)
- Vendor-agnostic `BrainProvider` trait + TOML profile loader.
- Generic `cli_harness` (argv-only, no shell, env scrubbing, process-group kill / Win `JobObject`, stdout/stderr byte cap, stdin EOF close).
- BYOK adapters (`openai_compat`, `anthropic`, `gemini`, `rustls-tls`, no cross-origin auth redirect) + `local_http` (`127.0.0.1` default guard).
- `privacy_mode` default `a11y_only` + compact A11y serializer (`~85–90%` token reduction) + per-task token/cost cap.
- **Exit Gate:** Mock CLI harness + mock HTTP streaming + redirect-strip + cancellation-tree-kill tests all green.

## M4 — Transactional Action Kernel (`smp-kernel`)
- Wrapped domain error enum over `VisionError` (`Q004`) + `catch_unwind` isolation (`Q140`).
- Strict `L0 → L1 → L2 → L3 (Fail-Closed)` loop, `Pre-State → Policy → Confirm → Execute → Post-State Verify`, bounded retry (`<= 2`), non-idempotent double-click guard.
- `reject_busy` default (`Q153`), serial desktop input mutex, human-takes-priority auto-pause (`Q156`), fresh re-decide on stale `@eN` (`Q046`), OCR anomaly filter + policy (`Q074`).
- Clipboard snapshot/restore/conceal (`Q148–Q152`) + bounded undo journal (`Q158–Q162`).
- Learned Playbooks: downgrade to L2/brain verify on mismatch (`Q052`), signed policy-gated import/export (`Q054`).
- **Empirical Gate (`Q037`):** Golden benchmark of Bengali/Arabic/RTL OCR routing (`ONNX PP-OCR` vs `Tesseract` vs `Apple Vision` vs `WinRT OCR`).
- **Exit Gate:** Deterministic `MockPlatformBackend` suite passes drift, stale-ref, prompt-injection, clipboard-restore, panic-isolation, and `<50 ms` playbook replay tests.

## M5 — Native UI & Separate-Process Overlay (`smp-ui`, `smp-overlay`, `smp-app`)
- Separate-process OS-native `smp-overlay` (`Q013`): Win32 layered, macOS `NSWindow`, Linux `wlroots`/`KWin` `wlr-layer-shell`, X11 XFixes, GNOME Wayland floating-pill + SNI tray fallback.
- `iced` event-driven `smp-ui` (`wgpu` + automatic `tiny-skia` CPU fallback): 0% idle GPU/CPU, remote-transmission indicator (`Q147`), `300–500 ms` confirm-dialog input-arm debounce (`Q104`), accessible roles.
- Confirm-UI crash = auto-deny + task abort (`Q009`).
- Optional `smp-daemon --serve-mcp` strictly on `stdio` or auth-token `127.0.0.1` (`Q068`).
- **Empirical Gate (`Q175`):** Real Bengali/RTL script shaping render test in `iced`.
- **Exit Gate:** Both `wgpu` and forced `tiny-skia` verified; idle daemon `0%` GPU, `< 35 MB` RSS on Linux; FD leak test (`1,000` cycles) flat.

## M6 — Voice Pipeline (`smp-voice`, optional feature)
- `cpal` mic capture, lightweight VAD, external/feature-gated STT (`--no-default-features` keeps core 100% Pure Rust, `Q106`).
- Physical mic release when idle + active capture indicator; barge-in wired to `smp-kill`.
- **Exit Gate:** Push-to-talk + barge-in test; clean `--no-default-features` build with zero C++/audio symbols.

## M7 — 3-OS / Dual-Arch Hardening, Supply Chain & Release
- 6-target CI matrix: Linux `x86_64`/`aarch64` (Ubuntu/Debian/Arch/RHEL 9/AlmaLinux 9 glibc floor), Windows `x86_64`/`aarch64`, macOS `aarch64` (Apple Silicon) **and** `x86_64` (Intel).
- Offline-first OCR packaging, SHA-256 checksums, zip-slip/bomb hardening, SBOM generation (`Q182`), zero telemetry (`Q181`).
- `smp doctor --export-bundle` (redacted), `smp uninstall` (keeps user data unless `--purge`, `Q179`), signed binaries & safe rollback.
- **Exit Gate:** All 6 targets green, `cargo deny` clean, zero P0/P1 findings, reproducible checksums.
