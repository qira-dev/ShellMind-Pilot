//! Versioned IPC framing, session capability tokens, and shared DTOs for ShellMind Pilot.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// Crate identifier used during startup diagnostics and audit tagging.
pub const CRATE_NAME: &str = "smp-proto";

/// Current IPC wire protocol version.
pub const PROTOCOL_VERSION: u16 = 1;

/// Hard upper bound for a single JSON control frame payload (1 MiB).
pub const MAX_FRAME_BYTES: usize = 1024 * 1024;

/// Hard upper bound for a binary/SHM side-channel transfer (64 MiB).
pub const MAX_SIDE_CHANNEL_BYTES: u64 = 64 * 1024 * 1024;

/// Default read/write deadline for IPC control frames.
pub const IPC_IO_TIMEOUT: Duration = Duration::from_secs(5);

/// Returns the crate version string.
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Errors produced by IPC framing, validation, or authentication helpers.
#[derive(Debug, Error)]
pub enum ProtoError {
    #[error("unsupported protocol version: {0} (expected {PROTOCOL_VERSION})")]
    UnsupportedVersion(u16),
    #[error("frame length {len} exceeds hard limit {MAX_FRAME_BYTES}")]
    FrameTooLarge { len: usize },
    #[error("empty frame payload")]
    EmptyFrame,
    #[error("invalid JSON envelope: {0}")]
    InvalidJson(#[from] serde_json::Error),
    #[error("invalid side-channel descriptor: {0}")]
    InvalidSideChannel(String),
    #[error("CSPRNG failure while generating session token: {0}")]
    Rng(String),
    #[error("IPC I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("IPC I/O timed out")]
    Timeout,
}

/// Typed IPC error codes returned to clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IpcErrorCode {
    UnsupportedVersion,
    InvalidFrame,
    FrameTooLarge,
    Unauthorized,
    Busy,
    DbUnavailable,
    KillSwitchActive,
    Internal,
}

/// Control frame message kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrameKind {
    Hello,
    HelloAck,
    Request,
    Response,
    Event,
    Ping,
    Pong,
    Error,
}

/// Versioned JSON control envelope carried over length-prefixed UDS / Named Pipe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Envelope {
    pub v: u16,
    pub id: u64,
    pub kind: FrameKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    #[serde(default)]
    pub payload: serde_json::Value,
}

impl Envelope {
    /// Creates a new v1 envelope.
    pub fn new(id: u64, kind: FrameKind, payload: serde_json::Value) -> Self {
        Self {
            v: PROTOCOL_VERSION,
            id,
            kind,
            token: None,
            payload,
        }
    }

    /// Attaches a session capability token string to this envelope.
    pub fn with_token(mut self, token: impl Into<String>) -> Self {
        self.token = Some(token.into());
        self
    }

    /// Builds a structured error response envelope.
    pub fn error(id: u64, code: IpcErrorCode, message: impl Into<String>) -> Self {
        Self::new(
            id,
            FrameKind::Error,
            serde_json::json!({
                "code": code,
                "message": message.into(),
            }),
        )
    }

    /// Validates protocol version invariant.
    pub fn validate(&self) -> Result<(), ProtoError> {
        if self.v != PROTOCOL_VERSION {
            return Err(ProtoError::UnsupportedVersion(self.v));
        }
        Ok(())
    }
}

/// Per-session 256-bit CSPRNG capability token with constant-time verification.
#[derive(Clone)]
pub struct SessionToken {
    hex: String,
}

impl SessionToken {
    /// Generates a fresh 256-bit CSPRNG token.
    pub fn generate() -> Result<Self, ProtoError> {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|err| ProtoError::Rng(err.to_string()))?;
        Ok(Self {
            hex: to_hex(&bytes),
        })
    }

    /// Constructs a token from a pre-validated hex string.
    pub fn from_hex(hex: impl Into<String>) -> Self {
        Self { hex: hex.into() }
    }

    /// Exposes the token value for explicit transmission to a spawned child process.
    pub fn expose_secret(&self) -> &str {
        &self.hex
    }

    /// Verifies a candidate token in constant time (no short-circuit byte compare).
    pub fn verify(&self, candidate: &str) -> bool {
        let a = self.hex.as_bytes();
        let b = candidate.as_bytes();
        if a.len() != b.len() {
            return false;
        }
        let mut diff = 0u8;
        for (lhs, rhs) in a.iter().zip(b.iter()) {
            diff |= lhs ^ rhs;
        }
        diff == 0
    }
}

impl fmt::Debug for SessionToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SessionToken([REDACTED])")
    }
}

/// Kind of bounded binary side-channel for large frames / SoM overlays (`Q020`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SideChannelKind {
    Shm,
    TempFile,
}

/// Descriptor sent on the JSON control socket pointing to a bounded binary payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SideChannelDescriptor {
    pub id: String,
    pub kind: SideChannelKind,
    pub byte_len: u64,
    pub max_bytes: u64,
    pub sha256: String,
}

impl SideChannelDescriptor {
    /// Validates hard size bounds, identifier safety, and SHA-256 hex digest shape.
    pub fn validate(&self) -> Result<(), ProtoError> {
        if self.id.is_empty()
            || self.id.len() > 64
            || !self
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(ProtoError::InvalidSideChannel(
                "id must be 1..=64 ASCII alphanumeric, '-', or '_' chars".to_owned(),
            ));
        }
        if self.max_bytes == 0 || self.max_bytes > MAX_SIDE_CHANNEL_BYTES {
            return Err(ProtoError::InvalidSideChannel(format!(
                "max_bytes must be within 1..={MAX_SIDE_CHANNEL_BYTES}"
            )));
        }
        if self.byte_len > self.max_bytes {
            return Err(ProtoError::InvalidSideChannel(format!(
                "byte_len {} exceeds max_bytes {}",
                self.byte_len, self.max_bytes
            )));
        }
        if self.sha256.len() != 64 || !self.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(ProtoError::InvalidSideChannel(
                "sha256 must be a 64-character hex digest".to_owned(),
            ));
        }
        Ok(())
    }

    /// Computes lowercase hex SHA-256 digest of a raw binary buffer.
    pub fn compute_sha256(bytes: &[u8]) -> String {
        let digest = Sha256::digest(bytes);
        to_hex(&digest)
    }
}

/// Encodes an [`Envelope`] as a 4-byte little-endian length-prefixed JSON frame.
pub fn encode_frame(envelope: &Envelope) -> Result<Vec<u8>, ProtoError> {
    envelope.validate()?;
    let body = serde_json::to_vec(envelope)?;
    if body.len() > MAX_FRAME_BYTES {
        return Err(ProtoError::FrameTooLarge { len: body.len() });
    }
    let len_u32 =
        u32::try_from(body.len()).map_err(|_| ProtoError::FrameTooLarge { len: body.len() })?;
    let mut out = Vec::with_capacity(4 + body.len());
    out.extend_from_slice(&len_u32.to_le_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

/// Decodes a raw JSON payload body (without the 4-byte length prefix) into an [`Envelope`].
pub fn decode_body(body: &[u8]) -> Result<Envelope, ProtoError> {
    if body.is_empty() {
        return Err(ProtoError::EmptyFrame);
    }
    if body.len() > MAX_FRAME_BYTES {
        return Err(ProtoError::FrameTooLarge { len: body.len() });
    }
    let env: Envelope = serde_json::from_slice(body)?;
    env.validate()?;
    Ok(env)
}

/// Writes a framed [`Envelope`] to an async writer with a strict timeout.
pub async fn write_frame<W: AsyncWrite + Unpin>(
    writer: &mut W,
    envelope: &Envelope,
    timeout: Duration,
) -> Result<(), ProtoError> {
    let bytes = encode_frame(envelope)?;
    tokio::time::timeout(timeout, async {
        writer.write_all(&bytes).await?;
        writer.flush().await?;
        Ok::<(), std::io::Error>(())
    })
    .await
    .map_err(|_| ProtoError::Timeout)?
    .map_err(ProtoError::Io)
}

/// Reads a framed [`Envelope`] from an async reader, rejecting oversized lengths before allocating.
pub async fn read_frame<R: AsyncRead + Unpin>(
    reader: &mut R,
    timeout: Duration,
) -> Result<Envelope, ProtoError> {
    let mut len_buf = [0u8; 4];
    tokio::time::timeout(timeout, reader.read_exact(&mut len_buf))
        .await
        .map_err(|_| ProtoError::Timeout)?
        .map_err(ProtoError::Io)?;

    let len = u32::from_le_bytes(len_buf) as usize;
    if len == 0 {
        return Err(ProtoError::EmptyFrame);
    }
    if len > MAX_FRAME_BYTES {
        return Err(ProtoError::FrameTooLarge { len });
    }

    let mut body = vec![0u8; len];
    tokio::time::timeout(timeout, reader.read_exact(&mut body))
        .await
        .map_err(|_| ProtoError::Timeout)?
        .map_err(ProtoError::Io)?;

    decode_body(&body)
}

fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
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
        assert_eq!(CRATE_NAME, "smp-proto");
        assert_ne!(version(), "");
    }

    #[test]
    fn session_token_redacts_debug_and_verifies() {
        let token = SessionToken::generate().expect("csprng token");
        assert_eq!(token.expose_secret().len(), 64);
        assert!(token.verify(token.expose_secret()));
        assert!(!token.verify("0000"));
        let dbg = format!("{token:?}");
        assert!(!dbg.contains(token.expose_secret()));
        assert!(dbg.contains("REDACTED"));
    }

    #[test]
    fn frame_roundtrip_and_version_rejection() {
        let env = Envelope::new(7, FrameKind::Ping, serde_json::json!({"ok": true}));
        let wire = encode_frame(&env).expect("encode");
        let len = u32::from_le_bytes([wire[0], wire[1], wire[2], wire[3]]) as usize;
        assert_eq!(len, wire.len() - 4);
        let decoded = decode_body(&wire[4..]).expect("decode");
        assert_eq!(decoded, env);

        let mut bad = env;
        bad.v = 99;
        assert!(matches!(
            encode_frame(&bad),
            Err(ProtoError::UnsupportedVersion(99))
        ));
    }

    #[test]
    fn oversized_frame_rejected_before_alloc() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .expect("rt");
        rt.block_on(async {
            let too_big = (MAX_FRAME_BYTES as u32 + 1).to_le_bytes();
            let mut cursor = std::io::Cursor::new(too_big.to_vec());
            let err = read_frame(&mut cursor, Duration::from_secs(1)).await;
            assert!(matches!(err, Err(ProtoError::FrameTooLarge { .. })));
        });
    }

    #[test]
    fn side_channel_descriptor_validates_bounds() {
        let desc = SideChannelDescriptor {
            id: "som_frame_01".to_owned(),
            kind: SideChannelKind::Shm,
            byte_len: 1024,
            max_bytes: 4096,
            sha256: SideChannelDescriptor::compute_sha256(b"hello"),
        };
        assert!(desc.validate().is_ok());

        let mut bad_id = desc.clone();
        bad_id.id = "../escape".to_owned();
        assert!(bad_id.validate().is_err());

        let mut over = desc;
        over.byte_len = over.max_bytes + 1;
        assert!(over.validate().is_err());
    }
}
