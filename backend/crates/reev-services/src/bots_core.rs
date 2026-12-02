//! Bots pure layer: command parser, config normalization, workspace scoping, credential keys.
//! Ports services/src/bots/{commandParser,config,botConfigHelpers,workspaceHelpers}.ts. Configs stay
//! `serde_json::Value` (camelCase wire shape) so unknown fields survive a round trip.
use serde_json::{json, Map, Value};

pub const ALL_BOT_WORKSPACES: &str = "*";
pub const BOT_BIND_CODE_TTL_MS: i64 = 30_000;
pub const BOTS_CONFIG_FILE: &str = "bot-config.v3.json";
pub const BOTS_LEGACY_CONFIG_FILE: &str = "bot-config.json";
pub const BOTS_LEGACY_STATE_FILE: &str = "bot-state.json";
pub const BOTS_V2_STATE_FILE: &str = "bot-state.v2.json";
pub const BOTS_STATE_FILE: &str = "bot-state.v3.json";
pub const BOTS_LEGACY_MODEL_CACHE_FILE: &str = "bots-model-cache.json";
pub const BOTS_MODEL_CACHE_FILE: &str = "bots-model-cache.v2.json";
pub const DEFAULT_REPLY_GRANULARITY: &str = "assistant_changes";
const GRANULARITIES: [&str; 4] = ["assistant_changes", "assistant_toolcalls_changes", "summary_changes", "streaming_card"];

pub fn is_feishu_provider(p: &str) -> bool { p == "feishu" || p == "lark" }

// ---- commands ----
#[derive(Debug, Clone, PartialEq)]
pub enum BotCommand {
    Message(String),
    SelectionCancel,
    TopicLeave,
    GroupHistory(Option<bool>),
    QueueCancel(String),
    GroupEnable,
    GroupDisable,
    Bind(String),
    Help,
    Status,
    New,
    Reconnect,
    WorkspaceSet(String),
    WorkspaceList,
    ModelList,
    ModelProviderSet(String),
    ModelSet(String),
    ModeSet(String),
    ModeList,
    ThoughtLevelSet(String),
    ThoughtLevelList,
    TaskSet(String),
    TaskList,
    ReplySet(String),
    ReplyList,
    Stop,
    PermissionRespond(String),
    ElicitationSubmit,
    ElicitationRespond(String),
    Approve { request_id: String, option_id: String },
    Deny(String),
    Unknown { name: String, raw: String },
}

fn split_command(text: &str) -> Option<(String, String)> {
    let t = text.trim();
    let body = t.strip_prefix('/')?;
    match body.find(char::is_whitespace) {
        None => Some((body.to_lowercase(), String::new())),
        Some(i) => {
            let ws_len = body[i..].chars().next().map(char::len_utf8).unwrap_or(1);
            Some((body[..i].to_lowercase(), body[i + ws_len..].trim().to_string()))
        }
    }
}

pub fn parse_bot_command(text: &str) -> BotCommand {
    use BotCommand::*;
    let Some((name, rest)) = split_command(text) else {
        return if text.trim() == "0" { SelectionCancel } else { Message(text.to_string()) };
    };
    let unknown = || Unknown { name: name.clone(), raw: text.to_string() };
    let has = !rest.is_empty();
    match name.as_str() {
        "leave" => TopicLeave,
        "history" => if !has || rest == "on" || rest == "off" { GroupHistory(has.then(|| rest == "on")) } else { unknown() },
        "queue-cancel" => if has { QueueCancel(rest) } else { unknown() },
        "enable" => GroupEnable,
        "disable" => GroupDisable,
        "bind" => if has { Bind(rest) } else { unknown() },
        "help" | "帮助" => Help,
        "cancel" | "取消" => SelectionCancel,
        "status" | "状态" => Status,
        "new" | "clear" | "新建" => New,
        "reconnect" | "重连" => Reconnect,
        "workspace" | "project" | "项目" => if has { WorkspaceSet(rest) } else { WorkspaceList },
        "model" | "模型" => {
            if !has { ModelList }
            else if let Some(v) = rest.strip_prefix("provider ") { ModelProviderSet(v.trim().to_string()) }
            else if let Some(v) = rest.strip_prefix("model ") { ModelSet(v.trim().to_string()) }
            else { ModelSet(rest) }
        }
        "mode" | "模式" => if has { ModeSet(rest) } else { ModeList },
        "thoughtlevel" | "thought_level" | "thought-level" | "think" | "思考" => if has { ThoughtLevelSet(rest) } else { ThoughtLevelList },
        "task" => if has { TaskSet(rest) } else { TaskList },
        "reply" | "回复" => if has { ReplySet(rest) } else { ReplyList },
        "stop" | "停止" => Stop,
        "permission" => if has { PermissionRespond(rest) } else { unknown() },
        "elicitation" | "answer" | "回答" => {
            if !has { unknown() }
            else if ["submit", "done", "完成", "提交"].contains(&rest.to_lowercase().as_str()) { ElicitationSubmit }
            else { ElicitationRespond(rest) }
        }
        "approve" => {
            let mut it = rest.split_whitespace();
            match (it.next(), it.next()) {
                (Some(r), Some(o)) => Approve { request_id: r.into(), option_id: o.into() },
                _ => unknown(),
            }
        }
        "deny" => if has { Deny(rest) } else { unknown() },
        _ => unknown(),
    }
}

// ---- credential keys ----
pub fn credential_key(bot_id: &str) -> String { format!("bot:{bot_id}:credential") }
pub fn webhook_secret_key(bot_id: &str) -> String { format!("bot:{bot_id}:webhook-secret") }

// ---- reply granularity ----
pub fn supported_granularities(provider: &str) -> Vec<&'static str> {
    if is_feishu_provider(provider) { vec!["streaming_card"] } else { GRANULARITIES.iter().copied().filter(|g| *g != "streaming_card").collect() }
}
pub fn normalize_reply_granularity(provider: &str, mode: Option<&str>) -> &'static str {
    let supported = supported_granularities(provider);
    let cand = mode.unwrap_or(DEFAULT_REPLY_GRANULARITY);
    supported.iter().copied().find(|g| *g == cand).unwrap_or(supported[0])
}
pub fn default_reply_granularity(provider: Option<&str>) -> &'static str {
    provider.map(|p| normalize_reply_granularity(p, None)).unwrap_or(DEFAULT_REPLY_GRANULARITY)
}

// ---- config normalization ----
pub fn default_bots_config() -> Value { json!({"version": 3, "bots": []}) }

pub fn normalize_command_policy(c: &Value) -> Value {
    let b = |k: &str| c.get(k).and_then(Value::as_bool);
    // Defaults: status/new/workspace/model/mode/thoughtLevel/reply = true; the removed `cli` field is dropped.
    json!({
        "status": b("status").unwrap_or(true), "new": b("new").unwrap_or(true), "workspace": b("workspace").unwrap_or(true),
        "model": b("model").unwrap_or(true), "mode": b("mode").unwrap_or(true), "thoughtLevel": b("thoughtLevel").unwrap_or(true),
        "reply": b("reply").unwrap_or(true),
    })
    .as_object().cloned().map(|mut m| {
        for k in ["sandboxMode", "approvalPolicy"] { if let Some(v) = b(k) { m.insert(k.into(), json!(v)); } }
        Value::Object(m)
    }).unwrap()
}

fn valid_model_selection(v: &Value) -> bool {
    let ne = |k: &str| v.get(k).and_then(Value::as_str).is_some_and(|s| !s.is_empty());
    v.is_object() && ne("providerId") && ne("modelId")
}
fn truthy_str<'a>(v: &'a Value, k: &str) -> Option<&'a str> { v.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()) }

pub fn normalize_current_options(o: &Value) -> Value {
    let mut m = Map::new();
    if let Some(s) = o.get("modelSelection").filter(|s| valid_model_selection(s)) { m.insert("modelSelection".into(), s.clone()); }
    for k in ["mode", "sandboxMode", "approvalPolicy"] { if let Some(s) = truthy_str(o, k) { m.insert(k.into(), json!(s)); } }
    Value::Object(m)
}

pub fn normalize_draft_options(o: &Value) -> Value {
    let mut m = Map::new();
    m.insert("provider".into(), o.get("provider").cloned().unwrap_or(Value::Null));
    if let Some(s) = o.get("modelSelection").filter(|s| valid_model_selection(s)) { m.insert("modelSelection".into(), s.clone()); }
    if let Some(s) = truthy_str(o, "mode") { m.insert("mode".into(), json!(s)); }
    Value::Object(m)
}

// ---- workspaces ----
pub fn workspace_key(path: &str, identity: Option<&str>) -> String {
    identity.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(path).to_string()
}
pub fn workspace_label(path: &str) -> String {
    path.split(['/', '\\']).filter(|s| !s.is_empty()).next_back().unwrap_or(path).to_string()
}
pub fn create_workspace_ref(path: &str, identity: Option<&str>) -> Value {
    let mut m = Map::new();
    m.insert("id".into(), json!(workspace_key(path, identity)));
    m.insert("label".into(), json!(workspace_label(path)));
    m.insert("workspacePath".into(), json!(path));
    if let Some(i) = identity { m.insert("workspaceIdentity".into(), json!(i)); }
    Value::Object(m)
}

fn all_allowed(allowed: &[String]) -> bool { allowed.is_empty() || allowed.iter().any(|a| a == ALL_BOT_WORKSPACES) }

pub fn normalize_allowed_workspaces(allowed: &[String]) -> Vec<String> {
    let ids: Vec<String> = allowed.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    if all_allowed(&ids) { return vec![ALL_BOT_WORKSPACES.into()]; }
    let mut out: Vec<String> = vec![];
    for i in ids { if !out.contains(&i) { out.push(i); } }
    out
}
pub fn is_workspace_allowed(id: &str, allowed: &[String]) -> bool { all_allowed(allowed) || allowed.iter().any(|a| a == id) }

fn s<'a>(v: &'a Value, k: &str) -> &'a str { v.get(k).and_then(Value::as_str).unwrap_or("") }
pub fn filter_allowed_workspaces(refs: &[Value], allowed: &[String]) -> Vec<Value> {
    if all_allowed(allowed) { return refs.to_vec(); }
    refs.iter().filter(|w| allowed.iter().any(|a| a == s(w, "id"))).cloned().collect()
}

fn resolve_canonical_id(value: &str, refs: &[Value]) -> String {
    let t = value.trim();
    if t.is_empty() { return value.to_string(); }
    if let Some(w) = refs.iter().find(|w| s(w, "id") == t) { return s(w, "id").to_string(); }
    let c: Vec<&Value> = refs.iter().filter(|w| {
        s(w, "workspaceIdentity") == t
            || (w.get("workspaceIdentity").and_then(Value::as_str).is_none() && w.get("rootPaths").and_then(Value::as_array).is_some_and(|r| r.iter().any(|p| p.as_str() == Some(t))))
            || s(w, "workspacePath") == t
    }).collect();
    if c.len() == 1 { s(c[0], "id").to_string() } else { t.to_string() }
}
pub fn normalize_configured_allowed_workspaces(allowed: &[String], refs: &[Value]) -> Vec<String> {
    let n = normalize_allowed_workspaces(allowed);
    if all_allowed(&n) { return vec![ALL_BOT_WORKSPACES.into()]; }
    let mut out: Vec<String> = vec![];
    for i in n { let r = resolve_canonical_id(&i, refs); if !out.contains(&r) { out.push(r); } }
    out
}
fn allowed_of(bot: &Value) -> Vec<String> {
    bot.get("allowedWorkspaces").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}
pub fn first_allowed_workspace(refs: &[Value], bot: &Value) -> Option<Value> { filter_allowed_workspaces(refs, &allowed_of(bot)).into_iter().next() }

/// JS `Number.parseInt(s, 10)`: optional sign then leading digits.
fn js_parse_int(s: &str) -> Option<i64> {
    let t = s.trim_start();
    let (neg, d) = match t.strip_prefix('-') { Some(r) => (true, r), None => (false, t.strip_prefix('+').unwrap_or(t)) };
    let digits: String = d.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<i64>().ok().map(|n| if neg { -n } else { n })
}
pub fn resolve_workspace_by_value(refs: &[Value], value: &str, allowed: &[String]) -> Option<Value> {
    let t = value.trim();
    let ws = filter_allowed_workspaces(refs, allowed);
    if let Some(i) = js_parse_int(t).filter(|i| *i > 0) { return ws.get(i as usize - 1).cloned(); }
    let norm = t.to_lowercase();
    if let Some(w) = ws.iter().find(|w| s(w, "id") == t) { return Some(w.clone()); }
    let m: Vec<&Value> = ws.iter().filter(|w| {
        s(w, "label").trim().to_lowercase() == norm || s(w, "workspacePath") == t
            || workspace_key(s(w, "workspacePath"), w.get("workspaceIdentity").and_then(Value::as_str)) == t
    }).collect();
    (m.len() == 1).then(|| m[0].clone())
}

// ---- bot lookup / normalization ----
fn bots(config: &Value) -> &[Value] { config.get("bots").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) }
fn enabled(b: &Value) -> bool { b.get("enabled").and_then(Value::as_bool).unwrap_or(false) }
pub fn find_bot(config: &Value, bot_id: &str) -> Option<Value> { bots(config).iter().find(|b| s(b, "id") == bot_id).cloned() }

pub fn find_callback_bot(config: &Value, provider: &str, payload: &Value) -> Option<Value> {
    if !payload.is_object() { return None; }
    let id = payload.get("botId").and_then(Value::as_str).unwrap_or("");
    if !id.is_empty() { return find_bot(config, id); }
    bots(config).iter().find(|b| s(b, "provider") == provider && enabled(b)).cloned()
}

/// `actor`: {provider, botId, chatType, providerUserId}.
pub fn find_authorized_bot(config: &Value, actor: &Value) -> Option<Value> {
    let (prov, bot_id) = (s(actor, "provider"), s(actor, "botId"));
    let by_id = |p: &str| bots(config).iter().find(|b| enabled(b) && s(b, "id") == bot_id && s(b, "provider") == p).cloned();
    if s(actor, "chatType") == "group" && is_feishu_provider(prov) { return by_id(prov); }
    if prov == "weixin" { return by_id("weixin"); }
    bots(config).iter().find(|b| enabled(b) && s(b, "provider") == prov && s(b, "providerUserId") == s(actor, "providerUserId")).cloned()
}
pub fn find_bound_user(bot: &Value, actor: &Value) -> Option<Value> {
    (s(actor, "provider") == "weixin" || s(bot, "providerUserId") == s(actor, "providerUserId")).then(|| bot.clone())
}

pub fn normalize_bot_config(bot: &Value) -> Value {
    let mut b = bot.as_object().cloned().unwrap_or_default();
    let provider = s(bot, "provider").to_string();
    let allowed = normalize_allowed_workspaces(&allowed_of(bot));
    b.insert("allowedWorkspaces".into(), json!(allowed));
    b.insert("allowedCommands".into(), normalize_command_policy(bot.get("allowedCommands").unwrap_or(&Value::Null)));
    b.insert("currentOptions".into(), normalize_current_options(bot.get("currentOptions").unwrap_or(&Value::Null)));
    b.insert("replyMode".into(), json!(normalize_reply_granularity(&provider, bot.get("replyMode").and_then(Value::as_str))));
    if provider == "weixin" { b.remove("webhookUrl"); }
    Value::Object(b)
}
pub fn normalize_config_bots(config: &Value) -> Value {
    let mut c = config.as_object().cloned().unwrap_or_default();
    c.insert("bots".into(), Value::Array(bots(config).iter().map(normalize_bot_config).collect()));
    Value::Object(c)
}

pub fn is_user_command_allowed(bot: &Value, cmd: &str) -> bool {
    if matches!(cmd, "help" | "message" | "approve" | "task" | "stop") { return true; }
    let p = normalize_command_policy(bot.get("allowedCommands").unwrap_or(&Value::Null));
    let key = if cmd == "reconnect" { "workspace" } else { cmd };
    p.get(key).and_then(Value::as_bool) != Some(false)
}
