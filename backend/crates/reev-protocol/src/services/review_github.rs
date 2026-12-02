//! Review channel: GitHub token + pull requests + CI status, plus the
//! commit-message-generator host hook (contract: docs/COMMIT_MESSAGE_GEN_HOOK.md).
//!
//! Credentials come only from the vault-backed `SecretResolver` (services
//! lane owns the implementation); a REEV_DEV_GITHUB_TOKEN env fallback
//! exists solely behind the non-default `debug-secrets` cargo feature.
//! Egress is restricted to api.github.com. The token is never logged and
//! never returned over the wire.

use super::git::resolve_repository;
use super::gitutil::{ensure_ok, run_git, GIT_COMMAND_TIMEOUT, GIT_DIFF_BYTES};
use super::{svc_err, SvcResult};
use serde_json::{json, Value};
use std::sync::{Arc, OnceLock, RwLock};

/// Vault-backed secret lookup (services lane owns the implementation):
/// `get("github") -> Ok(Some(token)) | Ok(None) | Err(unavailable)`.
pub trait SecretResolver: Send + Sync {
    fn get(&self, key: &str) -> Result<Option<String>, String>;
}

static SECRET_RESOLVER: OnceLock<RwLock<Option<Arc<dyn SecretResolver>>>> = OnceLock::new();

/// Register the vault-backed resolver at hub startup (services lane).
pub fn set_secret_resolver(r: Arc<dyn SecretResolver>) {
    if let Ok(mut g) = SECRET_RESOLVER.get_or_init(|| RwLock::new(None)).write() {
        *g = Some(r);
    }
}

fn github_token() -> Result<Option<String>, String> {
    if let Some(lock) = SECRET_RESOLVER.get() {
        if let Ok(g) = lock.read() {
            if let Some(r) = g.as_ref() {
                return r.get("github");
            }
        }
    }
    // Dev-only fallback, compiled in only behind the debug-secrets feature.
    #[cfg(feature = "debug-secrets")]
    {
        if let Ok(t) = std::env::var("REEV_DEV_GITHUB_TOKEN") {
            if !t.trim().is_empty() {
                return Ok(Some(t));
            }
        }
    }
    Ok(None)
}

/// Host hook: engine/models lane plugs an LLM that turns a scrubbed,
/// size-capped diff summary into a commit message.
type CommitMessageGen = Arc<dyn Fn(&str) -> Result<String, String> + Send + Sync>;
static COMMIT_MESSAGE_GEN: OnceLock<RwLock<Option<CommitMessageGen>>> = OnceLock::new();

pub fn set_commit_message_gen(f: CommitMessageGen) {
    if let Ok(mut g) = COMMIT_MESSAGE_GEN.get_or_init(|| RwLock::new(None)).write() {
        *g = Some(f);
    }
}

/// Invoke the hook. Err("no hook") when unset is the normal fallback path.
pub(crate) fn generate_with_hook(summary: &str) -> Result<String, String> {
    let guard = COMMIT_MESSAGE_GEN.get().and_then(|l| l.read().ok());
    let Some(f) = guard.as_ref().and_then(|g| g.as_ref()) else {
        return Err("no hook".into());
    };
    f(summary)
}

/// Parse `git remote get-url origin` into (owner, repo). Supports
/// https://github.com/o/r(.git), http://..., git@github.com:o/r(.git),
/// ssh://git@github.com/o/r(.git).
pub(crate) fn parse_github_remote(url: &str) -> Option<(String, String)> {
    let u = url.trim();
    let path = if let Some(p) = u.strip_prefix("git@github.com:") {
        p.to_string()
    } else {
        let no_scheme = u
            .strip_prefix("https://")
            .or_else(|| u.strip_prefix("http://"))
            .or_else(|| u.strip_prefix("ssh://"))?;
        no_scheme
            .strip_prefix("github.com/")
            .or_else(|| no_scheme.strip_prefix("git@github.com/"))?
            .to_string()
    };
    let path = path.trim_end_matches('/').trim_end_matches(".git");
    let (owner, repo) = path.split_once('/')?;
    if owner.is_empty() || repo.is_empty() || repo.contains('/') {
        return None;
    }
    Some((owner.to_string(), repo.to_string()))
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .user_agent("zcode-hub")
        .timeout(std::time::Duration::from_millis(15000))
        .build()
}

fn origin_owner_repo(workspace: &str) -> Result<(String, String, super::git::Resolution), (String, String)> {
    let res = resolve_repository(workspace).map_err(|e| svc_err("fault.review.failed", &e))?;
    if !res.is_git_available || !res.is_repository {
        return Err(svc_err("fault.review.unavailable", "needs a git repository"));
    }
    let out = run_git(
        &res.repo_root,
        &["remote", "get-url", "origin"],
        &[],
        GIT_COMMAND_TIMEOUT,
        GIT_DIFF_BYTES,
    )
    .map_err(|e| svc_err("fault.review.failed", &e))?;
    ensure_ok("git remote get-url origin", &out, &[0])
        .map_err(|e| svc_err("fault.review.failed", &e))?;
    let (owner, repo) = parse_github_remote(&out.stdout)
        .ok_or_else(|| svc_err("fault.review.unavailable", "origin remote is not a GitHub URL"))?;
    Ok((owner, repo, res))
}

fn require_token() -> Result<String, (String, String)> {
    github_token()
        .map_err(|e| svc_err("fault.review.unavailable", &format!("vault: {e}")))?
        .ok_or_else(|| svc_err("fault.review.unavailable", "no GitHub token in vault (key 'github')"))
}

fn github_error(status: u16, body: &str) -> (String, String) {
    let msg = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v.get("message").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_else(|| format!("github status {status}"));
    svc_err("fault.review.failed", &msg)
}

/// hasGithubToken {} -> {available}
pub(crate) fn has_github_token(_p: &Value) -> SvcResult {
    Ok(match github_token() {
        Ok(Some(_)) => json!({"available": true}),
        _ => json!({"available": false}),
    })
}

/// createPullRequest {workspacePath, title, body?, base?, head} -> {number, url, ref}
pub(crate) fn create_pull_request(p: &Value) -> SvcResult {
    let o = p
        .as_object()
        .ok_or_else(|| svc_err("proto.invalidPayload", "params"))?;
    let ws = o
        .get("workspacePath")
        .and_then(Value::as_str)
        .ok_or_else(|| svc_err("proto.invalidPayload", "workspacePath"))?;
    let title = o.get("title").and_then(Value::as_str).unwrap_or("").trim();
    if title.is_empty() {
        return Err(svc_err("proto.invalidPayload", "title"));
    }
    let head = o.get("head").and_then(Value::as_str).unwrap_or("").trim();
    if head.is_empty() {
        return Err(svc_err("proto.invalidPayload", "head"));
    }
    let (owner, repo, _res) = origin_owner_repo(ws)?;
    let token = require_token()?;
    let body = json!({
        "title": title,
        "body": o.get("body").and_then(Value::as_str).unwrap_or(""),
        "base": o.get("base").and_then(Value::as_str).unwrap_or("main"),
        "head": head,
    });
    let resp = match agent()
        .post(&format!("https://api.github.com/repos/{owner}/{repo}/pulls"))
        .set("Authorization", &format!("Bearer {token}"))
        .set("Accept", "application/vnd.github+json")
        .send_string(&body.to_string())
    {
        Ok(r) => r,
        Err(ureq::Error::Status(_, r)) => r,
        Err(ureq::Error::Transport(t)) => {
            return Err(svc_err("fault.review.unavailable", &format!("github unreachable: {t}")))
        }
    };
    let status = resp.status();
    let text = resp
        .into_string()
        .map_err(|e| svc_err("fault.review.failed", &e.to_string()))?;
    if !(200..300).contains(&status) {
        return Err(github_error(status, &text));
    }
    let v: Value =
        serde_json::from_str(&text).map_err(|e| svc_err("fault.review.failed", &e.to_string()))?;
    let number = v.get("number").and_then(Value::as_i64).unwrap_or(0);
    let url = v.get("html_url").and_then(Value::as_str).unwrap_or("");
    // ref: sha the UI's CI chip polls; falls back to the head branch name.
    let ref_ = v
        .pointer("/head/sha")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| head.to_string());
    Ok(json!({"number": number, "url": url, "ref": ref_}))
}

/// Map check runs to the Dart-facing state: none | pending | passing | failing.
/// Returns (state, failing check name, check url, failed log tail).
pub(crate) fn map_ci_status(runs: &[Value]) -> (String, Option<String>, Option<String>, Option<String>) {
    if runs.is_empty() {
        return ("none".into(), None, None, None);
    }
    let mut pending = false;
    for r in runs {
        match r.get("status").and_then(Value::as_str).unwrap_or("") {
            "completed" => {
                let conclusion = r.get("conclusion").and_then(Value::as_str).unwrap_or("");
                if matches!(conclusion, "failure" | "cancelled" | "timed_out" | "action_required") {
                    let name = r.get("name").and_then(Value::as_str).map(str::to_string);
                    let url = r.get("html_url").and_then(Value::as_str).map(str::to_string);
                    let tail = r.get("output").and_then(|o| {
                        let summary = o.get("summary").and_then(Value::as_str).unwrap_or("");
                        let text = o.get("text").and_then(Value::as_str).unwrap_or("");
                        let joined = format!("{summary}\n{text}");
                        let joined = joined.trim();
                        if joined.is_empty() {
                            None
                        } else {
                            let chars: Vec<char> = joined.chars().collect();
                            let start = chars.len().saturating_sub(4000);
                            Some(chars[start..].iter().collect::<String>())
                        }
                    });
                    return ("failing".into(), name, url, tail);
                }
            }
            _ => pending = true,
        }
    }
    ((if pending { "pending" } else { "passing" }).into(), None, None, None)
}

/// ciStatus {workspacePath, ref, etag?} -> {state, checkName?, url?, failedLogTail?, etag?, notModified?}
pub(crate) fn ci_status(p: &Value) -> SvcResult {
    let o = p
        .as_object()
        .ok_or_else(|| svc_err("proto.invalidPayload", "params"))?;
    let ws = o
        .get("workspacePath")
        .and_then(Value::as_str)
        .ok_or_else(|| svc_err("proto.invalidPayload", "workspacePath"))?;
    let ref_ = o.get("ref").and_then(Value::as_str).unwrap_or("").trim();
    if ref_.is_empty() {
        return Err(svc_err("proto.invalidPayload", "ref"));
    }
    let (owner, repo, _res) = origin_owner_repo(ws)?;
    let token = require_token()?;
    let mut req = agent()
        .get(&format!(
            "https://api.github.com/repos/{owner}/{repo}/commits/{ref_}/check-runs"
        ))
        .set("Authorization", &format!("Bearer {token}"))
        .set("Accept", "application/vnd.github+json");
    if let Some(etag) = o.get("etag").and_then(Value::as_str) {
        if !etag.is_empty() {
            req = req.set("If-None-Match", etag);
        }
    }
    let resp = match req.call() {
        Ok(r) => r,
        Err(ureq::Error::Status(_, r)) => r,
        Err(ureq::Error::Transport(t)) => {
            return Err(svc_err("fault.review.unavailable", &format!("github unreachable: {t}")))
        }
    };
    let status = resp.status();
    let etag = resp.header("ETag").map(str::to_string);
    if status == 304 {
        return Ok(json!({"state": "none", "notModified": true, "etag": etag}));
    }
    if status == 401 || status == 403 {
        return Err(svc_err(
            "fault.review.unavailable",
            &format!("github auth/rate-limit ({status})"),
        ));
    }
    if status == 422 {
        // Unknown ref/sha: no checks exist for it.
        return Ok(json!({"state": "none", "etag": etag}));
    }
    let text = resp
        .into_string()
        .map_err(|e| svc_err("fault.review.failed", &e.to_string()))?;
    if !(200..300).contains(&status) {
        return Err(github_error(status, &text));
    }
    let v: Value =
        serde_json::from_str(&text).map_err(|e| svc_err("fault.review.failed", &e.to_string()))?;
    let runs = v
        .get("check_runs")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let (state, check, url, tail) = map_ci_status(&runs);
    let mut out = json!({"state": state});
    if let Some(c) = check {
        out["checkName"] = json!(c);
    }
    if let Some(u) = url {
        out["url"] = json!(u);
    }
    if let Some(t) = tail {
        out["failedLogTail"] = json!(t);
    }
    if let Some(e) = etag {
        out["etag"] = json!(e);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_remote_forms() {
        assert_eq!(
            parse_github_remote("git@github.com:o/r.git"),
            Some(("o".into(), "r".into()))
        );
        assert_eq!(
            parse_github_remote("https://github.com/o/r"),
            Some(("o".into(), "r".into()))
        );
        assert_eq!(
            parse_github_remote("https://github.com/o/r.git"),
            Some(("o".into(), "r".into()))
        );
        assert_eq!(
            parse_github_remote("ssh://git@github.com/o/r.git"),
            Some(("o".into(), "r".into()))
        );
        assert_eq!(parse_github_remote("https://gitlab.com/o/r"), None);
        assert_eq!(parse_github_remote("https://github.com/a/b/c"), None);
    }

    #[test]
    fn maps_ci_states() {
        assert_eq!(map_ci_status(&[]).0, "none");
        assert_eq!(map_ci_status(&[json!({"status": "in_progress"})]).0, "pending");
        assert_eq!(
            map_ci_status(&[json!({"status": "completed", "conclusion": "success"})]).0,
            "passing"
        );
        let (s, name, _, tail) = map_ci_status(&[json!({
            "status": "completed", "conclusion": "failure", "name": "build", "html_url": "u",
            "output": {"summary": "boom", "text": "detail"}})]);
        assert_eq!(s, "failing");
        assert_eq!(name.as_deref(), Some("build"));
        assert!(tail.unwrap().contains("boom"));
        // neutral/skipped conclusions don't fail
        assert_eq!(
            map_ci_status(&[json!({"status": "completed", "conclusion": "skipped"})]).0,
            "passing"
        );
    }

    struct Fake;
    impl SecretResolver for Fake {
        fn get(&self, key: &str) -> Result<Option<String>, String> {
            Ok(if key == "github" { Some("tok".into()) } else { None })
        }
    }

    #[test]
    fn resolver_fake_makes_token_available() {
        set_secret_resolver(Arc::new(Fake));
        assert_eq!(has_github_token(&json!({})).unwrap(), json!({"available": true}));
    }

    #[test]
    fn no_hook_is_a_normal_miss() {
        assert!(generate_with_hook("x").is_err());
    }
}
