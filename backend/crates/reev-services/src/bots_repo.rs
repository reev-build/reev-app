//! Bots persistence: BotsRepo (file-lock read-modify-write, v3 files, legacy import), storage migration,
//! conversation keys, command order, model helpers. Ports bots/{repo,storageMigration,groupSessions,
//! commandOrder,modelSelectionHelpers}.ts and the shared legacy-model-identity helpers.
use crate::bots_core::*;
use crate::bots_types::*;
use crate::fsutil::{atomic_write, with_file_lock};
use crate::{ServiceError, ServiceResult};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

// ---- shared legacy model identity ----
const CANONICAL_GLM: [&str; 22] = ["GLM-5.3", "GLM-5.3-Flash", "GLM-5V-Turbo", "GLM-5.2", "GLM-5.1", "GLM-5.1-Highspeed", "GLM-5", "GLM-5-Turbo", "GLM-4.7", "GLM-4.7-FlashX", "GLM-4.7-Flash", "GLM-4.6", "GLM-4.5-Air", "GLM-4.5", "GLM-4.6V", "GLM-4.6V-Flash", "GLM-4.6V-FlashX", "GLM-4.1V-Thinking-FlashX", "GLM-4.1V-Thinking-Flash", "GLM-4-FlashX-250414", "GLM-4-Flash-250414", "GLM-4V-Flash"];
pub fn normalize_official_glm_model_id(id: &str) -> String {
    let l = id.to_lowercase();
    CANONICAL_GLM.iter().find(|c| c.to_lowercase() == l).map(|c| c.to_string()).unwrap_or_else(|| id.to_string())
}
pub fn migrate_legacy_official_glm_model_id(provider_id: &str, model_id: &str) -> String {
    let official = matches!(provider_id, "builtin:zai" | "builtin:bigmodel" | "builtin:zai-start-plan" | "builtin:bigmodel-start-plan" | "builtin:zai-coding-plan" | "builtin:bigmodel-coding-plan"
        | "account:zai-start-plan" | "account:bigmodel-start-plan" | "account:zai-individual-coding-plan" | "account:bigmodel-individual-coding-plan" | "account:zai-team-coding-plan" | "account:bigmodel-team-coding-plan");
    if official { normalize_official_glm_model_id(model_id) } else { model_id.to_string() }
}
pub fn migrate_legacy_model_provider_id(id: &str) -> Option<String> {
    Some(match id {
        "builtin:bigmodel" => "bigmodel-api",
        "builtin:zai" => "zai-api",
        "builtin:bigmodel-start-plan" => "account:bigmodel-start-plan",
        "builtin:zai-start-plan" => "account:zai-start-plan",
        "builtin:bigmodel-coding-plan" => "account:bigmodel-individual-coding-plan",
        "builtin:zai-coding-plan" => "account:zai-individual-coding-plan",
        _ => return if id.starts_with("builtin:") { None } else { Some(id.to_string()) },
    }.to_string())
}

fn decode_uri_component(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
            match h { Some(v) => { out.push(v); i += 3; } None => return s.to_string() }
        } else { out.push(b[i]); i += 1; }
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}
pub fn encode_uri_component(s: &str) -> String {
    s.bytes().map(|c| if c.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&c) { (c as char).to_string() } else { format!("%{c:02X}") }).collect()
}
pub fn encode_custom_model_value(provider_id: &str, model: Option<&str>) -> String {
    match model.filter(|m| !m.is_empty()) {
        None => format!("custom:{}", encode_uri_component(provider_id)),
        Some(m) => format!("custom:{}:{}", encode_uri_component(provider_id), encode_uri_component(m)),
    }
}
/// `(providerId, modelName)`.
pub fn decode_custom_model_value(v: &str) -> Option<(String, Option<String>)> {
    let body = v.strip_prefix("custom:")?;
    let Some(sep) = body.find(':') else { return Some((decode_uri_component(body), None)) };
    let parts: Vec<&str> = body.split(':').collect();
    if parts.len() >= 3 && parts[0] == "builtin" {
        return Some((format!("{}:{}", parts[0], parts[1]), Some(decode_uri_component(&parts[2..].join(":")))));
    }
    Some((decode_uri_component(&body[..sep]), Some(decode_uri_component(&body[sep + 1..]))))
}

// ---- storage migration (only used when the v3 file is absent) ----
fn valid_selection(v: &Value) -> Option<Value> {
    let s: ModelSelection = serde_json::from_value(v.clone()).ok()?;
    s.validate().ok()?;
    Some(serde_json::to_value(s).ok()?)
}
fn migrate_selection(o: &Map<String, Value>) -> Option<Value> {
    if let Some(ms) = o.get("modelSelection") {
        let sel = valid_selection(ms)?;
        let pid = sel["providerId"].as_str().unwrap_or_default().to_string();
        if !pid.starts_with("builtin:") { return Some(sel); }
        let new_pid = migrate_legacy_model_provider_id(&pid)?;
        let mut out = sel.clone();
        out["providerId"] = json!(new_pid);
        out["modelId"] = json!(migrate_legacy_official_glm_model_id(&pid, sel["modelId"].as_str().unwrap_or_default()));
        return Some(out);
    }
    let value = o.get("model").and_then(Value::as_str).map(str::trim).unwrap_or("");
    let custom = decode_custom_model_value(value);
    let slash = value.find('/').filter(|i| *i > 0);
    let old_pid = custom.as_ref().map(|c| c.0.clone()).or_else(|| slash.map(|i| value[..i].to_string()))?;
    let model = custom.and_then(|c| c.1).or_else(|| slash.map(|i| value[i + 1..].to_string()))?;
    if model.is_empty() { return None; }
    let pid = migrate_legacy_model_provider_id(&old_pid)?;
    let level = o.get("thoughtLevel").and_then(Value::as_str).map(str::trim).unwrap_or("");
    let mut out = json!({"providerId": pid, "modelId": migrate_legacy_official_glm_model_id(&old_pid, &model)});
    if !level.is_empty() { out["options"] = json!({"reasoningLevel": level}); }
    Some(out)
}
pub fn import_legacy_bot_config(v: &Value) -> Value {
    let Some(bots) = v.get("bots").and_then(Value::as_array).filter(|_| v.is_object()) else { return v.clone() };
    let mut out = v.as_object().cloned().unwrap();
    out.insert("version".into(), json!(3));
    out.insert("bots".into(), Value::Array(bots.iter().map(|b| {
        let Some(bo) = b.as_object() else { return b.clone() };
        let mut opts = bo.get("currentOptions").and_then(Value::as_object).cloned().unwrap_or_default();
        let sel = migrate_selection(&opts);
        match sel { Some(s) => { opts.insert("modelSelection".into(), s); } None => { opts.remove("modelSelection"); } }
        let mut nb = bo.clone();
        nb.insert("currentOptions".into(), normalize_current_options(&Value::Object(opts)));
        Value::Object(nb)
    }).collect()));
    Value::Object(out)
}
pub fn import_legacy_bot_state(v: &Value) -> Value {
    let Some(bots) = v.get("bots").and_then(Value::as_object) else { return v.clone() };
    let mut out_bots = Map::new();
    for (id, st) in bots {
        let Some(opts) = st.get("draftOptions").and_then(Value::as_object) else { out_bots.insert(id.clone(), st.clone()); continue };
        let mut d = json!({"provider": AGENT_PROVIDER});
        if let Some(s) = migrate_selection(opts) { d["modelSelection"] = s; }
        if let Some(m) = opts.get("mode").and_then(Value::as_str) { d["mode"] = json!(m); }
        let mut ns = st.clone();
        ns["draftOptions"] = normalize_draft_options(&d);
        out_bots.insert(id.clone(), ns);
    }
    let mut out = v.as_object().cloned().unwrap();
    out.insert("version".into(), json!(3));
    out.insert("bots".into(), Value::Object(out_bots));
    Value::Object(out)
}

// ---- repo ----
fn read_optional_json(p: &Path) -> ServiceResult<Option<Value>> {
    match std::fs::read_to_string(p) {
        Ok(t) => serde_json::from_str(&t).map(Some).map_err(Into::into),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
fn write_json<T: serde::Serialize>(p: &Path, v: &T) -> ServiceResult<()> {
    atomic_write(p, format!("{}\n", serde_json::to_string_pretty(v)?).as_bytes(), true)
}
fn inv(e: String) -> ServiceError { ServiceError::Invalid(e) }
fn parse_cfg(v: Value) -> ServiceResult<BotsConfigFile> { parse_config_file(&v.to_string()).map_err(inv) }
fn parse_state(v: Value) -> ServiceResult<BotsStateFile> { parse_state_file(&v.to_string()).map_err(inv) }

pub struct BotsRepo { pub config_dir: PathBuf }
impl BotsRepo {
    pub fn new(config_dir: PathBuf) -> Self { Self { config_dir } }
    fn p(&self, f: &str) -> PathBuf { self.config_dir.join(f) }

    /// v3 present => only v3 is read (a corrupt file is an error, never silently replaced by legacy).
    pub fn read_config(&self) -> ServiceResult<BotsConfigFile> {
        let path = self.p(BOTS_CONFIG_FILE);
        with_file_lock(&path, || {
            if let Some(cur) = read_optional_json(&path)? { return parse_cfg(cur); }
            let legacy = read_optional_json(&self.p(BOTS_LEGACY_CONFIG_FILE))?;
            let cfg = parse_cfg(match legacy { None => default_bots_config(), Some(l) => import_legacy_bot_config(&l) })?;
            write_json(&path, &cfg)?;
            Ok(cfg)
        })
    }
    pub fn write_config(&self, config: &BotsConfigFile) -> ServiceResult<BotsConfigFile> {
        config.validate().map_err(inv)?;
        let path = self.p(BOTS_CONFIG_FILE);
        with_file_lock(&path, || write_json(&path, config))?;
        Ok(config.clone())
    }
    pub fn read_state(&self) -> ServiceResult<BotsStateFile> {
        let path = self.p(BOTS_STATE_FILE);
        with_file_lock(&path, || self.read_state_unlocked(&path))
    }
    fn read_state_unlocked(&self, path: &Path) -> ServiceResult<BotsStateFile> {
        if let Some(cur) = read_optional_json(path)? { return parse_state(cur); }
        let v2 = read_optional_json(&self.p(BOTS_V2_STATE_FILE))?;
        let legacy = match v2 { Some(v) => Some(v), None => read_optional_json(&self.p(BOTS_LEGACY_STATE_FILE))? };
        let state = parse_state(match legacy { None => json!({"version": 3, "bots": {}}), Some(l) => import_legacy_bot_state(&l) })?;
        write_json(path, &state)?; // pin the migration result inside the lock
        Ok(state)
    }
    /// The lock spans the whole read-modify-write so two bots / provider cursors never overwrite each other.
    pub fn update_context(&self, bot_id: &str, update: impl FnOnce(Option<&BotState>) -> Option<BotState>) -> ServiceResult<Option<BotState>> {
        let path = self.p(BOTS_STATE_FILE);
        with_file_lock(&path, || {
            let mut state = self.read_state_unlocked(&path)?;
            match update(state.bots.get(bot_id)) { Some(n) => { state.bots.insert(bot_id.into(), n); } None => { state.bots.remove(bot_id); } }
            state.validate().map_err(inv)?;
            write_json(&path, &state)?;
            Ok(state.bots.get(bot_id).cloned())
        })
    }
    pub fn write_state(&self, state: &BotsStateFile) -> ServiceResult<BotsStateFile> {
        state.validate().map_err(inv)?;
        let path = self.p(BOTS_STATE_FILE);
        with_file_lock(&path, || write_json(&path, state))?;
        Ok(state.clone())
    }
}

// ---- conversation keys / ownership ----
/// Group identity is never the sender. Private = botId; group = JSON `[botId, chatId(, threadId)]`.
pub fn conversation_key(actor: &BotActor) -> Result<String, String> {
    if actor.chat_type == "private" { return Ok(actor.bot_id.clone()); }
    let chat = actor.chat_id.as_deref().map(str::trim).filter(|c| !c.is_empty()).ok_or("Group chat ID is required")?;
    let thread = match &actor.conversation_thread_id { Some(t) => t.as_deref(), None => actor.thread_id.as_deref() }.map(str::trim).filter(|t| !t.is_empty());
    Ok(match thread { Some(t) => json!([actor.bot_id, chat, t]), None => json!([actor.bot_id, chat]) }.to_string())
}
pub fn state_key(s: &BotState) -> Result<String, String> {
    conversation_key(&BotActor {
        mentioned_bot: None, provider: String::new(), bot_id: s.bot_id.clone(), provider_user_id: String::new(), display_name: None,
        chat_type: if s.group.is_some() { "group" } else { "private" }.into(),
        chat_id: s.group.as_ref().map(|g| g.chat_id.clone()), thread_id: s.group.as_ref().and_then(|g| g.thread_id.clone()),
        conversation_thread_id: None, root_message_id: None, topic_title: None, topic_url: None, provider_message_id: None, provider_context_token: None,
    })
}
pub fn is_group_owner_command(cmd: &str) -> bool { !["help", "status", "message", "answer"].contains(&cmd) }
pub fn can_answer_group_question(actor_id: &str, owner_id: &str, initiator_id: Option<&str>, is_plan: bool) -> bool {
    actor_id == owner_id || (!is_plan && Some(actor_id) == initiator_id)
}

pub const BOT_POLICY_COMMAND_ORDER: [&str; 7] = ["status", "new", "workspace", "model", "mode", "thoughtLevel", "reply"];
pub const BOT_MENU_COMMAND_ORDER: [&str; 9] = ["help", "status", "new", "workspace", "model", "mode", "thoughtLevel", "reply", "bind"];

pub fn resolve_task_model(model: Option<&str>) -> Option<&str> { model.filter(|m| !m.is_empty() && *m != "default") }
pub fn native_model_provider_id(provider: &str) -> String { format!("native:{provider}") }
