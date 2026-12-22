//! Native OS Keyring implementation of [`SecretStore`].
//!
//! Uses `keyring` v3 with pure-Rust `sync-secret-service` + `crypto-rust` on Linux
//! (D-Bus Secret Service), native Credential Manager on Windows, and native Keychain
//! Services on macOS. Zero plaintext secrets on disk and zero shell subprocesses.

use keyring::{Entry, Error as KeyringError};

use crate::{SecretStore, SecretStoreError};

/// Default keyring service name for ShellMind Pilot.
pub const DEFAULT_KEYRING_SERVICE: &str = "com.shellmind.pilot";

/// Native OS Keyring-backed secret store.
#[derive(Debug, Clone)]
pub struct PlatformKeyringStore {
    service: String,
}

impl Default for PlatformKeyringStore {
    fn default() -> Self {
        Self::new(DEFAULT_KEYRING_SERVICE)
    }
}

impl PlatformKeyringStore {
    /// Creates a keyring store scoped to the given service identifier.
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }

    /// Returns the configured service name.
    pub fn service(&self) -> &str {
        &self.service
    }

    fn entry(&self, key: &str) -> Result<Entry, SecretStoreError> {
        let trimmed = key.trim();
        if trimmed.is_empty() {
            return Err(SecretStoreError::Backend(
                "secret key cannot be empty".to_owned(),
            ));
        }
        Entry::new(&self.service, trimmed).map_err(|err| map_keyring_error(trimmed, &err))
    }
}

fn map_keyring_error(key: &str, err: &KeyringError) -> SecretStoreError {
    match err {
        KeyringError::NoEntry => SecretStoreError::NotFound(key.to_owned()),
        KeyringError::PlatformFailure(_) | KeyringError::NoStorageAccess(_) => {
            SecretStoreError::Unavailable
        }
        other => SecretStoreError::Backend(other.to_string()),
    }
}

impl SecretStore for PlatformKeyringStore {
    fn set(&self, key: &str, value: &str) -> Result<(), SecretStoreError> {
        let entry = self.entry(key)?;
        entry
            .set_password(value)
            .map_err(|err| map_keyring_error(key, &err))
    }

    fn get(&self, key: &str) -> Result<String, SecretStoreError> {
        let entry = self.entry(key)?;
        entry
            .get_password()
            .map_err(|err| map_keyring_error(key, &err))
    }

    fn delete(&self, key: &str) -> Result<(), SecretStoreError> {
        let entry = self.entry(key)?;
        match entry.delete_credential() {
            Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
            Err(err) => Err(map_keyring_error(key, &err)),
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_key_without_touching_vault() {
        let store = PlatformKeyringStore::default();
        assert_eq!(store.service(), DEFAULT_KEYRING_SERVICE);
        assert!(matches!(
            store.get("   "),
            Err(SecretStoreError::Backend(_))
        ));
        assert!(matches!(
            store.set("", "value"),
            Err(SecretStoreError::Backend(_))
        ));
    }
}
