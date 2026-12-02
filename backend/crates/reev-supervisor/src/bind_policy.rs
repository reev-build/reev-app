//! Rootfs/proot bind policy (security R9). proot translates paths; it is NOT a sandbox, so everything bound into
//! the guest runs with the app uid. The policy decides what may be bound and refuses the rest:
//! * default binds: the workspace dir, `/dev` null/zero/random/urandom/tty, `/proc`; `/sys` is off;
//! * `/sdcard` (shared storage) is opt-in per workspace;
//! * the app private data dir (or any ancestor of it), and the token/credential files, are NEVER bound, not even
//!   through a caller-supplied extra bind or a workspace that contains them;
//! * proot has no read-only bind option, so `/proc` cannot be made read-only; it is bound only when `proc` is
//!   set, and `/sys` only on explicit opt-in. This is documented, not enforced, by the policy.
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct Bind {
    pub host: PathBuf,
    pub guest: PathBuf,
}

#[derive(Debug, Clone)]
pub struct BindPolicy {
    pub workspace: PathBuf,
    /// Opt-in per workspace (R9): shared storage is world-readable by other apps and large.
    pub allow_sdcard: bool,
    pub bind_proc: bool,
    /// Opt-in: `/sys`.
    pub bind_sys: bool,
    /// App private data dirs and credential files that must never be reachable from the guest.
    pub protected: Vec<PathBuf>,
    /// Caller-requested extra binds (each checked against `protected`).
    pub extra: Vec<Bind>,
}

#[derive(Debug, PartialEq)]
pub enum BindError {
    NotAbsolute(PathBuf),
    /// Names the protected path that the bind would expose.
    ExposesProtected { bind: PathBuf, protected: PathBuf },
}

impl std::fmt::Display for BindError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BindError::NotAbsolute(p) => write!(f, "bind path must be absolute: {}", p.display()),
            BindError::ExposesProtected { bind, protected } => write!(f, "bind {} would expose protected path {}", bind.display(), protected.display()),
        }
    }
}

/// Lexical normalization (no filesystem access): drops `.`, resolves `..`.
fn norm(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            c => out.push(c.as_os_str()),
        }
    }
    out
}

/// Resolve symlinks when the path exists so a link cannot smuggle a protected dir in; otherwise lexical.
fn resolve(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| norm(p))
}

impl BindPolicy {
    pub fn new(workspace: impl Into<PathBuf>) -> Self {
        Self { workspace: workspace.into(), allow_sdcard: false, bind_proc: true, bind_sys: false, protected: vec![], extra: vec![] }
    }

    /// A bind exposes a protected path when it IS it, contains it, or sits inside it. A workspace nested inside a
    /// private dir is fine only if it does not contain (or equal) any protected path.
    fn check(&self, host: &Path) -> Result<PathBuf, BindError> {
        if !host.is_absolute() {
            return Err(BindError::NotAbsolute(host.to_path_buf()));
        }
        let h = resolve(host);
        for p in &self.protected {
            let p = resolve(p);
            if p.starts_with(&h) || h == p {
                return Err(BindError::ExposesProtected { bind: h, protected: p });
            }
            // inside a protected directory that is a whole-tree secret (not the workspace's own parent)
            if h.starts_with(&p) && self.is_secret_tree(&p) {
                return Err(BindError::ExposesProtected { bind: h, protected: p });
            }
        }
        Ok(h)
    }

    /// Protected entries that are files, or directories reserved for secrets, expose everything beneath them.
    /// The app data root is not one of them: the workspace normally lives under it.
    fn is_secret_tree(&self, p: &Path) -> bool {
        p.is_file() || p.file_name().map_or(false, |n| matches!(n.to_str(), Some("credentials") | Some(".zcode") | Some("agent") | Some("keystore")))
    }

    /// The `-b host:guest` pairs, in order. Errors on the first bind that exposes something protected.
    pub fn binds(&self) -> Result<Vec<Bind>, BindError> {
        let mut out = vec![];
        let ws = self.check(&self.workspace)?;
        out.push(Bind { host: ws.clone(), guest: ws });
        for d in ["/dev/null", "/dev/zero", "/dev/random", "/dev/urandom", "/dev/tty"] {
            out.push(Bind { host: d.into(), guest: d.into() });
        }
        if self.bind_proc {
            out.push(Bind { host: "/proc".into(), guest: "/proc".into() });
        }
        if self.bind_sys {
            out.push(Bind { host: "/sys".into(), guest: "/sys".into() });
        }
        if self.allow_sdcard {
            for d in ["/sdcard", "/storage/emulated/0"] {
                if Path::new(d).exists() {
                    out.push(Bind { host: self.check(Path::new(d))?, guest: "/sdcard".into() });
                    break;
                }
            }
        }
        for b in &self.extra {
            let host = self.check(&b.host)?;
            out.push(Bind { host, guest: b.guest.clone() });
        }
        Ok(out)
    }

    /// proot argv fragment: `-b host:guest ...`.
    pub fn proot_args(&self) -> Result<Vec<String>, BindError> {
        Ok(self.binds()?.into_iter().flat_map(|b| ["-b".to_string(), format!("{}:{}", b.host.display(), b.guest.display())]).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(t: &Path) -> (BindPolicy, PathBuf) {
        let files = t.join("data/files");
        let ws = files.join("workspace");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::create_dir_all(files.join("agent")).unwrap();
        let tok = files.join("token");
        std::fs::write(&tok, "t").unwrap();
        let mut p = BindPolicy::new(&ws);
        p.protected = vec![files.join("agent"), tok, files.join(".zcode")];
        (p, files)
    }

    #[test]
    fn default_binds_workspace_only_no_sdcard_no_sys() {
        let t = tempfile::tempdir().unwrap();
        let (p, _) = policy(t.path());
        let b = p.binds().unwrap();
        let hosts: Vec<String> = b.iter().map(|b| b.host.display().to_string()).collect();
        assert!(hosts.iter().any(|h| h.ends_with("/workspace")));
        assert!(hosts.contains(&"/proc".to_string()));
        assert!(!hosts.iter().any(|h| h.contains("sdcard") || h == "/sys"));
        assert!(p.proot_args().unwrap().windows(2).all(|w| w[0] != "-b" || w[1].contains(':')));
    }

    #[test]
    fn sdcard_and_sys_are_opt_in() {
        let t = tempfile::tempdir().unwrap();
        let (mut p, _) = policy(t.path());
        p.bind_sys = true;
        assert!(p.binds().unwrap().iter().any(|b| b.host == Path::new("/sys")));
        p.allow_sdcard = true; // /sdcard may not exist on a host machine: then nothing is added, never an error
        let _ = p.binds().unwrap();
    }

    #[test]
    fn app_private_dir_and_secret_trees_are_never_bound() {
        let t = tempfile::tempdir().unwrap();
        let (mut p, files) = policy(t.path());
        // workspace that contains the agent dir / token (here: the whole files dir)
        p.workspace = files.clone();
        assert!(matches!(p.binds(), Err(BindError::ExposesProtected { .. })));
        // the data dir above it, via `..`
        p.workspace = files.join("workspace/../..");
        assert!(matches!(p.binds(), Err(BindError::ExposesProtected { .. })));
        // extra bind straight onto the agent dir, onto a path inside it, and onto the token file
        let (mut p, files) = policy(t.path());
        for bad in [files.join("agent"), files.join("agent/memory"), files.join("token")] {
            p.extra = vec![Bind { host: bad, guest: "/x".into() }];
            assert!(matches!(p.binds(), Err(BindError::ExposesProtected { .. })), "{:?}", p.extra);
        }
        // a harmless extra bind is fine; relative paths are refused
        p.extra = vec![Bind { host: t.path().join("data/files/workspace"), guest: "/w2".into() }];
        assert!(p.binds().is_ok());
        p.extra = vec![Bind { host: "rel".into(), guest: "/x".into() }];
        assert!(matches!(p.binds(), Err(BindError::NotAbsolute(_))));
    }

    #[test]
    fn symlink_to_a_protected_dir_is_caught() {
        let t = tempfile::tempdir().unwrap();
        let (mut p, files) = policy(t.path());
        let link = files.join("workspace/link");
        #[cfg(unix)]
        std::os::unix::fs::symlink(files.join("agent"), &link).unwrap();
        p.extra = vec![Bind { host: link, guest: "/l".into() }];
        assert!(matches!(p.binds(), Err(BindError::ExposesProtected { .. })));
    }
}
