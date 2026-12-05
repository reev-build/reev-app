//! The shipped skill bundle is part of the host's skills catalog, not only of the model's per-turn list.
//! `Env::skill_roots` is shared by `skills/list` (the Skills page), `skills/catalog` (the composer
//! mention popup) and `skills/resolveSlash`, so one root covers all three.
use reev_extensions::rpc::register_all;
use reev_protocol::services::ServiceRegistry;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn call(r: &ServiceRegistry, m: &str, p: Value) -> Value {
    match r.dispatch(m, p).expect("host method") {
        Ok(v) => v,
        Err((c, msg)) => json!({"error": c, "msg": msg}),
    }
}

/// Seed the bundle exactly where the app puts it: `<home>/.zcode/assets/builtin_skills`.
fn seed_bundle(home: &Path) {
    let root = home.join(".zcode").join("assets").join("builtin_skills");
    fs::create_dir_all(root.join("pdf")).unwrap();
    fs::write(root.join("index.json"), json!({"skills": [{"name": "pdf"}]}).to_string()).unwrap();
    fs::write(root.join("pdf").join("SKILL.md"), "---\nname: pdf\ndescription: work with pdf files\n---\nbody").unwrap();
}

#[test]
fn list_catalog_and_slash_see_the_shipped_bundle() {
    let home = tempfile::tempdir().unwrap();
    seed_bundle(home.path());
    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, home.path().to_path_buf());

    let l = call(&r, "host/skills/list", json!({}));
    let skills = l["skills"].as_array().expect("skills array");
    assert!(
        skills.iter().any(|s| s["name"] == "pdf" && s["scope"] == "builtin"),
        "the bundle skill is missing from the page list: {l}"
    );

    let c = call(&r, "host/skills/catalog", json!({}));
    assert!(
        c["skills"].as_array().expect("catalog array").iter().any(|s| s["name"] == "pdf"),
        "the bundle skill is missing from the mention catalog: {c}"
    );

    let s = call(&r, "host/skills/resolveSlash", json!({"input": "/pdf rotate the scans"}));
    assert_eq!(s["match"]["name"], "pdf", "slash did not resolve a bundle skill: {s}");
    assert_eq!(s["match"]["arguments"], "rotate the scans");
}

#[test]
fn a_user_skill_with_the_same_name_wins_the_slash() {
    let home = tempfile::tempdir().unwrap();
    seed_bundle(home.path());
    let user = home.path().join(".zcode").join("skills").join("pdf");
    fs::create_dir_all(&user).unwrap();
    fs::write(user.join("SKILL.md"), "---\nname: pdf\ndescription: the user's own pdf skill\n---\nmine").unwrap();
    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, home.path().to_path_buf());

    let s = call(&r, "host/skills/resolveSlash", json!({"input": "/pdf"}));
    assert_eq!(s["match"]["prompt"], "mine", "the user's skill must beat the bundle on the same name: {s}");
}

#[test]
fn a_switched_off_bundle_skill_is_listed_disabled() {
    let home = tempfile::tempdir().unwrap();
    seed_bundle(home.path());
    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, home.path().to_path_buf());
    call(&r, "host/skills/setEnabled", json!({"skillId": "builtin:pdf", "enabled": false}));
    let l = call(&r, "host/skills/list", json!({}));
    let pdf = l["skills"].as_array().unwrap().iter().find(|s| s["id"] == "builtin:pdf").cloned().expect("bundle skill listed");
    assert_eq!(pdf["enabled"], false);
    let s = call(&r, "host/skills/resolveSlash", json!({"input": "/pdf"}));
    assert!(s["match"].is_null(), "a disabled skill must not resolve on slash: {s}");
}
