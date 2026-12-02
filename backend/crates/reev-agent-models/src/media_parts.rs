//! Typed media parts and their projection onto the provider boundary.
//!
//! Port of the TypeScript reference (`contracts/src/model/{index,media-policy,image-media}.ts`,
//! `adapters/src/model/{transform,media-transform-policy,tool-result-media-projection}.ts`).
//! Markers in user text stay the ingestion path (`media.rs`); the typed `MediaBlock` lives only inside this crate and is
//! projected onto the Anthropic-shaped internal wire (which `openai.rs` maps to Chat / Responses).
//!
//! Deliberate differences from the reference (all rulings recorded in REPORT.md, overlay 34):
//! * images are sniffed from their bytes at ingestion; the sniffed type is sent, a non-image is refused (the TS trusts `mediaType`);
//! * video is gated and becomes a text note, never a wire part (the SDK patch that maps video/* is not in the export);
//! * PDFs need the model's `supportsPdf` flag AND a first-party host (flag missing = unsupported);
//! * `detail` is carried and ignored, like `transform.ts`;
//! * the CUA `image_ref` pairing / fail-closed rule is NOT ported (its detector module is not in the export);
//! * a non-PDF `file` block with data has no known wire shape here and degrades to its placeholder text.
use crate::types::ApiType;
use serde_json::{json, Value};

pub const EMPTY_USER_CONTENT_FALLBACK: &str = "[empty message]";
const TOOL_RESULT_MEDIA_INTRO_PREFIX: &str = "Tool result media from";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AttachmentRef { pub placeholder: Option<String> }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detail { Auto, Low, High, Original }

#[derive(Debug, Clone, PartialEq)]
pub enum MediaBlock {
    Text(String),
    Reasoning(String),
    Image { media_type: String, data_url: String, detail: Option<Detail>, source: Option<AttachmentRef> },
    Video { media_type: String, data_url: String, source: Option<AttachmentRef> },
    File { media_type: String, name: Option<String>, uri: Option<String>, data_url: Option<String>, text: Option<String>, source: Option<AttachmentRef> },
    ResourceLink { uri: String, name: Option<String>, title: Option<String> },
}

impl MediaBlock {
    pub fn image(media_type: &str, data_url: &str) -> Self { Self::Image { media_type: media_type.into(), data_url: data_url.into(), detail: None, source: None } }
    pub fn video(media_type: &str, data_url: &str) -> Self { Self::Video { media_type: media_type.into(), data_url: data_url.into(), source: None } }
    pub fn file(media_type: &str, name: Option<&str>, data_url: Option<&str>) -> Self {
        Self::File { media_type: media_type.into(), name: name.map(String::from), uri: None, data_url: data_url.map(String::from), text: None, source: None }
    }
}

/// Per-model input capabilities. `None` for a flag means "not declared" = unsupported (JS falsy).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InputFormat { pub text: Option<bool>, pub image: Option<bool>, pub video: Option<bool>, pub audio: Option<bool>, pub pdf: Option<bool> }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderKind { Openai, Anthropic, OpenaiCompatible, GoogleLive, Gateway, Custom }

#[derive(Debug, Clone, Default)]
pub struct MediaPolicy {
    pub strip_media: bool,
    /// `None` = ungated (as in the reference).
    pub input_format: Option<InputFormat>,
    pub provider_kind: Option<ProviderKind>,
    pub api_format: Option<ApiType>,
    /// PDF needs a first-party host on top of the model flag. Only consulted when `input_format` is set.
    pub pdf_host_ok: bool,
}

impl MediaPolicy {
    /// Policy for one request: model flags from the rule, first-party check from the endpoint base URL.
    pub fn for_endpoint(api: ApiType, base_url: &str, supports_image: bool, supports_pdf: Option<bool>, supports_video: Option<bool>) -> Self {
        MediaPolicy {
            strip_media: false,
            input_format: Some(InputFormat { text: Some(true), image: Some(supports_image), video: supports_video, audio: None, pdf: supports_pdf }),
            provider_kind: None,
            api_format: Some(api),
            pdf_host_ok: is_first_party(base_url),
        }
    }
}

pub fn is_first_party(base_url: &str) -> bool { base_url.contains("api.anthropic.com") || base_url.contains("api.openai.com") }

// ---------- text rendering (contracts index.ts) ----------

fn attachment_placeholder(prefix: &str, media_type: &str, name: Option<&str>) -> String {
    match name { Some(n) if !n.is_empty() => format!("[{prefix} {media_type}: {n}]"), _ => format!("[{prefix} {media_type}]") }
}

pub fn block_to_text(b: &MediaBlock) -> String {
    match b {
        MediaBlock::Text(t) => t.clone(),
        MediaBlock::Reasoning(_) => String::new(),
        MediaBlock::Image { media_type, source, .. } | MediaBlock::Video { media_type, source, .. } =>
            attachment_placeholder("Attached", media_type, source.as_ref().and_then(|s| s.placeholder.as_deref())),
        MediaBlock::File { media_type, name, text, source, .. } => {
            if let Some(t) = text { if !t.is_empty() { return t.clone(); } }
            let n = name.as_deref().or(source.as_ref().and_then(|s| s.placeholder.as_deref()));
            attachment_placeholder("Attached", media_type, n)
        }
        MediaBlock::ResourceLink { uri, name, title } => format!("[Resource: {}]", title.as_deref().or(name.as_deref()).unwrap_or(uri)),
    }
}

/// Non-empty block texts joined by a blank line.
pub fn content_to_text(blocks: &[MediaBlock]) -> String {
    blocks.iter().map(block_to_text).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n")
}

// ---------- data URLs and image sniffing ----------

/// `dataUrlToDataContent`: `data:<type>[;param]*;base64,<payload>` -> (lowercased type, payload). Payload is not validated.
pub fn data_url_to_data(url: &str) -> Option<(String, String)> {
    let comma = url.find(',')?;
    if !url.get(..5)?.eq_ignore_ascii_case("data:") { return None; }
    let mut parts = url[5..comma].split(';');
    let media_type = parts.next()?.trim();
    let rest: Vec<&str> = parts.collect();
    if !rest.last()?.trim().eq_ignore_ascii_case("base64") || media_type.is_empty() { return None; }
    let data = &url[comma + 1..];
    if data.is_empty() { return None; }
    Some((media_type.to_lowercase(), data.to_string()))
}

pub fn detect_image_media_type(b: &[u8]) -> Option<&'static str> {
    if b.len() >= 4 && b[0] == 0x89 && b[1] == 0x50 && b[2] == 0x4e && b[3] == 0x47 { return Some("image/png"); }
    if b.len() >= 3 && b[0] == 0xff && b[1] == 0xd8 && b[2] == 0xff { return Some("image/jpeg"); }
    if b.len() >= 3 && b[0] == 0x47 && b[1] == 0x49 && b[2] == 0x46 { return Some("image/gif"); }
    if b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" { return Some("image/webp"); }
    None
}

pub fn normalize_image_media_type(v: &str) -> String { let l = v.to_lowercase(); if l == "image/jpg" { "image/jpeg".into() } else { l } }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedImageDataUrl { pub base64: String, pub data_url: String, pub media_type: String }

fn valid_base64_payload(v: &str) -> bool {
    if v.len() % 4 == 1 { return false; }
    let t = v.trim_end_matches('=');
    v.len() - t.len() <= 2 && !t.is_empty() && t.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'+' || c == b'/')
}

/// `parseImageDataUrl`: strict `data:image/*;base64,...`; whitespace in the payload only with `allow_whitespace`.
pub fn parse_image_data_url(value: &str, allow_whitespace: bool) -> Option<ParsedImageDataUrl> {
    let url = value.trim();
    let rest = url.get(..5).filter(|p| p.eq_ignore_ascii_case("data:")).map(|_| &url[5..])?;
    let (head, payload) = rest.split_once(";base64,")?;
    let lower = head.to_lowercase();
    let sub = lower.strip_prefix("image/")?;
    if sub.is_empty() || !sub.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'+' | b'_' | b'-')) { return None; }
    if payload.is_empty() { return None; }
    let has_ws = payload.chars().any(char::is_whitespace);
    if has_ws && !allow_whitespace { return None; }
    let b64: String = payload.chars().filter(|c| !c.is_whitespace()).collect();
    if !valid_base64_payload(&b64) { return None; }
    let media_type = normalize_image_media_type(head);
    Some(ParsedImageDataUrl { data_url: format!("data:{media_type};base64,{b64}"), base64: b64, media_type })
}

// ---------- capability gating (media-policy.ts) ----------

pub fn is_visible_pdf(b: &MediaBlock) -> bool {
    matches!(b, MediaBlock::File { media_type, data_url: Some(_), text, .. }
        if media_type.split(';').next().unwrap_or("").trim().to_lowercase() == "application/pdf" && text.as_deref().map_or(true, str::is_empty))
}
pub fn is_visible_video(b: &MediaBlock) -> bool {
    match b {
        MediaBlock::Video { .. } => true,
        MediaBlock::File { media_type, data_url: Some(_), .. } => media_type.to_lowercase().starts_with("video/"),
        _ => false,
    }
}

pub fn unsupported_kind(b: &MediaBlock, policy: &MediaPolicy) -> Option<&'static str> {
    let f = policy.input_format?;
    if matches!(b, MediaBlock::Image { .. }) && !f.image.unwrap_or(false) { return Some("image input"); }
    if is_visible_pdf(b) && (!f.pdf.unwrap_or(false) || !policy.pdf_host_ok) { return Some("PDF input"); }
    if is_visible_video(b) && !f.video.unwrap_or(false) { return Some("video input"); }
    None
}

pub fn omitted_text(b: &MediaBlock, kind: &str) -> String {
    let t = content_to_text(std::slice::from_ref(b));
    let t = if t.is_empty() { "[Attached media]".to_string() } else { t };
    format!("{t}\n[Media omitted from provider request because the selected model does not support {kind}.]")
}

pub fn unsupported_input_media_text(b: &MediaBlock, policy: &MediaPolicy) -> Option<String> {
    unsupported_kind(b, policy).map(|k| omitted_text(b, k))
}

// ---------- wire builders (Anthropic-shaped internal wire) ----------

pub fn image_wire(media_type: &str, b64: &str) -> Value { json!({"type":"image","source":{"type":"base64","media_type":media_type,"data":b64}}) }
pub fn document_wire(api: Option<ApiType>, name: Option<&str>, b64: &str) -> Value {
    let mut v = json!({"type":"document","source":{"type":"base64","media_type":"application/pdf","data":b64}});
    if api != Some(ApiType::AnthropicMessages) { if let Some(n) = name.filter(|n| !n.is_empty()) { v["title"] = json!(n); } }
    v
}
fn text_wire(t: impl Into<String>) -> Value { json!({"type":"text","text":t.into()}) }

// ---------- user role (contentBlockToAiSdkUserParts) ----------

pub fn user_blocks(block: &MediaBlock, policy: &MediaPolicy) -> Vec<Value> {
    let placeholder = |b: &MediaBlock| vec![text_wire(content_to_text(std::slice::from_ref(b)))];
    match block {
        MediaBlock::Text(t) => if t.is_empty() { vec![] } else { vec![text_wire(t)] },
        MediaBlock::Reasoning(t) => if t.is_empty() { vec![] } else { vec![text_wire(t)] },
        MediaBlock::Image { media_type, data_url, .. } => {
            if policy.strip_media { return placeholder(block); }
            if let Some(t) = unsupported_input_media_text(block, policy) { return vec![text_wire(t)]; }
            match data_url_to_data(data_url) {
                None => vec![text_wire("ERROR: Image file is empty or corrupted. Inform the user.")],
                Some((_, data)) => vec![image_wire(media_type, &data)],
            }
        }
        MediaBlock::Video { data_url, .. } => {
            if policy.strip_media { return placeholder(block); }
            if let Some(t) = unsupported_input_media_text(block, policy) { return vec![text_wire(t)]; }
            if data_url_to_data(data_url).is_none() { return vec![text_wire("ERROR: Video file is empty or corrupted. Inform the user.")]; }
            // Ruling A3: no wire shape for video; a supported-and-valid video still becomes a note.
            placeholder(block)
        }
        MediaBlock::File { name, data_url, text, .. } => {
            if let Some(t) = text { if !t.is_empty() { return vec![text_wire(t)]; } }
            if policy.strip_media { return placeholder(block); }
            if let Some(t) = unsupported_input_media_text(block, policy) { return vec![text_wire(t)]; }
            match data_url.as_deref().and_then(data_url_to_data) {
                Some((_, data)) if is_visible_pdf(block) => vec![document_wire(policy.api_format, name.as_deref(), &data)],
                _ => placeholder(block),
            }
        }
        MediaBlock::ResourceLink { .. } => placeholder(block),
    }
}

pub fn user_content(blocks: &[MediaBlock], policy: &MediaPolicy) -> Vec<Value> {
    let parts: Vec<Value> = blocks.iter().flat_map(|b| user_blocks(b, policy)).collect();
    if parts.is_empty() { vec![text_wire(EMPTY_USER_CONTENT_FALLBACK)] } else { parts }
}

/// Assistant and system roles never carry media: every media block collapses to its placeholder text.
pub fn assistant_text(blocks: &[MediaBlock]) -> String { content_to_text(blocks) }

// ---------- tool results (tool-result-media-projection.ts + transform.ts) ----------

/// Chat-style providers cannot hold media inside a tool result. Explicit api format wins over the provider kind.
pub fn should_textify_structured_tool_results(policy: &MediaPolicy) -> bool {
    match policy.api_format {
        Some(a) => a == ApiType::OpenAiChat,
        None => matches!(policy.provider_kind, Some(ProviderKind::OpenaiCompatible) | Some(ProviderKind::Gateway)),
    }
}
pub fn tool_result_has_video(blocks: &[MediaBlock]) -> bool { blocks.iter().any(|b| matches!(b, MediaBlock::Video { .. })) }

/// `toStructuredToolResultText`: text-only tool result for textify mode (no CUA pairing; see module docs).
pub fn structured_tool_result_text(blocks: &[MediaBlock], policy: &MediaPolicy) -> String {
    let mapped: Vec<MediaBlock> = blocks.iter().map(|b| match unsupported_input_media_text(b, policy) { Some(t) => MediaBlock::Text(t), None => b.clone() }).collect();
    content_to_text(&mapped)
}

/// Native tool-result parts (`contentBlockToAiSdkToolResultParts`): image-data / file-data -> wire image / document.
pub fn native_tool_result_parts(block: &MediaBlock, policy: &MediaPolicy) -> Vec<Value> {
    match block {
        MediaBlock::Text(t) => if t.is_empty() { vec![] } else { vec![text_wire(t)] },
        MediaBlock::Reasoning(_) => vec![],
        MediaBlock::Image { media_type, data_url, .. } => {
            if let Some(t) = unsupported_input_media_text(block, policy) { return vec![text_wire(t)]; }
            match data_url_to_data(data_url) {
                None => vec![text_wire("ERROR: Image file is empty or corrupted. Inform the user.")],
                Some((_, d)) => vec![image_wire(media_type, &d)],
            }
        }
        MediaBlock::Video { .. } => match unsupported_input_media_text(block, policy) { Some(t) => vec![text_wire(t)], None => vec![] },
        MediaBlock::File { name, data_url, text, .. } => {
            if let Some(t) = text { if !t.is_empty() { return vec![text_wire(t)]; } }
            if let Some(t) = unsupported_input_media_text(block, policy) { return vec![text_wire(t)]; }
            match data_url.as_deref().and_then(data_url_to_data) {
                Some((_, d)) if is_visible_pdf(block) => vec![document_wire(policy.api_format, name.as_deref(), &d)],
                _ => vec![text_wire(content_to_text(std::slice::from_ref(block)))],
            }
        }
        MediaBlock::ResourceLink { .. } => vec![text_wire(content_to_text(std::slice::from_ref(block)))],
    }
}

/// Media of a textified tool result, to be sent as a later user message. Unsupported / undecodable blocks are skipped
/// (their omitted-text already sits in the tool text). Returns empty when there is nothing to defer.
pub fn deferred_media_parts(blocks: &[MediaBlock], policy: &MediaPolicy, tool_name: &str) -> Vec<Value> {
    if policy.strip_media { return vec![]; }
    let mut parts = vec![text_wire(format!("{TOOL_RESULT_MEDIA_INTRO_PREFIX} {tool_name}:"))];
    for b in blocks {
        if unsupported_kind(b, policy).is_some() { continue; }
        match b {
            MediaBlock::Image { media_type, data_url, .. } => if let Some((_, d)) = data_url_to_data(data_url) { parts.push(image_wire(media_type, &d)); },
            MediaBlock::Video { .. } => {} // Ruling A3
            MediaBlock::File { name, data_url, text, .. } => {
                if text.as_deref().map_or(false, |t| !t.is_empty()) { continue; }
                if let (true, Some((_, d))) = (is_visible_pdf(b), data_url.as_deref().and_then(data_url_to_data)) { parts.push(document_wire(policy.api_format, name.as_deref(), &d)); }
            }
            _ => {}
        }
    }
    if parts.len() > 1 { parts } else { vec![] }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ToolOutput {
    /// `isError`: plain text of the content.
    Error(String),
    Text(String),
    /// Wire content array (text / image / document).
    Native(Vec<Value>),
}

/// One tool message: the tool-result output and the user parts deferred after the run of tool messages.
pub fn project_tool_result(content: &[MediaBlock], is_error: bool, policy: &MediaPolicy, tool_name: &str) -> (ToolOutput, Vec<Value>) {
    if is_error { return (ToolOutput::Error(content_to_text(content)), vec![]); }
    let textify = should_textify_structured_tool_results(policy) || tool_result_has_video(content);
    let deferred = if textify { deferred_media_parts(content, policy, tool_name) } else { vec![] };
    if textify { return (ToolOutput::Text(structured_tool_result_text(content, policy)), deferred); }
    if policy.strip_media { return (ToolOutput::Text(content_to_text(content)), vec![]); }
    let parts: Vec<Value> = content.iter().flat_map(|b| native_tool_result_parts(b, policy)).collect();
    if parts.is_empty() { (ToolOutput::Text(content_to_text(content)), vec![]) } else { (ToolOutput::Native(parts), vec![]) }
}

// ---------- wire <-> typed blocks, and the whole-request pass ----------

fn wire_to_block(v: &Value) -> Option<MediaBlock> {
    match v["type"].as_str()? {
        "text" => Some(MediaBlock::Text(v["text"].as_str()?.to_string())),
        "image" if v["source"]["type"] == "base64" => {
            let mt = v["source"]["media_type"].as_str()?;
            Some(MediaBlock::image(mt, &format!("data:{mt};base64,{}", v["source"]["data"].as_str()?)))
        }
        "video" if v["source"]["type"] == "base64" => {
            let mt = v["source"]["media_type"].as_str()?;
            Some(MediaBlock::video(mt, &format!("data:{mt};base64,{}", v["source"]["data"].as_str()?)))
        }
        "document" if v["source"]["type"] == "base64" => {
            let mt = v["source"]["media_type"].as_str().unwrap_or("application/pdf");
            Some(MediaBlock::file(mt, v["title"].as_str(), Some(&format!("data:{mt};base64,{}", v["source"]["data"].as_str()?))))
        }
        _ => None,
    }
}

fn tool_names(wire: &[Value]) -> std::collections::HashMap<String, String> {
    let mut m = std::collections::HashMap::new();
    for msg in wire {
        for b in msg["content"].as_array().into_iter().flatten() {
            if b["type"] == "tool_use" { if let (Some(i), Some(n)) = (b["id"].as_str(), b["name"].as_str()) { m.insert(i.to_string(), n.to_string()); } }
        }
    }
    m
}

fn has_media_wire(b: &Value) -> bool { matches!(b["type"].as_str(), Some("image") | Some("document") | Some("video")) }

/// Whole-request pass over the Anthropic-shaped wire (after marker resolution). Only user messages' `tool_result` blocks whose
/// `content` is an array holding media are touched; strings and text-only arrays are left byte-for-byte alone (cache-stable).
/// Textify mode rewrites the result to text and appends ONE user message after the run, with a
/// "Tool result media from <tool>:" intro per result. Returns how many tool results were changed.
pub fn project_wire(wire: &mut Vec<Value>, policy: &MediaPolicy) -> usize {
    let names = tool_names(wire);
    let mut changed = 0;
    let mut i = 0;
    while i < wire.len() {
        if wire[i]["role"] != "user" { i += 1; continue; }
        let mut deferred: Vec<Value> = vec![];
        if let Some(blocks) = wire[i]["content"].as_array_mut() {
            for b in blocks.iter_mut() {
                if b["type"] != "tool_result" { continue; }
                let Some(arr) = b["content"].as_array() else { continue };
                if !arr.iter().any(has_media_wire) { continue; }
                let typed: Vec<MediaBlock> = arr.iter().map(|x| wire_to_block(x).unwrap_or_else(|| MediaBlock::Text(x["text"].as_str().unwrap_or("").to_string()))).collect();
                let name = b["tool_use_id"].as_str().and_then(|id| names.get(id)).cloned().unwrap_or_else(|| "tool".into());
                let (out, def) = project_tool_result(&typed, b["is_error"] == true, policy, &name);
                b["content"] = match out { ToolOutput::Error(s) | ToolOutput::Text(s) => json!(s), ToolOutput::Native(v) => json!(v) };
                deferred.extend(def);
                changed += 1;
            }
        }
        if !deferred.is_empty() { wire.insert(i + 1, json!({"role":"user","content":deferred})); i += 1; }
        i += 1;
    }
    changed
}
