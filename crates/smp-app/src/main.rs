//! User-facing ShellMind Pilot launcher and CLI.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

fn main() {
    let _ = smp_proto::version();
}
