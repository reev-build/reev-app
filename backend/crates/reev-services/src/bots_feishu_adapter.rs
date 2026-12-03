//! feishuProvider.ts network layer (delta 23): tenant token cache, interactive card delivery with
//! reply-anchor degradation, display names, typing reactions, group input reactions, WebSocket
//! event-handler glue, topic resolution/history and the callback payload enrichment.
//!
//! The pure card/payload builders live in `bots_feishu_provider` (delta 22); this module owns every
//! function that talks to the Feishu Open Platform over `HttpClient`. The sync port drops the
//! original's AbortSignal plumbing; request bounding comes from the per-request timeout the host
//! HTTP client enforces (BOT_PROVIDER_REQUEST_TIMEOUT_MS), matching the convention in
//! `bots_providers`. The Lark SDK WebSocket client is host-injected behind `FeishuWsConnector`
//! (validation stays here; the 20s startup timeout, 100ms ready poll and reconnect lifecycle are
//! connector duties, as documented on the trait).

use crate::bots_channel_reply::channel_content_text;
use crate::bots_feishu::{is_feishu_bot_sender, is_group_control_card, read_group_card_text, read_group_mention_text};
use crate::bots_feishu_provider::{
    build_feishu_elicitation_card_payload, build_feishu_interactive_card_payload, build_feishu_streaming_card_payload,
    get_feishu_base_url, get_feishu_domain_provider, parse_json_record, read_feishu_attachment, read_feishu_card_action,
    read_feishu_card_original_text, read_feishu_card_update_open_ids, read_feishu_card_update_token,
    read_feishu_post_locale_content, read_feishu_post_text, read_feishu_text_message, split_feishu_streaming_card_states,
    split_feishu_text,
};
use crate::bots_providers::{
    fetch_bot_provider_json, full_request, BotCardHandle, BotGroupInfo, BotProviderAdapter,
    BotProviderAcknowledgeResult, BotProviderTestResult, BotStreamingReplyCardState, BotTypingTarget, CredentialLoader,
    GroupInputReactionUpdater, GroupMemberDirectory, GroupMemberPage, ProviderError, ResolvedTopic, BOT_PROVIDER_REQUEST_TIMEOUT_MS,
};
use crate::bots_topic::{read_topic_history, BotTopicHistoryRequest, NativeTopicResourceMessage, TopicHistoryPage, TopicHistoryReader, TopicResourceTarget};
use crate::bots_types::{
    BotActor, BotConfig, BotGroupCard, BotInboundAttachment, BotInboundMessage, BotOutboundMessage, BotTopicContext,
    BotTopicMessage, ChannelContentPart, TopicAttachmentRef,
};
use crate::oauth_providers::HttpClient;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const FEISHU_WEBSOCKET_START_TIMEOUT_MS: u64 = 20_000;
pub const FEISHU_WEBSOCKET_READY_POLL_MS: u64 = 100;
pub const FEISHU_CARD_ACTION_TIMEOUT_MS: u64 = 2_000;
pub const FEISHU_CARD_SCOPE_TIMEOUT_MS: u64 = 1_500;
pub const FEISHU_ATTACHMENT_DOWNLOAD_TIMEOUT_MS: u64 = 30_000;
const FEISHU_USER_NAME_CACHE_MS: i64 = 10 * 60_000;
/// Marker prefix so hosts can recognize the original's TopicHistoryPermissionError class.
pub const FEISHU_TOPIC_HISTORY_PERMISSION_PREFIX: &str = "TopicHistoryPermissionError: ";

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// readString: non-empty-after-trim string field.
fn rs<'a>(record: Option<&'a Map<String, Value>>, key: &str) -> Option<&'a str> {
    record.and_then(|r| r.get(key)).and_then(Value::as_str).filter(|s| !s.trim().is_empty())
}

fn rec(value: Option<&Value>) -> Option<&Map<String, Value>> {
    value.and_then(Value::as_object)
}

fn json_string(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "null".to_string())
}

/// JS String#slice(0, n) counts UTF-16 code units.
fn take_u16(s: &str, max_units: usize) -> String {
    let mut out = String::new();
    let mut units = 0usize;
    for ch in s.chars() {
        units += ch.len_utf16();
        if units > max_units {
            break;
        }
        out.push(ch);
    }
    out
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

// ---------- tenant access token ----------

pub struct FeishuTenantToken {
    token: String,
    expires_at: i64,
}

type TokenCache = Mutex<BTreeMap<String, FeishuTenantToken>>;

/// `readTenantAccessToken`: cached (payload `expire` measured from request start), throws on HTTP /
/// business errors, returns None when credentials are missing.
pub fn read_tenant_access_token(
    client: &Arc<dyn HttpClient>,
    load_credential: &CredentialLoader,
    cache: &TokenCache,
    bot: &BotConfig,
) -> Result<Option<String>, ProviderError> {
    let (Some(app_id), Some(credential_ref)) = (bot.feishu_app_id.clone(), bot.credential_ref.clone()) else {
        return Ok(None);
    };
    let app_secret = load_credential(&credential_ref).map_err(ProviderError::msg)?;
    let Some(app_secret) = app_secret.filter(|s| !s.trim().is_empty()) else {
        return Ok(None);
    };
    let cache_key = format!("{}:{}:{}", get_feishu_domain_provider(&bot.provider), app_id, credential_ref);
    {
        let guard = crate::lock_recover(&cache);
        if let Some(cached) = guard.get(&cache_key) {
            if cached.expires_at > now_ms() + 60_000 {
                return Ok(Some(cached.token.clone()));
            }
        }
    }
    let requested_at = now_ms();
    let response = fetch_bot_provider_json(
        &**client,
        "POST",
        &format!("{}/open-apis/auth/v3/tenant_access_token/internal", get_feishu_base_url(bot)),
        vec![("content-type".to_string(), "application/json".to_string())],
        Some(json!({ "app_id": app_id, "app_secret": app_secret }).to_string()),
        BOT_PROVIDER_REQUEST_TIMEOUT_MS,
    )
    .map_err(ProviderError::msg)?;
    if !response.ok {
        return Err(ProviderError::msg(format!("Feishu tenant_access_token failed: HTTP {}", response.status)));
    }
    let payload = response.payload.clone().unwrap_or(Value::Null);
    let code = payload.get("code").and_then(Value::as_i64);
    let token = rs(rec(Some(&payload)), "tenant_access_token").map(str::to_string);
    if code != Some(0) || token.is_none() {
        return Err(ProviderError::msg(
            rs(rec(Some(&payload)), "msg").unwrap_or("Feishu tenant_access_token failed.").to_string(),
        ));
    }
    let token = token.unwrap();
    let expire = payload.get("expire").and_then(Value::as_f64).filter(|e| e.is_finite() && *e > 0.0);
    let mut guard = crate::lock_recover(&cache);
    match expire {
        // Feishu may hand back an older token; caching a fixed 90 minutes would overshoot its real
        // remaining lifetime. Measure from the request start so network time is not credited.
        Some(seconds) => {
            guard.insert(cache_key, FeishuTenantToken { token: token.clone(), expires_at: requested_at + (seconds * 1000.0) as i64 });
        }
        None => {
            guard.remove(&cache_key);
        }
    }
    Ok(Some(token))
}

// ---------- interactive card delivery ----------

/// `resolveFeishuReceiveIdType`.
pub fn resolve_feishu_receive_id_type(receive_id: &str) -> &'static str {
    if receive_id.starts_with("oc_") {
        "chat_id"
    } else {
        "open_id"
    }
}

/// `createFeishuMessageError`: keeps the business code / msg / log_id a bare HTTP status would lose.
pub fn create_feishu_message_error(
    operation: &str,
    status: u16,
    payload: Option<&Value>,
    response_log_id: Option<&str>,
    receive_id_type: Option<&str>,
) -> ProviderError {
    let code = payload.and_then(|p| p.get("code")).and_then(Value::as_i64);
    let msg = payload.and_then(|p| rs(rec(Some(p)), "msg"));
    let log_id = payload
        .and_then(|p| p.get("error"))
        .and_then(|e| rs(rec(Some(e)), "log_id"))
        .map(str::to_string)
        .or_else(|| response_log_id.map(str::to_string));
    let mut details: Vec<String> = Vec::new();
    if let Some(code) = code {
        details.push(format!("code={code}"));
    }
    if let Some(msg) = msg {
        details.push(format!("msg={msg}"));
    }
    if let Some(log_id) = log_id {
        details.push(format!("log_id={log_id}"));
    }
    if let Some(receive_id_type) = receive_id_type {
        details.push(format!("receive_id_type={receive_id_type}"));
    }
    let message = if details.is_empty() {
        format!("Feishu {operation} failed: HTTP {status}")
    } else {
        format!("Feishu {operation} failed: HTTP {status}, {}", details.join(", "))
    };
    // A server error without a business receipt, and "still sending", cannot prove this send did
    // not happen.
    let delivery_rejected = code != Some(230049)
        && ((code.is_some() && code != Some(0)) || ((400..500).contains(&status) && status != 408));
    ProviderError {
        message,
        delivery_rejected,
        retry_after: if status == 429 || code == Some(230020) || code == Some(99991400) { Some(1000.0) } else { None },
        delivery_reply_unavailable: code == Some(230011),
    }
}

#[derive(Debug)]
pub struct FeishuCardDelivery {
    pub reply_to_message_id: Option<String>,
    pub uuid: Option<String>,
    pub reply_in_thread: bool,
}

/// `resolveFeishuReplyTarget`: topic replies must anchor on a message; a thread without one is rejected.
pub fn resolve_feishu_reply_target(message: &BotOutboundMessage) -> Result<FeishuCardDelivery, ProviderError> {
    let reply_to_message_id = message
        .reply_to_message_id
        .clone()
        .or_else(|| message.thread_id.as_ref().and_then(|_| message.root_message_id.clone()));
    if message.thread_id.is_some() && reply_to_message_id.is_none() {
        return Err(ProviderError::rejected("Topic reply target is unavailable", false));
    }
    Ok(FeishuCardDelivery { reply_to_message_id, uuid: None, reply_in_thread: message.thread_id.is_some() })
}

/// `sendFeishuInteractiveCard`.
fn send_feishu_interactive_card(
    client: &Arc<dyn HttpClient>,
    bot: &BotConfig,
    token: &str,
    receive_id: &str,
    card: &Value,
    delivery: Option<&FeishuCardDelivery>,
) -> Result<Option<String>, ProviderError> {
    let base = get_feishu_base_url(bot);
    let url = match delivery.and_then(|d| d.reply_to_message_id.as_ref()) {
        Some(reply_to) => format!("{base}/open-apis/im/v1/messages/{reply_to}/reply"),
        None => format!("{base}/open-apis/im/v1/messages?receive_id_type={}", resolve_feishu_receive_id_type(receive_id)),
    };
    let mut body = Map::new();
    if delivery.and_then(|d| d.reply_to_message_id.as_ref()).is_none() {
        body.insert("receive_id".to_string(), Value::String(receive_id.to_string()));
    }
    if let Some(uuid) = delivery.and_then(|d| d.uuid.as_ref()) {
        body.insert("uuid".to_string(), Value::String(uuid.clone()));
    }
    if delivery.map(|d| d.reply_in_thread) == Some(true) {
        body.insert("reply_in_thread".to_string(), Value::Bool(true));
    }
    body.insert("msg_type".to_string(), Value::String("interactive".to_string()));
    body.insert("content".to_string(), Value::String(json_string(card)));
    let response = fetch_bot_provider_json(
        &**client,
        "POST",
        &url,
        vec![
            ("authorization".to_string(), format!("Bearer {token}")),
            ("content-type".to_string(), "application/json".to_string()),
        ],
        Some(Value::Object(body).to_string()),
        BOT_PROVIDER_REQUEST_TIMEOUT_MS,
    )
    .map_err(ProviderError::msg)?;
    let payload = response.payload.clone().unwrap_or(Value::Null);
    let code = payload.get("code").and_then(Value::as_i64);
    // An HTTP success can still carry a business rejection; keep the code and request id.
    if !response.ok || code != Some(0) {
        return Err(create_feishu_message_error(
            "send interactive message",
            response.status,
            response.payload.as_ref(),
            response.response_log_id.as_deref(),
            Some(resolve_feishu_receive_id_type(receive_id)),
        ));
    }
    let message_id = payload
        .get("data")
        .and_then(|d| rs(rec(Some(d)), "message_id"))
        .map(str::to_string);
    let tracked = delivery.map(|d| d.uuid.is_some() || d.reply_to_message_id.is_some()) == Some(true);
    if tracked && message_id.is_none() {
        return Err(ProviderError::msg("Feishu delivery outcome is unknown: no message_id"));
    }
    Ok(message_id)
}

/// `updateFeishuInteractiveMessage`.
fn update_feishu_interactive_message(
    client: &Arc<dyn HttpClient>,
    bot: &BotConfig,
    token: &str,
    handle: &BotCardHandle,
    card: &Value,
) -> Result<(), ProviderError> {
    let response = fetch_bot_provider_json(
        &**client,
        "PATCH",
        &format!("{}/open-apis/im/v1/messages/{}", get_feishu_base_url(bot), handle.provider_message_id),
        vec![
            ("authorization".to_string(), format!("Bearer {token}")),
            ("content-type".to_string(), "application/json".to_string()),
        ],
        Some(json!({ "msg_type": "interactive", "content": json_string(card) }).to_string()),
        BOT_PROVIDER_REQUEST_TIMEOUT_MS,
    )
    .map_err(ProviderError::msg)?;
    let code = response.payload.as_ref().and_then(|p| p.get("code")).and_then(Value::as_i64);
    if !response.ok || code != Some(0) {
        return Err(create_feishu_message_error("update streaming card", response.status, response.payload.as_ref(), response.response_log_id.as_deref(), None));
    }
    Ok(())
}

/// `deleteFeishuInteractiveMessage`.
fn delete_feishu_interactive_message(
    client: &Arc<dyn HttpClient>,
    bot: &BotConfig,
    token: &str,
    handle: &BotCardHandle,
) -> Result<(), ProviderError> {
    let response = fetch_bot_provider_json(
        &**client,
        "DELETE",
        &format!("{}/open-apis/im/v1/messages/{}", get_feishu_base_url(bot), handle.provider_message_id),
        vec![("authorization".to_string(), format!("Bearer {token}"))],
        None,
        BOT_PROVIDER_REQUEST_TIMEOUT_MS,
    )
    .map_err(ProviderError::msg)?;
    if !response.ok {
        return Err(ProviderError::msg(format!("Feishu recall interaction card failed: HTTP {}", response.status)));
    }
    let payload = response.payload.clone().unwrap_or(Value::Null);
    if payload.get("code").and_then(Value::as_i64) != Some(0) {
        return Err(ProviderError::msg(
            rs(rec(Some(&payload)), "msg").unwrap_or("Feishu recall interaction card failed.").to_string(),
        ));
    }
    Ok(())
}

// ---------- display names ----------

struct FeishuCachedName {
    name: Option<String>,
    expires_at: i64,
}

type UserNameCache = Mutex<BTreeMap<String, FeishuCachedName>>;

/// `resolveFeishuAppDisplayName`: app_name, then the primary-language i18n entry, then any i18n name.
pub fn resolve_feishu_app_display_name(payload: &Value) -> Option<String> {
    let app = rec(payload.get("data")).and_then(|d| rec(d.get("app")));
    if let Some(name) = rs(app, "app_name") {
        return Some(name.trim().to_string());
    }
    let i18n = app.and_then(|a| a.get("i18n")).and_then(Value::as_array);
    let primary_language = rs(app, "primary_language").map(|s| s.trim().to_string());
    if let (Some(items), Some(primary)) = (i18n, primary_language.as_ref()) {
        if let Some(name) = items
            .iter()
            .find(|item| rs(rec(Some(item)), "i18n_key") == Some(primary.as_str()))
            .and_then(|item| rs(rec(Some(item)), "name"))
        {
            return Some(name.trim().to_string());
        }
    }
    i18n.and_then(|items| items.iter().find_map(|item| rs(rec(Some(item)), "name").map(|n| n.trim().to_string())))
}

fn fetch_feishu_app_display_name(
    client: &Arc<dyn HttpClient>,
    bot: &BotConfig,
    token: &str,
    app_id: &str,
) -> Result<Option<String>, ProviderError> {
    let response = fetch_bot_provider_json(
        &**client,
        "GET",
        &format!("{}/open-apis/application/v6/applications/{app_id}?lang=zh_cn", get_feishu_base_url(bot)),
        vec![("authorization".to_string(), format!("Bearer {token}"))],
        None,
        BOT_PROVIDER_REQUEST_TIMEOUT_MS,
    )
    .map_err(ProviderError::msg)?;
    if !response.ok {
        return Err(ProviderError::msg(format!("Feishu get application info failed app={app_id}: HTTP {}", response.status)));
    }
    let payload = response.payload.clone().unwrap_or(Value::Null);
    if payload.get("code").and_then(Value::as_i64) != Some(0) {
        return Err(ProviderError::msg(
            rs(rec(Some(&payload)), "msg").map(str::to_string).unwrap_or_else(|| format!("Feishu get application info failed app={app_id}.")),
        ));
    }
    Ok(resolve_feishu_app_display_name(&payload))
}

/// `readFeishuAppDisplayName`: appId path first, then the "me" fallback; the appId error wins when
/// both fail.
fn read_feishu_app_display_name(
    client: &Arc<dyn HttpClient>,
    load_credential: &CredentialLoader,
    cache: &TokenCache,
    bot: &BotConfig,
) -> Result<Option<String>, ProviderError> {
    let Some(app_id) = bot.feishu_app_id.clone() else {
        return Ok(None);
    };
    let Some(token) = read_tenant_access_token(client, load_credential, cache, bot)? else {
        return Ok(None);
    };
    let mut app_id_error: Option<ProviderError> = None;
    match fetch_feishu_app_display_name(client, bot, &token, &app_id) {
        Ok(Some(name)) if !name.trim().is_empty() => return Ok(Some(name)),
        Ok(_) => {}
        Err(error) => app_id_error = Some(error),
    }
    match fetch_feishu_app_display_name(client, bot, &token, "me") {
        Ok(name) => Ok(name),
        Err(error) => Err(app_id_error.unwrap_or(error)),
    }
}

/// `resolveFeishuUserIdType`.
pub fn resolve_feishu_user_id_type(user_id: &str) -> &'static str {
    if user_id.starts_with("ou_") {
        "open_id"
    } else if user_id.starts_with("on_") {
        "union_id"
    } else {
        "user_id"
    }
}

/// `resolveFeishuUserDisplayName`.
pub fn resolve_feishu_user_display_name(payload: &Value) -> Option<String> {
    let user = rec(payload.get("data")).and_then(|d| rec(d.get("user")));
    rs(user, "name").or_else(|| rs(user, "en_name")).or_else(|| rs(user, "nickname")).map(|n| n.trim().to_string())
}

/// `readFeishuUserDisplayName`: 10-minute cache; message events only carry sender_id stably.
fn read_feishu_user_display_name(
    client: &Arc<dyn HttpClient>,
    load_credential: &CredentialLoader,
    token_cache: &TokenCache,
    name_cache: &UserNameCache,
    bot: &BotConfig,
    user_id: &str,
) -> Result<Option<String>, ProviderError> {
    let trimmed = user_id.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let cache_key = format!(
        "{}:{}:{}:{}",
        get_feishu_domain_provider(&bot.provider),
        bot.feishu_app_id.clone().unwrap_or_default(),
        bot.credential_ref.clone().unwrap_or_default(),
        trimmed
    );
    {
        let guard = crate::lock_recover(&name_cache);
        if let Some(cached) = guard.get(&cache_key) {
            if cached.expires_at > now_ms() {
                return Ok(cached.name.clone());
            }
        }
    }
    let Some(token) = read_tenant_access_token(client, load_credential, token_cache, bot)? else {
        return Ok(None);
    };
    let response = fetch_bot_provider_json(
        &**client,
        "GET",
        &format!(
            "{}/open-apis/contact/v3/users/{trimmed}?user_id_type={}",
            get_feishu_base_url(bot),
            resolve_feishu_user_id_type(trimmed)
        ),
        vec![("authorization".to_string(), format!("Bearer {token}"))],
        None,
        BOT_PROVIDER_REQUEST_TIMEOUT_MS,
    )
    .map_err(ProviderError::msg)?;
    if !response.ok {
        return Err(ProviderError::msg(format!("Feishu get user info failed user={trimmed}: HTTP {}", response.status)));
    }
    let payload = response.payload.clone().unwrap_or(Value::Null);
    if payload.get("code").and_then(Value::as_i64) != Some(0) {
        return Err(ProviderError::msg(
            rs(rec(Some(&payload)), "msg").map(str::to_string).unwrap_or_else(|| format!("Feishu get user info failed user={trimmed}.")),
        ));
    }
    let name = resolve_feishu_user_display_name(&payload);
    crate::lock_recover(&name_cache).insert(cache_key, FeishuCachedName { name: name.clone(), expires_at: now_ms() + FEISHU_USER_NAME_CACHE_MS });
    Ok(name)
}

// ---------- typing reactions ----------

type TypingReactionIds = Mutex<BTreeMap<String, String>>;

fn typing_reaction_key(bot: &BotConfig, message_id: &str) -> String {
    format!("{}:{}", bot.id, message_id)
}

/// `addFeishuTypingReaction`: records the reaction id; reactions do not expire on their own.
fn add_feishu_typing_reaction(
    client: &Arc<dyn HttpClient>,
    load_credential: &CredentialLoader,
    token_cache: &TokenCache,
    reaction_ids: &TypingReactionIds,
    bot: &BotConfig,
    message_id: &str,
) -> Result<(), ProviderError> {
    let Some(token) = read_tenant_access_token(client, load_credential, token_cache, bot)? else {
        return Ok(());
    };
    let key = typing_reaction_key(bot, message_id);
    if crate::lock_recover(&reaction_ids).contains_key(&key) {
        return Ok(());
    }
    let response = fetch_bot_provider_json(
        &**client,
        "POST",
        &format!("{}/open-apis/im/v1/messages/{message_id}/reactions", get_feishu_base_url(bot)),
        vec![
            ("authorization".to_string(), format!("Bearer {token}")),
            ("content-type".to_string(), "application/json".to_string()),
        ],
        Some(json!({ "reaction_type": { "emoji_type": "Typing" } }).to_string()),
        BOT_PROVIDER_REQUEST_TIMEOUT_MS,
    )
    .map_err(ProviderError::msg)?;
    if !response.ok {
        return Err(ProviderError::msg(format!("Feishu add typing reaction failed: HTTP {}", response.status)));
    }
    let payload = response.payload.clone().unwrap_or(Value::Null);
    if payload.get("code").and_then(Value::as_i64) != Some(0) {
        return Err(ProviderError::msg(rs(rec(Some(&payload)), "msg").unwrap_or("Feishu add typing reaction failed.").to_string()));
    }
    if let Some(reaction_id) = payload.get("data").and_then(|d| rs(rec(Some(d)), "reaction_id")) {
        crate::lock_recover(&reaction_ids).insert(key, reaction_id.to_string());
    }
    Ok(())
}

/// `deleteFeishuTypingReaction`.
fn delete_feishu_typing_reaction(
    client: &Arc<dyn HttpClient>,
    load_credential: &CredentialLoader,
    token_cache: &TokenCache,
    reaction_ids: &TypingReactionIds,
    bot: &BotConfig,
    message_id: &str,
) -> Result<(), ProviderError> {
    let key = typing_reaction_key(bot, message_id);
    let reaction_id = crate::lock_recover(&reaction_ids).get(&key).cloned();
    let Some(reaction_id) = reaction_id else {
        return Ok(());
    };
    let Some(token) = read_tenant_access_token(client, load_credential, token_cache, bot)? else {
        return Ok(());
    };
    let response = fetch_bot_provider_json(
        &**client,
        "DELETE",
        &format!("{}/open-apis/im/v1/messages/{message_id}/reactions/{reaction_id}", get_feishu_base_url(bot)),
        vec![("authorization".to_string(), format!("Bearer {token}"))],
        None,
        BOT_PROVIDER_REQUEST_TIMEOUT_MS,
    )
    .map_err(ProviderError::msg)?;
    if !response.ok {
        return Err(ProviderError::msg(format!("Feishu delete typing reaction failed: HTTP {}", response.status)));
    }
    let payload = response.payload.clone().unwrap_or(Value::Null);
    if payload.get("code").and_then(Value::as_i64) != Some(0) {
        return Err(ProviderError::msg(rs(rec(Some(&payload)), "msg").unwrap_or("Feishu delete typing reaction failed.").to_string()));
    }
    crate::lock_recover(&reaction_ids).remove(&key);
    Ok(())
}

// ---------- group input reaction sync ----------

fn feishu_reaction_emoji(state: &str) -> Option<&'static str> {
    match state {
        "waiting" => Some("OneSecond"),
        "working" => Some("OnIt"),
        "done" => Some("CheckMark"),
        "failed" => Some("CrossMark"),
        "cancelled" => None,
        _ => None,
    }
}

/// The updater `apply` body from createFeishuBotProvider: reconcile the app-owned reactions on a
/// message with the desired state, never touching member or other-bot reactions.
fn update_feishu_group_input_reaction(
    client: &Arc<dyn HttpClient>,
    load_credential: &CredentialLoader,
    token_cache: &TokenCache,
    reaction_bots: &Arc<Mutex<BTreeMap<String, BotConfig>>>,
    key: &str,
    state: &str,
) -> Result<(), String> {
    let parsed = serde_json::from_str::<Vec<String>>(key).map_err(|e| e.to_string())?;
    let [bot_key, message_id] = parsed.as_slice() else {
        return Err("Invalid reaction key".to_string());
    };
    let bot = reaction_bots
        .lock()
        .unwrap()
        .get(bot_key)
        .cloned()
        .ok_or_else(|| "Feishu reaction bot unavailable".to_string())?;
    let token = read_tenant_access_token(client, load_credential, token_cache, &bot)
        .map_err(|e| e.message)?
        .ok_or_else(|| "Feishu reaction credentials unavailable".to_string())?;
    let url = format!("{}/open-apis/im/v1/messages/{message_id}/reactions", get_feishu_base_url(&bot));
    let headers = || {
        vec![
            ("authorization".to_string(), format!("Bearer {token}")),
            ("content-type".to_string(), "application/json".to_string()),
        ]
    };
    let emoji = feishu_reaction_emoji(state);
    let owned_types = ["OK", "OneSecond", "OnIt", "CheckMark", "CrossMark"];
    let mut obsolete: Vec<String> = Vec::new();
    let mut found = false;
    let mut cursor = String::new();
    let mut cursors: HashSet<String> = HashSet::new();
    loop {
        if !cursors.insert(cursor.clone()) {
            return Err("Feishu reaction pagination repeated".to_string());
        }
        let page_url = if cursor.is_empty() {
            format!("{url}?page_size=50")
        } else {
            format!("{url}?page_size=50&page_token={cursor}")
        };
        let response = fetch_bot_provider_json(&**client, "GET", &page_url, headers(), None, BOT_PROVIDER_REQUEST_TIMEOUT_MS)?;
        let payload = response.payload.clone().unwrap_or(Value::Null);
        if !response.ok || payload.get("code").and_then(Value::as_i64) != Some(0) {
            return Err(rs(rec(Some(&payload)), "msg").unwrap_or("Feishu list reactions failed").to_string());
        }
        let data = payload.get("data").cloned().unwrap_or(Value::Null);
        for item in data.get("items").and_then(Value::as_array).cloned().unwrap_or_default() {
            let operator = rec(item.get("operator"));
            let emoji_type = rs(rec(item.get("reaction_type")), "emoji_type").unwrap_or("");
            // Re-verify app ownership from the platform after restarts; never remove reactions that
            // belong to group members or other bots.
            if rs(operator, "operator_type") != Some("app")
                || rs(operator, "operator_id") != bot.feishu_app_id.as_deref()
                || !owned_types.contains(&emoji_type)
            {
                continue;
            }
            let reaction_id = rs(rec(Some(&item)), "reaction_id").unwrap_or("").to_string();
            if Some(emoji_type) == emoji && !found {
                found = true;
            } else {
                obsolete.push(reaction_id);
            }
        }
        let has_more = data.get("has_more").and_then(Value::as_bool) == Some(true);
        cursor = if has_more { rs(rec(Some(&data)), "page_token").unwrap_or("").to_string() } else { String::new() };
        if has_more && cursor.is_empty() {
            return Err("Feishu reaction cursor missing".to_string());
        }
        if cursor.is_empty() {
            break;
        }
    }
    for id in obsolete {
        let response = fetch_bot_provider_json(
            &**client,
            "DELETE",
            &format!("{url}/{id}"),
            headers(),
            None,
            BOT_PROVIDER_REQUEST_TIMEOUT_MS,
        )?;
        let payload = response.payload.clone().unwrap_or(Value::Null);
        if !response.ok || payload.get("code").and_then(Value::as_i64) != Some(0) {
            return Err(rs(rec(Some(&payload)), "msg").unwrap_or("Feishu delete status reaction failed").to_string());
        }
    }
    if let Some(emoji) = emoji {
        if !found {
            let response = fetch_bot_provider_json(
                &**client,
                "POST",
                &url,
                headers(),
                Some(json!({ "reaction_type": { "emoji_type": emoji } }).to_string()),
                BOT_PROVIDER_REQUEST_TIMEOUT_MS,
            )?;
            let payload = response.payload.clone().unwrap_or(Value::Null);
            if !response.ok || payload.get("code").and_then(Value::as_i64) != Some(0) {
                return Err(rs(rec(Some(&payload)), "msg").unwrap_or("Feishu add status reaction failed").to_string());
            }
        }
    }
    Ok(())
}

// ---------- provider ----------

type DeliveryResultHook = Arc<dyn Fn(&BotConfig, Option<&str>) + Send + Sync>;
type ReactionBots = Arc<Mutex<BTreeMap<String, BotConfig>>>;
type BotOpenIds = Mutex<BTreeMap<String, String>>;

/// `createFeishuBotProvider`: the network adapter behind `BotProviderAdapter` for feishu/lark bots.
pub struct FeishuBotProvider {
    client: Arc<dyn HttpClient>,
    load_credential: CredentialLoader,
    on_delivery_result: Option<DeliveryResultHook>,
    token_cache: Arc<TokenCache>,
    typing_reaction_ids: Arc<TypingReactionIds>,
    user_name_cache: Arc<UserNameCache>,
    reaction_bots: ReactionBots,
    bot_open_ids: Arc<BotOpenIds>,
    reaction_updater: GroupInputReactionUpdater<Box<dyn Fn(&str, &str) -> Result<(), String> + Send + Sync>>,
    directory: GroupMemberDirectory,
}

impl FeishuBotProvider {
    pub fn new(
        client: Arc<dyn HttpClient>,
        load_credential: CredentialLoader,
        on_delivery_result: Option<DeliveryResultHook>,
    ) -> Self {
        let token_cache: Arc<TokenCache> = Arc::new(Mutex::new(BTreeMap::new()));
        let reaction_bots: ReactionBots = Arc::new(Mutex::new(BTreeMap::new()));
        let reaction_updater = {
            let client = client.clone();
            let load_credential = load_credential.clone();
            let token_cache = token_cache.clone();
            let reaction_bots = reaction_bots.clone();
            GroupInputReactionUpdater::new(Box::new(move |key: &str, state: &str| {
                update_feishu_group_input_reaction(&client, &load_credential, &token_cache, &reaction_bots, key, state)
            }) as Box<dyn Fn(&str, &str) -> Result<(), String> + Send + Sync>)
        };
        Self {
            client,
            load_credential,
            on_delivery_result,
            token_cache,
            typing_reaction_ids: Arc::new(Mutex::new(BTreeMap::new())),
            user_name_cache: Arc::new(Mutex::new(BTreeMap::new())),
            reaction_bots,
            bot_open_ids: Arc::new(Mutex::new(BTreeMap::new())),
            reaction_updater,
            directory: GroupMemberDirectory::new(Arc::new(now_ms)),
        }
    }

    pub fn token(&self, bot: &BotConfig) -> Result<Option<String>, ProviderError> {
        read_tenant_access_token(&self.client, &self.load_credential, &self.token_cache, bot)
    }

    /// `getGroupMemberNames` through the shared directory cache.
    fn group_member_names(&self, bot: &BotConfig, chat_id: &str) -> Result<BTreeMap<String, String>, ProviderError> {
        let key = json!([
            get_feishu_domain_provider(&bot.provider),
            bot.id,
            bot.feishu_app_id,
            bot.credential_ref,
            chat_id
        ])
        .to_string();
        let client = self.client.clone();
        let load_credential = self.load_credential.clone();
        let token_cache = self.token_cache.clone();
        let bot = bot.clone();
        let chat_id = chat_id.to_string();
        self.directory
            .read(&key, move |cursor| {
                let token = read_tenant_access_token(&client, &load_credential, &token_cache, &bot)
                    .map_err(|e| e.message)?
                    .ok_or_else(|| "Feishu credentials are unavailable".to_string())?;
                let mut query = "member_id_type=open_id&page_size=100".to_string();
                if let Some(cursor) = cursor {
                    query.push_str(&format!("&page_token={cursor}"));
                }
                let response = fetch_bot_provider_json(
                    &*client,
                    "GET",
                    &format!("{}/open-apis/im/v1/chats/{chat_id}/members?{query}", get_feishu_base_url(&bot)),
                    vec![("authorization".to_string(), format!("Bearer {token}"))],
                    None,
                    BOT_PROVIDER_REQUEST_TIMEOUT_MS,
                )?;
                let payload = response.payload.clone().unwrap_or(Value::Null);
                let data = payload.get("data").cloned().unwrap_or(Value::Null);
                let page: GroupMemberPage = serde_json::from_value(data).unwrap_or_default();
                if !response.ok || payload.get("code").and_then(Value::as_i64) != Some(0) || page.items.is_none() {
                    return Err(rs(rec(Some(&payload)), "msg").unwrap_or("Cannot read group members").to_string());
                }
                Ok(page)
            })
            .map_err(ProviderError::msg)
    }

    /// `trackDelivery`: report the delivery outcome unless the caller cancelled mid-flight (the
    /// sync port has no AbortSignal; the host skips the hook on aborted writes instead).
    fn track_delivery<T>(&self, bot: &BotConfig, write: impl FnOnce() -> Result<T, ProviderError>) -> Result<T, ProviderError> {
        match write() {
            Ok(result) => {
                if let Some(hook) = &self.on_delivery_result {
                    hook(bot, None);
                }
                Ok(result)
            }
            Err(error) => {
                if let Some(hook) = &self.on_delivery_result {
                    hook(bot, Some(&error.message));
                }
                Err(error)
            }
        }
    }

    fn send_card(
        &self,
        bot: &BotConfig,
        token: &str,
        receive_id: &str,
        card: &Value,
        delivery: Option<&FeishuCardDelivery>,
    ) -> Result<Option<String>, ProviderError> {
        self.track_delivery(bot, || send_feishu_interactive_card(&self.client, bot, token, receive_id, card, delivery))
    }

    fn update_card(&self, bot: &BotConfig, token: &str, handle: &BotCardHandle, card: &Value) -> Result<(), ProviderError> {
        self.track_delivery(bot, || update_feishu_interactive_message(&self.client, bot, token, handle, card))
    }

    /// `sendReplyCard`: on a reply-anchor rejection the target degrades along the original's
    /// getUnavailableReplyFallback chain until the send lands or no fallback remains.
    fn send_reply_card(
        &self,
        bot: &BotConfig,
        token: &str,
        message: &BotOutboundMessage,
        card: &Value,
        uuid: Option<&str>,
    ) -> Result<Option<String>, ProviderError> {
        let mut target = message.clone();
        loop {
            let mut resolved = resolve_feishu_reply_target(&target)?;
            resolved.uuid = uuid.map(str::to_string);
            match self.send_card(bot, token, &message.provider_user_id, card, Some(&resolved)) {
                Ok(id) => return Ok(id),
                Err(error) => {
                    // Persisted deliveries record their own degraded target; only command and
                    // transient cards degrade here.
                    if message.delivery_id.is_some()
                        || !message.provider_user_id.starts_with("oc_")
                        || !error.delivery_rejected
                        || !error.delivery_reply_unavailable
                    {
                        return Err(error);
                    }
                    match unavailable_reply_fallback(&target) {
                        Some(patch) => target.reply_to_message_id = patch,
                        None => return Err(error),
                    }
                }
            }
        }
    }
}

/// `getUnavailableReplyFallback` (groupReply.ts): the next anchor to try after a 230011 rejection.
/// Some(None) clears replyToMessageId; None means no fallback remains.
pub fn unavailable_reply_fallback(target: &BotOutboundMessage) -> Option<Option<String>> {
    let current = target
        .reply_to_message_id
        .clone()
        .or_else(|| target.thread_id.as_ref().and_then(|_| target.root_message_id.clone()))?;
    if target.thread_id.is_none() {
        return Some(None);
    }
    let root = target.root_message_id.clone();
    if root.is_none() || root.as_deref() == Some(current.as_str()) {
        return None;
    }
    root.map(Some)
}

// ---------- WebSocket ----------

fn is_valid_feishu_app_id(app_id: &str) -> bool {
    // /^cli_[0-9a-fA-F]{16}$/
    app_id.len() == 20 && app_id.starts_with("cli_") && app_id[4..].chars().all(|c| c.is_ascii_hexdigit())
}

fn merge_event_payload(bot: &BotConfig, payload: &Value, extra: &[(&str, Value)]) -> Value {
    let mut merged = payload.as_object().cloned().unwrap_or_default();
    merged.insert("botId".to_string(), Value::String(bot.id.clone()));
    merged.insert("zcodeProvider".to_string(), Value::String(bot.provider.clone()));
    for (key, value) in extra {
        merged.insert((*key).to_string(), value.clone());
    }
    Value::Object(merged)
}

/// `createFeishuWebSocketEventHandlers`: payload normalization for the four registered events. The
/// host dispatcher calls these with the raw event and forwards the returned payload to onPayload.
pub struct FeishuWsEventHandlers {
    pub bot: BotConfig,
}

impl FeishuWsEventHandlers {
    pub fn new(bot: &BotConfig) -> Self {
        Self { bot: bot.clone() }
    }

    /// im.message.receive_v1
    pub fn message_receive(&self, payload: &Value) -> Value {
        let base = if payload.is_object() { payload.clone() } else { json!({ "payload": payload }) };
        merge_event_payload(&self.bot, &base, &[])
    }

    /// im.chat.member.bot.deleted_v1
    pub fn bot_deleted(&self, payload: &Value) -> Value {
        let base = if payload.is_object() { payload.clone() } else { json!({}) };
        merge_event_payload(&self.bot, &base, &[("zcodeBotRemoved", Value::Bool(true))])
    }

    /// im.message.reaction.created_v1: registered only to silence the SDK warning; Feishu echoes
    /// our own Typing reactions back on the long connection.
    pub fn reaction_created(&self) {}

    /// The payload handed to onPayload for card.action.trigger, plus the shared deferred flag the
    /// business layer polls through zcodeFeishuCardResponseState.
    pub fn card_action(&self, payload: &Value, deferred: &Arc<AtomicBool>) -> Value {
        let base = if payload.is_object() { payload.clone() } else { json!({ "payload": payload }) };
        let mut merged = merge_event_payload(&self.bot, &base, &[("zcodeFeishuSynchronousCardAction", Value::Bool(true))]);
        if let Value::Object(map) = &mut merged {
            map.insert(
                "zcodeFeishuCardResponseState".to_string(),
                json!({ "deferred": deferred.load(Ordering::SeqCst) }),
            );
        }
        merged
    }
}

/// The synchronous card-action response the transport answers with (card.action.trigger return
/// value).
pub fn feishu_card_action_response(message: Option<&BotOutboundMessage>, deferred: bool) -> Value {
    if deferred {
        return json!({});
    }
    let Some(message) = message else {
        return Value::Null;
    };
    if message.callback_toast_only == Some(true) {
        return json!({ "toast": { "type": "error", "content": message.text } });
    }
    json!({
        "card": {
            "type": "raw",
            "data": if message.elicitation.is_some() {
                build_feishu_elicitation_card_payload(message)
            } else {
                build_feishu_interactive_card_payload(message)
            }
        }
    })
}

/// Runs onPayload with the original's 2-second synchronous-response race: Feishu only reliably
/// applies the card state returned within the window; on timeout the action defers (toast/PATCH
/// path) while the business request still runs once.
pub fn run_feishu_card_action<F>(handlers: &FeishuWsEventHandlers, event_payload: &Value, on_payload: F) -> Value
where
    F: FnOnce(Value) -> Option<BotOutboundMessage> + Send + 'static,
{
    let deferred = Arc::new(AtomicBool::new(false));
    let payload = handlers.card_action(event_payload, &deferred);
    let (tx, rx) = mpsc::channel();
    let deferred_writer = deferred.clone();
    std::thread::spawn(move || {
        let message = on_payload(payload);
        if !deferred_writer.load(Ordering::SeqCst) {
            let _ = tx.send(message);
        }
    });
    match rx.recv_timeout(Duration::from_millis(FEISHU_CARD_ACTION_TIMEOUT_MS)) {
        Ok(message) => feishu_card_action_response(message.as_ref(), false),
        Err(mpsc::RecvTimeoutError::Timeout) => {
            deferred.store(true, Ordering::SeqCst);
            json!({})
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => Value::Null,
    }
}

/// The host side of `startFeishuBotWebSocket`: create the Lark SDK WSClient for these credentials,
/// register the event handlers, start it, and return a close handle. The connector owns the 20s
/// startup timeout, the 100ms readyState poll, abort handling and the reconnect-exhausted
/// lifecycle exactly as the original implements them around `Lark.WSClient.start`.
pub trait FeishuWsConnector {
    fn start(&self, app_id: &str, app_secret: &str, lark_domain: bool, handlers: Arc<FeishuWsEventHandlers>) -> Result<Arc<dyn FeishuWsConnection>, String>;
}

pub trait FeishuWsConnection: Send + Sync {
    fn close(&self);
}

/// `startFeishuBotWebSocket`: credential validation stays here so an invalid bot fails before the
/// SDK is ever loaded.
pub fn start_feishu_bot_websocket(
    provider: &FeishuBotProvider,
    bot: &BotConfig,
    connector: &dyn FeishuWsConnector,
) -> Result<Arc<dyn FeishuWsConnection>, ProviderError> {
    let app_id = bot.feishu_app_id.clone().filter(|id| is_valid_feishu_app_id(id));
    let Some(app_id) = app_id else {
        return Err(ProviderError::msg("Invalid Feishu App ID."));
    };
    let Some(app_secret) = read_feishu_app_secret(provider, bot)? else {
        return Err(ProviderError::msg("Feishu App ID and App Secret are required."));
    };
    let lark_domain = get_feishu_domain_provider(&bot.provider) == "lark";
    connector
        .start(&app_id, &app_secret, lark_domain, Arc::new(FeishuWsEventHandlers::new(bot)))
        .map_err(ProviderError::msg)
}

/// `readFeishuAppSecret`.
pub fn read_feishu_app_secret(provider: &FeishuBotProvider, bot: &BotConfig) -> Result<Option<String>, ProviderError> {
    if bot.feishu_app_id.is_none() || bot.credential_ref.is_none() {
        return Ok(None);
    }
    (provider.load_credential)(bot.credential_ref.as_deref().unwrap_or_default()).map_err(ProviderError::msg)
}

// ---------- topics ----------

/// Fetches one message and verifies it lives in the expected chat.
fn read_scoped_message(
    client: &Arc<dyn HttpClient>,
    bot: &BotConfig,
    token: &str,
    message_id: &str,
    chat_id: &str,
) -> Result<Map<String, Value>, ProviderError> {
    let response = fetch_bot_provider_json(
        &**client,
        "GET",
        &format!("{}/open-apis/im/v1/messages/{message_id}", get_feishu_base_url(bot)),
        vec![("authorization".to_string(), format!("Bearer {token}"))],
        None,
        BOT_PROVIDER_REQUEST_TIMEOUT_MS,
    )
    .map_err(ProviderError::msg)?;
    let payload = response.payload.clone().unwrap_or(Value::Null);
    let item = payload
        .get("data")
        .and_then(|d| d.get("items"))
        .and_then(Value::as_array)
        .and_then(|items| items.iter().find(|entry| rs(rec(Some(entry)), "message_id") == Some(message_id)))
        .and_then(|entry| entry.as_object().cloned());
    if !response.ok || payload.get("code").and_then(Value::as_i64) != Some(0) || item.is_none() {
        return Err(ProviderError::msg("Topic message scope could not be verified"));
    }
    let item = item.unwrap();
    if rs(Some(&item), "chat_id") != Some(chat_id) {
        return Err(ProviderError::msg("Topic message scope could not be verified"));
    }
    Ok(item)
}

/// `resolveTopic`.
impl FeishuBotProvider {
fn resolve_feishu_topic(&self, bot: &BotConfig, actor: &BotActor) -> Result<Option<ResolvedTopic>, ProviderError> {
    let token = self.token(bot)?;
    let (Some(token), Some(chat_id), Some(message_id)) = (token, actor.chat_id.clone(), actor.provider_message_id.clone()) else {
        return Err(ProviderError::msg("Topic identity unavailable"));
    };
    let message = read_scoped_message(&self.client, bot, &token, &message_id, &chat_id)?;
    let thread_id = rs(Some(&message), "thread_id").map(str::to_string);
    let Some(thread_id) = thread_id else {
        return Err(ProviderError::msg("Topic scope mismatch"));
    };
    if let Some(actor_thread) = actor.thread_id.as_deref() {
        if actor_thread != thread_id {
            return Err(ProviderError::msg("Topic scope mismatch"));
        }
    }
    let root_message_id = rs(Some(&message), "root_id").map(str::to_string).unwrap_or_else(|| message_id.clone());
    let root = if root_message_id == message_id { message.clone() } else { read_scoped_message(&self.client, bot, &token, &root_message_id, &chat_id)? };
    if rs(Some(&root), "thread_id") != Some(thread_id.as_str()) {
        return Err(ProviderError::msg("Topic root scope mismatch"));
    }
    let content = rec(root.get("body")).and_then(|body| body.get("content")).and_then(parse_json_record);
    let title = content
        .as_ref()
        .and_then(|c| rs(Some(c), "text").map(str::to_string))
        .filter(|t| !t.is_empty())
        .or_else(|| content.as_ref().map(|c| read_feishu_post_text(c, None, None)).filter(|t| !t.is_empty()))
        .unwrap_or_else(|| thread_id.clone());
    let collapsed = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let topic_title = take_u16(&collapsed, 80);
    let position = root.get("thread_message_position").and_then(|p| {
        if let Some(n) = p.as_i64() {
            Some(n.to_string())
        } else {
            p.as_str().map(str::to_string)
        }
    });
    let topic_url = position.filter(|p| p.chars().all(|c| c.is_ascii_digit()) && !p.is_empty()).map(|position| {
        let host = if bot.provider == "lark" { "applink.larksuite.com" } else { "applink.feishu.cn" };
        format!(
            "https://{host}/client/thread/open?openthreadid={thread_id}&openchatid={chat_id}&open_thread_id={thread_id}&open_chat_id={chat_id}&thread_position={position}"
        )
    });
    Ok(Some(ResolvedTopic { thread_id, root_message_id, topic_title, topic_url }))
}
}

/// `readTopicResourceMessage`.
fn read_feishu_topic_resource_message(
    provider: &FeishuBotProvider,
    bot: &BotConfig,
    target: &TopicResourceTarget,
) -> Result<Option<NativeTopicResourceMessage>, ProviderError> {
    let token = provider.token(bot)?.ok_or_else(|| ProviderError::msg("Feishu credentials unavailable"))?;
    let response = fetch_bot_provider_json(
        &*provider.client,
        "GET",
        &format!("{}/open-apis/im/v1/messages/{}", get_feishu_base_url(bot), target.message_id),
        vec![("authorization".to_string(), format!("Bearer {token}"))],
        None,
        BOT_PROVIDER_REQUEST_TIMEOUT_MS,
    )
    .map_err(ProviderError::msg)?;
    let payload = response.payload.clone().unwrap_or(Value::Null);
    let native = payload
        .get("data")
        .and_then(|d| d.get("items"))
        .and_then(Value::as_array)
        .and_then(|items| items.iter().find(|item| rs(rec(Some(item)), "message_id") == Some(target.message_id.as_str())))
        .cloned();
    let valid = native.as_ref().map(|n| {
        let n = rec(Some(n));
        n.and_then(|m| m.get("deleted")).and_then(Value::as_bool) != Some(true)
            && rs(n, "chat_id") == Some(target.chat_id.as_str())
            && rs(n, "thread_id") == Some(target.thread_id.as_str())
    }) == Some(true);
    if !response.ok || payload.get("code").and_then(Value::as_i64) != Some(0) || !valid {
        return Err(ProviderError::msg("Archived resource must be readable in the same topic"));
    }
    let native = native.unwrap();
    let native = rec(Some(&native)).cloned().unwrap_or_default();
    let content = rec(native.get("body")).and_then(|body| body.get("content")).and_then(parse_json_record);
    let kind = rs(Some(&native), "msg_type").unwrap_or("").to_string();
    let mut attachments: Vec<BotInboundAttachment> = Vec::new();
    let mut add = |attachment: Option<BotInboundAttachment>| -> Result<(), ProviderError> {
        let mut attachment = attachment.ok_or_else(|| ProviderError::msg("Archived resource metadata unavailable"))?;
        attachment
            .provider_metadata
            .get_or_insert_with(BTreeMap::new)
            .insert("resourceMessageId".to_string(), target.message_id.clone());
        attachments.push(attachment);
        Ok(())
    };
    if kind == "file" || kind == "image" {
        add(read_feishu_attachment(&kind, content.as_ref()))?;
    } else if kind == "post" {
        fn visit(value: &Value, content_kind: &mut Vec<Option<BotInboundAttachment>>) {
            if let Some(items) = value.as_array() {
                for item in items {
                    visit(item, content_kind);
                }
                return;
            }
            let Some(record) = value.as_object() else { return };
            if rs(Some(record), "tag") == Some("img") {
                content_kind.push(read_feishu_attachment("image", Some(record)));
            } else {
                for child in record.values() {
                    visit(child, content_kind);
                }
            }
        }
        let mut found: Vec<Option<BotInboundAttachment>> = Vec::new();
        if let Some(content) = &content {
            visit(&Value::Object(content.clone()), &mut found);
        }
        for attachment in found {
            add(attachment)?;
        }
    }
    if attachments.is_empty() {
        return Err(ProviderError::msg("Archived message has no supported resources"));
    }
    Ok(Some(NativeTopicResourceMessage {
        message_id: target.message_id.clone(),
        chat_id: target.chat_id.clone(),
        thread_id: target.thread_id.clone(),
        deleted: None,
        attachments,
    }))
}

// ---------- topic history ----------

fn read_feishu_history_page(
    client: &Arc<dyn HttpClient>,
    bot: &BotConfig,
    token: &str,
    suffix: &str,
) -> Result<Value, String> {
    let response = fetch_bot_provider_json(
        &**client,
        "GET",
        &format!("{}/open-apis/im/v1/messages{suffix}", get_feishu_base_url(bot)),
        vec![("authorization".to_string(), format!("Bearer {token}"))],
        None,
        BOT_PROVIDER_REQUEST_TIMEOUT_MS,
    )?;
    let payload = response.payload.clone().unwrap_or(Value::Null);
    if !response.ok || payload.get("code").and_then(Value::as_i64) != Some(0) {
        let message = rs(rec(Some(&payload)), "msg").unwrap_or("Topic history unavailable").to_string();
        let code = payload.get("code").and_then(Value::as_i64);
        if code == Some(99991672) || message.contains("im:message.group_msg") {
            return Err(format!("{FEISHU_TOPIC_HISTORY_PERMISSION_PREFIX}{message}"));
        }
        return Err(message);
    }
    Ok(payload.get("data").cloned().unwrap_or(Value::Null))
}

fn read_history_attachments(kind: &str, content: Option<&Map<String, Value>>) -> Vec<TopicAttachmentRef> {
    let mut items: Vec<TopicAttachmentRef> = Vec::new();
    let add = |kind: &str, value: Option<&Map<String, Value>>, items: &mut Vec<TopicAttachmentRef>| {
        if let Some(attachment) = read_feishu_attachment(kind, value) {
            items.push(TopicAttachmentRef { name: attachment.filename, kind: kind.to_string() });
        }
    };
    if kind == "image" || kind == "file" {
        add(kind, content, &mut items);
    } else if kind == "post" {
        fn visit(value: &Value, items: &mut Vec<TopicAttachmentRef>) {
            if let Some(array) = value.as_array() {
                for item in array {
                    visit(item, items);
                }
                return;
            }
            let Some(record) = value.as_object() else { return };
            if rs(Some(record), "tag") == Some("img") {
                if let Some(attachment) = read_feishu_attachment("image", Some(record)) {
                    items.push(TopicAttachmentRef { name: attachment.filename, kind: "image".to_string() });
                }
            } else {
                for child in record.values() {
                    visit(child, items);
                }
            }
        }
        if let Some(content) = content {
            visit(&Value::Object(content.clone()), &mut items);
        }
    }
    items
}

/// Synchronous drives for the async topic-history reader: every reader future is ready on first
/// poll because the underlying HTTP calls are blocking.
fn block_on_ready<F: std::future::Future>(future: F) -> F::Output {
    use std::sync::Arc as StdArc;
    use std::task::{Wake, Waker};
    struct Noop;
    impl Wake for Noop {
        fn wake(self: StdArc<Self>) {}
    }
    let waker = Waker::from(StdArc::new(Noop));
    let mut context = std::task::Context::from_waker(&waker);
    let mut future = Box::pin(future);
    loop {
        if let std::task::Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }
    }
}

/// `normalize`: one raw history message into the shared topic message shape. `expand_card` swaps a
/// client-upgrade placeholder for the real card body via ?card_msg_content_type=user_card_content.
fn normalize_feishu_history_message(
    client: &Arc<dyn HttpClient>,
    bot: &BotConfig,
    token: &str,
    raw_messages: &Mutex<BTreeMap<String, Value>>,
    raw: &Value,
    expand_card: bool,
) -> Result<BotTopicMessage, String> {
    let Some(raw_record) = raw.as_object() else {
        return Err("Invalid topic history message".to_string());
    };
    let sender = rec(raw_record.get("sender"));
    let body = rec(raw_record.get("body"));
    let mut content = body.and_then(|b| b.get("content")).and_then(parse_json_record);
    let kind = rs(Some(raw_record), "msg_type").unwrap_or("").to_string();
    let message_id = rs(Some(raw_record), "message_id").unwrap_or("").to_string();
    if expand_card && kind == "interactive" && rs(sender, "sender_type") == Some("app") && content.as_ref().and_then(|c| c.get("body")).and_then(|b| b.as_object()).is_none() {
        // The history API also returns the client-upgrade placeholder; do not classify an
        // operation card as a plain reply from it.
        let data = read_feishu_history_page(client, bot, token, &format!("/{message_id}?card_msg_content_type=user_card_content"))?;
        let native = data
            .get("items")
            .and_then(Value::as_array)
            .and_then(|items| items.iter().find(|item| rs(rec(Some(item)), "message_id") == Some(message_id.as_str())))
            .cloned();
        let native = native.and_then(|n| n.as_object().cloned());
        let Some(native) = native else {
            return Err("History card scope unavailable".to_string());
        };
        if rs(Some(&native), "chat_id") != rs(Some(raw_record), "chat_id") || rs(Some(&native), "thread_id") != rs(Some(raw_record), "thread_id") {
            return Err("History card scope unavailable".to_string());
        }
        content = rec(native.get("body")).and_then(|b| b.get("content")).and_then(parse_json_record);
        if content.is_none() {
            return Err("History card content unavailable".to_string());
        }
    }
    crate::lock_recover(&raw_messages).insert(message_id.clone(), raw.clone());
    let content_value = content.clone().map(Value::Object).unwrap_or(Value::Null);
    let create_time = rs(Some(raw_record), "create_time").unwrap_or("");
    let created_at = if create_time.is_empty() { 0.0 } else { create_time.parse::<f64>().unwrap_or(f64::NAN) };
    let text = if kind == "interactive" {
        read_group_card_text(&content_value)
    } else if kind == "text" {
        rs(content.as_ref(), "text").unwrap_or("").to_string()
    } else if kind == "post" {
        content.as_ref().map(|c| read_feishu_post_text(c, None, None)).unwrap_or_default()
    } else {
        let file_name = rs(content.as_ref(), "file_name");
        match file_name {
            Some(name) => format!("[{kind}: {name}]"),
            None => format!("[{kind}]"),
        }
    };
    let message = BotTopicMessage {
        id: message_id,
        chat_id: rs(Some(raw_record), "chat_id").unwrap_or("").to_string(),
        thread_id: rs(Some(raw_record), "thread_id").unwrap_or("").to_string(),
        sender_id: rs(sender, "id").unwrap_or("").to_string(),
        sender_name: rs(sender, "name").map(str::to_string),
        parent_id: rs(Some(raw_record), "parent_id").map(str::to_string),
        attachments: Some(read_history_attachments(&kind, content.as_ref())),
        sender_type: rs(sender, "sender_type").unwrap_or("").to_string(),
        text,
        created_at,
        kind: kind.clone(),
        control_card: if kind == "interactive" { Some(is_group_control_card(&content_value)) } else { None },
        deleted: Some(raw_record.get("deleted").and_then(Value::as_bool) == Some(true)),
    };
    message.validate()?;
    Ok(message)
}

/// `readTopicHistory` with the Feishu history API as the reader.
fn read_feishu_topic_history(
    provider: &FeishuBotProvider,
    bot: &BotConfig,
    request: &BotTopicHistoryRequest,
) -> Result<Option<BotTopicContext>, ProviderError> {
    let token = provider.token(bot)?.ok_or_else(|| ProviderError::msg("Feishu credentials unavailable"))?;
    let raw_messages: Arc<Mutex<BTreeMap<String, Value>>> = Arc::new(Mutex::new(BTreeMap::new()));
    struct FeishuTopicReader {
        client: Arc<dyn HttpClient>,
        bot: BotConfig,
        token: String,
        request: BotTopicHistoryRequest,
        raw_messages: Arc<Mutex<BTreeMap<String, Value>>>,
    }
    impl TopicHistoryReader for FeishuTopicReader {
        fn list(&self, page: Option<&str>) -> crate::bots_topic::BoxFuture<'_, Result<TopicHistoryPage, String>> {
            let page = page.map(str::to_string);
            Box::pin(async move {
                let mut query = format!(
                    "?container_id_type=thread&container_id={}&sort_type=ByCreateTimeDesc&page_size=50",
                    self.request.thread_id
                );
                if let Some(page) = &page {
                    query.push_str(&format!("&page_token={page}"));
                }
                let data = read_feishu_history_page(&self.client, &self.bot, &self.token, &query)?;
                let items = data.get("items").and_then(Value::as_array).cloned().ok_or_else(|| "Topic history page unavailable".to_string())?;
                let has_more = data.get("has_more").and_then(Value::as_bool) == Some(true);
                let next = if has_more {
                    Some(rs(rec(Some(&data)), "page_token").ok_or_else(|| "Topic history cursor unavailable".to_string())?.to_string())
                } else {
                    None
                };
                let mut messages = Vec::new();
                for raw in &items {
                    messages.push(normalize_feishu_history_message(&self.client, &self.bot, &self.token, &self.raw_messages, raw, false)?);
                }
                Ok(TopicHistoryPage { messages, next })
            })
        }

        fn get(&self, message_id: &str) -> crate::bots_topic::BoxFuture<'_, Result<BotTopicMessage, String>> {
            let message_id = message_id.to_string();
            Box::pin(async move {
                let data = read_feishu_history_page(&self.client, &self.bot, &self.token, &format!("/{message_id}"))?;
                let raw = data
                    .get("items")
                    .and_then(Value::as_array)
                    .and_then(|items| items.iter().find(|item| rs(rec(Some(item)), "message_id") == Some(message_id.as_str())))
                    .cloned()
                    .unwrap_or(Value::Null);
                normalize_feishu_history_message(&self.client, &self.bot, &self.token, &self.raw_messages, &raw, false)
            })
        }

        fn hydrate(&self, message: BotTopicMessage) -> crate::bots_topic::BoxFuture<'_, Result<BotTopicMessage, String>> {
            Box::pin(async move {
                let raw = crate::lock_recover(&self.raw_messages).get(&message.id).cloned().unwrap_or(Value::Null);
                normalize_feishu_history_message(&self.client, &self.bot, &self.token, &self.raw_messages, &raw, true)
            })
        }
    }
    let reader = FeishuTopicReader {
        client: provider.client.clone(),
        bot: bot.clone(),
        token,
        request: request.clone(),
        raw_messages,
    };
    let mut history = block_on_ready(read_topic_history(request, &reader)).map_err(ProviderError::msg)?;
    if !history.messages.is_empty() {
        let names = self_group_member_names_catch(provider, bot, &request.chat_id);
        history.messages = history
            .messages
            .into_iter()
            .map(|mut message| {
                if let Some(name) = names.get(&message.sender_id) {
                    message.sender_name = Some(name.clone());
                }
                message
            })
            .collect();
    }
    Ok(Some(history))
}

fn self_group_member_names_catch(provider: &FeishuBotProvider, bot: &BotConfig, chat_id: &str) -> BTreeMap<String, String> {
    provider.group_member_names(bot, chat_id).unwrap_or_default()
}

/// `getGroupInfo`.
fn read_feishu_group_info(provider: &FeishuBotProvider, bot: &BotConfig, chat_id: &str) -> Result<Option<BotGroupInfo>, ProviderError> {
    let token = provider.token(bot)?.ok_or_else(|| ProviderError::msg("Feishu credentials are unavailable"))?;
    let response = fetch_bot_provider_json(
        &*provider.client,
        "GET",
        &format!("{}/open-apis/im/v1/chats/{chat_id}", get_feishu_base_url(bot)),
        vec![("authorization".to_string(), format!("Bearer {token}"))],
        None,
        BOT_PROVIDER_REQUEST_TIMEOUT_MS,
    )
    .map_err(ProviderError::msg)?;
    let payload = response.payload.clone().unwrap_or(Value::Null);
    if !response.ok || payload.get("code").and_then(Value::as_i64) != Some(0) {
        return Err(ProviderError::msg(rs(rec(Some(&payload)), "msg").unwrap_or("Cannot read group information").to_string()));
    }
    let data = payload.get("data").cloned().unwrap_or(Value::Null);
    let name = rs(rec(Some(&data)), "name").map(str::to_string).unwrap_or_else(|| chat_id.to_string());
    let chat_mode = Some(if rs(rec(Some(&data)), "chat_mode") == Some("topic") { "topic".to_string() } else { "group".to_string() });
    Ok(Some(BotGroupInfo { name, chat_mode }))
}

// ---------- prepareCallbackPayload ----------

/// The group-card branch: verify the card's actual topic position against the trusted message API.
fn prepare_feishu_group_card_payload(
    provider: &FeishuBotProvider,
    bot: &BotConfig,
    payload: &Value,
    event: &Map<String, Value>,
    card: &BotGroupCard,
) -> Result<Value, ProviderError> {
    let context = rec(event.get("context"));
    let chat_id = rs(context, "open_chat_id").or_else(|| rs(context, "chat_id")).map(str::to_string);
    let card_id = rs(context, "open_message_id").or_else(|| rs(context, "message_id")).map(str::to_string);
    // The card callback has a short response window; position verification shares a 1500ms budget.
    let token = provider.token(bot)?;
    let (Some(token), Some(card_id), Some(chat_id)) = (token, card_id, chat_id) else {
        return Err(ProviderError::msg("Card scope unavailable"));
    };
    if chat_id != card.chat_id {
        return Err(ProviderError::msg("Card scope unavailable"));
    }
    let response = fetch_bot_provider_json(
        &*provider.client,
        "GET",
        &format!("{}/open-apis/im/v1/messages/{card_id}", get_feishu_base_url(bot)),
        vec![("authorization".to_string(), format!("Bearer {token}"))],
        None,
        FEISHU_CARD_SCOPE_TIMEOUT_MS,
    )
    .map_err(ProviderError::msg)?;
    let body = response.payload.clone().unwrap_or(Value::Null);
    let native = body
        .get("data")
        .and_then(|d| d.get("items"))
        .and_then(Value::as_array)
        .and_then(|items| items.iter().find(|item| rs(rec(Some(item)), "message_id") == Some(card_id.as_str())))
        .cloned();
    // Button parameters are not the trusted position source; the card must live in the topic.
    let native_thread = native.as_ref().and_then(|n| rs(rec(Some(n)), "thread_id")).map(str::to_string);
    let native_chat = native.as_ref().and_then(|n| rs(rec(Some(n)), "chat_id")).map(str::to_string);
    if !response.ok
        || body.get("code").and_then(Value::as_i64) != Some(0)
        || native_chat.as_deref() != Some(chat_id.as_str())
        || native_thread != card.thread_id
    {
        return Err(ProviderError::msg("Card topic scope mismatch"));
    }
    Ok(payload.clone())
}

fn prepare_feishu_callback_payload(provider: &FeishuBotProvider, bot: &BotConfig, payload: &Value) -> Result<Value, ProviderError> {
    let Some(payload_map) = payload.as_object() else {
        return Ok(payload.clone());
    };
    let event = rec(payload_map.get("event")).cloned().unwrap_or_else(|| payload_map.clone());
    let action = rec(event.get("action"));
    let action_value = action.and_then(|a| rec(a.get("value")));
    let behavior = action
        .and_then(|a| a.get("behaviors"))
        .and_then(Value::as_array)
        .and_then(|items| items.iter().find(|item| item.is_object()).cloned());
    let behavior_value = behavior.as_ref().and_then(|b| rec(b.get("value")));
    let card_raw = action_value
        .and_then(|v| v.get("groupCard"))
        .or_else(|| behavior_value.and_then(|v| v.get("groupCard")));
    if let Some(card) = card_raw.and_then(|v| serde_json::from_value::<BotGroupCard>(v.clone()).ok()) {
        return prepare_feishu_group_card_payload(provider, bot, payload, &event, &card);
    }
    let message = rec(event.get("message"));
    if rs(message, "chat_type") != Some("group") {
        return Ok(payload.clone());
    }
    let message_sender = rec(event.get("sender"));
    let sender_type = rs(message_sender, "sender_type").unwrap_or("");
    let message_kind = rs(message, "message_type").or_else(|| rs(message, "msg_type"));
    let message_content = || message.and_then(|m| m.get("content")).and_then(parse_json_record);
    if is_feishu_bot_sender(sender_type)
        && message_kind == Some("interactive")
        && is_group_control_card(&message_content().map(Value::Object).unwrap_or(Value::Null))
    {
        return Ok(payload.clone());
    }
    let identity_key = format!("{}:{}", bot.provider, bot.feishu_app_id.clone().unwrap_or_default());
    let cached_open_id = crate::lock_recover(&provider.bot_open_ids).get(&identity_key).cloned();
    let open_id = match cached_open_id {
        Some(open_id) => open_id,
        None => {
            let token = provider.token(bot)?.ok_or_else(|| ProviderError::msg("Feishu credentials are unavailable"))?;
            let response = fetch_bot_provider_json(
                &*provider.client,
                "GET",
                &format!("{}/open-apis/bot/v3/info", get_feishu_base_url(bot)),
                vec![("authorization".to_string(), format!("Bearer {token}"))],
                None,
                BOT_PROVIDER_REQUEST_TIMEOUT_MS,
            )
            .map_err(ProviderError::msg)?;
            let body = response.payload.clone().unwrap_or(Value::Null);
            let open_id = body.get("bot").and_then(|b| rs(rec(Some(b)), "open_id")).map(str::to_string);
            match open_id {
                Some(open_id) if response.ok && body.get("code").and_then(Value::as_i64) == Some(0) => {
                    crate::lock_recover(&provider.bot_open_ids).insert(identity_key, open_id.clone());
                    open_id
                }
                _ => {
                    return Err(ProviderError::msg(
                        rs(rec(Some(&body)), "msg").unwrap_or("Cannot resolve Feishu bot identity").to_string(),
                    ))
                }
            }
        }
    };
    let mut native_card_content: Option<Map<String, Value>> = None;
    if is_feishu_bot_sender(sender_type) && message_kind == Some("interactive") {
        let current = message_content();
        // The event/history content may be the client-upgrade placeholder; read the real body
        // before classifying.
        if current.as_ref().and_then(|c| c.get("body")).and_then(Value::as_object).is_none() {
            let token = provider.token(bot)?.ok_or_else(|| ProviderError::msg("Card credentials unavailable"))?;
            let message_id = rs(message, "message_id").unwrap_or("").to_string();
            let response = fetch_bot_provider_json(
                &*provider.client,
                "GET",
                &format!("{}/open-apis/im/v1/messages/{message_id}?card_msg_content_type=user_card_content", get_feishu_base_url(bot)),
                vec![("authorization".to_string(), format!("Bearer {token}"))],
                None,
                BOT_PROVIDER_REQUEST_TIMEOUT_MS,
            )
            .map_err(ProviderError::msg)?;
            let body = response.payload.clone().unwrap_or(Value::Null);
            let native = body
                .get("data")
                .and_then(|d| d.get("items"))
                .and_then(Value::as_array)
                .and_then(|items| items.first().cloned())
                .and_then(|n| n.as_object().cloned());
            let message_thread = rs(message, "thread_id");
            let valid = native.as_ref().map(|n| {
                rs(Some(n), "message_id") == Some(message_id.as_str())
                    && rs(Some(n), "chat_id") == rs(message, "chat_id")
                    && match message_thread {
                        Some(thread) => rs(Some(n), "thread_id").unwrap_or("") == thread,
                        None => false,
                    }
            }) == Some(true);
            if !response.ok || body.get("code").and_then(Value::as_i64) != Some(0) || !valid {
                return Err(ProviderError::msg("Card message scope unavailable"));
            }
            native_card_content = rec(native.as_ref().and_then(|n| n.get("body"))).and_then(|b| b.get("content")).and_then(parse_json_record);
            if native_card_content.is_none() {
                return Err(ProviderError::msg("Card content unavailable"));
            }
        }
    }
    let sender = rec(event.get("sender"));
    let sender_open_id = rec(sender.and_then(|s| s.get("sender_id"))).and_then(|id| rs(Some(id), "open_id")).map(str::to_string);
    let parent_id = rs(message, "parent_id").map(str::to_string);
    let root_id = rs(message, "root_id").map(str::to_string);
    let mut topic_root_is_current_bot = false;
    let mut referenced_attachment: Option<BotInboundAttachment> = None;
    let mut referenced_message: Option<Map<String, Value>> = None;
    let mut referenced_inline_images: Vec<Value> = Vec::new();
    let mention_text = message
        .and_then(|m| m.get("mentions"))
        .map(|mentions| read_group_mention_text("", mentions, &open_id, sender_type, sender_open_id.as_deref()));
    let accepted_input_skip = payload_map.get("zcodeTopicHasAcceptedInput").and_then(Value::as_bool) == Some(true)
        && parent_id.is_some()
        && parent_id == root_id
        && !is_feishu_bot_sender(sender_type);
    if let Some(parent) = parent_id.clone() {
        let eligible_sender = sender_type == "user" || (is_feishu_bot_sender(sender_type) && sender_open_id.as_deref() != Some(open_id.as_str()));
        let has_anchor = rs(message, "thread_id").is_some() || mention_text.flatten().is_some();
        if eligible_sender && !accepted_input_skip && has_anchor {
            let token = provider.token(bot)?.ok_or_else(|| ProviderError::msg("Feishu credentials are unavailable"))?;
            // The default card response only carries the client-upgrade placeholder; request the
            // real card body for reference resolution.
            let response = fetch_bot_provider_json(
                &*provider.client,
                "GET",
                &format!("{}/open-apis/im/v1/messages/{parent}?card_msg_content_type=user_card_content", get_feishu_base_url(bot)),
                vec![("authorization".to_string(), format!("Bearer {token}"))],
                None,
                BOT_PROVIDER_REQUEST_TIMEOUT_MS,
            )
            .map_err(ProviderError::msg)?;
            let body = response.payload.clone().unwrap_or(Value::Null);
            let referenced = body
                .get("data")
                .and_then(|d| d.get("items"))
                .and_then(Value::as_array)
                .and_then(|items| items.first().cloned())
                .and_then(|r| r.as_object().cloned());
            let referenced_valid = referenced.as_ref().map(|r| {
                rs(Some(r), "message_id") == Some(parent.as_str())
                    && rs(Some(r), "chat_id") == rs(message, "chat_id")
                    && r.get("deleted").and_then(Value::as_bool) != Some(true)
            }) == Some(true);
            if !response.ok || body.get("code").and_then(Value::as_i64) != Some(0) || !referenced_valid {
                return Err(ProviderError::msg("Referenced attachment must be readable in the same group"));
            }
            let referenced = referenced.unwrap();
            // A quoted message can come from another topic in the same group; chat_id alone does
            // not prove attachment ownership.
            let referenced_thread = rs(Some(&referenced), "thread_id").map(str::to_string);
            let message_thread = rs(message, "thread_id").map(str::to_string);
            if referenced_thread != message_thread && !(root_id.as_deref() == Some(parent.as_str()) && referenced_thread.is_none()) {
                return Err(ProviderError::msg("Referenced attachment must be readable in the same topic"));
            }
            let referenced_sender = rec(referenced.get("sender"));
            let referenced_sender_type = rs(referenced_sender, "sender_type").unwrap_or("");
            let referenced_sender_id = rs(referenced_sender, "id").map(str::to_string);
            let referenced_sender_id_type = rs(referenced_sender, "id_type").unwrap_or("");
            topic_root_is_current_bot = root_id.as_deref() == Some(parent.as_str())
                && referenced_sender_type == "app"
                && ((referenced_sender_id_type == "app_id" && referenced_sender_id.as_deref() == bot.feishu_app_id.as_deref())
                    || (referenced_sender_id_type == "open_id" && referenced_sender_id.as_deref() == Some(open_id.as_str())));
            let referenced_kind = rs(Some(&referenced), "msg_type").unwrap_or("").to_string();
            if !["text", "post", "image", "file", "interactive"].contains(&referenced_kind.as_str()) {
                return Err(ProviderError::msg("Referenced message type is unsupported"));
            }
            let referenced_content = || rec(referenced.get("body")).and_then(|b| b.get("content")).and_then(parse_json_record);
            if referenced_kind == "interactive" {
                // A confirmation text has no dedicated event type; recognize it through the
                // trusted parent message, not translated copy.
                if is_feishu_bot_sender(sender_type)
                    && is_feishu_bot_sender(referenced_sender_type)
                    && is_group_control_card(&referenced_content().map(Value::Object).unwrap_or(Value::Null))
                {
                    let mut out = payload_map.clone();
                    out.insert("zcodeIgnoreInteractionMessage".to_string(), Value::Bool(true));
                    return Ok(Value::Object(out));
                }
                let text = read_group_card_text(&referenced_content().map(Value::Object).unwrap_or(Value::Null));
                if text.is_empty() {
                    return Err(ProviderError::msg("Referenced message has no readable text"));
                }
                referenced_message = Some(Map::from_iter([
                    ("messageId".to_string(), Value::String(parent.clone())),
                    ("text".to_string(), Value::String(text)),
                ]));
            }
            // A quoted plain-text message used to be dropped after the permission check, so a
            // bare @ was misread as empty.
            if referenced_kind == "text" || referenced_kind == "post" {
                let content = referenced_content();
                let quoted_text = if referenced_kind == "text" {
                    content.as_ref().and_then(|c| rs(Some(c), "text")).unwrap_or("").to_string()
                } else {
                    content.as_ref().map(|c| read_feishu_post_text(c, None, None)).unwrap_or_default()
                };
                if referenced_kind == "post" {
                    fn visit(value: &Value, images: &mut Vec<Value>, parent: &str) {
                        if let Some(items) = value.as_array() {
                            for item in items {
                                visit(item, images, parent);
                            }
                            return;
                        }
                        let Some(record) = value.as_object() else { return };
                        if rs(Some(record), "tag") == Some("img") {
                            let image = read_feishu_attachment("image", Some(record));
                            let file_id = image.and_then(|a| a.provider_file_id);
                            if let Some(image_key) = file_id {
                                images.push(json!({ "imageKey": image_key, "messageId": parent }));
                            }
                        }
                        let next = record.get("content").or_else(|| record.get("children")).or_else(|| record.get("elements"));
                        if let Some(next) = next {
                            visit(next, images, parent);
                        }
                    }
                    if let Some(content) = &content {
                        if let Some(locale) = read_feishu_post_locale_content(content) {
                            visit(&locale, &mut referenced_inline_images, &parent);
                        }
                    }
                }
                if quoted_text.trim().is_empty() && referenced_inline_images.is_empty() {
                    return Err(ProviderError::msg("Referenced message is empty or unavailable"));
                }
                referenced_message = Some(Map::from_iter([
                    ("messageId".to_string(), Value::String(parent.clone())),
                    ("text".to_string(), Value::String(quoted_text)),
                ]));
            }
            if let Some(reference) = referenced_message.as_mut() {
                let names = match referenced_sender_id.clone() {
                    Some(_) => provider.group_member_names(bot, rs(Some(&referenced), "chat_id").unwrap_or("")).unwrap_or_default(),
                    None => BTreeMap::new(),
                };
                let sent_at = rs(Some(&referenced), "create_time").and_then(|s| s.parse::<f64>().ok());
                if let Some(sender_id) = referenced_sender_id.clone() {
                    reference.insert("senderId".to_string(), Value::String(sender_id.clone()));
                    let name = names.get(&sender_id).cloned().or_else(|| {
                        if sender_id == open_id || (referenced_sender_type == "app" && Some(sender_id.as_str()) == bot.feishu_app_id.as_deref()) {
                            Some(bot.name.clone())
                        } else {
                            None
                        }
                    });
                    if let Some(name) = name {
                        reference.insert("senderName".to_string(), Value::String(name));
                    }
                }
                if let Some(sent_at) = sent_at.filter(|t| t.is_finite() && *t > 0.0) {
                    reference.insert("sentAt".to_string(), Value::String(crate::bots_topic::iso_utc_from_ms(sent_at)));
                }
            }
            if referenced_kind == "image" || referenced_kind == "file" {
                let mut attachment = read_feishu_attachment(&referenced_kind, referenced_content().as_ref())
                    .ok_or_else(|| ProviderError::msg("Referenced attachment is invalid"))?;
                attachment
                    .provider_metadata
                    .get_or_insert_with(BTreeMap::new)
                    .insert("resourceMessageId".to_string(), parent.clone());
                referenced_attachment = Some(attachment);
            }
        }
    }
    let mut out = payload_map.clone();
    out.insert("zcodeBotOpenId".to_string(), Value::String(open_id));
    if let Some(content) = native_card_content {
        out.insert("zcodeNativeCardContent".to_string(), Value::Object(content));
    }
    out.insert("zcodeTopicRootIsCurrentBot".to_string(), Value::Bool(topic_root_is_current_bot));
    if let Some(attachment) = referenced_attachment {
        out.insert("zcodeReferencedAttachment".to_string(), serde_json::to_value(attachment).unwrap_or(Value::Null));
    }
    if let Some(reference) = referenced_message {
        out.insert("zcodeReferencedMessage".to_string(), Value::Object(reference));
    }
    out.insert("zcodeReferencedInlineImages".to_string(), Value::Array(referenced_inline_images));
    Ok(Value::Object(out))
}

// ---------- BotProviderAdapter ----------

impl FeishuBotProvider {
    /// The contentParts guard shared by send and createTransientInteractionCard.
    fn validate_native_channel_reply(&self, bot: &BotConfig, message: &BotOutboundMessage) -> Result<(), ProviderError> {
        if let Some(parts) = &message.content_parts {
            let foreign_mention = parts.iter().any(|part| matches!(part, ChannelContentPart::Mention(m) if m.channel != bot.provider));
            if message.selection.is_some()
                || !message.provider_user_id.starts_with("oc_")
                || foreign_mention
                || channel_content_text(parts) != message.text
                || utf16_len(&message.text) > 2000
            {
                return Err(ProviderError::rejected("Invalid native channel reply", false));
            }
        }
        Ok(())
    }
}

impl BotProviderAdapter for FeishuBotProvider {
    fn parse_callback(&self, payload: &Value) -> Vec<BotInboundMessage> {
        let Some(record) = payload.as_object() else {
            return Vec::new();
        };
        let Some(bot_id) = rs(Some(record), "botId") else {
            return Vec::new();
        };
        read_feishu_text_message(bot_id, record).or_else(|| read_feishu_card_action(bot_id, record)).into_iter().collect()
    }

    fn test(&self, bot: &BotConfig) -> Result<BotProviderTestResult, ProviderError> {
        if !bot.enabled {
            return Ok(BotProviderTestResult { ok: false, message: "Feishu bot is disabled.".to_string(), name: None });
        }
        if bot.feishu_app_id.is_none() || bot.credential_ref.is_none() {
            return Ok(BotProviderTestResult {
                ok: false,
                message: "Feishu App ID and App Secret are required.".to_string(),
                name: None,
            });
        }
        let token = self.token(bot)?;
        Ok(BotProviderTestResult {
            ok: token.is_some(),
            message: if token.is_some() { "Feishu app credentials are valid." } else { "Feishu app credentials are missing." }.to_string(),
            name: None,
        })
    }

    fn send(&self, bot: &BotConfig, message: &BotOutboundMessage) -> Result<Option<BotCardHandle>, ProviderError> {
        resolve_feishu_reply_target(message)?;
        self.validate_native_channel_reply(bot, message)?;
        let Some(token) = self.token(bot)? else {
            if message.delivery_id.is_some() {
                return Err(ProviderError::rejected("Feishu credentials unavailable", false));
            }
            return Ok(None);
        };
        if let Some(selection) = &message.selection {
            let card = if message.elicitation.is_some() {
                build_feishu_elicitation_card_payload(message)
            } else {
                build_feishu_interactive_card_payload(message)
            };
            let provider_message_id = self.send_reply_card(bot, &token, message, &card, None)?;
            let queue_cancel = selection.get("action").and_then(Value::as_str) == Some("queue.cancel");
            return Ok(if queue_cancel { provider_message_id.map(|id| BotCardHandle { provider_message_id: id }) } else { None });
        }
        // Plain text renders Markdown verbatim on Feishu; carry replies in the interactive card's
        // markdown element instead, same as selection cards.
        let mut provider_message_id: Option<String> = None;
        for (part_index, text) in split_feishu_text(&message.text).into_iter().enumerate() {
            let mut part = message.clone();
            part.text = text;
            if part_index > 0 {
                part.mentioned_user_ids = None;
            }
            part.selection = None;
            let card = build_feishu_interactive_card_payload(&part);
            let uuid = message.delivery_id.as_ref().map(|delivery_id| format!("{}-{part_index}", take_u16(delivery_id, 40)));
            provider_message_id = self.send_reply_card(bot, &token, &part, &card, uuid.as_deref())?;
        }
        Ok(if message.delivery_id.is_some() { provider_message_id.map(|id| BotCardHandle { provider_message_id: id }) } else { None })
    }

    fn resolve_name(&self, bot: &BotConfig) -> Result<Option<String>, ProviderError> {
        // The Feishu bot capability hangs on the custom app; the wizard's hand-entered name drifts
        // from the real bot name, so read it from the app info.
        read_feishu_app_display_name(&self.client, &self.load_credential, &self.token_cache, bot)
    }

    fn send_typing(&self, bot: &BotConfig, target: &BotTypingTarget) -> Result<(), ProviderError> {
        // Plain commands never enter the long-task stream; add the Typing reaction so /状态、/项目
        // etc still show progress. The sync reply cleanup deletes it explicitly.
        self.start_typing(bot, target)
    }

    fn start_typing(&self, bot: &BotConfig, target: &BotTypingTarget) -> Result<(), ProviderError> {
        let Some(message_id) = target.provider_message_id.clone() else {
            return Ok(());
        };
        // Feishu has no native typing state; simulate it with the Typing reaction and record the
        // reaction id for later deletion.
        add_feishu_typing_reaction(&self.client, &self.load_credential, &self.token_cache, &self.typing_reaction_ids, bot, &message_id)
    }

    fn stop_typing(&self, bot: &BotConfig, target: &BotTypingTarget) -> Result<(), ProviderError> {
        let Some(message_id) = target.provider_message_id.clone() else {
            return Ok(());
        };
        delete_feishu_typing_reaction(&self.client, &self.load_credential, &self.token_cache, &self.typing_reaction_ids, bot, &message_id)
    }

    fn resolve_actor_display_name(&self, bot: &BotConfig, actor: &BotActor) -> Result<Option<String>, ProviderError> {
        // Group events do not reliably carry names; the group member API avoids depending on
        // organization directory visibility.
        if actor.chat_type == "group" {
            let Some(chat_id) = actor.chat_id.clone() else {
                return Ok(None);
            };
            return Ok(self.group_member_names(bot, &chat_id)?.get(&actor.provider_user_id).cloned());
        }
        read_feishu_user_display_name(&self.client, &self.load_credential, &self.token_cache, &self.user_name_cache, bot, &actor.provider_user_id)
    }

    fn acknowledge_callback(
        &self,
        bot: &BotConfig,
        payload: &Value,
        text: Option<&str>,
        message: Option<&BotOutboundMessage>,
    ) -> Result<Option<BotProviderAcknowledgeResult>, ProviderError> {
        let token = self.token(bot)?;
        let empty_map = Map::new();
        let payload_map = payload.as_object().unwrap_or(&empty_map);
        let card_update_token = read_feishu_card_update_token(payload_map);
        let open_ids = read_feishu_card_update_open_ids(payload_map);
        let original_text = read_feishu_card_original_text(payload_map);
        let has_text = text.map(|t| !t.trim().is_empty()) == Some(true);
        let elicitation = message.and_then(|m| m.elicitation.as_ref()).is_some();
        if token.is_none() || card_update_token.is_empty() || (!has_text && !elicitation) {
            return Ok(None);
        }
        let token = token.unwrap();
        // Card buttons do not disappear after a click; use the callback's update token to rewrite
        // the original card in place so stale options cannot be clicked twice. Non-shared delayed
        // updates also need open_ids or Feishu returns 300090.
        let mut body = Map::new();
        body.insert("token".to_string(), Value::String(card_update_token));
        if !open_ids.is_empty() {
            body.insert("open_ids".to_string(), Value::Array(open_ids.into_iter().map(Value::String).collect()));
        }
        let card = match message {
            Some(message) if message.elicitation.is_some() => build_feishu_elicitation_card_payload(message),
            _ => {
                // The business result arrives as a separate message; the original card only drops
                // its option buttons, keeping the question text.
                let minimal = BotOutboundMessage {
                    bot_id: bot.id.clone(),
                    provider: bot.provider.clone(),
                    provider_user_id: String::new(),
                    text: original_text.filter(|t| !t.trim().is_empty()).or_else(|| text.map(str::to_string)).unwrap_or_default(),
                    ..Default::default()
                };
                build_feishu_interactive_card_payload(&minimal)
            }
        };
        body.insert("card".to_string(), card);
        let response = fetch_bot_provider_json(
            &*self.client,
            "POST",
            &format!("{}/open-apis/interactive/v1/card/update", get_feishu_base_url(bot)),
            vec![
                ("authorization".to_string(), format!("Bearer {token}")),
                ("content-type".to_string(), "application/json".to_string()),
            ],
            Some(Value::Object(body).to_string()),
            BOT_PROVIDER_REQUEST_TIMEOUT_MS,
        )
        .map_err(ProviderError::msg)?;
        if !response.ok {
            return Err(ProviderError::msg(format!("Feishu update interactive card failed: HTTP {}", response.status)));
        }
        let result = response.payload.clone().unwrap_or(Value::Null);
        if result.get("code").and_then(Value::as_i64) != Some(0) {
            return Err(ProviderError::msg(rs(rec(Some(&result)), "msg").unwrap_or("Feishu update interactive card failed.").to_string()));
        }
        Ok(if elicitation { Some(BotProviderAcknowledgeResult { handled: Some(true) }) } else { None })
    }

    fn create_streaming_reply_card(&self, bot: &BotConfig, state: &BotStreamingReplyCardState) -> Result<Option<BotCardHandle>, ProviderError> {
        let Some(token) = self.token(bot)? else {
            return Ok(None);
        };
        let card = build_feishu_streaming_card_payload(state);
        Ok(self.send_card(bot, &token, &state.provider_user_id, &card, None)?.map(|id| BotCardHandle { provider_message_id: id }))
    }

    fn update_streaming_reply_card(&self, bot: &BotConfig, handle: &BotCardHandle, state: &BotStreamingReplyCardState) -> Result<(), ProviderError> {
        let Some(token) = self.token(bot)? else {
            return Ok(());
        };
        let card = build_feishu_streaming_card_payload(state);
        self.update_card(bot, &token, handle, &card)
    }

    fn split_streaming_reply_card_states(&self, state: &BotStreamingReplyCardState) -> Vec<BotStreamingReplyCardState> {
        split_feishu_streaming_card_states(state)
    }

    fn create_transient_interaction_card(&self, bot: &BotConfig, message: &BotOutboundMessage) -> Result<Option<BotCardHandle>, ProviderError> {
        resolve_feishu_reply_target(message)?;
        self.validate_native_channel_reply(bot, message)?;
        let Some(token) = self.token(bot)? else {
            return Ok(None);
        };
        let card = if message.elicitation.is_some() {
            build_feishu_elicitation_card_payload(message)
        } else {
            build_feishu_interactive_card_payload(message)
        };
        Ok(self.send_reply_card(bot, &token, message, &card, None)?.map(|id| BotCardHandle { provider_message_id: id }))
    }

    fn update_transient_interaction_card(&self, bot: &BotConfig, handle: &BotCardHandle, message: &BotOutboundMessage) -> Result<(), ProviderError> {
        let Some(token) = self.token(bot)? else {
            return Ok(());
        };
        let card = if message.elicitation.is_some() {
            build_feishu_elicitation_card_payload(message)
        } else {
            build_feishu_interactive_card_payload(message)
        };
        self.update_card(bot, &token, handle, &card)
    }

    fn delete_transient_interaction_card(&self, bot: &BotConfig, handle: &BotCardHandle) -> Result<(), ProviderError> {
        let Some(token) = self.token(bot)? else {
            return Ok(());
        };
        delete_feishu_interactive_message(&self.client, bot, &token, handle)
    }

    fn prepare_callback_payload(&self, bot: &BotConfig, payload: &Value) -> Result<Value, ProviderError> {
        prepare_feishu_callback_payload(self, bot, payload)
    }

    fn download_attachment(
        &self,
        bot: &BotConfig,
        attachment: &BotInboundAttachment,
        actor: Option<&BotActor>,
    ) -> Result<Option<(BotInboundAttachment, Vec<u8>)>, ProviderError> {
        let Some(token) = self.token(bot)? else {
            return Ok(None);
        };
        let (Some(file_id), Some(actor)) = (attachment.provider_file_id.clone(), actor) else {
            return Ok(None);
        };
        let Some(message_id) = actor.provider_message_id.clone() else {
            return Ok(None);
        };
        let resource_message_id = attachment
            .provider_metadata
            .as_ref()
            .and_then(|m| m.get("resourceMessageId"))
            .cloned()
            .unwrap_or(message_id);
        let kind = match attachment.kind.as_str() {
            "image" => "image",
            "video" => "media",
            other => other,
        };
        // The resource endpoint occasionally hangs; the request timeout bounds the wait so the bot
        // callback can still surface a failure to the user.
        let result = self.client.send_full(full_request(
            "GET",
            &format!(
                "{}/open-apis/im/v1/messages/{resource_message_id}/resources/{file_id}?type={kind}",
                get_feishu_base_url(bot)
            ),
            vec![("authorization".to_string(), format!("Bearer {token}"))],
            None,
            FEISHU_ATTACHMENT_DOWNLOAD_TIMEOUT_MS,
        ));
        let response = result.map_err(|error| {
            if error.contains("timed out") || error.contains("timeout") {
                ProviderError::msg("Feishu attachment download timed out.")
            } else {
                ProviderError::msg(error)
            }
        })?;
        if !(200..300).contains(&response.status) {
            return Err(ProviderError::msg(format!("Feishu attachment download failed: HTTP {}", response.status)));
        }
        Ok(Some((attachment.clone(), response.body)))
    }

    fn read_topic_resource_message(&self, bot: &BotConfig, target: &TopicResourceTarget) -> Result<Option<NativeTopicResourceMessage>, ProviderError> {
        read_feishu_topic_resource_message(self, bot, target)
    }

    fn resolve_topic(&self, bot: &BotConfig, actor: &BotActor) -> Result<Option<ResolvedTopic>, ProviderError> {
        self.resolve_feishu_topic(bot, actor)
    }

    fn read_topic_history(&self, bot: &BotConfig, request: &BotTopicHistoryRequest) -> Result<Option<BotTopicContext>, ProviderError> {
        read_feishu_topic_history(self, bot, request)
    }

    fn get_group_member_names(&self, bot: &BotConfig, chat_id: &str) -> Result<Option<BTreeMap<String, String>>, ProviderError> {
        Ok(Some(self.group_member_names(bot, chat_id)?))
    }

    fn get_group_info(&self, bot: &BotConfig, chat_id: &str) -> Result<Option<BotGroupInfo>, ProviderError> {
        read_feishu_group_info(self, bot, chat_id)
    }

    fn update_input_reaction(&self, bot: &BotConfig, message_id: &str, state: &str) -> Result<(), ProviderError> {
        let bot_key = json!([bot.provider, bot.id, bot.feishu_app_id, bot.credential_ref]).to_string();
        crate::lock_recover(&self.reaction_bots).insert(bot_key.clone(), bot.clone());
        self.reaction_updater.update(&json!([bot_key, message_id]).to_string(), state).map_err(ProviderError::msg)
    }
}
