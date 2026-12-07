//! Telling "my node from a previous run" from "something else on the port".
//!
//! **Dev-build protection only.** This runs from `Supervisor::start`, which the shipped APK never
//! calls: the APK is built with `--no-default-features`, so the `node` feature of `reev-android`
//! is off and no node process is spawned. It protects dev, emulator and Node-enabled builds.
//! Not verified on any device: the `/proc` reads here (net/tcp, environ, fd) as the app uid, and
//! whether Android kills a node child together with the app process. See the crate doc in `lib.rs`.
//!
//! Rule set (the whole point of this module):
//! * A pidfile `<files>/reev-node.pid` holds `pid starttime` (clock ticks from /proc/<pid>/stat),
//!   written right after spawn, cleared when we observe or cause the child's exit.
//! * Pidfile says pid P and P still exists with the SAME starttime: it is our orphan, terminate its tree.
//! * Pidfile says P but P is gone, or exists with a different starttime (pid reused by something
//!   unrelated): it is NOT ours. Never signal it. Drop the stale pidfile and carry on.
//! * Then look at who listens on the port (where /proc/net/tcp is readable). A listener whose
//!   environment carries our REEV_NODE_BIN and PORT is ours (pidfile lost): terminate it. Any other
//!   listener, or a listener we cannot see, is foreign: do not touch it, and fail the start with a
//!   message naming it, instead of spawning a node that can only die on EADDRINUSE.
//! * If /proc/net/tcp cannot be read (newer Android restricts it) the port check is skipped; the
//!   pidfile rule still applies.
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub fn pidfile_path(files_dir: &Path) -> PathBuf {
    files_dir.join("reev-node.pid")
}

/// Field 22 of /proc/<pid>/stat. The comm field may contain spaces, so split after the last ')'.
pub fn proc_start_ticks(pid: u32) -> Option<u64> {
    let s = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let rest = &s[s.rfind(')')? + 1..];
    // rest starts at field 3 (state); starttime is field 22 -> index 19
    rest.split_whitespace().nth(19)?.parse().ok()
}

pub fn write_pidfile(path: &Path, pid: u32) -> io::Result<()> {
    let ticks = proc_start_ticks(pid).ok_or_else(|| io::Error::other("child already gone"))?;
    if let Some(d) = path.parent() {
        fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("pid.tmp");
    fs::write(&tmp, format!("{pid} {ticks}\n"))?;
    fs::rename(&tmp, path)
}

pub fn read_pidfile(path: &Path) -> Option<(u32, u64)> {
    let s = fs::read_to_string(path).ok()?;
    let mut it = s.split_whitespace();
    Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?))
}

pub fn clear_pidfile(path: &Path) {
    let _ = fs::remove_file(path);
}

pub enum Listeners {
    Unknown,
    /// (socket inodes listening on the port)
    Inodes(Vec<u64>),
}

fn listening_inodes(port: u16) -> Listeners {
    let mut out = Vec::new();
    let mut any_readable = false;
    for f in ["/proc/net/tcp", "/proc/net/tcp6"] {
        let Ok(s) = fs::read_to_string(f) else { continue };
        any_readable = true;
        for line in s.lines().skip(1) {
            let c: Vec<&str> = line.split_whitespace().collect();
            if c.len() < 10 || c[3] != "0A" {
                continue;
            }
            let p = c[1].rsplit(':').next().and_then(|h| u16::from_str_radix(h, 16).ok());
            if p == Some(port) {
                if let Ok(i) = c[9].parse::<u64>() {
                    out.push(i);
                }
            }
        }
    }
    if any_readable { Listeners::Inodes(out) } else { Listeners::Unknown }
}

fn pid_owning_inode(inode: u64) -> Option<u32> {
    let want = format!("socket:[{inode}]");
    for e in fs::read_dir("/proc").ok()?.flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
        let Ok(fds) = fs::read_dir(format!("/proc/{pid}/fd")) else { continue };
        for fd in fds.flatten() {
            if fs::read_link(fd.path()).map(|l| l.to_string_lossy() == want).unwrap_or(false) {
                return Some(pid);
            }
        }
    }
    None
}

/// True if the process environment names our node binary and port.
pub fn has_our_marker(pid: u32, node_bin: &Path, port: u16) -> bool {
    let Ok(env) = fs::read(format!("/proc/{pid}/environ")) else { return false };
    let want_bin = format!("REEV_NODE_BIN={}", node_bin.display());
    let want_port = format!("PORT={port}");
    let mut bin = false;
    let mut prt = false;
    for kv in env.split(|b| *b == 0) {
        let kv = String::from_utf8_lossy(kv);
        bin |= kv == want_bin;
        prt |= kv == want_port;
    }
    bin && prt
}

/// Clear the way for a fresh spawn. `terminate` kills a process tree and returns survivors.
/// `Err` means the port is held by something that is not ours: do not spawn.
pub fn reap_stale(
    pidfile: &Path,
    node_bin: &Path,
    port: u16,
    terminate: &dyn Fn(u32) -> usize,
    log: &mut dyn FnMut(String),
) -> Result<(), String> {
    reap_stale_with(pidfile, node_bin, port, terminate, log, &listening_inodes)
}

/// `reap_stale` with the listener lookup injectable (tests simulate an unreadable /proc/net/tcp).
pub fn reap_stale_with(
    pidfile: &Path,
    node_bin: &Path,
    port: u16,
    terminate: &dyn Fn(u32) -> usize,
    log: &mut dyn FnMut(String),
    lookup: &dyn Fn(u16) -> Listeners,
) -> Result<(), String> {
    if let Some((pid, ticks)) = read_pidfile(pidfile) {
        match proc_start_ticks(pid) {
            Some(t) if t == ticks => {
                log(format!("orphan node from a previous run (pid={pid}); terminating"));
                let left = terminate(pid);
                if left > 0 {
                    return Err(format!("orphan node pid={pid} survived SIGKILL"));
                }
            }
            Some(_) => log(format!("pidfile pid={pid} was reused by another process; not touching it")),
            None => log(format!("pidfile pid={pid} is gone; removing stale pidfile")),
        }
        clear_pidfile(pidfile);
    }
    let me = std::process::id();
    let listeners = lookup(port);
    let owner_check_available = matches!(listeners, Listeners::Inodes(_));
    if let Listeners::Inodes(inodes) = listeners {
        for inode in inodes {
            match pid_owning_inode(inode) {
                Some(pid) if pid == me => {}
                Some(pid) if has_our_marker(pid, node_bin, port) => {
                    log(format!("node without pidfile holds port {port} (pid={pid}); terminating"));
                    if terminate(pid) > 0 {
                        return Err(format!("node pid={pid} holding port {port} survived SIGKILL"));
                    }
                }
                Some(pid) => return Err(format!("port {port} is held by another process (pid {pid})")),
                None => return Err(format!("port {port} is held by a process this app cannot identify")),
            }
        }
    }
    // Last word, independent of /proc: if the port still cannot be bound, a node spawned now can
    // only die on EADDRINUSE. Say so, and say plainly when the owner could not be looked up.
    if std::net::TcpListener::bind(("127.0.0.1", port)).is_err() {
        return Err(if owner_check_available {
            format!("port {port} is in use and its owner could not be identified")
        } else {
            format!(
                "port {port} is in use; the port-owner check was unavailable (/proc/net/tcp unreadable) and there is no usable pidfile, so this app cannot tell whether a leftover node holds it"
            )
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quiet() -> impl FnMut(String) {
        |_| {}
    }

    #[test]
    fn owner_lookup_unavailable_and_port_busy_fails_with_cannot_tell() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let dir = tempfile::tempdir().unwrap();
        let r = reap_stale_with(
            &dir.path().join("reev-node.pid"),
            Path::new("/nonexistent/libnode.so"),
            port,
            &|_| 0,
            &mut quiet(),
            &|_| Listeners::Unknown,
        );
        let e = r.unwrap_err();
        assert!(e.contains(&port.to_string()), "{e}");
        assert!(e.contains("check was unavailable"), "{e}");
        assert!(e.contains("cannot tell"), "{e}");
    }

    #[test]
    fn owner_lookup_unavailable_and_port_free_still_starts() {
        let port = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let dir = tempfile::tempdir().unwrap();
        assert!(reap_stale_with(
            &dir.path().join("reev-node.pid"),
            Path::new("/nonexistent/libnode.so"),
            port,
            &|_| 0,
            &mut quiet(),
            &|_| Listeners::Unknown,
        )
        .is_ok());
    }

    /// Killed between spawn and write_pidfile: a live node holds the port and nothing names it.
    ///
    /// The child is this test binary re-executed, not an interpreter the runner may not have, and it
    /// binds and reports its own port instead of the test freeing one and hoping to get it back. That
    /// is what failed on CI: the port was released, another test took it during the child's fork/exec,
    /// the child died with EADDRINUSE, and the assertion read the empty line it left on stdout.
    fn live_listener() -> (std::process::Child, u16) {
        let exe = std::env::current_exe().expect("the test binary's own path");
        let mut c = std::process::Command::new(exe)
            .args(["orphan::tests::hold_port_child", "--exact", "--nocapture"])
            .env("REEV_TEST_HOLD_PORT", "1")
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("spawn the port-holding child");
        let mut out = std::io::BufReader::new(c.stdout.take().expect("the child's stdout"));
        let port = loop {
            let mut line = String::new();
            if std::io::BufRead::read_line(&mut out, &mut line).unwrap() == 0 {
                let _ = c.kill();
                panic!("the port-holding child exited without reporting a port");
            }
            // The harness writes "test <name> ... " with no newline, so the marker starts its own line.
            if let Some(rest) = line.trim().strip_prefix("REEV_PORT=") {
                break rest.parse::<u16>().expect("the child reports a port number");
            }
        };
        // The premise the test rests on: something really is listening on the port the child reported.
        std::net::TcpStream::connect(("127.0.0.1", port)).expect("the child is listening on the port it reported");
        (c, port)
    }

    /// The body of that child, runnable by name through the harness. A normal suite run takes the
    /// early return, so this is a passing test that holds nothing.
    #[test]
    fn hold_port_child() {
        if std::env::var_os("REEV_TEST_HOLD_PORT").is_none() {
            return;
        }
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind an ephemeral port");
        println!("\nREEV_PORT={}", l.local_addr().unwrap().port());
        std::io::Write::flush(&mut std::io::stdout()).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(60));
        drop(l);
    }

    #[test]
    fn killed_before_pidfile_with_lookup_unavailable_refuses_naming_the_port() {
        let (mut child, port) = live_listener();
        let dir = tempfile::tempdir().unwrap();
        let r = reap_stale_with(&dir.path().join("reev-node.pid"), Path::new("/x/libnode.so"), port, &|_| 0, &mut quiet(), &|_| Listeners::Unknown);
        let still_alive = child.try_wait().unwrap().is_none();
        let _ = child.kill();
        let _ = child.wait();
        let e = r.unwrap_err();
        assert!(e.contains(&port.to_string()), "{e}");
        assert!(e.contains("cannot tell"), "{e}");
        assert!(still_alive, "the unidentified process must not be killed");
    }

    #[test]
    fn lookup_that_succeeds_but_finds_nothing_does_not_pass_a_held_port() {
        // the filtered/empty /proc read: lookup says "no listeners", the port is in fact held
        let (mut child, port) = live_listener();
        let dir = tempfile::tempdir().unwrap();
        let r = reap_stale_with(&dir.path().join("reev-node.pid"), Path::new("/x/libnode.so"), port, &|_| 0, &mut quiet(), &|_| Listeners::Inodes(vec![]));
        let _ = child.kill();
        let _ = child.wait();
        let e = r.unwrap_err();
        assert!(e.contains(&port.to_string()), "{e}");
        assert!(e.contains("could not be identified"), "{e}");
    }
}
