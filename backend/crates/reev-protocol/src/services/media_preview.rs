//! `media-preview` channel: port of the original `media-preview/mediaPreview.ts`.
//! `prepare {path, expectedKind}` validates the format against the shared
//! MEDIA_PREVIEW_FORMATS table, stats the file, and returns an inline base64
//! preparation (the desktop local-url branch needs the main-process media
//! authorizer, which the hub does not have; files over 8 MiB fail like the
//! original's no-authorizer path). `refreshPlaybackUrl`/`release` are
//! authorizer-only in the original and return "not available" here.
use super::{svc_err, Service, SvcResult};
use base64::Engine;
use serde_json::{json, Value};
use std::path::Path;

const INLINE_MAX_BYTES: u64 = 8 * 1024 * 1024;

fn merr(msg: String) -> (String, String) {
    svc_err("fault.mediaPreview.failed", &msg)
}

/// Original shared `MEDIA_PREVIEW_FORMATS` (media-preview.ts).
const FORMATS: &[(&str, &str, &str)] = &[
    (".mp4", "video", "video/mp4"),
    (".mov", "video", "video/quicktime"),
    (".webm", "video", "video/webm"),
    (".m4v", "video", "video/x-m4v"),
    (".mp3", "audio", "audio/mpeg"),
    (".wav", "audio", "audio/wav"),
    (".m4a", "audio", "audio/mp4"),
    (".ogg", "audio", "audio/ogg"),
    (".opus", "audio", "audio/opus"),
    (".flac", "audio", "audio/flac"),
    (".weba", "audio", "audio/webm"),
];

fn get_media_preview_format(path: &str) -> Option<(&'static str, &'static str)> {
    let normalized = path.replace('\\', "/").to_lowercase();
    FORMATS
        .iter()
        .find(|(ext, _, _)| normalized.ends_with(ext))
        .map(|(_, kind, media_type)| (*kind, *media_type))
}

pub struct MediaPreviewService;

impl Default for MediaPreviewService {
    fn default() -> Self {
        Self::new()
    }
}

impl MediaPreviewService {
    pub fn new() -> Self {
        Self
    }
}

impl Service for MediaPreviewService {
    fn channel(&self) -> &'static str {
        "media-preview"
    }

    fn commands(&self) -> &'static [&'static str] {
        &["prepare", "refreshPlaybackUrl", "release"]
    }

    fn call(&self, cmd: &str, p: Value) -> SvcResult {
        match cmd {
            "prepare" => {
                let o = p.as_object().ok_or_else(|| merr("params".into()))?;
                let path = o
                    .get("path")
                    .and_then(Value::as_str)
                    .ok_or_else(|| merr("path".into()))?;
                let expected_kind = o
                    .get("expectedKind")
                    .and_then(Value::as_str)
                    .ok_or_else(|| merr("expectedKind".into()))?;
                (|| -> Result<Value, String> {
                    let (kind, media_type) = get_media_preview_format(path)
                        .filter(|(kind, _)| *kind == expected_kind)
                        .ok_or_else(|| format!("Unsupported media preview format: {path}"))?;
                    let _ = kind;
                    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
                    if !meta.is_file() {
                        return Err(format!("Path is not a media file: {path}"));
                    }
                    let size = meta.len();
                    if size > INLINE_MAX_BYTES {
                        return Err(format!("Media file is too large for inline preview: {path}"));
                    }
                    let data = std::fs::read(path).map_err(|e| e.to_string())?;
                    let _ = Path::new(path);
                    Ok(json!({
                        "kind": "inline",
                        "dataBase64": base64::engine::general_purpose::STANDARD.encode(&data),
                        "mediaType": media_type,
                        "path": path,
                        "size": size,
                    }))
                })()
                .map_err(merr)
            }
            // Authorizer-only in the original; no local-url branch in the hub.
            "refreshPlaybackUrl" | "release" => Err(merr(format!(
                "media-preview/{cmd} is not available without the desktop media authorizer"
            ))),
            _ => Err(merr(format!("unknown command {cmd}"))),
        }
    }
}
