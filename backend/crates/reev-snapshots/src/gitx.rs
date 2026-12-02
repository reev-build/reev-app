//! Thin git plumbing used for "temp tree" captures. Never touches the user's index, branches or
//! working tree: a copy of the index is used via GIT_INDEX_FILE, and trees are anchored under
//! `refs/reev/turns/...` (not visible as branches or tags).
use crate::{Error, Result};
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

pub(crate) const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

#[cfg(feature = "gix")]
use crate::gixb;

fn base(ws: &Path) -> Command {
    let mut c = Command::new("git");
    c.arg("-C").arg(ws).args(["-c", "core.quotepath=false", "-c", "gc.auto=0", "-c", "core.fsmonitor=false"]);
    c.env("GIT_OPTIONAL_LOCKS", "0").env("GIT_TERMINAL_PROMPT", "0").env("LC_ALL", "C");
    c
}

fn run(ws: &Path, args: &[&str], index: Option<&Path>) -> Result<std::process::Output> {
    let mut c = base(ws);
    c.args(args);
    if let Some(i) = index {
        c.env("GIT_INDEX_FILE", i);
    }
    c.output().map_err(|e| Error::Git(format!("cannot run git: {e}")))
}

fn ok_stdout(ws: &Path, args: &[&str], index: Option<&Path>) -> Result<Vec<u8>> {
    let o = run(ws, args, index)?;
    if !o.status.success() {
        return Err(Error::Git(format!("git {} failed: {}", args.first().unwrap_or(&""), String::from_utf8_lossy(&o.stderr).trim())));
    }
    Ok(o.stdout)
}

/// True when git runs and `ws` is inside a work tree.
pub(crate) fn detect(ws: &Path) -> bool {
    #[cfg(feature = "gix")]
    if gixb::detect(ws) {
        return true;
    }
    run(ws, &["rev-parse", "--is-inside-work-tree"], None).map(|o| o.status.success() && o.stdout.starts_with(b"true")).unwrap_or(false)
}

pub(crate) fn head(ws: &Path) -> Option<String> {
    #[cfg(feature = "gix")]
    if gixb::detect(ws) {
        return gixb::head(ws);
    }
    let o = run(ws, &["rev-parse", "--verify", "-q", "HEAD"], None).ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|s| !s.is_empty())
}

/// Freeze the live workspace scope (everything under `ws`, honouring .gitignore) into a tree object.
pub(crate) fn capture_tree(ws: &Path, tmp_dir: &Path) -> Result<String> {
    #[cfg(feature = "gix")]
    if let Ok(t) = gixb::capture_tree(ws, tmp_dir) {
        return Ok(t);
    }
    std::fs::create_dir_all(tmp_dir)?;
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let idx: PathBuf = tmp_dir.join(format!("tindex-{}-{nanos}", std::process::id()));
    let res = (|| -> Result<String> {
        // prime with the user's index (stat cache => fast), else HEAD, else empty
        let mut primed = false;
        if let Ok(p) = ok_stdout(ws, &["rev-parse", "--git-path", "index"], None) {
            let rel = String::from_utf8_lossy(&p).trim().to_string();
            if !rel.is_empty() {
                let src = if Path::new(&rel).is_absolute() { PathBuf::from(&rel) } else { ws.join(&rel) };
                primed = std::fs::copy(&src, &idx).is_ok();
            }
        }
        if !primed {
            let _ = run(ws, &["read-tree", "HEAD"], Some(&idx));
        }
        ok_stdout(ws, &["add", "-A", "--", "."], Some(&idx))?;
        let t = ok_stdout(ws, &["write-tree"], Some(&idx))?;
        Ok(String::from_utf8_lossy(&t).trim().to_string())
    })();
    let _ = std::fs::remove_file(&idx);
    let _ = std::fs::remove_file(idx.with_extension("lock"));
    res
}

pub(crate) fn anchor(ws: &Path, refname: &str, oid: &str) -> Result<()> {
    #[cfg(feature = "gix")]
    if gixb::anchor(ws, refname, oid).is_ok() {
        return Ok(());
    }
    ok_stdout(ws, &["update-ref", refname, oid], None).map(|_| ())
}
pub(crate) fn drop_ref(ws: &Path, refname: &str) {
    #[cfg(feature = "gix")]
    gixb::drop_ref(ws, refname);
    let _ = run(ws, &["update-ref", "-d", refname], None);
}

#[derive(Debug, Clone)]
pub(crate) struct Raw {
    pub status: char,
    pub path: String,
    pub old_oid: String,
    pub new_oid: String,
    pub old_mode: String,
    pub new_mode: String,
}

/// Changes between two trees, limited to the workspace directory, paths relative to it. No rename detection.
pub(crate) fn diff_raw(ws: &Path, a: &str, b: &str) -> Result<Vec<Raw>> {
    #[cfg(feature = "gix")]
    if let Ok(v) = gixb::diff_raw(ws, a, b) {
        return Ok(v);
    }
    let out = ok_stdout(ws, &["diff-tree", "-r", "--raw", "-z", "--no-abbrev", "--no-renames", "--relative", a, b], None)?;
    let mut toks = out.split(|c| *c == 0).filter(|t| !t.is_empty());
    let mut v = vec![];
    while let Some(meta) = toks.next() {
        let meta = String::from_utf8_lossy(meta).to_string();
        let Some(path) = toks.next() else { break };
        let parts: Vec<&str> = meta.trim_start_matches(':').split(' ').collect();
        if parts.len() < 5 {
            continue;
        }
        v.push(Raw {
            old_mode: parts[0].into(),
            new_mode: parts[1].into(),
            old_oid: parts[2].into(),
            new_oid: parts[3].into(),
            status: parts[4].chars().next().unwrap_or('M'),
            path: String::from_utf8_lossy(path).to_string(),
        });
    }
    Ok(v)
}

pub(crate) fn names_between(ws: &Path, a: &str, b: &str) -> Result<HashSet<String>> {
    #[cfg(feature = "gix")]
    if let Ok(v) = gixb::names_between(ws, a, b) {
        return Ok(v);
    }
    let out = ok_stdout(ws, &["diff-tree", "-r", "--name-only", "-z", "--no-renames", "--relative", a, b], None)?;
    Ok(out.split(|c| *c == 0).filter(|t| !t.is_empty()).map(|t| String::from_utf8_lossy(t).to_string()).collect())
}

pub(crate) enum Blob {
    Bytes(Vec<u8>),
    TooLarge,
    Missing,
}

/// One long-lived `git cat-file --batch`.
pub(crate) struct CatFile {
    #[cfg(feature = "gix")]
    native: Option<gixb::Reader>,
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    stdout: Option<BufReader<ChildStdout>>,
}
impl CatFile {
    pub fn spawn(ws: &Path) -> Result<Self> {
        #[cfg(feature = "gix")]
        if let Ok(r) = gixb::Reader::open(ws) {
            return Ok(Self { native: Some(r), child: None, stdin: None, stdout: None });
        }
        let mut c = base(ws);
        let mut child = c.args(["cat-file", "--batch"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| Error::Git(format!("cannot run git: {e}")))?;
        let stdin = child.stdin.take().ok_or_else(|| Error::Git("no stdin".into()))?;
        let stdout = BufReader::new(child.stdout.take().ok_or_else(|| Error::Git("no stdout".into()))?);
        Ok(Self {
            #[cfg(feature = "gix")]
            native: None,
            child: Some(child),
            stdin: Some(stdin),
            stdout: Some(stdout),
        })
    }
    /// Bytes of `oid`, or TooLarge (content is read and discarded to keep the stream in sync) above `max`.
    pub fn get(&mut self, oid: &str, max: u64) -> Result<Blob> {
        #[cfg(feature = "gix")]
        if let Some(n) = self.native.as_mut() {
            return Ok(match n.get(oid, max) {
                gixb::G::Bytes(b) => Blob::Bytes(b),
                gixb::G::TooLarge => Blob::TooLarge,
                gixb::G::Missing => Blob::Missing,
            });
        }
        let (Some(sin), Some(sout)) = (self.stdin.as_mut(), self.stdout.as_mut()) else { return Ok(Blob::Missing) };
        if !oid.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Ok(Blob::Missing);
        }
        writeln!(sin, "{oid}")?;
        sin.flush()?;
        let mut line = String::new();
        sout.read_line(&mut line)?;
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() == 2 && f[1] == "missing" {
            return Ok(Blob::Missing);
        }
        if f.len() != 3 {
            return Err(Error::Git(format!("unexpected cat-file reply: {line:?}")));
        }
        let size: u64 = f[2].parse().map_err(|_| Error::Git("bad size".into()))?;
        if size > max {
            std::io::copy(&mut (&mut *sout).take(size + 1), &mut std::io::sink())?;
            return Ok(Blob::TooLarge);
        }
        let mut buf = vec![0u8; size as usize];
        sout.read_exact(&mut buf)?;
        let mut nl = [0u8; 1];
        sout.read_exact(&mut nl)?;
        Ok(Blob::Bytes(buf))
    }
}
impl Drop for CatFile {
    fn drop(&mut self) {
        if let Some(c) = self.child.as_mut() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}
