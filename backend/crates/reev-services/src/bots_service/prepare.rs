//! TS prepareBotMessageContent and its attachment helpers (botsService.ts
//! 1856-2065): attachment count/size guards, byte resolution (inline,
//! local file, provider download, URL fetch), local caching and the
//! prompt content/zcodeAttachments projection.

use std::path::PathBuf;
use std::sync::Arc;

use base64::Engine;
use serde_json::{json, Value};
use sha2::Digest;

use crate::bots_providers::BotProviderAdapter;
use crate::bots_types::{BotConfig, BotInboundAttachment, BotInboundMessage};

use super::commands::msg;

pub const BOT_MAX_ATTACHMENTS_PER_MESSAGE: usize = 4;
pub const BOT_MAX_ATTACHMENT_SIZE_BYTES: usize = 5 * 1024 * 1024;
/// TS BOT_ATTACHMENT_DOWNLOAD_TIMEOUT_MS; the fetch port enforces it.
pub const BOT_ATTACHMENT_DOWNLOAD_TIMEOUT_MS: u64 = 30_000;

/// Server-side HTTP GET for attachment.downloadUrl. The implementation must
/// apply the 30s timeout and the SSRF guard, and produce the exact TS error
/// shapes that format_attachment_rejected_reason recognizes:
/// `download {filename} timed out.` and `download {filename} failed: HTTP {status}`.
pub trait AttachmentFetchPort: Send + Sync {
    fn fetch(&self, url: &str, filename: &str) -> Result<Vec<u8>, String>;
}

pub struct AttachmentPorts<'a> {
    pub adapter: Option<&'a Arc<dyn BotProviderAdapter + Send + Sync>>,
    pub fetch: &'a dyn AttachmentFetchPort,
    /// getAppConfigDir.
    pub cache_root: &'a dyn Fn() -> Result<String, String>,
    /// Date.now for the fallback message key.
    pub now: &'a dyn Fn() -> i64,
}

#[derive(Debug, Clone)]
pub struct PreparedBotMessageContent {
    pub content: String,
    pub zcode_attachments: Vec<Value>,
}

/// TS sanitizeAttachmentFilename.
pub fn sanitize_attachment_filename(filename: &str) -> String {
    let normalized: String = filename
        .trim()
        .chars()
        .map(|c| {
            if (c as u32) < 32 || "\\/:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    if normalized.is_empty() {
        return "attachment".to_string();
    }
    // JS .slice(0, 160) cuts UTF-16 code units, possibly mid-surrogate.
    let units: Vec<u16> = normalized.encode_utf16().take(160).collect();
    String::from_utf16_lossy(&units)
}

/// JS Number -> String for the integer-valued sizes used here.
fn js_number(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() <= 9.007_199_254_740_992e15 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

/// TS formatAttachmentSize.
pub fn format_attachment_size(size_bytes: Option<f64>) -> String {
    let Some(size) = size_bytes.filter(|s| *s > 0.0) else {
        return "unknown size".to_string();
    };
    if size >= 1024.0 * 1024.0 {
        return format!("{:.1}MB", size / (1024.0 * 1024.0));
    }
    if size >= 1024.0 {
        return format!("{}KB", (size / 1024.0).ceil() as u64);
    }
    format!("{}B", js_number(size))
}

/// TS formatAttachmentRejectedReason. `msg` normalizes locale to en-US.
pub fn format_attachment_rejected_reason(error: &str) -> String {
    let lower = error.to_lowercase();
    if lower.contains("exceeds 5mb") {
        return msg("attachmentTooLarge", &[]);
    }
    let download_failed = lower.contains("attachment download failed")
        || lower.contains("file download failed")
        || lower.contains("attachment download timed out")
        || (lower.contains("download ")
            && (lower.contains(" failed: http") || lower.contains(" timed out")));
    if download_failed {
        return msg("attachmentDownloadUnavailable", &[]);
    }
    error.to_string()
}

/// TS buildAttachmentCachePath (relative to the app config dir).
pub fn build_attachment_cache_path(
    cache_root: &str,
    bot_id: &str,
    provider_message_id: Option<&str>,
    attachment: &BotInboundAttachment,
    now: i64,
) -> PathBuf {
    let message_key = provider_message_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("message-{now}"));
    let digest = sha2::Sha256::digest(
        format!("{bot_id}:{message_key}:{}", attachment.id).as_bytes(),
    );
    let digest = hex_prefix(&digest, 16);
    PathBuf::from(cache_root)
        .join("bot-attachments")
        .join(sanitize_attachment_filename(bot_id))
        .join(sanitize_attachment_filename(&message_key))
        .join(format!(
            "{digest}-{}",
            sanitize_attachment_filename(&attachment.filename)
        ))
}

fn hex_prefix(bytes: &[u8], chars: usize) -> String {
    let mut out = String::with_capacity(chars);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
        if out.len() >= chars {
            break;
        }
    }
    out.truncate(chars);
    out
}

/// TS resolveAttachmentBytes. None = unresolvable (caller decides whether
/// that is fatal; it is for group messages).
pub fn resolve_attachment_bytes(
    bot: &BotConfig,
    attachment: &BotInboundAttachment,
    actor: &crate::bots_types::BotActor,
    ports: &AttachmentPorts,
) -> Result<Option<(BotInboundAttachment, Vec<u8>)>, String> {
    if let Some(data_base64) = &attachment.data_base64 {
        let data = base64::engine::general_purpose::STANDARD
            .decode(data_base64)
            .map_err(|e| e.to_string())?;
        return Ok(Some((attachment.clone(), data)));
    }
    if let Some(local_path) = &attachment.local_path {
        let data = std::fs::read(local_path).map_err(|e| e.to_string())?;
        return Ok(Some((attachment.clone(), data)));
    }
    if let Some(adapter) = ports.adapter {
        if let Some(downloaded) = adapter
            .download_attachment(bot, attachment, Some(actor))
            .map_err(|e| e.message)?
        {
            return Ok(Some(downloaded));
        }
    }
    let Some(url) = &attachment.download_url else { return Ok(None) };
    let data = ports.fetch.fetch(url, &attachment.filename)?;
    Ok(Some((attachment.clone(), data)))
}

/// TS cacheResolvedAttachment.
pub fn cache_resolved_attachment(
    attachment: &BotInboundAttachment,
    bot_id: &str,
    provider_message_id: Option<&str>,
    data: &[u8],
    ports: &AttachmentPorts,
) -> Result<BotInboundAttachment, String> {
    let path = build_attachment_cache_path(
        &(ports.cache_root)()?,
        bot_id,
        provider_message_id,
        attachment,
        (ports.now)(),
    );
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, data).map_err(|e| e.to_string())?;
    let mut cached = attachment.clone();
    cached.local_path = Some(path.to_string_lossy().to_string());
    cached.size_bytes = Some(data.len() as f64);
    Ok(cached)
}

/// TS prepareBotMessageContent.
pub fn prepare_message_content(
    bot: &BotConfig,
    message: &BotInboundMessage,
    locale: Option<&str>,
    ports: &AttachmentPorts,
) -> Result<PreparedBotMessageContent, String> {
    let is_group = message.actor.chat_type == "group";
    let attachments = message.attachments.as_deref().unwrap_or(&[]);
    if is_group && attachments.len() > BOT_MAX_ATTACHMENTS_PER_MESSAGE {
        return Err(if locale == Some("en-US") {
            "Attach at most 4 files per message.".to_string()
        } else {
            "每条消息最多提交 4 个附件，请拆分后发送。".to_string()
        });
    }
    let mut zcode_attachments: Vec<Value> = vec![];
    let mut file_lines: Vec<String> = vec![];
    for raw in attachments.iter().take(BOT_MAX_ATTACHMENTS_PER_MESSAGE) {
        let resolved = resolve_attachment_bytes(bot, raw, &message.actor, ports)?;
        let Some((_, data)) = resolved else {
            if is_group {
                return Err("attachment download failed".to_string());
            }
            file_lines.push(format!(
                "附件：{} ({}, {})，未能下载。",
                raw.filename,
                raw.mime_type,
                format_attachment_size(raw.size_bytes)
            ));
            continue;
        };
        if data.len() > BOT_MAX_ATTACHMENT_SIZE_BYTES {
            return Err(format!("{} exceeds 5MB.", raw.filename));
        }
        let cached = cache_resolved_attachment(
            raw,
            &bot.id,
            message.actor.provider_message_id.as_deref(),
            &data,
            ports,
        )?;
        let data_base64 = base64::engine::general_purpose::STANDARD.encode(&data);
        let local_path = cached.local_path.clone().unwrap_or_default();
        if is_group {
            let kind = if cached.kind == "image" || cached.kind == "audio" {
                cached.kind.clone()
            } else {
                "file".to_string()
            };
            zcode_attachments.push(json!({
                "kind": kind,
                "filename": cached.filename,
                "mimeType": cached.mime_type,
                "sizeBytes": Value::from(data.len() as u64),
                "dataBase64": data_base64,
                "localPath": local_path,
            }));
            continue;
        }
        if cached.kind == "image" || cached.kind == "audio" {
            zcode_attachments.push(json!({
                "kind": cached.kind,
                "filename": cached.filename,
                "mimeType": cached.mime_type,
                "sizeBytes": Value::from(data.len() as u64),
                "dataBase64": data_base64,
                "localPath": local_path,
            }));
            let label = if cached.kind == "image" { "图片" } else { "音频" };
            file_lines.push(format!(
                "附件：{} ({}, {})，已作为{label}输入提供，并保存到：{}。如需读取附件，请直接使用这个本地路径，不要下载或访问临时/远程 URL。",
                cached.filename,
                cached.mime_type,
                format_attachment_size(cached.size_bytes),
                local_path,
            ));
            continue;
        }
        file_lines.push(format!(
            "附件：{} ({}, {})，已保存到：{}",
            cached.filename,
            cached.mime_type,
            format_attachment_size(cached.size_bytes),
            local_path,
        ));
    }
    let trimmed = message.text.trim();
    let base_content = if !trimmed.is_empty() {
        trimmed.to_string()
    } else if !attachments.is_empty() {
        msg("attachmentOnlyPrompt", &[])
    } else {
        String::new()
    };
    let content = std::iter::once(base_content)
        .chain(file_lines)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    Ok(PreparedBotMessageContent { content, zcode_attachments })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots_providers::{BotProviderTestResult, ProviderError};
    use crate::bots_types::BotOutboundMessage;
    use std::sync::Mutex;

    fn bot() -> BotConfig {
        serde_json::from_value(json!({
            "id": "b1", "name": "n", "provider": "feishu", "enabled": true,
            "allowedWorkspaces": [],
            "allowedCommands": {
                "status": true, "new": true, "workspace": true, "model": true,
                "thoughtLevel": true, "reply": true,
            },
            "currentOptions": {},
            "replyMode": "assistant_changes",
        }))
        .unwrap()
    }

    fn attachment(kind: &str) -> BotInboundAttachment {
        serde_json::from_value(json!({
            "id": "a1", "kind": kind, "filename": "pic.png",
            "mimeType": "image/png", "sizeBytes": 3,
            "dataBase64": base64::engine::general_purpose::STANDARD.encode(b"abc"),
        }))
        .unwrap()
    }

    fn message(chat_type: &str, text: &str, attachments: Vec<BotInboundAttachment>) -> BotInboundMessage {
        serde_json::from_value(json!({
            "botId": "b1",
            "actor": {
                "botId": "b1", "provider": "feishu", "providerUserId": "owner",
                "chatType": chat_type, "providerMessageId": "pm-1",
            },
            "text": text,
            "attachments": attachments,
        }))
        .unwrap()
    }

    struct NoFetch;
    impl AttachmentFetchPort for NoFetch {
        fn fetch(&self, _: &str, _: &str) -> Result<Vec<u8>, String> {
            Err("download x failed: HTTP 404".into())
        }
    }

    fn ports(root: &str) -> (NoFetch, impl Fn() -> Result<String, String> + '_, impl Fn() -> i64) {
        let root = root.to_string();
        (NoFetch, move || Ok(root.clone()), || 1_000)
    }

    struct NoAdapter;
    impl BotProviderAdapter for NoAdapter {
        fn parse_callback(&self, _: &Value) -> Vec<BotInboundMessage> {
            vec![]
        }
        fn test(&self, _: &BotConfig) -> Result<BotProviderTestResult, ProviderError> {
            unimplemented!()
        }
        fn send(
            &self,
            _: &BotConfig,
          _: &BotOutboundMessage,
        ) -> Result<Option<crate::bots_providers::BotCardHandle>, ProviderError> {
            unimplemented!()
        }
    }

    #[test]
    fn sanitize_replaces_forbidden_chars_and_limits_length() {
        assert_eq!(sanitize_attachment_filename(" a/b:c*d?e\"f<g>h|i "), "a_b_c_d_e_f_g_h_i");
        assert_eq!(sanitize_attachment_filename("  "), "attachment");
        assert_eq!(sanitize_attachment_filename("x").as_str(), "x");
        let long = "y".repeat(200);
        assert_eq!(sanitize_attachment_filename(&long).len(), 160);
        // Control characters below 0x20 are replaced.
        assert_eq!(sanitize_attachment_filename("a\u{1f}b"), "a_b");
    }

    #[test]
    fn format_attachment_size_matches_js() {
        assert_eq!(format_attachment_size(None), "unknown size");
        assert_eq!(format_attachment_size(Some(0.0)), "unknown size");
        assert_eq!(format_attachment_size(Some(-5.0)), "unknown size");
        assert_eq!(format_attachment_size(Some(500.0)), "500B");
        assert_eq!(format_attachment_size(Some(1024.0)), "1KB");
        // Math.ceil(1025/1024) = 2.
        assert_eq!(format_attachment_size(Some(1025.0)), "2KB");
        assert_eq!(format_attachment_size(Some(1_048_576.0)), "1.0MB");
        assert_eq!(format_attachment_size(Some(2_621_440.0)), "2.5MB");
    }

    #[test]
    fn rejected_reason_maps_download_and_size_errors() {
        assert_eq!(
            format_attachment_rejected_reason("pic.png exceeds 5MB."),
            msg("attachmentTooLarge", &[])
        );
        assert_eq!(
            format_attachment_rejected_reason("attachment download failed"),
            msg("attachmentDownloadUnavailable", &[])
        );
        assert_eq!(
            format_attachment_rejected_reason("download pic.png failed: HTTP 403"),
            msg("attachmentDownloadUnavailable", &[])
        );
        assert_eq!(
            format_attachment_rejected_reason("download pic.png timed out."),
            msg("attachmentDownloadUnavailable", &[])
        );
        assert_eq!(format_attachment_rejected_reason("weird"), "weird");
    }

    #[test]
    fn cache_path_is_deterministic_and_sanitized() {
        let a = attachment("image");
        let p1 = build_attachment_cache_path("/cfg", "b1", Some("pm-1"), &a, 1000);
        let p2 = build_attachment_cache_path("/cfg", "b1", Some("pm-1"), &a, 1000);
        assert_eq!(p1, p2);
        let s = p1.to_string_lossy().to_string();
        assert!(s.starts_with("/cfg/bot-attachments/b1/pm-1/"));
        assert!(s.ends_with("-pic.png"));
        // Missing provider message id falls back to message-{now}.
        let p3 = build_attachment_cache_path("/cfg", "b1", None, &a, 42);
        assert!(p3.to_string_lossy().contains("/message-42/"));
        // Different attachment id -> different digest prefix.
        let mut b = a.clone();
        b.id = "a2".into();
        let p4 = build_attachment_cache_path("/cfg", "b1", Some("pm-1"), &b, 1000);
        assert_ne!(p1.file_name(), p4.file_name());
    }

    #[test]
    fn private_image_attachment_becomes_zcode_input_with_local_path() {
        let dir = tempfile::tempdir().unwrap();
        let (fetch, root, now) = ports(dir.path().to_str().unwrap());
        let adapter: Arc<dyn BotProviderAdapter + Send + Sync> = Arc::new(NoAdapter);
        let p = AttachmentPorts { adapter: Some(&adapter), fetch: &fetch, cache_root: &root, now: &now };
        let m = message("private", "look", vec![attachment("image")]);
        let out = prepare_message_content(&bot(), &m, None, &p).unwrap();
        assert_eq!(out.zcode_attachments.len(), 1);
        let za = &out.zcode_attachments[0];
        assert_eq!(za["kind"], "image");
        let local_path = za["localPath"].as_str().unwrap();
        assert!(std::path::Path::new(local_path).exists());
        assert_eq!(std::fs::read(local_path).unwrap(), b"abc");
        assert!(out.content.starts_with("look\n\n附件：pic.png (image/png, 3B)，已作为图片输入提供"));
        assert!(out.content.contains(local_path));
    }

    #[test]
    fn group_attachment_kind_maps_non_media_to_file() {
        let dir = tempfile::tempdir().unwrap();
        let (fetch, root, now) = ports(dir.path().to_str().unwrap());
        let adapter: Arc<dyn BotProviderAdapter + Send + Sync> = Arc::new(NoAdapter);
        let p = AttachmentPorts { adapter: Some(&adapter), fetch: &fetch, cache_root: &root, now: &now };
        let mut a = attachment("document");
        a.mime_type = "application/pdf".into();
        a.filename = "doc.pdf".into();
        let m = message("group", "", vec![a]);
        let out = prepare_message_content(&bot(), &m, None, &p).unwrap();
        assert_eq!(out.zcode_attachments[0]["kind"], "file");
        // Group inputs only register; no prompt file lines.
        assert_eq!(out.content, msg("attachmentOnlyPrompt", &[]));
    }

    #[test]
    fn group_limits_and_failures_are_fatal_private_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let (fetch, root, now) = ports(dir.path().to_str().unwrap());
        let adapter: Arc<dyn BotProviderAdapter + Send + Sync> = Arc::new(NoAdapter);
        let p = AttachmentPorts { adapter: Some(&adapter), fetch: &fetch, cache_root: &root, now: &now };
        // >4 attachments in a group.
        let many = vec![attachment("image"); 5];
        let m = message("group", "x", many);
        let err = prepare_message_content(&bot(), &m, None, &p).unwrap_err();
        assert!(err.contains("最多提交 4 个附件"));
        let err_en = prepare_message_content(&bot(), &m, Some("en-US"), &p).unwrap_err();
        assert_eq!(err_en, "Attach at most 4 files per message.");
        // Oversize.
        let mut big = attachment("file");
        big.data_base64 = Some(base64::engine::general_purpose::STANDARD.encode(vec![0u8; BOT_MAX_ATTACHMENT_SIZE_BYTES + 1]));
        let m = message("private", "x", vec![big]);
        let err = prepare_message_content(&bot(), &m, None, &p).unwrap_err();
        assert!(err.contains("exceeds 5MB"));
        // Unresolvable: group is fatal, private degrades to a note.
        let mut lost = attachment("file");
        lost.data_base64 = None;
        let m = message("group", "x", vec![lost.clone()]);
        assert_eq!(
            prepare_message_content(&bot(), &m, None, &p).unwrap_err(),
            "attachment download failed"
        );
        let m = message("private", "hi", vec![lost]);
        let out = prepare_message_content(&bot(), &m, None, &p).unwrap();
        assert!(out.content.contains("未能下载。"));
        assert!(out.zcode_attachments.is_empty());
    }
}
