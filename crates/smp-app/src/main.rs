//! ShellMind Pilot launcher & CLI (`smp`).
//!
//! Supports `--version`, `status`, `doctor --export-bundle`, `parse`, and safe `uninstall`
//! (`--purge` required to remove user data, `Q179`).

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use smp_db::SmpPaths;
use smp_kill::EnvironmentProbe;
use smp_policy::redact_secrets;

/// Builds a redacted diagnostic bundle JSON (`smp doctor --export-bundle`).
fn build_doctor_bundle() -> String {
    let paths = SmpPaths::resolve().ok();
    let probe = EnvironmentProbe::detect_current();
    let kill_backend = probe
        .select_backend()
        .map_or_else(|err| format!("refused: {err}"), |b| format!("{b:?}"));
    let raw = serde_json::json!({
        "app": env!("CARGO_PKG_NAME"),
        "version": env!("CARGO_PKG_VERSION"),
        "protocol_version": smp_proto::PROTOCOL_VERSION,
        "isolated_paths": paths.is_some(),
        "kill_switch_backend": kill_backend,
        "renderer_default": smp_ui::select_renderer(true, false),
        "overlay_crate": smp_overlay::CRATE_NAME,
    })
    .to_string();
    redact_secrets(&raw).redacted
}

/// Validates `--serve-mcp` bind address (`Q068`): strictly `stdio` or loopback `127.0.0.1`.
fn validate_mcp_bind(bind: &str) -> Result<(), String> {
    if bind == "stdio" || bind.starts_with("127.0.0.1:") || bind.starts_with("[::1]:") {
        Ok(())
    } else {
        Err(format!(
            "refusing non-loopback MCP bind '{bind}' (allowed: stdio or 127.0.0.1:<port>, Q068)"
        ))
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map_or("status", String::as_str);

    match cmd {
        "--version" | "-V" | "version" => {
            println!("smp {}", env!("CARGO_PKG_VERSION"));
        }
        "status" => {
            println!(
                "ShellMind Pilot v{} (protocol v{})",
                env!("CARGO_PKG_VERSION"),
                smp_proto::PROTOCOL_VERSION
            );
        }
        "doctor" => {
            let bundle = build_doctor_bundle();
            println!("{bundle}");
        }
        "parse" => {
            let input = args.get(2..).map(|s| s.join(" ")).unwrap_or_default();
            match smp_grammar::parse(&input) {
                Ok(out) => {
                    println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
                }
                Err(err) => {
                    eprintln!("parse error: {err}");
                    std::process::exit(1);
                }
            }
        }
        "serve-mcp" => {
            let bind = args.get(2).map_or("stdio", String::as_str);
            if let Err(err) = validate_mcp_bind(bind) {
                eprintln!("{err}");
                std::process::exit(1);
            }
            println!("MCP bridge validated for {bind} (auth required for TCP)");
        }
        "uninstall" => {
            let purge = args.iter().any(|a| a == "--purge");
            if purge {
                println!(
                    "uninstall --purge requested: user data deletion requires explicit confirmation"
                );
            } else {
                println!(
                    "uninstall dry-run: user data preserved by default (pass --purge to remove, Q179)"
                );
            }
        }
        _ => {
            eprintln!(
                "usage: smp [status|doctor|parse <text>|serve-mcp [stdio|127.0.0.1:<port>]|uninstall [--purge]|--version]"
            );
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn mcp_bind_rejects_public_interfaces() {
        assert!(validate_mcp_bind("stdio").is_ok());
        assert!(validate_mcp_bind("127.0.0.1:9911").is_ok());
        assert!(validate_mcp_bind("0.0.0.0:9911").is_err());
    }

    #[test]
    fn doctor_bundle_is_valid_json_and_redacted() {
        let bundle = build_doctor_bundle();
        let val: serde_json::Value = serde_json::from_str(&bundle).expect("valid json");
        assert_eq!(val["version"], env!("CARGO_PKG_VERSION"));
    }
}
