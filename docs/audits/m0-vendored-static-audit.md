# M0 Static Audit — Vendored `ShellMind-Vision` `unwrap()`/`expect()` & `unsafe` Triage

- **Total `unwrap()`/`expect()` lines:** `76` (`PROD`: `8`, `#[cfg(test)]`: `68`)
- **Total `unsafe` lines:** `107` (`shellmind-platform-macos`: `66`, `shellmind-platform-windows`: `41`, all other 4 crates: `0`)
- **Rule (`Q001`, `Q138–Q142`):** Vendored crates remain immutable. Every production call from `smp-kernel` into `shellmind-*` MUST pass through validated bounds + `catch_unwind` isolation with emergency `InputGuard` release.

## Production-Path `unwrap()`/`expect()` Sites

| Crate | File | Line | Scope | Snippet |
|---|---|---|---|---|
| `shellmind-platform-linux` | `crates/shellmind-platform-linux/src/clipboard.rs` | `21` | `PROD` | `let res = f(guard.as_mut().expect("clipboard initialized"));` |
| `shellmind-platform-linux` | `crates/shellmind-platform-linux/src/portal_input.rs` | `170` | `PROD` | `let active = guard.as_ref().expect("just initialized");` |
| `shellmind-platform-linux` | `crates/shellmind-platform-linux/src/portal_input.rs` | `202` | `PROD` | `let active = guard.as_ref().expect("just initialized");` |
| `shellmind-platform-linux` | `crates/shellmind-platform-linux/src/portal_input.rs` | `233` | `PROD` | `let active = guard.as_ref().expect("just initialized");` |
| `shellmind-platform-linux` | `crates/shellmind-platform-linux/src/portal_input.rs` | `263` | `PROD` | `let active = guard.as_ref().expect("just initialized");` |
| `shellmind-platform-linux` | `crates/shellmind-platform-linux/src/portal_input.rs` | `296` | `PROD` | `let active = guard.as_ref().expect("just initialized");` |
| `shellmind-platform-macos` | `crates/shellmind-platform-macos/src/screencapturekit.rs` | `134` | `PROD` | `unsafe { Retained::retain(content) }.expect("non-null content pointer");` |
| `shellmind-platform-macos` | `crates/shellmind-platform-macos/src/screencapturekit.rs` | `229` | `PROD` | `let image = take_cg_image(image).expect("non-null CGImage pointer");` |

## Summary by Crate

| Crate | Total | PROD | Test |
|---|---|---|---|
| `shellmind-core` | `23` | `0` | `23` |
| `shellmind-platform` | `6` | `0` | `6` |
| `shellmind-platform-linux` | `14` | `6` | `8` |
| `shellmind-platform-macos` | `4` | `2` | `2` |
| `shellmind-platform-windows` | `0` | `0` | `0` |
| `shellmind-vision` | `29` | `0` | `29` |
