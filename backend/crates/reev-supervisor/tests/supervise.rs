use reev_supervisor::config::*;
use reev_supervisor::policy::*;
use reev_supervisor::rootfs::*;
use reev_supervisor::tail::*;
use reev_supervisor::{State, Supervisor};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("reev-sup-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn paths(root: &Path) -> RuntimePaths {
    RuntimePaths {
        files_dir: root.join("files"),
        cache_dir: root.join("cache"),
        native_dir: root.join("native"),
        workspace: root.join("files/workspace"),
        ca_bundle: Some(root.join("files/ca.pem")),
    }
}

#[test]
fn env_matches_original_contract() {
    let p = paths(Path::new("/d"));
    let cfg = SupervisorConfig::new(p, PowerMode::Saver);
    let e = cfg.build_env();
    assert_eq!(e["PORT"], "3030");
    assert_eq!(e["ZCODE_SERVER_HOST"], "127.0.0.1");
    assert_eq!(e["LD_LIBRARY_PATH"], "/d/native");
    assert_eq!(e["PATH"], "/system/bin:/system/xbin");
    assert_eq!(e["NODE_OPTIONS"], "--max-old-space-size=512 --expose-gc");
    assert!(
        !e.contains_key("ZCODE_MOBILE_WARM_BOOT"),
        "saver disables warm boot"
    );
    assert_eq!(
        e["ZCODE_AGENT_SERVER_ARGS_JSON"],
        "[\"/d/files/node-assets/cli/zcode.cjs\",\"app-server\",\"--stdio\"]"
    );
    assert_eq!(e["ZCODE_AGENT_CA_CERT"], "/d/files/ca.pem");
    assert_eq!(e["ZCODE_LOG_LEVEL"], "silent");
    let b = SupervisorConfig::new(paths(Path::new("/d")), PowerMode::Balanced).build_env();
    assert_eq!(b["ZCODE_MOBILE_WARM_BOOT"], "1");
    assert_eq!(b["NODE_OPTIONS"], "--max-old-space-size=1024 --expose-gc");
}

#[test]
fn argv_nice_prefix_by_power_mode() {
    let p = paths(Path::new("/d"));
    let a = SupervisorConfig::new(p.clone(), PowerMode::Performance).argv();
    assert_eq!(&a[..3], ["nice", "-n", "-5"]);
    assert_eq!(a[3], "/d/native/libnode.so");
    assert_eq!(
        SupervisorConfig::new(p.clone(), PowerMode::Saver).argv()[2],
        "10"
    );
    assert_eq!(
        SupervisorConfig::new(p, PowerMode::Balanced).argv()[0],
        "/d/native/libnode.so"
    );
}

#[test]
fn restart_policy_linear_backoff_cap_and_reset() {
    let mut p = RestartPolicy::default();
    for n in 1..=3u32 {
        assert_eq!(
            p.on_unexpected_exit(),
            RestartDecision::Restart {
                attempt: n,
                delay: Duration::from_millis(1000 * n as u64)
            }
        );
    }
    assert_eq!(
        p.on_unexpected_exit(),
        RestartDecision::GiveUp { attempts: 3 }
    );
    p.on_ready();
    assert!(matches!(
        p.on_unexpected_exit(),
        RestartDecision::Restart { attempt: 1, .. }
    ));
}

#[test]
fn tail_is_bounded() {
    let mut t = Tail::default();
    for i in 0..300 {
        t.push(&format!("l{i}"));
    }
    assert_eq!(t.len(), TAIL_LIMIT);
    assert_eq!(t.snapshot()[0], "l100");
    t.push(&"x".repeat(900));
    assert_eq!(
        t.snapshot().last().unwrap().chars().count(),
        LOG_LINE_MAX + 1
    );
}

struct FakeEx;
impl Extractor for FakeEx {
    fn extract(&self, _a: &Path, d: &Path) -> std::io::Result<()> {
        for f in [
            "bin/sh",
            "bin/bash",
            "etc/os-release",
            "lib/ld-linux-aarch64.so.1",
        ] {
            let p = d.join(f);
            fs::create_dir_all(p.parent().unwrap())?;
            fs::write(p, b"x")?;
        }
        Ok(())
    }
}

#[test]
fn rootfs_verify_extract_commit_reuse_and_backup() {
    let r = tmp("rootfs");
    let archive = r.join("a.tar.xz");
    fs::write(&archive, b"hello").unwrap();
    let sha = sha256_file(&archive).unwrap();
    let root = r.join("debian-rootfs");
    // wrong checksum rejected
    assert!(ensure_rootfs(&root, &archive, "v1", "00", &r.join("cand"), 1, &FakeEx).is_err());
    assert!(!root.exists());
    // good
    assert!(ensure_rootfs(&root, &archive, "v1", &sha, &r.join("cand"), 2, &FakeEx).unwrap());
    assert!(is_valid_rootfs(&root, "v1", &sha));
    assert!(!r.join("cand").exists());
    // reuse
    assert!(!ensure_rootfs(&root, &archive, "v1", &sha, &r.join("cand"), 3, &FakeEx).unwrap());
    // version bump: old tree preserved as backup, never deleted
    fs::write(root.join("keep.txt"), b"user data").unwrap();
    assert!(ensure_rootfs(&root, &archive, "v2", &sha, &r.join("cand"), 4, &FakeEx).unwrap());
    assert_eq!(
        fs::read(r.join("debian-rootfs.backup-4/keep.txt")).unwrap(),
        b"user data"
    );
}

#[test]
fn rootfs_invalid_extraction_cleans_candidate() {
    struct Bad;
    impl Extractor for Bad {
        fn extract(&self, _: &Path, _: &Path) -> std::io::Result<()> {
            Ok(())
        }
    }
    let r = tmp("badroot");
    let archive = r.join("a");
    fs::write(&archive, b"z").unwrap();
    let sha = sha256_file(&archive).unwrap();
    assert!(ensure_rootfs(&r.join("root"), &archive, "v", &sha, &r.join("c"), 1, &Bad).is_err());
    assert!(!r.join("c").exists() && !r.join("root").exists());
}

/// Fake "node" is a shell script; supervised end-to-end against a real TCP server.
fn fake_runtime(root: &Path, script: &str) -> SupervisorConfig {
    let p = paths(root);
    for d in [
        "native",
        "files/node-assets/server",
        "files/node-assets/cli",
        "files/node-assets/web",
    ] {
        fs::create_dir_all(root.join(d)).unwrap();
    }
    fs::write(p.server_entry(), b"//").unwrap();
    fs::write(p.cli_entry(), b"//").unwrap();
    let node = p.node_binary();
    fs::write(&node, script).unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&node, fs::Permissions::from_mode(0o755)).unwrap();
    SupervisorConfig::new(p, PowerMode::Balanced)
}

fn wait_for(f: impl Fn() -> bool, secs: u64) -> bool {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(secs) {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    false
}

/// The kernel's ephemeral range: the pool every `bind("127.0.0.1:0")` draws from. 32768..=60999
/// when /proc cannot be read, which is the Linux default.
fn ephemeral_range() -> (u16, u16) {
    std::fs::read_to_string("/proc/sys/net/ipv4/ip_local_port_range")
        .ok()
        .and_then(|s| {
            let mut it = s.split_whitespace();
            let lo = it.next()?.parse().ok()?;
            let hi = it.next()?.parse().ok()?;
            Some((lo, hi))
        })
        .unwrap_or((32768, 60999))
}

/// A port for a fake runtime, chosen so that nothing else in the process can be handed the same
/// number: it comes from below the kernel's ephemeral range, where no `bind(":0")` will ever be
/// given it, and it is proven free by binding it before it is handed out.
///
/// The old version bound `:0`, read the port and dropped the listener, which leaves the number free
/// for anyone: another test's `bind(":0")` in the window before the child binds can be handed the
/// same port, the fake runtime then dies on EADDRINUSE, and the test fails on a ready timeout that
/// says nothing about the code under test.
fn free_port() -> u16 {
    static NEXT: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(10_000);
    let (lo, _hi) = ephemeral_range();
    loop {
        let p = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if p == 0 || p >= lo {
            // The block below the ephemeral range is exhausted or this machine has none: the kernel's
            // own allocator is the only thing left, and the window comes back with it.
            return std::net::TcpListener::bind("127.0.0.1:0")
                .unwrap()
                .local_addr()
                .unwrap()
                .port();
        }
        if let Ok(l) = std::net::TcpListener::bind(("127.0.0.1", p)) {
            drop(l);
            return p;
        }
    }
}

#[test]
fn free_port_hands_out_ports_no_bind_zero_can_take() {
    let (lo, hi) = ephemeral_range();
    let a = free_port();
    let b = free_port();
    assert_ne!(a, b, "two callers were handed the same port");
    for p in [a, b] {
        assert!(
            p < lo || p > hi,
            "port {p} is inside the kernel's ephemeral range {lo}..={hi}, where any bind(\":0\") can be handed it"
        );
    }
}

#[test]
fn spawns_reaches_ready_captures_output_and_stops() {
    let root = tmp("ready");
    let port = free_port();
    // python http server answering 200 on any path
    let script = "#!/bin/sh\necho booting\nexec /usr/bin/python3 -c \"\nimport http.server,os\nclass H(http.server.BaseHTTPRequestHandler):\n  def do_GET(s):\n    s.send_response(200);s.end_headers();s.wfile.write(b'{}')\nhttp.server.HTTPServer(('127.0.0.1',int(os.environ['PORT'])),H).serve_forever()\"\n";
    let mut cfg = fake_runtime(&root, script);
    cfg.port = port;
    let sup = Supervisor::new(cfg);
    sup.start();
    assert!(
        wait_for(|| sup.state() == State::Ready, 20),
        "state={:?} tail={:?}",
        sup.state(),
        sup.tail()
    );
    assert!(sup.tail().iter().any(|l| l == "booting"));
    let pid = sup.pid().unwrap();
    sup.stop();
    assert_eq!(sup.state(), State::Stopped);
    assert!(wait_for(|| !Path::new(&format!("/proc/{pid}")).exists(), 5));
}

#[test]
fn missing_runtime_file_fails_fast() {
    let root = tmp("missing");
    let cfg = SupervisorConfig::new(paths(&root), PowerMode::Balanced);
    let sup = Supervisor::new(cfg);
    sup.start();
    assert!(wait_for(|| matches!(sup.state(), State::Crashed { .. }), 5));
}

#[test]
fn crash_loop_gives_up_after_three_recoveries() {
    let root = tmp("crash");
    let mut cfg = fake_runtime(&root, "#!/bin/sh\necho dying\nexit 7\n");
    cfg.port = free_port();
    let sup = Supervisor::new(cfg).with_backoff_scale(0.01);
    sup.start();
    assert!(
        wait_for(
            || matches!(sup.state(), State::Crashed { ref detail, .. } if detail.contains("3 recovery attempts")),
            15
        ),
        "state={:?}",
        sup.state()
    );
    assert_eq!(
        sup.tail()
            .iter()
            .filter(|l| l.contains("exited with code 7"))
            .count(),
        4
    );
}

#[test]
fn stop_cancels_pending_recovery() {
    let root = tmp("stopcancel");
    let mut cfg = fake_runtime(&root, "#!/bin/sh\nexit 1\n");
    cfg.port = free_port();
    let sup = Supervisor::new(cfg).with_backoff_scale(0.5);
    sup.start();
    assert!(wait_for(
        || sup.tail().iter().any(|l| l.contains("recovery scheduled")),
        5
    ));
    sup.stop();
    std::thread::sleep(Duration::from_millis(2500));
    assert_eq!(sup.state(), State::Stopped);
    assert!(sup.pid().is_none());
}

#[test]
fn ready_timeout_reports_crash() {
    let root = tmp("timeout");
    let mut cfg = fake_runtime(&root, "#!/bin/sh\nexec /bin/sleep 30\n");
    cfg.port = free_port();
    let sup = Supervisor::new(cfg).with_ready_timeout(Duration::from_millis(500));
    sup.start();
    assert!(
        wait_for(
            || matches!(sup.state(), State::Crashed { ref detail, .. } if detail.contains("timed out")),
            5
        ),
        "state={:?} tail={:?}",
        sup.state(),
        sup.tail()
    );
    sup.stop();
}

#[cfg(feature = "hub")]
#[test]
fn runtime_channel_over_registry() {
    use reev_protocol::services::ServiceRegistry;
    use reev_supervisor::channel::RuntimeService;
    use std::sync::Arc;
    let root = tmp("chan");
    let cfg = SupervisorConfig::new(paths(&root), PowerMode::Balanced);
    let sup = Supervisor::new(cfg);
    let mut reg = ServiceRegistry::with_defaults();
    reg.register(Arc::new(RuntimeService::new(sup.clone(), 3030)));
    assert!(reg.methods().contains(&"host/runtime/getState".to_string()));
    let r = reg
        .dispatch("host/runtime/getState", serde_json::json!({}))
        .unwrap()
        .unwrap();
    assert_eq!(r["state"], "stopped");
    reg.dispatch("host/runtime/start", serde_json::json!({}))
        .unwrap()
        .unwrap();
    assert!(wait_for(
        || reg
            .dispatch("host/runtime/getState", serde_json::json!({}))
            .unwrap()
            .unwrap()["state"]
            == "crashed",
        5
    ));
    let t = reg
        .dispatch("host/runtime/getTail", serde_json::json!({}))
        .unwrap()
        .unwrap();
    assert!(t["lines"].is_array());
    assert_eq!(
        reg.dispatch("host/runtime/nope", serde_json::json!({}))
            .unwrap()
            .unwrap_err()
            .0,
        "fault.service.unknownCommand"
    );
}

#[test]
fn tail_since_tracks_sequence() {
    let mut t = Tail::default();
    for i in 0..250 {
        t.push(&format!("l{i}"));
    }
    let (all, seq) = t.since(0);
    assert_eq!(all.len(), 200);
    assert_eq!(seq, 250);
    t.push("new");
    assert_eq!(t.since(seq), (vec!["new".to_string()], 251));
    assert!(t.since(251).0.is_empty());
}

#[cfg(feature = "hub")]
#[test]
fn runtime_channel_pushes_events() {
    use reev_protocol::services::{Service, ServiceRegistry};
    use reev_supervisor::channel::RuntimeService;
    use std::sync::{Arc, Mutex};
    let root = tmp("events");
    let sup = Supervisor::new(SupervisorConfig::new(paths(&root), PowerMode::Balanced));
    let svc = RuntimeService::new(sup.clone(), 3030);
    let got: Arc<Mutex<Vec<(String, String)>>> = Default::default();
    let g = got.clone();
    svc.set_event_sink(Arc::new(move |c, e, _d| {
        g.lock().unwrap().push((c.into(), e.into()))
    }));
    let _ = ServiceRegistry::new();
    sup.start();
    assert!(
        wait_for(
            || {
                let v = got.lock().unwrap();
                v.iter().any(|(_, e)| e == "stateChanged") && v.iter().any(|(_, e)| e == "log")
            },
            5
        ),
        "{:?}",
        got.lock().unwrap()
    );
}

#[test]
fn stop_terminates_the_whole_process_tree() {
    let root = tmp("tree");
    let pidfile = root.join("grandchild.pid");
    let script = format!("#!/bin/sh\n/usr/bin/sleep 300 &\necho $! > {}\nwait\n", pidfile.display());
    let cfg = fake_runtime(&root, &script);
    let sup = Supervisor::new(cfg);
    sup.start();
    assert!(wait_for(|| std::fs::read_to_string(&pidfile).map(|t| !t.trim().is_empty()).unwrap_or(false), 10), "no grandchild pid");
    let gpid: u32 = std::fs::read_to_string(&pidfile).unwrap().trim().parse().unwrap();
    assert!(Path::new(&format!("/proc/{gpid}")).exists(), "state={:?} tail={:?}", sup.state(), sup.tail());
    sup.stop();
    assert!(wait_for(|| !Path::new(&format!("/proc/{gpid}")).exists(), 5), "grandchild {gpid} survived stop()");
}


// ---- wave 4 regressions ----

fn port_is_free(port: u16) -> bool {
    std::net::TcpListener::bind(("127.0.0.1", port)).is_ok()
}

/// Alive, bound to PORT, but never answers 200: the "wedged node".
const WEDGED: &str = "#!/bin/sh\nexec /usr/bin/python3 -c \"\nimport http.server,os\nclass H(http.server.BaseHTTPRequestHandler):\n  def do_GET(s):\n    s.send_response(500);s.end_headers()\nhttp.server.HTTPServer(('127.0.0.1',int(os.environ['PORT'])),H).serve_forever()\"\n";

#[test]
fn wedged_node_is_killed_at_ready_timeout_and_port_is_freed() {
    let root = tmp("orphan");
    let port = free_port();
    let mut cfg = fake_runtime(&root, WEDGED);
    cfg.port = port;
    let sup = Supervisor::new(cfg).with_ready_timeout(Duration::from_millis(1500));
    sup.start();
    assert!(wait_for(|| sup.pid().is_some(), 10));
    let pid = sup.pid().unwrap();
    assert!(wait_for(|| !port_is_free(port), 10), "node never bound the port");
    assert!(
        wait_for(|| matches!(sup.state(), State::Crashed { ref detail, .. } if detail.contains("timed out")), 10),
        "state={:?}", sup.state()
    );
    assert!(wait_for(|| port_is_free(port), 10), "orphan still holds the port");
    assert!(wait_for(|| !Path::new(&format!("/proc/{pid}")).exists(), 5), "orphan alive");
    assert!(sup.pid().is_none());
    sup.stop();
}

#[test]
fn start_while_previous_child_alive_reaps_it() {
    let root = tmp("restart");
    let port = free_port();
    let mut cfg = fake_runtime(&root, WEDGED);
    cfg.port = port;
    let sup = Supervisor::new(cfg).with_ready_timeout(Duration::from_secs(60));
    sup.start();
    assert!(wait_for(|| sup.pid().is_some() && !port_is_free(port), 10));
    let first = sup.pid().unwrap();
    sup.start();
    assert!(wait_for(|| sup.pid().map_or(false, |p| p != first), 15), "no second child");
    assert!(wait_for(|| !Path::new(&format!("/proc/{first}")).exists(), 5), "first child orphaned");
    // exactly one process holds the port: the new child; it did not exit from EADDRINUSE
    std::thread::sleep(Duration::from_millis(1500));
    assert!(sup.pid().is_some());
    assert!(!matches!(sup.state(), State::Crashed { .. }), "state={:?} tail={:?}", sup.state(), sup.tail());
    sup.stop();
    assert!(wait_for(|| port_is_free(port), 5));
}

#[test]
fn stop_after_ready_timeout_leaves_nothing() {
    let root = tmp("stopafter");
    let port = free_port();
    let mut cfg = fake_runtime(&root, WEDGED);
    cfg.port = port;
    let sup = Supervisor::new(cfg).with_ready_timeout(Duration::from_millis(1000));
    sup.start();
    assert!(wait_for(|| matches!(sup.state(), State::Crashed { .. }), 10));
    sup.stop();
    assert!(wait_for(|| port_is_free(port), 5));
}

struct GoodEx;
impl Extractor for GoodEx {
    fn extract(&self, a: &Path, d: &Path) -> std::io::Result<()> { FakeEx.extract(a, d) }
}

fn seed_root(r: &Path, version: &str, sha: &str) -> PathBuf {
    let root = r.join("debian-rootfs");
    FakeEx.extract(Path::new("x"), &root).unwrap();
    fs::write(root.join(ROOTFS_MARKER), format!("{version}\n{sha}\n")).unwrap();
    fs::write(root.join("keep.txt"), b"user data").unwrap();
    root
}

#[test]
fn bad_checksum_keeps_working_old_root() {
    let r = tmp("rf-sum");
    let archive = r.join("a");
    fs::write(&archive, b"hello").unwrap();
    let root = seed_root(&r, "v1", "old");
    let res = ensure_rootfs(&root, &archive, "v2", "00", &r.join("cand"), 5, &GoodEx);
    assert_eq!(res.unwrap(), false);
    assert_eq!(fs::read(root.join("keep.txt")).unwrap(), b"user data");
    assert!(root.join(UPGRADE_FAILED_NOTE).exists());
}

/// The fallback leaves a note; this is the read side the client reaches, and it must carry the
/// reason rather than a bare flag.
#[test]
fn the_fallback_note_is_readable_and_says_why() {
    let r = tmp("rf-note");
    let archive = r.join("a");
    fs::write(&archive, b"hello").unwrap();
    let root = seed_root(&r, "v1", "old");
    assert_eq!(ensure_rootfs(&root, &archive, "v2", "00", &r.join("cand"), 5, &GoodEx).unwrap(), false);
    let note = upgrade_failed_note(&root).expect("the fallback leaves a readable note");
    assert!(note.contains("checksum"), "the note says why: {note}");
}

/// A tree that is already at the expected version is not an older one, so a note left by an
/// earlier failure must not survive to tell the user they are on the previous sandbox.
#[test]
fn a_current_tree_clears_a_stale_note() {
    let r = tmp("rf-stale");
    let archive = r.join("a");
    fs::write(&archive, b"hello").unwrap();
    let sha = sha256_file(&archive).unwrap();
    let root = seed_root(&r, "v2", &sha);
    fs::write(root.join(UPGRADE_FAILED_NOTE), b"rootfs upgrade failed: old news\n").unwrap();
    assert_eq!(upgrade_failed_note(&root).as_deref().map(|n| n.contains("old news")), Some(true));
    assert_eq!(ensure_rootfs(&root, &archive, "v2", &sha, &r.join("cand"), 5, &GoodEx).unwrap(), false);
    assert_eq!(upgrade_failed_note(&root), None, "the current tree has no failed upgrade to report");
}

#[test]
fn bad_checksum_restores_good_backup_when_root_is_gone() {
    let r = tmp("rf-restore");
    let archive = r.join("a");
    fs::write(&archive, b"hello").unwrap();
    // state left by the old buggy flow: no root, good tree in a backup dir
    let root = seed_root(&r, "v1", "old");
    fs::rename(&root, r.join("debian-rootfs.backup-3")).unwrap();
    let res = ensure_rootfs(&root, &archive, "v2", "00", &r.join("cand"), 6, &GoodEx);
    assert_eq!(res.unwrap(), false);
    assert_eq!(fs::read(root.join("keep.txt")).unwrap(), b"user data");
    assert!(root.join(UPGRADE_FAILED_NOTE).exists());
}

#[test]
fn failed_extraction_midway_keeps_working_old_root() {
    struct Half;
    impl Extractor for Half {
        fn extract(&self, _: &Path, d: &Path) -> std::io::Result<()> {
            fs::write(d.join("partial"), b"x")?;
            Err(std::io::Error::other("no space left on device"))
        }
    }
    let r = tmp("rf-half");
    let archive = r.join("a");
    fs::write(&archive, b"hello").unwrap();
    let sha = sha256_file(&archive).unwrap();
    let root = seed_root(&r, "v1", "old");
    let res = ensure_rootfs(&root, &archive, "v2", &sha, &r.join("cand"), 7, &Half);
    assert_eq!(res.unwrap(), false);
    assert_eq!(fs::read(root.join("keep.txt")).unwrap(), b"user data");
    assert!(!r.join("cand").exists());
}

#[test]
fn no_root_and_bad_archive_fails_loudly_and_destroys_nothing() {
    let r = tmp("rf-none");
    let archive = r.join("a");
    fs::write(&archive, b"hello").unwrap();
    let root = r.join("debian-rootfs");
    assert!(ensure_rootfs(&root, &archive, "v2", "00", &r.join("cand"), 8, &GoodEx).is_err());
    assert!(!root.exists());
    // an invalid (junk) root with no backup is also left in place and the error surfaces
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("junk"), b"j").unwrap();
    assert!(ensure_rootfs(&root, &archive, "v2", "00", &r.join("cand"), 9, &GoodEx).is_err());
    assert!(root.join("junk").exists());
}


// ---- relaunch after the app process died: orphan survives, pidfile / port owner ----

use reev_supervisor::orphan;

const READY: &str = "#!/bin/sh\nexec /usr/bin/python3 -c \"\nimport http.server,os\nclass H(http.server.BaseHTTPRequestHandler):\n  def do_GET(s):\n    s.send_response(200);s.end_headers();s.wfile.write(b'{}')\nhttp.server.HTTPServer(('127.0.0.1',int(os.environ['PORT'])),H).serve_forever()\"\n";

/// A process that outlives its supervisor: spawned outside of it, reaped by a thread so it never
/// lingers as a zombie once killed. `marked` gives it our REEV_NODE_BIN/PORT environment.
fn spawn_orphan(root: &Path, cfg: &SupervisorConfig, marked: bool) -> u32 {
    let script = root.join("orphan.sh");
    fs::write(&script, WEDGED).unwrap();
    let mut cmd = std::process::Command::new("/bin/sh");
    cmd.arg(&script).env("PORT", cfg.port.to_string());
    if marked {
        cmd.env("REEV_NODE_BIN", cfg.paths.node_binary());
    }
    let mut child = cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
    let pid = child.id();
    std::thread::spawn(move || { let _ = child.wait(); });
    assert!(wait_for(|| !port_is_free(cfg.port), 10), "orphan never bound");
    pid
}

fn gone(pid: u32) -> bool {
    wait_for(|| !Path::new(&format!("/proc/{pid}")).exists(), 5)
}

#[test]
fn relaunch_reaps_orphan_named_in_pidfile() {
    let root = tmp("rl-pidfile");
    let mut cfg = fake_runtime(&root, READY);
    cfg.port = free_port();
    let pf = orphan::pidfile_path(&cfg.paths.files_dir);
    let pid = spawn_orphan(&root, &cfg, true);
    orphan::write_pidfile(&pf, pid).unwrap();
    let sup = Supervisor::new(cfg.clone());
    sup.start();
    assert!(wait_for(|| sup.state() == State::Ready, 20), "state={:?} tail={:?}", sup.state(), sup.tail());
    assert!(gone(pid), "orphan survived");
    sup.stop();
    assert!(wait_for(|| port_is_free(cfg.port), 5));
}

#[test]
fn relaunch_reaps_our_orphan_with_no_pidfile_via_port_owner() {
    let root = tmp("rl-noport");
    let mut cfg = fake_runtime(&root, READY);
    cfg.port = free_port();
    let pid = spawn_orphan(&root, &cfg, true);
    let sup = Supervisor::new(cfg.clone());
    sup.start();
    assert!(wait_for(|| sup.state() == State::Ready, 20), "state={:?} tail={:?}", sup.state(), sup.tail());
    assert!(gone(pid));
    sup.stop();
}

#[test]
fn foreign_listener_is_never_killed_and_start_fails_with_its_pid() {
    let root = tmp("rl-foreign");
    let mut cfg = fake_runtime(&root, READY);
    cfg.port = free_port();
    let pid = spawn_orphan(&root, &cfg, false);
    let sup = Supervisor::new(cfg.clone());
    sup.start();
    assert!(
        wait_for(|| matches!(sup.state(), State::Crashed { ref detail, .. } if detail.contains("held by another process") && detail.contains(&pid.to_string())), 10),
        "state={:?}", sup.state()
    );
    assert!(Path::new(&format!("/proc/{pid}")).exists(), "foreign process was killed");
    let _ = std::process::Command::new("kill").arg("-9").arg(pid.to_string()).status();
    assert!(gone(pid));
}

#[test]
fn stale_pidfile_with_dead_process_is_dropped_and_start_works() {
    let root = tmp("rl-stale");
    let mut cfg = fake_runtime(&root, READY);
    cfg.port = free_port();
    let pf = orphan::pidfile_path(&cfg.paths.files_dir);
    fs::create_dir_all(pf.parent().unwrap()).unwrap();
    fs::write(&pf, "4000000 12345\n").unwrap();
    let sup = Supervisor::new(cfg.clone());
    sup.start();
    assert!(wait_for(|| sup.state() == State::Ready, 20), "state={:?}", sup.state());
    assert!(sup.tail().iter().any(|l| l.contains("is gone")));
    sup.stop();
}

#[test]
fn pidfile_pid_reused_by_unrelated_process_is_not_killed() {
    let root = tmp("rl-reuse");
    let mut cfg = fake_runtime(&root, READY);
    cfg.port = free_port();
    let pf = orphan::pidfile_path(&cfg.paths.files_dir);
    let mut bystander = std::process::Command::new("/bin/sleep").arg("30").spawn().unwrap();
    let pid = bystander.id();
    fs::create_dir_all(pf.parent().unwrap()).unwrap();
    // right pid, wrong start time: what a reused pid looks like
    fs::write(&pf, format!("{pid} 1\n")).unwrap();
    let sup = Supervisor::new(cfg.clone());
    sup.start();
    assert!(wait_for(|| sup.state() == State::Ready, 20), "state={:?}", sup.state());
    assert!(bystander.try_wait().unwrap().is_none(), "bystander was killed");
    assert!(sup.tail().iter().any(|l| l.contains("was reused")));
    let _ = bystander.kill();
    let _ = bystander.wait();
    sup.stop();
}

#[test]
fn pidfile_is_written_while_running_and_cleared_when_child_exits() {
    let root = tmp("rl-life");
    let mut cfg = fake_runtime(&root, READY);
    cfg.port = free_port();
    let pf = orphan::pidfile_path(&cfg.paths.files_dir);
    let sup = Supervisor::new(cfg.clone());
    sup.start();
    assert!(wait_for(|| sup.state() == State::Ready, 20));
    let (pid, _) = orphan::read_pidfile(&pf).expect("pidfile written");
    assert_eq!(Some(pid), sup.pid());
    let _ = std::process::Command::new("kill").arg("-9").arg(pid.to_string()).status();
    assert!(wait_for(|| !pf.exists(), 5), "pidfile still names the dead child");
    sup.stop();
}

#[test]
fn the_cli_gets_its_own_temp_directory_under_the_cache() {
    let cfg = SupervisorConfig::new(paths(Path::new("/d")), PowerMode::Balanced);
    assert_eq!(cfg.tmp_dir(), Path::new("/d/cache/cli-tmp"));
    assert_eq!(
        cfg.build_env()["TMPDIR"],
        "/d/cache/cli-tmp",
        "the CLI temp must not be the cache root: the rootfs extraction scratch and the app's media previews live there"
    );
}

#[test]
fn trimming_the_cli_temp_clears_it_and_leaves_its_neighbours_alone() {
    let t = tempfile::tempdir().unwrap();
    let cache = t.path().join("cache");
    let cli = cache.join("cli-tmp");
    std::fs::create_dir_all(cli.join("npm-cache/_cacache")).unwrap();
    std::fs::write(cli.join("a.tmp"), vec![0u8; 1000]).unwrap();
    std::fs::write(cli.join("npm-cache/_cacache/b.bin"), vec![0u8; 2000]).unwrap();
    std::fs::write(cache.join("debian-rootfs.candidate"), b"keep").unwrap();
    std::fs::create_dir_all(cache.join("reev_media")).unwrap();
    std::fs::write(cache.join("reev_media/frame.png"), b"keep").unwrap();

    let (entries, bytes) = reev_supervisor::config::trim_cli_tmp(&cli);
    assert_eq!(entries, 2, "the file and the directory it found");
    assert_eq!(bytes, 3000);
    assert!(std::fs::read_dir(&cli).unwrap().next().is_none(), "the CLI temp is empty");
    assert!(cache.join("debian-rootfs.candidate").exists(), "the rootfs scratch is not ours to delete");
    assert!(cache.join("reev_media/frame.png").exists(), "the app's previews are not ours to delete");
}
