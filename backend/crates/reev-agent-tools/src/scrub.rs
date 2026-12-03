//! Secret scrubbing (security P0-4, tools half): everything a tool returns to the model (text, error
//! messages, structured meta) passes through `scrub`, and child processes never inherit secret-looking
//! environment variables. Redaction is by pattern (well-known token shapes, PEM blocks, `key=value`
//! pairs with secret-looking keys, URL credentials, Authorization headers) plus exact values the host
//! registers (`register_secret`, e.g. provider API keys it holds by reference).

use regex::Regex;
use serde_json::Value;
use std::sync::{OnceLock, RwLock};

pub const MASK: &str = "[REDACTED]";

fn patterns() -> &'static Vec<(Regex, String)> {
    static P: OnceLock<Vec<(Regex, String)>> = OnceLock::new();
    P.get_or_init(|| {
        let defs: &[(&str, &str)] = &[
            // PEM private key blocks
            (r"(?s)-----BEGIN [A-Z ]*PRIVATE KEY-----.*?(-----END [A-Z ]*PRIVATE KEY-----|\z)", MASK),
            // Authorization headers / bearer tokens
            (r"(?i)\b(authorization\s*[:=]\s*)(bearer|basic|token)\s+[A-Za-z0-9._~+/=\-]{8,}", "${1}${2} [REDACTED]"),
            (r"(?i)\bbearer\s+[A-Za-z0-9._~+/=\-]{16,}", "Bearer [REDACTED]"),
            // URL userinfo  scheme://user:pass@host
            (r"(?i)\b([a-z][a-z0-9+.\-]*://)[^/\s:@]+:[^/\s@]+@", "${1}[REDACTED]@"),
            // well-known token shapes
            (r"\bsk-[A-Za-z0-9_\-]{16,}\b", MASK),
            (r"\bgh[pousr]_[A-Za-z0-9]{20,}\b", MASK),
            (r"\bgithub_pat_[A-Za-z0-9_]{20,}\b", MASK),
            (r"\bxox[abprs]-[A-Za-z0-9\-]{10,}\b", MASK),
            (r"\b(AKIA|ASIA)[A-Z0-9]{16}\b", MASK),
            (r"\bAIza[0-9A-Za-z_\-]{30,}\b", MASK),
            (r"\beyJ[A-Za-z0-9_\-]{8,}\.[A-Za-z0-9_\-]{8,}\.[A-Za-z0-9_\-]{8,}\b", MASK),
            // key=value / "key": "value" with a secret-looking key
            (
                r#"(?i)(["']?[A-Za-z0-9_.\-]*(?:api[_\-]?key|secret|token|passw(?:or)?d|passwd|credential|private[_\-]?key|access[_\-]?key)[A-Za-z0-9_.\-]*["']?\s*[:=]\s*)(?:"[^"\r\n]{4,}"|'[^'\r\n]{4,}'|[^\s"',;&]{4,})"#,
                "${1}[REDACTED]",
            ),
        ];
        defs.iter().map(|(p, r)| (Regex::new(p).expect("scrub pattern"), r.to_string())).collect()
    })
}

fn registered() -> &'static RwLock<Vec<String>> {
    static R: OnceLock<RwLock<Vec<String>>> = OnceLock::new();
    R.get_or_init(|| RwLock::new(Vec::new()))
}

/// Register an exact secret value to be masked wherever it appears (ignored under 8 bytes: too
/// short to be a secret and would shred ordinary text).
pub fn register_secret(value: &str) {
    if value.len() < 8 {
        return;
    }
    let mut g = crate::write_recover(&registered());
    if !g.iter().any(|v| v == value) {
        g.push(value.to_string());
        // longest first so a secret that contains another is masked whole
        g.sort_by_key(|v| std::cmp::Reverse(v.len()));
    }
}

pub fn clear_registered() {
    crate::write_recover(&registered()).clear();
}

/// Mask secrets in `text`. Char-boundary safe, Arabic/any UTF-8 untouched.
pub fn scrub(text: &str) -> String {
    let mut out = text.to_string();
    for v in crate::read_recover(&registered()).iter() {
        if out.contains(v.as_str()) {
            out = out.replace(v.as_str(), MASK);
        }
    }
    for (re, rep) in patterns() {
        if re.is_match(&out) {
            out = re.replace_all(&out, rep.as_str()).into_owned();
        }
    }
    out
}

/// Scrub every string value (and object key values) inside structured output.
pub fn scrub_value(v: &mut Value) {
    match v {
        Value::String(s) => *s = scrub(s),
        Value::Array(a) => a.iter_mut().for_each(scrub_value),
        Value::Object(m) => {
            for (_, x) in m.iter_mut() {
                scrub_value(x);
            }
        }
        _ => {}
    }
}

/// True for environment variable names that must not reach child processes.
pub fn is_secret_env(name: &str) -> bool {
    let n = name.to_ascii_uppercase();
    const KEYS: &[&str] = &["API_KEY", "APIKEY", "SECRET", "TOKEN", "PASSWORD", "PASSWD", "PRIVATE_KEY", "CREDENTIAL", "ACCESS_KEY", "AUTH"];
    if n == "SSH_AUTH_SOCK" {
        return true;
    }
    // keep harmless names that merely contain a key word
    if matches!(n.as_str(), "AUTHOR" | "GIT_AUTHOR_NAME" | "GIT_AUTHOR_EMAIL" | "XAUTHORITY") {
        return false;
    }
    KEYS.iter().any(|k| n.contains(k))
        || n.starts_with("AWS_")
        || n.starts_with("REEV_SECRET")
}

/// Remove secret-looking variables from a command's environment.
pub fn sanitize_command_env(cmd: &mut std::process::Command) {
    for (k, _) in std::env::vars_os() {
        if let Some(k) = k.to_str() {
            if is_secret_env(k) {
                cmd.env_remove(k);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_shapes() {
        let s = scrub("key sk-abcdefghijklmnopqrstuvwx and ghp_abcdefghijklmnopqrstuvwxyz0123 and AKIAABCDEFGHIJKLMNOP end");
        assert!(!s.contains("sk-abc") && !s.contains("ghp_") && !s.contains("AKIA"), "{s}");
        assert!(s.contains("end"));
    }
    #[test]
    fn key_value_and_json() {
        let s = scrub(r#"API_KEY=hunter2hunter2 {"password": "p@ssw0rd!"} name=ahmed"#);
        assert!(!s.contains("hunter2") && !s.contains("p@ssw0rd"), "{s}");
        assert!(s.contains("name=ahmed"));
    }
    #[test]
    fn headers_urls_pem_jwt() {
        let s = scrub("Authorization: Bearer abcdefghijklmnop1234\nhttps://u:pw123@host.io/x\n-----BEGIN RSA PRIVATE KEY-----\nMIIabc\n-----END RSA PRIVATE KEY-----\neyJhbGciOiJI.eyJzdWIiOiIx.SflKxwRJSMeKKF2QT4");
        assert!(!s.contains("abcdefghijklmnop1234") && !s.contains("pw123") && !s.contains("MIIabc") && !s.contains("SflKxw"), "{s}");
        assert!(s.contains("host.io"));
    }
    #[test]
    fn arabic_untouched_and_registered_value() {
        let t = "مرحبا بالعالم، كلمة السر مخفية";
        assert_eq!(scrub(t), t);
        register_secret("مفتاح-سري-طويل-123");
        assert_eq!(scrub("x مفتاح-سري-طويل-123 y"), format!("x {MASK} y"));
        register_secret("short");
        assert_eq!(scrub("short"), "short");
        clear_registered();
    }
    #[test]
    fn env_names() {
        assert!(is_secret_env("OPENAI_API_KEY") && is_secret_env("github_token") && is_secret_env("AWS_REGION") && is_secret_env("SSH_AUTH_SOCK"));
        assert!(!is_secret_env("PATH") && !is_secret_env("HOME") && !is_secret_env("GIT_AUTHOR_NAME"));
    }
    #[test]
    fn value_walk() {
        let mut v = serde_json::json!({"a":["token=abcdefgh1234"],"b":{"c":"ok"}});
        scrub_value(&mut v);
        assert_eq!(v["b"]["c"], "ok");
        assert!(!v.to_string().contains("abcdefgh1234"));
    }

    #[test]
    fn bash_output_scrubbed_and_env_stripped() {
        std::env::set_var("REEV_TEST_API_KEY", "envsecretvalue99");
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = crate::Registry::with_builtin();
        let o = r.execute(&ctx, "Bash", serde_json::json!({"command":"echo \"v=[$REEV_TEST_API_KEY]\"; echo password=abc12345xyz"}));
        assert!(!o.is_error);
        assert!(o.text.contains("v=[]"), "{}", o.text);
        assert!(!o.text.contains("abc12345xyz"), "{}", o.text);
    }
}
