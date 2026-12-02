//! weixinProvider.ts + weixinRegistration.ts: Weixin iLink bot provider over HttpClient,
//! plus the QR login registration flow. Network never touches the host directly; all requests
//! go through the shared `HttpClient` trait and `fetch_bot_provider_json` bounds.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use serde_json::{json, Map, Value};

use crate::bots_providers::{
    fetch_bot_provider_json, full_request, BotProviderAdapter, BotProviderTestResult, BotTypingTarget,
    CredentialLoader, ProviderError,
};
use crate::bots_types::{BotActor, BotConfig, BotInboundAttachment, BotInboundMessage, BotOutboundMessage};
use crate::oauth_providers::HttpClient;

pub const DEFAULT_WEIXIN_ILINK_BASE_URL: &str = "https://ilinkai.weixin.qq.com";
const WEIXIN_BOT_API_PREFIX: &str = "/ilink/bot";
const WEIXIN_CHANNEL_VERSION: &str = "2.0.0";
const WEIXIN_MESSAGE_TYPE_BOT: i64 = 2;
const WEIXIN_MESSAGE_STATE_FINISH: i64 = 2;
pub const WEIXIN_GET_UPDATES_TIMEOUT_MS: u64 = 90_000;
const WEIXIN_ATTACHMENT_DOWNLOAD_TIMEOUT_MS: u64 = 60_000;
const WEIXIN_LOGIN_INTERVAL_SECONDS: i64 = 3;
const WEIXIN_LOGIN_EXPIRE_SECONDS: i64 = 120;
const WEIXIN_LOGIN_REQUEST_TIMEOUT_MS: u64 = 30_000;

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn read_string<'a>(record: Option<&'a Map<String, Value>>, key: &str) -> Option<&'a str> {
    record?.get(key)?.as_str()
}

fn read_number(record: Option<&Map<String, Value>>, key: &str) -> Option<f64> {
    record?.get(key)?.as_f64().filter(|n| n.is_finite())
}

/// JS: typeof value === "string" ? value : typeof value === "number" && isFinite ? String(value) : "".
fn read_number_or_string(record: Option<&Map<String, Value>>, key: &str) -> Option<String> {
    let v = record?.get(key)?;
    if let Some(s) = v.as_str() {
        return Some(s.to_string());
    }
    if let Some(n) = v.as_f64() {
        if n.is_finite() {
            return Some(v.as_i64().map(|i| i.to_string()).unwrap_or_else(|| n.to_string()));
        }
    }
    None
}

fn hex_decode(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        let hi = (pair[0] as char).to_digit(16)?;
        let lo = (pair[1] as char).to_digit(16)?;
        out.push(((hi << 4) | lo) as u8);
    }
    Some(out)
}

/// parseWeixinAesKey: 32-hex, or base64 of 16 raw bytes, or base64 of a 32-hex string.
pub fn parse_weixin_aes_key(value: &str) -> Option<[u8; 16]> {
    let trimmed = value.trim();
    let is_hex32 = |s: &str| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit());
    if is_hex32(trimmed) {
        let v = hex_decode(&trimmed.to_lowercase())?;
        return v.try_into().ok();
    }
    let decoded = B64.decode(trimmed).ok()?;
    if decoded.len() == 16 {
        return decoded.try_into().ok();
    }
    let text = String::from_utf8(decoded).ok()?;
    let text = text.trim();
    if is_hex32(text) {
        let v = hex_decode(&text.to_lowercase())?;
        return v.try_into().ok();
    }
    None
}

/// decryptWeixinCdnMedia: AES-128-ECB + PKCS7 padding. ECB is raw per-block AES (no IV);
/// the offline crate cache has no ecb/padding crates, so blocks and the unpad are done by hand
/// with the same semantics as Node's createDecipheriv("aes-128-ecb").
pub fn decrypt_weixin_cdn_media(data: &[u8], aes_key: &str) -> Result<Vec<u8>, String> {
    use cipher::{generic_array::GenericArray, BlockDecrypt, KeyInit};
    let key = parse_weixin_aes_key(aes_key).ok_or("Weixin attachment AES key is invalid.")?;
    if data.is_empty() || !data.len().is_multiple_of(16) {
        return Err("Weixin attachment decryption failed.".into());
    }
    let cipher = aes::Aes128::new(GenericArray::from_slice(&key));
    let mut out = data.to_vec();
    for block in out.chunks_exact_mut(16) {
        cipher.decrypt_block(GenericArray::from_mut_slice(block));
    }
    let pad = *out.last().expect("non-empty") as usize;
    if pad == 0 || pad > 16 || pad > out.len() || !out[out.len() - pad..].iter().all(|&b| b as usize == pad) {
        return Err("Weixin attachment decryption failed.".into());
    }
    out.truncate(out.len() - pad);
    Ok(out)
}

/// 微信 iLink 是内置通道地址，不复用 webhookUrl。
pub fn get_weixin_api_base_url() -> &'static str {
    DEFAULT_WEIXIN_ILINK_BASE_URL.trim_end_matches('/')
}

fn build_random_wechat_uin() -> String {
    B64.encode(rand::random::<u32>().to_string())
}

fn build_headers(token: &str) -> Vec<(String, String)> {
    vec![
        ("content-type".into(), "application/json".into()),
        ("AuthorizationType".into(), "ilink_bot_token".into()),
        ("Authorization".into(), format!("Bearer {token}")),
        ("X-WECHAT-UIN".into(), build_random_wechat_uin()),
    ]
}

/// { base_info: { channel_version }, ...body } — body fields win on collision, first position kept.
pub fn append_weixin_base_info(body: &Value) -> Value {
    let Some(record) = body.as_object() else { return body.clone() };
    let mut out = Map::new();
    out.insert("base_info".into(), json!({ "channel_version": WEIXIN_CHANNEL_VERSION }));
    for (k, v) in record {
        out.insert(k.clone(), v.clone());
    }
    Value::Object(out)
}

pub fn request_weixin_json(
    client: &dyn HttpClient,
    load_credential: &CredentialLoader,
    bot: &BotConfig,
    path: &str,
    body: Option<Value>,
    timeout_ms: u64,
) -> Result<Value, String> {
    let token = match bot.credential_ref.as_deref() {
        Some(reference) => load_credential(reference)?,
        None => None,
    };
    let Some(token) = token.filter(|t| !t.trim().is_empty()) else {
        return Err("Weixin iLink bot token is missing. Scan the Weixin login QR code first.".into());
    };
    let url = format!("{}{}{}", get_weixin_api_base_url(), WEIXIN_BOT_API_PREFIX, path);
    let response = fetch_bot_provider_json(
        client,
        "POST",
        &url,
        build_headers(token.trim()),
        Some(append_weixin_base_info(&body.unwrap_or_else(|| json!({}))).to_string()),
        timeout_ms,
    )?;
    if !response.ok {
        return Err(format!("Weixin iLink {path} failed: HTTP {}", response.status));
    }
    let payload = response.payload.unwrap_or(Value::Null);
    let data = payload.as_object();
    let ret = read_number(data, "ret");
    let errcode = read_number(data, "errcode");
    if ret.is_some_and(|n| n != 0.0) || errcode.is_some_and(|n| n != 0.0) {
        let message = read_string(data, "errmsg")
            .or_else(|| read_string(data, "message"))
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                format!(
                    "ret={} errcode={}",
                    ret.map(|n| n.to_string()).unwrap_or_default(),
                    errcode.map(|n| n.to_string()).unwrap_or_default()
                )
                .trim()
                .to_string()
            });
        return Err(format!("Weixin iLink {path} failed: {message}"));
    }
    Ok(payload)
}

fn unwrap_data(payload: &Value) -> Value {
    match payload.as_object() {
        Some(record) => record.get("data").cloned().unwrap_or_else(|| payload.clone()),
        None => payload.clone(),
    }
}

fn read_messages_container(payload: &Value) -> Map<String, Value> {
    unwrap_data(payload).as_object().cloned().unwrap_or_default()
}

fn read_weixin_text_item(item: &Value) -> String {
    let Some(record) = item.as_object() else { return String::new() };
    let text_item = record.get("text_item").and_then(Value::as_object);
    read_string(text_item, "text")
        .or_else(|| read_string(Some(record), "text"))
        .or_else(|| read_string(Some(record), "content"))
        .unwrap_or("")
        .to_string()
}

fn is_image_filename(filename: &str) -> bool {
    let lower = filename.to_lowercase();
    ["svg", "png", "jpg", "jpeg", "gif", "webp", "heic", "bmp"].iter().any(|ext| lower.ends_with(&format!(".{ext}")))
}

pub fn infer_weixin_attachment_kind(item: &Map<String, Value>) -> &'static str {
    if item.get("image_item").is_some_and(Value::is_object) {
        return "image";
    }
    let explicit = ["kind", "media_type", "mediaType", "type_name"].iter().find_map(|k| read_string(Some(item), k)).unwrap_or("");
    let mime_type = ["mime_type", "mimeType"].iter().find_map(|k| read_string(Some(item), k)).unwrap_or("");
    let filename = ["filename", "file_name", "name"].iter().find_map(|k| read_string(Some(item), k)).unwrap_or("");
    let normalized = format!("{explicit} {mime_type} {filename}").to_lowercase();
    if normalized.contains("image") || normalized.contains("photo") || normalized.contains("picture") || is_image_filename(filename) {
        return "image";
    }
    if normalized.contains("audio") || normalized.contains("voice") {
        return "audio";
    }
    if normalized.contains("video") {
        return "video";
    }
    "file"
}

fn infer_mime_type_from_filename(filename: &str) -> &'static str {
    let lower = filename.to_lowercase();
    if lower.ends_with(".svg") {
        "image/svg+xml"
    } else if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".gif") {
        "image/gif"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else {
        ""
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

/// JS shallow merge { ...base, ...over }: over wins, existing keys keep position.
fn merge_records(base: &Map<String, Value>, over: Option<&Map<String, Value>>) -> Map<String, Value> {
    let mut out = base.clone();
    if let Some(over) = over {
        for (k, v) in over {
            out.insert(k.clone(), v.clone());
        }
    }
    out
}

pub fn read_weixin_attachment_item(item: &Value, index: usize) -> Option<BotInboundAttachment> {
    let record = item.as_object()?;
    if !read_weixin_text_item(item).is_empty() {
        return None;
    }
    let media = ["image_item", "file_item", "video_item", "audio_item", "media_item"]
        .iter()
        .find_map(|k| record.get(*k).and_then(Value::as_object))
        .unwrap_or(record);
    let media_payload = media.get("media").and_then(Value::as_object);
    let media_source = merge_records(media, media_payload);
    let source = Some(&media_source);
    let provider_file_id = [
        "file_id", "fileId", "media_id", "mediaId", "id", "encrypt_query_param", "encryptQueryParam", "media", "md5",
    ]
    .iter()
    .find_map(|k| read_number_or_string(source, k).filter(|s| !s.is_empty()));
    let download_url = ["url", "download_url", "downloadUrl", "full_url", "fullUrl"]
        .iter()
        .find_map(|k| read_string(source, k).filter(|s| !s.is_empty()))
        .map(str::to_string);
    let data_base64 = ["data_base64", "dataBase64", "base64"]
        .iter()
        .find_map(|k| read_string(source, k).filter(|s| !s.is_empty()))
        .map(str::to_string);
    if provider_file_id.is_none() && download_url.is_none() && data_base64.is_none() {
        return None;
    }
    let kind = infer_weixin_attachment_kind(&merge_records(record, Some(&media_source)));
    let filename = ["filename", "file_name", "name"]
        .iter()
        .find_map(|k| read_string(source, k).filter(|s| !s.is_empty()))
        .map(str::to_string)
        .unwrap_or_else(|| {
            if kind == "image" {
                format!("weixin-image-{}.jpg", index + 1)
            } else {
                format!("weixin-attachment-{}", index + 1)
            }
        });
    let mime_type = ["mime_type", "mimeType"]
        .iter()
        .find_map(|k| read_string(source, k).filter(|s| !s.is_empty()))
        .map(str::to_string)
        .unwrap_or_else(|| {
            let inferred = infer_mime_type_from_filename(&filename);
            if inferred.is_empty() {
                default_mime_for_kind(kind).to_string()
            } else {
                inferred.to_string()
            }
        });
    let size_bytes = ["size", "sizeBytes", "file_size", "len", "mid_size"].iter().find_map(|k| read_number(source, k));
    let aes_key = ["aes_key", "aesKey", "aeskey"].iter().find_map(|k| read_string(source, k).filter(|s| !s.is_empty()));
    let mut provider_metadata = Map::new();
    if let Some(key) = aes_key {
        provider_metadata.insert("weixinAesKey".into(), json!(key));
    }
    Some(BotInboundAttachment {
        id: provider_file_id.clone().or_else(|| download_url.clone()).unwrap_or_else(|| format!("weixin-{}", index + 1)),
        kind: kind.into(),
        filename,
        mime_type,
        size_bytes: size_bytes.filter(|n| *n != 0.0),
        provider_file_id,
        download_url,
        data_base64,
        local_path: None,
        provider_metadata: if provider_metadata.is_empty() {
            None
        } else {
            Some(provider_metadata.into_iter().map(|(k, v)| (k, v.as_str().unwrap_or_default().to_string())).collect())
        },
    })
}

fn read_weixin_direct_attachment(item: &Value, index: usize) -> Option<BotInboundAttachment> {
    let record = item.as_object()?;
    let kind = read_string(Some(record), "kind")?;
    if !matches!(kind, "image" | "audio" | "video" | "file") {
        return None;
    }
    let id = read_string(Some(record), "id").filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| format!("weixin-{}", index + 1));
    let filename = read_string(Some(record), "filename").filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| format!("{id}.{kind}"));
    let mime_type = read_string(Some(record), "mimeType")
        .or_else(|| read_string(Some(record), "mime_type"))
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| default_mime_for_kind(kind).to_string());
    let size_bytes = read_number(Some(record), "sizeBytes").or_else(|| read_number(Some(record), "size"));
    let provider_file_id = read_string(Some(record), "providerFileId")
        .or_else(|| read_string(Some(record), "file_id"))
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let download_url = read_string(Some(record), "downloadUrl")
        .or_else(|| read_string(Some(record), "download_url"))
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let data_base64 = read_string(Some(record), "dataBase64")
        .or_else(|| read_string(Some(record), "data_base64"))
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let provider_metadata: Option<std::collections::BTreeMap<String, String>> = record.get("providerMetadata").and_then(Value::as_object).map(|m| {
        m.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect()
    });
    Some(BotInboundAttachment {
        id,
        kind: kind.into(),
        filename,
        mime_type,
        size_bytes,
        provider_file_id,
        download_url,
        data_base64,
        local_path: None,
        provider_metadata: provider_metadata.filter(|m| !m.is_empty()),
    })
}

fn inner_record(message: &Map<String, Value>) -> Option<&Map<String, Value>> {
    message.get("msg").and_then(Value::as_object).or_else(|| message.get("message").and_then(Value::as_object))
}

fn item_list(message: &Map<String, Value>) -> Vec<&Value> {
    let list = message
        .get("item_list")
        .and_then(Value::as_array)
        .or_else(|| inner_record(message).and_then(|i| i.get("item_list")).and_then(Value::as_array));
    list.map(|a| a.iter().collect()).unwrap_or_default()
}

pub fn read_weixin_text(message: &Map<String, Value>) -> String {
    let direct = read_string(Some(message), "text")
        .or_else(|| read_string(Some(message), "content"))
        .or_else(|| read_string(Some(message), "message"));
    if let Some(text) = direct.filter(|s| !s.is_empty()) {
        return text.to_string();
    }
    let inner = inner_record(message);
    let joined = item_list(message)
        .iter()
        .map(|item| read_weixin_text_item(item))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    if !joined.is_empty() {
        return joined;
    }
    read_string(inner, "text").or_else(|| read_string(inner, "content")).unwrap_or("").to_string()
}

pub fn read_weixin_attachments(message: &Map<String, Value>) -> Vec<BotInboundAttachment> {
    let inner = inner_record(message);
    let direct = message
        .get("attachments")
        .and_then(Value::as_array)
        .or_else(|| inner.and_then(|i| i.get("attachments")).and_then(Value::as_array));
    let mut out: Vec<BotInboundAttachment> = item_list(message)
        .iter()
        .enumerate()
        .filter_map(|(i, item)| read_weixin_attachment_item(item, i))
        .collect();
    if let Some(direct) = direct {
        out.extend(direct.iter().enumerate().filter_map(|(i, item)| read_weixin_direct_attachment(item, i)));
    }
    out
}

pub fn read_weixin_user_id(message: &Map<String, Value>) -> String {
    let from = message.get("from").and_then(Value::as_object);
    let sender = message.get("sender").and_then(Value::as_object);
    [
        read_string(Some(message), "from_user_id"),
        read_string(Some(message), "from"),
        read_string(Some(message), "from_user"),
        read_string(Some(message), "fromUser"),
        read_string(Some(message), "user"),
        read_string(Some(message), "user_id"),
        read_string(Some(message), "userId"),
        read_string(from, "id"),
        read_string(from, "wxid"),
        read_string(sender, "id"),
        read_string(sender, "wxid"),
    ]
    .into_iter()
    .find_map(|s| s.filter(|s| !s.is_empty()))
    .unwrap_or("")
    .to_string()
}

pub fn read_weixin_chat_id(message: &Map<String, Value>) -> Option<String> {
    ["room", "room_id", "roomId", "chat", "chat_id", "chatId"]
        .iter()
        .find_map(|k| read_string(Some(message), k).filter(|s| !s.is_empty()))
        .map(str::to_string)
}

pub fn read_weixin_display_name(message: &Map<String, Value>) -> Option<String> {
    let from = message.get("from").and_then(Value::as_object);
    let sender = message.get("sender").and_then(Value::as_object);
    let inner = inner_record(message);
    [
        read_string(Some(message), "name"),
        read_string(Some(message), "displayName"),
        read_string(Some(message), "nickname"),
        read_string(from, "name"),
        read_string(from, "nickname"),
        read_string(sender, "name"),
        read_string(sender, "nickname"),
        read_string(inner, "sender_name"),
    ]
    .into_iter()
    .find_map(|s| s.filter(|s| !s.is_empty()))
    .map(str::to_string)
}

pub fn read_weixin_message_id(message: &Map<String, Value>) -> Option<String> {
    let inner = inner_record(message);
    let string_id = read_string(Some(message), "id")
        .or_else(|| read_string(Some(message), "msgid"))
        .or_else(|| read_string(Some(message), "msgId"))
        .map(str::to_string)
        .or_else(|| read_number_or_string(Some(message), "message_id"))
        .or_else(|| read_string(inner, "id").map(str::to_string))
        .or_else(|| read_string(inner, "msgid").map(str::to_string))
        .or_else(|| read_string(inner, "msgId").map(str::to_string))
        .or_else(|| read_number_or_string(inner, "message_id"));
    if let Some(id) = string_id.filter(|s| !s.is_empty()) {
        return Some(id);
    }
    let numeric = read_number(Some(message), "id")
        .or_else(|| read_number(Some(message), "msgid"))
        .or_else(|| read_number(Some(message), "msgId"))
        .or_else(|| read_number(inner, "id"))
        .or_else(|| read_number(inner, "msgid"))
        .or_else(|| read_number(inner, "msgId"));
    numeric.map(|n| if n.fract() == 0.0 { format!("{n:.0}") } else { n.to_string() })
}

pub fn read_weixin_messages(payload: &Value) -> Vec<Map<String, Value>> {
    let container = read_messages_container(payload);
    let raw = ["msgs", "messages", "updates", "items", "list"].iter().find_map(|k| container.get(*k));
    match raw {
        Some(Value::Array(items)) => items.iter().filter_map(|v| v.as_object().cloned()).collect(),
        Some(Value::Object(record)) => vec![record.clone()],
        _ => vec![],
    }
}

pub fn read_weixin_next_buf(payload: &Value) -> Option<String> {
    let container = read_messages_container(payload);
    ["get_updates_buf", "buf", "next_buf", "nextBuf", "getUpdatesBuf", "syncKey"]
        .iter()
        .find_map(|k| container.get(*k).and_then(Value::as_str).filter(|s| !s.is_empty()))
        .map(str::to_string)
}

fn read_weixin_context_token(message: &Map<String, Value>) -> Option<String> {
    let inner = inner_record(message);
    read_string(Some(message), "context_token")
        .or_else(|| read_string(Some(message), "contextToken"))
        .or_else(|| read_string(Some(message), "context"))
        .or_else(|| read_string(inner, "context_token"))
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn build_weixin_client_id() -> String {
    // randomUUID(): v4 from random bytes.
    let mut b = rand::random::<[u8; 16]>();
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex: String = b.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("zcode-weixin-{}-{}-{}-{}-{}", &hex[0..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..32])
}

/// iLink clients disagree on LF; outbound text is normalized to CRLF hard line breaks.
pub fn build_weixin_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push_str("\r\n");
            }
            '\n' => out.push_str("\r\n"),
            _ => out.push(c),
        }
    }
    out
}

pub fn build_weixin_inbound_message(bot_id: &str, raw: &Map<String, Value>) -> Option<BotInboundMessage> {
    if read_number(Some(raw), "message_type") == Some(WEIXIN_MESSAGE_TYPE_BOT as f64) {
        return None;
    }
    let text = read_weixin_text(raw).trim().to_string();
    let attachments = read_weixin_attachments(raw);
    let user_id = read_weixin_user_id(raw).trim().to_string();
    if (text.is_empty() && attachments.is_empty()) || user_id.is_empty() {
        return None;
    }
    let chat_id = read_weixin_chat_id(raw);
    Some(BotInboundMessage {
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
        actor: BotActor {
            mentioned_bot: None,
            provider: "weixin".into(),
            bot_id: bot_id.into(),
            provider_user_id: user_id,
            display_name: read_weixin_display_name(raw),
            chat_type: if chat_id.is_some() { "group".into() } else { "private".into() },
            chat_id,
            thread_id: None,
            conversation_thread_id: None,
            root_message_id: None,
            topic_title: None,
            topic_url: None,
            provider_message_id: read_weixin_message_id(raw),
            provider_context_token: read_weixin_context_token(raw),
        },
        text,
        attachments: if attachments.is_empty() { None } else { Some(attachments) },
        elicitation_response: None,
        received_at: None,
    })
}

fn js_typeof(value: &Value) -> &'static str {
    match value {
        Value::Array(_) => "array",
        Value::String(_) => "string",
        Value::Number(_) => "number",
        Value::Bool(_) => "boolean",
        _ => "object", // null and plain objects both read as "object" in JS
    }
}

pub fn summarize_weixin_raw_message(raw: &Map<String, Value>, index: usize) -> String {
    let inner = inner_record(raw);
    let items = item_list(raw);
    let item_types = items
        .iter()
        .filter_map(|item| item.as_object())
        .map(|item| {
            ["type", "item_type", "message_type"]
                .iter()
                .find_map(|k| read_number(Some(item), k))
                .map(|n| if n.fract() == 0.0 { format!("{n:.0}") } else { n.to_string() })
                .unwrap_or_else(|| "unknown".into())
        })
        .take(6)
        .collect::<Vec<_>>()
        .join(",");
    let first_item = items.iter().find_map(|item| item.as_object());
    let first_media = first_item.and_then(|item| {
        ["image_item", "file_item", "video_item", "audio_item", "media_item"].iter().find_map(|k| item.get(*k).and_then(Value::as_object))
    });
    let describe = |record: Option<&Map<String, Value>>| -> String {
        record
            .map(|r| r.iter().take(8).map(|(k, v)| format!("{k}:{}", js_typeof(v))).collect::<Vec<_>>().join(","))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "none".into())
    };
    let keys = |record: Option<&Map<String, Value>>| -> String {
        record.map(|r| r.keys().take(12).cloned().collect::<Vec<_>>().join(",")).unwrap_or_else(|| "none".into())
    };
    let nested = first_media.and_then(|m| m.get("media").and_then(Value::as_object));
    [
        format!("index={index}"),
        format!(
            "messageType={}",
            read_number(Some(raw), "message_type").map(|n| if n.fract() == 0.0 { format!("{n:.0}") } else { n.to_string() }).unwrap_or_else(|| "none".into())
        ),
        format!("textLen={}", read_weixin_text(raw).trim().len()),
        format!("attachments={}", read_weixin_attachments(raw).len()),
        format!("hasUserId={}", if read_weixin_user_id(raw).trim().is_empty() { "no" } else { "yes" }),
        format!("itemList={}", items.len()),
        format!("itemTypes={}", if item_types.is_empty() { "none".into() } else { item_types }),
        format!("itemKeys={}", keys(first_item)),
        format!("mediaKeys={}", keys(first_media)),
        format!("mediaTypes={}", describe(first_media)),
        format!("nestedMediaKeys={}", keys(nested)),
        format!("nestedMediaTypes={}", describe(nested)),
        format!("keys={}", raw.keys().take(12).cloned().collect::<Vec<_>>().join(",")),
        format!("innerKeys={}", keys(inner)),
    ]
    .join(" ")
}

#[derive(Debug)]
pub struct WeixinGetUpdatesResult {
    pub messages: Vec<BotInboundMessage>,
    pub raw_message_diagnostics: Vec<String>,
    pub raw_message_count: usize,
    pub buf: Option<String>,
}

pub fn get_weixin_updates(
    client: &dyn HttpClient,
    load_credential: &CredentialLoader,
    bot: &BotConfig,
    buf: Option<&str>,
) -> Result<WeixinGetUpdatesResult, String> {
    let payload = request_weixin_json(
        client,
        load_credential,
        bot,
        "/getupdates",
        Some(json!({ "get_updates_buf": buf.unwrap_or("") })),
        WEIXIN_GET_UPDATES_TIMEOUT_MS,
    )?;
    let raw_messages = read_weixin_messages(&payload);
    Ok(WeixinGetUpdatesResult {
        raw_message_count: raw_messages.len(),
        raw_message_diagnostics: raw_messages.iter().enumerate().map(|(i, m)| summarize_weixin_raw_message(m, i)).collect(),
        messages: raw_messages.iter().filter_map(|m| build_weixin_inbound_message(&bot.id, m)).collect(),
        buf: read_weixin_next_buf(&payload).or_else(|| buf.map(str::to_string)),
    })
}

// ---------- provider adapter ----------

pub struct WeixinBotProvider {
    client: Arc<dyn HttpClient>,
    load_credential: CredentialLoader,
}

impl WeixinBotProvider {
    pub fn new(client: Arc<dyn HttpClient>, load_credential: CredentialLoader) -> Self {
        Self { client, load_credential }
    }
}

impl BotProviderAdapter for WeixinBotProvider {
    fn parse_callback(&self, payload: &Value) -> Vec<BotInboundMessage> {
        let Some(record) = payload.as_object() else { return vec![] };
        let Some(bot_id) = read_string(Some(record), "botId").filter(|s| !s.is_empty()) else { return vec![] };
        read_weixin_messages(payload).iter().filter_map(|m| build_weixin_inbound_message(bot_id, m)).collect()
    }

    fn test(&self, bot: &BotConfig) -> Result<BotProviderTestResult, ProviderError> {
        if !bot.enabled {
            return Ok(BotProviderTestResult { ok: false, message: "Weixin bot is disabled.".into(), name: None });
        }
        if bot.credential_ref.is_none() {
            return Ok(BotProviderTestResult {
                ok: false,
                message: "Weixin iLink bot token is missing. Scan the Weixin login QR code first.".into(),
                name: None,
            });
        }
        request_weixin_json(&*self.client, &self.load_credential, bot, "/getconfig", None, WEIXIN_LOGIN_REQUEST_TIMEOUT_MS)
            .map_err(ProviderError::msg)?;
        Ok(BotProviderTestResult { ok: true, message: "Weixin iLink API is reachable.".into(), name: None })
    }

    fn send(&self, bot: &BotConfig, message: &BotOutboundMessage) -> Result<Option<crate::bots_providers::BotCardHandle>, ProviderError> {
        let mut msg = json!({
            "from_user_id": bot.provider_user_id.clone().unwrap_or_default(),
            "to_user_id": message.provider_user_id,
            "client_id": build_weixin_client_id(),
            "message_type": WEIXIN_MESSAGE_TYPE_BOT,
            "message_state": WEIXIN_MESSAGE_STATE_FINISH,
            "item_list": [{ "type": 1, "text_item": { "text": build_weixin_text(&message.text) } }],
        });
        if let Some(token) = message.provider_context_token.as_deref().filter(|s| !s.is_empty()) {
            msg.as_object_mut().expect("msg object").insert("context_token".into(), json!(token));
        }
        request_weixin_json(&*self.client, &self.load_credential, bot, "/sendmessage", Some(json!({ "msg": msg })), WEIXIN_LOGIN_REQUEST_TIMEOUT_MS)
            .map_err(ProviderError::msg)?;
        Ok(None)
    }

    fn send_typing(&self, bot: &BotConfig, target: &BotTypingTarget) -> Result<(), ProviderError> {
        let mut body = json!({ "ilink_user_id": target.provider_user_id });
        if let Some(token) = target.provider_context_token.as_deref().filter(|s| !s.is_empty()) {
            body.as_object_mut().expect("body object").insert("context_token".into(), json!(token));
        }
        let config =
            request_weixin_json(&*self.client, &self.load_credential, bot, "/getconfig", Some(body), WEIXIN_LOGIN_REQUEST_TIMEOUT_MS)
                .map_err(ProviderError::msg)?;
        let Some(ticket) = config.get("typing_ticket").and_then(Value::as_str).filter(|s| !s.is_empty()) else { return Ok(()) };
        request_weixin_json(
            &*self.client,
            &self.load_credential,
            bot,
            "/sendtyping",
            Some(json!({ "ilink_user_id": target.provider_user_id, "typing_ticket": ticket, "status": 1 })),
            WEIXIN_LOGIN_REQUEST_TIMEOUT_MS,
        )
        .map_err(ProviderError::msg)?;
        Ok(())
    }

    fn download_attachment(
        &self,
        _bot: &BotConfig,
        attachment: &BotInboundAttachment,
        _actor: Option<&BotActor>,
    ) -> Result<Option<(BotInboundAttachment, Vec<u8>)>, ProviderError> {
        let aes_key = attachment.provider_metadata.as_ref().and_then(|m| m.get("weixinAesKey")).cloned();
        let (Some(download_url), Some(aes_key)) = (attachment.download_url.clone(), aes_key) else { return Ok(None) };
        let response = self
            .client
            .send_full(full_request("GET", &download_url, vec![], None, WEIXIN_ATTACHMENT_DOWNLOAD_TIMEOUT_MS))
            .map_err(ProviderError::msg)?;
        if !(200..300).contains(&response.status) {
            return Err(ProviderError::msg(format!("Weixin attachment download failed: HTTP {}", response.status)));
        }
        let data = decrypt_weixin_cdn_media(&response.body, &aes_key).map_err(ProviderError::msg)?;
        Ok(Some((attachment.clone(), data)))
    }
}

// ---------- weixinRegistration.ts ----------

#[derive(Debug)]
pub struct WeixinRegistrationBegin {
    pub qr_code: String,
    pub qr_url: String,
    pub interval: i64,
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WeixinRegistrationPoll {
    Pending { interval: i64 },
    Scanned { interval: i64 },
    Success { bot_token: String, bot_id: Option<String> },
    Expired { message: Option<String> },
    Error { message: Option<String> },
}

fn is_timeout_error(message: &str) -> bool {
    let lower = message.to_lowercase();
    lower.contains("timed out") || lower.contains("timeout")
}

fn get_weixin_registration_json(client: &dyn HttpClient, path: &str) -> Result<Map<String, Value>, String> {
    let url = format!("{}{}{}", get_weixin_api_base_url(), WEIXIN_BOT_API_PREFIX, path);
    let response =
        fetch_bot_provider_json(client, "GET", &url, vec![("iLink-App-ClientVersion".into(), "1".into())], None, WEIXIN_LOGIN_REQUEST_TIMEOUT_MS)?;
    if !response.ok {
        return Err(format!("Weixin login {path} failed: HTTP {}", response.status));
    }
    let payload = response.payload.unwrap_or(Value::Null);
    // unwrapData: payload.data record merges over the top level.
    let merged = match payload.as_object() {
        Some(record) => merge_records(record, record.get("data").and_then(Value::as_object)),
        None => Map::new(),
    };
    let ret = read_number(Some(&merged), "ret");
    let errcode = read_number(Some(&merged), "errcode");
    if ret.is_some_and(|n| n != 0.0) || errcode.is_some_and(|n| n != 0.0) {
        let message = read_string(Some(&merged), "errmsg").filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| {
            format!(
                "ret={} errcode={}",
                ret.map(|n| n.to_string()).unwrap_or_default(),
                errcode.map(|n| n.to_string()).unwrap_or_default()
            )
            .trim()
            .to_string()
        });
        return Err(message);
    }
    Ok(merged)
}

fn normalize_qr_status(status: Option<&Value>) -> &'static str {
    match status {
        Some(Value::Number(n)) => match n.as_i64() {
            Some(0) => "pending",
            Some(1) => "scanned",
            Some(2) => "success",
            Some(3) | Some(4) => "expired",
            _ => "pending",
        },
        Some(Value::String(s)) => {
            let normalized = s.to_lowercase();
            if ["confirmed", "confirm", "authorized", "success", "ok"].contains(&normalized.as_str()) {
                "success"
            } else if ["scaned", "scanned", "scan", "confirmed_wait"].contains(&normalized.as_str()) {
                "scanned"
            } else if ["expired", "timeout", "cancel", "cancelled", "canceled"].contains(&normalized.as_str()) {
                "expired"
            } else if ["error", "failed", "fail"].contains(&normalized.as_str()) {
                "error"
            } else {
                "pending"
            }
        }
        _ => "pending",
    }
}

/// encodeURIComponent: unreserved plus ! ~ * ' ( ) stay literal.
pub fn encode_uri_component(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        let c = byte as char;
        if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '!' | '~' | '*' | '\'' | '(' | ')') {
            out.push(c);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub fn begin_weixin_registration(client: &dyn HttpClient) -> Result<WeixinRegistrationBegin, String> {
    let payload = get_weixin_registration_json(client, "/get_bot_qrcode?bot_type=3")?;
    let qr_code = read_string(Some(&payload), "qrcode")
        .or_else(|| read_string(Some(&payload), "qr_code"))
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let qr_url = read_string(Some(&payload), "qrcode_img_content")
        .or_else(|| read_string(Some(&payload), "qrcode_url"))
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| qr_code.clone());
    let (Some(qr_code), Some(qr_url)) = (qr_code, qr_url) else {
        return Err("Weixin login did not return a QR code.".into());
    };
    let expire_seconds = read_number(Some(&payload), "expires_in").unwrap_or(WEIXIN_LOGIN_EXPIRE_SECONDS as f64) as i64;
    Ok(WeixinRegistrationBegin { qr_code, qr_url, interval: WEIXIN_LOGIN_INTERVAL_SECONDS, expires_at: now_ms() + expire_seconds * 1000 })
}

pub fn poll_weixin_registration(client: &dyn HttpClient, qr_code: &str) -> Result<WeixinRegistrationPoll, String> {
    let path = format!("/get_qrcode_status?qrcode={}", encode_uri_component(qr_code));
    let payload = match get_weixin_registration_json(client, &path) {
        Ok(payload) => payload,
        // 微信扫码状态接口可能长时间挂起；超时不代表登录失败，返回 pending 让 UI 继续轮询。
        Err(error) if is_timeout_error(&error) => {
            return Ok(WeixinRegistrationPoll::Pending { interval: WEIXIN_LOGIN_INTERVAL_SECONDS })
        }
        Err(error) => return Err(error),
    };
    let status = normalize_qr_status(
        payload.get("status").or_else(|| payload.get("qrcode_status")).or_else(|| payload.get("qr_status")),
    );
    match status {
        "success" => {
            let bot_token = read_string(Some(&payload), "bot_token")
                .or_else(|| read_string(Some(&payload), "token"))
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let Some(bot_token) = bot_token else {
                return Ok(WeixinRegistrationPoll::Error { message: Some("Weixin login succeeded but did not return bot_token.".into()) });
            };
            let bot_id = read_string(Some(&payload), "ilink_bot_id")
                .or_else(|| read_string(Some(&payload), "bot_id"))
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            Ok(WeixinRegistrationPoll::Success { bot_token, bot_id })
        }
        "expired" => Ok(WeixinRegistrationPoll::Expired { message: None }),
        "error" => Ok(WeixinRegistrationPoll::Error {
            message: Some(read_string(Some(&payload), "errmsg").filter(|s| !s.is_empty()).unwrap_or("Weixin login failed.").to_string()),
        }),
        "scanned" => Ok(WeixinRegistrationPoll::Scanned { interval: WEIXIN_LOGIN_INTERVAL_SECONDS }),
        _ => Ok(WeixinRegistrationPoll::Pending { interval: WEIXIN_LOGIN_INTERVAL_SECONDS }),
    }
}
