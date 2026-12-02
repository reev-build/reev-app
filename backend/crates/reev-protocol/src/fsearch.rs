//! REEV workspace file search (`reev/workspace/searchFiles`).
//!
//! Not a v4 protocol method in the original: it is the host `fileService.searchWorkspaceFiles`.
//! This module mirrors its semantics: a per-root index (60 s TTL, `refresh` bypasses it, directories
//! sorted before files then by relativePath), ignore of the original's built-in directory list,
//! and the original's fuzzy scorer (`getWorkspaceFileSearchCandidateScore`): prefix `len-qlen`,
//! substring `100+idx`, subsequence `200+gaps+len-qlen`; name score, relativePath+25, and
//! relativePath/path+300 keyword tier; ties by index then name. Display cap 1000.
//! Not mirrored: `.zcodeignore` / `.gitignore` rule parsing (only the built-in list applies).
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

pub const DISPLAY_CAP: usize = 1000;
pub const INDEX_TTL: Duration = Duration::from_secs(60);
const MAX_ENTRIES: usize = 500_000;

const BUILTIN_IGNORE: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "bower_components",
    "jspm_packages",
    "__pycache__",
    "site-packages",
    "venv",
    "coverage",
    "htmlcov",
    "lcov-report",
    "cmakefiles",
    "cmake-build-*",
    "bazel-*",
    "pods",
    "deriveddata",
    "storybook-static",
    "playwright-report",
    "test-results",
    "allure-results",
    "allure-report",
    "cdk.out",
    "*.egg-info",
    "*.dist-info",
    "eggs",
    "pip-wheel-metadata",
    "wheels",
];

fn ignored_dir(name: &str) -> bool {
    let n = name.to_lowercase();
    BUILTIN_IGNORE.iter().any(|p| {
        if let Some(pre) = p.strip_suffix('*') {
            n.starts_with(pre)
        } else if let Some(suf) = p.strip_prefix('*') {
            n.ends_with(suf)
        } else {
            n == *p
        }
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub relative_path: String,
    pub directory: bool,
}

impl Entry {
    pub fn to_value(&self) -> Value {
        json!({"name": self.name, "path": self.path, "relativePath": self.relative_path,
               "type": if self.directory {"directory"} else {"file"}})
    }
}

pub fn scan(root: &Path) -> Vec<Entry> {
    let mut out = vec![];
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            let name = e.file_name().to_string_lossy().to_string();
            let p = e.path();
            // symlinks resolve for type (as the original) but are never traversed
            let is_dir = if ft.is_symlink() {
                fs::metadata(&p).map(|m| m.is_dir()).unwrap_or(false)
            } else {
                ft.is_dir()
            };
            if is_dir && ignored_dir(&name) {
                continue;
            }
            let rel = p
                .strip_prefix(root)
                .unwrap_or(&p)
                .to_string_lossy()
                .replace('\\', "/");
            out.push(Entry {
                name,
                path: p.to_string_lossy().to_string(),
                relative_path: rel,
                directory: is_dir,
            });
            if is_dir && !ft.is_symlink() {
                stack.push(p);
            }
            if out.len() >= MAX_ENTRIES {
                break;
            }
        }
    }
    out.sort_by(|a, b| {
        b.directory
            .cmp(&a.directory)
            .then_with(|| a.relative_path.cmp(&b.relative_path))
    });
    out
}

fn fuzzy(text: &str, q: &str) -> Option<i64> {
    if text.is_empty() {
        return None;
    }
    let (tl, ql) = (text.chars().count() as i64, q.chars().count() as i64);
    if text.starts_with(q) {
        return Some(tl - ql);
    }
    if let Some(i) = text.find(q) {
        return Some(100 + text[..i].chars().count() as i64);
    }
    let tc: Vec<char> = text.chars().collect();
    let (mut score, mut start) = (200i64, 0usize);
    for c in q.chars() {
        let i = tc[start..].iter().position(|x| *x == c)? + start;
        score += (i - start) as i64;
        start = i + 1;
    }
    Some(score + tl - ql)
}

pub fn score(e: &Entry, q: &str) -> Option<i64> {
    let q = q.trim().to_lowercase();
    if q.is_empty() {
        return Some(0);
    }
    let name = fuzzy(&e.name.to_lowercase(), &q);
    let rel = fuzzy(&e.relative_path.to_lowercase(), &q);
    let path = fuzzy(&e.path.to_lowercase(), &q);
    let kw = [rel.map(|s| s + 300), path.map(|s| s + 300)]
        .into_iter()
        .flatten()
        .min();
    [name, rel.map(|s| s + 25), kw].into_iter().flatten().min()
}

pub fn search(index: &[Entry], query: &str, limit: usize) -> Vec<Entry> {
    let limit = limit.min(DISPLAY_CAP);
    if query.trim().is_empty() {
        // default order: files first, stable
        let mut v: Vec<&Entry> = index.iter().collect();
        v.sort_by_key(|e| e.directory as u8);
        return v.into_iter().take(limit).cloned().collect();
    }
    let mut hits: Vec<(i64, usize, &Entry)> = index
        .iter()
        .enumerate()
        .filter_map(|(i, e)| score(e, query).map(|s| (s, i, e)))
        .collect();
    hits.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then(a.1.cmp(&b.1))
            .then_with(|| a.2.name.cmp(&b.2.name))
    });
    hits.into_iter().take(limit).map(|h| h.2.clone()).collect()
}

#[derive(Default)]
pub struct IndexCache {
    m: HashMap<String, (Instant, Vec<Entry>)>,
}

impl IndexCache {
    pub fn get(&mut self, key: &str, root: &Path, refresh: bool, now: Instant) -> &[Entry] {
        self.m
            .retain(|_, (at, _)| now.duration_since(*at) < INDEX_TTL);
        if refresh || !self.m.contains_key(key) {
            self.m.insert(key.to_string(), (now, scan(root)));
        }
        &self.m[key].1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(
            format!(
                "reev-fs-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            )
            .replace(['(', ')'], ""),
        );
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("src/deep")).unwrap();
        fs::create_dir_all(d.join("node_modules/x")).unwrap();
        fs::create_dir_all(d.join(".git")).unwrap();
        fs::create_dir_all(d.join("cmake-build-debug")).unwrap();
        for f in [
            "src/main.rs",
            "src/deep/mainframe.rs",
            "README.md",
            "node_modules/x/main.js",
            ".git/config",
            "cmake-build-debug/a",
        ] {
            fs::write(d.join(f), "x").unwrap();
        }
        d
    }

    #[test]
    fn scan_ignores_builtin_dirs_and_sorts_dirs_first() {
        let d = tmp();
        let idx = scan(&d);
        let rels: Vec<_> = idx.iter().map(|e| e.relative_path.as_str()).collect();
        assert_eq!(
            rels,
            [
                "src",
                "src/deep",
                "README.md",
                "src/deep/mainframe.rs",
                "src/main.rs"
            ]
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn scorer_matches_original_tiers() {
        let e = |n: &str, r: &str| Entry {
            name: n.into(),
            path: format!("/w/{r}"),
            relative_path: r.into(),
            directory: false,
        };
        assert_eq!(fuzzy("main.rs", "main"), Some(3)); // prefix: len - qlen
        assert_eq!(fuzzy("a_main.rs", "main"), Some(102)); // substring: 100 + idx
        assert_eq!(fuzzy("m_a_i_n", "main"), Some(200 + 0 + 1 + 1 + 1 + 3)); // subsequence
        assert_eq!(fuzzy("abc", "xyz"), None);
        // name prefix beats path-only match
        assert!(
            score(&e("main.rs", "src/main.rs"), "main") < score(&e("x.rs", "main/x.rs"), "main")
        );
        // keyword tier: query spans directory segments
        assert!(score(&e("c.rs", "a/b/c.rs"), "abc").is_some());
        assert_eq!(score(&e("c.rs", "a/b/c.rs"), "  "), Some(0));
    }

    #[test]
    fn search_ranks_caps_and_default_order() {
        let d = tmp();
        let idx = scan(&d);
        let r = search(&idx, "main", 10);
        assert_eq!(r[0].relative_path, "src/main.rs");
        assert_eq!(r[1].relative_path, "src/deep/mainframe.rs");
        assert_eq!(search(&idx, "main", 1).len(), 1);
        assert!(
            search(&idx, "", 100)
                .first()
                .map_or(false, |e| !e.directory),
            "files first on empty query"
        );
        assert!(search(&idx, "zzz", 10).is_empty());
        let mut big = vec![];
        for i in 0..1500 {
            big.push(Entry {
                name: format!("f{i}"),
                path: format!("/f{i}"),
                relative_path: format!("f{i}"),
                directory: false,
            });
        }
        assert_eq!(search(&big, "f", 5000).len(), DISPLAY_CAP);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn cache_ttl_and_refresh() {
        let d = tmp();
        let mut c = IndexCache::default();
        let t = Instant::now();
        let n = c.get("k", &d, false, t).len();
        fs::write(d.join("new.txt"), "x").unwrap();
        assert_eq!(c.get("k", &d, false, t).len(), n, "cached");
        assert_eq!(c.get("k", &d, true, t).len(), n + 1, "refresh rescans");
        fs::write(d.join("new2.txt"), "x").unwrap();
        assert_eq!(
            c.get("k", &d, false, t + INDEX_TTL).len(),
            n + 2,
            "TTL expiry rescans"
        );
        let _ = fs::remove_dir_all(&d);
    }
}
