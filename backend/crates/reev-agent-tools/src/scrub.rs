//! Secret scrubbing (security P0-4, tools half): everything a tool returns to the model (text, error
//! messages, structured meta) passes through `scrub`, and child processes never inherit secret-looking
//! environment variables. Redaction is by pattern (well-known token shapes, PEM blocks, `key=value`
//! pairs with secret-looking keys, URL credentials, Authorization headers) plus exact values the host
//! registers (`register_secret`, e.g. provider API keys it holds by reference).

use regex::Regex;
use serde_json::Value;
use std::sync::{OnceLock, RwLock};

pub const MASK: &str = "[REDACTED]";

/// The `key=value` rule. It is the one rule that matches a secret by the *name* of its key, and
/// ordinary source is full of such names: `max_output_tokens: Option<usize>`, `token_count: usize`,
/// `secret: String` all matched, so Read handed the model `max_output_tokens: [REDACTED]` for a file
/// whose text said otherwise, and an Edit written from that text could never match the disk.
/// File-content tools therefore skip this rule; everything else keeps it.
fn kv_pattern() -> &'static (Regex, String) {
    static P: OnceLock<(Regex, String)> = OnceLock::new();
    P.get_or_init(|| {
        (
            Regex::new(
                r#"(?i)(["']?[A-Za-z0-9_.\-]*(?:api[_\-]?key|secret|token|passw(?:or)?d|passwd|credential|private[_\-]?key|access[_\-]?key)[A-Za-z0-9_.\-]*["']?\s*[:=]\s*)(?:"[^"\r\n]{4,}"|'[^'\r\n]{4,}'|[^\s"',;&]{4,})"#,
            )
            .expect("scrub pattern"),
            "${1}[REDACTED]".to_string(),
        )
    })
}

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

/// Mask secrets in `text`, and say how many values were masked. Char-boundary safe, Arabic/any
/// UTF-8 untouched.
pub fn scrub_counted(text: &str) -> (String, usize) {
    let mut out = text.to_string();
    let mut n = 0usize;
    for v in crate::read_recover(&registered()).iter() {
        if out.contains(v.as_str()) {
            n += out.matches(v.as_str()).count();
            out = out.replace(v.as_str(), MASK);
        }
    }
    for (re, rep) in patterns() {
        if re.is_match(&out) {
            n += re.find_iter(&out).count();
            out = re.replace_all(&out, rep.as_str()).into_owned();
        }
    }
    let (re, rep) = kv_pattern();
    if re.is_match(&out) {
        n += re.find_iter(&out).count();
        out = re.replace_all(&out, rep.as_str()).into_owned();
    }
    (out, n)
}

/// Mask secrets in text that is *file content* the model must be able to edit against: the
/// token-shape, PEM, URL-credential, Authorization and registered-secret rules still apply, but the
/// `key=value` rule does not, because it redacts by key name and source code is full of key names.
/// A tool that returns lines from many files (Grep) therefore has to mask the lines that came from a
/// credential store itself, by the file each line came from: see `mask_env_assignment`.
pub fn scrub_file_content(text: &str) -> (String, usize) {
    let mut out = text.to_string();
    let mut n = 0usize;
    for v in crate::read_recover(&registered()).iter() {
        if out.contains(v.as_str()) {
            n += out.matches(v.as_str()).count();
            out = out.replace(v.as_str(), MASK);
        }
    }
    for (re, rep) in patterns() {
        if re.is_match(&out) {
            n += re.find_iter(&out).count();
            out = re.replace_all(&out, rep.as_str()).into_owned();
        }
    }
    (out, n)
}

/// Mask the value side of every assignment in a credential-store file (`.env` and friends). This is
/// decided by filename, never by content: content is exactly what the key=value rule gets wrong.
pub fn mask_env_values(text: &str) -> (String, usize) {
    static P: OnceLock<Regex> = OnceLock::new();
    let re = P.get_or_init(|| {
        // `KEY=value`, `export KEY=value`, and the `   12	KEY=value` shape Read returns. A YAML or
        // JSON store writes `key: value` and often quotes both sides, so the separator and the value
        // shape have to cover those too, or a name on the list protects nothing.
        // Only keys that name a credential: a credential store also holds ports and hostnames,
        // and redacting those makes the file uneditable without protecting anything.
        Regex::new(r#"(?im)^(\s*(?:\d+\t)?\s*(?:[{,]\s*)?(?:export\s+)?["']?[A-Za-z0-9_.\-]*(?:api[_\-]?key|secret|token|passw(?:or)?d|passwd|credential|private[_\-]?key|access[_\-]?key|auth)[A-Za-z0-9_.\-]*["']?\s*[:=]\s*)(?:"[^"\r\n]{4,}"|'[^'\r\n]{4,}'|[^\s"',;&]{4,})"#).expect("env mask pattern")
    });
    let n = re.find_iter(text).count();
    (re.replace_all(text, "${1}[REDACTED]").into_owned(), n)
}

/// Mask the value side of a credential assignment anywhere in one line, for a tool that returns
/// lines from many files and has to decide per line. `mask_env_values` is anchored at the start of
/// a line because Read returns a whole file; a search hit carries a `path:line:` prefix in front of
/// the same assignment, so this one is not anchored. Only ever for lines that came from a file
/// `is_secret_file` names: applied to source, this is the rule that turned
/// `max_output_tokens: Option<usize>` into `max_output_tokens: [REDACTED]`.
pub fn mask_env_assignment(line: &str) -> (String, usize) {
    let (re, rep) = kv_pattern();
    let n = re.find_iter(line).count();
    (re.replace_all(line, rep.as_str()).into_owned(), n)
}

/// Files whose whole point is to hold credentials, decided by name alone.
pub fn is_secret_file(path: &str) -> bool {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let lower = name.to_ascii_lowercase();
    if lower == ".env" || lower.starts_with(".env.") || lower.ends_with(".env") {
        return true;
    }
    // Names, not shapes. `secrets.yaml` is a store; `config.yaml` with an api_key in it is a file
    // somebody has to edit, and the negative test beside this list is what keeps the two apart.
    matches!(
        lower.as_str(),
        ".npmrc" | ".netrc" | ".pypirc" | "id_rsa" | "id_ed25519" | "id_ecdsa" | "credentials" | ".htpasswd"
            | "secrets.yaml" | "secrets.yml" | "credentials.json" | "service-account.json"
    ) || lower.ends_with("_rsa")
        || lower.ends_with(".pem")
        || lower.ends_with(".key")
        || lower.ends_with(".p12")
        || lower.ends_with(".pfx")
        || path.contains("/.aws/credentials")
        || path.contains("/.docker/config.json")
        || path.contains("/.ssh/")
}

/// Mask secrets in `text`, keeping every rule including `key=value` (tool output that is not file
/// content). Char-boundary safe, Arabic/any UTF-8 untouched.
pub fn scrub(text: &str) -> String {
    scrub_counted(text).0
}

/// Scrub structured output with a chosen policy, counting what was masked.
pub fn scrub_value_with(v: &mut Value, f: &dyn Fn(&str) -> (String, usize)) -> usize {
    match v {
        Value::String(s) => {
            let (m, n) = f(s);
            *s = m;
            n
        }
        Value::Array(a) => a.iter_mut().map(|x| scrub_value_with(x, f)).sum(),
        Value::Object(m) => m.iter_mut().map(|(_, x)| scrub_value_with(x, f)).sum(),
        _ => 0,
    }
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

    /// Read must hand back the file's own text. `key=value` redaction by key name turned
    /// `max_output_tokens: Option<usize>` into `max_output_tokens: [REDACTED]`, and an Edit written
    /// against that text can never match the disk.
    #[test]
    fn read_returns_source_text_verbatim() {
        let d = tempfile::tempdir().unwrap();
        let body = "pub struct Limits {\n    pub max_output_tokens: Option<usize>,\n    pub token_count: usize,\n    pub secret: String,\n    pub api_key: Option<String>,\n}\n";
        std::fs::write(d.path().join("limits.rs"), body).unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = crate::Registry::with_builtin();
        let o = r.execute(&ctx, "Read", serde_json::json!({"file_path": d.path().join("limits.rs")}));
        assert!(!o.is_error, "{}", o.text);
        for want in ["max_output_tokens: Option<usize>", "token_count: usize", "secret: String", "api_key: Option<String>"] {
            assert!(o.text.contains(want), "missing {want:?} in:\n{}", o.text);
        }
        assert!(!o.text.contains(MASK), "source text was redacted:\n{}", o.text);
        assert!(!o.text.contains("[scrub:"), "nothing was redacted, so there is nothing to report:\n{}", o.text);
    }

    /// A credential store is the case the `key=value` rule exists for, and it is decided by
    /// filename - so switching Read to the file-content policy must not lose it.
    #[test]
    fn read_masks_a_dotenv_by_filename() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join(".env"), "API_KEY=plainvalue12345\nDB_PASSWORD=hunter2hunter2\nPLAIN_NAME=ahmed\n").unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = crate::Registry::with_builtin();
        let o = r.execute(&ctx, "Read", serde_json::json!({"file_path": d.path().join(".env")}));
        assert!(!o.is_error, "{}", o.text);
        assert!(!o.text.contains("plainvalue12345") && !o.text.contains("hunter2hunter2"), "{}", o.text);
        assert!(o.text.contains("API_KEY") && o.text.contains("DB_PASSWORD"), "keys should stay:\n{}", o.text);
        assert!(o.text.contains("[scrub: 2 value(s) redacted]"), "the model must be told:\n{}", o.text);
    }

    /// Grep returns lines from files it chose itself, and it is the one place that knows which file
    /// each line came from. Read's `.env` masking is decided by the Read tool's target path, so it
    /// never covered this: a search whose hits are lines of a credential store handed the values
    /// straight to the model, because the file-content policy has no `key=value` rule.
    /// Both halves are asserted: the value gone, and the key name still there. A fix that masked the
    /// whole line would pass the first assertion and destroy the hit the model asked for.
    #[test]
    fn grep_of_a_dotenv_masks_the_value_and_keeps_the_key() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join(".env"), "DB_PASSWORD=hunter2hunter2\nPLAIN_NAME=ahmed\n").unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = crate::Registry::with_builtin();
        let o = r.execute(&ctx, "Grep", serde_json::json!({
            "pattern": "PASSWORD", "path": d.path().join(".env"), "output_mode": "content"
        }));
        assert!(!o.is_error, "{}", o.text);
        assert!(!o.text.contains("hunter2hunter2"), "a credential value reached the model: {}", o.text);
        assert!(o.text.contains("DB_PASSWORD"), "the key name must survive or the hit is useless: {}", o.text);
        assert!(o.text.contains("[scrub: 1 value(s) redacted]"), "the model must be told: {}", o.text);
    }

    /// The other half of the same rule: a source file whose lines merely name a credential is not a
    /// credential store, so a search over it returns the line exactly as it is on disk. Without this,
    /// the Grep fix above could pass while redacting every file whose code mentions a token.
    #[test]
    fn grep_of_source_keeps_a_secret_shaped_line_verbatim() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("config.rs"), "pub struct Cfg {\n    pub api_key: Option<String>,\n}\n").unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = crate::Registry::with_builtin();
        let o = r.execute(&ctx, "Grep", serde_json::json!({
            "pattern": "api_key", "path": d.path().join("config.rs"), "output_mode": "content"
        }));
        assert!(!o.is_error, "{}", o.text);
        assert!(o.text.contains("pub api_key: Option<String>"), "source was rewritten: {}", o.text);
        assert!(!o.text.contains("[scrub:"), "nothing was redacted, so nothing should be reported: {}", o.text);
    }

    /// The list is the whole protection for every tool that does not know which file a line came
    /// from, so each name is asserted here and the negatives are asserted beside them.
    #[test]
    fn the_credential_file_list_names_every_store() {
        for p in [
            "/x/.env", "/x/prod.env", "/x/.npmrc", "/x/.netrc", "/x/.pypirc", "/x/id_rsa", "/x/id_ed25519",
            "/x/tls.pem", "/x/tls.key", "/x/secrets.yaml", "/x/secrets.yml", "/x/credentials.json",
            "/x/service-account.json", "/x/cert.p12", "/x/cert.pfx", "/x/config/.docker/config.json",
            "/x/.aws/credentials",
        ] {
            assert!(is_secret_file(p), "{p} must be masked by name");
        }
        for p in ["/x/config.yaml", "/x/config.json", "/x/package.json", "/x/notes.txt", "/x/main.rs"] {
            assert!(!is_secret_file(p), "{p} is a config file, not a store, and must stay editable");
        }
    }

    /// A store is masked whatever its shape: YAML and JSON write `key: value`, not `key=value`, so
    /// the masker has to read both separators or the new names would protect nothing. The port on
    /// the same file stays: masking everything makes the file uneditable and protects nothing.
    #[test]
    fn a_credential_store_is_masked_whatever_its_shape() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("config/.docker")).unwrap();
        std::fs::write(d.path().join("secrets.yaml"), "api_key: plainvalue12345\nport: 8080\n").unwrap();
        std::fs::write(d.path().join("secrets.yml"), "db_password: hunter2hunter2\n").unwrap();
        std::fs::write(d.path().join("credentials.json"), "{\"client_secret\": \"plainvalue12345\"}\n").unwrap();
        std::fs::write(d.path().join("service-account.json"), "{\"private_key\": \"plainvalue12345\"}\n").unwrap();
        std::fs::write(d.path().join("config/.docker/config.json"), "{\"auth\": \"plainvalue12345\"}\n").unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = crate::Registry::with_builtin();
        for (file, value) in [
            ("secrets.yaml", "plainvalue12345"),
            ("secrets.yml", "hunter2hunter2"),
            ("credentials.json", "plainvalue12345"),
            ("service-account.json", "plainvalue12345"),
            ("config/.docker/config.json", "plainvalue12345"),
        ] {
            let o = r.execute(&ctx, "Read", serde_json::json!({"file_path": d.path().join(file)}));
            assert!(!o.is_error, "{file}: {}", o.text);
            assert!(!o.text.contains(value), "{file}: a credential value reached the model: {}", o.text);
            assert!(o.text.contains("[scrub:"), "{file}: the model must be told: {}", o.text);
            if file == "secrets.yaml" {
                assert!(o.text.contains("8080"), "a port is not a credential and must survive: {}", o.text);
            }
        }
    }

    /// The other direction, and the reason the list is names rather than patterns: a config file that
    /// merely mentions a credential stays editable. A list that grows without this test eventually
    /// masks the file somebody needs to edit, and then the masking gets reverted entirely.
    #[test]
    fn a_config_file_not_named_for_credentials_stays_verbatim() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("config.yaml"), "api_key: plainvalue12345\n").unwrap();
        std::fs::write(d.path().join("config.json"), "{\"api_key\": \"plainvalue12345\"}\n").unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = crate::Registry::with_builtin();
        for file in ["config.yaml", "config.json"] {
            let o = r.execute(&ctx, "Read", serde_json::json!({"file_path": d.path().join(file)}));
            assert!(!o.is_error, "{file}: {}", o.text);
            assert!(o.text.contains("plainvalue12345"), "{file}: a config file was rewritten: {}", o.text);
            assert!(!o.text.contains("[scrub:"), "{file}: nothing was redacted, so nothing is reported: {}", o.text);
        }
    }

    /// Whatever is redacted anywhere, the model is told how many values went missing.
    #[test]
    fn redaction_is_reported_in_the_output() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("cfg.rs"), "let k = \"sk-abcdefghijklmnopqrstuvwx\";\n").unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = crate::Registry::with_builtin();
        let o = r.execute(&ctx, "Read", serde_json::json!({"file_path": d.path().join("cfg.rs")}));
        assert!(!o.is_error, "{}", o.text);
        assert!(!o.text.contains("sk-abcdefghijklmnopqrstuvwx"), "{}", o.text);
        assert!(o.text.contains("[scrub: 1 value(s) redacted]"), "{}", o.text);
    }

    /// A failing command can print the key it was given; the error is scrubbed and the model is told.
    #[test]
    fn error_output_is_scrubbed_and_reported() {
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = crate::Registry::with_builtin();
        let o = r.execute(&ctx, "Bash", serde_json::json!({"command":"echo sk-abcdefghijklmnopqrstuvwx >&2; exit 3"}));
        assert!(o.is_error, "{}", o.text);
        assert!(!o.text.contains("sk-abcdefghijklmnopqrstuvwx"), "{}", o.text);
        assert!(o.text.contains("[scrub: 1 value(s) redacted]"), "{}", o.text);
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
