//! SmpPaths, SQLite WAL storage, hash-chained audit ledger, and playbook persistence.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

pub mod paths;

use std::fs::{File, OpenOptions};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use chrono::{DateTime, Utc};
use fs2::FileExt;
use parking_lot::Mutex;
use rusqlite::{Connection, ErrorCode, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

pub use paths::{PathError, SmpPaths};

/// Crate identifier used during startup diagnostics and audit tagging.
pub const CRATE_NAME: &str = "smp-db";

/// Current SQLite schema version.
pub const SCHEMA_VERSION: i64 = 1;

/// Genesis `prev_hash` (64 ASCII zeros) for the first audit event.
pub const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Returns the crate version string.
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Errors produced by `smp-db` storage, locking, or audit verification.
#[derive(Debug, Error)]
pub enum DbError {
    #[error(transparent)]
    Path(#[from] PathError),
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("database halted fail-closed: {0}")]
    Halted(String),
    #[error("single-instance lock already held at {0}")]
    AlreadyRunning(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Input payload for appending a tamper-evident audit event.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewAuditEvent {
    pub event_kind: String,
    pub actor: String,
    pub target: String,
    pub outcome: String,
    pub detail_json: String,
}

/// Stored audit event row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditEvent {
    pub seq: i64,
    pub run_offset_ms: i64,
    pub ts_utc: String,
    pub event_kind: String,
    pub actor: String,
    pub target: String,
    pub outcome: String,
    pub detail_json: String,
    pub prev_hash: String,
    pub event_hash: String,
}

/// Result of verifying the entire `audit_events` hash chain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditVerifyReport {
    pub chain_ok: bool,
    pub count: usize,
    pub head_seq: i64,
    pub head_hash: String,
    pub issues: Vec<String>,
    pub clock_rollback_warnings: Vec<String>,
}

/// Atomic single-instance lock file held for the lifetime of `smp-daemon`.
#[derive(Debug)]
pub struct SingleInstanceLock {
    _file: File,
    path: std::path::PathBuf,
}

impl SingleInstanceLock {
    /// Attempts to acquire an exclusive non-blocking lock at `path`.
    pub fn acquire(path: &Path) -> Result<Self, DbError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        }

        file.try_lock_exclusive()
            .map_err(|_| DbError::AlreadyRunning(path.display().to_string()))?;

        Ok(Self {
            _file: file,
            path: path.to_path_buf(),
        })
    }

    /// Returns the lock file path.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Handle to ShellMind Pilot's WAL-mode SQLite database.
#[derive(Debug)]
pub struct PilotDb {
    conn: Mutex<Connection>,
    started_at: Instant,
    halted: AtomicBool,
}

impl PilotDb {
    /// Opens (or creates with `0600` mode on Unix) the database at `path` and migrates schema.
    pub fn open(path: &Path) -> Result<Self, DbError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let conn = Connection::open(path)?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        }

        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = FULL;
             PRAGMA foreign_keys = ON;
             PRAGMA trusted_schema = OFF;
             PRAGMA busy_timeout = 5000;",
        )?;

        migrate(&conn)?;

        Ok(Self {
            conn: Mutex::new(conn),
            started_at: Instant::now(),
            halted: AtomicBool::new(false),
        })
    }

    /// Opens an in-memory database (primarily for tests).
    pub fn open_in_memory() -> Result<Self, DbError> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA trusted_schema = OFF;",
        )?;
        migrate(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
            started_at: Instant::now(),
            halted: AtomicBool::new(false),
        })
    }

    /// Returns true if the database has entered fail-closed halt mode (`Q091`).
    pub fn is_halted(&self) -> bool {
        self.halted.load(Ordering::SeqCst)
    }

    /// Appends a hash-chained event to `audit_events`.
    ///
    /// Halts fail-closed on `SQLITE_FULL` or database corruption (`Q091`).
    pub fn append_audit(&self, input: &NewAuditEvent) -> Result<AuditEvent, DbError> {
        if self.is_halted() {
            return Err(DbError::Halted(
                "audit DB previously encountered fatal write/corruption error".to_owned(),
            ));
        }

        let run_offset_ms =
            i64::try_from(self.started_at.elapsed().as_millis()).unwrap_or(i64::MAX);
        let ts_utc = Utc::now().to_rfc3339();

        let mut conn = self.conn.lock();
        let tx = match conn.transaction() {
            Ok(tx) => tx,
            Err(err) => {
                self.maybe_halt(&err);
                return Err(DbError::Sqlite(err));
            }
        };

        let (next_seq, prev_hash): (i64, String) = match tx.query_row(
            "SELECT seq, event_hash FROM audit_events ORDER BY seq DESC LIMIT 1",
            [],
            |row| Ok((row.get::<_, i64>(0)? + 1, row.get::<_, String>(1)?)),
        ) {
            Ok(pair) => pair,
            Err(rusqlite::Error::QueryReturnedNoRows) => (1, GENESIS_HASH.to_owned()),
            Err(err) => {
                self.maybe_halt(&err);
                return Err(DbError::Sqlite(err));
            }
        };

        let event_hash = compute_event_hash(
            next_seq,
            run_offset_ms,
            &ts_utc,
            &input.event_kind,
            &input.actor,
            &input.target,
            &input.outcome,
            &input.detail_json,
            &prev_hash,
        );

        let res = tx.execute(
            "INSERT INTO audit_events
             (seq, run_offset_ms, ts_utc, event_kind, actor, target, outcome, detail_json, prev_hash, event_hash)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                next_seq,
                run_offset_ms,
                ts_utc,
                input.event_kind,
                input.actor,
                input.target,
                input.outcome,
                input.detail_json,
                prev_hash,
                event_hash,
            ],
        );

        if let Err(err) = res {
            self.maybe_halt(&err);
            return Err(DbError::Sqlite(err));
        }

        if let Err(err) = tx.commit() {
            self.maybe_halt(&err);
            return Err(DbError::Sqlite(err));
        }

        Ok(AuditEvent {
            seq: next_seq,
            run_offset_ms,
            ts_utc,
            event_kind: input.event_kind.clone(),
            actor: input.actor.clone(),
            target: input.target.clone(),
            outcome: input.outcome.clone(),
            detail_json: input.detail_json.clone(),
            prev_hash,
            event_hash,
        })
    }

    /// Verifies the full hash chain and sequence continuity of `audit_events`.
    pub fn verify_audit_chain(&self) -> Result<AuditVerifyReport, DbError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT seq, run_offset_ms, ts_utc, event_kind, actor, target, outcome, detail_json, prev_hash, event_hash
             FROM audit_events
             ORDER BY seq ASC",
        )?;

        let rows = stmt.query_map([], |row| {
            Ok(AuditEvent {
                seq: row.get(0)?,
                run_offset_ms: row.get(1)?,
                ts_utc: row.get(2)?,
                event_kind: row.get(3)?,
                actor: row.get(4)?,
                target: row.get(5)?,
                outcome: row.get(6)?,
                detail_json: row.get(7)?,
                prev_hash: row.get(8)?,
                event_hash: row.get(9)?,
            })
        })?;

        let mut issues = Vec::new();
        let mut clock_rollback_warnings = Vec::new();
        let mut expected_seq = 1i64;
        let mut expected_prev = GENESIS_HASH.to_owned();
        let mut prev_ts: Option<DateTime<Utc>> = None;
        let mut count = 0usize;
        let mut head_seq = 0i64;

        for row in rows {
            let ev = row?;
            count += 1;
            head_seq = ev.seq;

            if ev.seq != expected_seq {
                issues.push(format!(
                    "sequence gap/reorder: expected seq {expected_seq}, got {}",
                    ev.seq
                ));
            }
            if ev.prev_hash != expected_prev {
                issues.push(format!(
                    "broken prev_hash at seq {}: expected {expected_prev}, got {}",
                    ev.seq, ev.prev_hash
                ));
            }

            let recomputed = compute_event_hash(
                ev.seq,
                ev.run_offset_ms,
                &ev.ts_utc,
                &ev.event_kind,
                &ev.actor,
                &ev.target,
                &ev.outcome,
                &ev.detail_json,
                &ev.prev_hash,
            );
            if ev.event_hash != recomputed {
                issues.push(format!(
                    "hash mismatch at seq {}: stored {}, computed {recomputed}",
                    ev.seq, ev.event_hash
                ));
            }

            if let Ok(parsed) = DateTime::parse_from_rfc3339(&ev.ts_utc) {
                let utc = parsed.with_timezone(&Utc);
                if let Some(prev) = prev_ts
                    && (prev - utc).num_seconds() > 60
                {
                    clock_rollback_warnings.push(format!(
                        "wall-clock rollback detected at seq {}: {} < {}",
                        ev.seq,
                        ev.ts_utc,
                        prev.to_rfc3339()
                    ));
                }
                prev_ts = Some(utc);
            }

            expected_seq = ev.seq + 1;
            expected_prev = ev.event_hash;
        }

        Ok(AuditVerifyReport {
            chain_ok: issues.is_empty(),
            count,
            head_seq,
            head_hash: expected_prev,
            issues,
            clock_rollback_warnings,
        })
    }

    fn maybe_halt(&self, err: &rusqlite::Error) {
        if let rusqlite::Error::SqliteFailure(ffi, _) = err
            && matches!(
                ffi.code,
                ErrorCode::DiskFull
                    | ErrorCode::DatabaseCorrupt
                    | ErrorCode::NotADatabase
                    | ErrorCode::ReadOnly
            )
        {
            self.halted.store(true, Ordering::SeqCst);
        }
    }
}

fn migrate(conn: &Connection) -> Result<(), DbError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_version (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS audit_events (
            seq INTEGER PRIMARY KEY AUTOINCREMENT,
            run_offset_ms INTEGER NOT NULL,
            ts_utc TEXT NOT NULL,
            event_kind TEXT NOT NULL,
            actor TEXT NOT NULL,
            target TEXT NOT NULL,
            outcome TEXT NOT NULL,
            detail_json TEXT NOT NULL,
            prev_hash TEXT NOT NULL,
            event_hash TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS playbooks (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            version INTEGER NOT NULL,
            steps_json TEXT NOT NULL,
            signature TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS app_policies (
            app_id TEXT PRIMARY KEY,
            mode TEXT NOT NULL,
            notes TEXT,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS brain_profiles (
            id TEXT PRIMARY KEY,
            kind TEXT NOT NULL,
            config_json TEXT NOT NULL,
            is_default INTEGER NOT NULL DEFAULT 0,
            updated_at TEXT NOT NULL
        );",
    )?;

    conn.execute(
        "INSERT OR IGNORE INTO schema_version (version, applied_at) VALUES (?1, ?2)",
        params![SCHEMA_VERSION, Utc::now().to_rfc3339()],
    )?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn compute_event_hash(
    seq: i64,
    run_offset_ms: i64,
    ts_utc: &str,
    event_kind: &str,
    actor: &str,
    target: &str,
    outcome: &str,
    detail_json: &str,
    prev_hash: &str,
) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut hasher = Sha256::new();
    let seq_s = seq.to_string();
    let off_s = run_offset_ms.to_string();
    for field in [
        seq_s.as_str(),
        off_s.as_str(),
        ts_utc,
        event_kind,
        actor,
        target,
        outcome,
        detail_json,
        prev_hash,
    ] {
        hasher.update((field.len() as u64).to_le_bytes());
        hasher.update(field.as_bytes());
    }
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for &b in &digest {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn crate_metadata_is_populated() {
        assert_eq!(CRATE_NAME, "smp-db");
        assert_ne!(version(), "");
    }

    #[test]
    fn smp_paths_rejects_shellmind_vision_overlap() {
        let mut p = SmpPaths::from_root(Path::new("/tmp/smp-test-root"));
        assert!(p.assert_isolated().is_ok());
        p.ocr_cache_dir = std::path::PathBuf::from("/tmp/ShellMindVision/ocr");
        assert!(matches!(
            p.assert_isolated(),
            Err(PathError::IsolationViolation(_))
        ));
    }

    #[test]
    fn audit_hash_chain_detects_edit_delete_and_reorder() {
        let db = PilotDb::open_in_memory().expect("open");
        for i in 0..3 {
            db.append_audit(&NewAuditEvent {
                event_kind: "action".to_owned(),
                actor: "smp-daemon".to_owned(),
                target: format!("@e{i}"),
                outcome: "ok".to_owned(),
                detail_json: "{}".to_owned(),
            })
            .expect("append");
        }
        let ok = db.verify_audit_chain().expect("verify");
        assert!(ok.chain_ok);
        assert_eq!(ok.count, 3);
        assert_eq!(ok.head_seq, 3);

        // 1-byte tamper on row 2
        {
            let conn = db.conn.lock();
            conn.execute("UPDATE audit_events SET outcome = 'no' WHERE seq = 2", [])
                .expect("tamper");
        }
        let tampered = db.verify_audit_chain().expect("verify tampered");
        assert!(!tampered.chain_ok);
        assert_ne!(tampered.issues.len(), 0);

        // Restore and test delete detection
        let db2 = PilotDb::open_in_memory().expect("open2");
        for i in 0..3 {
            db2.append_audit(&NewAuditEvent {
                event_kind: "action".to_owned(),
                actor: "smp-daemon".to_owned(),
                target: format!("@e{i}"),
                outcome: "ok".to_owned(),
                detail_json: "{}".to_owned(),
            })
            .expect("append");
        }
        {
            let conn = db2.conn.lock();
            conn.execute("DELETE FROM audit_events WHERE seq = 2", [])
                .expect("delete");
        }
        let deleted = db2.verify_audit_chain().expect("verify deleted");
        assert!(!deleted.chain_ok);
    }

    #[test]
    fn single_instance_lock_blocks_second_holder() {
        let dir = std::env::temp_dir().join(format!("smp-db-lock-test-{}", std::process::id()));
        let lock_path = dir.join("daemon.lock");
        let _first = SingleInstanceLock::acquire(&lock_path).expect("first lock");
        let second = SingleInstanceLock::acquire(&lock_path);
        assert!(matches!(second, Err(DbError::AlreadyRunning(_))));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
