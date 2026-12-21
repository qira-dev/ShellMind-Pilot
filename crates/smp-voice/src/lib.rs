//! Optional feature-gated voice pipeline (`smp-voice`, `Q106`).
//!
//! Default build is 100% Pure Rust with zero C++/audio symbols. Releases microphone
//! state when idle and wires barge-in directly to [`smp_kill::KillSwitch`].

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::Instant;

use serde::{Deserialize, Serialize};
use smp_kill::KillSwitch;

/// Crate identifier used during startup diagnostics and audit tagging.
pub const CRATE_NAME: &str = "smp-voice";

/// Returns the crate version string.
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Physical capture state of the voice pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceState {
    IdleMicReleased,
    Listening,
    BargeInTriggered,
}

/// Lightweight allocation-free RMS energy voice activity detector.
#[derive(Debug, Clone, Copy)]
pub struct RmsVad {
    threshold: f32,
}

impl Default for RmsVad {
    fn default() -> Self {
        Self { threshold: 0.05 }
    }
}

impl RmsVad {
    /// Creates a VAD detector with the given RMS threshold.
    pub const fn new(threshold: f32) -> Self {
        Self { threshold }
    }

    /// Returns `true` if the normalized PCM frame exceeds the speech energy threshold.
    pub fn is_speech(&self, samples: &[f32]) -> bool {
        if samples.is_empty() {
            return false;
        }
        let sum_sq: f32 = samples.iter().map(|s| s * s).sum();
        let rms = (sum_sq / samples.len() as f32).sqrt();
        rms >= self.threshold
    }
}

/// Voice capture state machine wired to [`KillSwitch`] for instant barge-in abort.
#[derive(Debug)]
pub struct VoicePipeline {
    state: VoiceState,
    vad: RmsVad,
    kill_switch: KillSwitch,
}

impl VoicePipeline {
    /// Creates a new idle pipeline with microphone physically released.
    pub const fn new(vad: RmsVad, kill_switch: KillSwitch) -> Self {
        Self {
            state: VoiceState::IdleMicReleased,
            vad,
            kill_switch,
        }
    }

    /// Current pipeline state.
    pub const fn state(&self) -> VoiceState {
        self.state
    }

    /// Returns `true` when the microphone capture indicator must be shown.
    pub const fn is_mic_active(&self) -> bool {
        matches!(self.state, VoiceState::Listening)
    }

    /// Starts push-to-talk capture.
    pub const fn start_push_to_talk(&mut self) {
        self.state = VoiceState::Listening;
    }

    /// Stops capture and releases microphone state immediately.
    pub const fn stop_and_release(&mut self) {
        self.state = VoiceState::IdleMicReleased;
    }

    /// Processes an incoming audio frame; triggers `smp-kill` on barge-in speech.
    pub fn on_frame(&mut self, samples: &[f32], barge_in_enabled: bool) -> bool {
        if !self.is_mic_active() {
            return false;
        }
        let speech = self.vad.is_speech(samples);
        if speech && barge_in_enabled {
            self.state = VoiceState::BargeInTriggered;
            self.kill_switch.trigger_abort(Instant::now());
        }
        speech
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn crate_metadata_is_populated() {
        assert_eq!(CRATE_NAME, "smp-voice");
        assert_ne!(version(), "");
    }

    #[test]
    fn push_to_talk_releases_mic_and_barge_in_trips_kill_switch() {
        let ks = KillSwitch::new();
        let mut vp = VoicePipeline::new(RmsVad::default(), ks.clone());
        assert_eq!(vp.state(), VoiceState::IdleMicReleased);
        assert!(!vp.is_mic_active());

        vp.start_push_to_talk();
        assert!(vp.is_mic_active());

        let silence = [0.0f32; 160];
        assert!(!vp.on_frame(&silence, true));
        assert!(!ks.is_tripped());

        let speech = [0.4f32; 160];
        assert!(vp.on_frame(&speech, true));
        assert!(ks.is_tripped());
        assert_eq!(vp.state(), VoiceState::BargeInTriggered);

        vp.stop_and_release();
        assert_eq!(vp.state(), VoiceState::IdleMicReleased);
        assert!(!vp.is_mic_active());
    }
}
