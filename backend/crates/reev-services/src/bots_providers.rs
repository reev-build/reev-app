//! Bot provider adapters, ported from bots/providers/{types,providerRequest,telegramProvider,
//! webhookProvider,groupInputReaction,groupMemberDirectory}.ts.
//!
//! Sync port: HTTP goes through the injected `HttpClient` (see oauth_providers.rs); request timeouts
//! ride on HttpRequest.timeout_ms. AbortSignal parameters of the original are dropped - in Rust the
//! caller abandons a call instead. Optional adapter methods of the original return "absent" defaults
//! here (Ok(None)/Ok(())); callers can invoke them unconditionally.
use crate::bots_repo::BOT_MENU_COMMAND_ORDER;
use crate::bots_types::*;
use crate::oauth_providers::{FullHttpResponse, HttpClient, HttpRequest};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

// ---------- providerRequest.ts ----------
pub const BOT_PROVIDER_REQUEST_TIMEOUT_MS: u64 = 15_000;
const TELEGRAM_ATTACHMENT_DOWNLOAD_TIMEOUT_MS: u64 = 30_000;

pub struct BotProviderResponse {
    pub ok: bool,
    pub status: u16,
}

pub struct BotProviderJsonResponse {
    pub ok: bool,
    pub status: u16,
    pub payload: Option<Value>,
    pub response_log_id: Option<String>,
}

pub(crate) fn full_request(method: &'static str, url: &str, headers: Vec<(String, String)>, body: Option<String>, timeout_ms: u64) -> HttpRequest {
    HttpRequest { method, url: url.to_string(), headers, body, timeout_ms }
}

/// Third-party Bot APIs do not necessarily end hung requests; every callback ACK and outbound
/// message must be bounded or a single request stalls the actor's serial queue.
pub fn fetch_bot_provider(client: &dyn HttpClient, method: &'static str, url: &str, headers: Vec<(String, String)>, body: Option<String>, timeout_ms: u64) -> Result<BotProviderResponse, String> {
    let r = client.send_full(full_request(method, url, headers, body, timeout_ms))?;
    Ok(BotProviderResponse { ok: (200..300).contains(&r.status), status: r.status })
}

pub fn fetch_bot_provider_json(client: &dyn HttpClient, method: &'static str, url: &str, headers: Vec<(String, String)>, body: Option<String>, timeout_ms: u64) -> Result<BotProviderJsonResponse, String> {
    let r = client.send_full(full_request(method, url, headers, body, timeout_ms))?;
    let ok = (200..300).contains(&r.status);
    let text = String::from_utf8_lossy(&r.body);
    let mut payload = None;
    if !text.is_empty() {
        match serde_json::from_str::<Value>(&text) {
            Ok(v) => payload = Some(v),
            Err(e) => {
                if ok {
                    return Err(e.to_string());
                }
            }
        }
    }
    let response_log_id = r.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("x-tt-logid")).map(|(_, v)| v.clone());
    Ok(BotProviderJsonResponse { ok, status: r.status, payload, response_log_id })
}

fn json_headers() -> Vec<(String, String)> {
    vec![("content-type".into(), "application/json".into())]
}

/// Constant-time secret comparison for webhook callback verification (the callback processor
/// compares the inbound secret against the vault-loaded one; naive != leaks length and prefix).
pub fn constant_time_secret_eq(a: &str, b: &str) -> bool {
    let (x, y) = (a.as_bytes(), b.as_bytes());
    let mut diff = (x.len() ^ y.len()) as u8;
    let n = x.len().max(y.len());
    for i in 0..n {
        diff |= x.get(i).copied().unwrap_or(0) ^ y.get(i).copied().unwrap_or(0);
    }
    diff == 0
}

/// Strip a secret from transport error strings before they surface: telegram puts the bot token
/// in the request URL path, and a transport error may quote the URL.
pub fn redact_secret(err: String, secret: &str) -> String {
    if secret.is_empty() {
        return err;
    }
    err.replace(secret, "***")
}

/// The webhook provider posts the bot's secret header to a user-configured URL: require http(s)
/// and refuse loopback/private/literal-blocked hosts so a config (possibly an imported one) cannot
/// turn the hub into an SSRF oracle or leak the secret to a local service. DNS-level guarding is
/// the host's choice via `UreqClient::guarded`.
fn guard_webhook_url(url: &str) -> Result<(), ProviderError> {
    let bad = || ProviderError::msg("webhook URL must be http(s) with a public host");
    let (scheme, rest) = url.split_once("://").ok_or_else(bad)?;
    if scheme != "http" && scheme != "https" {
        return Err(bad());
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    let host = if let Some(h) = authority.strip_prefix('[') {
        h.split(']').next().unwrap_or("")
    } else {
        authority.split(':').next().unwrap_or("")
    };
    if host.is_empty() || crate::net_guard::blocked_host_literal(host) {
        return Err(bad());
    }
    Ok(())
}

// ---------- types.ts ----------
/// Carries the structured fields the original attaches to thrown Errors (deliveryRejected, retryAfter,
/// deliveryReplyUnavailable). The reply-unavailable flag lets the delivery owner fire anchor degradation.
#[derive(Debug, Clone)]
pub struct ProviderError {
    pub message: String,
    pub delivery_rejected: bool,
    pub retry_after: Option<f64>,
    pub delivery_reply_unavailable: bool,
}
impl ProviderError {
    pub fn msg(m: impl Into<String>) -> Self {
        Self { message: m.into(), delivery_rejected: false, retry_after: None, delivery_reply_unavailable: false }
    }
    /// deliveryRejected error; `reply_unavailable` maps the original's deliveryReplyUnavailable flag
    /// (Feishu code 230011), which triggers reply-anchor degradation in the delivery owner.
    pub fn rejected(m: impl Into<String>, reply_unavailable: bool) -> Self {
        Self { message: m.into(), delivery_rejected: true, retry_after: None, delivery_reply_unavailable: reply_unavailable }
    }
}
impl std::fmt::Display for ProviderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl From<String> for ProviderError {
    fn from(s: String) -> Self {
        Self::msg(s)
    }
}

#[derive(Debug, Clone, Default)]
pub struct BotTypingTarget {
    pub provider_user_id: String,
    pub provider_message_id: Option<String>,
    pub provider_context_token: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BotCardHandle {
    pub provider_message_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum BotStreamingReplyCardBlock {
    Message { text: String },
    Tools { summaries: Vec<String>, #[serde(default, skip_serializing_if = "Option::is_none")] title: Option<String>, #[serde(default, skip_serializing_if = "Option::is_none")] expanded: Option<bool> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct BotStreamingReplyCardState {
    pub provider_user_id: String,
    pub locale: Option<String>,
    pub blocks: Vec<BotStreamingReplyCardBlock>,
    pub status: String, // "running" | "sealed" | "completed" | "error"
}

#[derive(Debug, Clone, Default)]
pub struct BotProviderAcknowledgeResult {
    pub handled: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct BotProviderTestResult {
    pub ok: bool,
    pub message: String,
    pub name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ResolvedTopic {
    pub thread_id: String,
    pub root_message_id: String,
    pub topic_title: String,
    pub topic_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct BotGroupInfo {
    pub name: String,
    pub chat_mode: Option<String>, // "group" | "topic"
}

/// Pick<BotProviderCallbackResult, "responseBody" | "status">.
#[derive(Debug, Clone, Default)]
pub struct BotCallbackResponse {
    pub response_body: Option<Value>,
    pub status: Option<i64>,
}

/// SelectionPrompt (shared/bots.ts) as consumed by providers; BotOutboundMessage carries it as Value.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectionOption {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectionPrompt {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cancel_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_cancel: Option<bool>,
    pub action: String,
    pub options: Vec<SelectionOption>,
}

pub type CredentialLoader = Arc<dyn Fn(&str) -> Result<Option<String>, String> + Send + Sync>;

/// BotProviderAdapter. `parse_callback`, `test` and `send` are required; every optional method of
/// the original has an "absent" default here.
#[allow(unused_variables)]
pub trait BotProviderAdapter {
    fn parse_callback(&self, payload: &Value) -> Vec<BotInboundMessage>;
    fn test(&self, bot: &BotConfig) -> Result<BotProviderTestResult, ProviderError>;
    fn send(&self, bot: &BotConfig, message: &BotOutboundMessage) -> Result<Option<BotCardHandle>, ProviderError>;

    fn resolve_name(&self, bot: &BotConfig) -> Result<Option<String>, ProviderError> {
        Ok(None)
    }
    fn sync_commands(&self, bot: &BotConfig) -> Result<(), ProviderError> {
        Ok(())
    }
    fn send_typing(&self, bot: &BotConfig, target: &BotTypingTarget) -> Result<(), ProviderError> {
        Ok(())
    }
    fn start_typing(&self, bot: &BotConfig, target: &BotTypingTarget) -> Result<(), ProviderError> {
        Ok(())
    }
    fn stop_typing(&self, bot: &BotConfig, target: &BotTypingTarget) -> Result<(), ProviderError> {
        Ok(())
    }
    fn resolve_actor_display_name(&self, bot: &BotConfig, actor: &BotActor) -> Result<Option<String>, ProviderError> {
        Ok(None)
    }
    fn acknowledge_callback(&self, bot: &BotConfig, payload: &Value, text: Option<&str>, message: Option<&BotOutboundMessage>) -> Result<Option<BotProviderAcknowledgeResult>, ProviderError> {
        Ok(None)
    }
    fn create_streaming_reply_card(&self, bot: &BotConfig, state: &BotStreamingReplyCardState) -> Result<Option<BotCardHandle>, ProviderError> {
        Ok(None)
    }
    fn update_streaming_reply_card(&self, bot: &BotConfig, handle: &BotCardHandle, state: &BotStreamingReplyCardState) -> Result<(), ProviderError> {
        Ok(())
    }
    fn split_streaming_reply_card_states(&self, state: &BotStreamingReplyCardState) -> Vec<BotStreamingReplyCardState> {
        vec![state.clone()]
    }
    fn create_transient_interaction_card(&self, bot: &BotConfig, message: &BotOutboundMessage) -> Result<Option<BotCardHandle>, ProviderError> {
        Ok(None)
    }
    fn update_transient_interaction_card(&self, bot: &BotConfig, handle: &BotCardHandle, message: &BotOutboundMessage) -> Result<(), ProviderError> {
        Ok(())
    }
    fn delete_transient_interaction_card(&self, bot: &BotConfig, handle: &BotCardHandle) -> Result<(), ProviderError> {
        Ok(())
    }
    fn prepare_callback_payload(&self, bot: &BotConfig, payload: &Value) -> Result<Value, ProviderError> {
        Ok(payload.clone())
    }
    fn handle_callback_response(&self, bot: &BotConfig, payload: &Value) -> Result<Option<BotCallbackResponse>, ProviderError> {
        Ok(None)
    }
    fn download_attachment(&self, bot: &BotConfig, attachment: &BotInboundAttachment, actor: Option<&BotActor>) -> Result<Option<(BotInboundAttachment, Vec<u8>)>, ProviderError> {
        Ok(None)
    }
    fn read_topic_resource_message(&self, bot: &BotConfig, target: &crate::bots_topic::TopicResourceTarget) -> Result<Option<crate::bots_topic::NativeTopicResourceMessage>, ProviderError> {
        Ok(None)
    }
    fn resolve_topic(&self, bot: &BotConfig, actor: &BotActor) -> Result<Option<ResolvedTopic>, ProviderError> {
        Ok(None)
    }
    fn read_topic_history(&self, bot: &BotConfig, request: &crate::bots_topic::BotTopicHistoryRequest) -> Result<Option<BotTopicContext>, ProviderError> {
        Ok(None)
    }
    fn get_group_member_names(&self, bot: &BotConfig, chat_id: &str) -> Result<Option<BTreeMap<String, String>>, ProviderError> {
        Ok(None)
    }
    fn get_group_info(&self, bot: &BotConfig, chat_id: &str) -> Result<Option<BotGroupInfo>, ProviderError> {
        Ok(None)
    }
    fn update_input_reaction(&self, bot: &BotConfig, message_id: &str, state: &str) -> Result<(), ProviderError> {
        Ok(())
    }
}

fn inbound(bot_id: &str, actor: BotActor, text: String) -> BotInboundMessage {
    BotInboundMessage {
        command_text: None,
        bot_open_id: None,
        sender_type: None,
        content_parts: None,
        mentioned_bot: None,
        topic_root_is_current_bot: None,
        referenced_message: None,
        group_card: None,
        group_card_action: None,
        bot_id: bot_id.into(),
        actor,
        text,
        attachments: None,
        elicitation_response: None,
        received_at: None,
    }
}

fn actor(provider: &str, bot_id: &str, user_id: String) -> BotActor {
    BotActor {
        mentioned_bot: None,
        provider: provider.into(),
        bot_id: bot_id.into(),
        provider_user_id: user_id,
        display_name: None,
        chat_type: String::new(),
        chat_id: None,
        thread_id: None,
        conversation_thread_id: None,
        root_message_id: None,
        topic_title: None,
        topic_url: None,
        provider_message_id: None,
        provider_context_token: None,
    }
}

// ---------- groupInputReaction.ts ----------
/// GroupInputReaction: "waiting" | "working" | "done" | "failed" | "cancelled".
fn reaction_rank(s: &str) -> u8 {
    match s {
        "waiting" => 0,
        "working" => 1,
        _ => 2,
    }
}

/// `createGroupInputReactionUpdater`: per-key serialization with no state regression. The sync port
/// holds one lock, which serializes a little more than the original's per-key chains but preserves
/// ordering and the terminal-state guard. Receive confirmation may arrive after start/finish events.
pub struct GroupInputReactionUpdater<F: Fn(&str, &str) -> Result<(), String> + Send + Sync> {
    apply: F,
    entries: Mutex<HashMap<String, (String, Option<String>)>>, // key -> (desired, applied)
}

impl<F: Fn(&str, &str) -> Result<(), String> + Send + Sync> GroupInputReactionUpdater<F> {
    pub fn new(apply: F) -> Self {
        Self { apply, entries: Mutex::new(HashMap::new()) }
    }

    pub fn update(&self, key: &str, state: &str) -> Result<(), String> {
        let mut g = crate::lock_recover(&self.entries);
        if let Some((desired, applied)) = g.get_mut(key) {
            if reaction_rank(state) < reaction_rank(desired) || (reaction_rank(desired) == 2 && state != desired.as_str()) {
                return Ok(());
            }
            *desired = state.to_string();
            if applied.as_deref() == Some(state) {
                return Ok(());
            }
            (self.apply)(key, state)?;
            g.get_mut(key).unwrap().1 = Some(state.to_string());
        } else {
            g.insert(key.to_string(), (state.to_string(), None));
            (self.apply)(key, state)?;
            g.get_mut(key).unwrap().1 = Some(state.to_string());
        }
        Ok(())
    }
}

// ---------- groupMemberDirectory.ts ----------
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GroupMemberItem {
    pub member_id: Option<String>,
    pub name: Option<String>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GroupMemberPage {
    pub items: Option<Vec<GroupMemberItem>>,
    pub has_more: Option<bool>,
    pub page_token: Option<String>,
}

/// `createGroupMemberDirectory`: 60s success / 30s failure cache, insertion-ordered, capped at 128.
/// The sync port holds the cache lock during the paged read, which also dedups in-flight fetches.
pub struct GroupMemberDirectory {
    now: Arc<dyn Fn() -> i64 + Send + Sync>,
    cache: Mutex<Vec<(String, (i64, Result<BTreeMap<String, String>, String>))>>,
}

impl GroupMemberDirectory {
    pub fn new(now: Arc<dyn Fn() -> i64 + Send + Sync>) -> Self {
        Self { now, cache: Mutex::new(Vec::new()) }
    }

    pub fn read(&self, key: &str, read_page: impl Fn(Option<&str>) -> Result<GroupMemberPage, String>) -> Result<BTreeMap<String, String>, String> {
        let mut cache = crate::lock_recover(&self.cache);
        let now = (self.now)();
        if let Some((_, (expires, value))) = cache.iter().find(|(k, _)| k == key) {
            if *expires > now {
                return value.clone();
            }
        }
        let result = (|| {
            let mut names = BTreeMap::new();
            let mut visited = HashSet::new();
            let mut cursor: Option<String> = None;
            loop {
                let page = read_page(cursor.as_deref())?;
                for member in page.items.unwrap_or_default() {
                    if let (Some(id), Some(name)) = (member.member_id, member.name) {
                        let trimmed = name.trim();
                        if id.starts_with("ou_") && !trimmed.is_empty() {
                            names.insert(id, trimmed.to_string());
                        }
                    }
                }
                if page.has_more != Some(true) {
                    break;
                }
                cursor = page.page_token;
                match &cursor {
                    Some(c) if !c.is_empty() && visited.insert(c.clone()) => {}
                    _ => return Err("Invalid group member pagination".to_string()),
                }
            }
            Ok(names)
        })();
        let expires = now + if result.is_ok() { 60_000 } else { 30_000 };
        cache.retain(|(k, _)| k != key);
        cache.push((key.to_string(), (expires, result.clone())));
        if cache.len() > 128 {
            let _ = cache.remove(0);
        }
        result
    }
}

// ---------- telegramProvider.ts ----------
pub struct TelegramBotProvider {
    client: Arc<dyn HttpClient>,
    load_credential: CredentialLoader,
}

const TELEGRAM_COMMAND_NAMES: [(&str, &str); 9] = [
    ("help", "help"),
    ("status", "status"),
    ("new", "new"),
    ("workspace", "project"),
    ("model", "model"),
    ("mode", "mode"),
    ("thoughtLevel", "think"),
    ("reply", "reply"),
    ("bind", "bind"),
];
const TELEGRAM_COMMAND_DESCRIPTIONS: [(&str, &str); 9] = [
    ("help", "Show help"),
    ("status", "Show current status"),
    ("new", "Create a new task"),
    ("workspace", "Select project"),
    ("model", "Select model"),
    ("mode", "Select mode"),
    ("thoughtLevel", "Select thinking level"),
    ("reply", "Select reply detail"),
    ("bind", "Bind this chat"),
];

fn u16s(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn from16(v: &[u16]) -> String {
    String::from_utf16_lossy(v)
}

/// JS slices by UTF-16 code units.
pub fn split_telegram_text(text: &str) -> Vec<String> {
    let limit = 3900;
    let u = u16s(text);
    let chunks: Vec<String> = u.chunks(limit).map(from16).collect();
    if chunks.is_empty() {
        vec![text.to_string()]
    } else {
        chunks
    }
}

pub fn truncate_callback_toast(text: &str) -> String {
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let u = u16s(&normalized);
    if u.len() > 180 {
        format!("{}...", from16(&u[..177]))
    } else {
        normalized
    }
}

fn default_mime_for_kind(kind: &str) -> &'static str {
    match kind {
        "image" => "image/jpeg",
        "audio" => "audio/mpeg",
        "video" => "video/mp4",
        _ => "application/octet-stream",
    }
}

fn num_or_str_id(v: &Value) -> Option<String> {
    match v {
        Value::Number(n) => Some(n.to_string()),
        Value::String(s) => Some(s.clone()),
        _ => None,
    }
}

fn read_telegram_file_attachment(value: &Value, kind: &str, fallback_name: &str) -> Option<BotInboundAttachment> {
    let o = value.as_object()?;
    let provider_file_id = o.get("file_id").and_then(Value::as_str).filter(|s| !s.is_empty())?;
    let filename = o.get("file_name").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).unwrap_or(fallback_name);
    let mime = o.get("mime_type").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).unwrap_or_else(|| default_mime_for_kind(kind));
    Some(BotInboundAttachment {
        id: provider_file_id.to_string(),
        kind: kind.into(),
        filename: filename.into(),
        mime_type: mime.into(),
        size_bytes: o.get("file_size").and_then(Value::as_f64),
        provider_file_id: Some(provider_file_id.to_string()),
        download_url: None,
        data_base64: None,
        local_path: None,
        provider_metadata: None,
    })
}

pub fn read_telegram_attachments(message: &Value) -> Vec<BotInboundAttachment> {
    let photo = message
        .get("photo")
        .and_then(Value::as_array)
        .and_then(|a| a.iter().filter(|p| p.is_object()).next_back())
        .and_then(|p| read_telegram_file_attachment(p, "image", "telegram-photo.jpg"));
    [
        photo,
        read_telegram_file_attachment(message.get("document").unwrap_or(&Value::Null), "file", "telegram-document"),
        read_telegram_file_attachment(message.get("video").unwrap_or(&Value::Null), "video", "telegram-video.mp4"),
        read_telegram_file_attachment(message.get("audio").unwrap_or(&Value::Null), "audio", "telegram-audio"),
        read_telegram_file_attachment(message.get("voice").unwrap_or(&Value::Null), "audio", "telegram-voice.ogg"),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub fn read_telegram_private_message(bot_id: &str, update: &Value) -> Option<BotInboundMessage> {
    let message = update.get("message")?.as_object()?;
    let chat = message.get("chat").and_then(Value::as_object);
    let from = message.get("from").and_then(Value::as_object);
    let text = message
        .get("text")
        .and_then(Value::as_str)
        .or_else(|| message.get("caption").and_then(Value::as_str))
        .unwrap_or("")
        .to_string();
    let user_id = from.and_then(|f| f.get("id")).and_then(num_or_str_id).unwrap_or_default();
    let chat_type = if chat.and_then(|c| c.get("type")).and_then(Value::as_str) == Some("private") { "private" } else { "group" };
    let attachments = read_telegram_attachments(&Value::Object(message.clone()));
    if (text.is_empty() && attachments.is_empty()) || user_id.is_empty() {
        return None;
    }
    let mut a = actor("telegram", bot_id, user_id);
    a.display_name = from
        .and_then(|f| f.get("username")).and_then(Value::as_str)
        .or_else(|| from.and_then(|f| f.get("first_name")).and_then(Value::as_str))
        .map(str::to_string);
    a.chat_type = chat_type.into();
    a.chat_id = chat.and_then(|c| c.get("id")).and_then(num_or_str_id);
    a.provider_message_id = message.get("message_id").and_then(num_or_str_id);
    let mut m = inbound(bot_id, a, text);
    if !attachments.is_empty() {
        m.attachments = Some(attachments);
    }
    Some(m)
}

pub fn build_selection_callback_data(selection: &SelectionPrompt, _option_id: &str, index: usize) -> String {
    let n = index + 1;
    match selection.action.as_str() {
        "permission.respond" => format!("zc:permission:{n}"),
        "elicitation.respond" => match &selection.token {
            Some(t) => format!("zc:e:{t}:{n}"),
            None => format!("zc:elicitation:{n}"),
        },
        "model.provider.set" => format!("zc:cmd:/model provider {n}"),
        "model.set" => format!("zc:cmd:/model model {n}"),
        // Telegram callback_data is capped at 64 bytes; only the list index goes back.
        other => format!("zc:{}:{n}", other.replace(".set", "")),
    }
}

pub fn build_selection_reply_markup(selection: &SelectionPrompt) -> Value {
    let mut rows: Vec<Value> = selection
        .options
        .iter()
        .enumerate()
        .map(|(i, o)| json!([{ "text": o.label, "callback_data": build_selection_callback_data(selection, &o.id, i) }]))
        .collect();
    if selection.show_cancel != Some(false) {
        rows.push(json!([{ "text": selection.cancel_label.clone().unwrap_or_else(|| "Cancel".into()), "callback_data": "zc:cancel" }]));
    }
    json!({ "inline_keyboard": rows })
}

pub fn decode_telegram_callback_data(data: &str) -> String {
    if data == "zc:cancel" {
        return "/cancel".into();
    }
    if let Some(rest) = data.strip_prefix("zc:e:") {
        let mut it = rest.splitn(2, ':');
        let (token, value) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
        return if !token.is_empty() && !value.is_empty() { format!("/elicitation {token} {value}") } else { "/elicitation".into() };
    }
    if let Some(rest) = data.strip_prefix("zc:cmd:") {
        return rest.to_string();
    }
    if let Some(rest) = data.strip_prefix("zc:") {
        return format!("/{}", rest.replacen(':', " ", 1));
    }
    data.to_string()
}

pub fn read_telegram_callback_message(bot_id: &str, update: &Value) -> Option<BotInboundMessage> {
    let callback_query = update.get("callback_query")?.as_object()?;
    let message = callback_query.get("message").and_then(Value::as_object);
    let chat = message.and_then(|m| m.get("chat")).and_then(Value::as_object);
    let from = callback_query.get("from").and_then(Value::as_object);
    let data = callback_query.get("data").and_then(Value::as_str).unwrap_or("");
    let user_id = from.and_then(|f| f.get("id")).and_then(num_or_str_id).unwrap_or_default();
    if data.is_empty() || user_id.is_empty() {
        return None;
    }
    let command_text = decode_telegram_callback_data(data);
    let mut a = actor("telegram", bot_id, user_id);
    a.display_name = from
        .and_then(|f| f.get("username")).and_then(Value::as_str)
        .or_else(|| from.and_then(|f| f.get("first_name")).and_then(Value::as_str))
        .map(str::to_string);
    a.chat_type = if chat.and_then(|c| c.get("type")).and_then(Value::as_str) == Some("private") { "private".into() } else { "group".into() };
    a.chat_id = chat.and_then(|c| c.get("id")).and_then(num_or_str_id);
    a.provider_message_id = callback_query
        .get("id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| message.and_then(|m| m.get("message_id")).and_then(num_or_str_id));
    Some(inbound(bot_id, a, command_text))
}

fn telegram_update_and_bot_id(payload: &Value) -> Option<(&Value, &str)> {
    let o = payload.as_object()?;
    let bot_id = o.get("botId").and_then(Value::as_str).filter(|s| !s.is_empty())?;
    let update = o.get("update").filter(|u| u.is_object()).unwrap_or(payload);
    Some((update, bot_id))
}

pub fn read_telegram_callback_id(payload: &Value) -> Option<String> {
    let o = payload.as_object()?;
    let update = o.get("update").filter(|u| u.is_object()).unwrap_or(payload);
    update.get("callback_query")?.get("id")?.as_str().map(str::to_string)
}

fn read_telegram_callback_message_ref(payload: &Value) -> Option<(String, i64)> {
    let o = payload.as_object()?;
    let update = o.get("update").filter(|u| u.is_object()).unwrap_or(payload);
    let message = update.get("callback_query")?.get("message")?.as_object()?;
    let chat_id = message.get("chat")?.get("id").and_then(num_or_str_id).filter(|s| !s.is_empty())?;
    let message_id = message.get("message_id")?.as_i64()?;
    Some((chat_id, message_id))
}

pub fn build_telegram_commands(bot: &BotConfig) -> Vec<(String, String)> {
    let allowed = |command: &str| -> bool {
        let a = &bot.allowed_commands;
        let v = match command {
            "status" => Some(a.status),
            "new" => Some(a.new),
            "workspace" => Some(a.workspace),
            "model" => Some(a.model),
            "mode" => a.mode,
            "thoughtLevel" => Some(a.thought_level),
            "reply" => Some(a.reply),
            _ => None,
        };
        v != Some(false)
    };
    BOT_MENU_COMMAND_ORDER
        .iter()
        .filter(|c| **c == "help" || **c == "bind" || allowed(c))
        .map(|c| {
            (
                TELEGRAM_COMMAND_NAMES.iter().find(|(k, _)| k == c).map(|(_, v)| v.to_string()).unwrap_or_else(|| c.to_string()),
                TELEGRAM_COMMAND_DESCRIPTIONS.iter().find(|(k, _)| k == c).map(|(_, v)| v.to_string()).unwrap_or_default(),
            )
        })
        .collect()
}

impl TelegramBotProvider {
    pub fn new(client: Arc<dyn HttpClient>, load_credential: CredentialLoader) -> Self {
        Self { client, load_credential }
    }

    fn load_token(&self, bot: &BotConfig) -> Result<Option<String>, ProviderError> {
        match &bot.credential_ref {
            Some(k) => Ok((self.load_credential)(k).map_err(ProviderError::msg)?),
            None => Ok(None),
        }
    }

    fn get_me(&self, bot: &BotConfig) -> Result<Option<Value>, ProviderError> {
        let token = self.load_token(bot)?.filter(|t| !t.trim().is_empty());
        let Some(token) = token else { return Ok(None) };
        let r = fetch_bot_provider_json(&*self.client, "GET", &format!("https://api.telegram.org/bot{token}/getMe"), vec![], None, BOT_PROVIDER_REQUEST_TIMEOUT_MS).map_err(|e| ProviderError::msg(redact_secret(e, &token)))?;
        if !r.ok {
            return Ok(None);
        }
        Ok(Some(r.payload.unwrap_or_else(|| json!({}))))
    }

    fn post_json(&self, token: &str, method: &str, body: Value) -> Result<BotProviderJsonResponse, ProviderError> {
        fetch_bot_provider_json(&*self.client, "POST", &format!("https://api.telegram.org/bot{token}/{method}"), json_headers(), Some(body.to_string()), BOT_PROVIDER_REQUEST_TIMEOUT_MS).map_err(|e| ProviderError::msg(redact_secret(e, token)))
    }
}

impl BotProviderAdapter for TelegramBotProvider {
    fn test(&self, bot: &BotConfig) -> Result<BotProviderTestResult, ProviderError> {
        if bot.credential_ref.is_none() {
            return Ok(BotProviderTestResult { ok: false, message: "Telegram bot token is missing.".into(), name: None });
        }
        let Some(payload) = self.get_me(bot)? else {
            return Ok(BotProviderTestResult { ok: false, message: "Telegram getMe failed.".into(), name: None });
        };
        let result = payload.get("result");
        let name = result
            .and_then(|r| r.get("first_name")).and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .or_else(|| result.and_then(|r| r.get("username")).and_then(Value::as_str))
            .map(str::to_string);
        let ok = payload.get("ok").and_then(Value::as_bool) == Some(true);
        Ok(BotProviderTestResult {
            ok,
            name,
            message: if ok { "Telegram bot is reachable.".into() } else { payload.get("description").and_then(Value::as_str).unwrap_or("Telegram getMe failed.").to_string() },
        })
    }

    fn resolve_name(&self, bot: &BotConfig) -> Result<Option<String>, ProviderError> {
        let Some(payload) = self.get_me(bot)? else { return Ok(None) };
        if payload.get("ok").and_then(Value::as_bool) != Some(true) {
            return Ok(None);
        }
        let result = payload.get("result");
        Ok(result
            .and_then(|r| r.get("first_name")).and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .or_else(|| result.and_then(|r| r.get("username")).and_then(Value::as_str))
            .map(str::to_string))
    }

    fn sync_commands(&self, bot: &BotConfig) -> Result<(), ProviderError> {
        let Some(token) = self.load_token(bot)?.filter(|t| !t.trim().is_empty()) else { return Ok(()) };
        if !bot.enabled {
            // best-effort menu cleanup
            let _ = fetch_bot_provider(&*self.client, "POST", &format!("https://api.telegram.org/bot{token}/deleteMyCommands"), json_headers(), Some("{}".into()), BOT_PROVIDER_REQUEST_TIMEOUT_MS);
            return Ok(());
        }
        // Only the default English menu is synced; Chinese commands stay parser-only so the client
        // menu is not mixed-language.
        let commands: Vec<Value> = build_telegram_commands(bot).into_iter().map(|(command, description)| json!({ "command": command, "description": description })).collect();
        fetch_bot_provider(&*self.client, "POST", &format!("https://api.telegram.org/bot{token}/setMyCommands"), json_headers(), Some(json!({ "commands": commands }).to_string()), BOT_PROVIDER_REQUEST_TIMEOUT_MS).map_err(|e| ProviderError::msg(redact_secret(e, &token)))?;
        Ok(())
    }

    fn send(&self, bot: &BotConfig, message: &BotOutboundMessage) -> Result<Option<BotCardHandle>, ProviderError> {
        let token = self.load_token(bot)?.filter(|t| !t.trim().is_empty()).ok_or_else(|| ProviderError::msg("Telegram bot token is missing"))?;
        let selection: Option<SelectionPrompt> = message.selection.clone().and_then(|v| serde_json::from_value(v).ok());
        let reply_markup = selection.as_ref().map(build_selection_reply_markup);
        let chunks = split_telegram_text(&message.text);
        for (index, text) in chunks.iter().enumerate() {
            // Buttons follow the final chunk: a long plan is split, and the approval prompt sits at the end.
            let attach = index == chunks.len() - 1 && reply_markup.is_some();
            let body = |markdown: bool| {
                let mut o = Map::new();
                o.insert("chat_id".into(), json!(message.provider_user_id));
                o.insert("text".into(), json!(text));
                if markdown {
                    o.insert("parse_mode".into(), json!("Markdown"));
                }
                if attach {
                    o.insert("reply_markup".into(), reply_markup.clone().unwrap());
                }
                Value::Object(o)
            };
            let mut response = self.post_json(&token, "sendMessage", body(true))?;
            // Only a clear format rejection retries as plain text; throttling, bans and unknown
            // results must not blindly resend.
            let description = response.payload.as_ref().and_then(|p| p.get("description")).and_then(Value::as_str);
            if response.status == 400 && (description.is_none() || description.is_some_and(|d| { let d = d.to_lowercase(); d.contains("parse") || d.contains("entities") || d.contains("markdown") })) {
                response = self.post_json(&token, "sendMessage", body(false))?;
            }
            let payload = response.payload.clone().unwrap_or(Value::Null);
            if !response.ok || payload.get("ok").and_then(Value::as_bool) != Some(true) {
                let code = payload.get("error_code").and_then(Value::as_f64).map(|c| c.to_string()).unwrap_or_else(|| response.status.to_string());
                let desc = payload.get("description").and_then(Value::as_str).unwrap_or("unknown delivery result");
                return Err(ProviderError {
                    message: format!("Telegram send failed ({code}): {desc}"),
                    delivery_rejected: payload.get("ok").and_then(Value::as_bool) == Some(false),
                    retry_after: payload.get("parameters").and_then(|p| p.get("retry_after")).and_then(Value::as_f64),
                    delivery_reply_unavailable: false,
                });
            }
        }
        Ok(None)
    }

    fn send_typing(&self, bot: &BotConfig, target: &BotTypingTarget) -> Result<(), ProviderError> {
        let Some(token) = self.load_token(bot)?.filter(|t| !t.trim().is_empty()) else { return Ok(()) };
        fetch_bot_provider(
            &*self.client,
            "POST",
            &format!("https://api.telegram.org/bot{token}/sendChatAction"),
            json_headers(),
            Some(json!({ "chat_id": target.provider_user_id, "action": "typing" }).to_string()),
            BOT_PROVIDER_REQUEST_TIMEOUT_MS,
        )
        .map_err(|e| ProviderError::msg(redact_secret(e, &token)))?;
        Ok(())
    }

    fn acknowledge_callback(&self, bot: &BotConfig, payload: &Value, text: Option<&str>, _message: Option<&BotOutboundMessage>) -> Result<Option<BotProviderAcknowledgeResult>, ProviderError> {
        let token = self.load_token(bot)?.filter(|t| !t.trim().is_empty());
        let callback_query_id = read_telegram_callback_id(payload);
        let (Some(token), Some(callback_query_id)) = (token, callback_query_id) else { return Ok(None) };
        let text = text.map(str::trim).filter(|t| !t.is_empty());
        let mut o = Map::new();
        o.insert("callback_query_id".into(), json!(callback_query_id));
        if let Some(t) = text {
            o.insert("text".into(), json!(truncate_callback_toast(t)));
        }
        self.post_json(&token, "answerCallbackQuery", Value::Object(o))?;
        if let (Some((chat_id, message_id)), Some(_)) = (read_telegram_callback_message_ref(payload), text) {
            // best-effort keyboard cleanup
            let _ = self.post_json(&token, "editMessageReplyMarkup", json!({ "chat_id": chat_id, "message_id": message_id, "reply_markup": { "inline_keyboard": [] } }));
        }
        Ok(None)
    }

    fn download_attachment(&self, bot: &BotConfig, attachment: &BotInboundAttachment, _actor: Option<&BotActor>) -> Result<Option<(BotInboundAttachment, Vec<u8>)>, ProviderError> {
        let token = self.load_token(bot)?.filter(|t| !t.trim().is_empty());
        let (Some(token), Some(file_id)) = (token, attachment.provider_file_id.clone().filter(|s| !s.is_empty())) else { return Ok(None) };
        let file_response = fetch_bot_provider_json(
            &*self.client,
            "POST",
            &format!("https://api.telegram.org/bot{token}/getFile"),
            json_headers(),
            Some(json!({ "file_id": file_id }).to_string()),
            TELEGRAM_ATTACHMENT_DOWNLOAD_TIMEOUT_MS,
        )
        .map_err(|e| ProviderError::msg(redact_secret(e, &token)))?;
        if !file_response.ok {
            return Err(ProviderError::msg(format!("Telegram getFile failed: HTTP {}", file_response.status)));
        }
        let payload = file_response.payload.clone().unwrap_or(Value::Null);
        let file_path = payload.get("result").and_then(|r| r.get("file_path")).and_then(Value::as_str).filter(|s| !s.is_empty());
        if payload.get("ok").and_then(Value::as_bool) != Some(true) || file_path.is_none() {
            return Err(ProviderError::msg(payload.get("description").and_then(Value::as_str).unwrap_or("Telegram getFile did not return file_path.").to_string()));
        }
        let response = self
            .client
            .send_full(full_request("GET", &format!("https://api.telegram.org/file/bot{token}/{}", file_path.unwrap()), vec![], None, TELEGRAM_ATTACHMENT_DOWNLOAD_TIMEOUT_MS))
            .map_err(|e| ProviderError::msg(redact_secret(e, &token)))?;
        if !(200..300).contains(&response.status) {
            return Err(ProviderError::msg(format!("Telegram file download failed: HTTP {}", response.status)));
        }
        let mut out = attachment.clone();
        if let Some(size) = payload.get("result").and_then(|r| r.get("file_size")).and_then(Value::as_f64) {
            out.size_bytes = Some(size);
        }
        Ok(Some((out, response.body)))
    }

    fn parse_callback(&self, payload: &Value) -> Vec<BotInboundMessage> {
        let Some((update, bot_id)) = telegram_update_and_bot_id(payload) else { return vec![] };
        read_telegram_private_message(bot_id, update).or_else(|| read_telegram_callback_message(bot_id, update)).into_iter().collect()
    }
}

// ---------- webhookProvider.ts ----------
pub struct WebhookBotProvider {
    client: Arc<dyn HttpClient>,
    load_credential: CredentialLoader,
}

/// JS drops undefined fields from JSON.stringify; this builder inserts present values only.
fn webhook_body(message: &BotOutboundMessage, bot: &BotConfig) -> Value {
    let mut o = Map::new();
    o.insert("type".into(), json!("zcode.bot.message"));
    o.insert("botId".into(), json!(bot.id));
    o.insert("provider".into(), json!("webhook"));
    o.insert("userId".into(), json!(message.provider_user_id));
    o.insert("text".into(), json!(build_selection_text(message)));
    if let Some(s) = &message.selection {
        o.insert("selection".into(), s.clone());
    }
    if let Some(e) = &message.elicitation {
        o.insert("elicitation".into(), e.clone());
        o.insert("type".into(), json!("zcode.bot.elicitation_request"));
    }
    o.insert("sentAt".into(), json!(now_ms()));
    Value::Object(o)
}

pub fn format_selection_command(selection: &SelectionPrompt, option_id: &str) -> String {
    match selection.action.as_str() {
        "permission.respond" => option_id.to_string(),
        "elicitation.respond" => match &selection.token {
            Some(t) => format!("/elicitation {t} {option_id}"),
            None => format!("/elicitation {option_id}"),
        },
        "model.provider.set" => format!("/model provider {option_id}"),
        "model.set" => format!("/model model {option_id}"),
        other => format!("/{} {option_id}", other.replace(".set", "")),
    }
}

pub fn build_selection_text(message: &BotOutboundMessage) -> String {
    let Some(selection) = message.selection.clone().and_then(|v| serde_json::from_value::<SelectionPrompt>(v).ok()) else {
        return message.text.clone();
    };
    let lines: Vec<String> = selection
        .options
        .iter()
        .enumerate()
        .map(|(i, o)| {
            let description = o.description.as_deref().map(|d| format!(" - {d}")).unwrap_or_default();
            format!("{}. {}{}\n{}", i + 1, o.label, description, format_selection_command(&selection, &o.id))
        })
        .collect();
    format!("{}\n{}", message.text, lines.join("\n"))
}

fn post_webhook_with_retry(client: &dyn HttpClient, url: &str, headers: Vec<(String, String)>, body: String) -> Result<FullHttpResponse, String> {
    let mut last: Option<Result<FullHttpResponse, String>> = None;
    for retry_delay_ms in [0u64, 500, 1_500] {
        if retry_delay_ms > 0 {
            thread::sleep(Duration::from_millis(retry_delay_ms));
        }
        match client.send_full(full_request("POST", url, headers.clone(), Some(body.clone()), BOT_PROVIDER_REQUEST_TIMEOUT_MS)) {
            Ok(r) if (200..300).contains(&r.status) || (400..500).contains(&r.status) => return Ok(r),
            other => last = Some(other),
        }
    }
    last.unwrap()
}

pub fn parse_webhook_attachment(value: &Value, index: usize) -> Option<BotInboundAttachment> {
    let o = value.as_object()?;
    let kind = o.get("kind").and_then(Value::as_str)?;
    if !["image", "audio", "video", "file"].contains(&kind) {
        return None;
    }
    let id = o.get("id").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| format!("webhook-{}", index + 1));
    let filename = o.get("filename").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| format!("{id}.{kind}"));
    let mime_type = o.get("mimeType").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).unwrap_or("application/octet-stream").to_string();
    Some(BotInboundAttachment {
        id,
        kind: kind.into(),
        filename,
        mime_type,
        size_bytes: o.get("sizeBytes").and_then(Value::as_f64),
        provider_file_id: o.get("providerFileId").and_then(Value::as_str).map(str::to_string),
        download_url: o.get("downloadUrl").and_then(Value::as_str).map(str::to_string),
        data_base64: o.get("dataBase64").and_then(Value::as_str).map(str::to_string),
        local_path: o.get("localPath").and_then(Value::as_str).map(str::to_string),
        provider_metadata: None,
    })
}

/// BotStructuredElicitationResponse as a Value, or None.
pub fn parse_webhook_elicitation_response(payload: &Map<String, Value>) -> Option<Value> {
    if payload.get("type").and_then(Value::as_str) != Some("zcode.bot.elicitation_response") {
        return None;
    }
    let request_id = payload.get("requestId").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())?;
    let action = payload.get("action").and_then(Value::as_str)?;
    if !["accept", "decline", "cancel"].contains(&action) {
        return None;
    }
    let mut o = Map::new();
    o.insert("requestId".into(), json!(request_id));
    o.insert("action".into(), json!(action));
    if let Some(c) = payload.get("content").filter(|c| c.is_object()) {
        o.insert("content".into(), c.clone());
    }
    Some(Value::Object(o))
}

impl WebhookBotProvider {
    pub fn new(client: Arc<dyn HttpClient>, load_credential: CredentialLoader) -> Self {
        Self { client, load_credential }
    }

    fn headers(&self, bot: &BotConfig, secret: Option<&str>) -> Vec<(String, String)> {
        let mut h = json_headers();
        if let Some(secret) = secret {
            h.push((bot.webhook_auth_header_name.clone().unwrap_or_else(|| "x-zcode-bot-secret".into()), secret.to_string()));
        }
        h
    }
}

impl BotProviderAdapter for WebhookBotProvider {
    fn test(&self, bot: &BotConfig) -> Result<BotProviderTestResult, ProviderError> {
        if !bot.enabled {
            return Ok(BotProviderTestResult { ok: false, message: "Webhook bot is disabled.".into(), name: None });
        }
        let Some(secret_ref) = &bot.webhook_secret_ref else {
            return Ok(BotProviderTestResult { ok: false, message: "Webhook secret is missing. Configure a secret before exposing the callback endpoint.".into(), name: None });
        };
        if let Some(url) = &bot.webhook_url {
            guard_webhook_url(url)?;
            let secret = (self.load_credential)(secret_ref).map_err(ProviderError::msg)?;
            let mut headers = json_headers();
            headers.push((bot.webhook_auth_header_name.clone().unwrap_or_else(|| "x-zcode-bot-secret".into()), secret.clone().unwrap_or_default()));
            let body = json!({ "type": "zcode.bot.test", "botId": bot.id, "provider": "webhook", "sentAt": now_ms() });
            let r = post_webhook_with_retry(&*self.client, url, headers, body.to_string())
                .map_err(|e| ProviderError::msg(redact_secret(e, secret.as_deref().unwrap_or(""))))?;
            let ok = (200..300).contains(&r.status);
            return Ok(BotProviderTestResult {
                ok,
                name: None,
                message: if ok { "Webhook outbound endpoint is reachable.".into() } else { format!("Webhook outbound endpoint returned HTTP {}.", r.status) },
            });
        }
        Ok(BotProviderTestResult { ok: true, message: "Webhook bot is enabled for inbound callbacks.".into(), name: None })
    }

    fn send(&self, bot: &BotConfig, message: &BotOutboundMessage) -> Result<Option<BotCardHandle>, ProviderError> {
        let Some(url) = &bot.webhook_url else { return Ok(None) };
        guard_webhook_url(url)?;
        let secret = match &bot.webhook_secret_ref {
            Some(r) => (self.load_credential)(r).map_err(ProviderError::msg)?,
            None => None,
        };
        let r = post_webhook_with_retry(&*self.client, url, self.headers(bot, secret.as_deref()), webhook_body(message, bot).to_string())
            .map_err(|e| ProviderError::msg(redact_secret(e, secret.as_deref().unwrap_or(""))))?;
        if !(200..300).contains(&r.status) {
            return Err(ProviderError::msg(format!("Webhook outbound endpoint returned HTTP {}", r.status)));
        }
        Ok(None)
    }

    fn parse_callback(&self, payload: &Value) -> Vec<BotInboundMessage> {
        let Some(o) = payload.as_object() else { return vec![] };
        let bot_id = o.get("botId").and_then(Value::as_str).unwrap_or("");
        let text = o.get("text").and_then(Value::as_str).unwrap_or("").to_string();
        let user_id = o.get("userId").and_then(Value::as_str).unwrap_or("");
        let attachments: Vec<BotInboundAttachment> = o
            .get("attachments")
            .and_then(Value::as_array)
            .map(|a| a.iter().enumerate().filter_map(|(i, v)| parse_webhook_attachment(v, i)).collect())
            .unwrap_or_default();
        let elicitation = parse_webhook_elicitation_response(o);
        if bot_id.is_empty() || (text.is_empty() && attachments.is_empty() && elicitation.is_none()) || user_id.is_empty() {
            return vec![];
        }
        let mut a = actor("webhook", bot_id, user_id.to_string());
        a.display_name = o.get("displayName").and_then(Value::as_str).map(str::to_string);
        a.chat_type = if o.get("chatType").and_then(Value::as_str) == Some("group") { "group".into() } else { "private".into() };
        a.chat_id = o.get("chatId").and_then(Value::as_str).map(str::to_string);
        // Webhook callbacks also carry a message id into the generic idempotency layer.
        a.provider_message_id = o.get("messageId").and_then(Value::as_str).or_else(|| o.get("id").and_then(Value::as_str)).map(str::to_string);
        let mut m = inbound(bot_id, a, text);
        if !attachments.is_empty() {
            m.attachments = Some(attachments);
        }
        m.elicitation_response = elicitation;
        vec![m]
    }
}
