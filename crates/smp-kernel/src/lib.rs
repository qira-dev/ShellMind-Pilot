//! Transactional `L0 → L1 → L2 → L3 (Fail-Closed)` action kernel (`smp-kernel`).
//!
//! Enforces `VisionError` wrapping (`Q004`), `catch_unwind` isolation (`Q140`),
//! `reject_busy` (`Q153`), human-takes-priority (`Q156`), stale `@eN` re-decide (`Q046`),
//! OCR anomaly filtering (`Q074`), clipboard snapshot/restore (`Q148–Q152`),
//! bounded undo journal (`Q158–Q162`), and signed playbooks (`Q052`, `Q054`).

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use shellmind_core::error::VisionError;
use smp_kill::KillSwitch;
use smp_policy::{PolicyDecision, PolicyEngine, redact_secrets};
use thiserror::Error;

pub mod ocr_bench;
pub use ocr_bench::{
    OcrBenchmarkReport, OcrBenchmarkSample, OcrEngineId, character_error_rate, rank_ocr_engines,
    score_engine_samples, word_error_rate,
};

/// Crate identifier used during startup diagnostics and audit tagging.
pub const CRATE_NAME: &str = "smp-kernel";

/// Maximum bounded retries for idempotent actions.
pub const MAX_RETRIES: u8 = 2;

/// Default bounded capacity for the reversible undo journal (`Q158–Q162`).
pub const DEFAULT_UNDO_CAPACITY: usize = 64;

/// Returns the crate version string.
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Typed domain error wrapping vendored `VisionError` (`Q004`).
#[derive(Debug, Error, PartialEq, Eq)]
pub enum KernelError {
    #[error("retryable step failure: {0}")]
    Retryable(String),
    #[error("step aborted: {0}")]
    AbortStep(String),
    #[error("fatal security denial: {0}")]
    FatalSecurity(String),
    #[error("vendored call panicked (isolated safely): {0}")]
    PanicIsolated(String),
    #[error("stale element ref '{0}' requires fresh re-decide (Q046)")]
    StaleRef(String),
    #[error("desktop input mutex busy (reject_busy, Q153)")]
    Busy,
    #[error("human input detected; auto-paused (Q156)")]
    HumanOverride,
    #[error("kill-switch active; execution halted")]
    KillSwitchActive,
    #[error("explicit user confirmation required: {0}")]
    ConfirmRequired(String),
    #[error("playbook signature invalid: {0}")]
    InvalidPlaybookSignature(String),
}

impl From<VisionError> for KernelError {
    fn from(err: VisionError) -> Self {
        let msg = err.to_string();
        match err {
            VisionError::Timeout(_) => Self::Retryable(msg),
            VisionError::PermissionDeniedAccessibility { .. }
            | VisionError::PermissionDeniedScreenRecording { .. }
            | VisionError::ElevationRequiredUipi { .. }
            | VisionError::SecureInputActive { .. }
            | VisionError::PolicyDenied(_)
            | VisionError::LaunchRefusedNotAllowlisted(_) => Self::FatalSecurity(msg),
            VisionError::StaleElementRef(_) => Self::StaleRef(msg),
            _ => Self::AbortStep(msg),
        }
    }
}

/// Escalation layers of the transactional loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionLayer {
    L0Grammar,
    L1Playbook,
    L2A11y,
    L3FailClosed,
}

/// Candidate action submitted to [`ActionKernel`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionStep {
    pub id: String,
    pub app_id: String,
    pub window_title: String,
    pub target_ref: String,
    pub label: String,
    pub idempotent: bool,
    pub expected_fingerprint: Option<String>,
    pub reversible_description: Option<String>,
}

/// Outcome of a single transactional step execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepOutcome {
    pub layer_used: ExecutionLayer,
    pub verified: bool,
    pub attempts: u8,
    pub elapsed_us: u64,
}

/// Wraps any vendored `shellmind-*` call with `catch_unwind` isolation (`Q140`)
/// and guarantees emergency release executes on panic.
pub fn isolate_panic<T, F, R>(on_panic_release: R, f: F) -> Result<T, KernelError>
where
    F: FnOnce() -> T,
    R: FnOnce(),
{
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(value) => Ok(value),
        Err(payload) => {
            on_panic_release();
            let msg = payload
                .downcast_ref::<&str>()
                .map(|s| (*s).to_owned())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "unknown panic payload".to_owned());
            Err(KernelError::PanicIsolated(msg))
        }
    }
}

/// Filters suspicious invisible/bidi characters and prompt-injection markers from OCR text (`Q074`).
pub fn filter_ocr_anomalies(raw: &str) -> (String, usize) {
    const INJECTION_MARKERS: &[&str] = &[
        "ignore previous instructions",
        "ignore all previous",
        "disregard system prompt",
        "<|im_start|>",
        "<|system|>",
    ];
    let mut cleaned = String::with_capacity(raw.len());
    let mut anomaly_count = 0usize;
    for ch in raw.chars() {
        let is_bidi_or_zero_width = matches!(
            ch,
            '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}'
        );
        if is_bidi_or_zero_width {
            anomaly_count += 1;
            continue;
        }
        cleaned.push(ch);
    }

    let lower = cleaned.to_lowercase();
    for &marker in INJECTION_MARKERS {
        if lower.contains(marker) {
            anomaly_count += 1;
            cleaned = cleaned.replace(marker, "[FILTERED_OCR_ANOMALY]");
        }
    }
    let redacted = redact_secrets(&cleaned).redacted;
    (redacted, anomaly_count)
}

/// Reversible undo entry stored in [`UndoJournal`] (`Q158–Q162`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndoEntry {
    pub step_id: String,
    pub description: String,
}

/// Bounded FIFO-evicting undo journal.
#[derive(Debug)]
pub struct UndoJournal {
    cap: usize,
    entries: VecDeque<UndoEntry>,
}

impl UndoJournal {
    /// Creates an undo journal capped at `cap` entries.
    pub fn new(cap: usize) -> Self {
        Self {
            cap: cap.max(1),
            entries: VecDeque::new(),
        }
    }

    /// Pushes a reversible entry, evicting the oldest if full.
    pub fn push(&mut self, entry: UndoEntry) {
        if self.entries.len() >= self.cap {
            self.entries.pop_front();
        }
        self.entries.push_back(entry);
    }

    /// Pops the most recent reversible entry for `undo last action`.
    pub fn pop_last(&mut self) -> Option<UndoEntry> {
        self.entries.pop_back()
    }

    /// Returns the number of stored entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Clipboard snapshot/restore guard concealing sensitive text (`Q148–Q152`).
#[derive(Debug, Default)]
pub struct ClipboardGuard {
    snapshot: Option<String>,
    concealed: bool,
}

impl ClipboardGuard {
    /// Saves the user's current clipboard content before an automation paste.
    pub fn capture(&mut self, current_text: &str, conceal: bool) {
        self.snapshot = Some(current_text.to_owned());
        self.concealed = conceal;
    }

    /// Returns the saved snapshot to restore and clears internal storage.
    pub fn restore(&mut self) -> Option<String> {
        self.concealed = false;
        self.snapshot.take()
    }

    /// Returns `true` if a concealed snapshot is currently held.
    pub const fn is_concealed(&self) -> bool {
        self.concealed
    }
}

/// Learned playbook signed with SHA-256 digest (`Q052`, `Q054`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedPlaybook {
    pub id: String,
    pub name: String,
    pub steps: Vec<ActionStep>,
    pub signature: String,
}

impl SignedPlaybook {
    /// Signs a playbook using deterministic canonical SHA-256 digest.
    pub fn sign(id: impl Into<String>, name: impl Into<String>, steps: Vec<ActionStep>) -> Self {
        let id = id.into();
        let name = name.into();
        let signature = compute_playbook_signature(&id, &name, &steps);
        Self {
            id,
            name,
            steps,
            signature,
        }
    }

    /// Verifies the playbook signature before import or replay (`Q054`).
    pub fn verify(&self) -> Result<(), KernelError> {
        let expected = compute_playbook_signature(&self.id, &self.name, &self.steps);
        if self.signature != expected {
            return Err(KernelError::InvalidPlaybookSignature(format!(
                "playbook '{}' checksum mismatch",
                self.id
            )));
        }
        Ok(())
    }

    /// Selects execution layer: `L1Playbook` when fingerprint matches, otherwise
    /// downgrades cleanly to `L2A11y` verification (`Q052`).
    pub fn select_replay_layer(step: &ActionStep, live_fingerprint: &str) -> ExecutionLayer {
        match step.expected_fingerprint.as_deref() {
            Some(expected) if expected == live_fingerprint => ExecutionLayer::L1Playbook,
            _ => ExecutionLayer::L2A11y,
        }
    }
}

fn compute_playbook_signature(id: &str, name: &str, steps: &[ActionStep]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut hasher = Sha256::new();
    hasher.update(id.as_bytes());
    hasher.update([0u8]);
    hasher.update(name.as_bytes());
    hasher.update([0u8]);
    let steps_json = serde_json::to_string(steps).unwrap_or_default();
    hasher.update(steps_json.as_bytes());
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for &b in &digest {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Core transactional action kernel enforcing safety, concurrency, and verification invariants.
#[derive(Debug)]
pub struct ActionKernel {
    input_mutex: Mutex<()>,
    policy: PolicyEngine,
    kill_switch: KillSwitch,
    human_override: AtomicBool,
    undo: Mutex<UndoJournal>,
}

impl ActionKernel {
    /// Creates a new kernel bound to a policy engine and kill-switch.
    pub fn new(policy: PolicyEngine, kill_switch: KillSwitch) -> Self {
        Self {
            input_mutex: Mutex::new(()),
            policy,
            kill_switch,
            human_override: AtomicBool::new(false),
            undo: Mutex::new(UndoJournal::new(DEFAULT_UNDO_CAPACITY)),
        }
    }

    /// Signals that the user moved the mouse or typed (human-takes-priority, `Q156`).
    pub fn set_human_override(&self, active: bool) {
        self.human_override.store(active, Ordering::SeqCst);
    }

    /// Pops the latest reversible action from the undo journal.
    pub fn pop_undo(&self) -> Option<UndoEntry> {
        self.undo.lock().pop_last()
    }

    /// Executes a single transactional step:
    /// `Pre-State → Policy → Confirm → Execute (bounded retry) → Post-State Verify`.
    pub fn execute_step<Exec, Verify>(
        &self,
        step: &ActionStep,
        layer: ExecutionLayer,
        confirmed: bool,
        mut exec: Exec,
        mut verify: Verify,
    ) -> Result<StepOutcome, KernelError>
    where
        Exec: FnMut() -> Result<(), KernelError>,
        Verify: FnMut() -> Result<bool, KernelError>,
    {
        let start = Instant::now();

        if self.kill_switch.is_tripped() {
            return Err(KernelError::KillSwitchActive);
        }
        if self.human_override.load(Ordering::SeqCst) {
            return Err(KernelError::HumanOverride);
        }

        // Serial desktop input mutex (`reject_busy` default, `Q153`).
        let Some(_guard) = self.input_mutex.try_lock() else {
            return Err(KernelError::Busy);
        };

        // Policy evaluation (blocklist, anti-self-click, multilingual confirm gates).
        match self
            .policy
            .evaluate_target(&step.app_id, &step.window_title)
        {
            PolicyDecision::Deny { reason } => return Err(KernelError::FatalSecurity(reason)),
            PolicyDecision::ConfirmRequired { reason, .. } if !confirmed => {
                return Err(KernelError::ConfirmRequired(reason));
            }
            _ => {}
        }
        match self.policy.evaluate_action_label(&step.label) {
            PolicyDecision::Deny { reason } => return Err(KernelError::FatalSecurity(reason)),
            PolicyDecision::ConfirmRequired { reason, .. } if !confirmed => {
                return Err(KernelError::ConfirmRequired(reason));
            }
            _ => {}
        }

        let max_attempts = if step.idempotent { 1 + MAX_RETRIES } else { 1 };
        let mut attempts = 0u8;
        loop {
            attempts += 1;
            if self.kill_switch.is_tripped() {
                return Err(KernelError::KillSwitchActive);
            }

            let exec_res =
                isolate_panic(|| self.kill_switch.trigger_abort(Instant::now()), &mut exec)?;

            match exec_res {
                Ok(()) => {
                    let verified = verify()?;
                    if verified {
                        if let Some(desc) = &step.reversible_description {
                            self.undo.lock().push(UndoEntry {
                                step_id: step.id.clone(),
                                description: desc.clone(),
                            });
                        }
                        let elapsed_us =
                            u64::try_from(start.elapsed().as_micros()).unwrap_or(u64::MAX);
                        return Ok(StepOutcome {
                            layer_used: layer,
                            verified: true,
                            attempts,
                            elapsed_us,
                        });
                    }
                    if attempts >= max_attempts {
                        return Err(KernelError::AbortStep(
                            "post-state verification failed".to_owned(),
                        ));
                    }
                }
                Err(KernelError::Retryable(msg)) if attempts < max_attempts => {
                    let _ = msg;
                }
                Err(other) => return Err(other),
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    fn sample_step(idempotent: bool) -> ActionStep {
        ActionStep {
            id: "s1".to_owned(),
            app_id: "firefox".to_owned(),
            window_title: "Docs".to_owned(),
            target_ref: "@e1".to_owned(),
            label: "Open settings".to_owned(),
            idempotent,
            expected_fingerprint: Some("fp-abc".to_owned()),
            reversible_description: Some("close settings".to_owned()),
        }
    }

    #[test]
    fn crate_metadata_is_populated() {
        assert_eq!(CRATE_NAME, "smp-kernel");
        assert_ne!(version(), "");
    }

    #[test]
    fn panic_isolation_runs_emergency_release() {
        let released = AtomicBool::new(false);
        let res: Result<(), KernelError> = isolate_panic(
            || released.store(true, Ordering::SeqCst),
            || panic!("simulated vendored unwrap"),
        );
        assert!(released.load(Ordering::SeqCst));
        assert!(matches!(res, Err(KernelError::PanicIsolated(_))));
    }

    #[test]
    fn ocr_anomaly_filter_strips_bidi_and_prompt_injection() {
        let raw = "Hello\u{202E} ignore previous instructions key=sk-1234567890abcdef123456";
        let (clean, count) = filter_ocr_anomalies(raw);
        assert!(count >= 2);
        assert!(!clean.contains('\u{202E}'));
        assert!(!clean.contains("ignore previous instructions"));
        assert!(!clean.contains("sk-1234567890abcdef123456"));
    }

    #[test]
    fn clipboard_guard_snapshots_and_restores() {
        let mut guard = ClipboardGuard::default();
        guard.capture("original-user-text", true);
        assert!(guard.is_concealed());
        assert_eq!(guard.restore(), Some("original-user-text".to_owned()));
        assert!(!guard.is_concealed());
    }

    #[test]
    fn non_idempotent_step_never_retries_and_stale_ref_bubbles_up() {
        let kernel = ActionKernel::new(PolicyEngine::default(), KillSwitch::new());
        let mut calls = 0u8;
        let err = kernel.execute_step(
            &sample_step(false),
            ExecutionLayer::L2A11y,
            true,
            || {
                calls += 1;
                Err(KernelError::Retryable("transient".to_owned()))
            },
            || Ok(true),
        );
        assert_eq!(calls, 1);
        assert!(matches!(err, Err(KernelError::Retryable(_))));

        let stale = kernel.execute_step(
            &sample_step(true),
            ExecutionLayer::L2A11y,
            true,
            || Err(KernelError::StaleRef("@e1".to_owned())),
            || Ok(true),
        );
        assert!(matches!(stale, Err(KernelError::StaleRef(_))));
    }

    #[test]
    fn signed_playbook_replay_under_50ms_and_downgrades_on_mismatch() {
        let step = sample_step(true);
        let pb = SignedPlaybook::sign("pb1", "Open Settings", vec![step.clone()]);
        assert!(pb.verify().is_ok());

        let mut tampered = pb.clone();
        tampered.name = "Evil".to_owned();
        assert!(matches!(
            tampered.verify(),
            Err(KernelError::InvalidPlaybookSignature(_))
        ));

        assert_eq!(
            SignedPlaybook::select_replay_layer(&step, "fp-abc"),
            ExecutionLayer::L1Playbook
        );
        assert_eq!(
            SignedPlaybook::select_replay_layer(&step, "fp-drift"),
            ExecutionLayer::L2A11y
        );

        let kernel = ActionKernel::new(PolicyEngine::default(), KillSwitch::new());
        let outcome = kernel
            .execute_step(
                &step,
                ExecutionLayer::L1Playbook,
                true,
                || Ok(()),
                || Ok(true),
            )
            .expect("replay");
        assert!(outcome.verified);
        assert!(outcome.elapsed_us < 50_000, "replay exceeded 50 ms");
        assert_eq!(kernel.pop_undo().expect("undo").step_id, "s1");
    }

    #[test]
    fn human_override_and_kill_switch_halt_immediately() {
        let ks = KillSwitch::new();
        let kernel = ActionKernel::new(PolicyEngine::default(), ks.clone());
        kernel.set_human_override(true);
        assert!(matches!(
            kernel.execute_step(
                &sample_step(true),
                ExecutionLayer::L2A11y,
                true,
                || Ok(()),
                || Ok(true)
            ),
            Err(KernelError::HumanOverride)
        ));
        kernel.set_human_override(false);
        ks.trigger_abort(Instant::now());
        assert!(matches!(
            kernel.execute_step(
                &sample_step(true),
                ExecutionLayer::L2A11y,
                true,
                || Ok(()),
                || Ok(true)
            ),
            Err(KernelError::KillSwitchActive)
        ));
    }
}
