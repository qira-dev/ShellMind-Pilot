//! Optional feature-gated voice pipeline (`smp-voice`, `Q106`).
//!
//! Default build is 100% Pure Rust with zero C++/audio symbols. Releases microphone
//! state when idle, bounds PCM capture memory, defines a vendor-agnostic [`SttBackend`]
//! trait for external STT (local CLI/sidecar or BYOK API), and wires barge-in directly
//! to [`smp_kill::KillSwitch`].

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::Instant;

use serde::{Deserialize, Serialize};
use smp_kill::KillSwitch;

/// Crate identifier used during startup diagnostics and audit tagging.
pub const CRATE_NAME: &str = "smp-voice";

/// Default target sample rate for STT engines (16 kHz mono PCM).
pub const DEFAULT_SAMPLE_RATE_HZ: u32 = 16_000;

/// Hard default cap on buffered capture duration (30 s at 16 kHz mono = 480,000 samples).
pub const DEFAULT_MAX_PCM_SAMPLES: usize = 16_000 * 30;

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

/// PCM audio format descriptor passed between capture and STT backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioFormat {
    pub sample_rate_hz: u32,
    pub channels: u16,
}

impl Default for AudioFormat {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            channels: 1,
        }
    }
}

/// Bounded PCM capture buffer that drops/clears samples when idle (privacy + OOM guard).
#[derive(Debug, Clone)]
pub struct BoundedPcmBuffer {
    format: AudioFormat,
    max_samples: usize,
    samples: Vec<f32>,
    dropped_samples: usize,
}

impl BoundedPcmBuffer {
    /// Creates a new bounded buffer with the given format and hard sample limit.
    pub const fn new(format: AudioFormat, max_samples: usize) -> Self {
        Self {
            format,
            max_samples,
            samples: Vec::new(),
            dropped_samples: 0,
        }
    }

    /// Current audio format.
    pub const fn format(&self) -> AudioFormat {
        self.format
    }

    /// Number of buffered samples.
    pub const fn len(&self) -> usize {
        self.samples.len()
    }

    /// Returns `true` if no samples are currently buffered.
    pub const fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// Total samples dropped because the hard cap was reached.
    pub const fn dropped_samples(&self) -> usize {
        self.dropped_samples
    }

    /// Appends normalized PCM samples up to `max_samples`, tracking overflows.
    pub fn push(&mut self, frame: &[f32]) {
        let remaining = self.max_samples.saturating_sub(self.samples.len());
        let take = frame.len().min(remaining);
        if take > 0 {
            self.samples.extend_from_slice(&frame[..take]);
        }
        self.dropped_samples = self
            .dropped_samples
            .saturating_add(frame.len().saturating_sub(take));
    }

    /// Drains all buffered samples and clears memory immediately.
    pub fn take_all(&mut self) -> Vec<f32> {
        self.dropped_samples = 0;
        std::mem::take(&mut self.samples)
    }

    /// Zeroes and clears all buffered samples on idle/release.
    pub fn clear(&mut self) {
        self.samples.fill(0.0);
        self.samples.clear();
        self.dropped_samples = 0;
    }
}

/// Errors produced by audio capture or STT backends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SttError {
    /// No audio capture device or STT backend is configured/available.
    Unavailable(String),
    /// Invalid executable or configuration rejected fail-closed.
    InvalidConfig(String),
    /// External STT process or API returned an error.
    Failed(String),
}

impl std::fmt::Display for SttError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable(msg) => write!(f, "voice backend unavailable: {msg}"),
            Self::InvalidConfig(msg) => write!(f, "invalid STT config: {msg}"),
            Self::Failed(msg) => write!(f, "STT failed: {msg}"),
        }
    }
}

impl std::error::Error for SttError {}

/// Transcribed utterance returned by an [`SttBackend`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transcript {
    pub text: String,
    pub language: Option<String>,
    pub confidence: Option<f32>,
}

/// Vendor-agnostic speech-to-text backend abstraction (`Q106`).
///
/// Users may wire local external STT binaries (argv-only, no shell), Whisper sidecars,
/// or custom BYOK endpoints implementing this trait.
pub trait SttBackend: Send + Sync {
    /// Human-readable backend identifier.
    fn backend_name(&self) -> &str;

    /// Transcribes a normalized PCM buffer in the specified audio format.
    fn transcribe(
        &self,
        pcm: &[f32],
        format: AudioFormat,
        language_hint: Option<&str>,
    ) -> Result<Transcript, SttError>;
}

/// Validated argv-only configuration for external CLI/sidecar STT binaries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalSttConfig {
    pub executable: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub language_hint: Option<String>,
}

impl ExternalSttConfig {
    /// Validates executable name/path without invoking any shell.
    pub fn validate(&self) -> Result<(), SttError> {
        let exe = self.executable.trim();
        if exe.is_empty() {
            return Err(SttError::InvalidConfig(
                "STT executable cannot be empty".to_owned(),
            ));
        }
        if exe.contains([';', '|', '&', '`', '$', '\n', '\r']) {
            return Err(SttError::InvalidConfig(
                "STT executable contains forbidden shell metacharacters".to_owned(),
            ));
        }
        Ok(())
    }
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
    buffer: BoundedPcmBuffer,
}

impl VoicePipeline {
    /// Creates a new idle pipeline with microphone physically released.
    pub const fn new(vad: RmsVad, kill_switch: KillSwitch) -> Self {
        Self {
            state: VoiceState::IdleMicReleased,
            vad,
            kill_switch,
            buffer: BoundedPcmBuffer::new(
                AudioFormat {
                    sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
                    channels: 1,
                },
                DEFAULT_MAX_PCM_SAMPLES,
            ),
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

    /// Current number of buffered PCM samples.
    pub const fn buffered_samples(&self) -> usize {
        self.buffer.len()
    }

    /// Starts push-to-talk capture.
    pub fn start_push_to_talk(&mut self) {
        self.buffer.clear();
        self.state = VoiceState::Listening;
    }

    /// Stops capture, clears buffered PCM, and releases microphone state immediately.
    pub fn stop_and_release(&mut self) {
        self.buffer.clear();
        self.state = VoiceState::IdleMicReleased;
    }

    /// Stops capture and transcribes buffered audio via the given [`SttBackend`],
    /// always clearing PCM memory afterwards.
    pub fn stop_and_transcribe(
        &mut self,
        backend: &dyn SttBackend,
        language_hint: Option<&str>,
    ) -> Result<Transcript, SttError> {
        let pcm = self.buffer.take_all();
        let format = self.buffer.format();
        self.state = VoiceState::IdleMicReleased;
        if pcm.is_empty() {
            return Err(SttError::Unavailable("no audio frames captured".to_owned()));
        }
        backend.transcribe(&pcm, format, language_hint)
    }

    /// Processes an incoming audio frame; buffers while listening and triggers
    /// `smp-kill` on barge-in speech.
    pub fn on_frame(&mut self, samples: &[f32], barge_in_enabled: bool) -> bool {
        if !self.is_mic_active() {
            return false;
        }
        self.buffer.push(samples);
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

    struct MockStt;

    impl SttBackend for MockStt {
        fn backend_name(&self) -> &'static str {
            "mock-stt"
        }

        fn transcribe(
            &self,
            pcm: &[f32],
            format: AudioFormat,
            language_hint: Option<&str>,
        ) -> Result<Transcript, SttError> {
            assert_eq!(format.sample_rate_hz, DEFAULT_SAMPLE_RATE_HZ);
            assert_ne!(pcm, []);
            Ok(Transcript {
                text: "থামো".to_owned(),
                language: language_hint.map(str::to_owned),
                confidence: Some(0.95),
            })
        }
    }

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
        assert_eq!(vp.buffered_samples(), 0);
    }

    #[test]
    fn bounded_buffer_caps_samples_and_clears_on_release() {
        let mut buf = BoundedPcmBuffer::new(AudioFormat::default(), 4);
        buf.push(&[0.1, 0.2, 0.3]);
        assert_eq!(buf.len(), 3);
        assert_eq!(buf.dropped_samples(), 0);

        buf.push(&[0.4, 0.5, 0.6]);
        assert_eq!(buf.len(), 4);
        assert_eq!(buf.dropped_samples(), 2);

        buf.clear();
        assert!(buf.is_empty());
        assert_eq!(buf.dropped_samples(), 0);
    }

    #[test]
    fn stop_and_transcribe_uses_stt_backend_and_clears_pcm() {
        let mut vp = VoicePipeline::new(RmsVad::default(), KillSwitch::new());
        vp.start_push_to_talk();
        let speech = [0.3f32; 160];
        assert!(vp.on_frame(&speech, false));
        let transcript = vp
            .stop_and_transcribe(&MockStt, Some("bn"))
            .expect("transcribe");
        assert_eq!(transcript.text, "থামো");
        assert_eq!(transcript.language.as_deref(), Some("bn"));
        assert_eq!(vp.state(), VoiceState::IdleMicReleased);
        assert_eq!(vp.buffered_samples(), 0);
    }

    #[test]
    fn external_stt_config_rejects_shell_injection() {
        let valid = ExternalSttConfig {
            executable: "whisper-cli".to_owned(),
            args: vec!["--model".to_owned(), "base".to_owned()],
            language_hint: Some("bn".to_owned()),
        };
        assert!(valid.validate().is_ok());

        let bad = ExternalSttConfig {
            executable: "whisper; rm -rf /".to_owned(),
            args: Vec::new(),
            language_hint: None,
        };
        assert!(matches!(bad.validate(), Err(SttError::InvalidConfig(_))));
    }
}
