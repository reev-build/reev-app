//! MCP image output normalization, ported from TS `mcp/image-normalization.ts`.
//!
//! An MCP image block whose base64 payload exceeds `MCP_IMAGE_INLINE_BASE64_BYTES` (200 KiB) never
//! reaches the model inline: with an artifact store it is written out and replaced by the
//! reference's "saved instead of being inlined" text; without one it is replaced by the "omitted"
//! text. Message wordings are letter-for-letter.
//!
//! Dropped (desktop-only, documented deviations):
//! - the host-`node_repl` compression branch (`imageProcessorPort`, `HOST_NODE_REPL_*_DIMENSION`,
//!   browser-screenshot `_meta` indices and the "Browser screenshot saved to:" hint): no Node and
//!   no image processor on Android, and the branch only ever runs for the host node_repl server.
//!   Oversized images take the artifact/omitted path, which is what the reference does for every
//!   other MCP server;
//! - the official-CUA frame-reference strip: the reference build we port from stubs
//!   `isOfficialCuaImageRefText` to `false`, so that check is a no-op there;
//! - the dataUrl-JSON artifact fallback (`writeToolResultArtifact`): the host port
//!   (`ArtifactStorePort`) exposes the binary write the reference prefers, which is always taken.

use crate::ports::ArtifactStorePort;
use serde_json::{json, Value};
use std::sync::Arc;

/// TS `MCP_IMAGE_INLINE_BASE64_BYTES`.
pub const MCP_IMAGE_INLINE_BASE64_BYTES: usize = 200 * 1024;
/// TS `MCP_IMAGE_INLINE_RAW_BYTES` (`Math.floor(BASE64 * 3 / 4)`).
pub const MCP_IMAGE_INLINE_RAW_BYTES: usize = MCP_IMAGE_INLINE_BASE64_BYTES * 3 / 4;

/// TS `formatByteSize`: B/KiB/MiB/GiB, one decimal below 10 of a unit (JS `toFixed(1)` ties go up),
/// integer otherwise.
pub fn format_byte_size(bytes: f64) -> String {
    if !bytes.is_finite() || bytes <= 0.0 {
        return "0 B".to_string();
    }
    const UNITS: [&str; 4] = ["B", "KiB", "MiB", "GiB"];
    let mut value = bytes;
    let mut unit = 0usize;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if value >= 10.0 || unit == 0 {
        // Math.round: half away from zero; value is non-negative here.
        format!("{} {}", (value + 0.5).floor() as u64, UNITS[unit])
    } else {
        // Number.prototype.toFixed(1): on an exact tie the larger digit wins.
        let n = ((value * 10.0) + 0.5).floor() / 10.0;
        format!("{n:.1} {}", UNITS[unit])
    }
}

/// TS `asDataUrl`.
pub fn as_data_url(data: &str, mime_type: &str) -> String {
    if data.starts_with("data:") {
        data.to_string()
    } else {
        format!("data:{mime_type};base64,{data}")
    }
}

/// TS `base64PayloadFromMcpImageData`: a `data:` URL contributes only the part after the comma.
pub fn base64_payload_from_mcp_image_data(data: &str) -> &str {
    if !data.starts_with("data:") {
        return data;
    }
    match data.find(',') {
        Some(i) => &data[i + 1..],
        None => data,
    }
}

/// TS `extensionForMimeType`.
pub fn extension_for_mime_type(mime_type: &str) -> &'static str {
    let mime = mime_type.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    match mime.as_str() {
        "image/png" => ".png",
        "image/jpeg" | "image/jpg" => ".jpg",
        "image/gif" => ".gif",
        "image/webp" => ".webp",
        _ => ".bin",
    }
}

/// Node's `Buffer.from(s, "base64")`: bytes outside the alphabet are ignored, padding ends input.
fn base64_decode_lenient(input: &str) -> Vec<u8> {
    let mut table = [255u8; 256];
    for (i, c) in "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".bytes().enumerate() {
        table[c as usize] = i as u8;
    }
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut acc: u32 = 0;
    let mut nbits = 0;
    for &b in input.as_bytes() {
        if b == b'=' {
            break;
        }
        let v = table[b as usize];
        if v == 255 {
            continue; // Node skips whitespace and other non-alphabet bytes
        }
        acc = (acc << 6) | v as u32;
        nbits += 6;
        if nbits >= 8 {
            nbits -= 8;
            out.push((acc >> nbits) as u8);
        }
    }
    out
}

/// Identity fields the artifact write needs (TS `traceFromToolContext` + call context).
pub struct McpIds<'a> {
    pub session_id: &'a str,
    pub tool_call_id: &'a str,
}

/// TS `normalizeMcpToolResultForModel` over the raw `content` blocks of a `tools/call` result.
/// `registered_name` is the full `mcp__<server>__<tool>` name (TS `toolName` on the artifact).
pub fn normalize_blocks(
    blocks: &[Value],
    store: Option<&Arc<dyn ArtifactStorePort>>,
    ids: &McpIds,
    registered_name: &str,
) -> Result<Vec<Value>, String> {
    blocks.iter().map(|b| normalize_block(b, store, ids, registered_name)).collect()
}

fn normalize_block(
    block: &Value,
    store: Option<&Arc<dyn ArtifactStorePort>>,
    ids: &McpIds,
    registered_name: &str,
) -> Result<Value, String> {
    if block.get("type").and_then(Value::as_str) != Some("image") {
        return Ok(block.clone());
    }
    let data = block.get("data").and_then(Value::as_str);
    let mime = block.get("mimeType").and_then(Value::as_str);
    let (Some(data), Some(mime)) = (data, mime) else {
        return Ok(block.clone());
    };
    let payload = base64_payload_from_mcp_image_data(data);
    // base64 is ASCII, so str::len is exactly Buffer.byteLength(payload, "utf8").
    let base64_bytes = payload.len();
    if base64_bytes <= MCP_IMAGE_INLINE_BASE64_BYTES {
        return Ok(block.clone());
    }

    let size = format_byte_size(base64_bytes as f64);
    let limit = format_byte_size(MCP_IMAGE_INLINE_BASE64_BYTES as f64);
    let Some(store) = store else {
        return Ok(json!({
            "type": "text",
            "text": format!(
                "MCP image content omitted: {mime}, base64={size} exceeds inline limit {limit}.\nNo artifact store is configured, so the original image could not be saved."
            ),
        }));
    };

    let content = base64_decode_lenient(payload);
    let artifact = store.write_tool_result_binary_artifact(
        ids.session_id,
        ids.tool_call_id,
        registered_name,
        &content,
        mime,
        "session",
        extension_for_mime_type(mime),
    )?;
    let path = artifact.get("path").and_then(Value::as_str);
    let uri = artifact.get("uri").and_then(Value::as_str).or(path).unwrap_or("");
    Ok(json!({
        "type": "text",
        "text": format!(
            "MCP image content saved instead of being inlined: {mime}, base64={size}, inlineLimit={limit}.\nArtifact: {}\nArtifact URI: {uri}",
            path.unwrap_or(uri)
        ),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn format_byte_size_matches_the_reference_table() {
        assert_eq!(format_byte_size(0.0), "0 B");
        assert_eq!(format_byte_size(-5.0), "0 B");
        assert_eq!(format_byte_size(500.0), "500 B");
        assert_eq!(format_byte_size(1023.0), "1023 B");
        assert_eq!(format_byte_size(1024.0), "1.0 KiB");
        assert_eq!(format_byte_size(1536.0), "1.5 KiB");
        assert_eq!(format_byte_size(2048.0), "2.0 KiB");
        // exact tie at the first decimal: JS toFixed picks the larger digit
        assert_eq!(format_byte_size(2304.0), "2.3 KiB");
        assert_eq!(format_byte_size(10_240.0), "10 KiB");
        assert_eq!(format_byte_size(200.0 * 1024.0), "200 KiB");
        assert_eq!(format_byte_size(5.0 * 1024.0 * 1024.0), "5.0 MiB");
        assert_eq!(format_byte_size(50.0 * 1024.0 * 1024.0), "50 MiB");
        assert_eq!(format_byte_size(3.0 * 1024.0 * 1024.0 * 1024.0), "3.0 GiB");
    }

    #[test]
    fn data_url_helpers_match_the_reference() {
        assert_eq!(base64_payload_from_mcp_image_data("QUJD"), "QUJD");
        assert_eq!(base64_payload_from_mcp_image_data("data:image/png;base64,QUJD"), "QUJD");
        assert_eq!(base64_payload_from_mcp_image_data("data:no-comma"), "data:no-comma");
        assert_eq!(as_data_url("QUJD", "image/png"), "data:image/png;base64,QUJD");
        assert_eq!(as_data_url("data:image/png;base64,QUJD", "image/png"), "data:image/png;base64,QUJD");
        assert_eq!(extension_for_mime_type("image/png"), ".png");
        assert_eq!(extension_for_mime_type("image/jpeg; charset=binary"), ".jpg");
        assert_eq!(extension_for_mime_type("image/jpg"), ".jpg");
        assert_eq!(extension_for_mime_type("image/gif"), ".gif");
        assert_eq!(extension_for_mime_type("image/webp"), ".webp");
        assert_eq!(extension_for_mime_type("application/octet-stream"), ".bin");
    }

    #[test]
    fn lenient_base64_decode_skips_noise_like_node() {
        assert_eq!(base64_decode_lenient("QUJD"), b"ABC");
        assert_eq!(base64_decode_lenient("QU\nJD !!"), b"ABC");
        assert_eq!(base64_decode_lenient("QUJD=="), b"ABC");
        assert_eq!(base64_decode_lenient(""), b"");
    }

    fn image_block(bytes: usize) -> Value {
        json!({"type": "image", "data": "A".repeat(bytes), "mimeType": "image/png"})
    }

    fn ids<'a>() -> McpIds<'a> {
        McpIds { session_id: "s1", tool_call_id: "tc1" }
    }

    #[test]
    fn small_images_and_non_images_pass_through_untouched() {
        let blocks = vec![
            json!({"type": "text", "text": "hi"}),
            image_block(1024),
            json!({"type": "image", "mimeType": "image/png"}), // no data: untouched
            json!({"type": "image", "data": "QUJD"}),           // no mimeType: untouched
        ];
        let out = normalize_blocks(&blocks, None, &ids(), "mcp__s__t").unwrap();
        assert_eq!(out, blocks);
        // exactly at the limit: still inline
        let at_limit = vec![image_block(MCP_IMAGE_INLINE_BASE64_BYTES)];
        let out = normalize_blocks(&at_limit, None, &ids(), "mcp__s__t").unwrap();
        assert_eq!(out, at_limit);
        // a data: URL is counted by payload, prefix excluded
        let prefixed = vec![json!({"type":"image","data":format!("data:image/png;base64,{}","A".repeat(MCP_IMAGE_INLINE_BASE64_BYTES)),"mimeType":"image/png"})];
        let out = normalize_blocks(&prefixed, None, &ids(), "mcp__s__t").unwrap();
        assert_eq!(out, prefixed);
    }

    #[test]
    fn oversized_image_without_store_gets_the_omitted_text() {
        let blocks = vec![image_block(MCP_IMAGE_INLINE_BASE64_BYTES + 1024)];
        let out = normalize_blocks(&blocks, None, &ids(), "mcp__s__t").unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0]["type"], "text");
        assert_eq!(
            out[0]["text"].as_str().unwrap(),
            "MCP image content omitted: image/png, base64=201 KiB exceeds inline limit 200 KiB.\nNo artifact store is configured, so the original image could not be saved."
        );
    }

    struct FakeStore {
        writes: Mutex<Vec<(String, Vec<u8>, String, String)>>,
    }
    impl ArtifactStorePort for FakeStore {
        fn read_tool_result_artifact(&self, _uri: &str) -> Result<String, String> {
            unreachable!()
        }
        fn write_tool_result_binary_artifact(
            &self,
            session_id: &str,
            tool_call_id: &str,
            tool_name: &str,
            content: &[u8],
            content_type: &str,
            retention: &str,
            extension: &str,
        ) -> Result<Value, String> {
            assert_eq!(session_id, "s1");
            assert_eq!(tool_call_id, "tc1");
            assert_eq!(tool_name, "mcp__srv__shot");
            assert_eq!(retention, "session");
            self.writes.lock().unwrap().push((tool_name.to_string(), content.to_vec(), content_type.to_string(), extension.to_string()));
            Ok(json!({"path": "/data/artifacts/img.png", "uri": "artifact://img.png", "bytes": content.len()}))
        }
    }

    #[test]
    fn oversized_image_with_store_is_saved_and_replaced_by_the_reference_text() {
        let store = Arc::new(FakeStore { writes: Mutex::new(vec![]) });
        // 300 KiB payload of 'A's decodes to 225 KiB of bytes.
        let payload = "A".repeat(300 * 1024);
        let blocks = vec![json!({"type":"image","data":payload,"mimeType":"image/png"})];
        let out = normalize_blocks(&blocks, Some(&(store.clone() as Arc<dyn ArtifactStorePort>)), &ids(), "mcp__srv__shot").unwrap();
        assert_eq!(
            out[0]["text"].as_str().unwrap(),
            "MCP image content saved instead of being inlined: image/png, base64=300 KiB, inlineLimit=200 KiB.\nArtifact: /data/artifacts/img.png\nArtifact URI: artifact://img.png"
        );
        let writes = store.writes.lock().unwrap();
        assert_eq!(writes.len(), 1);
        assert_eq!(writes[0].1.len(), 300 * 1024 * 3 / 4);
        assert_eq!(writes[0].2, "image/png");
        assert_eq!(writes[0].3, ".png");
    }

    #[test]
    fn artifact_write_failure_fails_the_call_like_the_reference() {
        struct FailingStore;
        impl ArtifactStorePort for FailingStore {
            fn read_tool_result_artifact(&self, _uri: &str) -> Result<String, String> {
                unreachable!()
            }
            fn write_tool_result_binary_artifact(&self, _: &str, _: &str, _: &str, _: &[u8], _: &str, _: &str, _: &str) -> Result<Value, String> {
                Err("disk full".into())
            }
        }
        let store: Arc<dyn ArtifactStorePort> = Arc::new(FailingStore);
        let blocks = vec![image_block(MCP_IMAGE_INLINE_BASE64_BYTES + 1)];
        let err = normalize_blocks(&blocks, Some(&store), &ids(), "mcp__s__t").unwrap_err();
        assert_eq!(err, "disk full");
    }

    #[test]
    fn mixed_content_keeps_order_and_continues_past_images() {
        let blocks = vec![
            json!({"type": "text", "text": "before"}),
            image_block(MCP_IMAGE_INLINE_BASE64_BYTES + 1),
            json!({"type": "text", "text": "بعد"}),
        ];
        let out = normalize_blocks(&blocks, None, &ids(), "mcp__s__t").unwrap();
        assert_eq!(out.len(), 3);
        assert_eq!(out[0]["text"], "before");
        assert!(out[1]["text"].as_str().unwrap().starts_with("MCP image content omitted:"));
        assert_eq!(out[2]["text"], "بعد");
    }
}
