//! Event-driven native UI state machine (`smp-ui`): `wgpu` + `tiny-skia` CPU fallback,
//! remote-transmission indicator (`Q147`), `300–500 ms` confirm-dialog debounce (`Q104`),
//! and crash-is-auto-deny semantics (`Q009`).

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

pub mod text_layout;
pub use text_layout::{
    ScriptProfile, ShapedLabelSpec, TextDirection, detect_direction, detect_script_profile,
    recommended_font_fallbacks,
};

/// Crate identifier used during startup diagnostics and audit tagging.
pub const CRATE_NAME: &str = "smp-ui";

/// Default monotonic input-arm debounce for high-risk confirm dialogs (`Q104`).
pub const CONFIRM_DEBOUNCE_DEFAULT: Duration = Duration::from_millis(400);

/// Canonical window title excluded from self-click automation (`Q072`).
pub const CONFIRM_WINDOW_TITLE: &str = "ShellMind Pilot — Confirm";

/// Returns the crate version string.
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Renderer selection with automatic CPU fallback when GPU/Vulkan is unavailable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RendererMode {
    Wgpu,
    TinySkiaCpuFallback,
}

/// Picks `wgpu` when GPU is available and not forced to CPU, otherwise `tiny-skia`.
pub const fn select_renderer(gpu_available: bool, force_cpu: bool) -> RendererMode {
    if gpu_available && !force_cpu {
        RendererMode::Wgpu
    } else {
        RendererMode::TinySkiaCpuFallback
    }
}

/// Outcome of a high-risk confirmation prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfirmOutcome {
    Pending,
    IgnoredDebounce,
    Approved,
    Denied,
    AutoDeniedCrashAbort,
}

/// Monotonic confirm-dialog guard enforcing `Q104` debounce and `Q009` crash auto-deny.
#[derive(Debug)]
pub struct ConfirmDialogGuard {
    opened_at: Instant,
    debounce: Duration,
    outcome: ConfirmOutcome,
}

impl ConfirmDialogGuard {
    /// Opens a new confirm dialog armed only after `debounce` elapses.
    pub const fn open(opened_at: Instant, debounce: Duration) -> Self {
        Self {
            opened_at,
            debounce,
            outcome: ConfirmOutcome::Pending,
        }
    }

    /// Returns whether approval inputs are currently armed.
    pub fn is_armed(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.opened_at) >= self.debounce
    }

    /// Handles an approve click; ignores clicks received before the debounce window (`Q104`).
    pub fn on_approve(&mut self, now: Instant) -> ConfirmOutcome {
        if self.outcome != ConfirmOutcome::Pending {
            return self.outcome;
        }
        if !self.is_armed(now) {
            return ConfirmOutcome::IgnoredDebounce;
        }
        self.outcome = ConfirmOutcome::Approved;
        self.outcome
    }

    /// Explicit deny is always accepted immediately (never debounced).
    pub fn on_deny(&mut self) -> ConfirmOutcome {
        if self.outcome == ConfirmOutcome::Pending {
            self.outcome = ConfirmOutcome::Denied;
        }
        self.outcome
    }

    /// Invoked if `smp-ui` crashes or disconnects mid-prompt (`Q009`).
    pub fn on_ui_disconnect(&mut self) -> ConfirmOutcome {
        if self.outcome == ConfirmOutcome::Pending {
            self.outcome = ConfirmOutcome::AutoDeniedCrashAbort;
        }
        self.outcome
    }

    /// Current outcome state.
    pub const fn outcome(&self) -> ConfirmOutcome {
        self.outcome
    }
}

/// Event-driven top-level UI status model (0% idle redraws when unchanged).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiStatusModel {
    pub renderer: RendererMode,
    pub remote_transmitting: bool,
    pub mic_active: bool,
    pub drive_active: bool,
    pub paused_by_human: bool,
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn crate_metadata_is_populated() {
        assert_eq!(CRATE_NAME, "smp-ui");
        assert_ne!(version(), "");
    }

    #[test]
    fn renderer_falls_back_to_tiny_skia() {
        assert_eq!(select_renderer(true, false), RendererMode::Wgpu);
        assert_eq!(
            select_renderer(true, true),
            RendererMode::TinySkiaCpuFallback
        );
        assert_eq!(
            select_renderer(false, false),
            RendererMode::TinySkiaCpuFallback
        );
    }

    #[test]
    fn confirm_dialog_debounces_approve_and_auto_denies_on_crash() {
        let t0 = Instant::now();
        let mut dlg = ConfirmDialogGuard::open(t0, CONFIRM_DEBOUNCE_DEFAULT);
        assert_eq!(
            dlg.on_approve(t0 + Duration::from_millis(120)),
            ConfirmOutcome::IgnoredDebounce
        );
        assert_eq!(dlg.outcome(), ConfirmOutcome::Pending);
        assert_eq!(
            dlg.on_approve(t0 + Duration::from_millis(450)),
            ConfirmOutcome::Approved
        );

        let mut crashed = ConfirmDialogGuard::open(t0, CONFIRM_DEBOUNCE_DEFAULT);
        assert_eq!(
            crashed.on_ui_disconnect(),
            ConfirmOutcome::AutoDeniedCrashAbort
        );
    }
}
