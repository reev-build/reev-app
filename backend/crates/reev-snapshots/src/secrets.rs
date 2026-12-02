//! Secret-pattern scan for diffs and text. Findings are redacted: the secret itself is never returned.
use regex::Regex;
use std::sync::OnceLock;

/// A place where a secret pattern matched. The secret itself is never included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretFinding {
    /// Name of the matched pattern.
    pub kind: &'static str,
    /// 1-based line within the scanned text; for diffs, the line number in the diff text.
    pub line: usize,
    /// File from the diff header, when scanning a diff.
    pub file: Option<String>,
    /// e.g. "AKIA…(20 chars)"
    pub redacted: String,
}

struct Pat {
    kind: &'static str,
    re: Regex,
    /// require some randomness so placeholders like "your_api_key_here" do not trip
    entropy: bool,
}

fn pats() -> &'static Vec<Pat> {
    static P: OnceLock<Vec<Pat>> = OnceLock::new();
    P.get_or_init(|| {
        let mk = |kind, re: &str, entropy| Pat { kind, re: Regex::new(re).unwrap(), entropy };
        vec![
            mk("aws-access-key", r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b", false),
            mk("github-token", r"\b(?:gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{50,})\b", false),
            mk("anthropic-key", r"\bsk-ant-[A-Za-z0-9_\-]{20,}", false),
            mk("openai-key", r"\bsk-(?:proj-)?[A-Za-z0-9_\-]{32,}", true),
            mk("google-api-key", r"\bAIza[0-9A-Za-z_\-]{35}\b", false),
            mk("slack-token", r"\bxox[baprs]-[0-9A-Za-z\-]{10,}", false),
            mk("stripe-key", r"\b[rs]k_live_[0-9A-Za-z]{16,}", false),
            mk("private-key", r"-----BEGIN (?:RSA |EC |DSA |OPENSSH |PGP )?PRIVATE KEY(?: BLOCK)?-----", false),
            mk("jwt", r"\beyJ[A-Za-z0-9_\-]{10,}\.eyJ[A-Za-z0-9_\-]{10,}\.[A-Za-z0-9_\-]{10,}", false),
            mk("generic-secret-assignment", r#"(?i)\b(?:api[_\-]?key|secret|token|passwd|password|auth)[A-Za-z0-9_\-]*\s*[:=]\s*["']([A-Za-z0-9/+_\-=.]{16,})["']"#, true),
        ]
    })
}

fn shannon(s: &str) -> f64 {
    let mut counts = std::collections::HashMap::new();
    for c in s.chars() {
        *counts.entry(c).or_insert(0usize) += 1;
    }
    let n = s.chars().count() as f64;
    counts.values().map(|&c| { let p = c as f64 / n; -p * p.log2() }).sum()
}

fn redact(s: &str) -> String {
    let head: String = s.chars().take(4).collect();
    format!("{head}…({} chars)", s.chars().count())
}

fn scan_line(line: &str, n: usize, file: &Option<String>, out: &mut Vec<SecretFinding>) {
    for p in pats() {
        for caps in p.re.captures_iter(line) {
            let m = caps.get(1).unwrap_or_else(|| caps.get(0).unwrap());
            if p.entropy {
                let low = m.as_str().to_ascii_lowercase();
                if shannon(m.as_str()) < 3.0 || ["your", "example", "placeholder", "changeme", "xxxx", "here", "dummy", "sample"].iter().any(|w| low.contains(w)) {
                    continue;
                }
            }
            out.push(SecretFinding { kind: p.kind, line: n, file: file.clone(), redacted: redact(m.as_str()) });
            break; // one finding per pattern per line is enough
        }
    }
    // a line matched by a specific pattern should not also report as generic
    if out.len() >= 2 {
        let last = out.len() - 1;
        if out[last].kind == "generic-secret-assignment" && out[last - 1].line == n && out[last - 1].kind != "generic-secret-assignment" {
            out.pop();
        }
    }
}

/// Scan plain text (every line).
pub fn scan_text(text: &str) -> Vec<SecretFinding> {
    let mut out = vec![];
    for (i, l) in text.lines().enumerate() {
        scan_line(l, i + 1, &None, &mut out);
    }
    out
}

/// Scan only the ADDED lines of a unified diff (`+` lines, not `+++` headers). Removed and context lines are
/// ignored: a secret being deleted is not a leak by this commit.
pub fn scan_diff(diff: &str) -> Vec<SecretFinding> {
    let mut out = vec![];
    let mut file: Option<String> = None;
    for (i, l) in diff.lines().enumerate() {
        if let Some(f) = l.strip_prefix("+++ ") {
            file = Some(f.strip_prefix("b/").unwrap_or(f).to_string());
        } else if let Some(added) = l.strip_prefix('+') {
            scan_line(added, i + 1, &file, &mut out);
        }
    }
    out
}
