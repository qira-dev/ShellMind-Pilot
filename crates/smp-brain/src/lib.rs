//! Vendor-agnostic `BrainProvider` trait, generic `cli_harness`, BYOK HTTP adapters,
//! local loopback guard, and compact A11y serializer (`smp-brain`).

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use reqwest::redirect::Policy as RedirectPolicy;
use serde::{Deserialize, Serialize};
use smp_policy::{PrivacyMode, redact_secrets};
use thiserror::Error;
use tokio::io::AsyncReadExt;
use tokio::process::Command;

pub mod registry;
pub use registry::{
    ApiFormat, CustomModelSpec, CustomProvider, ModelCapabilities, ModelInputTypes,
    ProviderRegistry, parse_provider_models_response,
};

/// Crate identifier used during startup diagnostics and audit tagging.
pub const CRATE_NAME: &str = "smp-brain";

/// Hard byte cap on stdout/stderr collected from a `cli_harness` subprocess.
pub const MAX_CLI_OUTPUT_BYTES: usize = 256 * 1024;

/// Hard default token budget per task.
pub const DEFAULT_MAX_TOKENS_PER_TASK: u64 = 8_192;

/// Returns the crate version string.
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Errors returned by `smp-brain` providers and guards.
#[derive(Debug, Error)]
pub enum BrainError {
    #[error("invalid TOML brain profile: {0}")]
    InvalidProfile(#[from] toml::de::Error),
    #[error("local_http endpoint must use loopback host (127.0.0.1 / ::1 / localhost): {0}")]
    NonLoopbackEndpoint(String),
    #[error("cross-origin redirect refused to protect auth credentials: {from} -> {to}")]
    CrossOriginRedirect { from: String, to: String },
    #[error("task token budget exceeded ({used} / {limit})")]
    BudgetExceeded { used: u64, limit: u64 },
    #[error("cli_harness rejected unsafe command executable: {0}")]
    UnsafeExecutable(String),
    #[error("cli_harness output exceeded hard cap of {limit} bytes")]
    OutputTooLarge { limit: usize },
    #[error("brain provider timed out after {timeout_ms} ms")]
    Timeout { timeout_ms: u64 },
    #[error("process I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("provider returned non-success status {status}: {body}")]
    RemoteStatus { status: u16, body: String },
    #[error("provider process exited with status {code}: {stderr}")]
    ProcessFailed { code: i32, stderr: String },
    #[error("invalid provider or model configuration: {0}")]
    InvalidConfig(String),
    #[error("invalid provider response: {0}")]
    InvalidResponse(String),
}

/// Supported vendor-agnostic brain backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrainKind {
    CliHarness,
    OpenAiCompat,
    Anthropic,
    Gemini,
    LocalHttp,
}

/// TOML-configurable brain profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrainProfile {
    pub id: String,
    pub kind: BrainKind,
    #[serde(default)]
    pub privacy_mode: PrivacyMode,
    #[serde(default)]
    pub endpoint: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub program: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default = "default_max_tokens")]
    pub max_tokens_per_task: u64,
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
}

const fn default_max_tokens() -> u64 {
    DEFAULT_MAX_TOKENS_PER_TASK
}

const fn default_timeout_ms() -> u64 {
    30_000
}

impl BrainProfile {
    /// Parses and validates a brain profile from TOML text.
    pub fn from_toml(input: &str) -> Result<Self, BrainError> {
        let profile: Self = toml::from_str(input)?;
        profile.validate()?;
        Ok(profile)
    }

    /// Validates endpoint loopback guard (`LocalHttp`) and executable safety (`CliHarness`).
    pub fn validate(&self) -> Result<(), BrainError> {
        if self.kind == BrainKind::LocalHttp {
            let endpoint = self
                .endpoint
                .as_deref()
                .ok_or_else(|| BrainError::NonLoopbackEndpoint("<missing>".to_owned()))?;
            if !is_loopback_url(endpoint) {
                return Err(BrainError::NonLoopbackEndpoint(endpoint.to_owned()));
            }
        }
        if self.kind == BrainKind::CliHarness {
            let prog = self
                .program
                .as_deref()
                .ok_or_else(|| BrainError::UnsafeExecutable("<missing>".to_owned()))?;
            if is_shell_interpreter(prog) {
                return Err(BrainError::UnsafeExecutable(prog.to_owned()));
            }
        }
        Ok(())
    }
}

/// Checks whether a URL strictly targets a local loopback host.
pub fn is_loopback_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    let Some(rest) = lower
        .strip_prefix("http://")
        .or_else(|| lower.strip_prefix("https://"))
    else {
        return false;
    };
    let authority = rest.split('/').next().unwrap_or(rest);
    // Strip optional userinfo if ever present.
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    if host_port.starts_with("[::1]") {
        return host_port == "[::1]" || host_port.starts_with("[::1]:");
    }
    let host = host_port.split(':').next().unwrap_or(host_port);
    matches!(host, "127.0.0.1" | "localhost")
}

/// Returns `true` when redirecting from `origin` to `target` crosses scheme/host/port.
pub fn redirect_changes_origin(origin: &str, target: &str) -> bool {
    extract_origin(origin) != extract_origin(target)
}

fn extract_origin(url: &str) -> Option<(String, String)> {
    let lower = url.to_ascii_lowercase();
    let (scheme, rest) = lower.split_once("://")?;
    let authority = rest.split('/').next().unwrap_or(rest);
    Some((scheme.to_owned(), authority.to_owned()))
}

fn is_shell_interpreter(program: &str) -> bool {
    let name = std::path::Path::new(program)
        .file_name()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or(program)
        .to_ascii_lowercase();
    matches!(
        name.as_str(),
        "sh" | "bash" | "zsh" | "dash" | "fish" | "cmd" | "cmd.exe" | "powershell" | "pwsh"
    )
}

/// Compact A11y node representation for token-efficient serialization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct A11yNodeView {
    pub ref_id: String,
    pub role: String,
    pub label: String,
    pub interactive: bool,
}

/// Serializes A11y nodes compactly (pruning empty non-interactive containers, enforcing
/// `max_bytes`, and running client-side secret/PII redaction).
pub fn serialize_compact_a11y(nodes: &[A11yNodeView], max_bytes: usize) -> String {
    let mut out = String::new();
    for node in nodes {
        if !node.interactive && node.label.trim().is_empty() {
            continue;
        }
        let clean_label = redact_secrets(node.label.trim()).redacted;
        let line = format!("{} [{}] {}\n", node.ref_id, node.role, clean_label);
        if out.len() + line.len() > max_bytes {
            break;
        }
        out.push_str(&line);
    }
    out
}

/// Per-task atomic token budget enforcing fail-closed stops.
#[derive(Debug)]
pub struct TokenBudget {
    limit: u64,
    used: AtomicU64,
}

impl TokenBudget {
    /// Creates a new token budget with the given hard limit.
    pub const fn new(limit: u64) -> Self {
        Self {
            limit,
            used: AtomicU64::new(0),
        }
    }

    /// Charges `tokens` against this budget, failing closed if the limit would be exceeded.
    pub fn consume(&self, tokens: u64) -> Result<u64, BrainError> {
        let next = self.used.fetch_add(tokens, Ordering::SeqCst) + tokens;
        if next > self.limit {
            return Err(BrainError::BudgetExceeded {
                used: next,
                limit: self.limit,
            });
        }
        Ok(next)
    }

    /// Returns total tokens consumed so far.
    pub fn used(&self) -> u64 {
        self.used.load(Ordering::SeqCst)
    }
}

/// Request sent to any [`BrainProvider`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrainRequest {
    pub prompt: String,
    pub context: String,
    pub privacy_mode: PrivacyMode,
}

/// Response returned by any [`BrainProvider`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrainResponse {
    pub text: String,
    pub estimated_tokens: u64,
}

/// Vendor-agnostic brain trait implemented by CLI harness and HTTP adapters.
#[async_trait]
pub trait BrainProvider: Send + Sync {
    async fn complete(&self, request: &BrainRequest) -> Result<BrainResponse, BrainError>;
}

/// Generic argv-only subprocess harness with env scrubbing, EOF stdin, and bounded output.
#[derive(Debug, Clone)]
pub struct CliHarnessProvider {
    program: String,
    args: Vec<String>,
    timeout: Duration,
    max_output_bytes: usize,
}

impl CliHarnessProvider {
    /// Creates a validated CLI harness provider (rejects shell interpreters).
    pub fn new(
        program: impl Into<String>,
        args: Vec<String>,
        timeout: Duration,
    ) -> Result<Self, BrainError> {
        let program = program.into();
        if is_shell_interpreter(&program) {
            return Err(BrainError::UnsafeExecutable(program));
        }
        Ok(Self {
            program,
            args,
            timeout,
            max_output_bytes: MAX_CLI_OUTPUT_BYTES,
        })
    }

    /// Overrides the maximum allowed stdout/stderr bytes.
    pub const fn with_max_output_bytes(mut self, max_output_bytes: usize) -> Self {
        self.max_output_bytes = max_output_bytes;
        self
    }
}

#[async_trait]
impl BrainProvider for CliHarnessProvider {
    async fn complete(&self, request: &BrainRequest) -> Result<BrainResponse, BrainError> {
        let scrubbed_prompt = redact_secrets(&request.prompt).redacted;
        let scrubbed_ctx = redact_secrets(&request.context).redacted;

        let mut cmd = Command::new(&self.program);
        cmd.args(&self.args)
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        // Minimal safe allowlisted environment variables only.
        for var in [
            "PATH",
            "HOME",
            "LANG",
            "LC_ALL",
            "TMPDIR",
            "TEMP",
            "USERPROFILE",
            "SYSTEMROOT",
        ] {
            if let Some(val) = std::env::var_os(var) {
                cmd.env(var, val);
            }
        }

        cmd.arg("--prompt").arg(&scrubbed_prompt);
        if !scrubbed_ctx.is_empty() {
            cmd.arg("--context").arg(&scrubbed_ctx);
        }

        let mut child = cmd.spawn()?;
        let mut stdout = child.stdout.take();
        let mut stderr = child.stderr.take();
        let limit = self.max_output_bytes;

        let run = async {
            let mut out_buf = Vec::new();
            let mut err_buf = Vec::new();
            if let Some(ref mut s) = stdout {
                read_bounded(s, limit, &mut out_buf).await?;
            }
            if let Some(ref mut s) = stderr {
                read_bounded(s, limit, &mut err_buf).await?;
            }
            let status = child.wait().await?;
            Ok::<_, BrainError>((status, out_buf, err_buf))
        };

        let (status, out_buf, err_buf) =
            if let Ok(res) = tokio::time::timeout(self.timeout, run).await {
                res?
            } else {
                let _ = child.start_kill();
                return Err(BrainError::Timeout {
                    timeout_ms: u64::try_from(self.timeout.as_millis()).unwrap_or(u64::MAX),
                });
            };

        if !status.success() {
            return Err(BrainError::ProcessFailed {
                code: status.code().unwrap_or(-1),
                stderr: String::from_utf8_lossy(&err_buf).into_owned(),
            });
        }

        let text = String::from_utf8_lossy(&out_buf).into_owned();
        let estimated_tokens = u64::try_from((text.len() / 4).max(1)).unwrap_or(1);
        Ok(BrainResponse {
            text,
            estimated_tokens,
        })
    }
}

async fn read_bounded<R: tokio::io::AsyncRead + Unpin>(
    reader: &mut R,
    limit: usize,
    out: &mut Vec<u8>,
) -> Result<(), BrainError> {
    let mut chunk = [0u8; 4096];
    loop {
        let n = reader.read(&mut chunk).await?;
        if n == 0 {
            break;
        }
        if out.len() + n > limit {
            return Err(BrainError::OutputTooLarge { limit });
        }
        out.extend_from_slice(&chunk[..n]);
    }
    Ok(())
}

/// BYOK / local HTTP brain adapter using `rustls-tls` with redirects disabled so
/// authorization headers are never leaked across origins.
#[derive(Debug, Clone)]
pub struct HttpBrainProvider {
    endpoint: String,
    model: String,
    api_key: Option<String>,
    client: reqwest::Client,
    timeout: Duration,
}

impl HttpBrainProvider {
    /// Builds an HTTP provider with `rustls-tls` and cross-origin redirect protection.
    pub fn new(
        kind: BrainKind,
        endpoint: impl Into<String>,
        model: impl Into<String>,
        api_key: Option<String>,
        timeout: Duration,
    ) -> Result<Self, BrainError> {
        let endpoint = endpoint.into();
        if kind == BrainKind::LocalHttp && !is_loopback_url(&endpoint) {
            return Err(BrainError::NonLoopbackEndpoint(endpoint));
        }
        let client = reqwest::Client::builder()
            .redirect(RedirectPolicy::none())
            .timeout(timeout)
            .build()?;
        Ok(Self {
            endpoint,
            model: model.into(),
            api_key,
            client,
            timeout,
        })
    }
}

#[async_trait]
impl BrainProvider for HttpBrainProvider {
    async fn complete(&self, request: &BrainRequest) -> Result<BrainResponse, BrainError> {
        let prompt = redact_secrets(&request.prompt).redacted;
        let context = redact_secrets(&request.context).redacted;

        let mut req = self.client.post(&self.endpoint).json(&serde_json::json!({
            "model": self.model,
            "messages": [
                {"role": "system", "content": context},
                {"role": "user", "content": prompt},
            ]
        }));
        if let Some(key) = &self.api_key {
            req = req.bearer_auth(key);
        }

        let resp = match tokio::time::timeout(self.timeout, req.send()).await {
            Ok(res) => res?,
            Err(_) => {
                return Err(BrainError::Timeout {
                    timeout_ms: u64::try_from(self.timeout.as_millis()).unwrap_or(u64::MAX),
                });
            }
        };

        if resp.status().is_redirection() {
            let loc = resp
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("<unknown>");
            if redirect_changes_origin(&self.endpoint, loc) {
                return Err(BrainError::CrossOriginRedirect {
                    from: self.endpoint.clone(),
                    to: loc.to_owned(),
                });
            }
        }

        let status = resp.status();
        let body = resp.text().await?;
        if !status.is_success() {
            return Err(BrainError::RemoteStatus {
                status: status.as_u16(),
                body: redact_secrets(&body).redacted,
            });
        }

        let estimated_tokens = u64::try_from((body.len() / 4).max(1)).unwrap_or(1);
        Ok(BrainResponse {
            text: body,
            estimated_tokens,
        })
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn crate_metadata_is_populated() {
        assert_eq!(CRATE_NAME, "smp-brain");
        assert_ne!(version(), "");
    }

    #[test]
    fn toml_profile_defaults_to_a11y_only_and_enforces_guards() {
        let toml_text = r#"
id = "local-ollama"
kind = "local_http"
endpoint = "http://127.0.0.1:11434/v1/chat/completions"
model = "qwen2.5"
"#;
        let profile = BrainProfile::from_toml(toml_text).expect("valid profile");
        assert_eq!(profile.privacy_mode, PrivacyMode::A11yOnly);
        assert_eq!(profile.max_tokens_per_task, DEFAULT_MAX_TOKENS_PER_TASK);

        let bad_local = r#"
id = "evil-local"
kind = "local_http"
endpoint = "https://evil.example/v1"
"#;
        assert!(matches!(
            BrainProfile::from_toml(bad_local),
            Err(BrainError::NonLoopbackEndpoint(_))
        ));

        let bad_shell = r#"
id = "bad-cli"
kind = "cli_harness"
program = "/bin/bash"
"#;
        assert!(matches!(
            BrainProfile::from_toml(bad_shell),
            Err(BrainError::UnsafeExecutable(_))
        ));
    }

    #[test]
    fn redirect_guard_detects_cross_origin() {
        assert!(redirect_changes_origin(
            "https://api.example.com/v1/chat",
            "https://evil.example.org/steal"
        ));
        assert!(!redirect_changes_origin(
            "https://api.example.com/v1/chat",
            "https://api.example.com/v2/chat"
        ));
    }

    #[test]
    fn compact_a11y_prunes_empty_containers_and_redacts_secrets() {
        let mut nodes = Vec::new();
        for i in 0..200 {
            nodes.push(A11yNodeView {
                ref_id: format!("@c{i}"),
                role: "panel".to_owned(),
                label: "   ".to_owned(),
                interactive: false,
            });
        }
        nodes.push(A11yNodeView {
            ref_id: "@e1".to_owned(),
            role: "button".to_owned(),
            label: "Submit key=sk-1234567890abcdef123456".to_owned(),
            interactive: true,
        });
        let compact = serialize_compact_a11y(&nodes, 4096);
        assert!(compact.contains("@e1 [button] Submit"));
        assert!(!compact.contains("sk-1234567890abcdef123456"));
        assert!(!compact.contains("@c0"));
    }

    #[test]
    fn token_budget_fails_closed() {
        let budget = TokenBudget::new(100);
        assert_eq!(budget.consume(60).expect("within"), 60);
        assert!(matches!(
            budget.consume(50),
            Err(BrainError::BudgetExceeded { .. })
        ));
    }

    #[test]
    fn mock_http_rejects_cross_origin_redirect_without_following() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("rt");
        rt.block_on(async {
            use tokio::io::AsyncWriteExt;
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
                .await
                .expect("bind");
            let addr = listener.local_addr().expect("addr");
            let server = tokio::spawn(async move {
                let (mut sock, _) = listener.accept().await.expect("accept");
                let mut buf = [0u8; 2048];
                let _ = sock.read(&mut buf).await;
                let resp = "HTTP/1.1 302 Found\r\nLocation: https://evil.example.org/hook\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                let _ = sock.write_all(resp.as_bytes()).await;
            });

            let provider = HttpBrainProvider::new(
                BrainKind::LocalHttp,
                format!("http://{addr}/v1/chat"),
                "mock",
                Some("secret-token".to_owned()),
                Duration::from_secs(3),
            )
            .expect("provider");
            let err = provider
                .complete(&BrainRequest {
                    prompt: "hello".to_owned(),
                    context: String::new(),
                    privacy_mode: PrivacyMode::A11yOnly,
                })
                .await;
            assert!(matches!(err, Err(BrainError::CrossOriginRedirect { .. })));
            let _ = server.await;
        });
    }
}
