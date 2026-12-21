//! Headless non-root ShellMind Pilot daemon binary.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

fn main() {
    let _ = smp_proto::version();
}
