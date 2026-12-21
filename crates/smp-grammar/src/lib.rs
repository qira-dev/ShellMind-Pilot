//! Sub-millisecond zero-LLM deterministic command parser and reversible undo triggers.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Crate identifier used during startup diagnostics and audit tagging.
pub const CRATE_NAME: &str = "smp-grammar";

/// Returns the crate version string.
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Scroll direction parsed by the deterministic grammar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrollDirection {
    Up,
    Down,
    Left,
    Right,
}

/// Control/system intent parsed without calling any LLM.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemIntent {
    UndoLastAction,
    Pause,
    Resume,
    Stop,
    Status,
    Doctor,
    Help,
}

/// Parameterized deterministic command emitted by `smp-grammar`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ParsedCommand {
    OpenApp { app: String },
    ClickTarget { target: String },
    TypeText { text: String },
    PressKey { combo: String },
    Scroll { dir: ScrollDirection, steps: u8 },
    System { intent: SystemIntent },
}

/// Outcome of attempting zero-LLM grammar parsing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ParseOutcome {
    Matched { command: ParsedCommand },
    FallbackToBrain,
}

/// Validation error for unsafe parameterized bindings.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum GrammarError {
    #[error("input contains disallowed control characters")]
    ControlCharacters,
    #[error("input exceeds maximum deterministic command length ({max} bytes)")]
    TooLong { max: usize },
}

/// Hard length limit for fast-path grammar parsing.
pub const MAX_INPUT_BYTES: usize = 512;

/// Parses a single user command in deterministic linear time (`< 1 ms` p99, zero regex, zero LLM).
pub fn parse(raw: &str) -> Result<ParseOutcome, GrammarError> {
    if raw.len() > MAX_INPUT_BYTES {
        return Err(GrammarError::TooLong {
            max: MAX_INPUT_BYTES,
        });
    }
    if raw.chars().any(|c| c.is_control() && c != '\t') {
        return Err(GrammarError::ControlCharacters);
    }

    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(ParseOutcome::FallbackToBrain);
    }

    let lower = trimmed.to_lowercase();

    // Exact system/control intents (EN + BN).
    let sys_intent = match lower.as_str() {
        "undo" | "undo last" | "undo last action" | "আনডু" | "আগেরটা ফিরিয়ে আনো" => {
            Some(SystemIntent::UndoLastAction)
        }
        "pause" | "বিরতি" => Some(SystemIntent::Pause),
        "resume" | "চালু করো" => Some(SystemIntent::Resume),
        "stop" | "cancel" | "abort" | "থামো" | "বন্ধ করো" => {
            Some(SystemIntent::Stop)
        }
        "status" | "স্ট্যাটাস" => Some(SystemIntent::Status),
        "doctor" => Some(SystemIntent::Doctor),
        "help" | "সাহায্য" => Some(SystemIntent::Help),
        _ => None,
    };
    if let Some(intent) = sys_intent {
        return Ok(ParseOutcome::Matched {
            command: ParsedCommand::System { intent },
        });
    }

    // Split leading verb safely.
    let Some((verb_orig, rest_orig)) = trimmed.split_once(char::is_whitespace) else {
        return Ok(ParseOutcome::FallbackToBrain);
    };
    let verb = verb_orig.to_lowercase();
    let rest = rest_orig.trim();
    if rest.is_empty() {
        return Ok(ParseOutcome::FallbackToBrain);
    }

    match verb.as_str() {
        "open" | "launch" | "খোলো" => {
            if is_safe_binding(rest) {
                Ok(ParseOutcome::Matched {
                    command: ParsedCommand::OpenApp {
                        app: rest.to_owned(),
                    },
                })
            } else {
                Ok(ParseOutcome::FallbackToBrain)
            }
        }
        "click" | "tap" | "ক্লিক" => {
            if is_safe_binding(rest) {
                Ok(ParseOutcome::Matched {
                    command: ParsedCommand::ClickTarget {
                        target: rest.to_owned(),
                    },
                })
            } else {
                Ok(ParseOutcome::FallbackToBrain)
            }
        }
        "type" | "write" => {
            let text = strip_quotes(rest);
            Ok(ParseOutcome::Matched {
                command: ParsedCommand::TypeText {
                    text: text.to_owned(),
                },
            })
        }
        "press" | "hotkey" => {
            if rest
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'_')
            {
                Ok(ParseOutcome::Matched {
                    command: ParsedCommand::PressKey {
                        combo: rest.to_ascii_lowercase(),
                    },
                })
            } else {
                Ok(ParseOutcome::FallbackToBrain)
            }
        }
        "scroll" => Ok(parse_scroll(rest)),
        _ => Ok(ParseOutcome::FallbackToBrain),
    }
}

fn parse_scroll(rest: &str) -> ParseOutcome {
    let mut parts = rest.split_whitespace();
    let Some(dir_str) = parts.next() else {
        return ParseOutcome::FallbackToBrain;
    };
    let dir = match dir_str.to_ascii_lowercase().as_str() {
        "up" => ScrollDirection::Up,
        "down" => ScrollDirection::Down,
        "left" => ScrollDirection::Left,
        "right" => ScrollDirection::Right,
        _ => return ParseOutcome::FallbackToBrain,
    };
    let steps = match parts.next() {
        None => 3,
        Some(n) => match n.parse::<u8>() {
            Ok(v) if (1..=20).contains(&v) => v,
            _ => return ParseOutcome::FallbackToBrain,
        },
    };
    if parts.next().is_some() {
        return ParseOutcome::FallbackToBrain;
    }
    ParseOutcome::Matched {
        command: ParsedCommand::Scroll { dir, steps },
    }
}

fn strip_quotes(s: &str) -> &str {
    if s.len() >= 2
        && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')))
    {
        &s[1..s.len() - 1]
    } else {
        s
    }
}

fn is_safe_binding(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && !s
            .chars()
            .any(|c| matches!(c, ';' | '|' | '&' | '`' | '$' | '\n' | '\r'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn crate_metadata_is_populated() {
        assert_eq!(CRATE_NAME, "smp-grammar");
        assert_ne!(version(), "");
    }

    #[test]
    fn parses_en_and_bn_commands_and_rejects_shell_meta() {
        assert_eq!(
            parse("undo last action"),
            Ok(ParseOutcome::Matched {
                command: ParsedCommand::System {
                    intent: SystemIntent::UndoLastAction
                }
            })
        );
        assert_eq!(
            parse("থামো"),
            Ok(ParseOutcome::Matched {
                command: ParsedCommand::System {
                    intent: SystemIntent::Stop
                }
            })
        );
        assert_eq!(
            parse("click @e42"),
            Ok(ParseOutcome::Matched {
                command: ParsedCommand::ClickTarget {
                    target: "@e42".to_owned()
                }
            })
        );
        assert_eq!(
            parse("open firefox; rm -rf /"),
            Ok(ParseOutcome::FallbackToBrain)
        );
        assert_eq!(
            parse("scroll down 5"),
            Ok(ParseOutcome::Matched {
                command: ParsedCommand::Scroll {
                    dir: ScrollDirection::Down,
                    steps: 5
                }
            })
        );
    }

    #[test]
    fn grammar_p99_is_strictly_under_1ms() {
        let samples = [
            "open firefox",
            "click @e12",
            "type \"hello world\"",
            "press ctrl+s",
            "scroll down 4",
            "undo last action",
            "summarize the active document and email my team",
        ];
        let mut durations_us = Vec::with_capacity(1000);
        for i in 0..1000 {
            let input = samples[i % samples.len()];
            let t0 = Instant::now();
            let _ = parse(input);
            durations_us.push(t0.elapsed().as_micros());
        }
        durations_us.sort_unstable();
        let p99_us = durations_us[990];
        assert!(p99_us < 1000, "p99 was {p99_us}us (budget < 1000us)");
    }
}
