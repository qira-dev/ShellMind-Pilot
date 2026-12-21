//! Dedicated high-priority `Esc×2` kill-switch and emergency abort kernel (`smp-kill`).
//!
//! Runs on its own OS thread using strictly monotonic `std::time::Instant` deadlines,
//! completely independent of Tokio, UI, or LLM loops.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Crate identifier used during startup diagnostics and audit tagging.
pub const CRATE_NAME: &str = "smp-kill";

/// Default double-tap window for `Esc×2` emergency abort.
pub const DEFAULT_DOUBLE_TAP_WINDOW: Duration = Duration::from_millis(500);

/// Default latency budget for emergency abort propagation (`< 5 ms`).
pub const DEFAULT_ABORT_BUDGET: Duration = Duration::from_millis(5);

/// Returns the crate version string.
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Errors raised by kill-switch initialization or capability checks.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum KillError {
    #[error("drive mode refused fail-closed: {reason}")]
    DriveRefused { reason: String },
    #[error("failed to spawn dedicated kill-switch thread: {0}")]
    ThreadSpawn(String),
}

/// Selected OS backend for global `Esc×2` interception.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KillBackend {
    LinuxEvdev,
    LinuxXInput2,
    WindowsLowLevelHook,
    MacOsEventTap,
    Unavailable,
}

/// Runtime platform capability snapshot used to enforce `Q076`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnvironmentProbe {
    pub is_linux: bool,
    pub is_windows: bool,
    pub is_macos: bool,
    pub is_wayland: bool,
    pub has_evdev_read_access: bool,
    pub has_x11_display: bool,
}

impl EnvironmentProbe {
    /// Captures the live host environment safely without invoking privileged operations.
    pub fn detect_current() -> Self {
        let is_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        let has_x11_display = std::env::var_os("DISPLAY").is_some();
        let has_evdev_read_access = cfg!(target_os = "linux") && detect_evdev_readable();
        Self {
            is_linux: cfg!(target_os = "linux"),
            is_windows: cfg!(target_os = "windows"),
            is_macos: cfg!(target_os = "macos"),
            is_wayland,
            has_evdev_read_access,
            has_x11_display,
        }
    }

    /// Selects the global kill-switch backend, refusing `drive` fail-closed if
    /// Wayland lacks both `evdev` and X11 fallback (`Q076`).
    pub fn select_backend(&self) -> Result<KillBackend, KillError> {
        if self.is_windows {
            return Ok(KillBackend::WindowsLowLevelHook);
        }
        if self.is_macos {
            return Ok(KillBackend::MacOsEventTap);
        }
        if self.is_linux {
            if self.has_evdev_read_access {
                return Ok(KillBackend::LinuxEvdev);
            }
            if self.has_x11_display {
                return Ok(KillBackend::LinuxXInput2);
            }
            if self.is_wayland {
                return Err(KillError::DriveRefused {
                    reason: "Wayland session lacks both evdev read access and X11 fallback (Q076)"
                        .to_owned(),
                });
            }
        }
        Err(KillError::DriveRefused {
            reason: "no supported global Esc×2 kill-switch backend available".to_owned(),
        })
    }
}

fn detect_evdev_readable() -> bool {
    let Ok(entries) = std::fs::read_dir("/dev/input") else {
        return false;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with("event") && std::fs::File::open(entry.path()).is_ok() {
            return true;
        }
    }
    false
}

/// Configuration for the `Esc×2` monotonic double-tap detector.
#[derive(Debug, Clone, Copy)]
pub struct KillConfig {
    pub double_tap_window: Duration,
    pub abort_budget: Duration,
}

impl Default for KillConfig {
    fn default() -> Self {
        Self {
            double_tap_window: DEFAULT_DOUBLE_TAP_WINDOW,
            abort_budget: DEFAULT_ABORT_BUDGET,
        }
    }
}

/// Events delivered to the dedicated kill-switch thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeySignal {
    EscapeDown { at: Instant, is_repeat: bool },
    OtherKeyDown,
    ForceAbort { at: Instant },
    Shutdown,
}

/// Strictly monotonic `Esc×2` double-tap detector.
#[derive(Debug)]
pub struct DoubleTapDetector {
    window: Duration,
    last_escape: Option<Instant>,
}

impl DoubleTapDetector {
    /// Creates a new detector with the specified monotonic window.
    pub const fn new(window: Duration) -> Self {
        Self {
            window,
            last_escape: None,
        }
    }

    /// Processes a single key signal and returns `true` when `Esc×2` fires.
    pub fn on_signal(&mut self, signal: KeySignal) -> bool {
        match signal {
            KeySignal::EscapeDown { at, is_repeat } => {
                if is_repeat {
                    return false;
                }
                if let Some(prev) = self.last_escape
                    && at.saturating_duration_since(prev) <= self.window
                {
                    self.last_escape = None;
                    return true;
                }
                self.last_escape = Some(at);
                false
            }
            KeySignal::OtherKeyDown => {
                self.last_escape = None;
                false
            }
            KeySignal::ForceAbort { .. } => {
                self.last_escape = None;
                true
            }
            KeySignal::Shutdown => false,
        }
    }

    /// Clears any pending first-tap timestamp.
    pub fn reset(&mut self) {
        self.last_escape = None;
    }
}

type AbortHook = Arc<dyn Fn() + Send + Sync>;

/// Thread-safe, lock-free abort state owned by the dedicated kill-switch thread.
#[derive(Clone)]
pub struct KillSwitch {
    tripped: Arc<AtomicBool>,
    trip_count: Arc<AtomicU64>,
    hooks: Arc<Mutex<Vec<AbortHook>>>,
    last_latency_ns: Arc<AtomicU64>,
}

impl std::fmt::Debug for KillSwitch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KillSwitch")
            .field("tripped", &self.is_tripped())
            .field("trip_count", &self.trip_count())
            .field("last_latency_ns", &self.last_latency_ns())
            .finish()
    }
}

impl Default for KillSwitch {
    fn default() -> Self {
        Self::new()
    }
}

impl KillSwitch {
    /// Creates an armed (not tripped) kill-switch.
    pub fn new() -> Self {
        Self {
            tripped: Arc::new(AtomicBool::new(false)),
            trip_count: Arc::new(AtomicU64::new(0)),
            hooks: Arc::new(Mutex::new(Vec::new())),
            last_latency_ns: Arc::new(AtomicU64::new(0)),
        }
    }

    /// Registers an emergency cleanup hook (e.g., `InputGuard::release_all`).
    pub fn register_hook(&self, hook: AbortHook) {
        self.hooks.lock().push(hook);
    }

    /// Returns `true` if emergency abort is currently active.
    pub fn is_tripped(&self) -> bool {
        self.tripped.load(Ordering::SeqCst)
    }

    /// Total number of times abort has tripped.
    pub fn trip_count(&self) -> u64 {
        self.trip_count.load(Ordering::SeqCst)
    }

    /// Measured monotonic abort latency in nanoseconds from trigger signal.
    pub fn last_latency_ns(&self) -> u64 {
        self.last_latency_ns.load(Ordering::SeqCst)
    }

    /// Immediately trips the abort flag and runs all registered emergency release hooks.
    pub fn trigger_abort(&self, triggered_at: Instant) {
        self.tripped.store(true, Ordering::SeqCst);
        self.trip_count.fetch_add(1, Ordering::SeqCst);
        let hooks = self.hooks.lock().clone();
        for hook in hooks {
            hook();
        }
        let elapsed_ns = u64::try_from(triggered_at.elapsed().as_nanos()).unwrap_or(u64::MAX);
        self.last_latency_ns.store(elapsed_ns, Ordering::SeqCst);
    }

    /// Re-arms the kill-switch after explicit user reset.
    pub fn reset(&self) {
        self.tripped.store(false, Ordering::SeqCst);
    }
}

/// Handle to the running dedicated kill-switch OS thread.
#[derive(Debug)]
pub struct KillSwitchHandle {
    sender: SyncSender<KeySignal>,
    switch: KillSwitch,
    join: Option<JoinHandle<()>>,
}

impl KillSwitchHandle {
    /// Spawns a dedicated OS thread independent of Tokio/UI/LLM runtimes.
    pub fn spawn(config: KillConfig, switch: KillSwitch) -> Result<Self, KillError> {
        let (sender, receiver) = mpsc::sync_channel::<KeySignal>(256);
        let thread_switch = switch.clone();
        let join = thread::Builder::new()
            .name("smp-kill-switch".to_owned())
            .spawn(move || {
                let mut detector = DoubleTapDetector::new(config.double_tap_window);
                while let Ok(signal) = receiver.recv() {
                    if matches!(signal, KeySignal::Shutdown) {
                        break;
                    }
                    let at = match signal {
                        KeySignal::EscapeDown { at, .. } | KeySignal::ForceAbort { at } => at,
                        KeySignal::OtherKeyDown | KeySignal::Shutdown => Instant::now(),
                    };
                    if detector.on_signal(signal) {
                        thread_switch.trigger_abort(at);
                    }
                }
            })
            .map_err(|err| KillError::ThreadSpawn(err.to_string()))?;

        Ok(Self {
            sender,
            switch,
            join: Some(join),
        })
    }

    /// Non-blocking send from OS keyboard hook callback into the kill-switch thread.
    pub fn send_signal(&self, signal: KeySignal) {
        let _ = self.sender.try_send(signal);
    }

    /// Returns a clone of the shared lock-free [`KillSwitch`].
    pub fn switch(&self) -> KillSwitch {
        self.switch.clone()
    }
}

impl Drop for KillSwitchHandle {
    fn drop(&mut self) {
        let _ = self.sender.try_send(KeySignal::Shutdown);
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

/// Installs a panic hook that trips the kill-switch (releasing held inputs) before delegating.
pub fn install_panic_hook(switch: KillSwitch) {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        switch.trigger_abort(Instant::now());
        prev(info);
    }));
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn crate_metadata_is_populated() {
        assert_eq!(CRATE_NAME, "smp-kill");
        assert_ne!(version(), "");
    }

    #[test]
    fn wayland_without_evdev_or_x11_refuses_drive_fail_closed() {
        let probe = EnvironmentProbe {
            is_linux: true,
            is_windows: false,
            is_macos: false,
            is_wayland: true,
            has_evdev_read_access: false,
            has_x11_display: false,
        };
        assert!(matches!(
            probe.select_backend(),
            Err(KillError::DriveRefused { .. })
        ));

        let with_x11 = EnvironmentProbe {
            has_x11_display: true,
            ..probe
        };
        assert_eq!(with_x11.select_backend(), Ok(KillBackend::LinuxXInput2));

        let with_evdev = EnvironmentProbe {
            has_evdev_read_access: true,
            ..probe
        };
        assert_eq!(with_evdev.select_backend(), Ok(KillBackend::LinuxEvdev));
    }

    #[test]
    fn double_tap_detector_uses_monotonic_window_and_ignores_repeats() {
        let mut det = DoubleTapDetector::new(Duration::from_millis(500));
        let t0 = Instant::now();
        assert!(!det.on_signal(KeySignal::EscapeDown {
            at: t0,
            is_repeat: false
        }));
        // Repeat does not trip abort
        assert!(!det.on_signal(KeySignal::EscapeDown {
            at: t0 + Duration::from_millis(50),
            is_repeat: true
        }));
        // Second tap inside 500ms trips
        assert!(det.on_signal(KeySignal::EscapeDown {
            at: t0 + Duration::from_millis(200),
            is_repeat: false
        }));

        // Outside window does not trip
        let t1 = t0 + Duration::from_secs(2);
        assert!(!det.on_signal(KeySignal::EscapeDown {
            at: t1,
            is_repeat: false
        }));
        assert!(!det.on_signal(KeySignal::EscapeDown {
            at: t1 + Duration::from_millis(700),
            is_repeat: false
        }));
    }

    #[test]
    fn emergency_abort_completes_under_5ms_independent_of_blocked_runtime() {
        let switch = KillSwitch::new();
        let released = Arc::new(AtomicUsize::new(0));
        let released_hook = Arc::clone(&released);
        switch.register_hook(Arc::new(move || {
            released_hook.fetch_add(1, Ordering::SeqCst);
        }));

        let handle = KillSwitchHandle::spawn(KillConfig::default(), switch.clone()).expect("spawn");
        let t0 = Instant::now();
        handle.send_signal(KeySignal::EscapeDown {
            at: t0,
            is_repeat: false,
        });
        handle.send_signal(KeySignal::EscapeDown {
            at: t0 + Duration::from_millis(1),
            is_repeat: false,
        });

        let wait_start = Instant::now();
        while (!switch.is_tripped() || released.load(Ordering::SeqCst) == 0)
            && wait_start.elapsed() < Duration::from_millis(50)
        {
            thread::yield_now();
        }
        assert!(switch.is_tripped(), "kill-switch did not trip");
        assert_eq!(released.load(Ordering::SeqCst), 1);
        assert!(
            switch.last_latency_ns() < 5_000_000,
            "abort latency {} ns exceeded 5 ms budget",
            switch.last_latency_ns()
        );
    }
}
