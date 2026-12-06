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
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The one command the boot path runs before it may call the guest ready, and the marker it has to
/// print. Not `true`: a proot that dies before the guest starts can still exit 0, and a status line
/// must never read ready on the strength of an exit code alone.
pub const PROBE_COMMAND: &str = "printf reev-guest-ok";
pub const PROBE_TOKEN: &str = "reev-guest-ok";
/// How long the probe may take. Generous for a cold start on a slow phone, short enough that a
/// wedged proot does not leave the bridge status at "unknown" forever.
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(45);
/// Longest stdout/stderr excerpt carried into a status line. The settings row wraps, but a
/// multi-kilobyte linker dump is not a status line.
const PROBE_EXCERPT: usize = 400;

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

/// Run one guest command and report whether it actually ran.
///
/// `ProotSpec::ready()` proves the pieces are on disk and `argv_prefix()` proves they can be
/// described; neither proves proot starts a Debian process. On 2026-12-06 the settings row read
/// "ready" over a guest that had never executed anything, which is the failure this closes: the
/// word ready is written only after a command has run inside the guest and printed its marker.
///
/// `scratch` receives the probe's stdout and stderr (files rather than pipes: a wedged proot must
/// not be able to deadlock the boot thread on a full pipe). The child is killed at `timeout`.
pub fn probe(
    program: &Path,
    args: &[String],
    env: &[(String, String)],
    scratch: &Path,
    timeout: Duration,
) -> Result<(), String> {
    std::fs::create_dir_all(scratch)
        .map_err(|e| format!("probe scratch dir {}: {e}", scratch.display()))?;
    let out_path = scratch.join("proot-probe.out");
    let err_path = scratch.join("proot-probe.err");
    let out = File::create(&out_path).map_err(|e| format!("probe stdout {}: {e}", out_path.display()))?;
    let err = File::create(&err_path).map_err(|e| format!("probe stderr {}: {e}", err_path.display()))?;
    let mut child = Command::new(program)
        .args(args)
        .envs(env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::from(out))
        .stderr(Stdio::from(err))
        .spawn()
        .map_err(|e| format!("spawn {}: {e}", program.display()))?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => {
                if started.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "`{PROBE_COMMAND}` did not finish within {}s - proot started but never ran the guest command",
                        timeout.as_secs()
                    ));
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(e) => return Err(format!("waiting for {}: {e}", program.display())),
        }
    };
    let stdout = read_capped(&out_path);
    let stderr = read_capped(&err_path);
    if !status.success() {
        return Err(format!(
            "`{PROBE_COMMAND}` exited {}: {}",
            status.code().map(|c| c.to_string()).unwrap_or_else(|| "on a signal".into()),
            or_none(&stderr)
        ));
    }
    if !stdout.contains(PROBE_TOKEN) {
        return Err(format!(
            "`{PROBE_COMMAND}` printed no guest marker (stdout: {}; stderr: {})",
            or_none(&stdout),
            or_none(&stderr)
        ));
    }
    Ok(())
}

fn or_none(s: &str) -> String {
    if s.is_empty() {
        "(empty)".to_string()
    } else {
        s.to_string()
    }
}

/// First `PROBE_EXCERPT` bytes of a file, cut on a char boundary, with a marker when truncated, so
/// a status line stays one line and valid UTF-8.
fn read_capped(p: &Path) -> String {
    let raw = std::fs::read(p).unwrap_or_default();
    let cut = raw.len().min(PROBE_EXCERPT);
    let mut end = cut;
    while end > 0 && std::str::from_utf8(&raw[..end]).is_err() {
        end -= 1;
    }
    let mut s = String::from_utf8_lossy(&raw[..end]).trim().to_string();
    if raw.len() > end {
        s.push_str(" [truncated]");
    }
    s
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

    /// `proot <binds> --link2symlink -w <guest cwd> /bin/bash -c -l <command>` (the prefix is
    /// everything before `-w`).
    ///
    /// `-c -l` mirrors the reference: a login shell so `/etc/profile` sets the guest PATH, with
    /// the command passed as the next argument.
    pub fn argv(&self, host_cwd: &Path, command: &str) -> Result<Vec<String>, ProotError> {
        let mut args = self.argv_prefix(host_cwd)?;
        args.push("-w".into());
        args.push(self.guest_cwd(host_cwd).display().to_string());
        args.push("/bin/bash".into());
        args.push("-c".into());
        args.push("-l".into());
        args.push(command.to_string());
        Ok(args)
    }

    /// The proot options only: roots, binds, flags. No cwd, no shell, no command. The exec layer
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
        // Deliberately NO `-w <cwd> /bin/bash -c -l` here: the exec layer appends that tail per
        // command (exec_route::invocation). When this prefix carried it too, the argv had the tail
        // twice, proot took the first, and bash received `-c -l -w <cwd> ...` and failed with
        // "-w: invalid option" (device, 2026-12-06: the probe exited 2).
        let _ = host_cwd;
        Ok(args)
    }

    /// Create the workspace mount point inside the guest rootfs. The workspace is bound at its
    /// host path, and proot cannot chdir into a bound path whose directory does not exist in the
    /// guest tree ("can't chdir ... in the guest rootfs: No such file or directory"). The host
    /// directory is already created by the hub at start; this is the guest-side half.
    pub fn ensure_mount_points(&self) -> std::io::Result<()> {
        let rel = self.host_workspace.strip_prefix("/").unwrap_or(&self.host_workspace);
        std::fs::create_dir_all(self.rootfs.join(rel))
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
    fn the_prefix_has_no_cwd_and_no_shell_because_the_exec_layer_appends_them() {
        let t = tempfile::tempdir().unwrap();
        let s = spec(t.path());
        let p = s.argv_prefix(&s.host_workspace).unwrap();
        assert!(!p.iter().any(|a| a == "-w"), "a -w in the prefix doubles up with the exec layer: {p:?}");
        assert!(!p.iter().any(|a| a == "/bin/bash"), "{p:?}");
    }

    #[test]
    fn the_mount_point_is_created_inside_the_guest_rootfs() {
        let t = tempfile::tempdir().unwrap();
        let s = spec(t.path());
        let inside = s.rootfs.join(s.host_workspace.strip_prefix("/").unwrap());
        assert!(!inside.exists());
        s.ensure_mount_points().unwrap();
        assert!(inside.is_dir());
        s.ensure_mount_points().unwrap(); // idempotent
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

    // --- the guest probe -------------------------------------------------------------------
    // `/bin/sh` stands in for proot: what is under test is the verdict on a child process (exit
    // code, marker, stderr, hang), not proot itself, which needs a device.

    #[cfg(unix)]
    fn sh(cmd: &str) -> (PathBuf, Vec<String>) {
        (PathBuf::from("/bin/sh"), vec!["-c".to_string(), cmd.to_string()])
    }

    #[cfg(unix)]
    #[test]
    fn a_guest_that_runs_is_reported_ready() {
        let t = tempfile::tempdir().unwrap();
        let (p, a) = sh(PROBE_COMMAND);
        assert_eq!(probe(&p, &a, &[], t.path(), Duration::from_secs(10)), Ok(()));
    }

    #[cfg(unix)]
    #[test]
    fn a_failing_guest_carries_its_exit_code_and_stderr() {
        let t = tempfile::tempdir().unwrap();
        let (p, a) = sh("echo 'proot: cannot open loader' >&2; exit 127");
        let e = probe(&p, &a, &[], t.path(), Duration::from_secs(10)).unwrap_err();
        assert!(e.contains("exited 127"), "{e}");
        assert!(e.contains("cannot open loader"), "the reason must survive into the status line: {e}");
    }

    #[cfg(unix)]
    #[test]
    fn an_exit_zero_without_the_marker_is_not_ready() {
        let t = tempfile::tempdir().unwrap();
        let (p, a) = sh("true");
        let e = probe(&p, &a, &[], t.path(), Duration::from_secs(10)).unwrap_err();
        assert!(e.contains("no guest marker"), "{e}");
    }

    #[cfg(unix)]
    #[test]
    fn a_hung_guest_is_killed_and_reported() {
        let t = tempfile::tempdir().unwrap();
        let (p, a) = sh("sleep 30");
        let started = Instant::now();
        let e = probe(&p, &a, &[], t.path(), Duration::from_millis(300)).unwrap_err();
        assert!(e.contains("did not finish within"), "{e}");
        assert!(started.elapsed() < Duration::from_secs(10), "the probe must not outlive its timeout");
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_cannot_be_spawned_is_reported() {
        let t = tempfile::tempdir().unwrap();
        let e = probe(Path::new("/nonexistent/libproot.so"), &[], &[], t.path(), Duration::from_secs(5)).unwrap_err();
        assert!(e.contains("spawn"), "{e}");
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
