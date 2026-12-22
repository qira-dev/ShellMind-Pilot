# Security Policy

## Supported Versions

| Version | Supported |
| :--- | :--- |
| `2.0.x` | Yes |
| `< 2.0.0` | No |

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.

Instead, report privately via **GitHub Security Advisories** (`Security` tab → `Report a vulnerability`) on [`qira-dev/ShellMind-Pilot`](https://github.com/qira-dev/ShellMind-Pilot/security/advisories/new).

Include:
1. Affected crate(s) and version (`smp --version`).
2. Platform / OS and display server (X11, Wayland, Windows, macOS).
3. Minimal reproduction steps or proof-of-concept.
4. Expected vs. actual security invariant violated (e.g., IPC boundary, keyring secret handling, kill-switch latency, policy bypass, redirect guard, or audit chain).

## Security Scope

High-priority areas:
- Owner-only local IPC (`smp-proto`, `smp-daemon`: Unix UDS `0600` + `peer_cred`, Windows Named Pipe `reject_remote_clients`, `SessionToken` constant-time comparison).
- Policy, confirmation debounce, and fail-closed execution (`smp-policy`, `smp-ui`, `smp-kernel`, `smp-kill`).
- Secret storage and redaction (`PlatformKeyringStore`, `smp doctor --export-bundle`, `api_key_ref` resolution).
- BYOK HTTP redirect guards and loopback-only MCP binding (`smp serve-mcp`).
- SHA-256 hash-chained `SQLite WAL` audit integrity (`smp-db`).
- Supply-chain policy (`deny.toml` and `smp-sbom-metadata`).

## Response Expectations

Reports are acknowledged as soon as practical and triaged by severity. Coordinated disclosure is appreciated so fixes can ship with regression tests before public advisories.
