//! Separate-process OS-native click-through overlay coordinator (`smp-overlay`, `Q013`).

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Crate identifier used during startup diagnostics and audit tagging.
pub const CRATE_NAME: &str = "smp-overlay";

/// Returns the crate version string.
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Selected click-through overlay backend per platform/compositor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverlayBackend {
    Win32Layered,
    MacOsNsWindow,
    LinuxWlrLayerShell,
    LinuxX11XFixes,
    GnomeWaylandFloatingPill,
}

/// Desktop compositor snapshot for selecting the overlay backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayEnvironment {
    pub is_windows: bool,
    pub is_macos: bool,
    pub is_wayland: bool,
    pub supports_wlr_layer_shell: bool,
    pub has_x11: bool,
}

impl DisplayEnvironment {
    /// Selects the best click-through overlay backend, falling back cleanly on GNOME Wayland.
    pub const fn select_backend(&self) -> OverlayBackend {
        if self.is_windows {
            OverlayBackend::Win32Layered
        } else if self.is_macos {
            OverlayBackend::MacOsNsWindow
        } else if self.is_wayland && self.supports_wlr_layer_shell {
            OverlayBackend::LinuxWlrLayerShell
        } else if self.has_x11 {
            OverlayBackend::LinuxX11XFixes
        } else {
            OverlayBackend::GnomeWaylandFloatingPill
        }
    }
}

/// Screen-space highlight badge rendered on the click-through overlay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OverlayBox {
    pub ref_id: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Validation errors for overlay frame updates.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum OverlayError {
    #[error("overlay box count {count} exceeds hard cap {max}")]
    TooManyBoxes { count: usize, max: usize },
    #[error("overlay box '{0}' has zero width or height")]
    EmptyBox(String),
}

/// Hard cap on simultaneously drawn overlay boxes to prevent GPU/CPU floods.
pub const MAX_OVERLAY_BOXES: usize = 256;

/// Validates an overlay frame before rendering.
pub fn validate_frame(boxes: &[OverlayBox]) -> Result<(), OverlayError> {
    if boxes.len() > MAX_OVERLAY_BOXES {
        return Err(OverlayError::TooManyBoxes {
            count: boxes.len(),
            max: MAX_OVERLAY_BOXES,
        });
    }
    for b in boxes {
        if b.width == 0 || b.height == 0 {
            return Err(OverlayError::EmptyBox(b.ref_id.clone()));
        }
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn crate_metadata_is_populated() {
        assert_eq!(CRATE_NAME, "smp-overlay");
        assert_ne!(version(), "");
    }

    #[test]
    fn selects_expected_backend_per_compositor() {
        let gnome = DisplayEnvironment {
            is_windows: false,
            is_macos: false,
            is_wayland: true,
            supports_wlr_layer_shell: false,
            has_x11: false,
        };
        assert_eq!(
            gnome.select_backend(),
            OverlayBackend::GnomeWaylandFloatingPill
        );
        let wlroots = DisplayEnvironment {
            supports_wlr_layer_shell: true,
            ..gnome
        };
        assert_eq!(wlroots.select_backend(), OverlayBackend::LinuxWlrLayerShell);
    }

    #[test]
    fn validates_overlay_frame_bounds() {
        let ok = vec![OverlayBox {
            ref_id: "@e1".to_owned(),
            x: 10,
            y: 20,
            width: 100,
            height: 40,
        }];
        assert!(validate_frame(&ok).is_ok());

        let zero = vec![OverlayBox {
            ref_id: "@e2".to_owned(),
            x: 0,
            y: 0,
            width: 0,
            height: 10,
        }];
        assert!(matches!(
            validate_frame(&zero),
            Err(OverlayError::EmptyBox(_))
        ));
    }
}
