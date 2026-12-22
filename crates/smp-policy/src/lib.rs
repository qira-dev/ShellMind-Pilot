//! Capability policy engine, multilingual confirm gates, PII redaction, and secret store.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

pub mod redact;

use std::collections::{HashMap, HashSet};

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use redact::{RedactionKind, RedactionResult, redact_secrets};

/// Crate identifier used during startup diagnostics and audit tagging.
pub const CRATE_NAME: &str = "smp-policy";

/// Returns the crate version string.
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Default privacy mode (`Q143–Q146`): only structured A11y text leaves the device by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrivacyMode {
    #[default]
    A11yOnly,
    A11yRedactedOcr,
    FullLocal,
    FullRemote,
}

/// Risk classification assigned to candidate actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
}

/// Policy evaluation outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolicyDecision {
    Allow,
    ConfirmRequired { reason: String, risk: RiskLevel },
    Deny { reason: String },
}

#[cfg(feature = "os-keyring")]
pub mod keyring_store;
#[cfg(feature = "os-keyring")]
pub use keyring_store::{DEFAULT_KEYRING_SERVICE, PlatformKeyringStore};

/// Errors produced by secret storage backends.
#[derive(Debug, Error)]
pub enum SecretStoreError {
    #[error("OS keyring backend unavailable in this build/session")]
    Unavailable,
    #[error("secret not found for key: {0}")]
    NotFound(String),
    #[error("OS keyring backend error: {0}")]
    Backend(String),
}

/// Abstraction over OS keyring / secret storage (never plaintext SQLite or config files).
pub trait SecretStore: Send + Sync {
    fn set(&self, key: &str, value: &str) -> Result<(), SecretStoreError>;
    fn get(&self, key: &str) -> Result<String, SecretStoreError>;
    fn delete(&self, key: &str) -> Result<(), SecretStoreError>;
}

/// In-memory secret store for tests and isolated ephemeral sessions.
#[derive(Debug, Default)]
pub struct MemorySecretStore {
    entries: RwLock<HashMap<String, String>>,
}

impl SecretStore for MemorySecretStore {
    fn set(&self, key: &str, value: &str) -> Result<(), SecretStoreError> {
        self.entries
            .write()
            .insert(key.to_owned(), value.to_owned());
        Ok(())
    }

    fn get(&self, key: &str) -> Result<String, SecretStoreError> {
        self.entries
            .read()
            .get(key)
            .cloned()
            .ok_or_else(|| SecretStoreError::NotFound(key.to_owned()))
    }

    fn delete(&self, key: &str) -> Result<(), SecretStoreError> {
        self.entries.write().remove(key);
        Ok(())
    }
}

/// Fail-closed placeholder until platform-native keyring crate wiring is enabled.
#[derive(Debug, Default)]
pub struct UnavailableKeyringStore;

impl SecretStore for UnavailableKeyringStore {
    fn set(&self, _key: &str, _value: &str) -> Result<(), SecretStoreError> {
        Err(SecretStoreError::Unavailable)
    }

    fn get(&self, _key: &str) -> Result<String, SecretStoreError> {
        Err(SecretStoreError::Unavailable)
    }

    fn delete(&self, _key: &str) -> Result<(), SecretStoreError> {
        Err(SecretStoreError::Unavailable)
    }
}

/// Platform-native OS keyring backend identifier (for diagnostics & wiring).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyringBackend {
    /// Linux D-Bus Secret Service (`org.freedesktop.secrets`).
    SecretServiceDbus,
    /// Windows Credential Manager (`wincred`).
    WindowsCredentialManager,
    /// macOS Keychain Services.
    MacOsKeychain,
    /// No native keyring available (fail-closed).
    Unavailable,
}

/// Selects the expected native OS keyring backend for the current target OS.
pub const fn select_platform_keyring_backend() -> KeyringBackend {
    if cfg!(target_os = "linux") {
        KeyringBackend::SecretServiceDbus
    } else if cfg!(target_os = "windows") {
        KeyringBackend::WindowsCredentialManager
    } else if cfg!(target_os = "macos") {
        KeyringBackend::MacOsKeychain
    } else {
        KeyringBackend::Unavailable
    }
}

/// Capability policy engine enforcing app blocklist, anti-self-click (`Q072`),
/// multilingual confirm gates, and terminal command classification.
#[derive(Debug, Clone)]
pub struct PolicyEngine {
    blocked_apps: HashSet<String>,
    privacy_mode: PrivacyMode,
    confirm_window_titles: HashSet<String>,
}

impl Default for PolicyEngine {
    fn default() -> Self {
        let blocked_apps = [
            "keepass",
            "keepassxc",
            "bitwarden",
            "1password",
            "lastpass",
            "gnome-keyring",
            "pinentry",
            "polkit-gnome-authentication-agent-1",
            "keychain access",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();

        let confirm_window_titles = ["shellmind pilot — confirm", "smp-confirm"]
            .into_iter()
            .map(str::to_owned)
            .collect();

        Self {
            blocked_apps,
            privacy_mode: PrivacyMode::default(),
            confirm_window_titles,
        }
    }
}

impl PolicyEngine {
    /// Returns the active privacy mode.
    pub const fn privacy_mode(&self) -> PrivacyMode {
        self.privacy_mode
    }

    /// Evaluates whether targeting an application or window is permitted.
    pub fn evaluate_target(&self, app_id: &str, window_title: &str) -> PolicyDecision {
        let app_l = app_id.to_ascii_lowercase();
        let title_l = window_title.to_lowercase();

        // Anti-self-click exclusion for our own confirm dialog (`Q072`).
        if self
            .confirm_window_titles
            .iter()
            .any(|t| title_l.contains(t.as_str()))
        {
            return PolicyDecision::Deny {
                reason: "anti-self-click: automation cannot interact with smp confirm dialog"
                    .to_owned(),
            };
        }

        if self.blocked_apps.iter().any(|b| app_l.contains(b.as_str())) {
            return PolicyDecision::Deny {
                reason: format!("application '{app_id}' is on the sensitive security blocklist"),
            };
        }

        PolicyDecision::Allow
    }

    /// Evaluates an action label across English and Bengali confirm-gate vocabularies.
    pub fn evaluate_action_label(&self, label: &str) -> PolicyDecision {
        const HIGH_RISK_TERMS: &[&str] = &[
            "delete",
            "remove",
            "erase",
            "format",
            "send",
            "submit",
            "pay",
            "purchase",
            "transfer",
            "checkout",
            "publish",
            "uninstall",
            "revoke",
            "মুছ",
            "পাঠা",
            "পেমেন্ট",
            "ট্রান্সফার",
            "সাবমিট",
            "কিনুন",
            "আনইনস্টল",
            "muche",
            "pathao",
        ];

        let lowered = label.to_lowercase();
        for &term in HIGH_RISK_TERMS {
            if lowered.contains(term) {
                return PolicyDecision::ConfirmRequired {
                    reason: format!("action label matches confirm-gate keyword '{term}'"),
                    risk: RiskLevel::High,
                };
            }
        }
        PolicyDecision::Allow
    }

    /// Classifies a proposed terminal/shell command for safety.
    pub fn classify_terminal_command(&self, cmd: &str) -> PolicyDecision {
        const CRITICAL_PATTERNS: &[&str] = &[
            "rm -rf /",
            "mkfs",
            "dd if=",
            "curl ",
            "wget ",
            "| sh",
            "| bash",
            "chmod 777",
        ];
        const CONFIRM_PATTERNS: &[&str] = &[
            "rm ",
            "sudo ",
            "git push --force",
            "git reset --hard",
            "kill -9",
            "apt remove",
            "dnf remove",
            "pacman -r",
        ];
        let lowered = cmd.to_ascii_lowercase();

        for &pat in CRITICAL_PATTERNS {
            if lowered.contains(pat) {
                return PolicyDecision::Deny {
                    reason: format!("blocked destructive/untrusted shell pattern '{pat}'"),
                };
            }
        }
        for &pat in CONFIRM_PATTERNS {
            if lowered.contains(pat) {
                return PolicyDecision::ConfirmRequired {
                    reason: format!("shell command requires confirmation (matched '{pat}')"),
                    risk: RiskLevel::High,
                };
            }
        }
        PolicyDecision::Allow
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_metadata_is_populated() {
        assert_eq!(CRATE_NAME, "smp-policy");
        assert_ne!(version(), "");
    }

    #[test]
    fn policy_blocks_password_managers_and_confirm_window() {
        let engine = PolicyEngine::default();
        assert!(matches!(
            engine.evaluate_target("Bitwarden", "Vault"),
            PolicyDecision::Deny { .. }
        ));
        assert!(matches!(
            engine.evaluate_target("smp-ui", "ShellMind Pilot — Confirm"),
            PolicyDecision::Deny { .. }
        ));
        assert_eq!(
            engine.evaluate_target("firefox", "Docs"),
            PolicyDecision::Allow
        );
    }

    #[test]
    fn policy_triggers_multilingual_confirm_gates() {
        let engine = PolicyEngine::default();
        assert!(matches!(
            engine.evaluate_action_label("Delete account"),
            PolicyDecision::ConfirmRequired { .. }
        ));
        assert!(matches!(
            engine.evaluate_action_label("ফাইল মুছুন"),
            PolicyDecision::ConfirmRequired { .. }
        ));
        assert!(matches!(
            engine.evaluate_action_label("পেমেন্ট পাঠান"),
            PolicyDecision::ConfirmRequired { .. }
        ));
        assert_eq!(
            engine.evaluate_action_label("Open settings"),
            PolicyDecision::Allow
        );
    }

    #[test]
    fn redactor_scrubs_secrets_without_leaking_values() {
        let raw = "key=sk-1234567890abcdef123456 Bearer eyJhbGciOiJIUzI1NiJ9 password=supersecret user@example.com";
        let res = redact_secrets(raw);
        assert!(res.replacement_count >= 4);
        assert!(!res.redacted.contains("sk-1234567890abcdef123456"));
        assert!(!res.redacted.contains("eyJhbGciOiJIUzI1NiJ9"));
        assert!(!res.redacted.contains("supersecret"));
        assert!(!res.redacted.contains("user@example.com"));
    }

    #[test]
    fn terminal_classifier_blocks_dangerous_commands() {
        let engine = PolicyEngine::default();
        assert!(matches!(
            engine.classify_terminal_command("rm -rf /tmp/foo"),
            PolicyDecision::Deny { .. }
        ));
        assert!(matches!(
            engine.classify_terminal_command("git reset --hard HEAD~1"),
            PolicyDecision::ConfirmRequired { .. }
        ));
        assert_eq!(
            engine.classify_terminal_command("ls -la"),
            PolicyDecision::Allow
        );
    }

    #[test]
    fn keyring_backend_matches_target_os() {
        let backend = select_platform_keyring_backend();
        #[cfg(target_os = "linux")]
        assert_eq!(backend, KeyringBackend::SecretServiceDbus);
        #[cfg(target_os = "windows")]
        assert_eq!(backend, KeyringBackend::WindowsCredentialManager);
        #[cfg(target_os = "macos")]
        assert_eq!(backend, KeyringBackend::MacOsKeychain);
        assert!(matches!(
            UnavailableKeyringStore.get("any"),
            Err(SecretStoreError::Unavailable)
        ));
    }
}
