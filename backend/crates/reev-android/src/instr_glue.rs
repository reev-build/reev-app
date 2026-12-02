//! Device wiring for project instructions and agent memory:
//! * `project_instructions(cwd)`: the AGENTS.md / CLAUDE.md block (load order + import expansion from
//!   `reev_extensions::instructions`) appended to the system prompt, frozen per session by the engine;
//! * `instructions_hash(cwd)`: the combined hash the engine compares to raise `instructions.changed`;
//! * `FileMemoryStore`: `MemoryStorePort` under `<files>/agent/memory/<workspace>/<topic>.md`, one marked block per
//!   approved entry so `undo` can remove exactly that entry.
use reev_agent_core::MemoryStorePort;
use reev_extensions::{compat, instructions};
use std::path::{Path, PathBuf};

/// Keeps one runaway file from flooding the system prompt.
const MAX_BLOCK_CHARS: usize = 60_000;

pub fn project_instructions(files_dir: &Path, cwd: &str) -> String {
    let storage = files_dir.join(".zcode");
    let ws = Path::new(cwd);
    let mut out = String::new();
    for p in instructions::load_order(files_dir, &storage, ws) {
        let body = compat::expand_imports(&p, files_dir);
        if body.trim().is_empty() {
            continue;
        }
        let chunk = format!("## Project instructions from {}\n\n{}\n\n", p.display(), body.trim());
        if out.chars().count() + chunk.chars().count() > MAX_BLOCK_CHARS {
            out.push_str("(further project instruction files omitted: size cap)\n");
            break;
        }
        out.push_str(&chunk);
    }
    out.trim_end().to_string()
}

pub fn instructions_hash(files_dir: &Path, cwd: &str) -> String {
    instructions::combined_hash(files_dir, &files_dir.join(".zcode"), Path::new(cwd))
}

/// Nested AGENTS.md / CLAUDE.md between the touched path and the session cwd (cwd's own files are already in
/// the system prompt). Returns only files not yet loaded; capped per file.
pub fn nested_instructions(cwd: &str, touched: &str, loaded: &std::collections::HashSet<String>) -> Vec<(String, String)> {
    const PER_FILE_CHARS: usize = 20_000;
    let root = match std::fs::canonicalize(cwd) { Ok(r) => r, Err(_) => return vec![] };
    let tp = Path::new(touched);
    let abs = if tp.is_absolute() { tp.to_path_buf() } else { root.join(tp) };
    // resolve symlinks on the deepest existing ancestor so an escaping link cannot pull in outside files
    let mut dir = if abs.is_dir() { abs } else { abs.parent().map(Path::to_path_buf).unwrap_or_default() };
    while !dir.exists() { match dir.parent() { Some(p) => dir = p.to_path_buf(), None => return vec![] } }
    let Ok(dir) = std::fs::canonicalize(&dir) else { return vec![] };
    if !dir.starts_with(&root) || dir == root { return vec![]; }
    let mut chain: Vec<PathBuf> = dir.ancestors().take_while(|a| *a != root).map(Path::to_path_buf).collect();
    chain.reverse(); // shallow first
    let mut out = vec![];
    for d in chain {
        for n in ["AGENTS.md", "CLAUDE.md"] {
            let f = d.join(n);
            let key = f.to_string_lossy().into_owned();
            if loaded.contains(&key) || !f.is_file() { continue; }
            if !std::fs::canonicalize(&f).map(|c| c.starts_with(&root)).unwrap_or(false) { continue; }
            let Ok(body) = std::fs::read_to_string(&f) else { continue };
            if body.trim().is_empty() { continue; }
            out.push((key, body.trim().chars().take(PER_FILE_CHARS).collect()));
        }
    }
    out
}

pub struct FileMemoryStore {
    root: PathBuf,
}

impl FileMemoryStore {
    pub fn new(files_dir: &Path) -> Self {
        Self { root: files_dir.join("agent").join("memory") }
    }

    fn slug(s: &str, fallback: &str) -> String {
        let t: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c.to_ascii_lowercase() } else { '-' }).collect();
        let t = t.trim_matches('-').chars().take(60).collect::<String>();
        if t.is_empty() { fallback.to_string() } else { t }
    }

    fn dir(&self, workspace_key: &str) -> PathBuf {
        // readable prefix + hash of the full key (keys can be long paths)
        self.root.join(format!("{}-{}", Self::slug(workspace_key.rsplit('/').next().unwrap_or(workspace_key), "ws"), &instructions::sha(workspace_key)[..10]))
    }

    fn file(&self, workspace_key: &str, topic: &str) -> PathBuf {
        self.dir(workspace_key).join(format!("{}.md", Self::slug(topic, "notes")))
    }
}

impl MemoryStorePort for FileMemoryStore {
    fn write(&self, workspace_key: &str, topic: &str, text: &str) -> Result<String, String> {
        let path = self.file(workspace_key, topic);
        std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        let id = format!("v{}", &instructions::sha(&format!("{workspace_key}{topic}{text}{:?}", std::time::SystemTime::now()))[..12]);
        let mut cur = std::fs::read_to_string(&path).unwrap_or_default();
        if !cur.is_empty() && !cur.ends_with('\n') {
            cur.push('\n');
        }
        cur.push_str(&format!("<!-- {id} -->\n{}\n<!-- /{id} -->\n", text.trim()));
        let tmp = path.with_extension("md.tmp");
        std::fs::write(&tmp, cur).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
        // the version id carries the topic so undo can find the file without extra state
        Ok(format!("{}:{id}", Self::slug(topic, "notes")))
    }

    fn undo(&self, workspace_key: &str, version_id: &str) -> Result<(), String> {
        let (topic, id) = version_id.split_once(':').ok_or("bad version id")?;
        if !id.starts_with('v') || !id[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("bad version id".into());
        }
        let path = self.file(workspace_key, topic);
        let cur = std::fs::read_to_string(&path).map_err(|_| "memory file not found".to_string())?;
        let (open, close) = (format!("<!-- {id} -->\n"), format!("<!-- /{id} -->\n"));
        let a = cur.find(&open).ok_or("entry not found")?;
        let b = cur[a..].find(&close).ok_or("entry not found")? + a + close.len();
        let mut next = String::with_capacity(cur.len());
        next.push_str(&cur[..a]);
        next.push_str(&cur[b..]);
        std::fs::write(&path, next).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_store_appends_marked_entries_and_undoes_exactly_one() {
        let t = tempfile::tempdir().unwrap();
        let s = FileMemoryStore::new(t.path());
        let v1 = s.write("/ws/proj", "Build Tips!", "use cargo test -p x").unwrap();
        let v2 = s.write("/ws/proj", "Build Tips!", "second").unwrap();
        assert_ne!(v1, v2);
        let f = s.file("/ws/proj", "Build Tips!");
        let both = std::fs::read_to_string(&f).unwrap();
        assert!(both.contains("use cargo test") && both.contains("second"));
        s.undo("/ws/proj", &v1).unwrap();
        let left = std::fs::read_to_string(&f).unwrap();
        assert!(!left.contains("use cargo test") && left.contains("second"), "{left}");
        assert!(s.undo("/ws/proj", &v1).is_err());
        assert!(s.undo("/ws/proj", "../x:v1").is_err());
        // other workspaces are separate
        assert!(s.undo("/ws/other", &v2).is_err());
    }

    #[test]
    fn project_instructions_reads_agents_md_and_hash_tracks_it() {
        let t = tempfile::tempdir().unwrap();
        let files = t.path().join("files");
        let ws = files.join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::write(ws.join("AGENTS.md"), "Always run tests.").unwrap();
        let cwd = ws.to_str().unwrap();
        let h1 = instructions_hash(&files, cwd);
        let b = project_instructions(&files, cwd);
        assert!(b.contains("Always run tests."), "{b}");
        std::fs::write(ws.join("AGENTS.md"), "Changed.").unwrap();
        assert_ne!(h1, instructions_hash(&files, cwd));
        assert_eq!(project_instructions(&files, t.path().join("none").to_str().unwrap()), "");
    }

    #[test]
    fn nested_instructions_finds_subdir_files_once_and_stays_in_cwd() {
        let t = tempfile::tempdir().unwrap();
        let ws = t.path().join("ws");
        std::fs::create_dir_all(ws.join("a/b")).unwrap();
        std::fs::write(ws.join("AGENTS.md"), "root").unwrap();
        std::fs::write(ws.join("a/AGENTS.md"), "in a").unwrap();
        std::fs::write(ws.join("a/b/CLAUDE.md"), "in b").unwrap();
        std::fs::write(t.path().join("AGENTS.md"), "outside").unwrap();
        let cwd = ws.to_str().unwrap();
        let mut loaded = std::collections::HashSet::new();
        let got = nested_instructions(cwd, "a/b/x.rs", &loaded);
        assert_eq!(got.iter().map(|(_, c)| c.as_str()).collect::<Vec<_>>(), vec!["in a", "in b"]);
        loaded.insert(got[0].0.clone());
        assert_eq!(nested_instructions(cwd, "a/b/x.rs", &loaded).len(), 1);
        assert!(nested_instructions(cwd, "top.rs", &loaded).is_empty());
        assert!(nested_instructions(cwd, t.path().join("AGENTS.md").to_str().unwrap(), &loaded).is_empty());
    }
}
