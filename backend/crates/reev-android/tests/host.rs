use reev_android::{HubRuntime, StartConfig};
use serde_json::json;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;

fn cfg(root: &Path, start_node: bool) -> StartConfig {
    serde_json::from_value(json!({
        "filesDir": root.join("files"), "cacheDir": root.join("cache"),
        "nativeDir": root.join("native"), "workspace": root.join("files/workspace"),
        "powerMode": "balanced", "startNode": start_node,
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

#[test]
fn ffi_json_roundtrip() {
    use std::ffi::{CStr, CString};
    let t = tempfile::tempdir().unwrap();
    let c = CString::new(serde_json::to_string(&json!({
        "filesDir": t.path().join("f"), "cacheDir": t.path().join("c"),
        "nativeDir": t.path().join("n"), "workspace": t.path().join("f/w"), "startNode": false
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
        "startNode": false, "agentMode": "inproc"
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
        "startNode": false, "agentMode": "inproc-mock"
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
