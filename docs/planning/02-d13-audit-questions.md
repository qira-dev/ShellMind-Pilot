# ShellMind Pilot (`smp`) — 360° Forensic Audit Question Bank (`d1.3-ultra` / `Decision_MCP`)

**Target Docs Audited:**
- `docs/blueprint/01-architecture-blueprint.md`
- `docs/roadmap/01-phase-roadmap.md`
- `docs/planning/01-execution-plan.md`
- Vendored crates: `crates/shellmind-{core,platform,platform-linux,platform-macos,platform-windows,vision}`

**Total Questions:** `122` (18 domains, zero duplicates, strictly architecture/security/physics-grounded)
**Severity Expectations:** Every answer must classify findings as `P0` (blocker/security/safety), `P1` (correctness/cross-OS/perf), or `P2` (hardening/clarity) with concrete design fixes.

---

## Domain 1: Vendored `ShellMind-Vision` Boundary & Crate Isolation (`Q001–Q006`)
- **Q001.** Should the 6 vendored `shellmind-*` crates remain strictly immutable snapshots (patch-tracked via `reference_vision/` SHA-256 manifest) or be forked directly into `smp` ownership? What breaks when syncing upstream `ShellMind-Vision` security fixes?
- **Q002.** Which exact `unsafe` blocks currently exist across `shellmind-platform-{linux,macos,windows}` and `shellmind-vision` (`ort`), and what audit boundary prevents `smp-*` crates from inheriting unreviewed `unsafe` code?
- **Q003.** `shellmind-core::SafetyPolicy` enforces file/body/password limits tailored for an MCP server. Which invariants are missing or too permissive for an autonomous desktop loop with persistent background execution?
- **Q004.** `shellmind-core::VisionError` is designed around MCP tool calls (`ErrorCode`, `ActionState`). Should `smp-kernel` wrap it in a domain-typed error enum preserving causal abort vs retryable vs fatal security violations?
- **Q005.** `shellmind-vision` depends on `reqwest`, `tar`, `zip`, and `flate2` for ONNX Runtime bootstrap. Does compiling `smp-daemon` with `shellmind-vision` introduce unintended outbound network downloads at runtime unless gated behind an explicit feature/user consent?
- **Q006.** `shellmind-core::AppPaths` resolves app dirs under `ShellMind-Vision`'s identifier. How do we prevent `smp` from colliding with or overwriting live `~/ShellMind-Vision-Local` caches, OCR models, or audit logs?

## Domain 2: Split Process Topology & Lifecycle (`Q007–Q013`)
- **Q007.** When `smp` launches, what atomic single-instance lock mechanism prevents two `smp-daemon` processes from fighting over the same OS input devices, SQLite DB, and IPC socket across Linux/Windows/macOS?
- **Q008.** If `smp-daemon` receives `SIGKILL` or panics mid-drag / mid-modifier-chord, what out-of-process or OS-level watchdog guarantees held keys/mouse buttons are released and never leave the user's desktop stuck?
- **Q009.** If `smp-ui` crashes during a high-risk confirmation prompt, must `smp-daemon` fail closed (auto-deny and abort task) or pause indefinitely waiting for reconnect?
- **Q010.** How does startup ordering work when `smp-app` spawns `smp-daemon`, `smp-overlay`, and `smp-ui` concurrently? What readiness handshake avoids flaky sleep loops?
- **Q011.** If a stale UNIX socket file exists after a power loss or crash on Linux/macOS, how does `smp-daemon` verify the socket is genuinely dead before unlinking (avoiding clobbering a live instance)?
- **Q012.** On user logout, lock screen, fast user switch, or OS suspend/resume, what lifecycle event immediately pauses active `drive` tasks and clears sensitive in-memory frame caches?
- **Q013.** Should `smp-overlay` be a separate OS process from `smp-ui`, or hosted inside `smp-ui`? Compare crash isolation, Wayland/macOS surface ownership, and cold-start RSS overhead.

## Domain 3: IPC Security, Framing & Auth (`Q014–Q020`)
- **Q014.** On Linux/macOS, is `0600` on a UDS socket inside `XDG_RUNTIME_DIR` sufficient if `XDG_RUNTIME_DIR` is unset and falls back to `/tmp`? What exact `SO_PEERCRED` / `LOCAL_PEERCRED` UID + PID validation and symlink-free dir creation rules are mandatory?
- **Q015.** On Windows, what exact SDDL DACL string restricts `\\.\pipe\shellmind-pilot-<sid>` exclusively to the owning user SID (blocking network logon, Low-IL sandboxes, and other local accounts)?
- **Q016.** If an untrusted same-UID process connects to the IPC socket, can it trigger `drive` actions or read `audit_events`? Should `smp-daemon` require an ephemeral per-session CSPRNG capability token passed only to spawned `smp-ui`/`smp-overlay`?
- **Q017.** What exact maximum frame size (bytes) and per-client read/write timeout prevent a slowloris or oversized-frame DoS from stalling `smp-daemon`'s IPC reactor?
- **Q018.** For high-risk confirmation responses (`confirm_id`, `approved: bool`), how does IPC prevent replay attacks or spoofing so a stale approval from Task A can never approve a destructive action in Task B?
- **Q019.** How are protocol version mismatches handled between an updated `smp-ui` and an older running `smp-daemon` (`v: 1` handshake negotiation + graceful restart prompt)?
- **Q020.** Should large binary payloads (overlay highlight diffs, SoM previews, audit exports) travel over the JSON control socket as base64, or use a bounded side-channel / shared memory / zero-copy frame format?

## Domain 4: Cross-OS Accessibility & Input Grounding (`Q021–Q028`)
- **Q021.** On Linux, `AT-SPI2` calls over `zbus` can hang indefinitely if a target app's main loop is frozen. What per-node/per-walk hard timeout and cancellation boundary prevent `walk_tree` from stalling the entire kernel?
- **Q022.** On macOS, `AXUIElement` requires Accessibility TCC permission and fails on hardened/SecureInput password fields. How does `smp-kernel` detect `SecureInput` before attempting `type_text` and abort cleanly without leaking keystrokes?
- **Q023.** On Windows, UIPI (User Interface Privilege Isolation) silently drops `SendInput` to elevated (Admin) windows from a non-elevated `smp-daemon`. How should `smp-kernel` detect UIPI denial and report it honestly instead of looping retries?
- **Q024.** Electron, Chromium, GTK4, Qt6, and Java/Swing apps expose inconsistent A11y trees (lazy loading, missing bounds, stale offscreen nodes). What deterministic heuristic determines when L1 A11y is trustworthy vs when to force L2 Vision Fusion?
- **Q025.** On Wayland (`Portal RemoteDesktop`), session persistence tokens expire or require re-consent across compositors. What exact state machine handles denied/revoked Portal sessions without busy-looping?
- **Q026.** How does Unicode text typing (`type_text`) handle non-ASCII scripts (Bengali conjuncts, Arabic RTL, CJK IME, emoji) on Linux XTest/libei, macOS `CGEvent`, and Windows `SendInput` without corrupting text or dropping grapheme clusters?
- **Q027.** For `background` mode, which exact actions on each OS can truly execute without stealing foreground focus (`invoke_node` vs synthetic mouse/keyboard), and what capability flag guarantees we never lie about background support?
- **Q028.** When `AppLauncher::launch_app` opens a slow app, how do we distinguish "app is still launching" from "app failed to launch" or "app opened a secondary dialog on another monitor"?

## Domain 5: HiDPI, Mixed-DPI & Multi-Monitor Algebra (`Q029–Q034`)
- **Q029.** Does `shellmind_core::CaptureTransform` accurately round-trip between `PhysicalPoint`, `LogicalPoint`, `WindowPoint`, and `NormalizedPoint` when two monitors have mixed fractional scaling (e.g., `125%` next to `175%` on Windows/KDE/Hyprland)?
- **Q030.** When a secondary monitor sits to the left of or above the primary monitor (negative virtual-desktop coordinates), do clamping/bounds checks in `shellmind-core::coords` and `smp-overlay` preserve negative origins without unsigned underflow?
- **Q031.** On macOS Retina (`2x` backing scale) moving a window across a non-Retina (`1x`) external display mid-task, when is `CaptureTransform` invalidated and re-fetched?
- **Q032.** On Wayland fractional scaling (`1.25x`, `1.5x`), compositor rounding can leave a `1–2 px` drift between capture buffer and input space. How does `smp-kernel` prevent mis-clicks on small `16x16` icon buttons?
- **Q033.** When a user hot-plugs/unplugs a monitor or changes display resolution/orientation mid-task, what event invalidates `RefRegistry` and forces re-capture before the next click?
- **Q034.** Does `smp-overlay` target highlight rendering use the exact same `CaptureTransform` math as `InputInjector` so the box drawn on screen never diverges from the pixel actually clicked?

## Domain 6: Vision Fusion, OCR & Set-of-Marks Determinism (`Q035–Q040`)
- **Q035.** In `shellmind-vision::fuse_tri_layer`, what IoU/overlap threshold and conflict resolution rule decide whether an A11y box, an OCR word box, or a visual contour box wins when they disagree by `5–15 px`?
- **Q036.** For small icon-only buttons with zero text and zero A11y labels, how does `detect_visual_boxes` avoid generating hundreds of noisy SoM boxes on dense toolbars/webpages that blow up LLM token budgets?
- **Q037.** For RTL scripts (Arabic/Hebrew/Urdu) and complex Indic conjuncts (Bengali/Devanagari), which OCR backend in `OcrRouter` (ONNX PP-OCR vs Tesseract vs native Apple Vision / WinRT) produces reliable bounding boxes, and how is script detection routed?
- **Q038.** If an app is animating, blinking a cursor, or playing video behind a dialog, how does `compute_ui_diff` distinguish meaningful state transitions from background animation noise?
- **Q039.** How does `preprocess_for_ocr` handle high-contrast dark mode vs low-contrast disabled/greyed-out buttons so `smp-kernel` never clicks a disabled button thinking it is active?
- **Q040.** What strict pixel/byte/dimension caps protect `shellmind-vision` from OOM when capturing ultra-wide 5K/8K multi-monitor desktops?

## Domain 7: Transactional Kernel (`L0→L1→L2→L3 Fail-Closed`) (`Q041–Q048`)
- **Q041.** How is `Pre-State` captured relative to `Execute` so an asynchronous toast notification or window focus change arriving inside that `50–200 ms` race window aborts the action instead of clicking the wrong window?
- **Q042.** Define the exact mathematical verification predicate for `Post-State Verify` per action kind (`click`, `type_text`, `press_key`, `scroll`, `drag`, `launch_app`). When does `compute_ui_diff` count as "verified success"?
- **Q043.** If an action partially succeeds (e.g., button clicked, network request started, UI spinner showing for `4s`), how does bounded retry (`<= 2`) avoid **double-clicking** a non-idempotent button (e.g., "Submit" / "Send" / "Pay")?
- **Q044.** What exact numeric confidence threshold separates `L2` execution from `L3 Fail-Closed` pause? How will this threshold be empirically calibrated rather than guessed?
- **Q045.** If a single user prompt expands into a 10-step plan and step 6 fails verification, what exact state is persisted in `tasks` and reported to the user (no silent partial completion)?
- **Q046.** When `RefRegistry` marks `@eN` stale after a DOM/window update, is partial re-resolution allowed automatically or must the planner re-decide against a fresh snapshot?
- **Q047.** What prevents an action loop where `L1` fails → falls back to `L2` → `L2` succeeds temporarily → next step reverts focus → infinite oscillation? (Define max wall-clock budget + max step budget + cycle detector.)
- **Q048.** In `dry_run` mode, what compile-time or type-state invariant guarantees `InputInjector` and `AccessibilityProvider::invoke_node` can **never** be called even if a branch has a logic bug?

## Domain 8: Learned Playbooks (`Q049–Q054`)
- **Q049.** What exact structural fields make up `ElementFingerprint` + `verified_hash` so that if an app updates and swaps `Save` and `Delete` button positions, the playbook **100% refuses** to replay blindly?
- **Q050.** Playbooks must never record raw passwords, API keys, OTPs, or private clipboard strings. What sanitization pass runs before compiling a completed task into a `playbooks` row?
- **Q051.** How should parameterized playbooks (e.g., "open `<app>`", "switch tab `<n>`") bind variables safely without introducing injection into grammar rules or typed text?
- **Q052.** When a playbook fails once due to a UI layout change, should it be auto-disabled immediately, marked `degraded`, or downgraded to `L2/Brain` verification mode until re-approved by the user?
- **Q053.** How do we guarantee `playbooks` replay remains `< 50 ms` per step while still performing a fresh `Pre-State` identity check on every step?
- **Q054.** Should playbooks be strictly local per machine, or support signed export/import with schema verification so imported playbooks cannot bypass `smp-policy`?

## Domain 9: Universal `BrainProvider` & Generic CLI Harness Safety (`Q055–Q062`)
- **Q055.** For `kind = "cli_harness"`, how does the TOML config enforce strict `argv` array execution (zero shell interpolation, zero `sh -c` / `cmd.exe /c`) while supporting cross-OS executable resolution (`PATH` hardening against hijacked current-directory binaries)?
- **Q056.** What environment variable allowlist/scrubbing rule prevents a CLI harness child process from inheriting unintended secrets (other providers' API keys, `SSH_AUTH_SOCK` if disallowed, `LD_PRELOAD` / `DYLD_INSERT_LIBRARIES`)?
- **Q057.** When `CancellationToken` fires (e.g., `Esc×2` kill-switch or timeout) during a running CLI harness call, how do we kill the **entire process group/tree** cleanly on Linux (`setpgid`/`killpg`), macOS, and Windows (`JobObject` with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) to prevent zombie/orphan children?
- **Q058.** What hard byte cap applies to CLI harness `stdout` and `stderr` pipes (blocking memory exhaustion from infinite output), and how is partial/malformed JSON rejected cleanly?
- **Q059.** How are CLI harness templates validated on load/import so a malicious community TOML profile cannot inject arbitrary executable paths (e.g., pointing `executable` to `/bin/bash` with `-c`) without explicit user trust warning?
- **Q060.** What strict JSON schema defines `PlanResponse` and `DecideResponse` so prose/markdown/hallucinated extra fields from any CLI harness are deterministically rejected before reaching `smp-kernel`?
- **Q061.** When a CLI harness requires interactive login/2FA/captcha on first run, how does `smp-brain` detect auth failure non-interactively (exit code / stderr pattern / timeout) instead of hanging forever on stdin?
- **Q062.** Should CLI harness stdin be strictly closed/EOF after writing the prompt JSON so child processes never wait indefinitely for more interactive input?

## Domain 10: BYOK API, Local HTTP & Optional MCP Bridge (`Q063–Q068`)
- **Q063.** For `openai_compat` / `anthropic` / `gemini` adapters, how do HTTP redirects (e.g., `302` to a different host) ensure the `Authorization` / API key header is **never** leaked cross-origin?
- **Q064.** For `kind = "local_http"`, what default bind-host validation prevents accidental SSRF or sending desktop screenshots to a misconfigured external IP when the user intended `127.0.0.1` / `localhost`?
- **Q065.** How are HTTP `429` rate limits, `5xx` transient failures, and stalled SSE streams handled (exponential backoff with jitter, total task timeout, immediate cancel on `Esc×2`)?
- **Q066.** What strict token/image budget cap prevents a runaway task from burning a user's BYOK balance in minutes (e.g., max USD/token/call cap per task + visible live counter in `smp-ui`)?
- **Q067.** When `smp-daemon --serve-mcp` is enabled as an optional second door, how does it enforce the **exact same** `smp-policy`, confirm gates, `InputGuard`, and `Esc×2` kill-switch as standalone mode?
- **Q068.** In `--serve-mcp` mode, should it bind strictly to `stdio` or `127.0.0.1` with mandatory auth token (never `0.0.0.0`), and disable privileged confirm bypass over MCP?

## Domain 11: Prompt Injection & Untrusted Data Trust Boundary (`Q069–Q074`)
- **Q069.** Screen contents, A11y labels, OCR text, window titles, and clipboard data are ALL attacker-controlled untrusted input. What structural prompt delimiter / role separation in `smp-brain` isolates untrusted observations from system instructions?
- **Q070.** Even if an LLM is 100% tricked by prompt injection on a webpage into emitting `{"action": "click", "target": "@e42_send"}` or `{"action": "type_text", "text": "..."}`, what deterministic code path in `smp-policy` guarantees high-risk actions still block for human confirmation?
- **Q071.** How can `smp-policy` prove that a confirmation approval came from a **physical user action** in `smp-ui` and NOT from `smp-daemon` itself synthetically clicking its own confirm button? (Self-protection / anti-self-click invariant!)
- **Q072.** Must `smp-ui`'s confirmation dialog window be **hard-excluded** from `InputInjector` and `AccessibilityProvider::invoke_node` targeting by PID/window-ID?
- **Q073.** What clipboard sanitization prevents an agent copying hidden zero-width/bidi-override/control-character payloads from a webpage and pasting them into a terminal?
- **Q074.** If OCR detects text resembling a hidden instruction inside an image (white-on-white / tiny font / off-screen), should `smp-kernel` filter suspicious zero-contrast OCR artifacts or rely purely on architectural policy enforcement (or both)?

## Domain 12: Global `Esc×2` Kill-Switch & `InputGuard` (`Q075–Q082`)
- **Q075.** Prove the `< 5 ms` abort budget end-to-end: from physical second `Esc` press to (a) atomic `KILL_FLAG` set, (b) `CancellationToken` fired, (c) `InputGuard` releasing all held keys/buttons, and (d) child CLI harness process group terminated.
- **Q076.** On Linux Wayland when the user is **not** in the `input` group (no `/dev/input/event*` access) and X11 fallback is unavailable, should `drive` mode **refuse to start (`Fail-Closed`)**, or run with a degraded kill-switch (e.g., compositor global shortcut / tray abort)?
- **Q077.** On Windows, `WH_KEYBOARD_LL` hooks are silently removed by the OS if the callback exceeds `LowLevelHooksTimeout` (~300 ms). How does our hook callback remain strictly non-blocking (lock-free atomic timestamp + channel send only, zero heap allocation, zero mutex)?
- **Q078.** On macOS, `CGEventTap` can be disabled by the OS on timeout (`kCGEventTapDisabledByTimeout`) and requires Input Monitoring permission. What exact auto-reenable handler and TCC doctor check prevent a silently dead kill-switch?
- **Q079.** What exact double-tap timing window (e.g., `250–450 ms`) avoids accidental single-`Esc` aborts inside Vim/dialogs while remaining effortless under panic?
- **Q080.** When `Esc×2` fires while `smp-daemon` is typing a fast burst or holding `Ctrl`/`Shift`/`Alt`/`Super`, how do we ensure the kill-switch does not race with `InputInjector` sending the next key-down event?
- **Q081.** Should `smp-kill` also support a hardware-independent secondary panic chord (e.g., configurable global shortcut or mouse-corner slam) for keyboards/layouts with remapped `Esc`?
- **Q082.** What post-kill recovery state guarantees the user must explicitly re-arm `drive` mode before the agent can resume injecting input?

## Domain 13: Least-Privilege, Capability Policy & App Blocklist (`Q083–Q089`)
- **Q083.** What default shipped blocklist covers password managers, banking/crypto sites (browser URL/title matching), OS security/keychain prompts, and admin/sudo dialogs across all 3 OSes?
- **Q084.** Browser URL/title matching is brittle (shortened URLs, incognito, localized titles). How does `smp-policy` handle ambiguity—fail closed to confirm-gate on unknown financial/auth forms?
- **Q085.** For terminal windows, how does `smp-policy` classify dangerous commands vs harmless commands when the LLM types characters into a shell (especially multi-line pastes, encoded strings, or chained commands)?
- **Q086.** How do confirm-gate classes (`send`, `delete`, `pay`, `password`, `install`, `privilege`) detect localized non-English button labels (e.g., Bengali `"পাঠান"`, `"মুছে ফেলুন"`, Spanish `"Enviar"`, Arabic `"إرسال"`) in addition to English?
- **Q087.** What exact UX ensures a user does not suffer confirmation fatigue and blindly click "Allow" (e.g., showing exact target app, element label, typed payload preview, and irreversible consequence summary)?
- **Q088.** Should `smp` explicitly reject installing/enabling a permanent root daemon or setuid binary, documenting the exact user-space `udev` rule solely for optional Linux `evdev` kill-switch?
- **Q089.** When a user explicitly enables `app_policies` allow-rules for a trusted workflow, what audit event logs the policy change and prevents an LLM from modifying its own policy file/DB table?

## Domain 14: `SQLite` WAL Durability, Audit Chain & Keyring (`Q090–Q096`)
- **Q090.** What exact `PRAGMA` set (`journal_mode=WAL`, `synchronous=FULL` or `NORMAL`, `foreign_keys=ON`, `busy_timeout`, `trusted_schema=OFF`) guarantees crash safety without starving concurrent readers (`smp-ui`)?
- **Q091.** On disk-full (`SQLITE_FULL`), permission loss, or DB corruption, must `smp-daemon` stop executing `drive` actions immediately (`Fail-Closed`: no unaudited actions)?
- **Q092.** Specify the exact canonical serialization and SHA-256 input format for `audit_events.prev_hash` → `entry_hash` so verification is deterministic across Rust/Python/external verifiers and catches deletion, reordering, or 1-byte edits.
- **Q093.** When old `audit_events` are rotated/pruned by retention policy, how is the hash chain anchored (checkpoint hash / genesis record) so historical verification stays valid instead of appearing tampered?
- **Q094.** On headless Linux distros (Arch/minimal RHEL/VM) where `Secret Service` / `gnome-keyring` / `kwallet` is absent or locked, what secure fallback behavior avoids silently writing plaintext API keys to SQLite?
- **Q095.** How does `smp-db` enforce `0600` file permissions on the SQLite DB, `-wal`, and `-shm` files on creation (not `chmod` after creation — avoiding a world-readable race window)?
- **Q096.** What exact migration rollback/backup strategy protects user playbooks and settings when upgrading `smp` across incompatible `schema_migrations` versions?

## Domain 15: `iced` UI & OS-Native `smp-overlay` (`Q097–Q104`)
- **Q097.** In `smp-ui` (`iced`), how is `wgpu` initialization failure (missing Vulkan ICD, broken Mesa/Intel driver, headless VM) detected cleanly so fallback to `tiny-skia` happens **without** a hard process abort/panic?
- **Q098.** Does `iced` truly drop to `0%` CPU/GPU when idle, or do blinking text cursors / spinners / waveform timers wake the renderer continuously? Define the exact timer discipline.
- **Q099.** On Linux `wlroots` Wayland (`Sway`, `Hyprland`, `COSMIC`), how does `smp-overlay` handle `wlr-layer-shell` protocol version negotiation and multi-output assignment when outputs disconnect?
- **Q100.** On Linux `KDE Plasma` Wayland vs `GNOME` Wayland, which exact overlay backend activates at runtime (`layer-shell` works on KWin Plasma 6; GNOME lacks it → floating pill + `StatusNotifierItem` tray)? Confirm zero silent invisible-window bugs.
- **Q101.** On Linux `X11`, how does `override_redirect` + XFixes empty input shape behave under composited vs non-composited WMs (e.g., `i3`, `dwm`, `XFCE`, `Openbox`) where alpha transparency may render solid black without a compositor?
- **Q102.** On Windows, does `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE` stay strictly non-focus-stealing and click-through across fullscreen borderless apps and UAC prompts?
- **Q103.** On macOS (Apple Silicon + Intel), how does `NSWindow` behave with macOS Spaces, Stage Manager, Mission Control, and fullscreen apps (`collectionBehavior` flags)?
- **Q104.** How does `smp-ui` confirm dialog maintain keyboard/accessibility usability and prevent accidental `Enter`/`Space` auto-approval if the user was mid-typing when the dialog popped up? (e.g., `300–500 ms` input-arm debounce!)

## Domain 16: Voice Pipeline (`smp-voice`) (`Q105–Q110`)
- **Q105.** With `voice` as an optional Cargo feature (`--no-default-features`), confirm zero audio/C++ (`cpal`/`whisper-rs`) symbols or build dependencies leak into non-voice builds.
- **Q106.** When `whisper-rs` (`whisper.cpp` bindings) is enabled, does it violate the "100% Pure Rust" constraint or require an explicit documented exception (or pure-Rust alternative like `candle` Whisper / optional external local STT)? Resolve honestly!
- **Q107.** How does `smp-voice` guarantee the microphone is **physically released** when idle (push-to-talk default) and visually indicated whenever live capture is active (privacy invariant)?
- **Q108.** When barge-in fires mid-action, what ordering avoids a spurious mic echo or self-TTS feedback triggering an accidental command or abort?
- **Q109.** How are low-confidence STT transcripts prevented from executing destructive actions (e.g., mishearing "delete" / "send")? Must all high-risk voice commands echo back exact parsed intent?
- **Q110.** On Linux (PipeWire vs PulseAudio vs ALSA), Windows (WASAPI), and macOS (CoreAudio + Microphone TCC), how does audio device hot-plug/disconnect fail cleanly without crashing `smp-daemon`?

## Domain 17: Memory, CPU, FD & Concurrency Budgets (`Q111–Q116`)
- **Q111.** Specify the exact lock ordering hierarchy across `RefRegistry`, `InputGuard`, `FrameCache`, `smp-db` connection pool, and `smp-policy` so deadlocks are structurally impossible.
- **Q112.** Verify all `tokio::sync::mpsc` / IPC / event channels are **bounded** with explicit backpressure/drop policies (never unbounded channels that OOM during fast capture/diff bursts).
- **Q113.** What exact memory cap applies to `FrameCache` and `FileOcrCache` in RAM/disk (LRU eviction budget) so long-running sessions stay `< 35 MB` RSS when idle?
- **Q114.** Verify zero blocking I/O (`rusqlite`, synchronous OCR, `evdev`, file hashing) executes on Tokio's async worker threads (`spawn_blocking` or dedicated threads only).
- **Q115.** What file-descriptor / handle leak test validates steady FD count over `1,000` capture → fuse → diff → audit cycles across Linux/macOS/Windows?
- **Q116.** How are cold-start times measured and budgeted (`smp-daemon` ready `< 200 ms`, `smp-ui` first frame `< 400 ms`, `smp-grammar` `< 1 ms` p99, `smp-kill` `< 5 ms`)?

## Domain 18: 6-Target CI, Supply Chain, Licensing & Updates (`Q117–Q122`)
- **Q117.** Confirm exact 6-target CI matrix (`x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc`, `aarch64-apple-darwin`, `x86_64-apple-darwin`) and which native runners vs cross-compilers are used.
- **Q118.** What minimum `glibc` floor ensures Linux binaries run across Ubuntu LTS, Debian Stable, Arch, RHEL 9, and AlmaLinux 9 without `GLIBC_2.38 not found` failures?
- **Q119.** What `cargo deny` license/advisory/ban checks apply to new `smp-*` deps (`rusqlite`, `keyring`, `iced`, `cpal`, `whisper-rs`, `evdev`) to preserve Open-Core / Apache-2.0 compatibility?
- **Q120.** How are release binaries signed and verified (SHA-256 checksums, cosign/Sigstore, macOS code-signing + notarization for Apple Silicon & Intel, Windows Authenticode)?
- **Q121.** How does in-place upgrade handle active `smp-daemon` shutdown, SQLite schema migration backup, and safe rollback if the new binary fails startup health check?
- **Q122.** Define the exact Go/No-Go release criteria separating `alpha` (Linux tested), `beta` (3-OS functional), and `v1.0.0` (all 6 targets hardened, audited, benchmarked, zero P0/P1 findings).
