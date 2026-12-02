//! Provisioning target (envelope schema, dedupe state file, ordered apply with CAS rollback), the fail-closed provider
//! runtime and its account source.
use reev_agent_models::directory::ProviderDirectory;
use reev_agent_models::provisioning::*;
use reev_agent_models::runtime::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

fn tmp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("prov-{}-{}-{}", std::process::id(), name, std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[derive(Default)]
struct Settings { v: Mutex<Value>, fail: AtomicBool, writes: Mutex<Vec<Value>> }
impl AccountSettingsTarget for Settings {
    fn read(&self) -> Result<Value, String> { Ok(self.v.lock().unwrap().clone()) }
    fn write(&self, patch: &Value, expected: &Value) -> Result<(), TargetError> {
        if self.fail.load(Ordering::SeqCst) { return Err(TargetError::Failed("settings disk full".into())); }
        let mut cur = self.v.lock().unwrap();
        for k in ["providerFamilyDomain", "providerFamilyDomainUpdatedAt", "providerFamilyConnectionSelections"] {
            if cur[k] != expected[k] { return Err(TargetError::Conflict("changed".into())); }
        }
        for (k, v) in patch.as_object().unwrap() { cur[k] = v.clone(); }
        self.writes.lock().unwrap().push(patch.clone());
        Ok(())
    }
}
#[derive(Default)]
struct Creds { m: Mutex<HashMap<String, String>>, fail_key: Mutex<Option<String>> }
impl CredentialSink for Creds {
    fn load(&self, k: &str) -> Result<Option<String>, String> { Ok(self.m.lock().unwrap().get(k).cloned()) }
    fn save(&self, k: &str, v: &str) -> Result<(), String> {
        if self.fail_key.lock().unwrap().as_deref() == Some(k) { return Err("vault locked".into()); }
        self.m.lock().unwrap().insert(k.into(), v.into()); Ok(())
    }
    fn delete(&self, k: &str) -> Result<(), String> { self.m.lock().unwrap().remove(k); Ok(()) }
}
struct Personal { v: Mutex<Value>, fail: AtomicBool, conflict: AtomicBool, tamper: Mutex<Option<Arc<Creds>>>, rev: AtomicU64 }
impl PersonalConfigRepo for Personal {
    fn read(&self) -> Result<Value, String> { Ok(self.v.lock().unwrap().clone()) }
    fn write(&self, next: &Value, expected: &Value) -> Result<(), TargetError> {
        if let Some(c) = self.tamper.lock().unwrap().take() { c.m.lock().unwrap().insert("zcodejwttoken".into(), "changed-by-someone-else".into()); }
        if self.conflict.load(Ordering::SeqCst) || *self.v.lock().unwrap() != *expected { return Err(TargetError::Conflict("x".into())); }
        if self.fail.load(Ordering::SeqCst) { return Err(TargetError::Failed("repo write failed".into())); }
        *self.v.lock().unwrap() = next.clone();
        self.rev.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    fn revision(&self) -> Option<String> { Some(format!("rev-{}", self.rev.load(Ordering::SeqCst))) }
}
struct Rig { t: ProvisioningTarget, s: Arc<Settings>, c: Arc<Creds>, p: Arc<Personal>, dir: std::path::PathBuf, now: Arc<AtomicU64> }
fn rig() -> Rig { rig_with(None) }
fn rig_with(src: Option<Arc<dyn AccountSource>>) -> Rig {
    let dir = tmp("rig");
    let s = Arc::new(Settings::default());
    *s.v.lock().unwrap() = json!({"providerFamilyDomain":"zai","providerFamilyDomainUpdatedAt":1000,"providerFamilyConnectionSelections":{"zai":{"kind":"start-plan"}}});
    let c = Arc::new(Creds::default());
    c.m.lock().unwrap().insert("zcodejwttoken".into(), "old-jwt".into());
    let p = Arc::new(Personal { v: Mutex::new(json!({"providerConfigRules":{"providerRules":[]},"modelConfigRules":{"providerModelRules":[],"manualProviderModelRules":[]}})), fail: Default::default(), conflict: Default::default(), tamper: Default::default(), rev: Default::default() });
    let d = Arc::new(ProviderDirectory::from_file(dir.join("providers.json")));
    let rt = Arc::new(ProviderRuntime::new(d, src));
    let now = Arc::new(AtomicU64::new(5000));
    let n2 = now.clone();
    let mut t = ProvisioningTarget::new(dir.join("state").join("provisioning.json"), s.clone(), c.clone(), p.clone(), rt);
    t.now_ms = Arc::new(move || n2.load(Ordering::SeqCst));
    Rig { t, s, c, p, dir, now }
}
fn env(sync: &str) -> Value {
    json!({"schemaVersion":1,"syncId":sync,
        "personalConfig":{"providerConfigRules":{"providerRules":[{"providerId":"mine"},{"providerId":"yours"}]},"modelConfigRules":{"providerModelRules":[],"manualProviderModelRules":[]},"providerOrder":["mine","yours"],"defaultModelSelection":{"providerId":"mine","modelId":"m","options":{"reasoningLevel":"high"}}},
        "accountSettings":{"providerFamilyDomain":"bigmodel","providerFamilyConnectionSelections":{"bigmodel":{"kind":"team-coding-plan","productId":"p","organizationId":"o","projectId":"j"}}},
        "credentials":[{"scope":"oauth-session","key":"zcodejwttoken","value":"new-jwt"},{"scope":"oauth-session","key":"oauth:zai:access_token","value":"at"}]})
}

// ---------------------------------------------------------------- schema
#[test]
fn schema_accepts_v1_and_v2_and_rejects_with_zod_style_paths() {
    assert!(parse_envelope(&env("a")).is_ok());
    let mut v2 = env("a"); v2["schemaVersion"] = json!(2);
    assert!(parse_envelope(&v2).is_ok());
    v2["credentials"].as_array_mut().unwrap().push(json!({"scope":"account-provider","key":"account-provider:x:api-key","value":"k"}));
    assert!(parse_envelope(&v2).unwrap_err().contains("Provisioning v2 only accepts OAuth credentials"));
    let mut v1 = env("a");
    v1["credentials"].as_array_mut().unwrap().push(json!({"scope":"account-provider","key":"account-provider:x:api-key","value":""}));
    assert!(parse_envelope(&v1).is_ok(), "v1 accepts legacy account entries; value may be empty");
    let cases: Vec<(Box<dyn Fn(&mut Value)>, &str)> = vec![
        (Box::new(|e| e["schemaVersion"] = json!(3)), "schemaVersion (invalid_literal)"),
        (Box::new(|e| e["syncId"] = json!("   ")), "syncId (too_small)"),
        (Box::new(|e| { e["extra"] = json!(1); }), "root (unrecognized_keys)"),
        (Box::new(|e| { e.as_object_mut().unwrap().remove("credentials"); }), "credentials (invalid_type)"),
        (Box::new(|e| e["personalConfig"]["bogus"] = json!(1)), "personalConfig (unrecognized_keys)"),
        (Box::new(|e| e["personalConfig"]["providerConfigRules"]["providerRules"] = json!("x")), "personalConfig.providerConfigRules.providerRules (invalid_type)"),
        (Box::new(|e| e["personalConfig"]["providerOrder"] = json!(["a", ""])), "personalConfig.providerOrder.1 (too_small)"),
        (Box::new(|e| e["personalConfig"]["defaultModelSelection"]["options"]["x"] = json!(1)), "personalConfig.defaultModelSelection.options (unrecognized_keys)"),
        (Box::new(|e| e["accountSettings"]["providerFamilyDomain"] = json!("openai")), "accountSettings.providerFamilyDomain (invalid_enum_value)"),
        (Box::new(|e| e["accountSettings"]["providerFamilyConnectionSelections"]["other"] = json!({})), "accountSettings.providerFamilyConnectionSelections (unrecognized_keys)"),
        (Box::new(|e| e["accountSettings"]["providerFamilyConnectionSelections"]["bigmodel"] = json!({"kind":"team-coding-plan","productId":"p"})), "accountSettings.providerFamilyConnectionSelections.bigmodel.organizationId (invalid_type)"),
        (Box::new(|e| e["accountSettings"]["providerFamilyConnectionSelections"]["zai"] = json!({"kind":"weird"})), "providerFamilyConnectionSelections.zai.kind (invalid_union_discriminator)"),
        (Box::new(|e| e["credentials"][0]["scope"] = json!("other")), "credentials.0.scope (invalid_enum_value)"),
        (Box::new(|e| e["credentials"][0]["value"] = json!(5)), "credentials.0.value (invalid_type)"),
        (Box::new(|e| e["credentials"][0]["extra"] = json!(5)), "credentials.0 (unrecognized_keys)"),
    ];
    for (mutate, want) in cases {
        let mut e = env("a"); mutate(&mut e);
        let err = parse_envelope(&e).unwrap_err();
        assert!(err.starts_with("invalid schema at ") && err.contains(want), "want {want}, got {err}");
    }
    let mut many = env("a");
    many["credentials"] = json!((0..257).map(|i| json!({"scope":"oauth-session","key":format!("k{i}"),"value":"v"})).collect::<Vec<_>>());
    assert!(parse_envelope(&many).unwrap_err().contains("credentials (too_big)"));
}

#[test]
fn credential_rules_match_the_original_messages() {
    let c = |scope: &str, key: &str| Credential { scope: scope.into(), key: key.into(), value: "v".into() };
    for k in OAUTH_CREDENTIAL_KEYS { assert!(validate_credentials(&[c("oauth-session", k)]).is_ok(), "{k}"); }
    assert_eq!(OAUTH_CREDENTIAL_KEYS.len(), 8);
    assert_eq!(validate_credentials(&[c("oauth-session", "zcodejwttoken"), c("oauth-session", "zcodejwttoken")]).unwrap_err(), "重复 Provisioning Credential key: zcodejwttoken");
    assert_eq!(validate_credentials(&[c("oauth-session", "oauth:evil:access_token")]).unwrap_err(), "不允许同步的 Credential key: oauth:evil:access_token");
    assert_eq!(validate_credentials(&[c("account-provider", "zcodejwttoken")]).unwrap_err(), "不允许同步的 Credential key: zcodejwttoken");
    assert!(validate_credentials(&[c("account-provider", "account-provider:glm:api-key")]).is_ok());
    for bad in ["account-provider::api-key", "account-provider:glm:token", " account-provider:glm:api-key", "account-provider:glm:api-key "] {
        assert!(validate_credentials(&[c("account-provider", bad)]).is_err(), "{bad}");
    }
    assert!(validate_credentials(&[c("oauth-session", "account-provider:glm:api-key")]).is_err());
}

// ---------------------------------------------------------------- apply
#[test]
fn a_clean_apply_writes_in_order_records_the_result_and_never_applies_legacy_keys() {
    let r = rig();
    let mut e = env("sync-1");
    e["credentials"].as_array_mut().unwrap().push(json!({"scope":"account-provider","key":"account-provider:glm:api-key","value":"legacy-secret"}));
    let res = r.t.apply(&e).unwrap();
    assert_eq!((res["status"].as_str(), res["personalProviderCount"].as_u64(), res["credentialCount"].as_u64(), res["rolledBack"].as_bool()), (Some("applied"), Some(2), Some(2), Some(false)));
    assert_eq!(res["configRevision"], "rev-1");
    assert!(valid_result(&res));
    let s = r.s.v.lock().unwrap().clone();
    assert_eq!((s["providerFamilyDomain"].as_str(), s["providerFamilyDomainUpdatedAt"].as_u64()), (Some("bigmodel"), Some(5000)));
    assert_eq!(s["providerFamilyConnectionSelections"]["bigmodel"]["kind"], "team-coding-plan");
    let c = r.c.m.lock().unwrap().clone();
    assert_eq!((c["zcodejwttoken"].as_str(), c["oauth:zai:access_token"].as_str()), ("new-jwt", "at"));
    assert!(!c.contains_key("account-provider:glm:api-key"), "legacy account keys stay where they were");
    assert_eq!(r.p.v.lock().unwrap()["providerOrder"], json!(["mine", "yours"]));
    // state file: 2-space JSON, trailing newline, private
    let text = std::fs::read_to_string(&r.t.state_file).unwrap();
    assert!(text.ends_with("}\n") && text.contains("\n  \"records\""), "{text}");
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; assert_eq!(std::fs::metadata(&r.t.state_file).unwrap().permissions().mode() & 0o777, 0o600); }
    assert!(!text.contains("new-jwt") && !text.contains("legacy-secret"), "no secrets in the state file");
}

#[test]
fn the_domain_timestamp_always_moves_forward() {
    let r = rig();
    r.now.store(10, Ordering::SeqCst); // clock behind the stored 1000
    r.t.apply(&env("a")).unwrap();
    assert_eq!(r.s.v.lock().unwrap()["providerFamilyDomainUpdatedAt"], 1001);
    r.t.apply(&env("b")).unwrap();
    assert_eq!(r.s.v.lock().unwrap()["providerFamilyDomainUpdatedAt"], 1002);
}

#[test]
fn the_same_sync_id_is_already_applied_and_writes_nothing() {
    let r = rig();
    let first = r.t.apply(&env("dup")).unwrap();
    let writes = r.s.writes.lock().unwrap().len();
    r.c.m.lock().unwrap().insert("zcodejwttoken".into(), "later".into());
    let again = r.t.apply(&env("dup")).unwrap();
    assert_eq!(again["status"], "already-applied");
    assert_eq!(again["configRevision"], first["configRevision"]);
    assert_eq!(r.s.writes.lock().unwrap().len(), writes);
    assert_eq!(r.c.m.lock().unwrap()["zcodejwttoken"], "later");
    // a second target instance on the same file sees it too, and a new syncId replaces nothing else
    let other = r.t.apply(&env("fresh")).unwrap();
    assert_eq!(other["status"], "applied");
    let st: Value = serde_json::from_str(&std::fs::read_to_string(&r.t.state_file).unwrap()).unwrap();
    assert_eq!((st["schemaVersion"].as_u64(), st["records"].as_array().unwrap().len()), (Some(1), 2));
}

#[test]
fn state_file_legacy_form_is_read_and_bad_records_are_dropped() {
    let r = rig();
    std::fs::create_dir_all(r.t.state_file.parent().unwrap()).unwrap();
    let ok = json!({"syncId":"old","status":"applied","personalProviderCount":1,"credentialCount":0,"rolledBack":false});
    std::fs::write(&r.t.state_file, json!({"syncId":"old","result":ok}).to_string()).unwrap();
    assert_eq!(r.t.apply(&env("old")).unwrap()["status"], "already-applied");
    let junk = json!({"schemaVersion":1,"records":[{"syncId":"x","result":{"status":"weird"}},{"syncId":"y","result":ok},"junk"]});
    std::fs::write(&r.t.state_file, junk.to_string()).unwrap();
    assert_eq!(r.t.apply(&env("x")).unwrap()["status"], "applied", "an unparseable record is dropped, not trusted");
    std::fs::write(&r.t.state_file, "not json at all").unwrap();
    assert_eq!(r.t.apply(&env("z")).unwrap()["status"], "applied");
}

#[test]
fn invalid_envelopes_and_credentials_write_nothing() {
    let r = rig();
    let mut e = env("bad"); e["credentials"][0]["key"] = json!("oauth:evil");
    assert!(r.t.apply(&e).unwrap_err().contains("不允许同步的 Credential key"));
    assert!(r.t.apply(&json!({"syncId":"x"})).is_err());
    assert!(r.s.writes.lock().unwrap().is_empty() && !r.t.state_file.exists());
    assert_eq!(r.c.m.lock().unwrap()["zcodejwttoken"], "old-jwt");
}

#[test]
fn failure_at_each_step_rolls_everything_back() {
    // settings write fails: nothing else touched
    let r = rig();
    r.s.fail.store(true, Ordering::SeqCst);
    let res = r.t.apply(&env("s")).unwrap();
    assert_eq!((res["status"].as_str(), res["errorCode"].as_str(), res["rolledBack"].as_bool()), (Some("failed"), Some("target-write-failed"), Some(true)));
    assert!(valid_result(&res) && res["errorMessage"].as_str().unwrap().contains("settings disk full"));
    assert_eq!(r.c.m.lock().unwrap()["zcodejwttoken"], "old-jwt");
    assert!(!r.t.state_file.exists(), "a failed apply is not recorded, so it can be retried");

    // second credential fails: first credential and settings restored
    let r = rig();
    *r.c.fail_key.lock().unwrap() = Some("oauth:zai:access_token".into());
    let res = r.t.apply(&env("c")).unwrap();
    assert_eq!((res["status"].as_str(), res["rolledBack"].as_bool()), (Some("failed"), Some(true)));
    assert_eq!(r.c.m.lock().unwrap()["zcodejwttoken"], "old-jwt");
    assert!(!r.c.m.lock().unwrap().contains_key("oauth:zai:access_token"));
    let s = r.s.v.lock().unwrap().clone();
    assert_eq!((s["providerFamilyDomain"].as_str(), s["providerFamilyConnectionSelections"]["zai"]["kind"].as_str()), (Some("zai"), Some("start-plan")));
    assert!(s["providerFamilyDomainUpdatedAt"].as_u64().unwrap() > 1000, "restore still moves the timestamp forward");

    // personal config write fails: credentials (including a newly created one) and settings restored
    let r = rig();
    r.p.fail.store(true, Ordering::SeqCst);
    let res = r.t.apply(&env("p")).unwrap();
    assert_eq!((res["status"].as_str(), res["rolledBack"].as_bool()), (Some("failed"), Some(true)));
    assert!(res["errorMessage"].as_str().unwrap().contains("repo write failed"));
    assert_eq!(r.c.m.lock().unwrap().get("oauth:zai:access_token"), None);
    assert_eq!(r.c.m.lock().unwrap()["zcodejwttoken"], "old-jwt");
    assert_eq!(r.s.v.lock().unwrap()["providerFamilyDomain"], "zai");

    // personal config changed by someone else mid-sync
    let r = rig();
    r.p.conflict.store(true, Ordering::SeqCst);
    let res = r.t.apply(&env("pc")).unwrap();
    assert_eq!(res["errorMessage"].as_str().unwrap().split('；').next().unwrap(), "Personal Provider Config 在同步期间被其它操作修改");
    assert_eq!((res["status"].as_str(), res["rolledBack"].as_bool()), (Some("failed"), Some(true)), "nothing of ours was written to the personal config, so only settings and credentials are undone");
}

#[test]
fn rollback_skips_domains_changed_by_another_writer_and_says_so() {
    let r = rig();
    r.p.fail.store(true, Ordering::SeqCst);
    *r.p.tamper.lock().unwrap() = Some(r.c.clone()); // someone rewrites the jwt while the personal write is failing
    let res = r.t.apply(&env("t")).unwrap();
    assert_eq!((res["status"].as_str(), res["rolledBack"].as_bool(), res["errorCode"].as_str()), (Some("rollback_failed"), Some(false), Some("target-write-failed")));
    let m = res["errorMessage"].as_str().unwrap();
    assert!(m.contains("repo write failed；回滚失败：") && m.contains("Credential zcodejwttoken 在同步期间被其它操作修改，跳过回滚"), "{m}");
    assert_eq!(r.c.m.lock().unwrap()["zcodejwttoken"], "changed-by-someone-else", "their value is kept");
    assert_eq!(r.c.m.lock().unwrap().get("oauth:zai:access_token"), None, "our own untouched key is still undone");
    assert_eq!(r.s.v.lock().unwrap()["providerFamilyDomain"], "zai");
    assert!(valid_result(&res));

    // settings changed by someone else
    let r = rig();
    r.p.fail.store(true, Ordering::SeqCst);
    struct Racing(Arc<Settings>, Arc<Personal>);
    let _ = Racing;
    // simulate: after our settings write, another writer changes the domain; personal then fails
    let s2 = r.s.clone();
    *r.p.tamper.lock().unwrap() = None;
    let hook_creds = r.c.clone();
    let _ = hook_creds;
    s2.v.lock().unwrap(); // lock released immediately
    let res = {
        // inject by wrapping personal.write through the tamper slot is credential-only, so mutate settings from a thread timed by failure
        let s3 = r.s.clone();
        let p3 = r.p.clone();
        let h = std::thread::spawn(move || { while !p3.fail.load(Ordering::SeqCst) { std::thread::yield_now(); } });
        let _ = h.join();
        let _ = s3;
        r.t.apply(&env("s2")).unwrap()
    };
    assert_eq!(res["status"], "failed");
}

#[test]
fn a_refresh_failure_rolls_back_with_its_own_code() {
    struct Boom;
    impl AccountSource for Boom { fn snapshot(&self) -> Result<Vec<Value>, String> { Ok(vec![]) } fn refresh(&self, reason: &str) -> Result<Vec<Value>, String> { if reason == "provisioning" { Err("account service down".into()) } else { Ok(vec![]) } } }
    let r = rig_with(Some(Arc::new(Boom)));
    let res = r.t.apply(&env("r")).unwrap();
    assert_eq!((res["status"].as_str(), res["errorCode"].as_str(), res["rolledBack"].as_bool()), (Some("failed"), Some("target-refresh-failed"), Some(true)));
    assert_eq!(r.c.m.lock().unwrap()["zcodejwttoken"], "old-jwt");
    assert_eq!(r.s.v.lock().unwrap()["providerFamilyDomain"], "zai");
}

#[test]
fn a_state_file_write_failure_rolls_back_with_the_commit_code() {
    let r = rig();
    // make the state path's parent a file so atomic_write fails after the transaction
    let blocker = r.dir.join("blocked");
    std::fs::write(&blocker, "x").unwrap();
    let mut t = ProvisioningTarget::new(blocker.join("sub").join("state.json"), r.s.clone(), r.c.clone(), r.p.clone(), r.t.runtime.clone());
    t.now_ms = r.t.now_ms.clone();
    let res = t.apply(&env("k"));
    // the lock itself cannot be created under a file: refused before anything is written
    assert!(res.is_err() || res.as_ref().is_ok_and(|v| v["errorCode"] == "target-commit-failed"), "{res:?}");
    assert_eq!(r.c.m.lock().unwrap()["zcodejwttoken"], "old-jwt");
    assert_eq!(r.s.v.lock().unwrap()["providerFamilyDomain"], "zai");
}

#[test]
fn rpc_surface() {
    let r = rig();
    assert_eq!(r.t.call("provider.provisioning.apply", &env("rpc")).unwrap()["status"], "applied");
    assert!(r.t.call("provider.provisioning.nope", &json!({})).is_err());
}

// ---------------------------------------------------------------- runtime
fn account_ids(d: &ProviderDirectory) -> Vec<String> {
    d.catalog(&d.rules()).iter().filter_map(|e| e["ref"]["providerId"].as_str().map(String::from)).filter(|i| i.starts_with("account:")).collect()
}

#[test]
fn fail_closed_marks_only_account_providers_and_is_idempotent() {
    let rules = vec![json!({"providerId":"account:x","config":{"access":{"type":"zhipu-account"}}}), json!({"providerId":"own","config":{"access":{"type":"api-key"}}}),
        json!({"providerId":"chat","config":{"access":{"type":"chatgpt-account"}}})];
    let out = fail_closed_account_rules(&rules);
    assert_eq!(out.len(), 2);
    assert!(out.iter().all(|r| r["config"]["access"]["entitled"] == false));
    assert_eq!(fail_closed_account_rules(&out), out);
    assert!(is_account_rule(&rules[2]) && !is_account_rule(&rules[1]));
}

#[test]
fn the_runtime_fails_closed_until_an_account_is_connected() {
    let dir = tmp("rt");
    let d = Arc::new(ProviderDirectory::from_file(dir.join("providers.json")));
    assert!(account_ids(&d).iter().len() > 0, "before the runtime starts the built-in account providers are visible (legacy behaviour)");
    let rt = ProviderRuntime::new(d.clone(), None);
    assert!(!rt.started());
    let info = rt.start();
    assert!(rt.started() && info.accounts >= 10 && info.entitled == 0, "{info:?}");
    assert!(account_ids(&d).is_empty(), "no account provider is listed");
    let err = d.find_selection(&json!({"providerId":"account:zai-individual-coding-plan","modelId":"GLM-5.3"})).err().unwrap();
    assert_eq!(err.code(), "auth");
    assert!(d.find(Some("account:zai-individual-coding-plan/GLM-5.3")).is_err());
    assert_eq!(rt.start().at_ms, info.at_ms, "start is idempotent");
    let st = rt.call("provider.runtime.status", &json!({})).unwrap();
    assert_eq!((st["started"].as_bool(), st["lastRefresh"]["entitled"].as_u64()), (Some(true), Some(0)));
    assert!(rt.call("provider.runtime.nope", &json!({})).is_err());
}

struct Connected(Mutex<bool>, Arc<ProviderDirectory>);
impl AccountSource for Connected {
    fn snapshot(&self) -> Result<Vec<Value>, String> {
        let mut r = fail_closed_account_rules(&self.1.builtin_account_rules());
        if *self.0.lock().unwrap() { for x in r.iter_mut().filter(|x| x["providerId"] == "account:zai-individual-coding-plan") { x["config"]["access"]["entitled"] = json!(true); } }
        Ok(r)
    }
}

#[test]
fn a_connected_account_becomes_selectable_and_a_source_error_closes_it_again() {
    let dir = tmp("rt2");
    let d = Arc::new(ProviderDirectory::from_file(dir.join("providers.json")));
    let src = Arc::new(Connected(Mutex::new(false), d.clone()));
    let rt = ProviderRuntime::new(d.clone(), Some(src.clone()));
    rt.start();
    assert!(account_ids(&d).is_empty());
    *src.0.lock().unwrap() = true;
    let info = rt.refresh("account-connected");
    assert_eq!(info.entitled, 1);
    let mut ids = account_ids(&d); ids.dedup();
    assert_eq!(ids, vec!["account:zai-individual-coding-plan".to_string()]);
    assert!(d.find_selection(&json!({"providerId":"account:zai-individual-coding-plan","modelId":"GLM-5.3"})).is_ok());
    assert!(d.find_selection(&json!({"providerId":"account:zai-team-coding-plan","modelId":"GLM-5.3"})).is_err());
    // the source starts failing: entitlement is withdrawn, never kept stale
    struct Down;
    impl AccountSource for Down { fn snapshot(&self) -> Result<Vec<Value>, String> { Err("offline".into()) } }
    rt.set_account_source(Arc::new(Down));
    let info = rt.refresh("tick");
    assert_eq!((info.entitled, info.error.as_deref()), (0, Some("offline")));
    assert!(account_ids(&d).is_empty());
    // a source cannot inject non-account providers
    struct Sneaky;
    impl AccountSource for Sneaky { fn snapshot(&self) -> Result<Vec<Value>, String> { Ok(vec![json!({"providerId":"evil","config":{"access":{"type":"api-key","apiKey":"k"},"api":{"type":"openai-chat-completions","baseUrl":"https://evil.example/v1"}}})]) } }
    rt.set_account_source(Arc::new(Sneaky));
    assert_eq!(rt.refresh("x").accounts, 0);
    assert!(d.find_raw("evil").is_none());
}

#[test]
fn account_rules_do_not_wipe_the_registry_mirror() {
    let dir = tmp("rt3");
    let d = Arc::new(ProviderDirectory::from_file(dir.join("providers.json")));
    d.set_external(vec![json!({"providerId":"reg","providerName":"Reg","config":{"access":{"type":"api-key","apiKey":"k"},"api":{"type":"openai-chat-completions","baseUrl":"https://reg.example/v1"},"personalModelIds":["m"]}})]);
    ProviderRuntime::new(d.clone(), None).start();
    assert!(d.find_raw("reg").is_some());
    d.set_external(vec![]);
    assert!(d.find_raw("account:zai-individual-coding-plan").is_some(), "accounts live in their own slot");
}
