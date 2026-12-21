# ShellMind Pilot (`smp`) — Round 2 Forensic Audit Question Bank (`Q123–Q182`)

**Why Round 2 Exists:** Direct inspection of the vendored `ShellMind-Vision` crates uncovered real hard gaps (`AppPaths` collision, `modelscope.cn` / external ONNX CDN URLs, `107` lines of `unsafe`, `76` `unwrap()`/`expect()` calls) plus `8` architectural blind spots not covered in Round 1 (`Q001–Q122`).
**Total Round 2 Questions:** `60` (12 gaps × 5 surgical questions, zero duplicates with Round 1)
**Cumulative Coverage:** `122 + 60 = 182` zero-duplicate forensic questions.

---

## Gap A: `AppPaths` Collision & Multi-Product Isolation (`Q123–Q127`)
- **Q123.** Because `shellmind-core/src/paths.rs:30` hardcodes `ProjectDirs::from("com", "ShellMind", "ShellMindVision")` and `Q001` forbids mutating vendored crates, must `smp-db`/`smp-daemon` define a dedicated `SmpPaths` (`com.ShellMind.ShellMindPilot`) and never invoke `AppPaths::resolve()`?
- **Q124.** Should `smp` share read-only OCR model weights with an existing `ShellMind-Vision` installation (opt-in path) or keep a completely isolated cache dir to avoid version/hash mismatch?
- **Q125.** On Linux, if `XDG_RUNTIME_DIR`, `XDG_STATE_HOME`, and `XDG_CACHE_HOME` are unset (cron/minimal shell/VM), what strict `0700` fallback dir avoids world-writable `/tmp` races?
- **Q126.** On Windows, how does `SmpPaths` avoid colliding with Roaming profile sync or OneDrive-redirected `Documents` for SQLite WAL databases and lock files?
- **Q127.** Should `smp` enforce a startup assertion verifying zero runtime writes ever target the source repository, `ShellMindVision` dirs, or system root trees?

## Gap B: External CDN / Model Supply-Chain (`modelscope.cn`, `onnxruntime`) (`Q128–Q132`)
- **Q128.** `shellmind-vision/src/ocr/models.rs` hardcodes `www.modelscope.cn` (RapidOCR), `github.com/microsoft/onnxruntime/v1.20.1`, and `tessdata_fast`. Should `smp` disable automatic runtime model downloads completely by default (`offline-first`) unless the user explicitly clicks Download?
- **Q129.** Must every downloaded ONNX model, dictionary, and runtime archive be verified against a hardcoded SHA-256 checksum **before** extraction or `dlopen`/loading?
- **Q130.** For enterprise/privacy-strict users who refuse `modelscope.cn`, should `smp` support user-configured HTTPS mirror overrides or local-file import with mandatory hash check?
- **Q131.** When extracting downloaded `.tgz`/`.zip` archives, what protections (no `..` path traversal, no symlink escape, max uncompressed byte cap) prevent zip-slip / zip-bomb attacks?
- **Q132.** Should `smp` ship with a `zero-network-vision` feature mode so users can verify via packet capture that `shellmind-vision` never opens any outbound socket?

## Gap C: Vendored `unsafe` (`107` lines) & FFI Soundness (`Q133–Q137`)
- **Q133.** All `107` vendored `unsafe` lines live exclusively in `shellmind-platform-macos` (`66`) and `shellmind-platform-windows` (`41`); `core`/`platform`/`linux`/`vision` have `0`. Must every `smp-*` crate enforce `#![forbid(unsafe_code)]` except the thin OS-FFI modules of `smp-kill` and `smp-overlay`?
- **Q134.** Must every `unsafe` block in `smp-kill` and `smp-overlay` carry an explicit `// SAFETY:` invariant proof covering null pointers, thread affinity (`Send`/`Sync`), and lifetime bounds?
- **Q135.** On macOS (`objc2` + `AXUIElement` + `CGEventTap`), how do we prevent CoreFoundation retain/release double-free or leak across error early-returns?
- **Q136.** On Windows (`Win32` hooks + `Named Pipe` ACL + `JobObject`), must `unsafe` FFI runs pass AddressSanitizer / Miri (where applicable) or dedicated stress tests on real Windows CI runners?
- **Q137.** When `smp-daemon` loads optional native libraries (`libonnxruntime`), what strict absolute-path & symlink-free check prevents DLL/SO hijacking?

## Gap D: Vendored `unwrap()`/`expect()` Panic Surface (`76` sites) (`Q138–Q142`)
- **Q138.** Vendored crates contain `76` `unwrap()`/`expect()` calls (`core: 23`, `platform: 6`, `linux: 14`, `macos: 4`, `windows: 0`, `vision: 29`). Should M0 run a static audit separating `#[cfg(test)]` from production runtime paths before linking?
- **Q139.** Must all new `smp-*` production crates enforce `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]` (allowing them only inside `#[cfg(test)]`)?
- **Q140.** If a vendored crate panics inside `catch_unwind` at the `smp-kernel` boundary while executing a step, must `InputGuard` still release all held keys/buttons and transition the task to `aborted_panic`?
- **Q141.** Can malformed UTF-8, zero-dimension images, or corrupt SVG input trigger panics in `shellmind-vision` (`29` sites)? Must `smp-kernel` fuzz/validate image bounds before calling `fuse_tri_layer`?
- **Q142.** Should `smp-daemon` install a custom panic hook that logs a redacted crash marker to `audit_events` and triggers emergency `InputGuard` release before exit?

## Gap E: Client-Side PII/Secret Redaction Before Cloud Upload (`Q143–Q147`)
- **Q143.** Before attaching ANY screenshot or SoM image to a cloud BYOK/CLI request, must `smp-policy` auto-mask regions matching A11y password roles (`PASSWORD_MASK`), OTP fields, and user-marked private windows?
- **Q144.** When a window belongs to the blocklist (password manager, banking, crypto wallet), must cloud capture be blocked at **pixel capture time** (never even entering `FrameCache`)?
- **Q145.** Should `smp-brain` expose a per-profile `privacy_mode` (`a11y_only`, `masked_vision`, `full_vision`) defaulting to `a11y_only` so zero pixels ever leave the machine without explicit consent?
- **Q146.** Before sending compact A11y text trees to cloud LLMs, should `smp-policy` run deterministic regex/entropy redaction on apparent API keys, bearer tokens, credit card numbers, and private keys?
- **Q147.** Must `smp-ui` show a clear non-intrusive visual indicator whenever pixels or text are actively transmitted to a remote (non-local) `BrainProvider`?

## Gap F: Clipboard Restoration & Secret-Clipboard History Safety (`Q148–Q152`)
- **Q148.** If `type_text` uses clipboard paste fallback for complex Unicode (Bengali conjuncts, emoji, CJK), must `smp-kernel` snapshot and restore the user's previous clipboard content (text/image/MIME) immediately after paste?
- **Q149.** When pasting text flagged sensitive, must OS clipboard-history suppression flags be set (`ExcludeClipboardContentFromMonitorProcessing` on Windows, `org.nspasteboard.ConcealedType` on macOS, `x-kde-passwordManagerHint` on Linux)?
- **Q150.** What timeout protects clipboard restoration if the target app is slow to read the pasted buffer so `smp` neither drops the typed text nor permanently hijacks the clipboard?
- **Q151.** If the user copies something new during the brief paste window, must restoration check the clipboard sequence/hash first so it never overwrites the user's new copy?
- **Q152.** Must clipboard snapshots held in RAM for restoration be zeroized immediately after restore or abort?

## Gap G: Concurrent Task Scheduling & Conflict Semantics (`Q153–Q157`)
- **Q153.** If the user issues a new command (voice/CLI/UI) while a `drive` task is mid-execution, should `smp-daemon` use explicit mode semantics (`preempt_and_cancel`, `queue`, or `reject_busy`) defaulting to `reject_busy` for safety (except `Esc×2`/stop which always preempts)?
- **Q154.** Can two `smp` tasks ever execute simultaneously against the same monitor/input device? Must a single desktop input mutex enforce strict serial ownership of `InputInjector`?
- **Q155.** When a `dry_run` or `guide` task is running concurrently with a user manually moving the mouse/typing, how does `smp-kernel` yield cleanly instead of fighting the user?
- **Q156.** In `drive` mode, if physical user mouse/keyboard input is detected mid-task (user grabs the mouse), should `smp-kernel` auto-pause immediately ("human takes priority")?
- **Q157.** Should IPC command submission return an idempotent `task_id` so accidental double-clicks/duplicate voice triggers never launch the same multi-step workflow twice?

## Gap H: Undo & Compensating Action Semantics (`Q158–Q162`)
- **Q158.** Should `smp-kernel` maintain a bounded pre-action undo journal for reversible actions (clipboard overwrite, window move/resize, focus switch, typed text snapshot) independent of the LLM?
- **Q159.** For irreversible actions (file delete, email send, form submit, payment), must `smp-policy` explicitly mark them `non_undoable = true` in the confirmation dialog so the user never assumes undo exists?
- **Q160.** Should `smp` support an explicit `"undo last action"` L0 grammar command that triggers the target app's native undo chord only after verifying the same window/focus is still active?
- **Q161.** How does the undo journal avoid storing sensitive typed passwords/OTPs (never journal masked/sensitive fields)?
- **Q162.** Must failed multi-step plans roll back only explicitly marked reversible local state (never blindly sending `Ctrl+Z` across unrelated windows)?

## Gap I: Monotonic Timing & Clock-Skew Resilience (`Q163–Q167`)
- **Q163.** Must `Esc×2` double-tap windows, `Pre/Post` race windows, retries, IPC timeouts, and `InputGuard` watchdogs use **strictly `std::time::Instant` (monotonic)** and never `chrono::Utc::now()`?
- **Q164.** If NTP adjusts the wall clock backward mid-session, how does `audit_events` ordering remain strictly monotonic (relying on `AUTOINCREMENT seq` + hash chain rather than wall-clock timestamp)?
- **Q165.** When computing `deadline` for async CLI harness calls across OS sleep/suspend-resume, should elapsed budget pause cleanly or abort stale tasks on resume?
- **Q166.** Does `audit_events` store both monotonic `run_offset_ms` and UTC ISO-8601 `ts_utc` so replays remain accurate even across timezone/DST changes?
- **Q167.** How does `smp-db` detect and flag severe wall-clock rollback (`ts_utc < prev_ts_utc - 60s`) as an informational audit anomaly without falsely failing the SHA-256 hash chain?

## Gap J: Battery, Thermal & Idle Resource Discipline (`Q168–Q172`)
- **Q168.** When idle with no active task, must `smp-daemon` stop all periodic screen captures, A11y polling, and OCR timers (`0` background frames/sec, `0%` GPU)?
- **Q169.** On laptops running on battery (`<20%` or OS power-saver mode), should `smp-kernel` automatically reduce capture polling cadence and disable heavy optional local OCR/STT warmup?
- **Q170.** Should `smp-voice` unload heavy STT weights from RAM after an idle TTL (e.g., `5 min`) to keep idle RSS low?
- **Q171.** Must `smp-ui` pause animation/status polling automatically when minimized, hidden to tray, or covered by a fullscreen app?
- **Q172.** What hardware-thermal/CPU runaway guard throttles or pauses `smp-kernel` if OCR/fusion spikes sustained CPU usage unexpectedly during a retry loop?

## Gap K: Assistive Screen-Reader Coexistence & I18N (`Q173–Q177`)
- **Q173.** When a user actively runs an OS screen reader (`Orca` on Linux, `NVDA`/`JAWS` on Windows, `VoiceOver` on macOS), does `smp`'s `AT-SPI2`/`UIA`/`AXUIElement` traversal conflict or steal virtual cursor focus?
- **Q174.** Must `smp-ui` itself expose proper accessibility roles, labels, and keyboard navigation so vision-impaired users can operate `smp` natively?
- **Q175.** Does `smp-ui` (`iced`) support complex script shaping (Bengali conjuncts, Arabic RTL BiDi, Devanagari, CJK) cleanly without broken glyphs or reversed dialogs?
- **Q176.** Should `smp-grammar` support localized command aliases (e.g., English + Bengali) loaded from config without hardcoding a single spoken language?
- **Q177.** When running on a non-English OS locale (localized window titles, menus, buttons), does `smp-policy` avoid relying solely on English string matches for security-critical gates?

## Gap L: Clean Uninstall, Zero-Residue & Diagnostics Export (`Q178–Q182`)
- **Q178.** Must `smp uninstall --purge` remove binaries, autostart entries, optional `udev` rule, IPC sockets, Keyring secrets, SQLite DB, and cached ONNX models cleanly with zero orphan files?
- **Q179.** Should `smp uninstall` default to **keeping** user playbooks/settings (asking explicitly before `--purge` deletes them)?
- **Q180.** Must `smp doctor --export-bundle` scrub all API keys, clipboard text, screenshots, window titles, and absolute home paths before creating a bug-report zip?
- **Q181.** Does `smp` guarantee zero telemetry, zero phone-home analytics, and zero background update checks unless explicitly opted in by the user?
- **Q182.** Should every `smp` release publish a reproducible SBOM (Software Bill of Materials) + exact build commit + `ShellMind-Vision` snapshot hash for independent security verification?
