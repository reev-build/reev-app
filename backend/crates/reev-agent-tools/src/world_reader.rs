//! The workflow actors' world reads (`files.*`, `git.*`, `world.run`), scoped to the run's cwd plus the app's files
//! dir (feature `run-host`). Read only: `world.run` (commands) is refused on this build.
//!
//! Op shapes (the script facade passes its arguments through as a list):
//! * `glob(pattern)` -> sorted relative paths (capped).
//! * `read(path)` -> the file's text (UTF-8, at most 1 MiB).
//! * `grep(pattern, glob?)` -> `[{path, line, text}]` (regex, capped; optional glob filter on the relative path).
//! * `git-status()`, `git-diff(ref?)`, `git-log(count?)`, `git-changed-files()` -> run the `git` binary in the cwd
//!   (read-only subcommands); an error when git is not installed.
//! A path outside the cwd and the files dir is refused.
use crate::glob;
use ignore::WalkBuilder;
use reev_workflow::actor_driver::WorldReader;
use reev_workflow::engine::WorldOutcome;
use reev_workflow::errors::{ErrorCode, WorkflowError};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

const MAX_FILE_BYTES: u64 = 1 << 20;
const MAX_GLOB: usize = 5_000;
const MAX_GREP: usize = 2_000;
const MAX_GIT_BYTES: usize = 1 << 20;

pub struct FsWorldReader {
    cwd: PathBuf,
    roots: Vec<PathBuf>,
}

impl FsWorldReader {
    /// `cwd`: the run's working directory (falls back to `files_dir`); `files_dir`: the app's files dir.
    pub fn new(cwd: Option<&str>, files_dir: &Path) -> Self {
        let cwd = cwd.map(PathBuf::from).unwrap_or_else(|| files_dir.to_path_buf());
        let canon = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        let roots = vec![canon(&cwd), canon(files_dir)];
        Self { cwd, roots }
    }

    fn inside(&self, p: &Path) -> bool {
        self.roots.iter().any(|r| p.starts_with(r))
    }

    fn resolve(&self, p: &str) -> Result<PathBuf, String> {
        let joined = if Path::new(p).is_absolute() { PathBuf::from(p) } else { self.cwd.join(p) };
        let c = joined.canonicalize().map_err(|e| format!("{p}: {e}"))?;
        if self.inside(&c) {
            Ok(c)
        } else {
            Err(format!("{p}: outside the workspace"))
        }
    }

    fn walk(&self) -> impl Iterator<Item = (PathBuf, String)> {
        let base = self.cwd.clone();
        WalkBuilder::new(&self.cwd).build().flatten().filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false)).filter_map(move |e| {
            let rel = e.path().strip_prefix(&base).ok()?.to_string_lossy().replace('\\', "/");
            Some((e.path().to_path_buf(), rel))
        })
    }

    fn git(&self, args: &[&str]) -> Result<Value, String> {
        let out = Command::new("git").args(args).current_dir(&self.cwd).output().map_err(|e| format!("git is not available: {e}"))?;
        if !out.status.success() {
            return Err(format!("git {}: {}", args[0], String::from_utf8_lossy(&out.stderr).trim()));
        }
        let mut t = String::from_utf8_lossy(&out.stdout).into_owned();
        if t.len() > MAX_GIT_BYTES {
            let mut n = MAX_GIT_BYTES;
            while !t.is_char_boundary(n) {
                n -= 1;
            }
            t.truncate(n);
        }
        Ok(json!(t))
    }

    fn op(&self, op: &str, args: &[Value]) -> Result<Value, String> {
        let a0 = args.first().and_then(Value::as_str);
        match op {
            "glob" => {
                let pat = a0.ok_or("glob needs a pattern")?;
                let mut v: Vec<String> = self.walk().map(|(_, r)| r).filter(|r| glob::matches_path(pat, r)).take(MAX_GLOB).collect();
                v.sort();
                Ok(json!(v))
            }
            "read" => {
                let p = self.resolve(a0.ok_or("read needs a path")?)?;
                let meta = std::fs::metadata(&p).map_err(|e| e.to_string())?;
                if meta.len() > MAX_FILE_BYTES {
                    return Err(format!("{}: file is larger than 1 MiB", a0.unwrap_or("")));
                }
                Ok(json!(std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", a0.unwrap_or("")))?))
            }
            "grep" => {
                let re = regex::Regex::new(a0.ok_or("grep needs a pattern")?).map_err(|e| format!("bad pattern: {e}"))?;
                let filter = args.get(1).and_then(Value::as_str);
                let mut hits = vec![];
                'files: for (p, rel) in self.walk() {
                    if filter.map(|g| !glob::matches_path(g, &rel)).unwrap_or(false) {
                        continue;
                    }
                    if std::fs::metadata(&p).map(|m| m.len() > MAX_FILE_BYTES).unwrap_or(true) {
                        continue;
                    }
                    let Ok(text) = std::fs::read_to_string(&p) else { continue };
                    for (i, line) in text.lines().enumerate() {
                        if re.is_match(line) {
                            hits.push(json!({"path": rel, "line": i + 1, "text": line}));
                            if hits.len() >= MAX_GREP {
                                break 'files;
                            }
                        }
                    }
                }
                Ok(json!(hits))
            }
            "git-status" => self.git(&["status", "--porcelain"]),
            "git-diff" => match a0 {
                Some(r) if !r.starts_with('-') => self.git(&["diff", r]),
                Some(_) => Err("git-diff: the argument must be a ref".into()),
                None => self.git(&["diff"]),
            },
            "git-log" => {
                let n = args.first().and_then(Value::as_u64).unwrap_or(20).clamp(1, 200).to_string();
                self.git(&["log", "--oneline", "-n", &n])
            }
            "git-changed-files" => {
                let t = self.git(&["diff", "--name-only", "HEAD"])?;
                Ok(json!(t.as_str().unwrap_or("").lines().collect::<Vec<_>>()))
            }
            "run" => Err("world.run (running commands) is not available on this device build".into()),
            other => Err(format!("unknown world read: {other}")),
        }
    }
}

impl WorldReader for FsWorldReader {
    fn read(&self, op: &str, args: &[Value]) -> WorldOutcome {
        match self.op(op, args) {
            Ok(v) => WorldOutcome::Ok(v),
            // keep the reason visible to the script as a structured driver error
            Err(m) => WorldOutcome::Err(WorkflowError::new(ErrorCode::DriverError, format!("World read failed: {op}: {m}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rig() -> (tempfile_dir::Dir, FsWorldReader) {
        let d = tempfile_dir::Dir::new();
        std::fs::create_dir_all(d.path().join("src")).unwrap();
        std::fs::write(d.path().join("src/a.rs"), "fn main() {}\nlet needle = 1;\n").unwrap();
        std::fs::write(d.path().join("b.txt"), "hello").unwrap();
        let r = FsWorldReader::new(d.path().to_str(), d.path());
        (d, r)
    }

    mod tempfile_dir {
        pub struct Dir(std::path::PathBuf);
        impl Dir {
            pub fn new() -> Self {
                let p = std::env::temp_dir().join(format!("wr-{}-{:?}", std::process::id(), std::thread::current().id()));
                let _ = std::fs::remove_dir_all(&p);
                std::fs::create_dir_all(&p).unwrap();
                Dir(p)
            }
            pub fn path(&self) -> &std::path::Path {
                &self.0
            }
        }
        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
    }

    fn ok(o: WorldOutcome) -> Value {
        match o {
            WorldOutcome::Ok(v) => v,
            WorldOutcome::Err(e) => panic!("{}", e.message),
            WorldOutcome::Failed(m) => panic!("{m}"),
        }
    }

    #[test]
    fn glob_read_and_grep_work_inside_the_cwd() {
        let (_d, r) = rig();
        assert_eq!(ok(r.read("glob", &[json!("**/*.rs")])), json!(["src/a.rs"]));
        assert_eq!(ok(r.read("read", &[json!("b.txt")])), json!("hello"));
        assert_eq!(ok(r.read("grep", &[json!("needle")])), json!([{"path": "src/a.rs", "line": 2, "text": "let needle = 1;"}]));
        assert_eq!(ok(r.read("grep", &[json!("needle"), json!("*.txt")])), json!([]));
    }

    #[test]
    fn paths_outside_the_roots_commands_and_unknown_ops_are_refused() {
        let (_d, r) = rig();
        for (op, a) in [("read", json!("/etc/hostname")), ("read", json!("../../etc/hostname")), ("run", json!({"cmd": "ls"})), ("nope", json!(1))] {
            match r.read(op, &[a]) {
                WorldOutcome::Err(e) => assert!(e.message.starts_with(&format!("World read failed: {op}:")), "{}", e.message),
                _ => panic!("{op} must be refused"),
            }
        }
    }
}
