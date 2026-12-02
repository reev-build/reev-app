//! Canonical JSON + sha256 integrity for share confirm/continuation
//! (`conversationShareIntegrity.ts`).
//!
//! Hashes are computed over the RAW values (never schema-parsed projections) so additive schema
//! evolution cannot break integrity; a mismatch means the content was really changed.

use crate::error::{ServiceError, ServiceResult};
use serde_json::Value;
use sha2::{Digest, Sha256};

fn assert_valid_unicode(_value: &str) -> ServiceResult<()> {
    // Rust strings are always valid Unicode; the TS check guards UTF-16 lone surrogates.
    Ok(())
}

/// JS JSON.stringify number formatting: integers print plainly; non-integers use the shortest
/// round-trip form. serde_json matches for plain decimals; exponent notation can differ from JS
/// (`1e21` vs `1e+21`) but share payloads carry ints and strings.
fn canonicalize_number(n: &serde_json::Number) -> ServiceResult<String> {
    if let Some(f) = n.as_f64() {
        if !f.is_finite() {
            return Err(ServiceError::Invalid("Conversation share JSON numbers must be finite".into()));
        }
    }
    Ok(n.to_string())
}

fn canonicalize_value(value: &Value) -> ServiceResult<String> {
    match value {
        Value::Null => Ok("null".into()),
        Value::Bool(b) => Ok(b.to_string()),
        Value::Number(n) => canonicalize_number(n),
        Value::String(s) => {
            assert_valid_unicode(s)?;
            // serde_json string escaping matches JSON.stringify for valid Unicode input.
            serde_json::to_string(s).map_err(ServiceError::Json)
        }
        Value::Array(items) => {
            let inner: Vec<String> = items.iter().map(canonicalize_value).collect::<ServiceResult<_>>()?;
            Ok(format!("[{}]", inner.join(",")))
        }
        Value::Object(map) => {
            // JS sorts by UTF-16 code units; byte order agrees except for keys containing
            // characters above U+FFFF vs U+E000..U+FFFF, which share keys never carry.
            let mut entries = vec![];
            for (k, v) in map {
                assert_valid_unicode(k)?;
                entries.push((k, v));
            }
            entries.sort_by(|a, b| a.0.cmp(b.0));
            let inner: Vec<String> = entries
                .into_iter()
                .map(|(k, v)| {
                    let key = serde_json::to_string(k)?;
                    let value = canonicalize_value(v)?;
                    Ok(format!("{key}:{value}"))
                })
                .collect::<ServiceResult<_>>()?;
            Ok(format!("{{{}}}", inner.join(",")))
        }
    }
}

pub fn canonicalize_conversation_share_json(value: &Value) -> ServiceResult<String> {
    canonicalize_value(value)
}

pub fn sha256_conversation_share_json(value: &Value) -> ServiceResult<String> {
    Ok(format!("{:x}", Sha256::digest(canonicalize_value(value)?.as_bytes())))
}

/// Fields the server attaches when signing URLs; excluded from the artifact-set digest.
const ARTIFACT_URL_KEYS: [&str; 4] = ["download_url", "download_url_expires_at", "url", "url_expires_at"];

fn artifact_id_of(value: &Value) -> &str {
    value.get("artifact_id").and_then(Value::as_str).unwrap_or("")
}

fn strip_artifact_urls(value: &Value) -> Value {
    let Some(map) = value.as_object() else {
        return value.clone();
    };
    let mut stripped = map.clone();
    for key in ARTIFACT_URL_KEYS {
        stripped.remove(key);
    }
    Value::Object(stripped)
}

/// Sort artifacts by artifact_id and add the two integrity digests, exactly as the publish
/// confirm request expects (`buildConversationShareConfirmRequest`).
pub fn build_confirm_integrity(
    projection_rows: &Value,
    content_blocks: Option<&Value>,
    artifacts: &[Value],
) -> ServiceResult<Value> {
    let mut sorted = artifacts.to_vec();
    sorted.sort_by(|a, b| artifact_id_of(a).cmp(artifact_id_of(b)));
    let mut integrity = serde_json::Map::new();
    if let Some(blocks) = content_blocks {
        integrity.insert(
            "content_blocks_sha256".into(),
            Value::String(sha256_conversation_share_json(blocks)?),
        );
    }
    integrity.insert(
        "projection_sha256".into(),
        Value::String(sha256_conversation_share_json(projection_rows)?),
    );
    integrity.insert(
        "artifact_set_sha256".into(),
        Value::String(sha256_conversation_share_json(&Value::Array(sorted))?),
    );
    Ok(Value::Object(integrity))
}

/// Re-check both digests against the raw server-sent rows / artifacts
/// (`verifyConversationShareIntegrity`).
pub fn verify_conversation_share_integrity(
    raw_rows: &Value,
    raw_content_blocks: Option<&Value>,
    raw_artifacts: &Value,
    integrity: &Value,
) -> bool {
    let expected_projection = integrity.get("projection_sha256").and_then(Value::as_str);
    let expected_artifacts = integrity.get("artifact_set_sha256").and_then(Value::as_str);
    let expected_blocks = integrity.get("content_blocks_sha256").and_then(Value::as_str);
    let artifacts = match raw_artifacts.as_array() {
        Some(items) => {
            let mut sorted: Vec<Value> = items.iter().map(strip_artifact_urls).collect();
            sorted.sort_by(|a, b| artifact_id_of(a).cmp(artifact_id_of(b)));
            Value::Array(sorted)
        }
        None => raw_artifacts.clone(),
    };
    let hash = |v: &Value| sha256_conversation_share_json(v).ok();
    let blocks_ok = match (raw_content_blocks, expected_blocks) {
        (None, None) => true,
        (Some(blocks), Some(expected)) => hash(blocks).as_deref() == Some(expected),
        _ => false,
    };
    blocks_ok
        && hash(raw_rows).as_deref() == expected_projection
        && hash(&artifacts).as_deref() == expected_artifacts
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn canonical_json_sorts_keys_and_strips_nothing() {
        let v = json!({"b": [1, "x", null, true], "a": {"z": 1, "y": 2}});
        assert_eq!(
            canonicalize_conversation_share_json(&v).unwrap(),
            r#"{"a":{"y":2,"z":1},"b":[1,"x",null,true]}"#
        );
    }

    #[test]
    fn integrity_roundtrip_and_tamper_detection() {
        let rows = json!([{"row_id": 1, "kind": "userInput"}]);
        let artifacts = vec![
            json!({"artifact_id": "b", "sha256": "2"}),
            json!({"artifact_id": "a", "sha256": "1"}),
        ];
        let integrity =
            build_confirm_integrity(&rows, None, &artifacts).unwrap();
        // Server echoes raw values, plus signed-URL fields on descriptors.
        let mut echoed = artifacts.clone();
        echoed[0]["download_url"] = json!("https://signed.example/x");
        assert!(verify_conversation_share_integrity(&rows, None, &Value::Array(echoed), &integrity));
        let tampered = json!([{"row_id": 1, "kind": "assistant"}]);
        assert!(!verify_conversation_share_integrity(&tampered, None, &Value::Array(artifacts), &integrity));
    }

    #[test]
    fn content_blocks_digest_checked_only_when_present() {
        let rows = json!([]);
        let integrity = build_confirm_integrity(&rows, Some(&json!(["b1"])), &[]).unwrap();
        assert!(verify_conversation_share_integrity(&rows, Some(&json!(["b1"])), &json!([]), &integrity));
        assert!(!verify_conversation_share_integrity(&rows, None, &json!([]), &integrity));
        // And a legacy integrity without the blocks digest accepts a blocks-less payload.
        let integrity = build_confirm_integrity(&rows, None, &[]).unwrap();
        assert!(verify_conversation_share_integrity(&rows, None, &json!([]), &integrity));
    }
}
