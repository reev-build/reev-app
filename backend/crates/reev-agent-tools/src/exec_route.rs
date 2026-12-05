//! Which program actually runs a `bash` tool command.
//!
//! Two routes exist in this build:
//!
//! * **bionic (default)** - the shell the app always has (`/system/bin/sh` on Android). No
//!   network, no container, nothing to install: this is the profile a fresh install gets and it
//!   keeps working when everything else is unavailable.
//! * **local-debian** - `proot` with a Debian rootfs, installed once by the host from
//!   [`crate::exec_route::ExecRoute`]. proot runs as a child of this process; uid 0 exists only
//!   inside its namespace, never for the app.
//!
//! The host owns the argv (it is the only side that knows the rootfs, the staged binaries and the
//! bind policy - see `reev_supervisor::proot::ProotSpec`), and installs it here once. This module
//! only decides *whether* a route applies and appends the per-command tail, so there is one
//! implementation of "what proot is told" and one of "which shell a command uses".
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecRoute {
    /// `libproot.so` in `nativeLibraryDir` (exec from app data is refused on Android 10+).
    pub program: PathBuf,
    /// Everything proot is told before the command: `-r <rootfs> -0 <binds> --link2symlink
    /// -w <guest cwd> /bin/bash -c -l`.
    pub prefix: Vec<String>,
    /// `PROOT_LOADER`, `PROOT_TMP_DIR`, `PROOT_L2S_DIR`, `SHELL`.
    pub env: Vec<(String, String)>,
    /// App-side project root (bound into the guest at the same absolute path).
    pub host_home: PathBuf,
    /// Guest root (`/root/Reev`), used when a cwd is outside the bound workspace.
    pub guest_home: PathBuf,
    /// Shown in the tool's error text when proot fails to start.
    pub label: String,
}

static ROUTE: Mutex<Option<ExecRoute>> = Mutex::new(None);

/// Install (or clear, with `None`) the route. Called by the host after it has decided the
/// execution profile and verified the rootfs; a route installed here is already known-good.
pub fn install(route: Option<ExecRoute>) {
    *ROUTE.lock().unwrap_or_else(|e| e.into_inner()) = route;
}

pub fn current() -> Option<ExecRoute> {
    ROUTE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Guest cwd for a host cwd. The workspace is bound at the same absolute path, so anything under
/// it keeps its path; anything else runs at the guest root rather than failing the command (the
/// reference's `translateLocalDebianCwd` behaves the same way).
pub fn guest_cwd(route: &ExecRoute, host_cwd: &Path) -> PathBuf {
    if host_cwd == route.host_home || host_cwd.starts_with(&route.host_home) {
        return host_cwd.to_path_buf();
    }
    route.guest_home.clone()
}

/// `(program, args, env)` for one command. `None` means "no route": the caller uses its own shell.
pub fn invocation(route: &ExecRoute, host_cwd: &Path, command: &str) -> (PathBuf, Vec<String>, Vec<(String, String)>) {
    let mut args = route.prefix.clone();
    args.push("-w".into());
    args.push(guest_cwd(route, host_cwd).display().to_string());
    args.push("/bin/bash".into());
    args.push("-c".into());
    args.push("-l".into());
    args.push(command.to_string());
    (route.program.clone(), args, route.env.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route() -> ExecRoute {
        ExecRoute {
            program: PathBuf::from("/data/app/lib/arm64/libproot.so"),
            prefix: vec![
                "-r".into(),
                "/data/user/0/ai.reev/files/debian-rootfs".into(),
                "-0".into(),
                "-b".into(),
                "/proc".into(),
                "--link2symlink".into(),
            ],
            env: vec![("PROOT_LOADER".into(), "/data/app/lib/arm64/libprootloader.so".into())],
            host_home: PathBuf::from("/data/user/0/ai.reev/files/workspace"),
            guest_home: PathBuf::from("/root/Reev"),
            label: "Debian (proot)".into(),
        }
    }

    #[test]
    fn installing_and_clearing_a_route_round_trips() {
        install(Some(route()));
        assert_eq!(current().unwrap().label, "Debian (proot)");
        install(None);
        assert!(current().is_none());
    }

    #[test]
    fn the_command_is_last_and_the_cwd_is_the_guest_one() {
        let r = route();
        let sub = r.host_home.join("proj");
        let (prog, args, env) = invocation(&r, &sub, "apt-get -y install gcc");
        assert_eq!(prog, r.program);
        assert_eq!(args.last().unwrap(), "apt-get -y install gcc");
        let w = args.iter().position(|a| a == "-w").unwrap();
        assert_eq!(args[w + 1], sub.display().to_string());
        assert_eq!(&args[w + 2..w + 5], &["/bin/bash", "-c", "-l"]);
        assert_eq!(env.len(), 1);
    }

    #[test]
    fn a_cwd_outside_the_workspace_lands_at_the_guest_root() {
        let r = route();
        assert_eq!(guest_cwd(&r, Path::new("/sdcard/Download")), PathBuf::from("/root/Reev"));
        assert_eq!(guest_cwd(&r, &r.host_home), r.host_home);
    }
}
