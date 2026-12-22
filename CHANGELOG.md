# Changelog

All notable changes to ShellMind Pilot (`smp`) are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Fixed
- Converted all 7 `README.md` display equations to GitHub-native ```` ```math ```` fenced blocks so GitHub MathJax renders underscores (`offset_ms`, `ts_utc`, `is_speech`) and multi-line `\begin{cases}` cleanly without parser errors.

### Added
- Prebuilt binary installation instructions (`v2.0.2`) and `providers.toml` example (zero plaintext secrets) in `README.md`.
- Live GitHub Release badge in `README.md`.
- Community & governance files: `SECURITY.md`, `CONTRIBUTING.md`, `CHANGELOG.md`, `.github/dependabot.yml`, and `.github/ISSUE_TEMPLATE/`.
- Workspace package metadata (`description`, `homepage`, updated `keywords`) in `Cargo.toml`.

## [2.0.2] - 2026-12-22

### Added
- Standalone 18-crate Pure-Rust workspace (`edition = "2024"`, `rust-version = "1.92"`), with all 12 `smp-*` crates enforcing `#![forbid(unsafe_code)]`.
- Vendor-agnostic provider & smart model registry (`crates/smp-brain/src/registry.rs`) supporting 5 wire API formats (`anthropic_messages`, `chat_completions`, `responses`, `google_interactions`, `google_generate_content`) and `smart_configuration` auto-population.
- Native OS Keyring secret vault (`PlatformKeyringStore` via `keyring = "3"`, feature-gated with pure-Rust fallback).
- Headless daemon (`smp-daemon`) with Unix UDS (`0600` + `peer_cred`) and Windows Named Pipe (`first_pipe_instance`, `reject_remote_clients`, `SessionToken`).
- Monotonic `Esc×2` kill-switch (`smp-kill`) and Wayland fail-closed guard.
- Transactional `L0 → L3` fail-closed action kernel (`smp-kernel`) with `UndoJournal`, `ClipboardGuard`, `SignedPlaybook`, and Unicode-scalar Levenshtein OCR CER/WER scorer.
- Pure-Rust default voice pipeline (`smp-voice`) with `BoundedPcmBuffer`, `RmsVad`, `SttBackend`, and barge-in abort.
- Indic/RTL `text_layout` (`smp-ui`) and `400 ms` confirm-dialog debounce with crash-is-auto-deny.
- `smp doctor --export-bundle <path>` (`0600` Unix, redacted JSON diagnostics).
- Cross-OS GitHub Actions CI & Release workflows (`Linux x86_64`, `Windows x86_64`, `macOS arm64`) with `cargo-deny`, SBOM snapshot artifact, and `SHA256SUMS.txt`.
