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
}
