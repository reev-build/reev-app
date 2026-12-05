//! Full port of the original `shared/feedbackPrivacy.ts` (`redactFeedbackText`).
//! Same pattern tables, same pass order, same JSON-fragment handling. Only used
//! for feedback diagnostic material.
use regex::Regex;
use serde_json::Value;
use std::sync::OnceLock;
use url::Url;

const REDACTED: &str = "[REDACTED]";

fn re(p: &str) -> Regex {
    Regex::new(p).unwrap()
}

fn sensitive_key() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| re(r"(?i)(?:password|passwd|passphrase|secret|token|apikey|accesskey|privatekey|authorization|cookie|credential)"))
}

fn diagnostic_body_key() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        re(r"(?i)^(?:content|messages?|prompt|systemprompt|request|response|body|payload|input|output|toolinput|tooloutput|arguments|args|env|environment|headers|text|completion|result|stdout|stderr|data|params)$")
    })
}

fn sig_key() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| re(r"(?i)^(?:.*signature|sig|code)$"))
}

fn path_secret() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        re(r"(?i)^(?:webhook\w*|(?:password)?reset(?:password)?|invites?|invitations?|callback|downloads?|signed|verify|verification|activate|magiclink)$")
    })
}

fn normalize_key(key: &str) -> String {
    key.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

fn should_redact_key(key: &str, diagnostic: bool) -> bool {
    let n = normalize_key(key);
    sensitive_key().is_match(&n) || (diagnostic && diagnostic_body_key().is_match(&n))
}

struct FieldKey {
    key: String,
    quoted: bool,
    end: usize,
}

/// Original `fieldKeys`: double-quoted (JSON-escaped), single-quoted or bare
/// keys followed by `:` or `=`.
fn field_keys(text: &str) -> Vec<FieldKey> {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| re(r#"(?:"((?:\\.|[^"\\])*)"|'([^']*)'|([\w.-]+))\s*[:=]\s*"#));
    r.captures_iter(text)
        .map(|c| {
            let m = c.get(0).unwrap();
            let (key, quoted) = if let Some(dq) = c.get(1) {
                (json_unescape(dq.as_str()).unwrap_or_else(|| dq.as_str().to_string()), true)
            } else if let Some(sq) = c.get(2) {
                (sq.as_str().to_string(), true)
            } else {
                (c.get(3).unwrap().as_str().to_string(), false)
            };
            FieldKey {
                key,
                quoted,
                end: m.end(),
            }
        })
        .collect()
}

/// Minimal JSON string-body unescape (original used JSON.parse on the quoted key).
fn json_unescape(s: &str) -> Option<String> {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next()? {
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'r' => out.push('\r'),
            'b' => out.push('\u{8}'),
            'f' => out.push('\u{c}'),
            'u' => {
                let h: String = chars.by_ref().take(4).collect();
                let cp = u32::from_str_radix(&h, 16).ok()?;
                out.push(char::from_u32(cp)?);
            }
            other => out.push(other),
        }
    }
    Some(out)
}

/// Percent-decode (original decodeURIComponent); invalid sequences or UTF-8
/// prove nothing safe -> caller treats as sensitive.
fn percent_decode(s: &str) -> Result<String, ()> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() + 1 && i + 2 > bytes.len() {
                // fallthrough to error check below
            }
            if i + 2 >= bytes.len() && i + 3 > bytes.len() {
                return Err(());
            }
            let h = std::str::from_utf8(&bytes[i + 1..i + 3]).map_err(|_| ())?;
            let v = u8::from_str_radix(h, 16).map_err(|_| ())?;
            out.push(v);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| ())
}

fn should_redact_url_path(url: &Url, diagnostic: bool) -> bool {
    if diagnostic || !url.username().is_empty() || url.password().is_some() {
        return true;
    }
    if url.host_str() == Some("hooks.slack.com") {
        return true;
    }
    // Signed download object paths may be credentials; decide before query removal.
    for (key, _) in url.query_pairs() {
        if should_redact_key(&key, false) || sig_key().is_match(&normalize_key(&key)) {
            return true;
        }
    }
    match percent_decode(url.path()) {
        Ok(decoded) => decoded.split('/').any(|segment| {
            let n = normalize_key(segment);
            sensitive_key().is_match(&n) || path_secret().is_match(&n.to_lowercase())
        }),
        Err(_) => true,
    }
}

/// Original `redactValues`: header lines, private key blocks, bearer tokens,
/// sensitive kv pairs, URLs, user paths, and (diagnostic) emails.
fn redact_values(text: &str, diagnostic: bool) -> String {
    static HEADER: OnceLock<Regex> = OnceLock::new();
    static PRIVKEY: OnceLock<Regex> = OnceLock::new();
    static PRIVKEY_OPEN: OnceLock<Regex> = OnceLock::new();
    static BEARER: OnceLock<Regex> = OnceLock::new();
    static KV: OnceLock<Regex> = OnceLock::new();
    static URL_RE: OnceLock<Regex> = OnceLock::new();
    static USERPATH: OnceLock<Regex> = OnceLock::new();
    static EMAIL: OnceLock<Regex> = OnceLock::new();
    let header = HEADER.get_or_init(|| re(r"(?i)\b((?:Proxy-)?Authorization|Cookie|Set-Cookie)\s*:\s*[^\r\n]+"));
    // A complete block, dot-all: the body is several lines and every one of them is the secret.
    let privkey = PRIVKEY.get_or_init(|| re(r"(?s)-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----.*?-----END [A-Z0-9 ]*PRIVATE KEY-----"));
    // A BEGIN with no END (an ssh error, half a pasted key): redact that LINE, not the record. This used to
    // be a `$` inside the dot-all pattern, which matched end of TEXT and deleted every following line -
    // and bash results are event content, so one bad line truncated the diagnostics archive.
    let privkey_open = PRIVKEY_OPEN.get_or_init(|| re(r"(?m)-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----.*$"));
    let bearer = BEARER.get_or_init(|| re(r#"(?i)\bBearer\s+[^\s"'\\,;]+"#));
    let kv = KV.get_or_init(|| re(r#"([\w.-]+)(\s*[=:]\s*)(?:"(?:\\.|[^"\\])*"|'[^']*'|[^\s,;"'<>]+)"#));
    let url_re = URL_RE.get_or_init(|| re(r#"(?i)\b[a-z][a-z0-9+.-]*://[^\s"'<>\\]+"#));
    let userpath = USERPATH.get_or_init(|| re(r#"(?i)(?:/(?:Users|home)/|[a-z]:\\Users\\)[^\s"'<>]+"#));
    let email = EMAIL.get_or_init(|| re(r"(?i)\b[A-Z0-9._%+-]+@[A-Z0-9.-]+\.[A-Z]{2,}\b"));

    let result = header.replace_all(text, format!("$1: {REDACTED}"));
    let result = privkey.replace_all(&result, REDACTED);
    let result = privkey_open.replace_all(&result, REDACTED);
    let result = bearer.replace_all(&result, format!("Bearer {REDACTED}"));
    let result = kv.replace_all(&result, |c: &regex::Captures| {
        if should_redact_key(c.get(1).unwrap().as_str(), false) {
            format!("{}{}{}", &c[1], &c[2], REDACTED)
        } else {
            c.get(0).unwrap().as_str().to_string()
        }
    });
    let result = url_re.replace_all(&result, |c: &regex::Captures| {
        let raw = c.get(0).unwrap().as_str();
        match Url::parse(raw) {
            Ok(mut u) => {
                if should_redact_url_path(&u, diagnostic) && !u.path().is_empty() && u.path() != "/" {
                    u.set_path(&format!("/{REDACTED}"));
                }
                let _ = u.set_username("");
                let _ = u.set_password(None);
                u.set_query(None);
                u.set_fragment(None);
                u.to_string()
            }
            Err(_) => REDACTED.to_string(),
        }
    });
    let result = userpath.replace_all(&result, "[USER_PATH]");
    if diagnostic {
        return email.replace_all(&result, "[EMAIL]").into_owned();
    }
    result.into_owned()
}

/// Original `scrubValue`: recursive JSON scrub with key-based redaction.
fn scrub_value(value: &Value, diagnostic: bool, depth: u32) -> Value {
    if depth > 32 {
        return Value::String(REDACTED.into());
    }
    match value {
        Value::String(s) => Value::String(redact_text(s, diagnostic, depth + 1)),
        Value::Array(items) => {
            Value::Array(items.iter().map(|i| scrub_value(i, diagnostic, depth + 1)).collect())
        }
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| {
                    (
                        k.clone(),
                        if should_redact_key(k, diagnostic) {
                            Value::String(REDACTED.into())
                        } else {
                            scrub_value(v, diagnostic, depth + 1)
                        },
                    )
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

/// Original `redactPlainText`: whole-value pass, then per-line unsafe-field drop.
fn redact_plain_text(text: &str, diagnostic: bool) -> String {
    redact_values(text, diagnostic)
        .split('\n')
        .map(|line| {
            let line = line.strip_suffix('\r').unwrap_or(line);
            let unsafe_line = field_keys(line).iter().any(|f| {
                should_redact_key(&f.key, diagnostic)
                    && (f.quoted || diagnostic || !line[f.end..].starts_with(REDACTED))
            });
            if unsafe_line {
                REDACTED.to_string()
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Original `jsonFragmentEnd`: bracket-matched end of the JSON fragment at `start`.
fn json_fragment_end(text: &str, start: usize) -> usize {
    let bytes = text.as_bytes();
    let mut nesting = 0i32;
    let mut quoted = false;
    let mut escaped = false;
    let mut index = start;
    while index < bytes.len() {
        let c = bytes[index] as char;
        if quoted {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                quoted = false;
            }
        } else if c == '"' {
            quoted = true;
        } else if c == '{' || c == '[' {
            nesting += 1;
        } else if c == '}' || c == ']' {
            nesting -= 1;
            if nesting == 0 {
                return index + 1;
            }
        }
        index += 1;
    }
    text.len()
}

/// Original `redactText`.
fn redact_text(text: &str, diagnostic: bool, depth: u32) -> String {
    if depth > 32 {
        return REDACTED.to_string();
    }
    if let Ok(parsed) = serde_json::from_str::<Value>(text) {
        if parsed.is_object() || parsed.is_array() {
            return serde_json::to_string(&scrub_value(&parsed, diagnostic, depth + 1))
                .unwrap_or_else(|_| REDACTED.to_string());
        }
    }
    // Whole-text pass first so multi-line secrets (private keys) survive chunking.
    let source = redact_values(text, diagnostic);
    let mut chunks: Vec<String> = vec![];
    let mut cursor = 0usize;
    let bytes = source.as_bytes();
    let mut index = 0usize;
    while index < source.len() {
        if source[index..].starts_with(REDACTED) {
            index += REDACTED.len();
            continue;
        }
        let c = bytes[index] as char;
        if c != '{' && c != '[' {
            index += 1;
            continue;
        }
        let prefix = &source[cursor..index];
        let mut end = json_fragment_end(&source, index);
        let line_prefix = prefix.rsplit('\n').next().unwrap_or(prefix);
        let sensitive_value = field_keys(line_prefix)
            .iter()
            .any(|f| should_redact_key(&f.key, diagnostic));
        if sensitive_value {
            // Mixed text+object values: drop through end of the line.
            end = source[end..]
                .find('\n')
                .map(|i| end + i)
                .unwrap_or(source.len());
        }
        let fragment = &source[index..end];
        chunks.push(redact_plain_text(prefix, diagnostic));
        match serde_json::from_str::<Value>(fragment) {
            Ok(parsed) => {
                if sensitive_value {
                    chunks.push(REDACTED.to_string());
                } else {
                    chunks.push(
                        serde_json::to_string(&scrub_value(&parsed, diagnostic, depth + 1))
                            .unwrap_or_else(|_| REDACTED.to_string()),
                    );
                }
            }
            Err(_) => {
                let frag_sensitive = sensitive_value
                    || field_keys(fragment)
                        .iter()
                        .any(|f| should_redact_key(&f.key, diagnostic));
                chunks.push(if frag_sensitive {
                    REDACTED.to_string()
                } else {
                    redact_plain_text(fragment, diagnostic)
                });
            }
        }
        cursor = end;
        index = end.max(index + 1);
    }
    chunks.push(redact_plain_text(&source[cursor..], diagnostic));
    chunks.join("")
}

/// Original `redactFeedbackText`.
pub fn redact_feedback_text(text: &str, diagnostic: bool) -> String {
    redact_text(text, diagnostic, 0)
}

#[cfg(test)]
mod tests {
    use super::redact_feedback_text as redact;

    #[test]
    fn kv_and_headers() {
        assert_eq!(redact("password=hunter2", false), "password=[REDACTED]");
        assert_eq!(redact("foo=bar", false), "foo=bar");
        assert_eq!(
            redact("Authorization: Bearer abc.def.ghi", false),
            "Authorization: [REDACTED]"
        );
        assert_eq!(redact("Bearer token123", false), "Bearer [REDACTED]");
    }

    #[test]
    fn a_dangling_begin_marker_redacts_its_line_only() {
        // An ssh failure or a half-pasted key inside a bash result: the BEGIN marker, no END anywhere.
        // The old `(?s)...(?:END|$)` matched to end of TEXT and deleted the rest of the record.
        let text = "ssh: bad key -----BEGIN OPENSSH PRIVATE KEY-----\nline one\nline two\nline three";
        let out = redact(text, false);
        assert!(out.contains("line one"), "{out}");
        assert!(out.contains("line two"), "{out}");
        assert!(out.contains("line three"), "{out}");
        assert!(out.contains("[REDACTED]"), "{out}");
        assert!(!out.contains("BEGIN OPENSSH"), "{out}");
        // A complete block still goes whole, body included.
        let block = "before -----BEGIN RSA PRIVATE KEY-----\nAAAA\nBBBB\n-----END RSA PRIVATE KEY----- after";
        let whole = redact(block, false);
        assert!(!whole.contains("AAAA") && !whole.contains("BBBB"), "{whole}");
        assert!(whole.contains("before") && whole.contains("after"), "{whole}");
    }

    #[test]
    fn urls_and_paths() {
        assert_eq!(
            redact("see https://user:pass@example.com/path?sig=abc end", false),
            "see https://example.com/[REDACTED] end"
        );
        // Query signature keys mark the path sensitive even without userinfo.
        assert_eq!(
            redact("https://example.com/download?X-Amz-Signature=abc", false),
            "https://example.com/[REDACTED]"
        );
        // Plain URL keeps its path but loses query.
        assert_eq!(
            redact("https://example.com/docs?page=2", false),
            "https://example.com/docs"
        );
        assert_eq!(redact("at /home/ahmed/secret.txt now", false), "at [USER_PATH] now");
    }

    #[test]
    fn diagnostic_extras() {
        assert_eq!(redact("mail me@example.com now", true), "mail [EMAIL] now");
        // Plain text is unchanged.
        assert_eq!(redact("hello world", true), "hello world");
    }

    #[test]
    fn json_objects_and_private_keys() {
        let out = redact(r#"{"token":"abc","other":1}"#, true);
        let parsed: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(parsed["token"], "[REDACTED]");
        assert_eq!(parsed["other"], 1);

        let key = "-----BEGIN PRIVATE KEY-----\nMIIabc\n-----END PRIVATE KEY-----";
        assert_eq!(redact(key, false), "[REDACTED]");
    }
}
