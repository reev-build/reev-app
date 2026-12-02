use reev_extensions::{archive, plugin_sync as ps};
use serde_json::{json, Value};
use std::{fs, path::{Path, PathBuf}};

fn mk_plugin(root: &Path, dir: &str, name: &str) -> PathBuf {
    let p = root.join(dir);
    fs::create_dir_all(p.join(".claude-plugin")).unwrap();
    fs::create_dir_all(p.join("skills/s1")).unwrap();
    fs::write(p.join(".claude-plugin/plugin.json"), json!({"name": name, "description": "d", "version": "1.0.0"}).to_string()).unwrap();
    fs::write(p.join("skills/s1/SKILL.md"), "---\nname: s1\n---\nx").unwrap();
    p
}
fn set_cfg(home: &Path, dirs: &[&Path], enabled: Value) {
    let c = ps::config_path(home);
    fs::create_dir_all(c.parent().unwrap()).unwrap();
    fs::write(c, json!({"other": 1, "plugins": {"dirs": dirs.iter().map(|d| d.to_string_lossy()).collect::<Vec<_>>(), "enabledPlugins": enabled}}).to_string()).unwrap();
}
fn export_all(home: &Path) -> String {
    let ids: Vec<String> = ps::candidates(home).iter().map(|c| c["id"].as_str().unwrap().to_string()).collect();
    ps::export(home, &ids, ps::MAX_ARCHIVE).unwrap()["archive"].as_str().unwrap().to_string()
}

#[test]
fn candidates_export_import_roundtrip() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let p = mk_plugin(&a.path().join("src"), "alpha", "alpha");
    set_cfg(a.path(), &[&p], json!({"alpha@inline": false}));
    let c = ps::candidates(a.path());
    assert_eq!(c.len(), 1);
    assert_eq!(c[0]["pluginId"], "alpha@inline");
    assert_eq!(c[0]["enabledOverride"], false);
    assert_eq!(c[0]["componentTypes"], json!(["skills"]));
    let arch = export_all(a.path());
    let r = ps::import(b.path(), &arch, ps::MAX_ARCHIVE).unwrap();
    assert_eq!(r["results"][0]["status"], "synced", "{r}");
    let target = ps::plugin_root(b.path()).join("alpha");
    assert!(target.join("skills/s1/SKILL.md").is_file());
    let cfg: Value = serde_json::from_str(&fs::read_to_string(ps::config_path(b.path())).unwrap()).unwrap();
    assert_eq!(cfg["plugins"]["enabledPlugins"]["alpha@inline"], false);
    assert!(cfg["plugins"]["dirs"][0].as_str().unwrap().ends_with("plugins/alpha"));
    // the imported plugin is now a candidate on the remote, and the leftover staging dir is gone
    assert_eq!(ps::candidates(b.path()).len(), 1);
    assert!(fs::read_dir(ps::plugin_root(b.path())).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().starts_with(".importing-")));
}

#[test]
fn conflicts_are_skipped_never_overwritten() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let p = mk_plugin(&a.path().join("src"), "alpha", "alpha");
    set_cfg(a.path(), &[&p], json!({}));
    let arch = export_all(a.path());
    // target dir exists
    let t = ps::plugin_root(b.path()).join("alpha");
    fs::create_dir_all(&t).unwrap();
    fs::write(t.join("keep.txt"), "mine").unwrap();
    let r = ps::import(b.path(), &arch, ps::MAX_ARCHIVE).unwrap();
    assert_eq!(r["results"][0]["status"], "skipped");
    assert_eq!(fs::read_to_string(t.join("keep.txt")).unwrap(), "mine");
    assert!(!t.join(".claude-plugin").exists());
    // same plugin id configured under another dir
    let c = tempfile::tempdir().unwrap();
    let other = mk_plugin(&c.path().join("x"), "elsewhere", "alpha");
    set_cfg(c.path(), &[&other], json!({}));
    let r = ps::import(c.path(), &arch, ps::MAX_ARCHIVE).unwrap();
    assert_eq!(r["results"][0]["status"], "skipped");
    assert!(r["results"][0]["path"].as_str().unwrap().ends_with("elsewhere"));
    assert!(!ps::plugin_root(c.path()).join("alpha").exists());
    // statuses agree
    let s = ps::remote_statuses(b.path(), &[("alpha@inline".into(), "alpha".into())]).unwrap();
    assert_eq!(s[0]["reason"], "targetExists");
    let s = ps::remote_statuses(c.path(), &[("ALPHA@inline".into(), "zzz".into())]).unwrap();
    assert_eq!(s[0]["reason"], "samePluginId");
    assert!(ps::remote_statuses(c.path(), &[("a@inline".into(), "../x".into())]).is_err());
}

#[test]
fn config_write_failure_rolls_back_the_directory() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let p = mk_plugin(&a.path().join("src"), "alpha", "alpha");
    set_cfg(a.path(), &[&p], json!({}));
    let arch = export_all(a.path());
    // config.json is a directory, so the atomic write fails after the dir was moved into place
    fs::create_dir_all(ps::config_path(b.path())).unwrap();
    let r = ps::import(b.path(), &arch, ps::MAX_ARCHIVE).unwrap();
    assert_eq!(r["results"][0]["status"], "failed", "{r}");
    assert!(!ps::plugin_root(b.path()).join("alpha").exists(), "rolled back");
    // after fixing the config, a retry succeeds (it is not mistaken for already installed)
    fs::remove_dir_all(ps::config_path(b.path())).unwrap();
    let r = ps::import(b.path(), &arch, ps::MAX_ARCHIVE).unwrap();
    assert_eq!(r["results"][0]["status"], "synced", "{r}");
}

fn b64(bytes: &[u8]) -> String { use base64::Engine; base64::engine::general_purpose::STANDARD.encode(bytes) }

#[test]
fn bad_archives_and_limits() {
    let a = tempfile::tempdir().unwrap();
    let p = mk_plugin(&a.path().join("src"), "alpha", "alpha");
    set_cfg(a.path(), &[&p], json!({}));
    let ids: Vec<String> = ps::candidates(a.path()).iter().map(|c| c["id"].as_str().unwrap().to_string()).collect();
    // export limits and unknown ids
    assert!(ps::export(a.path(), &ids, 10).unwrap_err().starts_with("sizeLimit:selected:"));
    assert!(ps::export(a.path(), &["nope".into()], ps::MAX_ARCHIVE).unwrap_err().contains("not found"));
    // import over the cap
    let arch = export_all(a.path());
    let b = tempfile::tempdir().unwrap();
    assert!(ps::import(b.path(), &arch, 100).unwrap_err().starts_with("sizeLimit:"));
    // manifest id mismatch: metadata claims another id
    let tmp = tempfile::tempdir().unwrap();
    let meta = tmp.path().join(ps::METADATA_PATH);
    fs::write(&meta, json!({"plugins": [{"name": "alpha", "pluginId": "evil@inline", "directoryName": "alpha"}]}).to_string()).unwrap();
    let tar = archive::create(&[(p.clone(), "alpha".into()), (meta.clone(), ps::METADATA_PATH.into())]).unwrap();
    let r = ps::import(b.path(), &b64(&tar), ps::MAX_ARCHIVE).unwrap();
    assert_eq!(r["results"][0]["status"], "failed");
    assert!(r["results"][0]["error"].as_str().unwrap().contains("id mismatch"));
    assert!(!ps::plugin_root(b.path()).join("alpha").exists());
    // path traversal in metadata directory name never touches the filesystem outside the root
    fs::write(&meta, json!({"plugins": [{"name": "alpha", "pluginId": "alpha@inline", "directoryName": "../escape"}]}).to_string()).unwrap_err_or_ok();
    let tar = archive::create(&[(meta.clone(), ps::METADATA_PATH.into())]).unwrap();
    assert!(ps::import(b.path(), &b64(&tar), ps::MAX_ARCHIVE).is_err());
    assert!(!b.path().join(".zcode/escape").exists());
    // garbage input
    assert!(ps::import(b.path(), "!!!", ps::MAX_ARCHIVE).is_err());
    assert_eq!(ps::check_write_access(b.path())["writable"], true);
}
trait OkOrErr { fn unwrap_err_or_ok(self); }
impl<T, E> OkOrErr for Result<T, E> { fn unwrap_err_or_ok(self) { let _ = self; } }

#[test]
fn rpc_channel_roundtrip() {
    use reev_extensions::rpc::register_all;
    use reev_protocol::services::ServiceRegistry;
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let p = mk_plugin(&a.path().join("src"), "alpha", "alpha");
    set_cfg(a.path(), &[&p], json!({}));
    let mk = |h: &Path| { let mut r = ServiceRegistry::with_defaults(); register_all(&mut r, h.to_path_buf()); r };
    let (ra, rb) = (mk(a.path()), mk(b.path()));
    let l = ra.dispatch("host/plugin-sync/listLocalUserPluginCandidates", json!({})).unwrap().unwrap();
    let id = l["candidates"][0]["id"].clone();
    let e = ra.dispatch("host/plugin-sync/exportPluginsArchive", json!({"pluginIds": [id]})).unwrap().unwrap();
    let i = rb.dispatch("host/plugin-sync/importPluginsArchive", json!({"archive": e["archive"]})).unwrap().unwrap();
    assert_eq!(i["results"][0]["status"], "synced");
    assert!(rb.dispatch("host/plugin-sync/importPluginsArchive", json!({"archive": e["archive"], "overwrite": true})).unwrap().is_err());
    let st = rb.dispatch("host/plugin-sync/listRemoteUserPluginStatuses", json!({"plugins": [{"pluginId": "alpha@inline", "directoryName": "alpha"}]})).unwrap().unwrap();
    assert_eq!(st["statuses"][0]["exists"], true);
    assert!(ra.dispatch("host/plugin-sync/exportPluginsArchive", json!({"pluginIds": ["nope"]})).unwrap().is_err());
}
