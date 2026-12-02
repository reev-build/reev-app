//! Files-tab mutations through the real ServiceRegistry dispatch (host/file/*).
use reev_protocol::services::ServiceRegistry;
use serde_json::{json, Value};

fn ok(r: &ServiceRegistry, m: &str, p: Value) -> Value {
    r.dispatch(m, p).unwrap_or_else(|| panic!("not a host method: {m}")).unwrap_or_else(|(c, e)| panic!("{m}: {c}: {e}"))
}

#[test]
fn create_rename_delete_via_dispatch() {
    let d = std::env::temp_dir().join(format!("fm-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let r = ServiceRegistry::with_defaults();
    let dir = d.join("New Folder");
    ok(&r, "host/file/createDirectory", json!({"path": dir.to_string_lossy()}));
    assert!(dir.is_dir());
    let f = dir.join("a.txt");
    ok(&r, "host/file/createFile", json!({"path": f.to_string_lossy()}));
    assert!(f.is_file());
    assert!(r.dispatch("host/file/createFile", json!({"path": f.to_string_lossy()})).unwrap().is_err(), "no overwrite");
    let g = dir.join("b.txt");
    ok(&r, "host/file/rename", json!({"path": f.to_string_lossy(), "newPath": g.to_string_lossy()}));
    assert!(g.is_file() && !f.exists());
    assert!(r.dispatch("host/file/deletePath", json!({"path": "relative"})).unwrap().is_err());
    ok(&r, "host/file/deletePath", json!({"path": dir.to_string_lossy()}));
    assert!(!dir.exists());
    let _ = std::fs::remove_dir_all(&d);
}
