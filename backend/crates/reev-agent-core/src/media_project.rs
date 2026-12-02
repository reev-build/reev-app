//! Tool-returned images (`ToolRuntime::output_media`, js `meta.images`) -> validated [`ToolImage`]s.
//! Each item must be `{base64, mimeType}`: raw standard-alphabet base64 (a data URL is refused), decoding to a real image
//! (type sniffed from the bytes; the claimed mimeType is ignored) of at most 5 MiB. Rejects become one-line notes the
//! engine appends to the result text, so the model knows an image was dropped.
use crate::types::ToolImage;
use serde_json::Value;

pub const MAX_TOOL_IMAGE_BYTES: usize = 5 * 1024 * 1024;
/// Rough request cost of one image, for the microcompact / context estimates.
pub const IMAGE_TOKENS: usize = 1500;

fn val(c: u8) -> Option<u8> {
    match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// Decoded byte length of a strict standard base64 string (padding required, no whitespace), or None if malformed.
pub fn base64_len(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    if b.is_empty() || b.len() % 4 != 0 {
        return None;
    }
    let pad = b.iter().rev().take_while(|&&c| c == b'=').count();
    if pad > 2 || !b[..b.len() - pad].iter().all(|&c| val(c).is_some()) {
        return None;
    }
    Some(b.len() / 4 * 3 - pad)
}

/// First `n` decoded bytes (n <= 12 is enough for sniffing).
fn head(s: &str, n: usize) -> Vec<u8> {
    let mut out = vec![];
    for q in s.as_bytes().chunks(4) {
        let v: Vec<u8> = q.iter().take_while(|&&c| c != b'=').filter_map(|&c| val(c)).collect();
        if v.len() >= 2 {
            out.push(v[0] << 2 | v[1] >> 4);
        }
        if v.len() >= 3 {
            out.push(v[1] << 4 | v[2] >> 2);
        }
        if v.len() >= 4 {
            out.push(v[2] << 6 | v[3]);
        }
        if out.len() >= n {
            break;
        }
    }
    out
}

pub fn sniff_image(b: &[u8]) -> Option<&'static str> {
    if b.len() >= 4 && b[..4] == [0x89, 0x50, 0x4e, 0x47] {
        return Some("image/png");
    }
    if b.len() >= 3 && b[..3] == [0xff, 0xd8, 0xff] {
        return Some("image/jpeg");
    }
    if b.len() >= 3 && &b[..3] == b"GIF" {
        return Some("image/gif");
    }
    if b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    None
}

/// Validate raw items. Returns the accepted images (order kept) and one note per rejected item.
pub fn project_images(items: Vec<Value>) -> (Vec<ToolImage>, Vec<String>) {
    let (mut ok, mut notes) = (vec![], vec![]);
    for (i, it) in items.iter().enumerate() {
        let n = i + 1;
        let (Some(b64), Some(_mt)) = (it["base64"].as_str(), it["mimeType"].as_str()) else {
            notes.push(format!("[image {n} omitted: expected {{base64, mimeType}}]"));
            continue;
        };
        if b64.starts_with("data:") {
            notes.push(format!("[image {n} omitted: base64 must be raw, not a data URL]"));
            continue;
        }
        let Some(len) = base64_len(b64) else {
            notes.push(format!("[image {n} omitted: invalid base64]"));
            continue;
        };
        if len > MAX_TOOL_IMAGE_BYTES {
            notes.push(format!("[image {n} omitted: larger than {} MB]", MAX_TOOL_IMAGE_BYTES / 1024 / 1024));
            continue;
        }
        let Some(mt) = sniff_image(&head(b64, 12)) else {
            notes.push(format!("[image {n} omitted: not a PNG, JPEG, GIF or WebP image]"));
            continue;
        };
        ok.push(ToolImage { media_type: mt.into(), base64: b64.into() });
    }
    (ok, notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

    #[test]
    fn accepts_a_real_png_and_sniffs_over_the_claimed_type() {
        let (ok, notes) = project_images(vec![json!({"base64": PNG, "mimeType": "image/jpeg"})]);
        assert!(notes.is_empty());
        assert_eq!(ok[0].media_type, "image/png");
        assert_eq!(base64_len(PNG), Some(70));
    }

    #[test]
    fn rejects_data_urls_bad_base64_non_images_and_bad_shapes() {
        let (ok, notes) = project_images(vec![
            json!({"base64": format!("data:image/png;base64,{PNG}"), "mimeType": "image/png"}),
            json!({"base64": "###", "mimeType": "image/png"}),
            json!({"base64": "aGVsbG8gd29ybGQh", "mimeType": "image/png"}),
            json!({"base64": PNG}),
            json!({"base64": PNG, "mimeType": "image/png"}),
        ]);
        assert_eq!(ok.len(), 1);
        assert_eq!(notes.len(), 4, "{notes:?}");
        assert!(notes[0].contains("data URL") && notes[1].contains("invalid") && notes[2].contains("not a PNG") && notes[3].contains("expected"));
    }

    #[test]
    fn size_cap_is_5_mib_of_decoded_bytes() {
        let big = format!("iVBORw0K{}", "A".repeat((MAX_TOOL_IMAGE_BYTES / 3 + 1) * 4));
        let (ok, notes) = project_images(vec![json!({"base64": big, "mimeType": "image/png"})]);
        assert!(ok.is_empty() && notes[0].contains("larger"), "{notes:?}");
    }
}
