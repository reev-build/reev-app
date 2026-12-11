//! The tool-result store: what a tool produced, kept on disk, and the line that tells the model how
//! to read the rest.
//!
//! Placement is the whole design. `serialize` runs just after the scrub and before the trim, on the
//! scrubbed text, so an artifact can never contain a secret and the count it reports is what the
//! tool produced rather than what survived a trim. For an artifact tool the trim and the result
//! budget are off the path deliberately: one cut, one vocabulary, one place the model can read the
//! rest from.
//!
//! A refusal is never stored and never truncated. That rule needs a site rather than a flag:
//! `is_error` is set by a non-zero exit, so a failing test run with a megabyte of output carries it,
//! and keying on the flag would send that megabyte inline - the blowup this exists to prevent. The
//! refusal paths return before this module is reached, and a failed command is ordinary output.

use crate::result_budget::Budget;
use crate::ToolCtx;
use serde_json::json;
use std::path::{Path, PathBuf};

/// One artifact may not exceed the capture ceiling Bash already uses, so the tree holds one number
/// rather than two.
pub const ARTIFACT_MAX_BYTES: usize = crate::bash::MAX_CAPTURE_BYTES;

/// Per session: 64 MiB, which is sixty worst-case artifacts, and 256 of them.
pub const SESSION_MAX_BYTES: u64 = 64 * 1024 * 1024;
pub const SESSION_MAX_ARTIFACTS: usize = 256;

/// The preview the model reads instead of the body, with the line charged inside it.
pub const PREVIEW_BYTES: usize = 16 * 1024;

/// The tools that keep their whole output on disk in v1. Glob is out: its head is usually wanted
/// whole, and a store it does not need is a file nobody reads.
pub const ARTIFACT_TOOLS: &[&str] = &["Bash", "Grep", "WebFetch", "Agent", "Task", "TaskOutput", "GetWorkflowRun", "js"];

pub fn is_artifact_tool(name: &str) -> bool {
    ARTIFACT_TOOLS.contains(&name)
}

/// What a tool has, beyond the text: whether the text it handed over is the whole of what the
/// command produced. Bash captures, so its own output is already a head and a tail with the middle
/// named and gone; claiming completeness for it would be false.
fn has_capture(name: &str) -> bool {
    name == "Bash"
}

pub struct Envelope {
    /// The preview plus the line, ready to replace the tool's text.
    pub text: String,
    pub path: Option<PathBuf>,
    pub kept: usize,
    pub produced: usize,
    /// True only when the stored bytes are the whole of what the tool produced.
    pub complete: bool,
    /// Why no artifact was written, when one was not. The line says the same thing to the model.
    pub refused: Option<&'static str>,
}

fn store_root(ctx: &ToolCtx) -> Option<PathBuf> {
    ctx.perms.roots.first().map(|r| r.join(".reev").join("tool-results"))
}

fn session_dir(ctx: &ToolCtx) -> Option<PathBuf> {
    let id = crate::messaging::call_info(ctx).session_id;
    let id: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    let id = if id.is_empty() { "session".to_string() } else { id };
    store_root(ctx).map(|r| r.join(id))
}

/// (bytes, artifacts) already in a session directory. A missing directory is an empty one.
pub fn usage(dir: &Path) -> (u64, usize) {
    let mut bytes = 0u64;
    let mut count = 0usize;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            if let Ok(m) = e.metadata() {
                if m.is_file() {
                    bytes += m.len();
                    count += 1;
                }
            }
        }
    }
    (bytes, count)
}

/// A session's artifacts go when the session does.
pub fn sweep_session(ctx: &ToolCtx) {
    if let Some(d) = session_dir(ctx) {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// Artifacts of sessions that are no longer this one go at the next session's start. Only the
/// session that is starting is spared; everything else under the root is an orphan by construction,
/// because a session sweeps its own directory when it ends.
pub fn sweep_orphans(ctx: &ToolCtx) {
    let (Some(root), Some(mine)) = (store_root(ctx), session_dir(ctx)) else { return };
    if let Ok(rd) = std::fs::read_dir(&root) {
        for e in rd.flatten() {
            if e.path() != mine {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
}

fn char_boundary(s: &str, mut n: usize) -> usize {
    if n >= s.len() {
        return s.len();
    }
    while n > 0 && !s.is_char_boundary(n) {
        n -= 1;
    }
    n
}

/// The envelope for `text`, or None when the tool is not an artifact tool.
///
/// `text` is the scrubbed tool output. `max_model_bytes` is the tool's contract budget: the preview
/// is `min(PREVIEW_BYTES, max_model_bytes)`, so the envelope can never increase the bytes a tool
/// already delivers.
pub fn serialize(ctx: &ToolCtx, tool: &str, text: &str, max_model_bytes: usize) -> Option<Envelope> {
    if !is_artifact_tool(tool) {
        return None;
    }
    let produced = text.len();
    let preview_cap = PREVIEW_BYTES.min(max_model_bytes.max(1));
    // Under the preview there is nothing to store and nothing to cut: the whole result travels.
    if produced <= preview_cap {
        return Some(Envelope { text: text.to_string(), path: None, kept: produced, produced, complete: true, refused: None });
    }

    let capture = has_capture(tool);
    let complete = !capture;

    // Decide the write before composing the line, because the line has to say which happened.
    let (path, refused) = match write_artifact(ctx, tool, text, produced) {
        Ok(p) => (Some(p), None),
        Err(why) => (None, Some(why)),
    };

    let line = line_for(tool, produced, preview_cap, path.as_deref(), ctx, refused, capture, complete);
    let room = preview_cap.saturating_sub(line.len() + 2);
    let head = &text[..char_boundary(text, room)];
    let kept = head.len();
    let mut out = String::with_capacity(preview_cap + 1);
    out.push_str(head);
    if !head.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&line);
    Some(Envelope { text: out, path, kept, produced, complete, refused })
}

fn write_artifact(ctx: &ToolCtx, tool: &str, text: &str, produced: usize) -> Result<PathBuf, &'static str> {
    if produced > ARTIFACT_MAX_BYTES {
        return Err("too large to store");
    }
    let Some(dir) = session_dir(ctx) else { return Err("no session root") };
    let (bytes, count) = usage(&dir);
    if bytes + produced as u64 > SESSION_MAX_BYTES || count >= SESSION_MAX_ARTIFACTS {
        // No eviction, deliberately: deleting a path the model already holds turns a working
        // pointer into a dangling one, and it cannot tell the difference.
        return Err("store full");
    }
    std::fs::create_dir_all(&dir).map_err(|_| "store unavailable")?;
    let seq = count + 1;
    let name = format!("{}-{seq:04}.txt", tool.to_ascii_lowercase());
    let path = dir.join(name);
    std::fs::write(&path, text).map_err(|_| "store unavailable")?;
    Ok(path)
}

fn display_path(ctx: &ToolCtx, path: &Path) -> String {
    if let Some(root) = ctx.perms.roots.first() {
        if let Ok(rel) = path.strip_prefix(root) {
            return rel.display().to_string();
        }
    }
    path.display().to_string()
}

/// Count of lines in the head, so the offset handed to Read is a line number and not a byte count:
/// the budget is counted in bytes, a Read offset is counted in lines, and mixing them sends the
/// model to line 20,001 of a file that may hold four hundred.
fn lines_in(s: &str) -> usize {
    s.lines().count()
}

fn line_for(
    tool: &str,
    produced: usize,
    preview_cap: usize,
    path: Option<&Path>,
    ctx: &ToolCtx,
    refused: Option<&'static str>,
    capture: bool,
    complete: bool,
) -> String {
    match path {
        Some(p) => {
            let shown = display_path(ctx, p);
            if capture {
                format!(
                    "[showed the first {} of {} bytes; the store holds what the command's capture kept - the first 65536 and the last 1048576 - and the middle is not stored. Read from {} with Read {{\"file_path\":\"{shown}\"}}.]",
                    preview_cap, produced, shown
                )
            } else if complete {
                format!(
                    "[showed the first {} of {} bytes. The whole output is stored at {}. Read the rest with Read {{\"file_path\":\"{shown}\"}}.]",
                    preview_cap, produced, shown
                )
            } else {
                format!(
                    "[showed the first {} of {} bytes. The rest is stored at {}. Read it with Read {{\"file_path\":\"{shown}\"}}.]",
                    preview_cap, produced, shown
                )
            }
        }
        None => {
            let why = refused.unwrap_or("no store");
            format!(
                "[showed the first {} of {} bytes; nothing was stored ({}), so the remaining {} bytes are gone. Re-run narrower: pipe through head/tail, or search for the line you need.]",
                preview_cap,
                produced,
                why,
                produced.saturating_sub(preview_cap)
            )
        }
    }
}

/// What the model is told about an artifact, on the meta it also reads.
pub fn meta_for(env: &Envelope) -> serde_json::Value {
    let mut m = json!({
        "artifactBytes": env.produced,
        "artifactComplete": env.complete,
    });
    if let Some(p) = &env.path {
        m["artifactPath"] = json!(p.display().to_string());
    }
    if let Some(why) = env.refused {
        m["artifactRefused"] = json!(why);
    }
    m
}

/// True when the tool's contract says its result is an artifact - the set that keeps its output on
/// disk in the reference.
pub fn contract_is_artifact(tool: &str) -> bool {
    Budget::for_tool(tool).strategy == "artifact"
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::Value;

    struct Fixed {
        name: &'static str,
        text: String,
    }

    impl crate::Tool for Fixed {
        fn name(&self) -> &str {
            self.name
        }
        fn description(&self) -> String {
            "stub".to_string()
        }
        fn input_schema(&self) -> Value {
            json!({"type":"object","properties":{"pattern":{"type":"string"}},"additionalProperties":false})
        }
        fn kind(&self) -> crate::ToolKind {
            crate::ToolKind::Read
        }
        fn call(&self, _ctx: &ToolCtx, _input: Value) -> crate::ToolResult {
            Ok(crate::ToolOutput::ok(self.text.clone()))
        }
        fn max_output_tokens(&self) -> Option<usize> {
            None
        }
    }

    /// The Grep case, end to end through the registry. A Grep result of about 24 KB sits between
    /// the trim's 26,400-character ceiling and the 20,000-byte budget, so it used to come back
    /// carrying the trim's "[... N lines omitted ...]" in the middle AND the resultBudget suffix at
    /// the end - two vocabularies, one result, on a tool used constantly. On the store path it is
    /// one line and one artifact.
    #[test]
    fn a_grep_result_that_used_to_be_cut_twice_is_stored_once() {
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        // Over the trim's entry threshold (8,000 tokens is about 28,800 English characters, and its
        // ceiling is 26,400 characters), so the old path cut it twice: the trim's marker in the
        // middle, the budget suffix at the end. A body between 20,000 and 26,400 bytes only meets
        // the budget, because the trim never starts - the window is wider than it looks.
        let body: String = (0..600)
            .map(|i| format!("crates/reev-agent-tools/src/bash.rs:{i}: a match line long enough to fill the budget {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(body.len() > 40_000, "the window this test is about: {}", body.len());
        let mut reg = crate::Registry::with_builtin();
        reg.register(std::sync::Arc::new(Fixed { name: "Grep", text: body.clone() }));
        let out = reg.execute(&ctx, "Grep", json!({"pattern": "match"}));
        assert!(!out.is_error, "{}", out.text);
        // The two vocabularies first: on the old path this is what the model got.
        assert!(!out.text.contains("omitted"), "the trim's marker is off this path: {}", &out.text[out.text.len().saturating_sub(300)..]);
        assert!(!out.text.contains("resultBudget"), "the budget suffix is off this path: {}", &out.text[out.text.len().saturating_sub(300)..]);
        assert!(out.text.len() <= PREVIEW_BYTES + 1, "preview: {}", out.text.len());
        let p = out.meta["artifactPath"].as_str().expect("artifactPath on the meta");
        assert_eq!(std::fs::read_to_string(p).unwrap(), body, "the artifact is the whole output");
    }

    /// The scrub position is the claim, so it needs an assertion: what is stored is the scrubbed
    /// text, and a key-shaped secret in a tool's output never reaches the file.
    #[test]
    fn a_secret_in_the_output_never_reaches_the_artifact() {
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let secret = "sk-live-abcdef0123456789";
        let body = format!("OPENAI_API_KEY={secret}\n{}", "x".repeat(40_000));
        let mut reg = crate::Registry::with_builtin();
        reg.register(std::sync::Arc::new(Fixed { name: "WebFetch", text: body }));
        let out = reg.execute(&ctx, "WebFetch", json!({}));
        assert!(!out.is_error, "{}", out.text);
        let p = out.meta["artifactPath"].as_str().expect("artifactPath on the meta");
        let stored = std::fs::read_to_string(p).unwrap();
        assert!(!stored.contains(secret), "the secret reached the artifact");
        assert!(stored.contains("REDACTED"), "the artifact is the scrubbed text");
        assert!(out.text.contains("[scrub:"), "and the model is told: {}", &out.text[out.text.len().saturating_sub(200)..]);
    }

    #[test]
    fn the_line_counts_bytes_and_names_the_store() {
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let text = "x".repeat(40_000);
        let env = serialize(&ctx, "Grep", &text, 20_000).expect("artifact tool");
        assert_eq!(env.produced, 40_000);
        assert!(env.path.is_some(), "a 40 KB result is stored");
        assert!(env.text.len() <= PREVIEW_BYTES + 1, "preview stays inside its cap: {}", env.text.len());
        assert!(env.text.contains("of 40000 bytes"), "{}", &env.text[env.text.len().saturating_sub(200)..]);
        assert!(!env.text.contains("full output"), "never claims completeness: {}", env.text);
    }

    #[test]
    fn a_result_under_the_preview_travels_whole() {
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let text = "y".repeat(1_000);
        let env = serialize(&ctx, "Grep", &text, 20_000).unwrap();
        assert_eq!(env.text, text);
        assert!(env.path.is_none());
    }

    #[test]
    fn a_full_session_writes_nothing_and_says_so() {
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let dir = session_dir(&ctx).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        // Fill the session to its cap with one file, without writing 64 MiB of test data.
        let big = dir.join("filler.txt");
        let f = std::fs::File::create(&big).unwrap();
        f.set_len(SESSION_MAX_BYTES).unwrap();
        drop(f);
        let text = "z".repeat(40_000);
        let env = serialize(&ctx, "Grep", &text, 20_000).unwrap();
        assert!(env.path.is_none(), "no eviction, no write");
        assert_eq!(env.refused, Some("store full"));
        assert!(env.text.contains("nothing was stored (store full)"), "{}", &env.text[env.text.len().saturating_sub(240)..]);
    }
}
