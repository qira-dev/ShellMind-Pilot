//! Separate-process OS-native click-through HUD and target highlight overlay adapters.

#![warn(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

/// Crate identifier used during startup diagnostics and audit tagging.
pub const CRATE_NAME: &str = "smp-overlay";

/// Returns the crate version string.
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_metadata_is_populated() {
        assert_eq!(CRATE_NAME, "smp-overlay");
        assert_ne!(version(), "");
    }
}
