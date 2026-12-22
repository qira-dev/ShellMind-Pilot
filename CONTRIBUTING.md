# Contributing to ShellMind Pilot

Thank you for contributing to ShellMind Pilot (`smp`). Every change must preserve its safety invariants, pure-Rust defaults, and clean cross-OS CI matrix.

## Prerequisites

- **Rust:** `1.92` or newer (`edition = "2024"`).
- **Linux system libraries** (for full workspace builds):
  ```bash
  sudo apt-get update
  sudo apt-get install -y --no-install-recommends \
    libdbus-1-dev libxcb1-dev libxcb-randr0-dev libxcb-xtest0-dev \
    libxcb-shm0-dev pkg-config
  ```
- **Optional:** [`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny) for supply-chain policy checks.

## Engineering Rules

1. **No unsafe or panics in `smp-*` crates:** All 12 `smp-*` crates enforce `#![forbid(unsafe_code)]` and `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]`.
2. **Zero plaintext secrets:** Never commit API keys, tokens, or credentials; use `api_key_ref` resolved through `PlatformKeyringStore`.
3. **Pure-Rust defaults:** Keep optional native hardware drivers behind explicit Cargo features (`smp-voice`, `smp-policy` must continue to pass `--no-default-features`).
4. **Fail-closed safety:** Prefer explicit errors and safe stops over silent fallbacks or heuristic bypasses.

## Required Local Checks

Before opening a pull request, run:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check -p smp-voice --no-default-features
cargo check -p smp-policy --no-default-features
cargo deny check advisories bans licenses sources
```

## Pull Request Guidelines

- Keep PRs focused and scoped to one logical change.
- Include unit or regression tests for bug fixes and new safety/policy invariants.
- Update documentation (`README.md`, `CHANGELOG.md`) when behavior or CLI flags change.
