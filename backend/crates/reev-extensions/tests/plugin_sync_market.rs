use reev_extensions::{plugin_sync_market as pm, rpc::register_all};
use reev_protocol::services::ServiceRegistry;
use serde_json::{json, Value};
use std::{fs, path::Path};

fn plugin(root: &Path, dir: &str, name: &str) {
    let p = root.join(dir);
    fs::create_dir_all(p.join(".claude-plugin")).unwrap();
    fs::write(p.join(".claude-plugin/plugin.json"), json!({"name": name}).to_string()).unwrap();
    fs::write(p.join("README.md"), name).unwrap();
}
fn market(root: &Path, manifest: Value) {
    fs::create_dir_all(root.join(".claude-plugin")).unwrap();
    fs::write(root.join(".claude-plugin/marketplace.json"), manifest.to_string()).unwrap();
}
fn dir_src(root: &Path) -> Value { json!({"source": "directory", "path": root.to_string_lossy()}) }

#[test]
fn export_import_mirrors_selected_plugins_and_dependencies() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    market(a.path(), json!({"name": "mk", "metadata": {"pluginRoot": "plugins", "x": 1}, "plugins": [
        {"name": "one", "source": "./one", "dependencies": ["two@mk", "remote"]},
        {"name": "two"},
        {"name": "remote", "source": {"source": "github", "repo": "o/r"}},
        {"name": "unselected", "source": "./unselected"}]}));
    plugin(&a.path().join("plugins"), "one", "one");
    plugin(&a.path().join("plugins"), "two", "two");
    fs::create_dir_all(a.path().join("plugins/unselected")).unwrap();
    let e = pm::export("mk", &["one".into()], &dir_src(a.path()), 50 << 20).unwrap();
    assert_eq!(e["pluginNames"], json!(["one", "two", "remote"]));
    let r = pm::import(b.path(), e["archive"].as_str().unwrap(), 50 << 20).unwrap();
    assert_eq!(r["status"], "synced", "{r}");
    let t = Path::new(r["path"].as_str().unwrap());
    assert!(t.starts_with(b.path().join(".zcode/plugins/marketplace-sources")));
    let m: Value = serde_json::from_str(&fs::read_to_string(t.join("marketplace.json")).unwrap()).unwrap();
    assert_eq!(m["metadata"]["pluginRoot"], "plugins");
    assert_eq!(m["metadata"]["x"], 1);
    assert!(m.get("pluginRoot").is_none());
    assert_eq!(m["plugins"][0]["source"], "./one");
    assert_eq!(m["plugins"][1]["source"], "./two");
    assert_eq!(m["plugins"][2]["source"], json!({"source": "github", "repo": "o/r"}), "remote source stays a reference");
    assert!(t.join("plugins/one/README.md").is_file() && t.join("plugins/two/.claude-plugin/plugin.json").is_file());
    assert!(!t.join("plugins/unselected").exists());
    // same content -> same directory -> skipped, never overwritten
    let again = pm::import(b.path(), e["archive"].as_str().unwrap(), 50 << 20).unwrap();
    assert_eq!(again["status"], "skipped");
    assert!(fs::read_dir(b.path().join(".zcode/plugins/marketplace-sources")).unwrap().all(|d| !d.unwrap().file_name().to_string_lossy().starts_with(".importing-")));
}

#[test]
fn guards() {
    let a = tempfile::tempdir().unwrap();
    market(a.path(), json!({"name": "mk", "plugins": [
        {"name": "plain", "source": "./plain"},
        {"name": "esc", "source": "../outside"},
        {"name": "dep", "dependencies": ["x@other"]}]}));
    fs::create_dir_all(a.path().join("plain")).unwrap();
    fs::write(a.path().join("plain/secret.txt"), "s").unwrap();
    let ex = |names: &[&str], id: &str| pm::export(id, &names.iter().map(|s| s.to_string()).collect::<Vec<_>>(), &dir_src(a.path()), 50 << 20);
    assert!(ex(&["plain"], "mk").unwrap_err().contains("missing plugin manifest"), "directories without a manifest are never mirrored");
    assert!(ex(&["esc"], "mk").unwrap_err().contains("unsafe marketplace plugin source path"));
    assert!(ex(&["dep"], "mk").unwrap_err().contains("cross-marketplace"));
    assert!(ex(&["nope"], "mk").unwrap_err().contains("not found"));
    assert!(ex(&["plain"], "other").unwrap_err().contains("id mismatch"));
    assert!(ex(&[], "mk").unwrap_err().contains("missing marketplace plugin names"));
    assert!(pm::export("mk", &["plain".into()], &json!({"source": "github"}), 50 << 20).unwrap_err().contains("unsupported marketplace source"));
    plugin(a.path(), "plain", "plain");
    assert!(pm::export("mk", &["plain".into()], &dir_src(a.path()), 10).unwrap_err().starts_with("sizeLimit:selected:"));
    // settings source: remote-only entries need no local files
    let s = json!({"source": "settings", "marketplace": {"name": "s", "plugins": {"r": {"source": {"source": "npm", "package": "p"}}}}});
    let e = pm::export("s", &["r".into()], &s, 50 << 20).unwrap();
    assert_eq!(e["pluginNames"], json!(["r"]));
    // tampered archive: metadata id differs from the manifest
    assert!(pm::import(tempfile::tempdir().unwrap().path(), "!!", 50 << 20).is_err());
}

#[test]
fn rpc_roundtrip() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    market(a.path(), json!({"name": "mk", "plugins": [{"name": "one", "source": "./one"}]}));
    plugin(a.path(), "one", "one");
    let mk = |h: &Path| { let mut r = ServiceRegistry::with_defaults(); register_all(&mut r, h.to_path_buf()); r };
    let (ra, rb) = (mk(a.path()), mk(b.path()));
    let e = ra.dispatch("host/plugin-sync/exportMarketplaceSourceArchive", json!({"marketplaceId": "mk", "pluginNames": ["one"], "source": dir_src(a.path())})).unwrap().unwrap();
    let i = rb.dispatch("host/plugin-sync/importMarketplaceSourceArchive", json!({"archive": e["archive"]})).unwrap().unwrap();
    assert_eq!(i["status"], "synced");
    assert!(rb.dispatch("host/plugin-sync/importMarketplaceSourceArchive", json!({"archive": e["archive"], "overwrite": true})).unwrap().is_err());
}
