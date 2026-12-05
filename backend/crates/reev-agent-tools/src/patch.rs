//! ApplyPatch: the `*** Begin Patch` format (Add / Update / Delete / Move). All-or-nothing:
//! every file is computed in memory first, then written.
use crate::{fs_tools::write_atomic, str_arg, Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, PartialEq)]
enum Op {
    Add { path: String, content: String },
    Delete { path: String },
    Update { path: String, to: Option<String>, hunks: Vec<Hunk> },
}

#[derive(Debug, PartialEq, Default)]
struct Hunk {
    header: String,
    old: Vec<String>,
    new: Vec<String>,
}

fn parse(text: &str) -> Result<Vec<Op>, ToolError> {
    let bad = |m: String| ToolError::InvalidInput(m);
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.iter().position(|l| l.trim() == "*** Begin Patch").ok_or_else(|| bad("patch must start with '*** Begin Patch'".into()))?;
    let end = lines.iter().rposition(|l| l.trim() == "*** End Patch").ok_or_else(|| bad("patch must end with '*** End Patch'".into()))?;
    if end <= start {
        return Err(bad("malformed patch markers".into()));
    }
    let mut ops = vec![];
    let mut i = start + 1;
    while i < end {
        let l = lines[i];
        if let Some(p) = l.strip_prefix("*** Add File: ") {
            let mut content = String::new();
            i += 1;
            while i < end && !lines[i].starts_with("*** ") {
                let c = lines[i].strip_prefix('+').ok_or_else(|| bad(format!("Add File lines must start with '+': {}", lines[i])))?;
                content.push_str(c);
                content.push('\n');
                i += 1;
            }
            ops.push(Op::Add { path: p.trim().into(), content });
        } else if let Some(p) = l.strip_prefix("*** Delete File: ") {
            ops.push(Op::Delete { path: p.trim().into() });
            i += 1;
        } else if let Some(p) = l.strip_prefix("*** Update File: ") {
            i += 1;
            let mut to = None;
            if i < end {
                if let Some(m) = lines[i].strip_prefix("*** Move to: ") {
                    to = Some(m.trim().to_string());
                    i += 1;
                }
            }
            let mut hunks: Vec<Hunk> = vec![];
            while i < end && !(lines[i].starts_with("*** ") && lines[i] != "*** End of File") {
                let l = lines[i];
                if l == "*** End of File" {
                    i += 1;
                    continue;
                }
                if let Some(h) = l.strip_prefix("@@") {
                    hunks.push(Hunk { header: h.trim().to_string(), ..Default::default() });
                } else {
                    if hunks.is_empty() {
                        hunks.push(Hunk::default());
                    }
                    let h = hunks.last_mut().unwrap();
                    match l.chars().next() {
                        Some('+') => h.new.push(l[1..].to_string()),
                        Some('-') => h.old.push(l[1..].to_string()),
                        Some(' ') => {
                            h.old.push(l[1..].to_string());
                            h.new.push(l[1..].to_string());
                        }
                        None => {
                            h.old.push(String::new());
                            h.new.push(String::new());
                        }
                        _ => return Err(bad(format!("unexpected patch line: {l}"))),
                    }
                }
                i += 1;
            }
            if hunks.is_empty() && to.is_none() {
                return Err(bad(format!("Update File {p} has no hunks")));
            }
            ops.push(Op::Update { path: p.trim().into(), to, hunks });
        } else if l.trim().is_empty() {
            i += 1;
        } else {
            return Err(bad(format!("unexpected line in patch: {l}")));
        }
    }
    if ops.is_empty() {
        return Err(bad("patch has no operations".into()));
    }
    Ok(ops)
}

fn find_seq(hay: &[String], needle: &[String], from: usize) -> Option<usize> {
    if needle.is_empty() {
        return Some(hay.len().max(from));
    }
    if needle.len() > hay.len() {
        return None;
    }
    for norm in [0, 1, 2] {
        let f = |s: &str| -> String {
            match norm {
                0 => s.to_string(),
                1 => s.trim_end().to_string(),
                _ => s.trim().to_string(),
            }
        };
        for i in from..=hay.len() - needle.len() {
            if needle.iter().enumerate().all(|(k, n)| f(&hay[i + k]) == f(n)) {
                return Some(i);
            }
        }
    }
    None
}

fn apply_hunks(path: &str, content: &str, hunks: &[Hunk]) -> Result<String, ToolError> {
    let mut lines: Vec<String> = content.split('\n').map(str::to_string).collect();
    let trailing_nl = content.ends_with('\n');
    if trailing_nl {
        lines.pop();
    }
    let mut cursor = 0;
    for h in hunks {
        if !h.header.is_empty() {
            if let Some(p) = lines[cursor.min(lines.len())..].iter().position(|l| l.trim() == h.header) {
                cursor += p;
            }
        }
        let idx = find_seq(&lines, &h.old, cursor).ok_or_else(|| {
            ToolError::InvalidInput(format!("patch context not found in {path}: {}", h.old.first().cloned().unwrap_or_default()))
        })?;
        let end = idx + h.old.len();
        lines.splice(idx..end, h.new.clone());
        cursor = idx + h.new.len();
    }
    let mut out = lines.join("\n");
    if trailing_nl || content.is_empty() {
        out.push('\n');
    }
    Ok(out)
}

fn collect_paths(ops: &[Op], ctx: &ToolCtx) -> Vec<PathBuf> {
    let mut v = vec![];
    for o in ops {
        match o {
            Op::Add { path, .. } | Op::Delete { path } => v.push(ctx.resolve(path)),
            Op::Update { path, to, .. } => {
                v.push(ctx.resolve(path));
                if let Some(t) = to {
                    v.push(ctx.resolve(t));
                }
            }
        }
    }
    v
}

pub struct ApplyPatch;
impl Tool for ApplyPatch {
    fn name(&self) -> &str {
        "ApplyPatch"
    }
    fn description(&self) -> String {
        "Apply a structured multi-file patch. Format: '*** Begin Patch', then per file '*** Add File: p' (lines prefixed '+'), '*** Delete File: p', or '*** Update File: p' (optional '*** Move to: q', then '@@ header' hunks with ' ' context, '-' removed, '+' added lines), then '*** End Patch'. Paths may be relative to the working directory.".into()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{"patch_text":{"type":"string","description":"The full structured patch text to apply"}},"required":["patch_text"],"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Edit
    }
    fn permission_target(&self, _: &Value) -> Option<String> {
        None
    }
    fn paths(&self, ctx: &ToolCtx, input: &Value) -> Vec<PathBuf> {
        input.get("patch_text").and_then(Value::as_str).and_then(|t| parse(t).ok()).map(|o| collect_paths(&o, ctx)).unwrap_or_default()
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let ops = parse(str_arg(&input, "patch_text")?)?;
        // Same rule as the file tools: an absolute path the workspace remap would have moved is
        // refused, and a moved relative path is reported in the result.
        let mut notes: Vec<String> = vec![];
        // plan: path -> Some(new content) | None (delete)
        let mut plan: BTreeMap<PathBuf, Option<String>> = BTreeMap::new();
        let mut summary = vec![];
        let get = |plan: &BTreeMap<PathBuf, Option<String>>, p: &PathBuf| -> Option<Option<String>> { plan.get(p).cloned() };
        for op in &ops {
            match op {
                Op::Add { path, content } => {
                    let (p, note) = ctx.resolve_or_refuse(path).map_err(ToolError::InvalidInput)?;
                    notes.extend(note);
                    if p.exists() && get(&plan, &p).is_none() {
                        return Err(ToolError::InvalidInput(format!("Add File: {path} already exists")));
                    }
                    plan.insert(p, Some(content.clone()));
                    summary.push(format!("A {path}"));
                }
                Op::Delete { path } => {
                    let (p, note) = ctx.resolve_or_refuse(path).map_err(ToolError::InvalidInput)?;
                    notes.extend(note);
                    if !p.exists() && get(&plan, &p).is_none() {
                        return Err(ToolError::NotFound(format!("Delete File: {path} does not exist")));
                    }
                    plan.insert(p, None);
                    summary.push(format!("D {path}"));
                }
                Op::Update { path, to, hunks } => {
                    let (p, note) = ctx.resolve_or_refuse(path).map_err(ToolError::InvalidInput)?;
                    notes.extend(note);
                    let cur = match get(&plan, &p) {
                        Some(Some(c)) => c,
                        Some(None) => return Err(ToolError::NotFound(format!("{path} was deleted earlier in this patch"))),
                        None => std::fs::read_to_string(&p).map_err(|_| ToolError::NotFound(format!("Update File: {path} does not exist or is not UTF-8")))?,
                    };
                    let new = apply_hunks(path, &cur, hunks)?;
                    match to {
                        Some(t) => {
                            plan.insert(p, None);
                            let (tp, tnote) = ctx.resolve_or_refuse(t).map_err(ToolError::InvalidInput)?;
                            notes.extend(tnote);
                            plan.insert(tp, Some(new));
                            summary.push(format!("R {path} -> {t}"));
                        }
                        None => {
                            plan.insert(p, Some(new));
                            summary.push(format!("M {path}"));
                        }
                    }
                }
            }
        }
        let touched: Vec<PathBuf> = plan.keys().cloned().collect();
        ctx.history_before(&touched);
        // Everything above is planned in memory, so a bad patch never reaches the tree. This loop is the one
        // place that can fail with the tree half-written - ENOSPC, a read-only file, a rename across a mount -
        // so it keeps what every path held and puts it all back on the first error.
        let mut undo: Vec<(PathBuf, Option<String>, Option<u64>)> = vec![];
        for (p, c) in &plan {
            let key = p.to_string_lossy().to_string();
            let prior = std::fs::read_to_string(p).ok();
            let prior_hash = crate::lock_recover(&ctx.read_files).get(&key).copied();
            let step: std::io::Result<()> = match c {
                Some(content) => write_atomic(p, content).map(|_| {
                    let _ = crate::lock_recover(&ctx.read_files).insert(key.clone(), crate::hash64(content));
                }),
                None => {
                    let removed = if p.exists() { std::fs::remove_file(p) } else { Ok(()) };
                    match removed {
                        Ok(()) => {
                            crate::lock_recover(&ctx.read_files).remove(&key);
                            Ok(())
                        }
                        Err(e) => Err(e),
                    }
                }
            };
            if let Err(e) = step {
                for (u, orig, orig_hash) in undo.iter().rev() {
                    match orig {
                        Some(text) => {
                            write_atomic(u, text).ok();
                        }
                        None => {
                            std::fs::remove_file(u).ok();
                        }
                    }
                    // Bytes are not enough: the read tracker holds the hash of what the model last saw, and
                    // leaving the new hash there makes the next Edit fail as "modified since it was read".
                    let ukey = u.to_string_lossy().to_string();
                    match orig_hash {
                        Some(h) => {
                            crate::lock_recover(&ctx.read_files).insert(ukey, *h);
                        }
                        None => {
                            crate::lock_recover(&ctx.read_files).remove(&ukey);
                        }
                    }
                }
                // The journal must not keep a before-state for a patch that did not apply: record the restored
                // tree as the after-state, so a rewind lands where the user actually is.
                ctx.history_after(&touched);
                return Err(ToolError::Io(format!("{e} (nothing was applied: the tree was restored)")));
            }
            undo.push((p.clone(), prior, prior_hash));
            crate::lock_recover(&ctx.read_cache).invalidate(&key);
        }
        ctx.history_after(&touched);
        // `files` used to be `summary.len()`: a count under a name that promises a list, so a caller
        // could not name a single file the patch had just touched. It is now the touched files, each
        // with what happened to it, and the count has its own field.
        let files: Vec<serde_json::Value> = plan
            .iter()
            .map(|(p, c)| json!({"path": p.to_string_lossy(), "op": if c.is_some() { "written" } else { "removed" }}))
            .collect();
        Ok(ToolOutput::ok(format!("Patch applied:\n{}", summary.join("\n"))).with_meta(json!({
            "summary": summary.join("\n"),
            "numFiles": files.len(),
            "files": files,
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ctx_for_tests, Registry};
    use std::fs;

    #[test]
    fn absolute_patch_path_outside_workspace_is_refused() {
        // <files>/agent/h.json is live app data; the remap used to send this patch to the
        // workspace's same-named file instead, without a word.
        let d = tempfile::tempdir().unwrap();
        let files = d.path().join("files");
        let ws = files.join("workspace");
        fs::create_dir_all(&ws).unwrap();
        fs::create_dir_all(files.join("agent")).unwrap();
        fs::create_dir_all(ws.join("agent")).unwrap();
        fs::write(ws.join("agent").join("h.json"), "{}").unwrap();
        let ctx = ctx_for_tests(&files);
        ctx.set_root_remap(files.clone(), ws.clone());
        let r = Registry::with_builtin();
        let live = files.join("agent").join("h.json");
        let text = format!("*** Begin Patch\n*** Add File: {}\n+x\n*** End Patch", live.to_str().unwrap());
        let o = r.execute(&ctx, "ApplyPatch", json!({"patch_text": text}));
        assert!(o.is_error, "{}", o.text);
        assert!(o.text.contains("outside the workspace"), "{}", o.text);
        assert_eq!(fs::read_to_string(ws.join("agent").join("h.json")).unwrap(), "{}");
    }

    #[test]
    fn add_update_move_delete() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("a.txt"), "one\ntwo\nthree\n").unwrap();
        fs::write(d.path().join("gone.txt"), "x").unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let patch = "*** Begin Patch\n*** Add File: n/new.txt\n+مرحبا\n+hi\n*** Update File: a.txt\n*** Move to: b.txt\n@@\n one\n-two\n+TWO\n three\n*** Delete File: gone.txt\n*** End Patch";
        let o = r.execute(&ctx, "ApplyPatch", json!({"patch_text":patch}));
        assert!(!o.is_error, "{}", o.text);
        assert_eq!(fs::read_to_string(d.path().join("n/new.txt")).unwrap(), "مرحبا\nhi\n");
        assert_eq!(fs::read_to_string(d.path().join("b.txt")).unwrap(), "one\nTWO\nthree\n");
        assert!(!d.path().join("a.txt").exists() && !d.path().join("gone.txt").exists());
    }

    #[test]
    fn failure_is_atomic() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("a.txt"), "one\n").unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let patch = "*** Begin Patch\n*** Add File: x.txt\n+x\n*** Update File: a.txt\n@@\n-nomatch\n+y\n*** End Patch";
        let o = r.execute(&ctx, "ApplyPatch", json!({"patch_text":patch}));
        assert!(o.is_error && o.text.contains("context not found"), "{}", o.text);
        assert!(!d.path().join("x.txt").exists());
    }

    #[test]
    fn io_failure_mid_write_restores_the_tree() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("a.txt"), "one\n").unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        // a.txt sorts before a.txt/nested.txt, and the second write cannot create a directory under a file,
        // so it fails with ENOTDIR after the first file was already replaced.
        let patch = "*** Begin Patch\n*** Update File: a.txt\n@@\n-one\n+ONE\n*** Add File: a.txt/nested.txt\n+x\n*** End Patch";
        let o = r.execute(&ctx, "ApplyPatch", json!({"patch_text":patch}));
        assert!(o.is_error, "{}", o.text);
        assert!(o.text.contains("restored"), "{}", o.text);
        assert_eq!(fs::read_to_string(d.path().join("a.txt")).unwrap(), "one\n", "the first write must be undone");
    }

    #[test]
    fn io_failure_undo_restores_the_tracking_state_too() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.txt");
        fs::write(&a, "one\n").unwrap();
        let ctx = ctx_for_tests(d.path());
        let key = a.to_string_lossy().into_owned();
        // As if the model had read the file: the tracker holds the hash of what is on disk.
        crate::lock_recover(&ctx.read_files).insert(key.clone(), crate::hash64("one\n"));
        let r = Registry::with_builtin();
        let patch = "*** Begin Patch\n*** Update File: a.txt\n@@\n-one\n+ONE\n*** Add File: a.txt/nested.txt\n+x\n*** End Patch";
        let o = r.execute(&ctx, "ApplyPatch", json!({"patch_text":patch}));
        assert!(o.is_error, "{}", o.text);
        assert_eq!(fs::read_to_string(&a).unwrap(), "one\n");
        // The tracker must describe the file that is actually there, or the next Edit is refused as
        // "modified since it was read" for a change that never happened.
        assert_eq!(crate::lock_recover(&ctx.read_files).get(&key).copied(), Some(crate::hash64("one\n")));
    }

    #[test]
    fn sandbox_checked_for_every_path() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let o = r.execute(&ctx, "ApplyPatch", json!({"patch_text":"*** Begin Patch\n*** Add File: ../../evil.txt\n+x\n*** End Patch"}));
        assert!(o.is_error && o.text.contains("sandbox"), "{}", o.text);
    }

    #[test]
    fn bad_patch() {
        assert!(parse("nope").is_err());
        assert!(parse("*** Begin Patch\n*** End Patch").is_err());
    }
}
