//! Best-effort redaction of secrets from human- and machine-readable output.
//!
//! This is a defense-in-depth filter, not a parser: it recognizes common
//! `key=value`, `key: value`, and `Bearer <token>` shapes and replaces the
//! value with `***`. Callers must still avoid placing secrets into messages.

/// Returns `input` with recognized secret values replaced by `***`.
pub fn redact_secrets(input: &str) -> String {
    let mut out = redact_bearer_tokens(input);
    out = redact_key_values(&out);
    out
}

fn is_key_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn is_value_delimiter(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            ',' | ';' | '&' | '"' | '\'' | ')' | ']' | '}' | '<' | '>' | '|'
        )
}

/// Redacts `<scheme> <token>` credentials such as `Bearer abc123`.
fn redact_bearer_tokens(input: &str) -> String {
    const SCHEME: &str = "bearer";
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < bytes.len() {
        // Find a case-insensitive "bearer" at a word boundary.
        if bytes[i].eq_ignore_ascii_case(&b'b')
            && i + SCHEME.len() <= bytes.len()
            && input[i..i + SCHEME.len()].eq_ignore_ascii_case(SCHEME)
            && (i == 0 || !is_key_char(input[..i].chars().next_back().unwrap()))
            && (i + SCHEME.len() == bytes.len()
                || !is_key_char(input[i + SCHEME.len()..].chars().next().unwrap()))
        {
            let after = i + SCHEME.len();
            let rest = &input[after..];
            let trimmed = rest.trim_start();
            if trimmed.len() != rest.len() {
                // Emit "bearer" plus the whitespace that followed it.
                out.push_str(&input[i..after]);
                out.push_str(&rest[..rest.len() - trimmed.len()]);
                // Redact the token that follows.
                let token_end = trimmed.find(is_value_delimiter).unwrap_or(trimmed.len());
                out.push_str("***");
                let consumed = rest.len() - trimmed.len() + token_end;
                i = after + consumed;
                continue;
            }
        }
        out.push(input[i..].chars().next().unwrap());
        i += input[i..].chars().next().unwrap().len_utf8();
    }
    out
}

/// Redacts values in `key<sep>value` pairs for sensitive key names.
fn redact_key_values(input: &str) -> String {
    const KEYS: &[&str] = &[
        "password",
        "passwd",
        "secret",
        "token",
        "api_key",
        "apikey",
        "access_key",
        "private_key",
        "authorization",
        "auth",
        "credential",
    ];

    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < bytes.len() {
        let ch = input[i..].chars().next().unwrap();
        let mut matched = false;
        for key in KEYS {
            let klen = key.len();
            if i + klen <= bytes.len()
                && input[i..i + klen].eq_ignore_ascii_case(key)
                && (i + klen == bytes.len()
                    || !is_key_char(input[i + klen..].chars().next().unwrap()))
            {
                // After the key: optional whitespace, an optional closing
                // quote (JSON-style keys), optional whitespace, then '=' or ':'.
                let mut j = i + klen;
                while j < bytes.len() && input.as_bytes()[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < bytes.len() && matches!(input.as_bytes()[j], b'"' | b'\'') {
                    j += 1;
                    while j < bytes.len() && input.as_bytes()[j].is_ascii_whitespace() {
                        j += 1;
                    }
                }
                if j < bytes.len() && matches!(input.as_bytes()[j], b'=' | b':') {
                    let mut k = j + 1;
                    while k < bytes.len() && input.as_bytes()[k].is_ascii_whitespace() {
                        k += 1;
                    }
                    // Skip an optional opening quote; keep it in the output.
                    let quote = if k < bytes.len() && matches!(input.as_bytes()[k], b'"' | b'\'') {
                        Some(input.as_bytes()[k])
                    } else {
                        None
                    };
                    let value_start = if quote.is_some() { k + 1 } else { k };
                    let mut end = value_start;
                    while end < bytes.len() {
                        let c = input[end..].chars().next().unwrap();
                        let at_close = quote.is_some_and(|q| c == q as char);
                        if at_close || (quote.is_none() && is_value_delimiter(c)) {
                            break;
                        }
                        end += c.len_utf8();
                    }
                    // If the value is exactly "Bearer", also consume the
                    // following token so "Authorization: Bearer x" redacts x.
                    if input[value_start..end].eq_ignore_ascii_case("bearer") {
                        let mut m = end;
                        while m < bytes.len() && input.as_bytes()[m].is_ascii_whitespace() {
                            m += 1;
                        }
                        let mut n = m;
                        while n < bytes.len() {
                            let c = input[n..].chars().next().unwrap();
                            if is_value_delimiter(c) {
                                break;
                            }
                            n += c.len_utf8();
                        }
                        if n > m {
                            end = n;
                        }
                    }
                    out.push_str(&input[i..value_start]);
                    out.push_str("***");
                    i = end;
                    matched = true;
                    break;
                }
            }
        }
        if !matched {
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::redact_secrets;

    #[test]
    fn redacts_common_secret_shapes() {
        assert_eq!(redact_secrets("token=abc123"), "token=***");
        assert_eq!(redact_secrets("password: hunter2"), "password: ***");
        assert_eq!(
            redact_secrets("npm config set //registry.npmjs.org/:_authToken=sekrit"),
            "npm config set //registry.npmjs.org/:_authToken=***"
        );
        assert_eq!(
            redact_secrets("Authorization: Bearer abc.def.ghi"),
            "Authorization: ***"
        );
        assert_eq!(redact_secrets("Bearer tok123 rest"), "Bearer *** rest");
        assert_eq!(
            redact_secrets(r#"{"api_key": "sk-live-123"}"#),
            r#"{"api_key": "***"}"#
        );
    }

    #[test]
    fn leaves_non_secrets_alone() {
        assert_eq!(redact_secrets("tokenizer=fast"), "tokenizer=fast");
        assert_eq!(redact_secrets("author=someone"), "author=someone");
        assert_eq!(
            redact_secrets("build succeeded in 1.2s"),
            "build succeeded in 1.2s"
        );
    }
}
