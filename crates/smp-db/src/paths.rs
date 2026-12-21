//! Isolated filesystem paths for ShellMind Pilot (`SmpPaths`, `Q123–Q124`, `Q127`).
//!
//! Never calls `shellmind_core::AppPaths::resolve()` so Pilot state and OCR model cache
//! stay completely isolated from `ShellMindVision`.

use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use thiserror::Error;

/// Errors raised while resolving or securing Pilot directories.
#[derive(Debug, Error)]
pub enum PathError {
    #[error("unable to determine OS user directories for ShellMindPilot")]
    Unavailable,
    #[error("path isolation violation: {0}")]
    IsolationViolation(String),
    #[error("directory I/O error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

/// Isolated directory layout owned exclusively by ShellMind Pilot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmpPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub ocr_cache_dir: PathBuf,
    pub runtime_dir: PathBuf,
    pub db_path: PathBuf,
    pub lock_path: PathBuf,
    pub socket_path: PathBuf,
}

impl SmpPaths {
    /// Resolves standard OS user paths for `com.ShellMind.ShellMindPilot`.
    pub fn resolve() -> Result<Self, PathError> {
        let dirs = ProjectDirs::from("com", "ShellMind", "ShellMindPilot")
            .ok_or(PathError::Unavailable)?;

        let config_dir = dirs.config_dir().to_path_buf();
        let data_dir = dirs.data_local_dir().to_path_buf();
        let cache_dir = dirs.cache_dir().to_path_buf();
        let ocr_cache_dir = cache_dir.join("ocr");

        let runtime_dir = dirs
            .runtime_dir()
            .map_or_else(|| cache_dir.join("run"), |p| p.join("shellmind-pilot"));

        let paths = Self {
            db_path: data_dir.join("pilot.db"),
            lock_path: runtime_dir.join("daemon.lock"),
            socket_path: runtime_dir.join("daemon.sock"),
            config_dir,
            data_dir,
            cache_dir,
            ocr_cache_dir,
            runtime_dir,
        };
        paths.assert_isolated()?;
        Ok(paths)
    }

    /// Creates an isolated path layout rooted at `root` (for tests and portable runs).
    pub fn from_root(root: &Path) -> Self {
        let config_dir = root.join("config");
        let data_dir = root.join("data");
        let cache_dir = root.join("cache");
        let ocr_cache_dir = cache_dir.join("ocr");
        let runtime_dir = root.join("run");
        Self {
            db_path: data_dir.join("pilot.db"),
            lock_path: runtime_dir.join("daemon.lock"),
            socket_path: runtime_dir.join("daemon.sock"),
            config_dir,
            data_dir,
            cache_dir,
            ocr_cache_dir,
            runtime_dir,
        }
    }

    /// Verifies none of the resolved paths overlap `ShellMindVision` directories.
    pub fn assert_isolated(&self) -> Result<(), PathError> {
        for p in [
            &self.config_dir,
            &self.data_dir,
            &self.cache_dir,
            &self.ocr_cache_dir,
            &self.runtime_dir,
        ] {
            let s = p.to_string_lossy();
            if s.contains("ShellMindVision") || s.contains("shellmind-vision") {
                return Err(PathError::IsolationViolation(format!(
                    "refusing to use ShellMindVision directory: {s}"
                )));
            }
        }
        Ok(())
    }

    /// Ensures all Pilot directories exist with owner-only `0700` permissions on Unix.
    pub fn ensure_dirs(&self) -> Result<(), PathError> {
        self.assert_isolated()?;
        for dir in [
            &self.config_dir,
            &self.data_dir,
            &self.cache_dir,
            &self.ocr_cache_dir,
            &self.runtime_dir,
        ] {
            create_private_dir(dir)?;
        }
        Ok(())
    }
}

fn create_private_dir(dir: &Path) -> Result<(), PathError> {
    if dir.exists() {
        let meta = fs::symlink_metadata(dir).map_err(|source| PathError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
        if meta.file_type().is_symlink() {
            return Err(PathError::IsolationViolation(format!(
                "refusing symlink directory: {}",
                dir.display()
            )));
        }
    } else {
        fs::create_dir_all(dir).map_err(|source| PathError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = fs::Permissions::from_mode(0o700);
        fs::set_permissions(dir, perms).map_err(|source| PathError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
    }

    Ok(())
}
