//! Headless non-root ShellMind Pilot daemon binary (`smp-daemon`).
//!
//! Owns the single-instance lock, `SQLite` WAL audit DB, CSPRNG session capability token,
//! and owner-only IPC listener (`0600` UDS with `peer_cred` check on Unix).

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use smp_db::{NewAuditEvent, PilotDb, SingleInstanceLock, SmpPaths};
use smp_policy::redact_secrets;
use smp_proto::{
    Envelope, FrameKind, IPC_IO_TIMEOUT, IpcErrorCode, PROTOCOL_VERSION, SessionToken, read_frame,
    write_frame,
};

/// Shared daemon state handed to IPC connection handlers.
#[derive(Debug)]
#[cfg_attr(not(unix), allow(dead_code))]
struct DaemonState {
    db: PilotDb,
    token: SessionToken,
}

/// Processes a single authenticated or handshake IPC envelope.
#[cfg_attr(not(unix), allow(dead_code))]
fn handle_envelope(
    state: &DaemonState,
    env: &Envelope,
    authenticated: &mut bool,
) -> (Envelope, bool) {
    if env.v != PROTOCOL_VERSION {
        return (
            Envelope::error(
                env.id,
                IpcErrorCode::UnsupportedVersion,
                format!("expected protocol v{PROTOCOL_VERSION}"),
            ),
            false,
        );
    }

    match env.kind {
        FrameKind::Hello => {
            let valid = env
                .token
                .as_deref()
                .is_some_and(|cand| state.token.verify(cand));
            if !valid {
                let _ = state.db.append_audit(&NewAuditEvent {
                    event_kind: "ipc_auth_fail".to_owned(),
                    actor: "ipc_peer".to_owned(),
                    target: "hello".to_owned(),
                    outcome: "denied".to_owned(),
                    detail_json: "{}".to_owned(),
                });
                return (
                    Envelope::error(env.id, IpcErrorCode::Unauthorized, "invalid session token"),
                    false,
                );
            }
            *authenticated = true;
            (
                Envelope::new(
                    env.id,
                    FrameKind::HelloAck,
                    serde_json::json!({
                        "v": PROTOCOL_VERSION,
                        "daemon": env!("CARGO_PKG_NAME"),
                        "version": env!("CARGO_PKG_VERSION"),
                        "db_halted": state.db.is_halted(),
                    }),
                ),
                false,
            )
        }
        FrameKind::Ping => {
            if !*authenticated {
                return (
                    Envelope::error(env.id, IpcErrorCode::Unauthorized, "hello required"),
                    false,
                );
            }
            (
                Envelope::new(env.id, FrameKind::Pong, serde_json::json!({"ok": true})),
                false,
            )
        }
        FrameKind::Request => {
            if !*authenticated {
                return (
                    Envelope::error(env.id, IpcErrorCode::Unauthorized, "hello required"),
                    false,
                );
            }
            handle_request(state, env)
        }
        _ => (
            Envelope::error(
                env.id,
                IpcErrorCode::InvalidFrame,
                "unexpected frame kind for server",
            ),
            false,
        ),
    }
}

#[cfg_attr(not(unix), allow(dead_code))]
fn handle_request(state: &DaemonState, env: &Envelope) -> (Envelope, bool) {
    let op = env.payload.get("op").and_then(serde_json::Value::as_str);
    match op {
        Some("status") => (
            Envelope::new(
                env.id,
                FrameKind::Response,
                serde_json::json!({
                    "ok": true,
                    "db_halted": state.db.is_halted(),
                    "protocol_version": PROTOCOL_VERSION,
                }),
            ),
            false,
        ),
        Some("parse_command") => {
            let input = env
                .payload
                .get("input")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("");
            match smp_grammar::parse(input) {
                Ok(outcome) => (
                    Envelope::new(
                        env.id,
                        FrameKind::Response,
                        serde_json::json!({ "ok": true, "outcome": outcome }),
                    ),
                    false,
                ),
                Err(err) => (
                    Envelope::error(env.id, IpcErrorCode::InvalidFrame, err.to_string()),
                    false,
                ),
            }
        }
        Some("audit_verify") => match state.db.verify_audit_chain() {
            Ok(report) => (
                Envelope::new(
                    env.id,
                    FrameKind::Response,
                    serde_json::json!({ "ok": true, "report": report }),
                ),
                false,
            ),
            Err(err) => (
                Envelope::error(env.id, IpcErrorCode::DbUnavailable, err.to_string()),
                false,
            ),
        },
        Some("redact") => {
            let text = env
                .payload
                .get("text")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("");
            let res = redact_secrets(text);
            (
                Envelope::new(
                    env.id,
                    FrameKind::Response,
                    serde_json::json!({ "ok": true, "result": res }),
                ),
                false,
            )
        }
        Some("shutdown") => (
            Envelope::new(
                env.id,
                FrameKind::Response,
                serde_json::json!({ "ok": true, "shutting_down": true }),
            ),
            true,
        ),
        _ => (
            Envelope::error(
                env.id,
                IpcErrorCode::InvalidFrame,
                "unknown request operation",
            ),
            false,
        ),
    }
}

#[cfg(unix)]
async fn serve_unix(paths: &SmpPaths, state: Arc<DaemonState>) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    use tokio::net::UnixListener;

    if paths.socket_path.exists() {
        let _ = std::fs::remove_file(&paths.socket_path);
    }

    let listener = UnixListener::bind(&paths.socket_path)
        .map_err(|err| format!("failed to bind UDS {}: {err}", paths.socket_path.display()))?;
    std::fs::set_permissions(&paths.socket_path, std::fs::Permissions::from_mode(0o600))
        .map_err(|err| format!("failed to chmod socket 0600: {err}"))?;

    let expected_uid = std::fs::metadata(&paths.socket_path)
        .map(|m| std::os::unix::fs::MetadataExt::uid(&m))
        .map_err(|err| format!("failed to stat socket uid: {err}"))?;

    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {
                break;
            }
            accepted = listener.accept() => {
                let Ok((mut stream, _)) = accepted else {
                    continue;
                };
                let peer_ok = stream
                    .peer_cred()
                    .is_ok_and(|cred| cred.uid() == expected_uid);
                if !peer_ok {
                    continue;
                }
                let st = Arc::clone(&state);
                let mut authenticated = false;
                loop {
                    let Ok(frame) = read_frame(&mut stream, IPC_IO_TIMEOUT).await else {
                        break;
                    };
                    let (reply, should_exit) = handle_envelope(&st, &frame, &mut authenticated);
                    if write_frame(&mut stream, &reply, IPC_IO_TIMEOUT).await.is_err() {
                        break;
                    }
                    if should_exit {
                        let _ = std::fs::remove_file(&paths.socket_path);
                        return Ok(());
                    }
                }
            }
        }
    }

    let _ = std::fs::remove_file(&paths.socket_path);
    Ok(())
}

/// Builds and validates a Windows owner-only Named Pipe endpoint (`\\.\pipe\shellmind-pilot-<id>`).
#[allow(dead_code)]
fn format_windows_pipe_name(user_id: &str) -> Result<String, String> {
    let trimmed = user_id.trim();
    if trimmed.is_empty()
        || !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("invalid user identifier for Windows Named Pipe".to_owned());
    }
    Ok(format!(r"\\.\pipe\shellmind-pilot-{trimmed}"))
}

/// Runs the local-only Windows Named Pipe listener (`first_pipe_instance`,
/// `reject_remote_clients`, constant-time `SessionToken` handshake, `#![forbid(unsafe_code)]`).
#[cfg(windows)]
async fn serve_windows_named_pipe(state: Arc<DaemonState>) -> Result<(), String> {
    use tokio::net::windows::named_pipe::ServerOptions;

    let raw_user = std::env::var("USERNAME").unwrap_or_else(|_| "default".to_owned());
    let sanitized_user: String = raw_user
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' {
                char::from(b)
            } else {
                '_'
            }
        })
        .collect();
    let pipe_name = format_windows_pipe_name(&sanitized_user)?;

    let mut server = ServerOptions::new()
        .first_pipe_instance(true)
        .reject_remote_clients(true)
        .create(&pipe_name)
        .map_err(|err| format!("failed to create named pipe {pipe_name}: {err}"))?;

    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {
                break;
            }
            conn = server.connect() => {
                if conn.is_err() {
                    continue;
                }
                let mut client = server;
                server = ServerOptions::new()
                    .reject_remote_clients(true)
                    .create(&pipe_name)
                    .map_err(|err| format!("failed to recreate named pipe {pipe_name}: {err}"))?;

                let st = Arc::clone(&state);
                let mut authenticated = false;
                loop {
                    let Ok(frame) = read_frame(&mut client, IPC_IO_TIMEOUT).await else {
                        break;
                    };
                    let (reply, should_exit) = handle_envelope(&st, &frame, &mut authenticated);
                    if write_frame(&mut client, &reply, IPC_IO_TIMEOUT).await.is_err() {
                        break;
                    }
                    if should_exit {
                        return Ok(());
                    }
                }
            }
        }
    }

    Ok(())
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("smp-daemon {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    let paths = match SmpPaths::resolve() {
        Ok(p) => p,
        Err(err) => {
            eprintln!("smp-daemon path error: {err}");
            std::process::exit(1);
        }
    };
    if let Err(err) = paths.ensure_dirs() {
        eprintln!("smp-daemon dir error: {err}");
        std::process::exit(1);
    }

    let _lock = match SingleInstanceLock::acquire(&paths.lock_path) {
        Ok(l) => l,
        Err(err) => {
            eprintln!("smp-daemon lock error: {err}");
            std::process::exit(1);
        }
    };

    let db = match PilotDb::open(&paths.db_path) {
        Ok(d) => d,
        Err(err) => {
            eprintln!("smp-daemon db error: {err}");
            std::process::exit(1);
        }
    };

    match db.verify_audit_chain() {
        Ok(report) if !report.chain_ok => {
            eprintln!(
                "smp-daemon audit chain integrity failure: {:?}",
                report.issues
            );
            std::process::exit(1);
        }
        Err(err) => {
            eprintln!("smp-daemon audit verify error: {err}");
            std::process::exit(1);
        }
        Ok(_) => {}
    }

    let token = match SessionToken::generate() {
        Ok(t) => t,
        Err(err) => {
            eprintln!("smp-daemon token error: {err}");
            std::process::exit(1);
        }
    };

    let _ = db.append_audit(&NewAuditEvent {
        event_kind: "daemon_start".to_owned(),
        actor: "smp-daemon".to_owned(),
        target: "ipc".to_owned(),
        outcome: "ok".to_owned(),
        detail_json: "{}".to_owned(),
    });

    let state = Arc::new(DaemonState { db, token });

    #[cfg(unix)]
    if let Err(err) = serve_unix(&paths, state).await {
        eprintln!("smp-daemon IPC error: {err}");
        std::process::exit(1);
    }

    #[cfg(windows)]
    if let Err(err) = serve_windows_named_pipe(state).await {
        eprintln!("smp-daemon Windows Named Pipe error: {err}");
        std::process::exit(1);
    }

    #[cfg(not(any(unix, windows)))]
    {
        let _ = state;
        eprintln!("smp-daemon IPC listener is not supported on this target OS");
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    fn test_state() -> DaemonState {
        DaemonState {
            db: PilotDb::open_in_memory().expect("db"),
            token: SessionToken::generate().expect("token"),
        }
    }

    #[test]
    fn ipc_rejects_spoofed_token_and_allows_authenticated_ops() {
        let state = test_state();
        let mut authed = false;

        let bad_hello =
            Envelope::new(1, FrameKind::Hello, serde_json::json!({})).with_token("bad-token");
        let (resp, _) = handle_envelope(&state, &bad_hello, &mut authed);
        assert_eq!(resp.kind, FrameKind::Error);
        assert!(!authed);

        let good_hello = Envelope::new(2, FrameKind::Hello, serde_json::json!({}))
            .with_token(state.token.expose_secret());
        let (ack, _) = handle_envelope(&state, &good_hello, &mut authed);
        assert_eq!(ack.kind, FrameKind::HelloAck);
        assert!(authed);

        let parse_req = Envelope::new(
            3,
            FrameKind::Request,
            serde_json::json!({"op": "parse_command", "input": "click @e9"}),
        );
        let (parse_resp, _) = handle_envelope(&state, &parse_req, &mut authed);
        assert_eq!(parse_resp.kind, FrameKind::Response);
        assert_eq!(parse_resp.payload["outcome"]["status"], "matched");

        let verify_req = Envelope::new(
            4,
            FrameKind::Request,
            serde_json::json!({"op": "audit_verify"}),
        );
        let (verify_resp, _) = handle_envelope(&state, &verify_req, &mut authed);
        assert_eq!(verify_resp.kind, FrameKind::Response);
        assert_eq!(verify_resp.payload["report"]["chain_ok"], true);
    }

    #[test]
    fn windows_pipe_name_rejects_traversal_and_accepts_sid() {
        assert_eq!(
            format_windows_pipe_name("S-1-5-21-1001").expect("valid sid"),
            r"\\.\pipe\shellmind-pilot-S-1-5-21-1001"
        );
        assert!(format_windows_pipe_name("").is_err());
        assert!(format_windows_pipe_name(r"foo\bar").is_err());
    }
}
