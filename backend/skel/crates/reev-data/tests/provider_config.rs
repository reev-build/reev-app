use reev_data::provider_config::*;
use serde_json::json;
use std::cell::RefCell;
use std::rc::Rc;

fn file(d: &tempfile::TempDir) -> std::path::PathBuf {
    d.path().join("nested").join(PERSONAL_PROVIDER_CONFIG_FILE_NAME)
}
fn doc(extra: serde_json::Value) -> serde_json::Value {
    let mut cfg = json!({"providerConfigRules": {"providerRules": {"p": {"x": 1}}}, "modelConfigRules": {"manualProviderModelRules": []}});
    for (k, v) in extra.as_object().unwrap() {
        cfg[k] = v.clone();
    }
    json!({"schemaVersion": 1, "config": cfg})
}

#[test]
fn missing_file_reads_empty_and_does_not_create() {
    let d = tempfile::tempdir().unwrap();
    let r = PersonalProviderConfigRepository::new(file(&d)).unwrap();
    let s = r.read().unwrap();
    assert_eq!(s.update, ProviderConfigUpdate::empty());
    assert!(!file(&d).exists());
    assert_eq!(s.revision.len(), 64);
}

#[test]
fn update_persists_atomically_private_and_roundtrips() {
    let d = tempfile::tempdir().unwrap();
    let r = PersonalProviderConfigRepository::new(file(&d)).unwrap();
    let events = Rc::new(RefCell::new(vec![]));
    let e2 = events.clone();
    r.on_did_change(move |why| e2.borrow_mut().push(why.to_string())).unwrap();
    let snap = r.update(|c| ProviderConfigUpdate { provider_order: Some(vec!["a".into(), "b".into()]), default_model_selection: Some(ModelSelection::new("p", "m", Some("high"))), ..c.update.clone() }).unwrap();
    assert_eq!(*events.borrow(), ["updated"]);
    let on_disk: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(file(&d)).unwrap()).unwrap();
    assert_eq!(on_disk["schemaVersion"], 1);
    assert_eq!(on_disk["config"]["defaultModelSelection"], json!({"providerId":"p","modelId":"m","options":{"reasoningLevel":"high"}}));
    assert_eq!(on_disk["config"]["providerOrder"], json!(["a", "b"]));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(file(&d)).unwrap().permissions().mode() & 0o777, 0o600);
    }
    // pretty with 2-space indent, as JSON.stringify(x, null, 2)
    assert!(std::fs::read_to_string(file(&d)).unwrap().contains("\n  \"schemaVersion\": 1"));
    let again = PersonalProviderConfigRepository::new(file(&d)).unwrap().read().unwrap();
    assert_eq!(again.revision, snap.revision);
    assert_eq!(again.update, snap.update);
    // no leftover temp or lock
    let names: Vec<_> = std::fs::read_dir(file(&d).parent().unwrap()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
    assert_eq!(names, [PERSONAL_PROVIDER_CONFIG_FILE_NAME]);
}

#[test]
fn opaque_rules_survive_unknown_fields_and_key_order() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(file(&d).parent().unwrap()).unwrap();
    let mut v = doc(json!({}));
    v["config"]["modelConfigRules"] = json!({"zeta": {"b": 1, "a": 2}, "alpha": [3, {"k": null}]});
    let text = serde_json::to_string_pretty(&v).unwrap();
    std::fs::write(file(&d), &text).unwrap();
    let r = PersonalProviderConfigRepository::new(file(&d)).unwrap();
    let s = r.read().unwrap();
    assert_eq!(serde_json::to_string(&s.update.model_rules).unwrap(), r#"{"zeta":{"b":1,"a":2},"alpha":[3,{"k":null}]}"#);
    // canonical file is not rewritten by a read
    assert_eq!(std::fs::read_to_string(file(&d)).unwrap(), text);
    r.update(|c| ProviderConfigUpdate { provider_order: Some(vec!["x".into()]), ..c.update.clone() }).unwrap();
    let back: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(file(&d)).unwrap()).unwrap();
    assert_eq!(serde_json::to_string(&back["config"]["modelConfigRules"]).unwrap(), r#"{"zeta":{"b":1,"a":2},"alpha":[3,{"k":null}]}"#);
}

#[test]
fn non_canonical_selection_is_normalised_on_disk() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(file(&d).parent().unwrap()).unwrap();
    std::fs::write(file(&d), serde_json::to_string(&doc(json!({"defaultModelSelection": {"providerId": " p ", "modelId": "m"}}))).unwrap()).unwrap();
    let r = PersonalProviderConfigRepository::new(file(&d)).unwrap();
    let s = r.read().unwrap();
    assert_eq!(s.default_model_selection(), Some(&ModelSelection::new("p", "m", None)));
    let on_disk: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(file(&d)).unwrap()).unwrap();
    assert_eq!(on_disk["config"]["defaultModelSelection"]["providerId"], "p");
}

#[test]
fn invalid_file_is_preserved_and_degrades_to_empty() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(file(&d).parent().unwrap()).unwrap();
    for bad in ["{not json", r#"{"schemaVersion":2,"config":{}}"#, r#"{"config":{}}"#, r#"{"schemaVersion":1,"config":{"stray":1}}"#, r#"{"schemaVersion":1,"config":{},"extra":true}"#, r#"{"schemaVersion":-1}"#, r#"{"schemaVersion":1,"config":{"defaultModelSelection":{"providerId":"p","modelId":"m","extra":1}}}"#, r#"{"schemaVersion":1,"config":{"providerOrder":[""]}}"#, r#"{"schemaVersion":0,"config":{}}"#] {
        std::fs::write(file(&d), bad).unwrap();
        let hits = Rc::new(RefCell::new(0));
        let h = hits.clone();
        let r = PersonalProviderConfigRepository::new(file(&d)).unwrap().with_on_recovery(move |_| *h.borrow_mut() += 1);
        let s = r.read().unwrap();
        assert_eq!(s.update, ProviderConfigUpdate::empty(), "{bad}");
        assert_eq!(*hits.borrow(), 1, "{bad}");
        assert_eq!(std::fs::read_to_string(file(&d)).unwrap(), bad); // never overwritten by read
    }
}

#[test]
fn version_errors_have_the_original_messages() {
    let e = decode_provider_config_file(&json!({"schemaVersion": 7, "config": {}})).unwrap_err().to_string();
    assert_eq!(e, "Provider Config schemaVersion 7 高于当前支持的 1");
    assert_eq!(decode_provider_config_file(&json!({})).unwrap_err().to_string(), "Provider Config 缺少 schemaVersion");
    assert_eq!(decode_provider_config_file(&json!({"schemaVersion": 0})).unwrap_err().to_string(), "缺少 Provider Config schemaVersion 0 到 1 的迁移器");
}

#[test]
fn legacy_import_runs_once_when_file_absent() {
    let d = tempfile::tempdir().unwrap();
    let calls = Rc::new(RefCell::new(0));
    let c2 = calls.clone();
    let r = PersonalProviderConfigRepository::new(file(&d)).unwrap().with_import_legacy(move || {
        *c2.borrow_mut() += 1;
        Some(ProviderConfigUpdate { provider_order: Some(vec!["legacy".into()]), ..ProviderConfigUpdate::empty() })
    });
    assert_eq!(r.read().unwrap().update.provider_order, Some(vec!["legacy".to_string()]));
    assert!(file(&d).exists());
    r.read().unwrap();
    assert_eq!(*calls.borrow(), 1);
}

#[test]
fn model_selection_repository_saves_and_clears_default() {
    let d = tempfile::tempdir().unwrap();
    let personal = PersonalProviderConfigRepository::new(file(&d)).unwrap();
    let repo = ModelSelectionConfigRepository::new(&personal);
    assert_eq!(repo.read().unwrap(), None);
    let seen = Rc::new(RefCell::new(0));
    let s2 = seen.clone();
    repo.on_did_change(move |_| *s2.borrow_mut() += 1).unwrap();
    let sel = ModelSelection::new("zai", "glm", Some("high"));
    assert_eq!(repo.save_configured_default(Some(sel.clone())).unwrap(), Some(sel.clone()));
    assert_eq!(repo.read().unwrap(), Some(sel));
    assert_eq!(repo.save_configured_default(None).unwrap(), None);
    let on_disk: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(file(&d)).unwrap()).unwrap();
    assert!(on_disk["config"].get("defaultModelSelection").is_none());
    assert_eq!(*seen.borrow(), 2);
    repo.dispose();
    repo.dispose();
    assert!(repo.read().is_err());
    // disposing the selection repo leaves the personal one usable and unsubscribes
    personal.update(|c| c.update.clone()).unwrap();
    assert_eq!(*seen.borrow(), 2);
    assert!(personal.read().is_ok());
    personal.dispose();
    assert!(personal.read().is_err());
}

#[test]
fn poll_detects_external_change_once_and_ignores_own_writes() {
    let d = tempfile::tempdir().unwrap();
    let r = PersonalProviderConfigRepository::new(file(&d)).unwrap();
    r.update(|c| ProviderConfigUpdate { provider_order: Some(vec!["a".into()]), ..c.update.clone() }).unwrap();
    assert_eq!(r.poll_once().unwrap(), None); // own write already observed
    let events = Rc::new(RefCell::new(vec![]));
    let e2 = events.clone();
    r.on_did_change(move |why| e2.borrow_mut().push(why.to_string())).unwrap();
    let external = PersonalProviderConfigRepository::new(file(&d)).unwrap();
    external.update(|c| ProviderConfigUpdate { provider_order: Some(vec!["b".into()]), ..c.update.clone() }).unwrap();
    assert_eq!(r.poll_once().unwrap(), Some("poll-changed"));
    assert_eq!(r.poll_once().unwrap(), None);
    assert_eq!(*events.borrow(), ["poll-changed"]);
    std::fs::write(file(&d), "garbage").unwrap();
    assert!(r.poll_once().is_err());
}

#[test]
fn file_lock_excludes_and_reclaims_dead_owner() {
    let d = tempfile::tempdir().unwrap();
    let f = file(&d);
    let held = acquire_file_lock(&f, 1000).unwrap();
    let t = std::time::Instant::now();
    let e = acquire_file_lock(&f, 300).err().unwrap();
    assert!(matches!(e, ProviderConfigError::LockTimeout(..)));
    assert!(t.elapsed().as_millis() >= 250);
    drop(held);
    assert!(acquire_file_lock(&f, 300).is_ok());
    // abandoned lock: owner pid that does not exist
    let lock = format!("{}.lock", f.display());
    std::fs::create_dir_all(&lock).unwrap();
    std::fs::write(format!("{lock}/owner-dead.json"), r#"{"pid":4194000,"createdAt":1,"token":"dead"}"#).unwrap();
    let g = acquire_file_lock(&f, 2000).unwrap();
    drop(g);
    // ownerless empty lock dir is reclaimed after the grace period
    std::fs::create_dir_all(&lock).unwrap();
    let g = acquire_file_lock(&f, 2000).unwrap();
    drop(g);
    assert!(!std::path::Path::new(&lock).exists());
}

#[test]
fn model_selection_parse_rules() {
    assert_eq!(ModelSelection::parse(&json!({"providerId":" a ","modelId":"b","options":{"reasoningLevel":" x "}})).unwrap(), ModelSelection::new("a", "b", Some("x")));
    for bad in [json!({"providerId":"a"}), json!({"providerId":"  ","modelId":"b"}), json!({"providerId":"a","modelId":"b","options":null}), json!({"providerId":"a","modelId":"b","options":{"other":1}}), json!({"providerId":"a","modelId":"b","options":{"reasoningLevel":""}}), json!("x")] {
        assert!(ModelSelection::parse(&bad).is_err(), "{bad}");
    }
    assert_eq!(ModelSelection::parse(&json!({"providerId":"a","modelId":"b","options":{}})).unwrap(), ModelSelection::new("a", "b", None));
}

#[test]
fn runtime_paths_need_both() {
    let get = |b: Option<&str>, p: Option<&str>| {
        let (b, p) = (b.map(String::from), p.map(String::from));
        move |k: &str| if k == ZCODE_BUILTIN_PROVIDER_CONFIG_FILE_ENV { b.clone() } else { p.clone() }
    };
    assert_eq!(resolve_provider_runtime_paths(get(None, None)).unwrap(), None);
    assert_eq!(resolve_provider_runtime_paths(get(Some(" /b "), Some("/p"))).unwrap(), Some(("/b".into(), "/p".into())));
    assert!(resolve_provider_runtime_paths(get(Some("/b"), Some("  "))).is_err());
}
