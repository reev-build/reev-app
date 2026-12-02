//! Native "temp tree" for workspaces without git: a size/mtime/sha256 listing of the workspace.
//! The earlier manifest is used as a hash cache, so an end capture only re-hashes files whose
//! size or mtime moved. It does not keep file bytes: bash-made changes found this way have no
//! pre-image.
use crate::Result;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::Path;

pub(crate) const IGNORED_DIRS: &[&str] = &[".git", "node_modules", "target", ".gradle", "build", "dist", ".dart_tool", "__pycache__", ".venv", ".idea", ".next"];
pub(crate) const MAX_FILES: usize = 50_000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct ManEntry {
    pub size: u64,
    pub mtime_ms: i64,
    /// None when the file is larger than the hash cap.
    pub sha: Option<String>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Manifest {
    pub files: BTreeMap<String, ManEntry>,
    pub truncated: bool,
}

pub(crate) fn capture(root: &Path, cache: Option<&Manifest>, max_hash_bytes: u64) -> Result<Manifest> {
    let mut m = Manifest::default();
    let mut stack = vec![(root.to_path_buf(), String::new())];
    'walk: while let Some((dir, prefix)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let Ok(ft) = e.file_type() else { continue };
            let rel = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
            if ft.is_dir() {
                if !IGNORED_DIRS.contains(&name.as_str()) {
                    stack.push((e.path(), rel));
                }
            } else if ft.is_file() {
                if m.files.len() >= MAX_FILES {
                    m.truncated = true;
                    break 'walk;
                }
                let Ok(md) = e.metadata() else { continue };
                let mtime_ms = md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0);
                let size = md.len();
                let sha = match cache.and_then(|c| c.files.get(&rel)) {
                    Some(old) if old.size == size && old.mtime_ms == mtime_ms => old.sha.clone(),
                    _ if size > max_hash_bytes => None,
                    _ => std::fs::read(e.path()).ok().map(|b| hex::encode(Sha256::digest(&b))),
                };
                m.files.insert(rel, ManEntry { size, mtime_ms, sha });
            }
        }
    }
    Ok(m)
}

/// (path, pre, post) for every path that differs.
pub(crate) fn diff<'a>(a: &'a Manifest, b: &'a Manifest) -> Vec<(String, Option<&'a ManEntry>, Option<&'a ManEntry>)> {
    let mut out = vec![];
    for (p, x) in &a.files {
        match b.files.get(p) {
            None => out.push((p.clone(), Some(x), None)),
            Some(y) => {
                let same = match (&x.sha, &y.sha) {
                    (Some(s), Some(t)) => s == t,
                    _ => x.size == y.size && x.mtime_ms == y.mtime_ms,
                };
                if !same {
                    out.push((p.clone(), Some(x), Some(y)));
                }
            }
        }
    }
    for (p, y) in &b.files {
        if !a.files.contains_key(p) {
            out.push((p.clone(), None, Some(y)));
        }
    }
    out
}
