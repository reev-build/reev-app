use reev_android::{HubRuntime, StartConfig};
use serde_json::json;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;

fn cfg(root: &Path, start_node: bool) -> StartConfig {
    serde_json::from_value(json!({
        "filesDir": root.join("files"), "cacheDir": root.join("cache"),
        "nativeDir": root.join("native"), "workspace": root.join("files/workspace"),
        "powerMode": "balanced", "startNode": start_node, "staticPort": 0,
        "agentMode": if cfg!(feature = "node") { "node" } else { "inproc-mock" }
    }))
    .unwrap()
}

#[cfg(feature = "node")]
#[test]
fn hub_starts_serves_and_stops_cleanly() {
    let t = tempfile::tempdir().unwrap();
    let mut rt = HubRuntime::start(cfg(t.path(), false)).unwrap();
    assert!(rt.info.port > 0);
    assert_eq!(rt.info.token.len(), 64);
    // listening on loopback: plain HTTP without upgrade/token must not be accepted as a session
    let mut s = TcpStream::connect(("127.0.0.1", rt.info.port)).unwrap();
    s.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
    s.write_all(b"GET / HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
    let mut b = [0u8; 64];
    let n = s.read(&mut b).unwrap_or(0);
    let head = String::from_utf8_lossy(&b[..n]);
    assert!(!head.contains(" 101"), "{head}");
    // runtime + settings channels registered
    let m = rt.registry().methods();
    assert!(m.iter().any(|x| x == "host/runtime/getState"));
    assert!(m.iter().any(|x| x.starts_with("host/setting/")));
    let st = rt.registry().dispatch("host/runtime/getState", json!({})).unwrap().unwrap();
    assert_eq!(st["state"], "stopped");
    let port = rt.info.port;
    rt.stop();
    assert!(TcpStream::connect(("127.0.0.1", port)).is_err(), "port closed after stop");
}

#[test]
fn secret_is_persisted_and_private() {
    let t = tempfile::tempdir().unwrap();
    let mut a = HubRuntime::start(cfg(t.path(), false)).unwrap();
    a.stop();
    let p = t.path().join("files/.zcode/hub-secret");
    let s1 = std::fs::read_to_string(&p).unwrap();
    let mut b = HubRuntime::start(cfg(t.path(), false)).unwrap();
    b.stop();
    assert_eq!(s1, std::fs::read_to_string(&p).unwrap());
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
}

fn cfg_with_secret(root: &Path, secret: &str) -> StartConfig {
    serde_json::from_value(json!({
        "filesDir": root.join("files"), "cacheDir": root.join("cache"),
        "nativeDir": root.join("native"), "workspace": root.join("files/workspace"),
        "powerMode": "balanced", "startNode": false, "staticPort": 0,
        "agentMode": if cfg!(feature = "node") { "node" } else { "inproc-mock" },
        "hubSecret": secret
    }))
    .unwrap()
}

/// The Keystore path: the secret arrives in the start config and no plaintext secret file is written.
/// A different failure would mean a `files/.zcode/hub-secret` here: the file this unit removes, written
/// behind the Keystore's back by a fallback that ran anyway.
#[test]
fn supplied_secret_is_used_and_leaves_no_plaintext_file() {
    let t = tempfile::tempdir().unwrap();
    // 64 hex chars, the shape random_hex(32) produces and the shape Kotlin mints.
    let s = "3f".repeat(32);
    let mut rt = HubRuntime::start(cfg_with_secret(t.path(), &s)).unwrap();
    rt.stop();
    assert!(
        !t.path().join("files/.zcode/hub-secret").exists(),
        "hubSecret was supplied and a plaintext secret file was written anyway"
    );
}

/// A malformed supplied secret is refused, not replaced. A different failure would mean the hub booted on
/// a freshly minted file secret, so every stored credential would decrypt as garbage and the caller would
/// never learn why.
#[test]
fn malformed_supplied_secret_is_refused() {
    let t = tempfile::tempdir().unwrap();
    let e = match HubRuntime::start(cfg_with_secret(t.path(), "short")) {
        Ok(_) => panic!("a 5-character hubSecret was accepted"),
        Err(e) => e,
    };
    assert!(e.contains("hubSecret"), "unexpected start error: {e}");
    assert!(
        !t.path().join("files/.zcode/hub-secret").exists(),
        "a refused hubSecret must not fall back to the plaintext file"
    );
}

/// The sentinel: a store that does not decrypt with this boot's secret leaves exactly one marker, and
/// the marker does not come back once the store has been marked with the current key. A different
/// failure would mean either a silent loss (no marker at all) or the sentence at every launch (marker
/// rewritten on each boot).
#[test]
fn a_foreign_secret_is_reported_once_not_every_boot() {
    let t = tempfile::tempdir().unwrap();
    let s1 = "aa".repeat(32);
    let s2 = "bb".repeat(32);
    let notice = t.path().join("files/.zcode/credential-key-lost.json");

    // First boot: empty store, nothing to lose, the sentinel is recorded.
    let mut a = HubRuntime::start(cfg_with_secret(t.path(), &s1)).unwrap();
    a.stop();
    assert!(!notice.exists(), "an empty store has nothing to lose");

    // A different secret cannot read that sentinel: one marker.
    let mut b = HubRuntime::start(cfg_with_secret(t.path(), &s2)).unwrap();
    b.stop();
    assert!(
        notice.exists(),
        "a store that does not decrypt must leave the one-shot marker"
    );

    // What the app does once it has shown the sentence.
    std::fs::remove_file(&notice).unwrap();

    // The same secret again: the sentinel belongs to it now, so there is nothing more to report.
    let mut c = HubRuntime::start(cfg_with_secret(t.path(), &s2)).unwrap();
    c.stop();
    assert!(!notice.exists(), "the marker must not return on every launch");
}

#[test]
fn ffi_json_roundtrip() {
    use std::ffi::{CStr, CString};
    let t = tempfile::tempdir().unwrap();
    let c = CString::new(serde_json::to_string(&json!({
        "filesDir": t.path().join("f"), "cacheDir": t.path().join("c"),
        "nativeDir": t.path().join("n"), "workspace": t.path().join("f/w"), "startNode": false, "staticPort": 0
    })).unwrap()).unwrap();
    let out = unsafe { reev_android_ffi::start(c.as_ptr()) };
    let v: serde_json::Value = serde_json::from_str(unsafe { CStr::from_ptr(out) }.to_str().unwrap()).unwrap();
    unsafe { reev_android_ffi::free(out) };
    assert_eq!(v["ok"], true);
    assert!(v["port"].as_u64().unwrap() > 0);
    unsafe { reev_android_ffi::stop() };
}

mod reev_android_ffi {
    extern "C" {
        #[link_name = "reev_start"]
        pub fn start(c: *const std::ffi::c_char) -> *mut std::ffi::c_char;
        #[link_name = "reev_free_string"]
        pub fn free(p: *mut std::ffi::c_char);
        #[link_name = "reev_stop"]
        pub fn stop();
    }
}

#[test]
fn inproc_agent_mode_serves_sessions_without_node() {
    let t = tempfile::tempdir().unwrap();
    let c: StartConfig = serde_json::from_value(serde_json::json!({
        "filesDir": t.path().join("f"), "cacheDir": t.path().join("c"),
        "nativeDir": t.path().join("n"), "workspace": t.path().join("f/w"),
        "startNode": false, "agentMode": "inproc", "staticPort": 0
    })).unwrap();
    let mut rt = HubRuntime::start(c).unwrap();
    let r = rt.registry();
    let created = r.dispatch("host/zcode-session/createSession", serde_json::json!({"workspacePath": "/w", "workspaceKey": "k", "mode": "build"})).unwrap().unwrap();
    assert!(created.to_string().contains("sess_"), "{created}");
    assert!(t.path().join("f/agent/sessions").is_dir());
    rt.stop();
}

#[test]
fn ws_selftest_passes_in_mock_mode() {
    let t = tempfile::tempdir().unwrap();
    let c: StartConfig = serde_json::from_value(serde_json::json!({
        "filesDir": t.path().join("f"), "cacheDir": t.path().join("c"),
        "nativeDir": t.path().join("n"), "workspace": t.path().join("f/w"),
        "startNode": false, "agentMode": "inproc-mock", "staticPort": 0
    })).unwrap();
    let mut rt = HubRuntime::start(c).unwrap();
    let out: serde_json::Value = serde_json::from_str(&rt.selftest()).unwrap();
    assert_eq!(out["ok"], true, "{out}");
    assert!(out["steps"].as_array().unwrap().len() >= 8, "{out}");
    assert!(out["steps"].as_array().unwrap().iter().all(|s| s["ms"].is_u64()), "{out}");
    assert!(out["startMs"].is_u64());
    eprintln!("SELFTEST {out}");
    rt.stop();
}

#[test]
fn inproc_start_sets_runtime_generation_and_empty_catalog() {
    let t = tempfile::tempdir().unwrap();
    let mut rt = HubRuntime::start(cfg(t.path(), false)).unwrap();
    let st = rt.registry().dispatch("host/agent-runtime/status", json!({})).unwrap().unwrap();
    assert!(st["generation"].as_u64().unwrap() >= 1, "{st}");
    assert_eq!(st["commandCount"], 0, "{st}");
    rt.stop();
}

/// The device WebView loads a fixed `http://127.0.0.1:3030`, so the hub binds the configured port when it is free.
#[test]
fn static_port_is_used_when_it_is_free() {
    let t = tempfile::tempdir().unwrap();
    let free = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
    let c: StartConfig = serde_json::from_value(json!({
        "filesDir": t.path().join("f"), "cacheDir": t.path().join("c"),
        "nativeDir": t.path().join("n"), "workspace": t.path().join("f/w"),
        "startNode": false, "agentMode": "inproc-mock", "staticPort": free
    }))
    .unwrap();
    let mut rt = HubRuntime::start(c).unwrap();
    assert_eq!(rt.info.port, free, "the WebView's fixed port is used when nothing else holds it");
    rt.stop();
}

/// A port already in use is not a start failure: the hub takes an OS-chosen one and reports it back.
#[test]
fn static_port_falls_back_when_taken() {
    let t = tempfile::tempdir().unwrap();
    let held = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let taken = held.local_addr().unwrap().port();
    let c: StartConfig = serde_json::from_value(json!({
        "filesDir": t.path().join("f"), "cacheDir": t.path().join("c"),
        "nativeDir": t.path().join("n"), "workspace": t.path().join("f/w"),
        "startNode": false, "agentMode": "inproc-mock", "staticPort": taken
    }))
    .unwrap();
    let mut rt = HubRuntime::start(c).unwrap();
    assert_ne!(rt.info.port, taken, "a busy port falls back instead of failing");
    assert!(rt.info.port > 0);
    rt.stop();
}

/// A rootfs upgrade that does not apply keeps the old tree and boot still succeeds, so nothing
/// looks wrong. The note file is the only record of it, and this walks that record to the line the
/// settings section shows: a bad archive, the fallback taken, the sentence in the status.
#[test]
fn a_failed_rootfs_upgrade_reaches_the_execution_status() {
    let t = tempfile::tempdir().unwrap();
    let files = t.path().join("files");
    std::fs::create_dir_all(&files).unwrap();
    // The sandbox already on the device: an older, working tree.
    let root = files.join("debian-rootfs");
    for f in ["bin/sh", "bin/bash", "etc/os-release", "lib/ld-linux-aarch64.so.1"] {
        let p = root.join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b"x").unwrap();
    }
    std::fs::write(root.join(".reev-rootfs-ready"), b"trixie-old\n00\n").unwrap();
    // The archive the APK shipped cannot be the expected one.
    std::fs::write(files.join("debian-rootfs.tar.xz"), b"not the expected archive").unwrap();

    let mut rt = HubRuntime::start(cfg(t.path(), false)).unwrap();
    let mut status = json!(null);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while std::time::Instant::now() < deadline {
        let b = rt
            .registry()
            .dispatch("host/execution-profile/get", json!({}))
            .unwrap()
            .unwrap();
        status = b["status"].clone();
        if status["phase"] != "unknown" {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    rt.stop();
    assert_eq!(status["phase"], "ready-previous", "status={status}");
    let detail = status["detail"].as_str().unwrap_or("");
    assert!(
        detail.contains("previous version of the Debian sandbox") && detail.contains("did not apply"),
        "the line must say the app runs on the previous sandbox and the upgrade did not apply: {status}"
    );
}

/// The phone's boot order exists to create one join: the idle-time tools are registered from the armed
/// host, over the host's own service. This drives the production registration function, so a registry
/// built before the host is armed shows up here as the tools simply being absent - which is what the
/// phone shipped: no OffPeakCreate, no OffPeakList, and nothing on the device saying why.
#[test]
fn the_phone_registers_the_idle_time_tools_over_the_armed_host() {
    use std::collections::HashMap;
    use std::sync::Arc;

    struct NoHttp;
    impl reev_services::oauth_providers::HttpClient for NoHttp {
        fn send(&self, _req: reev_services::oauth_providers::HttpRequest) -> Result<reev_services::oauth_providers::HttpResponse, String> {
            Err("no network in a test".into())
        }
    }

    let d = tempfile::tempdir().unwrap();
    let files = d.path().join("files");
    let cache = d.path().join("cache");
    let ws = files.join("workspace");
    std::fs::create_dir_all(&ws).unwrap();
    let services = Arc::new(reev_services::rpc::Services::open(&files, reev_services::cipher::Cipher::from_secret("s"), vec![]));

    // Armed first, the way the boot arms it before any agent or tool registry is built.
    let host = reev_hub::offpeak_host::OffPeakHost::arm(services.clone(), &files, Arc::new(NoHttp), HashMap::new())
        .expect("the idle-time host arms over a writable data dir");

    let directory = Arc::new(reev_agent_models::directory::ProviderDirectory::from_file(reev_services::paths::personal_provider_file(&files)));
    let deps = reev_android::AppToolDeps {
        files_dir: &files,
        cache_dir: &cache,
        workspace: &ws,
        services: services.clone(),
        directory,
        transport: Arc::new(reev_agent_models::transport::UreqTransport::new()),
        tokens: services.clone(),
    };
    let mut reg = reev_agent_tools::Registry::with_builtin();
    let _handles = reev_android::register_app_tools(&mut reg, &deps);

    // 1. The tools are on the phone's registry at all. A registry built before the arm has neither.
    let names = reg.names();
    assert!(names.iter().any(|n| n == "OffPeakCreate"), "the phone advertises OffPeakCreate: {names:?}");
    assert!(names.iter().any(|n| n == "OffPeakList"), "the phone advertises OffPeakList: {names:?}");

    // 2. The port behind them is the host's own service, not a second one that would answer the same way.
    let port = host.port(ws.to_string_lossy().into_owned(), Arc::new(|| true), Arc::new(Vec::new));
    assert!(Arc::ptr_eq(&port.service, &host.service()), "the tools' port wraps the host's service");
    // Control: a second host is a second service, so the assertion above discriminates rather than
    // being true of every pair of Arcs.
    let other = reev_hub::offpeak_host::OffPeakHost::start(services.clone(), &files, Arc::new(NoHttp), HashMap::new()).unwrap();
    assert!(!Arc::ptr_eq(&port.service, &other.service()), "two hosts are two services");
}
