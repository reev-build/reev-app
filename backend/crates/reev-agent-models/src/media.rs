//! Attachment markers in user text -> provider content blocks. The engine writes
//! `[Attachment (image|video|pdf): <name> ref=<uri>]` (or `<absolute path>` with no ref) and leaves the bytes to us.
//! A host-supplied `MediaResolver` maps a ref to bytes; `LocalResolver` already handles `data:` URIs and absolute paths.
//! Output is deterministic (same ref, same bytes, same block) so the cached prompt prefix stays byte-stable.
//! Anything that cannot be sent (too big, unreadable, model without vision, pdf/video unsupported) becomes a short
//! text note in the same place, so the turn still runs and the model can tell the user.
use crate::types::ApiType;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde_json::{json, Value};
use std::sync::Arc;

pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_PDF_BYTES: usize = 20 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind { Image, Video, Pdf }
impl Kind {
    pub fn as_str(self) -> &'static str { match self { Kind::Image => "image", Kind::Video => "video", Kind::Pdf => "pdf" } }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marker { pub kind: Kind, pub name: String, pub reference: Option<String> }

/// `^\[Attachment \((image|video|pdf)\): (.+?)(?: ref=(\S+))?\]$`
pub fn parse_marker(text: &str) -> Option<Marker> {
    let t = text.trim();
    let rest = t.strip_prefix("[Attachment (")?;
    let (k, rest) = rest.split_once("): ")?;
    let kind = match k { "image" => Kind::Image, "video" => Kind::Video, "pdf" => Kind::Pdf, _ => return None };
    let body = rest.strip_suffix(']')?;
    if body.is_empty() || body.contains('\n') { return None; }
    if let Some(i) = body.rfind(" ref=") {
        let r = &body[i + 5..];
        if !r.is_empty() && !r.contains(char::is_whitespace) && i > 0 {
            return Some(Marker { kind, name: body[..i].to_string(), reference: Some(r.to_string()) });
        }
    }
    let reference = body.starts_with('/').then(|| body.to_string());
    Some(Marker { kind, name: body.to_string(), reference })
}

pub struct Media { pub bytes: Vec<u8>, pub mime: String }
impl std::fmt::Debug for Media {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "Media({}, {} bytes)", self.mime, self.bytes.len()) }
}

pub trait MediaResolver: Send + Sync {
    fn resolve(&self, reference: &str, max_bytes: usize) -> Result<Media, String>;
}

/// `data:` URIs and absolute file paths; any other scheme goes to `inner` (the host's artifact store).
#[derive(Default)]
pub struct LocalResolver { pub inner: Option<Arc<dyn MediaResolver>> }

pub fn sniff_mime(bytes: &[u8], name: &str) -> String {
    let b = bytes;
    let m = if b.starts_with(&[0x89, b'P', b'N', b'G']) { "image/png" }
        else if b.starts_with(&[0xFF, 0xD8, 0xFF]) { "image/jpeg" }
        else if b.starts_with(b"GIF8") { "image/gif" }
        else if b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" { "image/webp" }
        else if b.starts_with(b"%PDF") { "application/pdf" }
        else if b.len() > 12 && &b[4..8] == b"ftyp" { "video/mp4" }
        else {
            match name.rsplit('.').next().map(|e| e.to_lowercase()).as_deref() {
                Some("png") => "image/png", Some("jpg") | Some("jpeg") => "image/jpeg", Some("gif") => "image/gif", Some("webp") => "image/webp",
                Some("pdf") => "application/pdf", Some("mp4") => "video/mp4", Some("webm") => "video/webm", _ => "application/octet-stream",
            }
        };
    m.into()
}

fn pct_decode(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        if b[i] == b'%' && i + 3 <= b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) { out.push(v); i += 3; continue; }
        }
        out.push(b[i]); i += 1;
    }
    out
}

impl MediaResolver for LocalResolver {
    fn resolve(&self, r: &str, max: usize) -> Result<Media, String> {
        if let Some(d) = r.strip_prefix("data:") {
            let (head, data) = d.split_once(',').ok_or("malformed data URL")?;
            // refuse before decoding a huge payload
            if data.len() / 4 * 3 > max + 3 { return Err(format!("larger than {} MB", max / 1024 / 1024)); }
            let (bytes, is64) = if head.ends_with(";base64") { (B64.decode(data.trim()).map_err(|_| "bad base64 in data URL".to_string())?, true) } else { (pct_decode(data), false) };
            let _ = is64;
            if bytes.len() > max { return Err(format!("larger than {} MB", max / 1024 / 1024)); }
            let declared = head.split(';').next().unwrap_or("");
            // trust the bytes; a declared image/pdf type is only believed when the magic bytes agree
            let sniffed = sniff_mime(&bytes, "");
            let mime = if sniffed != "application/octet-stream" { sniffed }
                else if declared.contains('/') && !declared.starts_with("image/") && declared != "application/pdf" { declared.to_string() }
                else { sniffed };
            return Ok(Media { bytes, mime });
        }
        if r.starts_with('/') {
            let meta = std::fs::metadata(r).map_err(|e| format!("cannot read file ({})", e.kind()))?;
            if !meta.is_file() { return Err("not a file".into()); }
            if meta.len() as usize > max { return Err(format!("larger than {} MB", max / 1024 / 1024)); }
            let bytes = std::fs::read(r).map_err(|e| format!("cannot read file ({})", e.kind()))?;
            let mime = sniff_mime(&bytes, r);
            return Ok(Media { bytes, mime });
        }
        match &self.inner {
            Some(h) => h.resolve(r, max),
            None => Err("no resolver for this attachment reference".into()),
        }
    }
}

/// What the target model can take.
#[derive(Debug, Clone, Copy)]
pub struct MediaCaps { pub image: bool, pub pdf: bool, pub video: bool }

/// Native PDF input only on first-party APIs that document it; compatible gateways get a note instead.
pub fn caps_for(api: ApiType, base_url: &str, supports_image: bool) -> MediaCaps {
    let first_party = base_url.contains("api.anthropic.com") || base_url.contains("api.openai.com");
    let _ = api;
    MediaCaps { image: supports_image, pdf: first_party, video: false }
}

/// Ruling A4: PDF needs the model's `supportsPdf` flag (missing = unsupported) AND a first-party host. Video stays off (A3).
pub fn caps_for_model(api: ApiType, base_url: &str, supports_image: bool, supports_pdf: Option<bool>) -> MediaCaps {
    let mut c = caps_for(api, base_url, supports_image);
    c.pdf = c.pdf && supports_pdf.unwrap_or(false);
    c
}

fn note(m: &Marker, why: &str) -> Value {
    json!({"type":"text","text":format!("[Attachment ({}): {} was not sent to the model: {}]", m.kind.as_str(), m.name, why)})
}

fn block(api: ApiType, m: &Marker, media: &Media) -> Value {
    let data = B64.encode(&media.bytes);
    match (m.kind, api) {
        (Kind::Pdf, ApiType::AnthropicMessages) => json!({"type":"document","source":{"type":"base64","media_type":"application/pdf","data":data}}),
        (Kind::Pdf, _) => json!({"type":"document","title":m.name,"source":{"type":"base64","media_type":"application/pdf","data":data}}),
        _ => json!({"type":"image","source":{"type":"base64","media_type":media.mime,"data":data}}),
    }
}

/// Replace marker-only user text blocks in Anthropic-shaped wire messages with media blocks (or notes).
/// Returns how many attachments were sent.
pub fn resolve_attachments(wire: &mut [Value], api: ApiType, caps: MediaCaps, r: &dyn MediaResolver) -> usize {
    let mut sent = 0;
    for msg in wire.iter_mut() {
        if msg["role"] != "user" { continue; }
        let Some(blocks) = msg["content"].as_array_mut() else { continue };
        for b in blocks.iter_mut() {
            if b["type"] != "text" { continue; }
            let Some(m) = b["text"].as_str().and_then(parse_marker) else { continue };
            let max = if m.kind == Kind::Pdf { MAX_PDF_BYTES } else { MAX_IMAGE_BYTES };
            let nb = match m.kind {
                Kind::Video if !caps.video => note(&m, "video input is not supported by this provider"),
                Kind::Image if !caps.image => note(&m, "this model cannot read images"),
                Kind::Pdf if !caps.pdf => note(&m, "this provider cannot read PDFs directly"),
                _ => match m.reference.as_deref() {
                    None => note(&m, "no readable location was given"),
                    Some(rf) => match r.resolve(rf, max) {
                        Err(e) => note(&m, &e),
                        Ok(mut media) => {
                            // Ruling A2: images are judged by their bytes; the sniffed type is what gets sent (a host's declared type is not trusted).
                            if m.kind == Kind::Image {
                                if let Some(t) = crate::media_parts::detect_image_media_type(&media.bytes) { media.mime = t.to_string(); }
                            }
                            let ok = match m.kind { Kind::Pdf => media.mime == "application/pdf", _ => ["image/png", "image/jpeg", "image/gif", "image/webp"].contains(&media.mime.as_str()) && crate::media_parts::detect_image_media_type(&media.bytes) == Some(media.mime.as_str()) };
                            if !ok { note(&m, &format!("unsupported file type {}", media.mime)) }
                            else if media.bytes.len() > max { note(&m, &format!("larger than {} MB", max / 1024 / 1024)) }
                            else { sent += 1; block(api, &m, &media) }
                        }
                    },
                },
            };
            *b = nb;
        }
    }
    sent
}
