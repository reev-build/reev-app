//! Review channel write side, core patch/restore commands (contract:
//! reev_review REVIEW_INTEGRATION.md): hunkPatch, applyPatch, discard,
//! restoreDryRun, restore. Turn state comes from SnapshotsRead; writes go to
//! the turn's workspace. `git apply` also runs outside a repo (plain working
//! tree apply), which is the snapshot-equivalent path the contract names.

use super::gitutil::{ensure_ok, run_git, GIT_COMMAND_TIMEOUT, GIT_DIFF_BYTES};
use super::review::{snap_err_read, store, turn_sel_from};
use super::{svc_err, SvcResult};
use reev_snapshots::{SnapshotsRead, TurnFiles};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn o_of(p: &Value) -> Result<&serde_json::Map<String, Value>, (String, String)> {
    p.as_object()
        .ok_or_else(|| svc_err("proto.invalidPayload", "params"))
}

fn apply_result(ok: bool, message: Option<String>) -> Value {
    match message {
        Some(m) => json!({"ok": ok, "message": m}),
        None => json!({"ok": ok}),
    }
}

fn turn_files_for(
    o: &serde_json::Map<String, Value>,
) -> Result<TurnFiles, (String, String)> {
    let sel = turn_sel_from(o)?;
    let mut guard = store().map_err(|e| svc_err("fault.review.unavailable", &e))?;
    let store = &mut guard.as_mut().expect("store opened").1;
    store.turn_files(&sel).map_err(snap_err_read)
}

fn workspace_file(workspace: &str, rel: &str) -> Result<PathBuf, (String, String)> {
    let root = std::fs::canonicalize(workspace)
        .map_err(|e| svc_err("fault.review.failed", &format!("workspace: {e}")))?;
    let raw = if Path::new(rel).is_absolute() {
        PathBuf::from(rel)
    } else {
        root.join(rel)
    };
    // The file may not exist (a turn-added file later deleted): canonicalize
    // the parent and reattach the file name.
    let checked = if raw.exists() {
        std::fs::canonicalize(&raw)
            .map_err(|e| svc_err("fault.review.failed", &format!("cannot read {rel}: {e}")))?
    } else {
        let parent = raw
            .parent()
            .and_then(|p| if p.as_os_str().is_empty() { None } else { Some(p) })
            .ok_or_else(|| svc_err("proto.invalidPayload", "path"))?;
        let canonical_parent = std::fs::canonicalize(parent)
            .map_err(|e| svc_err("fault.review.failed", &format!("cannot read {rel}: {e}")))?;
        canonical_parent.join(raw.file_name().unwrap())
    };
    if !checked.starts_with(&root) {
        return Err(svc_err("fault.review.failed", "path escapes workspace"));
    }
    Ok(checked)
}

fn current_hash_of(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(&bytes);
    let digest = h.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for b in digest {
        hex.push_str(&format!("{b:02x}"));
    }
    Some(hex)
}

/// hunkPatch {turnId, sessionId?, path, hunk} -> {patch}: the file diff's
/// header plus the single 0-based hunk.
pub(crate) fn hunk_patch(p: &Value) -> SvcResult {
    let o = o_of(p)?;
    let sel = turn_sel_from(o)?;
    let path = o
        .get("path")
        .and_then(Value::as_str)
        .ok_or_else(|| svc_err("proto.invalidPayload", "path"))?;
    let hunk = o
        .get("hunk")
        .and_then(Value::as_u64)
        .ok_or_else(|| svc_err("proto.invalidPayload", "hunk"))? as usize;
    let mut guard = store().map_err(|e| svc_err("fault.review.unavailable", &e))?;
    let store = &mut guard.as_mut().expect("store opened").1;
    let diff = store.file_diff(&sel, path).map_err(snap_err_read)?;
    let mut header: Vec<&str> = vec![];
    let mut hunks: Vec<Vec<&str>> = vec![];
    for line in diff.diff.lines() {
        if line.starts_with("@@") {
            hunks.push(vec![line]);
        } else if let Some(current) = hunks.last_mut() {
            current.push(line);
        } else {
            header.push(line);
        }
    }
    let Some(hunk_lines) = hunks.get(hunk) else {
        return Err(svc_err(
            "fault.review.failed",
            &format!(
                "hunk {hunk} out of range ({} hunks)",
                hunks.len()
            ),
        ));
    };
    let mut patch = header.join("\n");
    if !patch.is_empty() {
        patch.push('\n');
    }
    patch.push_str(&hunk_lines.join("\n"));
    patch.push('\n');
    Ok(json!({"patch": patch}))
}

/// applyPatch {workspacePath, patch, reverse?, cached?, dryRun?} -> ApplyResult.
/// A non-zero `git apply` is a failed result with git's message, not an
/// error: the UI renders it inline.
pub(crate) fn apply_patch(p: &Value) -> SvcResult {
    let o = o_of(p)?;
    let ws = o
        .get("workspacePath")
        .and_then(Value::as_str)
        .ok_or_else(|| svc_err("proto.invalidPayload", "workspacePath"))?;
    let patch = o
        .get("patch")
        .and_then(Value::as_str)
        .ok_or_else(|| svc_err("proto.invalidPayload", "patch"))?;
    let reverse = o.get("reverse").and_then(Value::as_bool).unwrap_or(false);
    let cached = o.get("cached").and_then(Value::as_bool).unwrap_or(false);
    let dry_run = o.get("dryRun").and_then(Value::as_bool).unwrap_or(false);
    let root = std::fs::canonicalize(ws)
        .map_err(|e| svc_err("fault.review.failed", &format!("workspace: {e}")))?;
    // run_git takes no stdin; the patch goes through a temp file.
    let mut tmp = std::env::temp_dir();
    tmp.push(format!(
        "reev-review-patch-{}-{}.diff",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::write(&tmp, patch)
        .map_err(|e| svc_err("fault.review.failed", &format!("patch staging: {e}")))?;
    let mut args: Vec<&str> = vec!["apply"];
    if reverse {
        args.push("-R");
    }
    if cached {
        args.push("--cached");
    }
    if dry_run {
        args.push("--check");
    }
    let tmp_arg = tmp.to_string_lossy().into_owned();
    args.push(&tmp_arg);
    let out = run_git(
        &root.to_string_lossy(),
        &args,
        &[],
        GIT_COMMAND_TIMEOUT,
        GIT_DIFF_BYTES,
    );
    let _ = std::fs::remove_file(&tmp);
    let out = out.map_err(|e| svc_err("fault.review.failed", &e))?;
    if ensure_ok("git apply", &out, &[0]).is_err() {
        let msg = out.stderr.trim();
        return Ok(apply_result(
            false,
            Some(if msg.is_empty() {
                "git apply failed".to_string()
            } else {
                msg.to_string()
            }),
        ));
    }
    Ok(apply_result(true, None))
}

/// discard {turnId, sessionId?, path} -> ApplyResult: restore one file to
/// its pre-turn state (a turn-added file is removed).
pub(crate) fn discard(p: &Value) -> SvcResult {
    let o = o_of(p)?;
    let sel = turn_sel_from(o)?;
    let path = o
        .get("path")
        .and_then(Value::as_str)
        .ok_or_else(|| svc_err("proto.invalidPayload", "path"))?;
    let mut guard = store().map_err(|e| svc_err("fault.review.unavailable", &e))?;
    let store = &mut guard.as_mut().expect("store opened").1;
    let files = store.turn_files(&sel).map_err(snap_err_read)?;
    let pre = store.file_pre_image(&sel, path).map_err(snap_err_read)?;
    let abs = workspace_file(&files.workspace_path, path)?;
    let result = if pre.existed {
        std::fs::write(&abs, &pre.content)
    } else if abs.exists() {
        std::fs::remove_file(&abs)
    } else {
        Ok(())
    };
    match result {
        Ok(()) => Ok(apply_result(true, None)),
        Err(e) => Ok(apply_result(false, Some(format!("cannot restore {path}: {e}")))),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConflictKind {
    ModifiedSince,
    DeletedSince,
    CreatedSince,
}

impl ConflictKind {
    fn wire(self) -> &'static str {
        match self {
            ConflictKind::ModifiedSince => "modifiedSince",
            ConflictKind::DeletedSince => "deletedSince",
            ConflictKind::CreatedSince => "createdSince",
        }
    }
}

/// Files a rewind to before the turn would clobber: anything whose current
/// state no longer matches the end-of-turn record.
fn conflicts(files: &TurnFiles) -> Vec<(String, ConflictKind)> {
    let mut out = vec![];
    for f in &files.files {
        let abs = Path::new(&files.workspace_path).join(&f.path);
        let current = current_hash_of(&abs);
        match (f.post_exists, current) {
            (true, None) => out.push((f.path.clone(), ConflictKind::DeletedSince)),
            (true, Some(hash)) => {
                if f.post_hash.as_deref() != Some(hash.as_str()) {
                    out.push((f.path.clone(), ConflictKind::ModifiedSince));
                }
            }
            (false, Some(_)) => {
                if f.pre_exists {
                    // The turn deleted it and someone recreated it since.
                    out.push((f.path.clone(), ConflictKind::CreatedSince));
                }
                // Turn-added file already gone: the rewind is a no-op there.
            }
            (false, None) => {}
        }
    }
    out
}

/// restoreDryRun {turnId, sessionId?} -> [{path, kind}]
pub(crate) fn restore_dry_run(p: &Value) -> SvcResult {
    let o = o_of(p)?;
    let files = turn_files_for(o)?;
    let list: Vec<Value> = conflicts(&files)
        .iter()
        .map(|(path, kind)| json!({"path": path, "kind": kind.wire()}))
        .collect();
    Ok(json!(list))
}

/// restore {turnId, sessionId?, overwrite=false} -> ApplyResult (+ additive
/// `skipped`): rewind every turn file to its pre-turn state. Conflicted
/// paths are skipped unless overwrite; files without a pre-image (no-git
/// modified/deleted) fail the result with their reason.
pub(crate) fn restore(p: &Value) -> SvcResult {
    let o = o_of(p)?;
    let overwrite = o.get("overwrite").and_then(Value::as_bool).unwrap_or(false);
    let sel = turn_sel_from(o)?;
    let mut guard = store().map_err(|e| svc_err("fault.review.unavailable", &e))?;
    let store = &mut guard.as_mut().expect("store opened").1;
    let files = store.turn_files(&sel).map_err(snap_err_read)?;
    let conflicted: std::collections::HashSet<String> =
        conflicts(&files).into_iter().map(|(p, _)| p).collect();
    let mut skipped: Vec<String> = vec![];
    let mut failures: Vec<String> = vec![];
    for f in &files.files {
        if !overwrite && conflicted.contains(&f.path) {
            skipped.push(f.path.clone());
            continue;
        }
        let pre = match store.file_pre_image(&sel, &f.path) {
            Ok(pre) => pre,
            Err(e) => {
                failures.push(format!("{}: {}", f.path, snap_err_read(e).1));
                continue;
            }
        };
        let abs = match workspace_file(&files.workspace_path, &f.path) {
            Ok(a) => a,
            Err(e) => {
                failures.push(format!("{}: {}", f.path, e.1));
                continue;
            }
        };
        let result = if pre.existed {
            if let Some(parent) = abs.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            std::fs::write(&abs, &pre.content)
        } else if abs.exists() {
            std::fs::remove_file(&abs)
        } else {
            Ok(())
        };
        if let Err(e) = result {
            failures.push(format!("{}: {e}", f.path));
        }
    }
    let mut v = if failures.is_empty() {
        apply_result(true, None)
    } else {
        apply_result(false, Some(failures.join("; ")))
    };
    if !skipped.is_empty() {
        v["skipped"] = json!(skipped);
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conflict_classification() {
        // Pure mapping is covered through restore_dry_run e2e; keep the
        // wire names stable here.
        assert_eq!(ConflictKind::ModifiedSince.wire(), "modifiedSince");
        assert_eq!(ConflictKind::DeletedSince.wire(), "deletedSince");
        assert_eq!(ConflictKind::CreatedSince.wire(), "createdSince");
    }

    #[test]
    fn hunk_split_keeps_header() {
        let diff = "diff --git a/a.txt b/a.txt\nindex 1..2 100644\n--- a/a.txt\n+++ b/a.txt\n@@ -1 +1,2 @@\n one\n+two\n@@ -3 +3,2 @@\n three\n+four\n";
        let mut header = vec![];
        let mut hunks: Vec<Vec<&str>> = vec![];
        for line in diff.lines() {
            if line.starts_with("@@") {
                hunks.push(vec![line]);
            } else if let Some(c) = hunks.last_mut() {
                c.push(line);
            } else {
                header.push(line);
            }
        }
        assert_eq!(header.len(), 4);
        assert_eq!(hunks.len(), 2);
        assert_eq!(hunks[1][0], "@@ -3 +3,2 @@");
    }
}
