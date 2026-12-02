use reev_extensions::{archive, rpc::register_all};
use reev_protocol::services::ServiceRegistry;
use serde_json::{json, Value};
use std::fs;

fn call(r: &ServiceRegistry, m: &str, p: Value) -> Value {
    match r.dispatch(m, p).expect("host method") { Ok(v) => v, Err((c, msg)) => json!({"error": c, "msg": msg}) }
}
fn mk(home: &std::path::Path) -> ServiceRegistry {
    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, home.to_path_buf());
    r
}
fn skill(root: &std::path::Path, dir: &str, name: &str) {
    fs::create_dir_all(root.join(dir).join("scripts")).unwrap();
    fs::write(root.join(dir).join("SKILL.md"), format!("---\nname: {name}\ndescription: d {name}\n---\nbody")).unwrap();
    let sh = root.join(dir).join("scripts/run.sh");
    fs::write(&sh, "#!/bin/sh\necho hi").unwrap();
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; fs::set_permissions(&sh, fs::Permissions::from_mode(0o755)).unwrap(); }
}

#[test]
fn export_import_roundtrip_and_skips() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    skill(&a.path().join(".zcode/skills"), "alpha", "Alpha");
    skill(&a.path().join(".zcode/skills"), "grp/beta", "Beta");
    skill(&a.path().join(".agents/skills"), "alpha", "Alpha"); // covered by the zcode root, hidden
    skill(&a.path().join(".agents/skills"), "gamma", "Gamma");
    let ra = mk(a.path());
    let c = call(&ra, "host/skill-sync/listLocalUserSkillCandidates", json!({}));
    let names: Vec<&str> = c["candidates"].as_array().unwrap().iter().map(|x| x["directoryName"].as_str().unwrap()).collect();
    assert_eq!(names, vec!["alpha", "gamma", "grp/beta"]);
    let ids: Vec<Value> = c["candidates"].as_array().unwrap().iter().map(|x| x["id"].clone()).collect();
    let e = call(&ra, "host/skill-sync/exportSkillsArchive", json!({"skillIds": ids}));
    assert!(e["archiveBytes"].as_u64().unwrap() > 100);
    // import on a fresh hub
    let rb = mk(b.path());
    let i = call(&rb, "host/skill-sync/importSkillsArchive", json!({"archive": e["archive"]}));
    let st: Vec<&str> = i["results"].as_array().unwrap().iter().map(|x| x["status"].as_str().unwrap()).collect();
    assert_eq!(st, vec!["synced", "synced", "synced"], "{i}");
    assert!(b.path().join(".zcode/skills/grp/beta/scripts/run.sh").is_file());
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; assert!(fs::metadata(b.path().join(".zcode/skills/alpha/scripts/run.sh")).unwrap().permissions().mode() & 0o111 != 0); }
    // second import: everything skipped, nothing overwritten
    fs::write(b.path().join(".zcode/skills/alpha/SKILL.md"), "---\nname: Alpha\ndescription: local edit\n---\n").unwrap();
    let i2 = call(&rb, "host/skill-sync/importSkillsArchive", json!({"archive": e["archive"]}));
    assert!(i2["results"].as_array().unwrap().iter().all(|x| x["status"] == "skipped"));
    assert!(fs::read_to_string(b.path().join(".zcode/skills/alpha/SKILL.md")).unwrap().contains("local edit"));
    // remote status: by directory and by skill name
    let s = call(&rb, "host/skill-sync/listRemoteUserSkillStatuses", json!({"directoryNames": ["alpha", "zzz", "renamed"], "skills": [{"directoryName":"renamed","name":"alpha"}]}));
    let ex: Vec<bool> = s["statuses"].as_array().unwrap().iter().map(|x| x["exists"].as_bool().unwrap()).collect();
    assert_eq!(ex, vec![true, false, true]);
    assert_eq!(call(&rb, "host/skill-sync/listRemoteUserSkillStatuses", json!({"directoryNames": ["../x"]}))["error"], "proto.invalidPayload");
    assert_eq!(call(&rb, "host/skill-sync/checkRemoteUserSkillWriteAccess", json!({}))["writable"], true);
    assert_eq!(call(&rb, "host/skill-sync/importSkillsArchive", json!({"archive": e["archive"], "overwrite": true}))["error"], "proto.invalidPayload");
}

#[test]
fn archive_rejects_traversal_and_bombs() {
    let d = tempfile::tempdir().unwrap();
    assert!(archive::normalize_rel("../x").is_err() && archive::normalize_rel("/abs").is_err() && archive::normalize_rel("a\\b").is_err() && archive::normalize_rel("C:x").is_err() && archive::normalize_rel("a//b").is_err());
    assert_eq!(archive::normalize_rel("a/b/").unwrap(), "a/b");
    // size cap on extraction
    let src = d.path().join("s");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("big.bin"), vec![7u8; 100_000]).unwrap();
    let arc = archive::create(&[(src.clone(), "s".into())]).unwrap();
    assert!(arc.len() < 5000, "compresses");
    match archive::extract(&arc, &d.path().join("out"), 50_000) { Err(archive::ExtractError::SizeLimit { .. }) => {}, o => panic!("{o:?}") }
    assert!(archive::extract(&arc, &d.path().join("out2"), 200_000).is_ok());
    // a hand-built tar with a ../ entry is refused
    let mut tar = vec![];
    let mut h = [0u8; 512];
    h[..8].copy_from_slice(b"../evil\0");
    h[100..107].copy_from_slice(b"0000644");
    h[124..135].copy_from_slice(b"00000000001");
    h[156] = b'0';
    tar.extend_from_slice(&h);
    tar.extend_from_slice(&[b'x'; 512]);
    tar.extend_from_slice(&[0u8; 1024]);
    use std::io::Write;
    let mut gz = flate2::write::GzEncoder::new(vec![], flate2::Compression::default());
    gz.write_all(&tar).unwrap();
    let bad = gz.finish().unwrap();
    assert!(matches!(archive::extract(&bad, &d.path().join("out3"), 1000), Err(archive::ExtractError::Other(_))));
    assert!(!d.path().join("evil").exists());
}
