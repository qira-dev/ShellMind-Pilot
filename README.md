<div align="center">

# ShellMind Pilot (`smp`)

**Standalone, Vendor-Agnostic, Pure-Rust Desktop Automation & AI Agent Runtime**

*Deterministic `L0 → L3` fail-closed screen execution, Bring-Your-Own-Protocol custom AI provider registry (**5 wire API formats** + Smart Model auto-config), hardware-isolated monotonic `Esc×2` kill-switch, native OS Keyring secret vault, SHA-256 hash-chained SQLite WAL audit ledger, and Unicode-accurate Indic/RTL OCR & UI layout—built in **100% Pure Rust (`edition = "2024"`, `rust-version = "1.92"`)** with zero Python, JS, WASM, or WebView runtime overhead.*

[![CI](https://github.com/qira-dev/ShellMind-Pilot/actions/workflows/ci.yml/badge.svg)](https://github.com/qira-dev/ShellMind-Pilot/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/qira-dev/ShellMind-Pilot?label=Release&color=success)](https://github.com/qira-dev/ShellMind-Pilot/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust Edition](https://img.shields.io/badge/Rust-2024_Edition-orange.svg)](Cargo.toml)
[![Safety](https://img.shields.io/badge/smp--*_Crates-forbid(unsafe__code)-teal.svg)](#security--privacy-invariants)
[![Tests](https://img.shields.io/badge/Workspace_Tests-127%2F127_PASS-brightgreen.svg)](#verified-build--test-status)
[![Targets](https://img.shields.io/badge/CI_Matrix-Linux_%7C_Windows_%7C_macOS_(6_triples)-informational.svg)](.github/workflows/ci.yml)

[**Architecture**](#system-architecture) · [**Mathematical Model**](#mathematical-formulations--safety-invariants) · [**Custom Providers**](#vendor-agnostic-provider--smart-model-registry) · [**Workspace (18 Crates)**](#18-crate-workspace-architecture) · [**Quickstart**](#quickstart) · [**CLI Reference**](#cli-reference) · [**Security**](#security--privacy-invariants)

</div>

## Why ShellMind Pilot?

Most desktop automation agents collapse under three structural flaws:

1. **Bloated Multi-Runtime Stacks:** Shipping Electron, Python, Node, or WebView engines wastes hundreds of megabytes of RAM, slows startup, and expands the supply-chain attack surface.
2. **Vendor Lock-In:** Hardcoding one provider, API schema, or static model list locks users out of self-hosted servers, third-party proxies, and newly released models.
3. **Unsafe Execution Loops:** Treating raw screenshots or unverified clicks as trusted commands creates runaway loops, accidental destructive actions, plaintext API key leaks, and no instant human abort.

**ShellMind Pilot (`smp`)** eliminates all three:

- **Single Native Rust Architecture:** 18 modular Rust crates (`12 smp-*` crates strictly enforcing `#![forbid(unsafe_code)]` and `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]`).
- **Bring-Your-Own-Protocol (BYOP) Provider Registry:** Plug in *any* HTTPS or loopback HTTP `Base URL`, pick from **5 wire API formats**, store only an `api_key_ref` resolved from the native **OS Keyring**, and let **Smart Configuration** auto-populate context window, max output tokens, input modalities (`Text`, `Image`, `Video`, `PDF`), capabilities, and customizable reasoning parameter mappings.
- **Deterministic Fail-Closed Safety:** Every desktop action passes through `smp-policy`, monotonic `Esc×2` abort (`smp-kill`), `400 ms` confirm-dialog debounce, crash-is-auto-deny, anti-self-click exclusion, and SHA-256 hash-chained `SQLite WAL` auditing (`smp-db`).

## System Architecture

```mermaid
flowchart TD
    subgraph Surfaces["User & Automation Surfaces"]
        CLI["smp CLI & Launcher (smp-app)\nstatus · doctor · parse · serve-mcp · uninstall"]
        UI["Native UI State Machine (smp-ui)\nwgpu / tiny-skia · 400 ms debounce · Indic/RTL"]
        OVL["Isolated Overlay Process (smp-overlay)\nClick-through status · separate process boundary"]
        VOICE["Optional Voice Pipeline (smp-voice)\n16 kHz BoundedPcmBuffer · RMS VAD · SttBackend"]
    end

    subgraph Daemon["Headless Privilege-Separated Core (smp-daemon)"]
        IPC["Owner-Only Local IPC (smp-proto)\nUnix UDS 0600 + peer_cred · Win Named Pipe\nCSPRNG SessionToken (constant-time eq)"]
        GRAM["Zero-Latency Grammar (smp-grammar)\nEN + BN local command parser (p99 < 1 ms)"]
        POL["Policy & Secret Vault (smp-policy)\nBlocklist · Multilingual confirm gates · Redactor\nPlatformKeyringStore (D-Bus / WinCred / Keychain)"]
        DB[("SQLite WAL Ledger (smp-db)\nsynchronous=FULL · SHA-256 Hash Chain\nIsolated SmpPaths (0700 / 0600)")]
    end

    subgraph Execution["Brain, Action Kernel & Kill-Switch"]
        KILL["Dedicated OS Thread (smp-kill)\nMonotonic Esc×2 (<5 ms) · Wayland Fail-Closed"]
        BRAIN["Universal Brain Layer (smp-brain)\n5 Wire API Formats · Smart Model Auto-Config\nTOML cli_harness · BYOK Redirect Guard · TokenBudget"]
        KERN["Transactional Kernel (smp-kernel)\nL0→L3 Fail-Closed · catch_unwind · UndoJournal\nClipboardGuard · SignedPlaybook · OCR CER/WER"]
    end

    subgraph Perception["In-Process Cross-OS Perception Layer"]
        CORE["shellmind-core\nHiDPI Algebra · @eN Refs · Diff · Audit"]
        PLAT["shellmind-platform-{linux,windows,macos}\nAT-SPI2 / Portal · UIA / WinRT · AX / SCK"]
        VIS["shellmind-vision\nfuse_tri_layer · OCR Router · Contours · SVG"]
    end

    CLI & UI & OVL & VOICE --> IPC
    VOICE -->|"Barge-In"| KILL
    IPC --> GRAM & POL & DB
    POL --> BRAIN & KERN
    BRAIN --> KERN
    KILL -->|"Instant Abort"| KERN
    KERN --> CORE & PLAT & VIS
    KERN -->|"Hash-Chained Event"| DB
```

### Transactional Action Kernel (`L0 → L3` Fail-Closed Pipeline)

```mermaid
flowchart LR
    CMD["Command / Plan"] --> L0["L0: Policy & Blocklist\nSelf-window guard · Privacy mode"]
    L0 --> L1["L1: Risk Classification\nEN/BN/ES/AR confirm gate"]
    L1 --> L2["L2: Isolated Execution\ncatch_unwind · Pre-snapshot\nClipboardGuard · UndoJournal"]
    L2 --> L3["L3: Post-Action Verify\nPre/Post UI diff · Audit hash chain"]
    L3 -->|"Mismatch / Panic / Abort"| FAIL["Fail-Closed Stop\nRecord event · Preserve state"]
```

### Monotonic `Esc×2` Kill-Switch & Confirm-Dialog Guard Protocol

```mermaid
sequenceDiagram
    participant Human as Human Operator
    participant Kill as smp-kill OS Thread
    participant UI as smp-ui ConfirmDialogGuard
    participant Kernel as smp-kernel ActionKernel

    Human->>Kill: Esc (t1) → Esc (t2)
    Note over Kill: Monotonic Instant: 0 < (t2 - t1) ≤ Δ_kill
    Kill->>Kernel: trigger_abort(t2) (atomic flag, <5 ms)
    Kernel-->>Human: Immediate stop + audit event recorded

    Kernel->>UI: Request high-risk action confirmation (t_open)
    Human->>UI: Premature click (t - t_open < 400 ms)
    UI-->>Kernel: IgnoredDebounce
    Human->>UI: Intentional click (t - t_open ≥ 400 ms)
    UI-->>Kernel: Approved
    Note over UI,Kernel: If smp-ui disconnects or crashes mid-prompt => AutoDeniedCrashAbort
```

## Mathematical Formulations & Safety Invariants

Every critical safety, timing, audio, vision, and budget invariant in ShellMind Pilot is enforced mathematically rather than by heuristics:

### 1. SHA-256 Hash-Chained Audit Integrity (`smp-db`)
Each audit row $i$ binds its metadata, UTC timestamp, monotonic offset, and the previous digest $H_{i-1}$ (with genesis seed $H_0 = 0^{64}$):

```math
H_i = \mathrm{SHA256}\!\left(H_{i-1} \;\|\; \text{seq}_i \;\|\; \text{offset\_ms}_i \;\|\; \text{ts\_utc}_i \;\|\; \text{kind}_i \;\|\; \text{actor}_i \;\|\; \text{target}_i \;\|\; \text{outcome}_i \;\|\; \text{detail}_i\right)
```

Any tampering, deletion, reordering, or clock rollback breaks verification in `verify_audit_chain()` in $O(N)$ time.

### 2. Monotonic Double-Escape Kill-Switch Bound (`smp-kill`)
Using `std::time::Instant` (immune to NTP/wall-clock jumps), abort fires if and only if two consecutive `Esc` presses arrive within the bounded window $\Delta_{\text{kill}}$:

```math
\text{trip}(t_1, t_2) \iff 0 \le (t_2 - t_1) \le \Delta_{\text{kill}}
```

### 3. Confirm-Dialog Input-Arm Debounce (`smp-ui`)
Accidental click-through onto a newly popped high-risk prompt is rejected deterministically:

```math
\text{Approve}(t) = \begin{cases}
\text{IgnoredDebounce}, & \text{if } (t - t_{\text{open}}) < 400\,\text{ms} \\
\text{Approved}, & \text{if } (t - t_{\text{open}}) \ge 400\,\text{ms}
\end{cases}, \qquad \text{Deny}(t) = \text{Denied} \;\forall t
```

### 4. Allocation-Free RMS Voice Activity Detection (`smp-voice`)
For a normalized mono PCM frame $x = (x_1, \dots, x_n)$ with threshold $\tau = 0.05$:

```math
\mathrm{RMS}(x) = \sqrt{\frac{1}{n}\sum_{k=1}^{n} x_k^2}, \qquad \text{is\_speech}(x) \iff \mathrm{RMS}(x) \ge \tau
```

Buffered capture is hard-capped at $N_{\max} = 16\,000 \times 30 = 480\,000$ samples and zeroed on idle/release (`clear()`).

### 5. Unicode-Scalar Levenshtein OCR Scoring (`smp-kernel`)
Evaluates Bengali conjuncts, matras, Arabic RTL text, and Latin strings identically using Unicode scalar edit distance $d(\cdot,\cdot)$:

```math
\mathrm{CER}(y, \hat{y}) = \frac{d_{\text{char}}(y, \hat{y})}{\max(1, |y|_{\text{char}})}, \qquad \mathrm{WER}(y, \hat{y}) = \frac{d_{\text{word}}(y, \hat{y})}{\max(1, |y|_{\text{word}})}
```

### 6. Atomic Task Token Budget Invariant (`smp-brain`)
Every LLM call checks and reserves usage atomically before execution:

```math
U_{\text{used}} + \Delta U \le U_{\max} \quad (\text{default } U_{\max} = 8\,192\text{ tokens/task})
```

### 7. Cross-OS HiDPI Coordinate Transform (`shellmind-core`)
Logical coordinates $(x_l, y_l)$ map safely across monitor origin $(o_x, o_y)$ and DPI scale factor $s > 0$:

```math
(x_p, y_p) = \left(\mathrm{round}(x_l \cdot s) + o_x,\; \mathrm{round}(y_l \cdot s) + o_y\right)
```

## Vendor-Agnostic Provider & Smart Model Registry

`crates/smp-brain/src/registry.rs` removes all vendor lock-in. Users configure arbitrary providers, local servers (e.g., loopback `http://127.0.0.1:11434/v1`), or HTTPS proxies with **zero plaintext API keys** stored in TOML.

| Wire `ApiFormat` Variant | Endpoint Template | Default Reasoning Parameter Mapping |
| :--- | :--- | :--- |
| `anthropic_messages` | `/v1/messages` (deduplicates `/v1`) | `{"thinking": {"type": "enabled", "budget_tokens": ...}}` |
| `chat_completions` | `/chat/completions` | `{"reasoning_effort": "low"\|"medium"\|"high"}` |
| `responses` | `/responses` | `{"reasoning": {"effort": "low"\|"medium"\|"high"}}` |
| `google_interactions` | `/interactions` | `{"generationConfig": {"thinkingConfig": {"thinkingBudget": ...}}}` |
| `google_generate_content` | `/models/{model}:streamGenerateContent` | `{"generationConfig": {"thinkingConfig": {"thinkingBudget": ...}}}` |

**Smart Configuration (`smart_configuration = true`):** Entering a `model_id` (or parsing a provider's `/models` JSON response via `parse_provider_models_response()`) automatically populates `context_window`, `max_output_tokens`, `input_types` (`text` locked on + `image`, `video`, `pdf`), `capabilities` (`structured_output`, `native_web_search`, `mid_conversation_system_messages`), `reasoning_levels`, and `reasoning_param_mapping`. Every field remains user-overridable, including custom reasoning levels and JSON mappings.

**Example `providers.toml` (zero plaintext secrets):**

```toml
[[providers]]
id = "local-ollama"
name = "Local Ollama"
base_url = "http://127.0.0.1:11434/v1"
api_format = "chat_completions"
# api_key_ref omitted for unauthenticated loopback servers

[[providers.models]]
model_id = "qwen2.5-vl:7b"
smart_configuration = true

[[providers]]
id = "custom-proxy"
name = "Enterprise AI Gateway"
base_url = "https://gateway.example.com/v1"
api_format = "anthropic_messages"
api_key_ref = "SMP_GATEWAY_API_KEY" # Resolved from OS Keyring first, env fallback

[[providers.models]]
model_id = "claude-sonnet-4"
smart_configuration = true
```

**Secret Resolution Order (`CustomProvider::resolve_api_key`):**
1. Native OS Keyring (`PlatformKeyringStore`: Linux Secret Service, Windows Credential Manager, macOS Keychain)
2. Environment variable named by `api_key_ref` (headless/CI fallback)
3. `Ok(None)` when `api_key_ref` is omitted (local servers)

## 18-Crate Workspace Architecture

| Crate | Purpose | Safety Policy |
| :--- | :--- | :--- |
| `smp-app` | `smp` CLI & launcher (`status`, `doctor --export-bundle`, `parse`, `serve-mcp`, `uninstall`) | `#![forbid(unsafe_code)]` |
| `smp-daemon` | Non-root headless daemon (UDS `0600` + `peer_cred`, Windows Named Pipe `first_pipe_instance` + `reject_remote_clients`) | `#![forbid(unsafe_code)]` |
| `smp-proto` | Versioned framed IPC envelopes, `SessionToken` (`subtle` constant-time eq) | `#![forbid(unsafe_code)]` |
| `smp-db` | Isolated `SmpPaths`, `SQLite WAL`, SHA-256 hash-chained `audit_events` | `#![forbid(unsafe_code)]` |
| `smp-policy` | Capability policy, multilingual confirm gates, PII/secret redactor, `PlatformKeyringStore` | `#![forbid(unsafe_code)]` |
| `smp-kill` | Dedicated OS thread monotonic `Esc×2` kill-switch & Wayland fail-closed guard | `#![forbid(unsafe_code)]` |
| `smp-grammar` | Zero-latency EN + BN command grammar parser | `#![forbid(unsafe_code)]` |
| `smp-brain` | Provider registry (5 wire formats, smart config), `cli_harness`, BYOK redirect guard, compact A11y, `TokenBudget` | `#![forbid(unsafe_code)]` |
| `smp-kernel` | `L0→L3` fail-closed action kernel, `catch_unwind`, `UndoJournal`, `ClipboardGuard`, `SignedPlaybook`, OCR CER/WER scorer | `#![forbid(unsafe_code)]` |
| `smp-voice` | Pure-Rust default voice pipeline, `BoundedPcmBuffer`, `RmsVad`, `SttBackend` trait, barge-in abort | `#![forbid(unsafe_code)]` |
| `smp-overlay` | Separate-process overlay coordinator & frame cap | `#![forbid(unsafe_code)]` |
| `smp-ui` | `wgpu` / `tiny-skia` selector, `400 ms` confirm debounce, crash auto-deny, Indic/RTL `text_layout` | `#![forbid(unsafe_code)]` |
| `shellmind-core` | Domain types, HiDPI algebra, `@eN` ref registry, UI diff, isolated paths, audit | `0 unsafe` |
| `shellmind-platform` | Cross-OS platform traits & backend contracts | `0 unsafe` |
| `shellmind-platform-linux` | AT-SPI2, X11/XTest, xdg-desktop-portal RemoteDesktop/ScreenCast | `0 unsafe` |
| `shellmind-platform-windows` | UIA walk/invoke, WinRT OCR, GDI/DWM capture | Native Win32 FFI |
| `shellmind-platform-macos` | Accessibility AX, ScreenCaptureKit, Apple Vision OCR | Native Cocoa/Core FFI |
| `shellmind-vision` | `fuse_tri_layer`, contour detection, `OcrRouter`, ONNX PP-OCR, Tesseract, SVG | `0 unsafe` |

## Security & Privacy Invariants

- **Zero Telemetry:** No analytics, crash beacons, or background phone-home sockets.
- **No Plaintext Secrets:** Configs store only `api_key_ref`; `smp doctor --export-bundle` scrubs API keys, bearer tokens, JWTs, passwords, and emails before writing (`0600` on Unix).
- **Cross-Origin Redirect Guard:** BYOK HTTP clients refuse cross-origin redirects so auth headers never leak to third-party hosts.
- **Loopback-Only MCP:** `smp serve-mcp` allows strictly `stdio` or `127.0.0.1:<port>` / `[::1]:<port>`; `0.0.0.0` is refused.
- **Safe Uninstall:** User data is preserved by default unless `--purge` is explicitly supplied.
- **Supply-Chain Governance (`deny.toml`):** CI enforces `cargo deny check advisories bans licenses sources` and uploads a locked `cargo metadata` SBOM artifact (`smp-sbom-metadata`) on every run.

See [`SECURITY.md`](SECURITY.md) for vulnerability reporting and scope.

## Quickstart

### Install Prebuilt Binaries (`v2.0.2`)

Download the archive and `SHA256SUMS.txt` from [GitHub Releases (`v2.0.2`)](https://github.com/qira-dev/ShellMind-Pilot/releases/tag/v2.0.2):

```bash
# Linux (x86_64)
curl -LO https://github.com/qira-dev/ShellMind-Pilot/releases/download/v2.0.2/shellmind-pilot-linux-x86_64.tar.gz
curl -LO https://github.com/qira-dev/ShellMind-Pilot/releases/download/v2.0.2/SHA256SUMS.txt
sha256sum -c --ignore-missing SHA256SUMS.txt
tar -xzf shellmind-pilot-linux-x86_64.tar.gz
./smp --version
```

```bash
# macOS (arm64)
curl -LO https://github.com/qira-dev/ShellMind-Pilot/releases/download/v2.0.2/shellmind-pilot-macos-arm64.tar.gz
curl -LO https://github.com/qira-dev/ShellMind-Pilot/releases/download/v2.0.2/SHA256SUMS.txt
shasum -a 256 -c --ignore-missing SHA256SUMS.txt
tar -xzf shellmind-pilot-macos-arm64.tar.gz
./smp --version
```

```powershell
# Windows (x86_64)
Invoke-WebRequest -Uri https://github.com/qira-dev/ShellMind-Pilot/releases/download/v2.0.2/shellmind-pilot-windows-x86_64.zip -OutFile shellmind-pilot-windows-x86_64.zip
Expand-Archive -Path shellmind-pilot-windows-x86_64.zip -DestinationPath .\smp-bin -Force
.\smp-bin\smp.exe --version
```

### Build from Source

```bash
cargo build --release --locked -p smp-app -p smp-daemon
./target/release/smp --version
./target/release/smp doctor
./target/release/smp doctor --export-bundle smp-doctor.json

# Verify full workspace quality gates
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check advisories bans licenses sources
```

## CLI Reference

| Command | Description |
| :--- | :--- |
| `smp --version` / `-V` | Prints binary version (`smp 2.0.2`). |
| `smp status` | Shows app version and IPC protocol version. |
| `smp doctor [--export-bundle <path>]` | Prints or atomically exports (`0600` Unix) a redacted JSON diagnostic bundle including OS keyring and kill-switch backends. |
| `smp parse <text>` | Runs the local EN/BN grammar parser and prints structured JSON output. |
| `smp serve-mcp [stdio\|127.0.0.1:<port>]` | Validates loopback-only MCP bind address. |
| `smp uninstall [--purge]` | Dry-run safe uninstall preserving user data by default. |
| `smp-daemon [--version]` | Starts the headless single-instance daemon (UDS `0600` on Unix, local-only Named Pipe on Windows). |

## Verified Build & Test Status

- **Latest Release:** [`v2.0.2`](https://github.com/qira-dev/ShellMind-Pilot/releases/tag/v2.0.2) (includes `SHA256SUMS.txt` for all three archives)
- **Linux x86_64 Stripped Release Binaries:** `smp-app` (`409 KB`) · `smp-daemon` (`1.8 MB`)
- **Workspace Tests:** **127 passed, 0 failed** (`66` perception/platform + `61` `smp-*`)
- **Lint & Format:** `cargo fmt --all -- --check` ✅ · `cargo clippy --workspace --all-targets -- -D warnings` ✅ (`0` warnings)
- **Supply Chain:** `cargo deny check advisories bans licenses sources` → `advisories ok, licenses ok, sources ok`
- **Pure-Rust Voice Verification:** `cargo check -p smp-voice --no-default-features` ✅
- **Pure-Rust Keyring Fallback Verification:** `cargo check -p smp-policy --no-default-features` ✅

### Tracked Future Hardware Items
These interactive hardware/GUI items remain intentionally deferred outside headless CI:
1. Optional `cpal` physical microphone stream capture adapter (`smp-voice`, kept out of default pure-Rust build).
2. Live desktop screenshot runs for `iced` GPU Bengali/RTL shaping visual verification and real-world OCR model accuracy comparison.

## Contributing & Changelog

- Contributions are welcome — see [`CONTRIBUTING.md`](CONTRIBUTING.md) for toolchain and CI gates.
- Release history lives in [`CHANGELOG.md`](CHANGELOG.md).

## License

Licensed under the **MIT License** — see [`LICENSE`](LICENSE).
