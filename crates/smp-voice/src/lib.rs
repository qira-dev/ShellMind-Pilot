//! Optional feature-gated voice capture, VAD, local STT, and barge-in cancellation.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

/// Crate identifier used during startup diagnostics and audit tagging.
pub const CRATE_NAME: &str = "smp-voice";

/// Returns the crate version string.
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_metadata_is_populated() {
        assert_eq!(CRATE_NAME, "smp-voice");
        assert_ne!(version(), "");
    }
}
