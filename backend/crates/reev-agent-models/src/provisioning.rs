//! Provider provisioning, target side (port of providerProvisioningTarget.ts + the envelope schema of
//! provider-provisioning.ts). A source host sends an envelope; the target dedupes by `syncId` in a state file, validates,
//! applies account settings (CAS), oauth-session credentials and the personal provider config, refreshes the runtime and
//! commits the record. Any failure rolls the captured before-state back, each domain guarded by a compare-and-set so a
//! concurrent writer is never overwritten. Storage is behind traits; the hub wires them to settings.rs, credential.rs and
//! provider_config.rs.
use crate::runtime::ProviderRuntime;
use reev_services::fsutil::{atomic_write, with_file_lock};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::Arc;

pub const OAUTH_CREDENTIAL_KEYS: [&str; 8] = [
    "oauth:active_provider", "oauth:zai:access_token", "oauth:zai:refresh_token", "oauth:zai:user_info",
    "oauth:bigmodel:access_token", "oauth:bigmodel:refresh_token", "oauth:bigmodel:user_info", "zcodejwttoken",
];
pub const MAX_CREDENTIALS: usize = 256;
const MAX_RECORDS: usize = 200;

#[derive(Debug, Clone, PartialEq)]
pub enum TargetError { Conflict(String), Failed(String) }
impl TargetError { fn msg(&self) -> &str { match self { Self::Conflict(m) | Self::Failed(m) => m } } }

/// `{providerFamilyDomain, providerFamilyDomainUpdatedAt, providerFamilyConnectionSelections}`.
pub trait AccountSettingsTarget: Send + Sync {
    fn read(&self) -> Result<Value, String>;
    /// Apply `patch` only if the stored values still equal `expected` (the `read` shape); otherwise `Conflict`.
    fn write(&self, patch: &Value, expected: &Value) -> Result<(), TargetError>;
}
pub trait CredentialSink: Send + Sync {
    fn load(&self, key: &str) -> Result<Option<String>, String>;
    fn save(&self, key: &str, value: &str) -> Result<(), String>;
    fn delete(&self, key: &str) -> Result<(), String>;
}
/// The personal provider config layer as one document `{providerConfigRules, modelConfigRules, providerOrder?, defaultModelSelection?}`.
pub trait PersonalConfigRepo: Send + Sync {
    fn read(&self) -> Result<Value, String>;
    /// Replace with `next` only if the stored layer still equals `expected`; otherwise `Conflict`.
    fn write(&self, next: &Value, expected: &Value) -> Result<(), TargetError>;
    fn revision(&self) -> Option<String> { None }
}

// ---------------------------------------------------------------- envelope
#[derive(Debug, Clone, PartialEq)]
pub struct Credential { pub scope: String, pub key: String, pub value: String }
#[derive(Debug, Clone, PartialEq)]
pub struct Envelope { pub schema_version: u64, pub sync_id: String, pub personal_config: Value, pub account_settings: Value, pub credentials: Vec<Credential> }

fn bad<T>(path: &str, code: &str) -> Result<T, String> { Err(format!("invalid schema at {} ({code})", if path.is_empty() { "root" } else { path })) }
fn obj<'a>(v: &'a Value, path: &str) -> Result<&'a Map<String, Value>, String> { v.as_object().ok_or(()).or_else(|_| bad(path, "invalid_type")) }
fn strict(m: &Map<String, Value>, allowed: &[&str], path: &str) -> Result<(), String> {
    for k in m.keys() { if !allowed.contains(&k.as_str()) { return bad(path, "unrecognized_keys"); } }
    Ok(())
}
fn need<'a>(m: &'a Map<String, Value>, k: &str, path: &str) -> Result<&'a Value, String> { match m.get(k) { Some(v) => Ok(v), None => bad(&format!("{path}.{k}").trim_start_matches('.').to_string(), "invalid_type") } }
fn non_empty(v: &Value, path: &str) -> Result<String, String> {
    match v.as_str() { Some(s) if !s.trim().is_empty() => Ok(s.trim().to_string()), Some(_) => bad(path, "too_small"), None => bad(path, "invalid_type") }
}
fn sub(path: &str, k: &str) -> String { if path.is_empty() { k.into() } else { format!("{path}.{k}") } }
fn array<'a>(v: &'a Value, path: &str) -> Result<&'a Vec<Value>, String> { v.as_array().ok_or(()).or_else(|_| bad(path, "invalid_type")) }

fn validate_model_selection(v: &Value, path: &str) -> Result<(), String> {
    let m = obj(v, path)?;
    strict(m, &["providerId", "modelId", "options"], path)?;
    non_empty(need(m, "providerId", path)?, &sub(path, "providerId"))?;
    non_empty(need(m, "modelId", path)?, &sub(path, "modelId"))?;
    if let Some(o) = m.get("options") {
        let op = sub(path, "options");
        let om = obj(o, &op)?;
        strict(om, &["reasoningLevel"], &op)?;
        if let Some(r) = om.get("reasoningLevel") { non_empty(r, &sub(&op, "reasoningLevel"))?; }
    }
    Ok(())
}
fn validate_personal(v: &Value) -> Result<(), String> {
    let p = "personalConfig";
    let m = obj(v, p)?;
    strict(m, &["providerConfigRules", "modelConfigRules", "providerOrder", "defaultModelSelection"], p)?;
    let pc = sub(p, "providerConfigRules");
    let pcm = obj(need(m, "providerConfigRules", p)?, &pc)?;
    strict(pcm, &["providerRules"], &pc)?;
    array(need(pcm, "providerRules", &pc)?, &sub(&pc, "providerRules"))?;
    let mc = sub(p, "modelConfigRules");
    let mcm = obj(need(m, "modelConfigRules", p)?, &mc)?;
    strict(mcm, &["providerModelRules", "manualProviderModelRules"], &mc)?;
    for k in ["providerModelRules", "manualProviderModelRules"] { array(need(mcm, k, &mc)?, &sub(&mc, k))?; }
    if let Some(o) = m.get("providerOrder") {
        for (i, x) in array(o, &sub(p, "providerOrder"))?.iter().enumerate() { non_empty(x, &format!("{p}.providerOrder.{i}"))?; }
    }
    if let Some(d) = m.get("defaultModelSelection") { validate_model_selection(d, &sub(p, "defaultModelSelection"))?; }
    Ok(())
}
fn validate_account_settings(v: &Value) -> Result<(), String> {
    let p = "accountSettings";
    let m = obj(v, p)?;
    strict(m, &["providerFamilyDomain", "providerFamilyConnectionSelections"], p)?;
    let d = need(m, "providerFamilyDomain", p)?;
    if !(d.is_null() || matches!(d.as_str(), Some("zai") | Some("bigmodel"))) { return bad(&sub(p, "providerFamilyDomain"), "invalid_enum_value"); }
    let sp = sub(p, "providerFamilyConnectionSelections");
    let sm = obj(need(m, "providerFamilyConnectionSelections", p)?, &sp)?;
    strict(sm, &["zai", "bigmodel"], &sp)?;
    for (fam, sel) in sm {
        let fp = sub(&sp, fam);
        let s = obj(sel, &fp)?;
        match s.get("kind").and_then(Value::as_str) {
            Some("start-plan") | Some("individual-coding-plan") => strict(s, &["kind"], &fp)?,
            Some("team-coding-plan") => {
                strict(s, &["kind", "productId", "organizationId", "projectId"], &fp)?;
                for k in ["productId", "organizationId", "projectId"] { non_empty(need(s, k, &fp)?, &sub(&fp, k))?; }
            }
            _ => return bad(&sub(&fp, "kind"), "invalid_union_discriminator"),
        }
    }
    Ok(())
}
pub fn is_account_credential_key(key: &str) -> bool {
    let n = key.trim();
    n == key && n.len() > "account-provider::api-key".len() && n.starts_with("account-provider:") && n.ends_with(":api-key")
}
/// `validateCredentialEntries`: duplicates and keys outside the allowlist are refused (messages verbatim).
pub fn validate_credentials(entries: &[Credential]) -> Result<(), String> {
    let mut seen = std::collections::HashSet::new();
    for e in entries {
        if !seen.insert(e.key.as_str()) { return Err(format!("重复 Provisioning Credential key: {}", e.key)); }
        let ok = (e.scope == "oauth-session" && OAUTH_CREDENTIAL_KEYS.contains(&e.key.as_str())) || (e.scope == "account-provider" && is_account_credential_key(&e.key));
        if !ok { return Err(format!("不允许同步的 Credential key: {}", e.key)); }
    }
    Ok(())
}
/// Zod-equivalent strict validation of the envelope (errors read `invalid schema at <path> (<code>)`).
pub fn parse_envelope(v: &Value) -> Result<Envelope, String> {
    let m = obj(v, "")?;
    strict(m, &["schemaVersion", "syncId", "personalConfig", "accountSettings", "credentials"], "")?;
    let sv = match need(m, "schemaVersion", "")?.as_u64() { Some(x @ (1 | 2)) => x, _ => return bad("schemaVersion", "invalid_literal") };
    let sync_id = non_empty(need(m, "syncId", "")?, "syncId")?;
    validate_personal(need(m, "personalConfig", "")?)?;
    validate_account_settings(need(m, "accountSettings", "")?)?;
    let arr = array(need(m, "credentials", "")?, "credentials")?;
    if arr.len() > MAX_CREDENTIALS { return bad("credentials", "too_big"); }
    let mut credentials = vec![];
    for (i, c) in arr.iter().enumerate() {
        let p = format!("credentials.{i}");
        let cm = obj(c, &p)?;
        strict(cm, &["scope", "key", "value"], &p)?;
        let scope = match need(cm, "scope", &p)?.as_str() { Some(s @ ("oauth-session" | "account-provider")) => s.to_string(), _ => return bad(&format!("{p}.scope"), "invalid_enum_value") };
        let key = non_empty(need(cm, "key", &p)?, &format!("{p}.key"))?;
        let value = match need(cm, "value", &p)?.as_str() { Some(s) => s.to_string(), None => return bad(&format!("{p}.value"), "invalid_type") };
        credentials.push(Credential { scope, key, value });
    }
    if sv == 2 && credentials.iter().any(|c| c.scope != "oauth-session") { return Err("invalid schema at credentials (custom): Provisioning v2 only accepts OAuth credentials".into()); }
    Ok(Envelope { schema_version: sv, sync_id, personal_config: m["personalConfig"].clone(), account_settings: m["accountSettings"].clone(), credentials })
}

// ---------------------------------------------------------------- result
pub const ERROR_CODES: [&str; 9] = ["source-read-failed", "target-call-failed", "target-write-failed", "target-refresh-failed", "target-commit-failed", "target-apply-failed", "capability-unavailable", "session-unavailable", "host-execution-failed"];
const STATUSES: [&str; 5] = ["applied", "already-applied", "unsupported", "failed", "rollback_failed"];

/// `providerProvisioningResultSchema` check, used to drop unparseable state-file records.
pub fn valid_result(v: &Value) -> bool {
    let Some(m) = v.as_object() else { return false };
    let allowed = ["syncId", "status", "personalProviderCount", "credentialCount", "configRevision", "errorMessage", "errorCode", "rolledBack"];
    m.keys().all(|k| allowed.contains(&k.as_str()))
        && m.get("syncId").and_then(Value::as_str).is_some_and(|s| !s.trim().is_empty())
        && m.get("status").and_then(Value::as_str).is_some_and(|s| STATUSES.contains(&s))
        && m.get("personalProviderCount").is_some_and(Value::is_u64)
        && m.get("credentialCount").is_some_and(Value::is_u64)
        && m.get("rolledBack").is_some_and(Value::is_boolean)
        && m.get("configRevision").map_or(true, |x| x.as_str().is_some_and(|s| !s.is_empty()))
        && m.get("errorMessage").map_or(true, Value::is_string)
        && m.get("errorCode").map_or(true, |x| x.as_str().is_some_and(|s| ERROR_CODES.contains(&s)))
}

fn read_state(text: &str) -> Vec<Value> {
    let Ok(v) = serde_json::from_str::<Value>(text) else { return vec![] };
    let mut out: Vec<Value> = vec![];
    if let Some(a) = v["records"].as_array() {
        for r in a { if r["syncId"].is_string() && valid_result(&r["result"]) { out.push(r.clone()); } }
    } else if v["syncId"].is_string() && valid_result(&v["result"]) {
        out.push(json!({"syncId": v["syncId"], "result": v["result"]})); // legacy single-record form
    }
    out
}
fn append_record(records: &mut Vec<Value>, sync_id: &str, result: &Value) {
    records.retain(|r| r["syncId"] != sync_id);
    records.push(json!({"syncId": sync_id, "result": result}));
    if records.len() > MAX_RECORDS { let n = records.len() - MAX_RECORDS; records.drain(..n); }
}

// ---------------------------------------------------------------- target
pub struct ProvisioningTarget {
    pub state_file: PathBuf,
    pub settings: Arc<dyn AccountSettingsTarget>,
    pub credentials: Arc<dyn CredentialSink>,
    pub personal: Arc<dyn PersonalConfigRepo>,
    pub runtime: Arc<ProviderRuntime>,
    pub now_ms: Arc<dyn Fn() -> u64 + Send + Sync>,
}

struct Fail { code: &'static str, message: String }
fn wf(m: impl std::fmt::Display) -> Fail { Fail { code: "target-write-failed", message: m.to_string() } }

impl ProvisioningTarget {
    pub fn new(state_file: PathBuf, settings: Arc<dyn AccountSettingsTarget>, credentials: Arc<dyn CredentialSink>, personal: Arc<dyn PersonalConfigRepo>, runtime: Arc<ProviderRuntime>) -> Self {
        Self { state_file, settings, credentials, personal, runtime, now_ms: Arc::new(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)) }
    }

    /// `Err` only for an invalid envelope or an unusable state file (nothing was written). Apply outcomes, including
    /// `failed` and `rollback_failed`, are returned as result documents.
    pub fn apply(&self, envelope: &Value) -> Result<Value, String> {
        let env = parse_envelope(envelope)?;
        validate_credentials(&env.credentials)?;
        self.runtime.start();
        with_file_lock(&self.state_file, || Ok(self.apply_locked(&env))).map_err(|e| e.to_string())?
    }

    fn apply_locked(&self, env: &Envelope) -> Result<Value, String> {
        let text = std::fs::read_to_string(&self.state_file).unwrap_or_default();
        let mut records = read_state(&text);
        if let Some(r) = records.iter().find(|r| r["syncId"] == env.sync_id.as_str()) {
            let mut res = r["result"].clone();
            res["status"] = json!("already-applied");
            return Ok(res);
        }
        let providers = env.personal_config["providerConfigRules"]["providerRules"].as_array().map_or(0, Vec::len) as u64;
        // legacy account API key entries are validated, never applied
        let oauth: Vec<&Credential> = env.credentials.iter().filter(|c| c.scope == "oauth-session").collect();
        let mut result = json!({"syncId": env.sync_id, "status": "applied", "personalProviderCount": providers, "credentialCount": oauth.len(), "rolledBack": false});

        let mut undo = Undo::default();
        match self.transaction(env, &oauth, &mut undo) {
            Ok(rev) => { result["configRevision"] = json!(rev); }
            Err(f) => {
                let errs = self.rollback(&undo);
                result["errorCode"] = json!(f.code);
                if errs.is_empty() { result["status"] = json!("failed"); result["errorMessage"] = json!(f.message); result["rolledBack"] = json!(true); }
                else { result["status"] = json!("rollback_failed"); result["errorMessage"] = json!(format!("{}；回滚失败：{}", f.message, errs.join("；"))); }
                if undo.refreshed { self.runtime.refresh("provisioning-rollback"); }
                return Ok(result);
            }
        }
        append_record(&mut records, &env.sync_id, &result);
        let doc = serde_json::to_string_pretty(&json!({"schemaVersion": 1, "records": records})).unwrap_or_default() + "\n";
        if let Err(e) = atomic_write(&self.state_file, doc.as_bytes(), true) {
            let errs = self.rollback(&undo);
            self.runtime.refresh("provisioning-rollback");
            let mut r = result.clone();
            r.as_object_mut().map(|m| m.remove("configRevision"));
            r["errorCode"] = json!("target-commit-failed");
            if errs.is_empty() { r["status"] = json!("failed"); r["errorMessage"] = json!(e.to_string()); r["rolledBack"] = json!(true); }
            else { r["status"] = json!("rollback_failed"); r["errorMessage"] = json!(format!("{}；回滚失败：{}", e, errs.join("；"))); r["rolledBack"] = json!(false); }
            return Ok(r);
        }
        Ok(result)
    }

    fn transaction(&self, env: &Envelope, oauth: &[&Credential], u: &mut Undo) -> Result<String, Fail> {
        // capture the before-state of every domain
        let before_settings = self.settings.read().map_err(wf)?;
        let before_personal = self.personal.read().map_err(wf)?;
        let mut before_creds = vec![];
        for c in oauth { before_creds.push((c.key.clone(), self.credentials.load(&c.key).map_err(wf)?)); }

        // 1. account settings (CAS against the snapshot just read; the timestamp always moves forward)
        let before_ts = before_settings["providerFamilyDomainUpdatedAt"].as_u64().unwrap_or(0);
        let ts = (self.now_ms)().max(before_ts + 1);
        let patch = json!({"providerFamilyDomain": env.account_settings["providerFamilyDomain"], "providerFamilyConnectionSelections": env.account_settings["providerFamilyConnectionSelections"], "providerFamilyDomainUpdatedAt": ts});
        self.settings.write(&patch, &before_settings).map_err(|e| wf(e.msg()))?;
        u.settings = Some((before_settings.clone(), json!({"providerFamilyDomain": patch["providerFamilyDomain"], "providerFamilyConnectionSelections": patch["providerFamilyConnectionSelections"], "providerFamilyDomainUpdatedAt": ts})));

        // 2. oauth-session credentials
        for c in oauth {
            u.creds.push((c.key.clone(), before_creds.iter().find(|b| b.0 == c.key).and_then(|b| b.1.clone()), c.value.clone()));
            self.credentials.save(&c.key, &c.value).map_err(wf)?;
        }

        // 3. personal provider config layer (CAS)
        let mut next = Map::new();
        for k in ["providerConfigRules", "modelConfigRules", "providerOrder", "defaultModelSelection"] { if let Some(v) = env.personal_config.get(k) { next.insert(k.into(), v.clone()); } }
        let next = Value::Object(next);
        self.personal.write(&next, &before_personal).map_err(|e| match e { TargetError::Conflict(_) => wf("Personal Provider Config 在同步期间被其它操作修改"), TargetError::Failed(m) => wf(m) })?;
        u.personal = Some((before_personal, next));

        // 4. refresh the runtime so the new config is live
        u.refreshed = true;
        let info = self.runtime.refresh("provisioning");
        if let Some(e) = info.error { return Err(Fail { code: "target-refresh-failed", message: e }); }
        Ok(self.personal.revision().unwrap_or_else(|| format!("gen-{}", self.runtime.directory.generation())))
    }

    /// Reverse order, each domain only if nobody else changed it since we wrote it. Returns the skipped/failed reasons.
    fn rollback(&self, u: &Undo) -> Vec<String> {
        let mut errs = vec![];
        if let Some((before, written)) = &u.personal {
            match self.personal.write(before, written) {
                Ok(()) => {}
                Err(TargetError::Conflict(_)) => errs.push("Personal Provider Config 在同步期间被其它操作修改，跳过回滚".to_string()),
                Err(TargetError::Failed(m)) => errs.push(m),
            }
        }
        for (key, before, written) in u.creds.iter().rev() {
            match self.credentials.load(key) {
                Err(e) => errs.push(e),
                Ok(cur) if cur.as_deref() == before.as_deref() => {} // never changed (the write itself failed)
                Ok(cur) if cur.as_deref() != Some(written.as_str()) => errs.push(format!("Credential {key} 在同步期间被其它操作修改，跳过回滚")),
                Ok(_) => { let r = match before { Some(v) => self.credentials.save(key, v), None => self.credentials.delete(key) }; if let Err(e) = r { errs.push(e); } }
            }
        }
        if let Some((before, written)) = &u.settings {
            // restore the old values; the timestamp still moves forward so CAS holders see a change
            let ts = (self.now_ms)().max(written["providerFamilyDomainUpdatedAt"].as_u64().unwrap_or(0) + 1);
            let patch = json!({"providerFamilyDomain": before["providerFamilyDomain"], "providerFamilyConnectionSelections": before["providerFamilyConnectionSelections"], "providerFamilyDomainUpdatedAt": ts});
            match self.settings.write(&patch, written) {
                Ok(()) => {}
                Err(TargetError::Conflict(_)) => errs.push("Account Settings 在同步期间被其它操作修改，跳过回滚".to_string()),
                Err(TargetError::Failed(m)) => errs.push(m),
            }
        }
        errs
    }

    /// RPC: `provider.provisioning.apply` (args = the envelope).
    pub fn call(&self, method: &str, args: &Value) -> Result<Value, String> {
        match method { "provider.provisioning.apply" => self.apply(args), _ => Err(format!("unknown method {method}")) }
    }
}

#[derive(Default)]
struct Undo {
    settings: Option<(Value, Value)>,
    creds: Vec<(String, Option<String>, String)>,
    personal: Option<(Value, Value)>,
    refreshed: bool,
}
