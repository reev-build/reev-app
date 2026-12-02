//! Feishu/Lark app registration and group-message parsing, ported from
//! bots/providers/{feishuAppRegistration,feishuGroupMessages}.ts. The feishu provider itself lives
//! in a separate module (feishuProvider.ts is large).
use crate::bots_types::ChannelContentPart;
use crate::oauth_providers::{percent_encode, FullHttpResponse, HttpClient, HttpRequest};
use serde_json::Value;
use std::time::{SystemTime, UNIX_EPOCH};

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

// ==================== feishuGroupMessages.ts ====================

/// Receive events use "bot", the history API uses "app"; mixing them dropped real bot events.
pub fn is_feishu_bot_sender(sender_type: &str) -> bool {
    sender_type == "bot" || sender_type == "app"
}

fn valid_open_id(id: &str) -> bool {
    id.strip_prefix("ou_").is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
}

fn parts_text(parts: &[ChannelContentPart]) -> String {
    parts
        .iter()
        .map(|p| match p {
            ChannelContentPart::Text(t) => t.text.clone(),
            ChannelContentPart::Mention(m) => format!("@{}", m.name),
        })
        .collect()
}

pub struct FeishuGroupMessage {
    pub text: String,
    pub command_text: String,
    pub mentioned_bot: bool,
    pub content_parts: Option<Vec<ChannelContentPart>>,
}

/// `readGroupMessage`: only real mention identity may trigger execution, never display names or "@"
/// in the body. `mentions` is the native feishu mention array (unknown shape).
pub fn read_group_message(text: &str, mentions: &Value, bot_open_id: &str, sender_type: &str, sender_open_id: Option<&str>) -> Option<FeishuGroupMessage> {
    // Bots may join connected topics, but own echoes are filtered by trusted ID, never by name.
    if bot_open_id.is_empty() || (sender_type != "user" && !is_feishu_bot_sender(sender_type)) {
        return None;
    }
    if is_feishu_bot_sender(sender_type) && (sender_open_id.is_none() || sender_open_id == Some(bot_open_id)) {
        return None;
    }
    let mut mentioned = false;
    let mut tokens: Vec<(String, ChannelContentPart)> = Vec::new(); // insertion-ordered like a JS Map
    for item in mentions.as_array().into_iter().flatten() {
        let Some(mention) = item.as_object() else { continue };
        let id = mention.get("id").and_then(|i| i.get("open_id")).and_then(Value::as_str);
        let key = mention.get("key").and_then(Value::as_str).unwrap_or("");
        if key.is_empty() {
            continue;
        }
        if id == Some(bot_open_id) {
            mentioned = true;
        }
        let name = mention.get("name").and_then(Value::as_str);
        if name.is_some() || id == Some(bot_open_id) {
            let part = if let Some(id) = id.filter(|i| valid_open_id(i)) {
                ChannelContentPart::Mention(crate::bots_types::MentionPart {
                    ref_id: format!("m{}", tokens.len() + 1),
                    target_id: id.into(),
                    id_type: "open_id".into(),
                    channel: "feishu".into(),
                    entity_type: "unknown".into(),
                    name: name.map(str::trim).filter(|n| !n.is_empty()).unwrap_or(id).to_string(),
                })
            } else {
                ChannelContentPart::Text(crate::bots_types::TextPart { text: format!("@{}", name.unwrap_or("undefined")) })
            };
            if let Some(e) = tokens.iter_mut().find(|(k, _)| k == key) {
                e.1 = part;
            } else {
                tokens.push((key.to_string(), part));
            }
        }
    }
    let mut text = text.trim().to_string();
    let mut content_parts: Vec<ChannelContentPart> = Vec::new();
    while !text.is_empty() {
        // earliest occurrence wins; ties prefer the longest key
        let next = tokens
            .iter()
            .filter_map(|(key, _)| text.find(key.as_str()).map(|index| (index, key)))
            .min_by(|(ai, ak), (bi, bk)| ai.cmp(bi).then(bk.len().cmp(&ak.len())));
        let Some((index, key)) = next else {
            content_parts.push(ChannelContentPart::Text(crate::bots_types::TextPart { text: text.clone() }));
            break;
        };
        if index > 0 {
            content_parts.push(ChannelContentPart::Text(crate::bots_types::TextPart { text: text[..index].to_string() }));
        }
        content_parts.push(tokens.iter().find(|(k, _)| k == key).unwrap().1.clone());
        text = text[index + key.len()..].to_string();
    }
    // first_mut borrows content_parts for the whole body; remove(0) inside needs loop+match
    #[allow(clippy::while_let_loop)]
    loop {
        match content_parts.first_mut() {
            Some(ChannelContentPart::Text(t)) => {
                *t = crate::bots_types::TextPart { text: t.text.trim_start().to_string() };
                if !t.text.is_empty() {
                    break;
                }
                content_parts.remove(0);
            }
            _ => break,
        }
    }
    #[allow(clippy::while_let_loop)]
    loop {
        match content_parts.last_mut() {
            Some(ChannelContentPart::Text(t)) => {
                *t = crate::bots_types::TextPart { text: t.text.trim_end().to_string() };
                if !t.text.is_empty() {
                    break;
                }
                content_parts.pop();
            }
            _ => break,
        }
    }
    // The self-@ is part of the original division-of-labor text; only the command copy strips the
    // leading wake marker.
    let mut command_start = 0;
    while command_start < content_parts.len() {
        let skip = match &content_parts[command_start] {
            ChannelContentPart::Text(t) => t.text.trim().is_empty(),
            ChannelContentPart::Mention(m) => m.target_id == bot_open_id,
        };
        if skip {
            command_start += 1;
        } else {
            break;
        }
    }
    let has_mention = content_parts.iter().any(|p| matches!(p, ChannelContentPart::Mention(_)));
    Some(FeishuGroupMessage {
        text: parts_text(&content_parts),
        command_text: parts_text(&content_parts[command_start..]).trim().to_string(),
        mentioned_bot: mentioned,
        content_parts: if has_mention { Some(content_parts) } else { None },
    })
}

/// Quote preparation must pass sender identity through, or a legitimate bot reads as missing identity.
pub fn read_group_mention_text(text: &str, mentions: &Value, bot_open_id: &str, sender_type: &str, sender_open_id: Option<&str>) -> Option<String> {
    let message = read_group_message(text, mentions, bot_open_id, sender_type, sender_open_id)?;
    if message.mentioned_bot {
        Some(message.text)
    } else {
        None
    }
}

/// Only the card-visible body; button values and approval parameters are not another bot's speech.
pub fn read_group_card_text(value: &Value) -> String {
    if let Value::Array(a) = value {
        return a.iter().map(read_group_card_text).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
    }
    let Some(item) = value.as_object() else { return String::new() };
    let mut lines: Vec<String> = Vec::new();
    for key in ["elements", "body", "header", "title", "text", "content"] {
        let Some(child) = item.get(key) else { continue };
        if let Some(s) = child.as_str() {
            if key == "text" || key == "content" {
                lines.push(s.to_string());
            }
        } else if child.is_object() || child.is_array() {
            lines.push(read_group_card_text(child));
        }
    }
    lines.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n")
}

fn is_control_tag(tag: &str) -> bool {
    const EXACT: [&str; 11] = ["button", "action", "form", "input", "select", "date_picker", "time_picker", "datetime_picker", "picker", "checker", "overflow"];
    EXACT.contains(&tag) || tag.starts_with("select_") || tag.starts_with("multi_select_")
}

/// `interactive` is also a normal reply carrier; control cards are recognized by control structure
/// only, never by message type.
pub fn is_group_control_card(value: &Value) -> bool {
    if let Value::Array(a) = value {
        return a.iter().any(is_group_control_card);
    }
    let Some(item) = value.as_object() else { return false };
    if item.get("tag").and_then(Value::as_str).is_some_and(is_control_tag) {
        return true;
    }
    item.iter().any(|(key, child)| key != "value" && is_group_control_card(child))
}

/// Sender-side IDs inside a card body can differ from the receiving side; the platform-ordered
/// mentions restore this side's identity.
pub fn read_group_conversation_card_text(value: &Value, mentions: &Value) -> String {
    let text = read_group_card_text(value);
    let native: Vec<(String, Option<String>)> = mentions
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| {
            let o = m.as_object()?;
            let key = o.get("key").and_then(Value::as_str)?.to_string();
            let open_id = o.get("id").and_then(|i| i.get("open_id")).and_then(Value::as_str).map(str::to_string);
            Some((key, open_id))
        })
        .collect();
    let re = regex::Regex::new(r#"<at\s+id=["']?([^\s>"']+)["']?[^>]*>[\s\S]*?</at>"#).unwrap();
    let node_count = re.find_iter(&text).count();
    let mut index = 0usize;
    re.replace_all(&text, |caps: &regex::Captures| {
        let id = caps.get(1).map(|m| m.as_str()).unwrap_or("");
        let mention = native
            .iter()
            .find(|(_, open_id)| open_id.as_deref() == Some(id))
            .or_else(|| if native.len() == node_count { native.get(index) } else { None });
        index += 1;
        mention.map(|(key, _)| key.clone()).unwrap_or_else(|| "@unknown".to_string())
    })
    .into_owned()
}

// ==================== feishuAppRegistration.ts ====================

const FEISHU_ACCOUNTS_URL: &str = "https://accounts.feishu.cn";
const LARK_ACCOUNTS_URL: &str = "https://accounts.larksuite.com";
const FEISHU_APP_REGISTRATION_PATH: &str = "/oauth/v1/app/registration";
const FEISHU_APP_REGISTRATION_TIMEOUT_MS: u64 = 10_000;

fn accounts_base(domain: &str) -> &'static str {
    if domain == "lark" {
        LARK_ACCOUNTS_URL
    } else {
        FEISHU_ACCOUNTS_URL
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeishuAppRegistrationBegin {
    pub device_code: String,
    pub qr_url: String,
    pub user_code: String,
    pub interval: u64,
    pub expires_at: i64,
    pub domain: String,
    pub poll_domain: Option<String>,
}

/// status: "pending" | "success" | "access_denied" | "expired" | "error".
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FeishuAppRegistrationPoll {
    pub status: String,
    pub interval: Option<u64>,
    pub domain: String,
    pub poll_domain: Option<String>,
    pub app_id: Option<String>,
    pub app_secret: Option<String>,
    pub app_name: Option<String>,
    pub open_id: Option<String>,
    pub message: Option<String>,
}

fn post_registration(client: &dyn HttpClient, domain: &str, body: &[(&str, &str)]) -> Result<Value, String> {
    let encoded = body.iter().map(|(k, v)| format!("{k}={}", percent_encode(v))).collect::<Vec<_>>().join("&");
    let r: FullHttpResponse = client.send_full(HttpRequest {
        method: "POST",
        url: format!("{}{}", accounts_base(domain), FEISHU_APP_REGISTRATION_PATH),
        headers: vec![("content-type".into(), "application/x-www-form-urlencoded".into())],
        body: Some(encoded),
        timeout_ms: FEISHU_APP_REGISTRATION_TIMEOUT_MS,
    })?;
    serde_json::from_slice(&r.body).map_err(|e| e.to_string())
}

/// Minimal URL searchParams.set for the registration QR url.
fn set_query_params(url: &str, params: &[(&str, &str)]) -> String {
    let (base, query) = url.split_once('?').unwrap_or((url, ""));
    let mut pairs: Vec<String> = query.split('&').filter(|p| !p.is_empty()).map(str::to_string).collect();
    for (k, _) in params {
        pairs.retain(|p| p.split('=').next() != Some(*k));
    }
    for (k, v) in params {
        pairs.push(format!("{k}={v}")); // values are pre-encoded
    }
    format!("{base}?{}", pairs.join("&"))
}

fn trimmed_non_empty(v: Option<&Value>) -> Option<String> {
    v.and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

fn read_registration_app_name(r: &Value) -> Option<String> {
    trimmed_non_empty(r.get("app_name"))
        .or_else(|| trimmed_non_empty(r.get("client_name")))
        .or_else(|| trimmed_non_empty(r.get("name")))
        .or_else(|| trimmed_non_empty(r.get("app").and_then(|a| a.get("app_name"))))
        .or_else(|| trimmed_non_empty(r.get("app").and_then(|a| a.get("name"))))
}

/// One-click app creation always fetches the QR code from the Feishu accounts issuer first; Lark
/// tenants switch to accounts.larksuite.com in the poll phase based on tenant_brand.
pub fn begin_feishu_app_registration(client: &dyn HttpClient, domain: &str) -> Result<FeishuAppRegistrationBegin, String> {
    let poll_domain = "feishu";
    let init = post_registration(client, poll_domain, &[("action", "init")])?;
    let supported = init.get("supported_auth_methods").and_then(Value::as_array);
    if !supported.is_some_and(|a| a.iter().any(|m| m.as_str() == Some("client_secret"))) {
        return Err("Current Feishu environment does not support client_secret registration.".into());
    }
    let begin = post_registration(
        client,
        poll_domain,
        &[("action", "begin"), ("archetype", "PersonalAgent"), ("auth_method", "client_secret"), ("request_user_info", "open_id")],
    )?;
    let device_code = begin.get("device_code").and_then(Value::as_str).unwrap_or("");
    let complete = begin.get("verification_uri_complete").and_then(Value::as_str).unwrap_or("");
    if device_code.is_empty() || complete.is_empty() {
        return Err("Feishu app registration did not return a device code.".into());
    }
    // Mirrors the node-sdk registerApp source marker, keeping the zcode origin for diagnostics.
    let qr_url = set_query_params(complete, &[("from", "sdk"), ("source", "node-sdk%2Fzcode"), ("tp", "sdk")]);
    let expire_in = begin.get("expire_in").and_then(Value::as_u64).unwrap_or(600);
    Ok(FeishuAppRegistrationBegin {
        device_code: device_code.into(),
        qr_url,
        user_code: begin.get("user_code").and_then(Value::as_str).unwrap_or("").into(),
        interval: begin.get("interval").and_then(Value::as_u64).unwrap_or(5),
        expires_at: now_ms() + expire_in as i64 * 1000,
        domain: domain.into(),
        poll_domain: Some(poll_domain.into()),
    })
}

pub fn poll_feishu_app_registration(client: &dyn HttpClient, device_code: &str, domain: Option<&str>, poll_domain: Option<&str>) -> Result<FeishuAppRegistrationPoll, String> {
    let domain = domain.unwrap_or("feishu");
    let poll_domain = poll_domain.unwrap_or(domain);
    let r = post_registration(client, poll_domain, &[("action", "poll"), ("device_code", device_code)])?;
    let user_info = r.get("user_info");
    let tenant_brand = user_info.and_then(|u| u.get("tenant_brand")).and_then(Value::as_str);
    let result_domain = tenant_brand.unwrap_or(domain).to_string();
    if tenant_brand == Some("lark") && poll_domain != "lark" {
        return Ok(FeishuAppRegistrationPoll { status: "pending".into(), interval: Some(0), domain: result_domain, poll_domain: Some("lark".into()), ..Default::default() });
    }
    let client_id = r.get("client_id").and_then(Value::as_str).unwrap_or("");
    let client_secret = r.get("client_secret").and_then(Value::as_str).unwrap_or("");
    if !client_id.is_empty() && !client_secret.is_empty() {
        return Ok(FeishuAppRegistrationPoll {
            status: "success".into(),
            app_id: Some(client_id.into()),
            app_secret: Some(client_secret.into()),
            domain: result_domain,
            app_name: read_registration_app_name(&r),
            open_id: user_info.and_then(|u| u.get("open_id")).and_then(Value::as_str).map(str::to_string),
            ..Default::default()
        });
    }
    let error = r.get("error").and_then(Value::as_str).unwrap_or("");
    match error {
        "" | "authorization_pending" => Ok(FeishuAppRegistrationPoll { status: "pending".into(), interval: Some(5), domain: result_domain, ..Default::default() }),
        "slow_down" => Ok(FeishuAppRegistrationPoll { status: "pending".into(), interval: Some(10), domain: result_domain, ..Default::default() }),
        "access_denied" => Ok(FeishuAppRegistrationPoll { status: "access_denied".into(), domain: result_domain, ..Default::default() }),
        "expired_token" => Ok(FeishuAppRegistrationPoll { status: "expired".into(), domain: result_domain, ..Default::default() }),
        other => Ok(FeishuAppRegistrationPoll {
            status: "error".into(),
            message: Some(format!("{}: {}", other, r.get("error_description").and_then(Value::as_str).unwrap_or("unknown"))),
            domain: result_domain,
            ..Default::default()
        }),
    }
}
