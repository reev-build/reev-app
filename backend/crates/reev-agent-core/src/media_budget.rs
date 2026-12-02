//! Model-request media budget (port of `runtime/helpers/media-budget.ts`). Pure planner: every media block counts by its
//! encoded request size against one 40 MiB budget; media of the latest real user message is protected (too large -> error),
//! older media is kept newest-first while it fits, the rest is replaced by a text placeholder.
//! The engine's `Message` has no media parts yet (the model contract advertises supportsImage=false), so nothing calls
//! this on the request path until image/video/file parts exist; it is ready and tested for that wiring.
use std::collections::HashSet;

pub const DEFAULT_MODEL_REQUEST_MEDIA_BUDGET_BYTES: usize = 40 * 1024 * 1024;
/// Same code the reference uses for "current attachments too large".
pub const CURRENT_ATTACHMENT_TOO_LARGE: &str = "MEDIA_BUDGET_CURRENT_ATTACHMENT_TOO_LARGE";
pub const OMITTED_NOTE: &str = "[Media omitted from provider request to keep the request body under the configured media budget.]";

#[derive(Debug, Clone, PartialEq)]
pub struct MediaRef {
    pub message_index: usize,
    pub block_index: usize,
    /// byte length of the encoded data URL as sent in the request (0 = not media)
    pub request_bytes: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MediaPlan {
    pub retained: HashSet<(usize, usize)>,
    pub omitted: usize,
    pub projected_bytes: usize,
    pub total_bytes: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurrentAttachmentTooLarge {
    pub max_bytes: usize,
    pub protected_bytes: usize,
    pub total_bytes: usize,
}
impl CurrentAttachmentTooLarge {
    pub fn code(&self) -> &'static str {
        CURRENT_ATTACHMENT_TOO_LARGE
    }
    pub fn message(&self) -> &'static str {
        "Current attachments are too large to send. Remove or compress attachments and try again."
    }
}

/// `latest_user`: index of the latest real user message (None = nothing protected).
pub fn plan(blocks: &[MediaRef], max_bytes: usize, latest_user: Option<usize>) -> Result<MediaPlan, CurrentAttachmentTooLarge> {
    let media: Vec<&MediaRef> = blocks.iter().filter(|b| b.request_bytes > 0).collect();
    let total: usize = media.iter().map(|b| b.request_bytes).sum();
    let key = |b: &MediaRef| (b.message_index, b.block_index);
    if total <= max_bytes {
        return Ok(MediaPlan { retained: media.iter().map(|b| key(b)).collect(), omitted: 0, projected_bytes: total, total_bytes: total });
    }
    let (prot, hist): (Vec<&MediaRef>, Vec<&MediaRef>) = media.iter().partition(|b| Some(b.message_index) == latest_user);
    let prot_bytes: usize = prot.iter().map(|b| b.request_bytes).sum();
    if prot_bytes > max_bytes {
        return Err(CurrentAttachmentTooLarge { max_bytes, protected_bytes: prot_bytes, total_bytes: total });
    }
    let mut retained: HashSet<(usize, usize)> = prot.iter().map(|b| key(b)).collect();
    let mut left = max_bytes - prot_bytes;
    let mut hist = hist;
    hist.sort_by(|a, b| b.message_index.cmp(&a.message_index).then(b.block_index.cmp(&a.block_index)));
    for m in hist {
        // an oversized old block is skipped, a smaller older one may still fit
        if m.request_bytes > left {
            continue;
        }
        retained.insert(key(m));
        left -= m.request_bytes;
    }
    let projected = max_bytes - left;
    Ok(MediaPlan { omitted: media.len() - retained.len(), retained, projected_bytes: projected, total_bytes: total })
}

// ---------- wire application (Anthropic-shaped internal wire, after marker resolution + tool-result projection) ----------
// Media blocks are `{"type":"image"|"document","source":{"type":"base64","media_type","data"}}`, either top-level in a
// user message or inside a `tool_result.content` array. Size = encoded data-URL length as sent (`data:<mt>;base64,` + data).
// Core `Message` carries markers only (typed MediaBlock lives in the models crate), so the budget runs on the wire there.

use serde_json::{json, Value};

fn media_bytes(b: &Value) -> usize {
    if !matches!(b["type"].as_str(), Some("image" | "document")) {
        return 0;
    }
    let s = &b["source"];
    match (s["media_type"].as_str(), s["data"].as_str()) {
        (Some(mt), Some(d)) if s["type"] == "base64" => "data:".len() + mt.len() + ";base64,".len() + d.len(),
        _ => 0,
    }
}

/// A real user message carries user input: not a tool_result carrier and not the synthetic "Tool result media from ..." message.
fn is_real_user(m: &Value) -> bool {
    if m["role"] != "user" {
        return false;
    }
    let Some(c) = m["content"].as_array() else { return true };
    if c.iter().any(|b| b["type"] == "tool_result") {
        return false;
    }
    !c.iter().any(|b| b["text"].as_str().map_or(false, |t| t.starts_with("Tool result media from")))
}

/// Replace media over the budget by [`OMITTED_NOTE`] text blocks (oldest first, latest real user message protected).
/// Under budget the wire is untouched byte-for-byte (cache-stable). Returns the number of omitted blocks.
pub fn apply_to_wire(wire: &mut [Value], max_bytes: usize) -> Result<usize, CurrentAttachmentTooLarge> {
    // flat block index: top-level blocks keep (msg, idx); tool_result children use idx = (outer + 1) * 10_000 + inner
    let mut refs = vec![];
    for (mi, m) in wire.iter().enumerate() {
        let Some(c) = m["content"].as_array() else { continue };
        for (bi, b) in c.iter().enumerate() {
            let n = media_bytes(b);
            if n > 0 {
                refs.push(MediaRef { message_index: mi, block_index: bi, request_bytes: n });
            }
            if b["type"] == "tool_result" {
                if let Some(inner) = b["content"].as_array() {
                    for (ii, x) in inner.iter().enumerate() {
                        let n = media_bytes(x);
                        if n > 0 {
                            refs.push(MediaRef { message_index: mi, block_index: (bi + 1) * 10_000 + ii, request_bytes: n });
                        }
                    }
                }
            }
        }
    }
    if refs.is_empty() {
        return Ok(0);
    }
    let latest = wire.iter().rposition(is_real_user);
    let p = plan(&refs, max_bytes, latest)?;
    if p.omitted == 0 {
        return Ok(0);
    }
    let note = json!({"type": "text", "text": OMITTED_NOTE});
    for r in refs.iter().filter(|r| !p.retained.contains(&(r.message_index, r.block_index))) {
        let Some(c) = wire[r.message_index]["content"].as_array_mut() else { continue };
        if r.block_index < 10_000 {
            c[r.block_index] = note.clone();
        } else if let Some(inner) = c[r.block_index / 10_000 - 1]["content"].as_array_mut() {
            inner[r.block_index % 10_000] = note.clone();
        }
    }
    Ok(p.omitted)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn r(m: usize, b: usize, n: usize) -> MediaRef {
        MediaRef { message_index: m, block_index: b, request_bytes: n }
    }

    #[test]
    fn under_budget_keeps_everything() {
        let p = plan(&[r(0, 0, 10), r(1, 0, 20), r(2, 1, 0)], 100, Some(1)).unwrap();
        assert_eq!((p.omitted, p.projected_bytes, p.total_bytes, p.retained.len()), (0, 30, 30, 2));
    }

    #[test]
    fn oldest_dropped_first_latest_user_protected() {
        let blocks = [r(0, 0, 40), r(2, 0, 40), r(4, 0, 50), r(4, 1, 30)];
        let p = plan(&blocks, 100, Some(4)).unwrap();
        // protected 80 stays, 20 left: no older block fits
        assert!(p.retained.contains(&(4, 0)) && p.retained.contains(&(4, 1)));
        assert_eq!((p.omitted, p.projected_bytes), (2, 80));
        let p = plan(&blocks, 120, Some(4)).unwrap();
        assert!(p.retained.contains(&(2, 0)) && !p.retained.contains(&(0, 0)), "newest history kept first");
    }

    #[test]
    fn too_large_current_attachments_error_and_zero_budget() {
        let e = plan(&[r(3, 0, 90), r(3, 1, 90)], 100, Some(3)).unwrap_err();
        assert_eq!((e.protected_bytes, e.code()), (180, CURRENT_ATTACHMENT_TOO_LARGE));
        // nothing protected: everything over budget is simply omitted
        let p = plan(&[r(0, 0, 60), r(1, 0, 60)], 100, None).unwrap();
        assert_eq!((p.omitted, p.retained.len()), (1, 1));
        assert!(p.retained.contains(&(1, 0)));
        assert_eq!(DEFAULT_MODEL_REQUEST_MEDIA_BUDGET_BYTES, 41_943_040);
    }

    fn img(n: usize) -> Value {
        json!({"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "A".repeat(n)}})
    }

    #[test]
    fn wire_budget_omits_oldest_keeps_latest_user_and_untouched_under_budget() {
        let per = media_bytes(&img(100));
        let mk = || vec![
            json!({"role": "user", "content": [{"type": "text", "text": "قديم"}, img(100)]}),
            json!({"role": "assistant", "content": [{"type": "tool_use", "id": "t", "name": "x", "input": {}}]}),
            json!({"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t", "content": [img(100)]}]}),
            json!({"role": "user", "content": [{"type": "text", "text": "جديد"}, img(100)]}),
        ];
        let mut w = mk();
        let before = w.clone();
        assert_eq!(apply_to_wire(&mut w, per * 3).unwrap(), 0);
        assert_eq!(w, before);
        let mut w = mk();
        assert_eq!(apply_to_wire(&mut w, per * 2).unwrap(), 1);
        assert_eq!(w[0]["content"][1]["text"], OMITTED_NOTE, "oldest goes first");
        assert_eq!(w[2]["content"][0]["content"][0]["type"], "image");
        let mut w = mk();
        assert_eq!(apply_to_wire(&mut w, per).unwrap(), 2);
        assert_eq!(w[2]["content"][0]["content"][0]["text"], OMITTED_NOTE, "nested tool_result media is replaced in place");
        assert_eq!(w[3]["content"][1]["type"], "image", "latest real user protected");
        let mut w = mk();
        assert!(apply_to_wire(&mut w, per - 1).is_err());
    }
}
