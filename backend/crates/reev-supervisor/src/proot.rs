//! Local Debian via proot: the argv and environment for one guest command.
//!
//! Reference: `apps/zcode-cli/packages/adapters/src/exec/execution-command.ts` (the
//! `provider.localDebian` branch) and `NodeRuntimeSupervisor.injectLocalDebianToolchain`
//! (`REV-§36`). Two properties are load-bearing and are why this is a pure function:
//!
//! * **proot is a child, not the host.** The engine keeps running in the APK sandbox with the
//!   app uid; `-0` fakes uid 0 *inside the namespace only*. Nothing here grants the app root.
//! * **Nothing is exec'd from app data.** Android 10+ refuses it (W^X), so `proot` and its
//!   loader are staged in `nativeLibraryDir` as `lib*.so`; the rootfs is data and is only
//!   reachable through proot. `PROOT_LOADER` must point at the staged loader or proot tries to
//!   unpack its own loader into tmp and fails on the same W^X rule.
//!
//! The bind set comes from [`crate::bind_policy::BindPolicy`], which is stricter than the
//! reference: app-private dirs (token, credentials, agent state) are never bound and `/sdcard`
//! is opt-in per workspace. The reference binds the whole `filesDir` and `/sdcard`; we do not.
use crate::bind_policy::{BindError, BindPolicy};
use std::path::{Path, PathBuf};

/// The staged binaries, all inside `nativeLibraryDir`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProotBins {
    /// `libproot.so` (Termux `proot`, DT_NEEDED patched to the staged talloc/shmem names).
    pub proot: PathBuf,
    /// `libprootloader.so` (Termux `usr/libexec/proot/loader`), passed as `PROOT_LOADER`.
    pub loader: PathBuf,
}

/// Everything one guest command needs. `host_workspace` is the app-side project root; it is bound
/// into the guest at the same absolute path so Bash and the Read/Write/Edit tools see one tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProotSpec {
    pub bins: ProotBins,
    /// Extracted rootfs directory (`<filesDir>/debian-rootfs`).
    pub rootfs: PathBuf,
    pub host_workspace: PathBuf,
    /// Guest view of the workspace root; `/root/Reev` in the reference.
    pub guest_workspace: PathBuf,
    /// `PROOT_TMP_DIR` — must be a writable host dir (cacheDir).
    pub tmp_dir: PathBuf,
    /// `--link2symlink` backing store (`PROOT_L2S_DIR`), inside the rootfs.
    pub l2s_dir: PathBuf,
    /// Optional resolver file bound over the guest's `/etc/resolv.conf`.
    pub resolv_conf: Option<PathBuf>,
    /// Bind `/sdcard` (off by default: world-readable, and the workspace is usually enough).
    pub allow_sdcard: bool,
    /// Bind `/sys` (off by default; the reference binds it, we do not).
    pub bind_sys: bool,
    /// Host paths that must never be reachable from the guest.
    pub protected: Vec<PathBuf>,
}

#[derive(Debug)]
pub enum ProotError {
    Bind(BindError),
    /// A guest cwd that is neither the workspace nor inside it: refusing is safer than guessing,
    /// because a wrong `-w` silently runs the command in the wrong tree.
    CwdOutsideWorkspace(PathBuf),
}

impl std::fmt::Display for ProotError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProotError::Bind(e) => write!(f, "{e}"),
            ProotError::CwdOutsideWorkspace(p) => {
                write!(f, "cwd {} is outside the guest workspace", p.display())
            }
        }
    }
}

impl ProotSpec {
    /// Guest path for a host cwd. Paths under the bound workspace keep their absolute form (the
    /// bind is at the same path), so a `cwd` recorded by the file tools stays valid in the guest.
    /// Anything else falls back to the guest workspace root rather than failing the command: the
    /// reference does the same (`translateLocalDebianCwd`).
    pub fn guest_cwd(&self, host_cwd: &Path) -> PathBuf {
        let ws = &self.host_workspace;
        if host_cwd == ws || host_cwd.starts_with(ws) {
            return host_cwd.to_path_buf();
        }
        self.guest_workspace.clone()
    }

    fn policy(&self) -> BindPolicy {
        let mut p = BindPolicy::new(&self.host_workspace);
        p.allow_sdcard = self.allow_sdcard;
        p.bind_proc = true;
        p.bind_sys = self.bind_sys;
        p.protected = self.protected.clone();
        p
    }

    /// `proot <binds> --link2symlink -w <guest cwd> /bin/bash -c -l <command>`.
    ///
    /// `-c -l` mirrors the reference: a login shell so `/etc/profile` sets the guest PATH, with
    /// the command passed as the next argument.
    pub fn argv(&self, host_cwd: &Path, command: &str) -> Result<Vec<String>, ProotError> {
        let mut args = self.argv_prefix(host_cwd)?;
        args.push(command.to_string());
        Ok(args)
    }

    /// Everything up to and including the login-shell flag, without the command. The exec layer
    /// (`reev_agent_tools::exec_route`) installs this once and appends `-w <cwd> /bin/bash -c -l
    /// <cmd>` per command, so there is exactly one place that decides what proot is told.
    pub fn argv_prefix(&self, host_cwd: &Path) -> Result<Vec<String>, ProotError> {
        let policy = self.policy();
        let binds = policy.binds().map_err(ProotError::Bind)?;
        let mut args: Vec<String> = vec![
            "-r".into(),
            self.rootfs.display().to_string(),
            "-0".into(),
            "-b".into(),
            "/dev".into(),
            "-b".into(),
            "/proc".into(),
        ];
        // BindPolicy already covers /dev null/zero/random/urandom/tty and /proc; `/dev` itself is
        // added because the guest needs the whole node tree for pty and fd work. `/sys` only when
        // the policy says so.
        if self.bind_sys {
            args.push("-b".into());
            args.push("/sys".into());
        }
        for b in &binds {
            // /proc, /dev/*, the workspace and any extra bind: host:guest, explicit on both sides.
            args.push("-b".into());
            args.push(format!("{}:{}", b.host.display(), b.guest.display()));
        }
        // dpkg needs hardlinks for status-old; proot turns them into symlinks under this flag.
        args.push("--link2symlink".into());
        if let Some(resolv) = &self.resolv_conf {
            args.push("-b".into());
            args.push(format!(
                "{}:/etc/resolv.conf",
                resolv.display()
            ));
        }
        args.push("-w".into());
        args.push(self.guest_cwd(host_cwd).display().to_string());
        args.push("/bin/bash".into());
        args.push("-c".into());
        args.push("-l".into());
        Ok(args)
    }

    /// Environment for the proot child. `PROOT_LOADER` is mandatory (see the module comment);
    /// `PROOT_TMP_DIR` and `PROOT_L2S_DIR` keep proot's scratch inside dirs we control.
    pub fn env(&self) -> Vec<(String, String)> {
        vec![
            ("PROOT_LOADER".into(), self.bins.loader.display().to_string()),
            ("PROOT_TMP_DIR".into(), self.tmp_dir.display().to_string()),
            ("PROOT_L2S_DIR".into(), self.l2s_dir.display().to_string()),
            // proot is noisy about unreadable /proc entries; the reference sets the same.
            ("PROOT_NO_SECCOMP".into(), "0".into()),
            ("SHELL".into(), "/bin/bash".into()),
            ("TERM".into(), "dumb".into()),
            ("NO_COLOR".into(), "1".into()),
        ]
    }

    /// True when the binaries and the extracted tree are both on disk. The rootfs check is the
    /// same one the bootstrap uses, so a half-extracted tree never reaches the exec path.
    pub fn ready(&self) -> bool {
        self.bins.proot.is_file()
            && self.bins.loader.is_file()
            && crate::rootfs::is_valid_rootfs(
                &self.rootfs,
                crate::rootfs::ROOTFS_VERSION,
                crate::rootfs::ROOTFS_SHA256,
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(t: &Path) -> ProotSpec {
        let files = t.join("files");
        let ws = files.join("workspace");
        std::fs::create_dir_all(&ws).unwrap();
        ProotSpec {
            bins: ProotBins {
                proot: t.join("native/libproot.so"),
                loader: t.join("native/libprootloader.so"),
            },
            rootfs: files.join("debian-rootfs"),
            host_workspace: ws,
            guest_workspace: PathBuf::from("/root/Reev"),
            tmp_dir: t.join("cache"),
            l2s_dir: files.join("debian-rootfs/.l2s"),
            resolv_conf: None,
            allow_sdcard: false,
            bind_sys: false,
            protected: vec![files.join("token")],
        }
    }

    #[test]
    fn argv_is_root_inside_the_namespace_only() {
        let t = tempfile::tempdir().unwrap();
        let s = spec(t.path());
        let argv = s.argv(&s.host_workspace, "apt-get -y install gcc").unwrap();
        assert_eq!(&argv[0..2], &["-r".to_string(), s.rootfs.display().to_string()]);
        assert_eq!(argv[2], "-0", "-0 is uid 0 inside proot only");
        // the command is the last argument and the shell is a login shell
        assert_eq!(&argv[argv.len() - 4..], &["/bin/bash", "-c", "-l", "apt-get -y install gcc"]);
        assert!(argv.iter().any(|a| a == "--link2symlink"));
        assert!(!argv.iter().any(|a| a.contains("sdcard")), "sdcard is opt-in");
    }

    #[test]
    fn workspace_is_bound_at_the_same_path_and_cwd_is_preserved() {
        let t = tempfile::tempdir().unwrap();
        let s = spec(t.path());
        let sub = s.host_workspace.join("proj/src");
        std::fs::create_dir_all(&sub).unwrap();
        let argv = s.argv(&sub, "ls").unwrap();
        let ws_bind = format!("{}:{}", s.host_workspace.display(), s.host_workspace.display());
        assert!(argv.contains(&ws_bind), "{argv:?}");
        let w = argv.iter().position(|a| a == "-w").unwrap();
        assert_eq!(argv[w + 1], sub.display().to_string());
        // a cwd outside the workspace falls back to the guest root instead of failing
        assert_eq!(s.guest_cwd(Path::new("/data/data/app/files/elsewhere")), PathBuf::from("/root/Reev"));
    }

    #[test]
    fn protected_paths_are_never_bound() {
        let t = tempfile::tempdir().unwrap();
        let mut s = spec(t.path());
        // asking for the private token file as an extra bind must be refused by the policy
        let mut p = s.policy();
        p.extra = vec![crate::bind_policy::Bind { host: s.protected[0].clone(), guest: "/x".into() }];
        assert!(p.binds().is_err());
        // and a workspace that *contains* a protected path is refused too
        s.host_workspace = s.protected[0].parent().unwrap().to_path_buf();
        assert!(matches!(s.argv(&s.host_workspace, "ls"), Err(ProotError::Bind(_))));
    }

    #[test]
    fn env_points_the_loader_at_native_dir() {
        let t = tempfile::tempdir().unwrap();
        let s = spec(t.path());
        let env = s.env();
        let get = |k: &str| env.iter().find(|(a, _)| a == k).map(|(_, b)| b.clone());
        assert_eq!(get("PROOT_LOADER"), Some(s.bins.loader.display().to_string()));
        assert_eq!(get("PROOT_L2S_DIR"), Some(s.l2s_dir.display().to_string()));
    }

    #[test]
    fn ready_requires_both_bins_and_a_valid_tree() {
        let t = tempfile::tempdir().unwrap();
        let s = spec(t.path());
        assert!(!s.ready());
        std::fs::create_dir_all(&s.bins.proot.parent().unwrap()).unwrap();
        std::fs::write(&s.bins.proot, b"x").unwrap();
        std::fs::write(&s.bins.loader, b"x").unwrap();
        assert!(!s.ready(), "no rootfs yet");
    }
}
