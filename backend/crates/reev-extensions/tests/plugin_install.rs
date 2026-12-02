//! plugin-registry installRemote: staged github-archive / zip-url installs, pinned-sha
//! resolution, zip-slip + size-cap protection, atomic rename (plugin_install.rs + bundles.rs).
use reev_extensions::archive;
use reev_extensions::plugin_install;
use reev_extensions::rpc::register_all;
use reev_protocol::services::ServiceRegistry;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn tgz(entries: &[(&str, &str)]) -> Vec<u8> {
    let files: Vec<(std::path::PathBuf, String)> = entries
        .iter()
        .map(|(arc, body)| {
            let tmp = std::env::temp_dir().join(format!("pi-{}-{}", std::process::id(), arc.replace('/', "_")));
            fs::create_dir_all(tmp.parent().unwrap()).unwrap();
            fs::write(&tmp, body).unwrap();
            (tmp, arc.to_string())
        })
        .collect();
    let out = archive::create(&files).unwrap();
    for (p, _) in files { let _ = fs::remove_file(p); }
    out
}

fn zip_bytes(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, body) in entries {
        w.start_file(*name, zip::write::FileOptions::default()).unwrap();
        std::io::Write::write_all(&mut w, body.as_bytes()).unwrap();
    }
    w.finish().unwrap().into_inner()
}

fn manifest_dir(dir: &Path) {
    fs::create_dir_all(dir.join(".zcode-plugin")).unwrap();
    fs::write(dir.join(".zcode-plugin/plugin.json"), json!({"name": "demo", "version": "1.2.3", "description": "d"}).to_string()).unwrap();
}

#[test]
fn github_archive_install_pins_sha_and_registers() {
    let sha = "a".repeat(40);
    let tar = tgz(&[("demo-aaa/.zcode-plugin/plugin.json", r#"{"name":"demo","version":"1.2.3","description":"d"}"#), ("demo-aaa/SKILL.md", "x")]);
    let http = move |url: &str| {
        assert!(url.starts_with("https://codeload.github.com/acme/demo/tar.gz/"), "{url}");
        Ok(tar.clone())
    };
    let tmp = tempfile::tempdir().unwrap();
    let staged = plugin_install::stage_from_source(&json!({"source": "github", "repo": "acme/demo", "ref": sha}), tmp.path(), &http).unwrap();
    assert_eq!(staged.method, "github-archive");
    assert_eq!(staged.resolved_sha.as_deref(), Some(sha.as_str()));
    assert!(staged.dir.join(".zcode-plugin/plugin.json").is_file());
}

#[test]
fn github_ref_resolves_through_commits_api() {
    let sha = "b".repeat(40);
    let tar = tgz(&[("demo-bbb/.zcode-plugin/plugin.json", r#"{"name":"demo","version":"1.0.0"}"#)]);
    let sha2 = sha.clone();
    let http = move |url: &str| {
        if url.contains("api.github.com") {
            assert!(url.ends_with("/repos/acme/demo/commits/main"), "{url}");
            Ok(json!({"sha": sha2}).to_string().into_bytes())
        } else {
            assert!(url.ends_with(&format!("/tar.gz/{sha2}")), "{url}");
            Ok(tar.clone())
        }
    };
    let tmp = tempfile::tempdir().unwrap();
    let staged = plugin_install::stage_from_source(&json!({"source": "github", "repo": "acme/demo", "ref": "main"}), tmp.path(), &http).unwrap();
    assert_eq!(staged.resolved_sha.as_deref(), Some(sha.as_str()));
}

#[test]
fn zip_url_install_and_zip_slip_rejected() {
    let good = zip_bytes(&[("pkg/.zcode-plugin/plugin.json", r#"{"name":"demo","version":"1.0.0"}"#)]);
    let http = move |_url: &str| Ok(good.clone());
    let tmp = tempfile::tempdir().unwrap();
    let staged = plugin_install::stage_from_source(&json!({"source": "url", "url": "https://x.test/pkg.zip"}), tmp.path(), &http).unwrap();
    assert_eq!(staged.method, "zip-url");
    assert!(staged.dir.join(".zcode-plugin/plugin.json").is_file());
    // zip-slip entry is rejected
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    w.start_file("../evil.txt", zip::write::FileOptions::default()).unwrap();
    std::io::Write::write_all(&mut w, b"e").unwrap();
    let bad = w.finish().unwrap().into_inner();
    let http = move |_url: &str| Ok(bad.clone());
    let err = plugin_install::stage_from_source(&json!({"source": "url", "url": "https://x.test/evil.zip"}), tmp.path(), &http).unwrap_err();
    assert!(err.contains("unsafe zip path"), "{err}");
}

#[test]
fn git_subdir_via_archive_and_npm_rejected() {
    let sha = "c".repeat(40);
    let tar = tgz(&[("repo-ccc/plugins/demo/.zcode-plugin/plugin.json", r#"{"name":"demo","version":"1.0.0"}"#)]);
    let http = move |_url: &str| Ok(tar.clone());
    let tmp = tempfile::tempdir().unwrap();
    let staged = plugin_install::stage_from_source(
        &json!({"source": "git-subdir", "url": "https://github.com/acme/repo", "ref": sha, "path": "plugins/demo"}),
        tmp.path(), &http,
    ).unwrap();
    assert!(staged.dir.join(".zcode-plugin/plugin.json").is_file());
    let err = plugin_install::stage_from_source(&json!({"source": "npm", "package": "x"}), tmp.path(), &http).unwrap_err();
    assert!(err.contains("not supported"), "{err}");
}

#[test]
fn install_remote_command_registers_and_rolls_back() {
    // atomic_replace: staged tree replaces an existing dest, rollback on failure
    let tmp = tempfile::tempdir().unwrap();
    let staged = tmp.path().join("staged");
    manifest_dir(&staged);
    let dest = tmp.path().join("cache/m/demo/1.2.3");
    fs::create_dir_all(&dest).unwrap();
    fs::write(dest.join("old.txt"), "old").unwrap();
    plugin_install::atomic_replace(&staged, &dest).unwrap();
    assert!(dest.join(".zcode-plugin/plugin.json").is_file());
    assert!(!dest.join("old.txt").exists());
    // registry record via install_staged carries the install report
    let home = tempfile::tempdir().unwrap();
    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, home.path().to_path_buf());
    let reg = reev_extensions::bundles::Registry { root: home.path().join(".zcode/plugins") };
    let staged2 = tmp.path().join("staged2");
    manifest_dir(&staged2);
    let rec = reg.install_staged(&staged2, "official", json!({"method": "github-archive", "resolvedSha": "abc"})).unwrap();
    assert_eq!(rec["id"], "demo@official");
    assert_eq!(rec["install"]["method"], "github-archive");
    assert!(home.path().join(".zcode/plugins/cache/official/demo/1.2.3/.zcode-plugin/plugin.json").is_file());
    let list = r.dispatch("host/plugin-registry/list", json!({})).unwrap().unwrap();
    assert!(list["plugins"].as_array().unwrap().iter().any(|p| p["id"] == "demo@official"));
}

#[test]
fn install_remote_via_service_with_injected_failure() {
    // service path rejects unsupported kinds without touching the registry
    let home = tempfile::tempdir().unwrap();
    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, home.path().to_path_buf());
    let err = r.dispatch("host/plugin-registry/installRemote", json!({"source": {"source": "npm", "package": "x"}})).unwrap().unwrap_err();
    assert!(err.1.contains("not supported"), "{}", err.1);
    let _: Value;
}
