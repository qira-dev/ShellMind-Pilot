//! Client-side PII and secret redaction (`Q143–Q146`).
//!
//! Runs locally before any text is written to logs, audit DB, or remote brain APIs.

use serde::{Deserialize, Serialize};

/// Category of redacted sensitive value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RedactionKind {
    ApiKey,
    BearerToken,
    PrivateKeyBlock,
    SecretAssignment,
    Email,
    CreditCard,
}

/// Result of client-side secret/PII redaction (never exposes original secret substrings).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RedactionResult {
    pub redacted: String,
    pub replacement_count: usize,
    pub kinds: Vec<RedactionKind>,
}

/// Redacts common API keys, bearer tokens, private key blocks, `key=value` secrets,
/// emails, and Luhn-valid payment card numbers.
pub fn redact_secrets(input: &str) -> RedactionResult {
    let mut out = input.to_owned();
    let mut count = 0usize;
    let mut kinds = Vec::new();

    let (next, c) = redact_private_key_blocks(&out);
    if c > 0 {
        out = next;
        count += c;
        kinds.push(RedactionKind::PrivateKeyBlock);
    }

    let (next, c) = redact_bearer_tokens(&out);
    if c > 0 {
        out = next;
        count += c;
        kinds.push(RedactionKind::BearerToken);
    }

    let (next, c) = redact_prefixed_keys(&out);
    if c > 0 {
        out = next;
        count += c;
        kinds.push(RedactionKind::ApiKey);
    }

    let (next, c) = redact_assignments(&out);
    if c > 0 {
        out = next;
        count += c;
        kinds.push(RedactionKind::SecretAssignment);
    }

    let (next, c) = redact_emails(&out);
    if c > 0 {
        out = next;
        count += c;
        kinds.push(RedactionKind::Email);
    }

    let (next, c) = redact_credit_cards(&out);
    if c > 0 {
        out = next;
        count += c;
        kinds.push(RedactionKind::CreditCard);
    }

    RedactionResult {
        redacted: out,
        replacement_count: count,
        kinds,
    }
}

fn redact_private_key_blocks(input: &str) -> (String, usize) {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    let mut count = 0usize;
    while let Some(start) = rest.find("-----BEGIN ") {
        out.push_str(&rest[..start]);
        let after_begin = &rest[start..];
        if let Some(end_marker) = after_begin.find("-----END ") {
            let tail = &after_begin[end_marker..];
            let block_end = tail.find("-----").map_or(tail.len(), |idx| {
                // find closing dashes after "END ... "
                tail[idx + 5..]
                    .find("-----")
                    .map_or(tail.len(), |close| idx + 5 + close + 5)
            });
            out.push_str("[REDACTED_PRIVATE_KEY]");
            count += 1;
            rest = &tail[block_end..];
        } else {
            out.push_str("[REDACTED_PRIVATE_KEY]");
            count += 1;
            return (out, count);
        }
    }
    out.push_str(rest);
    (out, count)
}

fn redact_bearer_tokens(input: &str) -> (String, usize) {
    let lower = input.to_ascii_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    let mut count = 0usize;
    let bytes = input.as_bytes();
    while i < input.len() {
        if lower[i..].starts_with("bearer ") {
            let tok_start = i + 7;
            let mut end = tok_start;
            while end < bytes.len() && is_token_char(bytes[end]) {
                end += 1;
            }
            if end - tok_start >= 8 {
                out.push_str(&input[i..tok_start]);
                out.push_str("[REDACTED_TOKEN]");
                count += 1;
                i = end;
                continue;
            }
        }
        let ch_len = input[i..].chars().next().map_or(1, char::len_utf8);
        out.push_str(&input[i..i + ch_len]);
        i += ch_len;
    }
    (out, count)
}

fn redact_prefixed_keys(input: &str) -> (String, usize) {
    const PREFIXES: &[(&str, usize)] = &[
        ("sk-", 16),
        ("AIza", 16),
        ("ghp_", 16),
        ("github_pat_", 16),
        ("AKIA", 16),
        ("xoxb-", 12),
        ("xoxp-", 12),
    ];

    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    let mut count = 0usize;
    let bytes = input.as_bytes();
    while i < input.len() {
        let mut matched = false;
        if i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_') {
            for &(prefix, min_len) in PREFIXES {
                if input[i..].starts_with(prefix) {
                    let mut end = i + prefix.len();
                    while end < bytes.len() && is_token_char(bytes[end]) {
                        end += 1;
                    }
                    if end - i >= min_len {
                        out.push_str("[REDACTED_KEY]");
                        count += 1;
                        i = end;
                        matched = true;
                        break;
                    }
                }
            }
        }
        if !matched {
            let ch_len = input[i..].chars().next().map_or(1, char::len_utf8);
            out.push_str(&input[i..i + ch_len]);
            i += ch_len;
        }
    }
    (out, count)
}

fn redact_assignments(input: &str) -> (String, usize) {
    const KEYS: &[&str] = &[
        "password",
        "passwd",
        "secret",
        "api_key",
        "apikey",
        "access_token",
        "auth_token",
    ];
    let lower = input.to_ascii_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    let mut count = 0usize;
    let bytes = input.as_bytes();

    while i < input.len() {
        let mut matched = false;
        let prev_ok = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
        if prev_ok {
            for &key in KEYS {
                if lower[i..].starts_with(key) {
                    let mut j = i + key.len();
                    while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                        j += 1;
                    }
                    if j < bytes.len() && (bytes[j] == b'=' || bytes[j] == b':') {
                        j += 1;
                        while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                            j += 1;
                        }
                        let val_start = j;
                        let quoted = j < bytes.len() && (bytes[j] == b'"' || bytes[j] == b'\'');
                        if quoted {
                            let quote = bytes[j];
                            j += 1;
                            while j < bytes.len() && bytes[j] != quote {
                                j += 1;
                            }
                            if j < bytes.len() {
                                j += 1;
                            }
                        } else {
                            while j < bytes.len()
                                && !bytes[j].is_ascii_whitespace()
                                && bytes[j] != b','
                                && bytes[j] != b';'
                            {
                                j += 1;
                            }
                        }
                        if j > val_start && !input[val_start..j].starts_with("[REDACTED") {
                            out.push_str(&input[i..val_start]);
                            out.push_str("[REDACTED_SECRET]");
                            count += 1;
                            i = j;
                            matched = true;
                            break;
                        }
                    }
                }
            }
        }
        if !matched {
            let ch_len = input[i..].chars().next().map_or(1, char::len_utf8);
            out.push_str(&input[i..i + ch_len]);
            i += ch_len;
        }
    }
    (out, count)
}

fn redact_emails(input: &str) -> (String, usize) {
    let mut out = String::with_capacity(input.len());
    let mut count = 0usize;
    let mut first = true;
    for token in input.split_inclusive(char::is_whitespace) {
        let trimmed = token.trim_end_matches(|c: char| c.is_whitespace());
        let ws = &token[trimmed.len()..];
        let clean = trimmed.trim_matches(|c: char| matches!(c, ',' | ';' | '<' | '>' | '(' | ')'));
        if looks_like_email(clean) {
            let prefix_len = trimmed.find(clean).unwrap_or(0);
            out.push_str(&trimmed[..prefix_len]);
            out.push_str("[REDACTED_EMAIL]");
            out.push_str(&trimmed[prefix_len + clean.len()..]);
            out.push_str(ws);
            count += 1;
        } else {
            out.push_str(token);
        }
        first = false;
    }
    if first && !input.is_empty() {
        return (input.to_owned(), 0);
    }
    (out, count)
}

fn looks_like_email(s: &str) -> bool {
    let Some((local, domain)) = s.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && local
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+'))
        && domain
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
}

fn redact_credit_cards(input: &str) -> (String, usize) {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0usize;
    let mut count = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let mut end = i;
            let mut digits = Vec::new();
            while end < bytes.len()
                && (bytes[end].is_ascii_digit() || bytes[end] == b'-' || bytes[end] == b' ')
            {
                if bytes[end].is_ascii_digit() {
                    digits.push(bytes[end] - b'0');
                }
                end += 1;
            }
            // Trim trailing separators
            while end > i && !bytes[end - 1].is_ascii_digit() {
                end -= 1;
            }
            if (13..=19).contains(&digits.len()) && luhn_valid(&digits) {
                out.push_str("[REDACTED_CARD]");
                count += 1;
                i = end;
                continue;
            }
            out.push_str(&input[i..end]);
            i = end;
        } else {
            let ch_len = input[i..].chars().next().map_or(1, char::len_utf8);
            out.push_str(&input[i..i + ch_len]);
            i += ch_len;
        }
    }
    (out, count)
}

fn luhn_valid(digits: &[u8]) -> bool {
    let mut sum = 0u32;
    for (idx, &d) in digits.iter().rev().enumerate() {
        let mut v = u32::from(d);
        if idx % 2 == 1 {
            v *= 2;
            if v > 9 {
                v -= 9;
            }
        }
        sum += v;
    }
    sum > 0 && sum.is_multiple_of(10)
}

const fn is_token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'+' | b'/' | b'=')
}
