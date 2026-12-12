//! Pure-Rust git backend (gitoxide), compiled only when the `gix` feature is on.
//!
//! That feature is declared in Cargo.toml and enabled by no build in this repository, and it cannot be
//! built at the pinned toolchain (gix 0.91 needs rustc 1.95; the project pins 1.90). So in every
//! artifact this repository produces the git paths run through gitx.rs, and a device with no git binary
//! falls back to the manifest backend. Android therefore does NOT get git-tree captures today: a file
//! changed by a bash command is listed in review with no pre-image, so it cannot be previewed or
//! rewound. This module is the code that would fix that, not evidence that it is fixed.
//!
//! Same contract as the CLI plumbing in gitx.rs: never touches the user's index, branches or work tree.
use crate::gitx::Raw;
use crate::{Error, Result};
use gix::bstr::{BString, ByteSlice};
use gix::object::tree::EntryKind;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

fn e<T: std::fmt::Display>(x: T) -> Error {
    Error::Git(format!("gix: {x}"))
}

fn open(ws: &Path) -> Result<(gix::Repository, PathBuf)> {
    let ws = ws.canonicalize().map_err(e)?;
    let repo = gix::discover(&ws).map_err(e)?;
    let wd = repo.workdir().ok_or_else(|| e("bare repository"))?.canonicalize().map_err(e)?;
    Ok((repo, wd))
}

pub(crate) fn detect(ws: &Path) -> bool {
    open(ws).is_ok()
}

pub(crate) fn head(ws: &Path) -> Option<String> {
    let (repo, _) = open(ws).ok()?;
    repo.head_id().ok().map(|i| i.to_string())
}

pub(crate) fn anchor(ws: &Path, refname: &str, oid: &str) -> Result<()> {
    let (repo, _) = open(ws)?;
    let id = gix::ObjectId::from_hex(oid.as_bytes()).map_err(e)?;
    repo.reference(refname, id, gix::refs::transaction::PreviousValue::Any, "reev turn anchor").map_err(e)?;
    Ok(())
}

pub(crate) fn drop_ref(ws: &Path, refname: &str) {
    if let Ok((repo, _)) = open(ws) {
        if let Ok(r) = repo.find_reference(refname) {
            let _ = r.delete();
        }
    }
}

/// Stat cache entry kept between captures: path -> (size, mtime ns, ctime ns, kind, oid).
#[derive(Clone)]
struct CEnt {
    size: u64,
    mtime: u128,
    ctime: u128,
    kind: u8, // 0 blob, 1 exec, 2 link
    oid: String,
}

fn load_cache(p: &Path) -> HashMap<String, CEnt> {
    let mut m = HashMap::new();
    let Ok(s) = std::fs::read_to_string(p) else { return m };
    for l in s.lines() {
        let f: Vec<&str> = l.splitn(6, '\t').collect();
        if f.len() != 6 {
            continue;
        }
        let (Ok(size), Ok(mtime), Ok(ctime), Ok(kind)) = (f[0].parse(), f[1].parse(), f[2].parse(), f[3].parse()) else { continue };
        m.insert(f[5].to_string(), CEnt { size, mtime, ctime, kind, oid: f[4].to_string() });
    }
    m
}

fn save_cache(p: &Path, m: &HashMap<String, CEnt>) {
    let mut s = String::new();
    for (k, v) in m {
        if k.contains(['\t', '\n']) {
            continue;
        }
        s.push_str(&format!("{}\t{}\t{}\t{}\t{}\t{}\n", v.size, v.mtime, v.ctime, v.kind, v.oid, k));
    }
    let tmp = p.with_extension(format!("tmp{}", std::process::id()));
    if std::fs::write(&tmp, s).is_ok() {
        let _ = std::fs::rename(&tmp, p);
    }
}

#[cfg(unix)]
fn times(md: &std::fs::Metadata) -> (u128, u128, bool) {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let m = md.mtime() as i128 * 1_000_000_000 + md.mtime_nsec() as i128;
    let c = md.ctime() as i128 * 1_000_000_000 + md.ctime_nsec() as i128;
    (m.max(0) as u128, c.max(0) as u128, md.permissions().mode() & 0o111 != 0)
}
#[cfg(not(unix))]
fn times(md: &std::fs::Metadata) -> (u128, u128, bool) {
    let m = md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
    (m, m, false)
}

fn kind_entry(k: u8) -> EntryKind {
    match k {
        1 => EntryKind::BlobExecutable,
        2 => EntryKind::Link,
        _ => EntryKind::Blob,
    }
}

/// Freeze the workspace scope into a tree object (same tree oid as `git add -A` + `write-tree`).
/// Unchanged files (matching the user's index stat data or the sidecar cache in `tmp_dir`) are not re-read.
pub(crate) fn capture_tree(ws: &Path, tmp_dir: &Path) -> Result<String> {
    let (repo, workdir) = open(ws)?;
    let ws = ws.canonicalize().map_err(e)?;
    let index = repo.index_or_empty().map_err(e)?;
    let idx_secs = index.timestamp().unix_seconds();
    let _ = std::fs::create_dir_all(tmp_dir);
    let cache_path = tmp_dir.join("gix-stat-cache");
    let old = load_cache(&cache_path);
    let mut fresh: HashMap<String, CEnt> = HashMap::new();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let mut excl = repo.excludes(&index, None, gix::worktree::stack::state::ignore::Source::WorktreeThenIdMappingIfNotSkipped).map_err(e)?;
    let mut editor = repo.edit_tree(gix::ObjectId::empty_tree(repo.object_hash())).map_err(e)?;
    let mut done: HashSet<BString> = Default::default();
    let mut stack = vec![ws.clone()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for ent in rd.flatten() {
            let abs = ent.path();
            let Ok(rel) = abs.strip_prefix(&workdir) else { continue };
            if rel.file_name().map(|n| n == ".git").unwrap_or(false) {
                continue;
            }
            let Ok(ft) = ent.file_type() else { continue };
            let is_dir = ft.is_dir();
            let ignored = excl.at_path(rel, Some(if is_dir { gix::index::entry::Mode::DIR } else { gix::index::entry::Mode::FILE })).map_err(e)?.is_excluded();
            if is_dir {
                if !ignored {
                    stack.push(abs);
                }
                continue;
            }
            let rel_b: BString = gix::path::into_bstr(rel).map_err(e)?.into_owned();
            let tracked = index.entry_by_path(rel_b.as_bstr());
            if ignored && tracked.is_none() {
                continue;
            }
            add_file(&repo, &mut editor, &abs, rel_b.as_bstr(), &ft, tracked, idx_secs, &old, &mut fresh, now)?;
            done.insert(rel_b);
        }
    }
    // tracked files that were skipped (ignored dirs, or outside the scope) stay in the tree like `git add -A` keeps them
    let prefix = ws.strip_prefix(&workdir).unwrap_or(Path::new("")).to_path_buf();
    for ent in index.entries() {
        let p = ent.path(&index);
        if done.contains(p) {
            continue;
        }
        let Ok(pp) = gix::path::from_bstr(p) else { continue };
        if pp.starts_with(&prefix) {
            let abs = workdir.join(&*pp);
            if let Ok(md) = std::fs::symlink_metadata(&abs) {
                if !md.is_dir() {
                    add_file(&repo, &mut editor, &abs, p, &md.file_type(), Some(ent), idx_secs, &old, &mut fresh, now)?;
                }
            }
        } else {
            let kind = if ent.mode == gix::index::entry::Mode::COMMIT {
                EntryKind::Commit
            } else if ent.mode == gix::index::entry::Mode::SYMLINK {
                EntryKind::Link
            } else if ent.mode == gix::index::entry::Mode::FILE_EXECUTABLE {
                EntryKind::BlobExecutable
            } else {
                EntryKind::Blob
            };
            editor.upsert(p.to_str_lossy().as_ref(), kind, ent.id).map_err(e)?;
        }
    }
    let id = editor.write().map_err(e)?;
    save_cache(&cache_path, &fresh);
    Ok(id.to_string())
}

#[allow(clippy::too_many_arguments)]
fn add_file(
    repo: &gix::Repository,
    ed: &mut gix::object::tree::Editor<'_>,
    abs: &Path,
    rel: &gix::bstr::BStr,
    ft: &std::fs::FileType,
    tracked: Option<&gix::index::Entry>,
    idx_secs: i64,
    old: &HashMap<String, CEnt>,
    fresh: &mut HashMap<String, CEnt>,
    now: u128,
) -> Result<()> {
    let md = std::fs::symlink_metadata(abs).map_err(e)?;
    let (mtime, ctime, exec) = times(&md);
    let size = md.len();
    let kind: u8 = if ft.is_symlink() { 2 } else if exec { 1 } else { 0 };
    let key = rel.to_str_lossy().to_string();
    // 1. sidecar cache hit (verified against the object database)
    if let Some(c) = old.get(&key) {
        if c.size == size && c.mtime == mtime && c.ctime == ctime && c.kind == kind {
            if let Ok(id) = gix::ObjectId::from_hex(c.oid.as_bytes()) {
                if repo.has_object(id) {
                    ed.upsert(key.as_str(), kind_entry(kind), id).map_err(e)?;
                    fresh.insert(key, c.clone());
                    return Ok(());
                }
            }
        }
    }
    // 2. the user's index stat data (git's own racy rule: mtime must be older than the index file)
    if let Some(t) = tracked {
        let s = t.stat;
        let (ms, mn) = ((mtime / 1_000_000_000) as i64, (mtime % 1_000_000_000) as u32);
        if !ft.is_symlink() && s.size as u64 == (size & 0xffff_ffff) && s.mtime.secs as i64 == ms && s.mtime.nsecs == mn && ms < idx_secs && (t.mode == gix::index::entry::Mode::FILE) != exec && repo.has_object(t.id) {
            ed.upsert(key.as_str(), kind_entry(kind), t.id).map_err(e)?;
            fresh.insert(key, CEnt { size, mtime, ctime, kind, oid: t.id.to_string() });
            return Ok(());
        }
    }
    let id = if ft.is_symlink() {
        let t = std::fs::read_link(abs).map_err(e)?;
        repo.write_blob(gix::path::into_bstr(t.as_path()).map_err(e)?.as_bytes()).map_err(e)?.detach()
    } else {
        let bytes = std::fs::read(abs).map_err(e)?;
        repo.write_blob(&bytes).map_err(e)?.detach()
    };
    ed.upsert(key.as_str(), kind_entry(kind), id).map_err(e)?;
    // do not cache files modified within the last 2 s (racy)
    if now.saturating_sub(mtime) > 2_000_000_000 {
        fresh.insert(key, CEnt { size, mtime, ctime, kind, oid: id.to_string() });
    }
    Ok(())
}

fn mode_str(m: gix::object::tree::EntryMode) -> String {
    format!("{:06o}", m.value())
}

/// Changes between two trees under the workspace directory, paths relative to it. No rename detection.
pub(crate) fn diff_raw(ws: &Path, a: &str, b: &str) -> Result<Vec<Raw>> {
    let (repo, workdir) = open(ws)?;
    let ws = ws.canonicalize().map_err(e)?;
    let prefix = ws.strip_prefix(&workdir).ok().map(|p| p.to_string_lossy().replace('\\', "/")).filter(|p| !p.is_empty());
    let ta = repo.find_tree(gix::ObjectId::from_hex(a.as_bytes()).map_err(e)?).map_err(e)?;
    let tb = repo.find_tree(gix::ObjectId::from_hex(b.as_bytes()).map_err(e)?).map_err(e)?;
    let mut opts = gix::diff::Options::default();
    opts.track_rewrites(None);
    let changes = repo.diff_tree_to_tree(Some(&ta), Some(&tb), Some(opts)).map_err(e)?;
    let zero = "0".repeat(40);
    let mut out = vec![];
    for c in changes {
        use gix::object::tree::diff::ChangeDetached as C;
        let (status, loc, om, nm, oo, no) = match c {
            C::Addition { location, entry_mode, id, .. } => ('A', location, "000000".to_string(), mode_str(entry_mode), zero.clone(), id.to_string()),
            C::Deletion { location, entry_mode, id, .. } => ('D', location, mode_str(entry_mode), "000000".to_string(), id.to_string(), zero.clone()),
            C::Modification { location, previous_entry_mode, entry_mode, previous_id, id, .. } => ('M', location, mode_str(previous_entry_mode), mode_str(entry_mode), previous_id.to_string(), id.to_string()),
            _ => continue,
        };
        let m = if status == 'D' { &om } else { &nm };
        if m.starts_with("04") || m.starts_with("4") && m.len() < 6 {
            continue; // tree entries
        }
        let path = loc.to_string();
        let path = match &prefix {
            Some(p) => match path.strip_prefix(&format!("{p}/")) {
                Some(r) => r.to_string(),
                None => continue,
            },
            None => path,
        };
        out.push(Raw { status, path, old_oid: oo, new_oid: no, old_mode: om, new_mode: nm });
    }
    out.sort_by(|x, y| x.path.cmp(&y.path));
    Ok(out)
}

pub(crate) fn names_between(ws: &Path, a: &str, b: &str) -> Result<HashSet<String>> {
    Ok(diff_raw(ws, a, b)?.into_iter().map(|r| r.path).collect())
}

pub(crate) enum G {
    Bytes(Vec<u8>),
    TooLarge,
    Missing,
}

pub(crate) struct Reader {
    repo: gix::Repository,
}
impl Reader {
    pub fn open(ws: &Path) -> Result<Self> {
        Ok(Self { repo: open(ws)?.0 })
    }
    pub fn get(&mut self, oid: &str, max: u64) -> G {
        let Ok(id) = gix::ObjectId::from_hex(oid.as_bytes()) else { return G::Missing };
        match self.repo.find_header(id) {
            Ok(h) if h.size() > max => return G::TooLarge,
            Ok(_) => {}
            Err(_) => return G::Missing,
        }
        match self.repo.find_blob(id) {
            Ok(b) => G::Bytes(b.data.clone()),
            Err(_) => G::Missing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn git(ws: &Path, args: &[&str]) -> String {
        let o = Command::new("git").arg("-C").arg(ws).args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(args).output().unwrap();
        String::from_utf8_lossy(&o.stdout).trim().to_string()
    }
    fn cli_tree(ws: &Path) -> String {
        let idx = ws.join(".git/test-index");
        let run = |a: &[&str]| Command::new("git").arg("-C").arg(ws).args(a).env("GIT_INDEX_FILE", &idx).output().unwrap();
        let _ = std::fs::copy(ws.join(".git/index"), &idx);
        run(&["add", "-A", "--", "."]);
        String::from_utf8_lossy(&run(&["write-tree"]).stdout).trim().to_string()
    }
    fn setup() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let w = d.path();
        git(w, &["init", "-q"]);
        std::fs::write(w.join(".gitignore"), "ignored/\n*.log\n").unwrap();
        std::fs::create_dir_all(w.join("src/deep")).unwrap();
        std::fs::create_dir_all(w.join("ignored")).unwrap();
        std::fs::write(w.join("a.txt"), "one\n").unwrap();
        std::fs::write(w.join("src/deep/b.rs"), "fn b(){}\n").unwrap();
        std::fs::write(w.join("ignored/x"), "x").unwrap();
        std::fs::write(w.join("t.log"), "log").unwrap();
        git(w, &["add", "-A"]);
        git(w, &["commit", "-qm", "init"]);
        d
    }

    #[test]
    fn tree_matches_cli_and_diff_is_relative() {
        let d = setup();
        let w = d.path();
        let tmp = w.join(".git/reev-tmp");
        let t0 = capture_tree(w, &tmp).unwrap();
        assert_eq!(t0, cli_tree(w));
        std::fs::write(w.join("a.txt"), "two\n").unwrap();
        std::fs::write(w.join("new.txt"), "n").unwrap();
        std::fs::remove_file(w.join("src/deep/b.rs")).unwrap();
        std::fs::write(w.join("ignored/y"), "y").unwrap();
        let t1 = capture_tree(w, &tmp).unwrap();
        assert_eq!(t1, cli_tree(w));
        let r = diff_raw(w, &t0, &t1).unwrap();
        let got: Vec<(char, &str)> = r.iter().map(|x| (x.status, x.path.as_str())).collect();
        let mut want = vec![('M', "a.txt"), ('D', "src/deep/b.rs"), ('A', "new.txt")];
        want.sort_by(|a, b| a.1.cmp(b.1));
        assert_eq!(got, want);
        let cli = git(w, &["diff-tree", "-r", "--raw", "--no-abbrev", "--no-renames", &t0, &t1]);
        for x in &r {
            assert!(cli.contains(&x.old_oid) && cli.contains(&x.new_oid) && cli.contains(&x.path), "{x:?}");
        }
        // scoped diff
        let sub = w.join("src");
        let rs = diff_raw(&sub, &t0, &t1).unwrap();
        assert_eq!(rs.len(), 1);
        assert_eq!(rs[0].path, "deep/b.rs");
        // sidecar cache is written and a re-capture of an unchanged tree gives the same oid
        assert!(tmp.join("gix-stat-cache").exists());
        assert_eq!(capture_tree(w, &tmp).unwrap(), t1);
    }

    #[test]
    fn cache_detects_same_size_same_mtime_edit_only_when_racy_free() {
        let d = setup();
        let w = d.path();
        let tmp = w.join(".git/reev-tmp");
        capture_tree(w, &tmp).unwrap();
        // change content, keep size; mtime moves, so the cache must not be reused
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(w.join("a.txt"), "uno\n").unwrap();
        assert_eq!(capture_tree(w, &tmp).unwrap(), cli_tree(w));
    }

    #[test]
    fn anchor_head_and_blob_reader() {
        let d = setup();
        let w = d.path();
        let t = capture_tree(w, &w.join(".git/reev-tmp")).unwrap();
        anchor(w, "refs/reev/turns/abc/start", &t).unwrap();
        assert_eq!(git(w, &["rev-parse", "refs/reev/turns/abc/start"]), t);
        drop_ref(w, "refs/reev/turns/abc/start");
        assert_eq!(git(w, &["rev-parse", "--verify", "-q", "refs/reev/turns/abc/start"]), "");
        assert_eq!(head(w).unwrap(), git(w, &["rev-parse", "HEAD"]));
        let oid = git(w, &["rev-parse", "HEAD:a.txt"]);
        let mut r = Reader::open(w).unwrap();
        assert!(matches!(r.get(&oid, 100), G::Bytes(b) if b == b"one\n"));
        assert!(matches!(r.get(&oid, 1), G::TooLarge));
        assert!(matches!(r.get(&"0".repeat(40), 10), G::Missing));
    }

    #[test]
    fn unborn_repo_and_non_repo() {
        let d = tempfile::tempdir().unwrap();
        assert!(!detect(d.path()));
        git(d.path(), &["init", "-q"]);
        std::fs::write(d.path().join("f"), "x").unwrap();
        assert!(detect(d.path()));
        assert!(head(d.path()).is_none());
        assert_eq!(capture_tree(d.path(), &d.path().join(".git/t")).unwrap(), cli_tree(d.path()));
    }

    #[test]
    #[ignore]
    fn bench_20k() {
        let d = tempfile::tempdir().unwrap();
        let w = d.path();
        git(w, &["init", "-q"]);
        for i in 0..20000 {
            let p = w.join(format!("d{}", i % 200));
            std::fs::create_dir_all(&p).unwrap();
            std::fs::write(p.join(format!("f{i}.txt")), format!("content {i}\n").repeat(20)).unwrap();
        }
        std::thread::sleep(std::time::Duration::from_secs(3));
        let tmp = w.join(".git/reev-tmp");
        for label in ["cold", "warm (sidecar)", "warm"] {
            let t = std::time::Instant::now();
            let id = capture_tree(w, &tmp).unwrap();
            println!("gix {label}: {:?} {id}", t.elapsed());
        }
        std::fs::write(w.join("d1/f1.txt"), "changed").unwrap();
        let t = std::time::Instant::now();
        capture_tree(w, &tmp).unwrap();
        println!("gix 1 changed: {:?}", t.elapsed());
        let t = std::time::Instant::now();
        println!("cli {} {:?}", cli_tree(w), t.elapsed());
    }
}
