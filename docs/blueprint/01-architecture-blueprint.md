# ShellMind Pilot (`smp`) — Architecture Blueprint v1.1 (Audit-Locked)

**Status:** **LOCKED** after `d1.3-ultra` (`Decision_MCP v0.3.0`) Round 1 + Round 2 forensic audits (`182` zero-duplicate questions; proof ledger `seq 10–14`, `quorum: FULL`, `invariance: true`, `chain_ok: true`, `issues: []`)
**Stack:** 100% Pure Rust (`edition = "2024"`, `rust-version = "1.92"`, zero Python, zero JS, zero WASM, zero WebView; `whisper-rs` strictly optional/external gated per `Q106`)
**License Target:** Open-Core / Apache-2.0 compatible with vendored `ShellMind-Vision` (`v4.0.0`) crates
**Targets:**
- Linux: `x86_64`, `aarch64` (Wayland `wlroots`/KDE/GNOME + X11; Ubuntu, Debian, Arch, RHEL, AlmaLinux)
- Windows: `x86_64`, `aarch64` (Windows 10/11)
- macOS: `aarch64` (Apple Silicon) **and** `x86_64` (Intel)

---

## 1. Product Definition & Non-Goals

`ShellMind Pilot` (`smp`) is a **standalone, native desktop voice + screen automation application** with its own daemon, persistent SQLite database, security kernel, pluggable brain layer, and native GPU UI.

- **It IS:** An OS-level human-equivalent computer-use runtime optimized for deterministic grounding, closed-loop verification, sub-millisecond fast-path execution, privacy-first client-side redaction, and minimal resource footprint.
- **It IS NOT:**
  - An IDE plugin or MCP-only server (`shellmind-mcp` and `shellmind-cli` are excluded).
  - A cloud-locked subscription wrapper or private-token scraper/bypass tool.
  - A claim of "mathematically 0.0000% LLM hallucination" — `smp` guarantees **zero blind action** via architectural determinism and `Fail-Closed` gates.

---

## 2. Process Topology (Split Headless Daemon + Separate Overlay + Thin UI)

Locked per `Q007–Q013`, `Q020`, `Q088`:

```
┌──────────────────────────────────────────────────────────────────────┐
│                         User Session (Non-Root)                      │
│                                                                      │
│  ┌─────────────────────┐   IPC (UDS / Named Pipe)  ┌──────────────┐ │
│  │  smp-daemon         │◄──────────────────────────►│  smp-ui      │ │
│  │  (headless core)    │   framed JSON + session    │  (iced)      │ │
│  │  - 0% idle GPU      │   capability token         │  wgpu +      │ │
│  │  - owns SQLite WAL  │                            │  tiny-skia   │ │
│  │  - owns Kill-Switch │   bounded binary/SHM       └──────────────┘ │
│  │  - owns Input mutex │   side-channel (Q020)                       │
│  └──────────┬──────────┘   ───────────────────────►┌──────────────┐ │
│             ├─────────────────────────────────────►│  smp-overlay │ │
│             │                                      │  (separate   │ │
│             │                                      │   OS proc)   │ │
│             │                                      └──────────────┘ │
│             │  optional (--serve-mcp; Q068)        ┌──────────────┐ │
│             └─────────────────────────────────────►│  MCP Bridge  │ │
│                                                    │ stdio/127.0  │ │
│                                                    │ .0.1 + auth  │ │
│                                                    └──────────────┘ │
└──────────────────────────────────────────────────────────────────────┘
```

- **Crash & Confirm Isolation (`Q009`, `Q013`):** `smp-overlay` runs as a **separate OS process** from `smp-ui`. If `smp-ui` crashes during a high-risk confirmation prompt, `smp-daemon` **auto-denies and aborts** the task (`fail_closed_abort`).
- **IPC Security (`Q014–Q020`):**
  - Linux/macOS: UNIX Domain Socket (`0600`) inside owner-verified `0700` dir (`XDG_RUNTIME_DIR` or safe fallback — never world-writable `/tmp` race), validated with `SO_PEERCRED` / `LOCAL_PEERCRED`.
  - Windows: Named Pipe `\\.\pipe\shellmind-pilot-<sid>` with strict owner-only SDDL DACL.
  - Per-session CSPRNG capability token passed only to spawned `smp-ui`/`smp-overlay`.
  - Control messages: 4-byte LE length-prefixed versioned JSON (`{ v: 1, id, kind, payload }`) with hard max frame cap & read/write timeouts.
  - Large frame/SoM payloads (`Q020`): bounded binary side-channel / SHM (`side_channel_shm`), never base64 over JSON control socket.
- **No Persistent Root Daemon (`Q088`):** `smp-daemon` runs strictly in user space. Persistent root daemon/setuid is explicitly prohibited; Linux `evdev` kill-switch uses optional `udev` `input` group rule only.

---

## 3. Reused `ShellMind-Vision` Core Crates (Immutable Snapshot, `Q001`)

Copied byte-for-byte (SHA-256 verified: `56/56`, `0` mismatches) into `crates/`. Original `~/Work_Project/ShellMind_Vision` is untouched.

| Crate | Verified `unsafe` | Verified `unwrap`/`expect` | Role in `smp` |
|---|---|---|---|
| `shellmind-core` | `0` | `23` | `RefRegistry` (`@eN`, `ElementFingerprint`), `compute_ui_diff`, `SafetyPolicy`, `InputGuard`, `AuditLogger`, `CaptureTransform`, `FrameCache`, `FileOcrCache`, `PASSWORD_MASK` |
| `shellmind-platform` | `0` | `6` | `PlatformBackend`, `AccessibilityProvider`, `InputInjector`, `ScreenCapturer`, `WindowManager`, `MonitorProvider`, `AppLauncher`, `ClipboardProvider`, `NativeOcrEngine`, `MockPlatformBackend` |
| `shellmind-platform-linux` | `0` | `14` | `zbus` AT-SPI2, Wayland Portal + X11 capture, input, wm, monitors |
| `shellmind-platform-macos` | `66` | `4` | `AXUIElement`, `ScreenCaptureKit`, `Quartz`, Apple `Vision` OCR |
| `shellmind-platform-windows` | `41` | `0` | COM UIA, `PrintWindow`/`BitBlt`, WinRT OCR |
| `shellmind-vision` | `0` | `29` | `fuse_tri_layer`, `detect_visual_boxes`, `OcrRouter`, `render_som_overlay`, `preprocess_for_ocr`, `svg` |

**Mandatory Wrapper / Isolation Rules (from Round 2 Code Audit):**
- **`SmpPaths` isolation (`Q123`, `Q124`, `Q127`):** `shellmind-core/src/paths.rs:30` hardcodes `com.ShellMind.ShellMindVision`. `smp` MUST **never** call `AppPaths::resolve()`; it defines `SmpPaths` (`com.ShellMind.ShellMindPilot`) with an **isolated OCR model cache (`isolated_cache`)** and startup guard against writing to repo or `ShellMindVision` dirs.
- **Offline-first OCR supply chain (`Q128–Q132`):** `shellmind-vision/src/ocr/models.rs` hardcodes `www.modelscope.cn`, `onnxruntime v1.20.1`, and `tessdata_fast`. Default mode disables automatic runtime downloads; explicit downloads require hardcoded SHA-256 verification, zip-slip/zip-bomb protections, and optional user mirror/local import.
- **Error wrapping (`Q004`):** `smp-kernel` wraps `VisionError` in a typed domain enum (`Retryable`, `AbortStep`, `FatalSecurity`, `PanicIsolated`).
- **Panic isolation (`Q138–Q142`):** M0 audits all `76` vendored `unwrap`/`expect` sites (test vs runtime); `smp-kernel` wraps vendored calls in `catch_unwind` with emergency `InputGuard` release + redacted audit marker.

---

## 4. New `ShellMind Pilot` Crates (12 Single-Responsibility Crates)

All new `smp-*` crates enforce `#![forbid(unsafe_code)]` (except thin OS-FFI modules in `smp-kill`/`smp-overlay` with mandatory `// SAFETY:` proofs, `Q133–Q134`) and `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]` in production code (`Q139`).

| Crate | Responsibility |
|---|---|
| `smp-proto` | IPC framing, version handshake, capability token types, binary/SHM side-channel descriptor, error codes |
| `smp-db` | `SmpPaths`, `SQLite` WAL (`rusqlite` bundled, `0600` on create, `synchronous=FULL`/`NORMAL`, `foreign_keys=ON`, `trusted_schema=OFF`), hash-chained `audit_events` (monotonic `seq` + `run_offset_ms` + `ts_utc`), `playbooks`, `app_policies`, `brain_profiles`; **stops `drive` on `SQLITE_FULL`/corruption (`Q091`)** |
| `smp-policy` | Capability policy extending `SafetyPolicy`: app blocklist, confirm gates (multilingual + EN), terminal command classifier, anti-self-click exclusion of `smp-ui` confirm window (`Q071–Q072`), **client-side PII/secret redaction & `privacy_mode` (`Q143–Q146`)**, OS Keyring store |
| `smp-kill` | Dedicated high-priority `Esc×2` thread (`std::time::Instant`, `<5 ms` budget), Linux `evdev`/XInput2, Win `WH_KEYBOARD_LL` (lock-free non-blocking), macOS `CGEventTap` (auto-reenable on timeout); **refuses `drive` if Wayland lacks both `evdev` and X11 fallback (`Q076`)** |
| `smp-grammar` | `<1 ms` zero-LLM deterministic parser + reversible `undo last action` command + safe parameterized bindings |
| `smp-brain` | Vendor-agnostic `BrainProvider` trait: `cli_harness` (strict argv-only, env scrubbing, process-group kill / Win `JobObject`, stdout/stderr byte cap), BYOK (`openai_compat`/`anthropic`/`gemini`, no cross-origin auth redirects), `local_http` (`127.0.0.1` default guard), `privacy_mode` default `a11y_only` |
| `smp-kernel` | `L0 → L1 → L2 → L3 (Fail-Closed)` transactional loop (`Pre-State → Policy → Confirm → Execute → Post-State Verify`), serial desktop input mutex, `reject_busy` default (`Q153`), human-takes-priority auto-pause (`Q156`), **fresh re-decide on stale `@eN` (`Q046`)**, **OCR anomaly filter + policy (`Q074`)**, clipboard snapshot/restore/conceal (`Q148–Q152`), reversible undo journal (`Q158–Q162`), playbooks (**downgrade to L2/brain verify on mismatch `Q052`**, **signed policy-gated import/export `Q054`**) |
| `smp-voice` | Optional feature-gated audio (`cpal` + VAD + external/gated STT; `--no-default-features` keeps core 100% Pure Rust, `Q106`), mic physically released when idle, barge-in wired to `smp-kill` |
| `smp-overlay` | Separate-process OS-native click-through overlay: Win32 layered, macOS `NSWindow` (`objc2`), Linux `wlroots`/`KWin` `wlr-layer-shell`, Linux X11 XFixes, GNOME Wayland floating-pill + SNI tray fallback |
| `smp-ui` | Event-driven `iced` (`wgpu` + automatic `tiny-skia` CPU fallback): 0% idle GPU/CPU, remote-transmission indicator (`Q147`), `300–500 ms` confirm-dialog input-arm debounce (`Q104`), accessible roles |
| `smp-daemon` | Non-root daemon (`smp-daemon`), single-instance lock, IPC server, panic hook, optional `--serve-mcp` strictly on `stdio` or auth-token `127.0.0.1` (`Q068`) |
| `smp-app` | Launcher & CLI (`smp`), startup readiness handshake, `smp doctor --export-bundle` (redacted), `smp uninstall` (**keeps user data unless `--purge`**, `Q179`) |

---

## 5. Timing, Concurrency & Monotonicity Invariants (`Q111–Q116`, `Q163–Q167`)
- All deadlines, `Esc×2` double-tap windows, retries, IPC timeouts, and watchdogs use **strictly `std::time::Instant` (monotonic)**, never wall-clock `chrono::Utc::now()`.
- `audit_events` ordering relies on `INTEGER PRIMARY KEY AUTOINCREMENT seq` + SHA-256 hash chain; wall-clock rollbacks (`ts_utc < prev_ts_utc - 60s`) log an informational anomaly without breaking chain verification.
- Sleep/suspend-resume deadline handling (`Q165`, flagged `low` confidence `0.5266`): default to `abort_on_resume` for active `drive` tasks (safer than resuming stale UI clicks), allowing explicit user resume.
- Strict lock ordering hierarchy, bounded `tokio::sync::mpsc` channels only, zero blocking I/O on Tokio async workers, LRU caps on `FrameCache`/`FileOcrCache`.

---

## 6. Pending Empirical Validations & Deferred Decisions (`UNCERTAIN` Items)
Tracked honestly (not guessed):
1. **`Q037` (`0.4942`, M4 gate):** Golden benchmark for Bengali/Arabic/RTL OCR routing (`ONNX PP-OCR` vs `Tesseract` vs `Apple Vision` vs `WinRT OCR`).
2. **`Q175` (`0.5661`, M5 gate):** Real render test of `iced` complex Indic/RTL script shaping (Bengali conjuncts, Arabic BiDi).
3. **`Q169`, `Q170`, `Q171`, `Q176` (optional UX/perf):** `<20%` battery throttling, `5 min` idle STT unload, minimized UI poll pause, config-driven Bengali+English grammar aliases.
