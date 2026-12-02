//! Share API wire layer (`packages/shared/src/conversation-share.ts`): lenient
//! inbound schemas, strict outbound validation, error classification,
//! HTTP-date / Retry-After parsing, row degradation and share-URL helpers.
//! Values are serde_json::Value; parsers mirror the zod contracts, including
//! `.catch(undefined)` field-drop semantics. String length bounds are char
//! counts (JS UTF-16 approximated), as in the rest of this port.

use serde_json::{Map, Value};

use crate::conversation_share::preview::ARTIFACT_TYPES;
use crate::conversation_share::rows::ConversationRow;

pub const CONVERSATION_SHARE_SCHEMA_VERSION: u64 = 1;
pub const KNOWN_ERROR_CODES: [i64; 19] = [
    3001, 3002, 3200, 3201, 3203, 3204, 3205, 3206, 3207, 3208, 3209, 3210, 3211, 3212, 3213,
    3214, 3215, 3216, 3217,
];

pub fn is_conversation_share_schema_version_supported(version: u64) -> bool {
    version <= CONVERSATION_SHARE_SCHEMA_VERSION
}

// ---------- small validation helpers ----------

fn as_obj(v: &Value) -> Result<&Map<String, Value>, String> {
    v.as_object().ok_or_else(|| "not an object".to_string())
}

fn trim_min1(v: Option<&Value>, key: &str) -> Result<String, String> {
    match v.and_then(|x| x.as_str()) {
        Some(s) => {
            let t = s.trim();
            if t.is_empty() {
                Err(format!("{key} empty"))
            } else {
                Ok(t.to_string())
            }
        }
        None => Err(format!("{key} missing")),
    }
}

fn int_nn(v: Option<&Value>, key: &str) -> Result<u64, String> {
    v.and_then(|x| x.as_u64()).ok_or_else(|| format!("{key} not a nonnegative int"))
}

fn int_pos(v: Option<&Value>, key: &str) -> Result<u64, String> {
    match int_nn(v, key)? {
        0 => Err(format!("{key} not positive")),
        n => Ok(n),
    }
}

fn sha256_ok(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn req_sha256(v: Option<&Value>, key: &str) -> Result<String, String> {
    match v.and_then(|x| x.as_str()) {
        Some(s) if sha256_ok(s) => Ok(s.to_string()),
        _ => Err(format!("{key} not a sha256 hex digest")),
    }
}

fn access_mode(s: &str) -> Result<String, String> {
    match s {
        "private" | "public_readonly" | "public_importable" => Ok(s.to_string()),
        _ => Err(format!("access_mode {s} unknown")),
    }
}

fn req_access_mode(v: Option<&Value>, key: &str) -> Result<String, String> {
    access_mode(v.and_then(|x| x.as_str()).ok_or_else(|| format!("{key} missing"))?)
}

/// z.string().url(): scheme + "://" + nonempty rest, scheme per RFC 3986.
fn url_ok(s: &str) -> bool {
    match s.split_once("://") {
        Some((scheme, rest)) => {
            !rest.is_empty()
                && !scheme.is_empty()
                && scheme.bytes().next().unwrap().is_ascii_alphabetic()
                && scheme
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'.')
        }
        None => false,
    }
}

/// Preview/continuation artifact URLs: http(s) only.
fn http_url_ok(s: &str) -> bool {
    let lower = s.to_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://")) && url_ok(s)
}

pub fn request_id_ok(s: &str) -> bool {
    !s.is_empty()
        && s.chars().count() <= 128
        && s.bytes().all(|b| {
            b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b':' || b == b'-'
        })
}

pub fn normalize_request_id(value: Option<&str>) -> Option<String> {
    let t = value?.trim();
    if request_id_ok(t) {
        Some(t.to_string())
    } else {
        None
    }
}

fn coordinate_ok(s: &str) -> bool {
    !s.is_empty()
        && s.chars().count() <= 65
        && s.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || b == b'_'
                || b == b'.'
                || b == b'['
                || b == b']'
                || b == b'~'
                || b == b'-'
        })
}

fn rule_ok(s: &str) -> bool {
    let mut c = s.chars();
    !s.is_empty()
        && s.chars().count() <= 64
        && c.next().map(|f| f.is_ascii_lowercase()).unwrap_or(false)
        && c.all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || x == '_')
}

// ---------- row degradation ----------

pub struct DecodedRows {
    pub rows: Vec<ConversationRow>,
    pub unsupported_count: u64,
    pub unsupported_kinds: Vec<String>,
}

/// `decodeConversationShareRows`: per-row decode, unknown rows skipped + counted.
pub fn decode_conversation_share_rows(rows: &[Value]) -> DecodedRows {
    let mut decoded = Vec::new();
    let mut unsupported_kinds: Vec<String> = Vec::new();
    let mut unsupported_count = 0u64;
    for row in rows {
        match serde_json::from_value::<ConversationRow>(row.clone()) {
            Ok(r) => decoded.push(r),
            Err(_) => {
                unsupported_count += 1;
                let label = row
                    .get("kind")
                    .and_then(|k| k.as_str())
                    .map(|k| k.trim())
                    .filter(|k| !k.is_empty())
                    .unwrap_or("unknown")
                    .to_string();
                if !unsupported_kinds.contains(&label) {
                    unsupported_kinds.push(label);
                }
            }
        }
    }
    DecodedRows { rows: decoded, unsupported_count, unsupported_kinds }
}

// ---------- typed wire shapes ----------

#[derive(Debug, Clone, serde::Serialize)]
pub struct ShareRecord {
    pub share_code: String,
    pub share_url: String,
    pub access_mode: String,
    pub expires_at: u64,
}

fn parse_share_record(v: &Value) -> Result<ShareRecord, String> {
    let o = as_obj(v)?;
    let share_url = trim_min1(o.get("share_url"), "share_url")?;
    if !url_ok(&share_url) {
        return Err("share_url not a URL".into());
    }
    Ok(ShareRecord {
        share_code: trim_min1(o.get("share_code"), "share_code")?,
        share_url,
        access_mode: req_access_mode(o.get("access_mode"), "access_mode")?,
        expires_at: int_nn(o.get("expires_at"), "expires_at")?,
    })
}

pub fn parse_confirm_data(v: &Value) -> Result<ShareRecord, String> {
    parse_share_record(v)
}

#[derive(Debug, Clone, serde::Serialize)]
pub enum Preparation {
    Preparing { preparation_id: String, access_mode: String, expires_at: u64 },
    Confirmed { preparation_id: String, access_mode: String, expires_at: u64, share: ShareRecord },
}

pub fn parse_preparation_data(v: &Value) -> Result<Preparation, String> {
    let o = as_obj(v)?;
    let preparation_id = trim_min1(o.get("preparation_id"), "preparation_id")?;
    let mode = req_access_mode(o.get("access_mode"), "access_mode")?;
    let expires_at = int_nn(o.get("expires_at"), "expires_at")?;
    match o.get("status").and_then(|s| s.as_str()) {
        Some("preparing") => Ok(Preparation::Preparing { preparation_id, access_mode: mode, expires_at }),
        Some("confirmed") => Ok(Preparation::Confirmed {
            preparation_id,
            access_mode: mode,
            expires_at,
            share: parse_share_record(o.get("share").ok_or("share missing")?)?,
        }),
        _ => Err("preparation status unknown".into()),
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ArtifactUpload {
    pub artifact_id: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub safety_status: String,
}

pub fn parse_upload_data(v: &Value) -> Result<ArtifactUpload, String> {
    let o = as_obj(v)?;
    if o.get("status").and_then(|s| s.as_str()) != Some("uploaded") {
        return Err("upload status not uploaded".into());
    }
    Ok(ArtifactUpload {
        artifact_id: trim_min1(o.get("artifact_id"), "artifact_id")?,
        size_bytes: int_nn(o.get("size_bytes"), "size_bytes")?,
        sha256: req_sha256(o.get("sha256"), "sha256")?,
        safety_status: trim_min1(o.get("safety_status"), "safety_status")?,
    })
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ArtifactDescriptor {
    pub artifact_id: String,
    pub logical_artifact_key: String,
    pub producer_product_turn_id: String,
    pub artifact_version: u64,
    pub state: String,
    #[serde(rename = "ref")]
    pub ref_: String,
    pub artifact_type: String,
    pub display_name: String,
    pub original_path: Option<String>,
    pub extension: String,
    pub mime_type: String,
    pub size_bytes: u64,
    pub sha256: String,
}

fn ref_ok(s: &str) -> bool {
    s.strip_prefix("zcode-artifact://share/")
        .map(|rest| {
            !rest.is_empty()
                && rest.bytes().all(|b| {
                    b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'~' || b == b'-'
                })
        })
        .unwrap_or(false)
}

/// Shared field validation; `strict` rejects extra keys (outbound discipline).
fn parse_descriptor(v: &Value, strict: bool) -> Result<ArtifactDescriptor, String> {
    let o = as_obj(v)?;
    const KEYS: [&str; 13] = [
        "artifact_id", "logical_artifact_key", "producer_product_turn_id", "artifact_version",
        "state", "ref", "artifact_type", "display_name", "original_path", "extension",
        "mime_type", "size_bytes", "sha256",
    ];
    if strict && !o.keys().all(|k| KEYS.contains(&k.as_str())) {
        return Err("descriptor has unknown keys".into());
    }
    if o.get("state").and_then(|s| s.as_str()) != Some("current") {
        return Err("descriptor state not current".into());
    }
    let ref_ = trim_min1(o.get("ref"), "ref")?;
    if !ref_ok(&ref_) {
        return Err("descriptor ref malformed".into());
    }
    let artifact_type = trim_min1(o.get("artifact_type"), "artifact_type")?;
    if !ARTIFACT_TYPES.contains(&artifact_type.as_str()) {
        return Err("artifact_type unknown".into());
    }
    let original_path = match o.get("original_path") {
        Some(p) => Some(p.as_str().filter(|s| !s.is_empty()).ok_or("original_path empty")?.to_string()),
        None => None,
    };
    Ok(ArtifactDescriptor {
        artifact_id: trim_min1(o.get("artifact_id"), "artifact_id")?,
        logical_artifact_key: trim_min1(o.get("logical_artifact_key"), "logical_artifact_key")?,
        producer_product_turn_id: trim_min1(
            o.get("producer_product_turn_id"),
            "producer_product_turn_id",
        )?,
        artifact_version: int_pos(o.get("artifact_version"), "artifact_version")?,
        state: "current".into(),
        ref_,
        artifact_type,
        display_name: trim_min1(o.get("display_name"), "display_name")?,
        original_path,
        extension: trim_min1(o.get("extension"), "extension")?,
        mime_type: trim_min1(o.get("mime_type"), "mime_type")?,
        size_bytes: int_nn(o.get("size_bytes"), "size_bytes")?,
        sha256: req_sha256(o.get("sha256"), "sha256")?,
    })
}

/// Outbound descriptor (upload / confirm): strict, catches our own bugs.
pub fn validate_outbound_descriptor(v: &Value) -> Result<ArtifactDescriptor, String> {
    parse_descriptor(v, true)
}

/// Inbound descriptor (preview / continuation echo): extra keys tolerated.
/// Re-serialize a validated descriptor with the server's wire keys
/// (for getPreview/getContinuation RPC responses).
pub fn descriptor_to_wire_json(d: &ArtifactDescriptor) -> Value {
    let mut v = serde_json::json!({
        "artifact_id": d.artifact_id,
        "logical_artifact_key": d.logical_artifact_key,
        "producer_product_turn_id": d.producer_product_turn_id,
        "artifact_version": d.artifact_version,
        "state": d.state,
        "ref": d.ref_,
        "artifact_type": d.artifact_type,
        "display_name": d.display_name,
        "extension": d.extension,
        "mime_type": d.mime_type,
        "size_bytes": d.size_bytes,
        "sha256": d.sha256,
    });
    if let Some(p) = &d.original_path {
        v["original_path"] = Value::String(p.clone());
    }
    v
}

/// Re-serialize public share metadata with the server's wire keys.
pub fn public_metadata_to_wire_json(m: &PublicMetadata) -> Value {
    let mut v = serde_json::json!({
        "title": m.title,
        "access_mode": m.access_mode,
        "created_at": m.created_at,
        "expires_at": m.expires_at,
    });
    if let Some(id) = &m.share_id {
        v["share_id"] = Value::String(id.clone());
    }
    v
}

pub fn parse_inbound_descriptor(v: &Value) -> Result<ArtifactDescriptor, String> {
    parse_descriptor(v, false)
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PreviewArtifact {
    pub descriptor: ArtifactDescriptor,
    pub url: String,
    pub url_expires_at: u64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ContinuationArtifact {
    pub descriptor: ArtifactDescriptor,
    pub download_url: String,
    pub download_url_expires_at: u64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PublicMetadata {
    pub title: String,
    pub access_mode: String,
    pub created_at: u64,
    pub expires_at: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub share_id: Option<String>,
}

fn parse_public_metadata(v: &Value, with_share_id: bool) -> Result<PublicMetadata, String> {
    let o = as_obj(v)?;
    let title = o
        .get("title")
        .and_then(|t| t.as_str())
        .ok_or("title missing")?
        .to_string();
    Ok(PublicMetadata {
        title,
        access_mode: req_access_mode(o.get("access_mode"), "access_mode")?,
        created_at: int_nn(o.get("created_at"), "created_at")?,
        expires_at: int_nn(o.get("expires_at"), "expires_at")?,
        share_id: if with_share_id {
            Some(trim_min1(o.get("share_id"), "share_id")?)
        } else {
            None
        },
    })
}

fn schema_version_of(o: &Map<String, Value>) -> Result<u64, String> {
    int_pos(o.get("schema_version"), "schema_version")
}

fn raw_array(o: &Map<String, Value>, key: &str) -> Result<Vec<Value>, String> {
    o.get(key)
        .and_then(|v| v.as_array())
        .cloned()
        .ok_or_else(|| format!("{key} missing"))
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PreviewWire {
    pub schema_version: u64,
    pub share: PublicMetadata,
    pub rows: Vec<Value>,
    pub content_blocks: Option<Vec<Value>>,
    pub artifacts: Vec<PreviewArtifact>,
    pub integrity: Value,
}

pub fn parse_preview_data(v: &Value) -> Result<PreviewWire, String> {
    let o = as_obj(v)?;
    let artifacts = raw_array(o, "artifacts")?
        .iter()
        .map(|a| {
            let ao = as_obj(a)?;
            let url = trim_min1(ao.get("url"), "url")?;
            if !http_url_ok(&url) {
                return Err("artifact url not http(s)".into());
            }
            Ok(PreviewArtifact {
                descriptor: parse_inbound_descriptor(a)?,
                url,
                url_expires_at: int_nn(ao.get("url_expires_at"), "url_expires_at")?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let integrity = o.get("integrity").ok_or("integrity missing")?;
    req_sha256(integrity.get("projection_sha256"), "projection_sha256")?;
    req_sha256(integrity.get("artifact_set_sha256"), "artifact_set_sha256")?;
    if let Some(b) = integrity.get("content_blocks_sha256") {
        req_sha256(Some(b), "content_blocks_sha256")?;
    }
    Ok(PreviewWire {
        schema_version: schema_version_of(o)?,
        share: parse_public_metadata(o.get("share").ok_or("share missing")?, false)?,
        rows: raw_array(o, "rows")?,
        content_blocks: match o.get("content_blocks") {
            Some(b) => Some(b.as_array().ok_or("content_blocks not array")?.clone()),
            None => None,
        },
        artifacts,
        integrity: integrity.clone(),
    })
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ContinuationWire {
    pub schema_version: u64,
    pub import_grant_id: String,
    pub import_grant_expires_at: u64,
    pub share: PublicMetadata,
    pub rows: Vec<Value>,
    pub content_blocks: Option<Vec<Value>>,
    pub artifacts: Vec<ContinuationArtifact>,
    pub integrity: Value,
}

pub fn parse_continuation_data(v: &Value) -> Result<ContinuationWire, String> {
    let o = as_obj(v)?;
    let artifacts = raw_array(o, "artifacts")?
        .iter()
        .map(|a| {
            let ao = as_obj(a)?;
            let url = trim_min1(ao.get("download_url"), "download_url")?;
            if !http_url_ok(&url) {
                return Err("download_url not http(s)".into());
            }
            Ok(ContinuationArtifact {
                descriptor: parse_inbound_descriptor(a)?,
                download_url: url,
                download_url_expires_at: int_nn(
                    ao.get("download_url_expires_at"),
                    "download_url_expires_at",
                )?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let integrity = o.get("integrity").ok_or("integrity missing")?;
    req_sha256(integrity.get("projection_sha256"), "projection_sha256")?;
    req_sha256(integrity.get("artifact_set_sha256"), "artifact_set_sha256")?;
    if let Some(b) = integrity.get("content_blocks_sha256") {
        req_sha256(Some(b), "content_blocks_sha256")?;
    }
    Ok(ContinuationWire {
        schema_version: schema_version_of(o)?,
        import_grant_id: trim_min1(o.get("import_grant_id"), "import_grant_id")?,
        import_grant_expires_at: int_nn(o.get("import_grant_expires_at"), "import_grant_expires_at")?,
        share: parse_public_metadata(o.get("share").ok_or("share missing")?, true)?,
        rows: raw_array(o, "rows")?,
        content_blocks: match o.get("content_blocks") {
            Some(b) => Some(b.as_array().ok_or("content_blocks not array")?.clone()),
            None => None,
        },
        artifacts,
        integrity: integrity.clone(),
    })
}

// ---------- error envelope + classification ----------

#[derive(Debug, Clone, serde::Serialize)]
pub struct Rejection {
    pub rule: String,
    pub path: Option<String>,
    pub field: Option<String>,
    pub row_index: Option<u64>,
    pub row_kind: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ErrorEnvelope {
    pub code: i64,
    pub msg: String,
    pub logid: Option<String>,
    pub rejection: Option<Rejection>,
}

/// `conversationShareErrorEnvelopeSchema`: unknown codes pass; malformed
/// logid / rejection are dropped (`.catch(undefined)`), never fatal.
pub fn parse_error_envelope(v: &Value) -> Result<ErrorEnvelope, String> {
    let o = as_obj(v)?;
    let code = o.get("code").and_then(|c| c.as_i64()).ok_or("code missing")?;
    let msg = o.get("msg").and_then(|m| m.as_str()).ok_or("msg missing")?.to_string();
    let logid = o
        .get("logid")
        .and_then(|l| l.as_str())
        .and_then(|l| normalize_request_id(Some(l)));
    let rejection = o.get("data").and_then(|d| {
        let d = d.as_object()?;
        let rule = d.get("rule").and_then(|r| r.as_str()).filter(|r| rule_ok(r))?;
        Some(Rejection {
            rule: rule.to_string(),
            path: d.get("path").and_then(|p| p.as_str()).filter(|p| coordinate_ok(p)).map(|s| s.to_string()),
            field: d.get("field").and_then(|p| p.as_str()).filter(|p| coordinate_ok(p)).map(|s| s.to_string()),
            row_index: d.get("row_index").and_then(|r| r.as_u64()).filter(|r| *r <= 9007199254740991),
            row_kind: d.get("row_kind").and_then(|p| p.as_str()).filter(|p| coordinate_ok(p)).map(|s| s.to_string()),
        })
    });
    Ok(ErrorEnvelope { code, msg, logid, rejection })
}

/// `classifyConversationShareError`.
pub fn classify_conversation_share_error(status: u16, code: Option<i64>) -> &'static str {
    if let Some(c) = code {
        if KNOWN_ERROR_CODES.contains(&c) {
            return match c {
                3001 => "invalid_contract",
                3002 => "rate_limited",
                3200 => "feature_disabled",
                3201 => "authentication_required",
                3203 => "unsupported_schema_version",
                3204 => "invalid_contract",
                3205 => "invalid_conversation",
                3206 => "disclosure_required",
                3207 => "unsafe_structure",
                3208 => "artifact_not_allowed",
                3209 => "limit_exceeded",
                3210 => "upload_incomplete",
                3211 => "not_found",
                3212 => "expired",
                3213 => "authentication_required",
                3214 => "import_not_allowed",
                3215 => "safety_check_pending",
                3216 => "safety_check_rejected",
                3217 => "safety_check_unavailable",
                _ => unreachable!(),
            };
        }
    }
    if status == 401 {
        return "authentication_required";
    }
    if status == 429 {
        return "rate_limited";
    }
    if status >= 500 {
        return "service_unavailable";
    }
    if status == 403 || status == 404 {
        return "not_found";
    }
    if status == 410 {
        return "expired";
    }
    if status == 413 {
        return "limit_exceeded";
    }
    if (200..300).contains(&status) && code.is_none() {
        "invalid_contract"
    } else {
        "unknown"
    }
}

/// Success envelope: code 0, any string msg, data returned raw for the
/// endpoint parser.
pub fn parse_success_envelope(v: &Value) -> Result<Value, String> {
    let o = as_obj(v)?;
    if o.get("code").and_then(|c| c.as_i64()) != Some(0) {
        return Err("success envelope code not 0".into());
    }
    if !o.get("msg").map(|m| m.is_string()).unwrap_or(false) {
        return Err("success envelope msg missing".into());
    }
    o.get("data").cloned().ok_or_else(|| "success envelope data missing".into())
}

// ---------- HTTP-date / Retry-After ----------

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const WDAYS3: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const WDAYS_FULL: [&str; 7] = [
    "Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday",
];

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn month_of(s: &str) -> Option<i64> {
    MONTHS.iter().position(|m| *m == s).map(|i| i as i64 + 1)
}

/// `parseHttpDate`: strict IMF-fixdate / RFC 850 / asctime with a canonical
/// round-trip check (catches bad weekdays and impossible dates that Date.parse
/// would silently normalize). Returns ms since epoch.
pub fn parse_http_date(value: &str) -> Option<i64> {
    let hms = |s: &str| -> Option<(i64, i64, i64)> {
        let mut it = s.split(':');
        let h = it.next()?.parse().ok()?;
        let m = it.next()?.parse().ok()?;
        let sec = it.next()?.parse().ok()?;
        if it.next().is_some() || h > 23 || m > 59 || sec > 59 {
            return None;
        }
        Some((h, m, sec))
    };
    let two = |s: &str| -> Option<i64> {
        if s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit()) {
            s.parse().ok()
        } else {
            None
        }
    };
    let epoch = |y: i64, m: i64, d: i64, hh: i64, mm: i64, ss: i64| -> Option<i64> {
        if !(1..=31).contains(&d) {
            return None;
        }
        let days = days_from_civil(y, m, d);
        let (ry, rm, rd) = civil_from_days(days);
        if (ry, rm, rd) != (y, m, d) {
            return None; // impossible date
        }
        Some(days * 86_400_000 + hh * 3_600_000 + mm * 60_000 + ss * 1_000)
    };
    if let Some(rest) = value.strip_suffix(" GMT") {
        let (w, rest2) = rest.split_once(", ")?;
        let (date, time) = rest2.rsplit_once(' ')?;
        let (hh, mm, ss) = hms(time)?;
        // IMF-fixdate: Sun, 06 Nov 1994 08:49:37 GMT
        if WDAYS3.contains(&w) {
            let parts: Vec<&str> = date.split(' ').collect();
            if parts.len() != 3 || parts[2].len() != 4 || !parts[2].bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let d = two(parts[0])?;
            let m = month_of(parts[1])?;
            let y: i64 = parts[2].parse().ok()?;
            let days = days_from_civil(y, m, d);
            let wd = (days + 4).rem_euclid(7) as usize;
            let canonical = format!(
                "{}, {:02} {} {:04} {:02}:{:02}:{:02} GMT",
                WDAYS3[wd], d, MONTHS[(m - 1) as usize], y, hh, mm, ss
            );
            if canonical != value {
                return None;
            }
            return epoch(y, m, d, hh, mm, ss);
        }
        // RFC 850: Sunday, 06-Nov-94 08:49:37 GMT
        if WDAYS_FULL.contains(&w) {
            let parts: Vec<&str> = date.split('-').collect();
            if parts.len() != 3 {
                return None;
            }
            let d = two(parts[0])?;
            let m = month_of(parts[1])?;
            let yy = two(parts[2])?;
            // JS Date.parse: 00-49 -> 2000s, 50-99 -> 1900s
            let y = if yy < 50 { 2000 + yy } else { 1900 + yy };
            let (hh, mm, ss) = (hh, mm, ss);
            let days = days_from_civil(y, m, d);
            let wd = (days + 4).rem_euclid(7) as usize;
            let canonical = format!(
                "{}, {:02}-{}-{:02} {:02}:{:02}:{:02} GMT",
                WDAYS_FULL[wd], d, MONTHS[(m - 1) as usize], yy, hh, mm, ss
            );
            if canonical != value {
                return None;
            }
            return epoch(y, m, d, hh, mm, ss);
        }
        return None;
    }
    // asctime: Sun Nov  6 08:49:37 1994 (day space-padded, no GMT suffix)
    let parts: Vec<&str> = value.split(' ').collect();
    let (day_str, time, year_str) = match parts.as_slice() {
        [w, mon, day, t, y] if WDAYS3.contains(w) && month_of(mon).is_some() => (*day, *t, *y),
        [w, mon, "", day, t, y] if WDAYS3.contains(w) && month_of(mon).is_some() => (*day, *t, *y),
        _ => return None,
    };
    let _w = parts[0];
    let m = month_of(parts[1])?;
    let d: i64 = day_str.parse().ok()?;
    if day_str.len() > 2 || !(1..=31).contains(&d) {
        return None;
    }
    if year_str.len() != 4 || !year_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let y: i64 = year_str.parse().ok()?;
    let (hh, mm, ss) = hms(time)?;
    let days = days_from_civil(y, m, d);
    let wd = (days + 4).rem_euclid(7) as usize;
    let canonical = format!(
        "{} {} {:>2} {:02}:{:02}:{:02} {:04}",
        WDAYS3[wd], MONTHS[(m - 1) as usize], d, hh, mm, ss, y
    );
    if canonical != value {
        return None;
    }
    epoch(y, m, d, hh, mm, ss)
}

/// `parseRetryAfterMs`: delta-seconds or HTTP-date; only positive delays.
pub fn parse_retry_after_ms(value: Option<&str>, now_ms: i64) -> Option<u64> {
    let normalized = value?.trim();
    if normalized.is_empty() {
        return None;
    }
    if normalized.bytes().all(|b| b.is_ascii_digit()) {
        let secs: i64 = normalized.parse().ok()?;
        let delay = secs.checked_mul(1_000)?;
        if delay > 0 && delay <= 9007199254740991 {
            return Some(delay as u64);
        }
        return None;
    }
    let retry_at = parse_http_date(normalized)?;
    let delay = retry_at - now_ms;
    if delay > 0 {
        Some(delay as u64)
    } else {
        None
    }
}

// ---------- share URL helpers ----------

/// `parseConversationSharePathname`: only `/share/<code>` (optional trailing
/// slash); returns the undecoded code. Locale is always "en-US" here.
pub fn parse_conversation_share_pathname(pathname: &str) -> Option<String> {
    let rest = pathname.strip_prefix("/share/")?;
    let code = rest.strip_suffix('/').unwrap_or(rest);
    if code.is_empty() || code.contains('/') {
        return None;
    }
    Some(code.to_string())
}

/// `localizeConversationShareUrl`: rewrite only exact share pathnames; every
/// other shape passes through untouched. (Prefix map: en-US -> "".)
pub fn localize_conversation_share_url(share_url: &str) -> String {
    let Some((scheme_auth, path_query)) = share_url.split_once("://") else {
        return share_url.to_string();
    };
    let Some(slash) = path_query.find('/') else { return share_url.to_string() };
    let (authority, rest) = path_query.split_at(slash);
    let path_end = rest.find(['?', '#']).unwrap_or(rest.len());
    let (path, suffix) = rest.split_at(path_end);
    match parse_conversation_share_pathname(path) {
        Some(code) => format!("{scheme_auth}://{authority}/share/{code}{suffix}"),
        None => share_url.to_string(),
    }
}

// ---------- outbound request validation ----------

/// `conversationSharePreparationRequestSchema` (strict).
pub fn validate_outbound_preparation_request(v: &Value) -> Result<(), String> {
    let o = as_obj(v)?;
    const KEYS: [&str; 6] = [
        "client_request_id", "title", "schema_version", "access_mode", "payload_sha256",
        "artifact_count",
    ];
    if !o.keys().all(|k| KEYS.contains(&k.as_str())) {
        return Err("preparation request has unknown keys".into());
    }
    trim_min1(o.get("client_request_id"), "client_request_id")?;
    trim_min1(o.get("title"), "title")?;
    if o.get("schema_version").and_then(|x| x.as_u64()) != Some(CONVERSATION_SHARE_SCHEMA_VERSION) {
        return Err("schema_version must be 1".into());
    }
    req_access_mode(o.get("access_mode"), "access_mode")?;
    req_sha256(o.get("payload_sha256"), "payload_sha256")?;
    int_nn(o.get("artifact_count"), "artifact_count")?;
    Ok(())
}

/// `conversationShareContinuationRequestSchema` (strict).
pub fn validate_outbound_continuation_request(v: &Value) -> Result<(), String> {
    let o = as_obj(v)?;
    if !o.keys().all(|k| k == "schema_version" || k == "client_request_id") {
        return Err("continuation request has unknown keys".into());
    }
    if o.get("schema_version").and_then(|x| x.as_u64()) != Some(CONVERSATION_SHARE_SCHEMA_VERSION) {
        return Err("schema_version must be 1".into());
    }
    trim_min1(o.get("client_request_id"), "client_request_id")?;
    Ok(())
}

/// `conversationShareConfirmRequestSchema` (strict; rows must decode as
/// ConversationRow, content blocks validated per block schema).
pub fn validate_outbound_confirm_request(
    v: &Value,
    validate_block: impl Fn(&Value) -> Result<(), String>,
) -> Result<(), String> {
    let o = as_obj(v)?;
    const KEYS: [&str; 4] =
        ["selected_product_turn_ids", "projection", "integrity", "disclosure_confirmation"];
    if !o.keys().all(|k| KEYS.contains(&k.as_str())) {
        return Err("confirm request has unknown keys".into());
    }
    let ids = o
        .get("selected_product_turn_ids")
        .and_then(|x| x.as_array())
        .ok_or("selected_product_turn_ids missing")?;
    if ids.is_empty() {
        return Err("selected_product_turn_ids empty".into());
    }
    for id in ids {
        trim_min1(Some(id), "selected_product_turn_ids entry")?;
    }
    let p = as_obj(o.get("projection").ok_or("projection missing")?)?;
    if !p.keys().all(|k| k == "rows" || k == "content_blocks") {
        return Err("projection has unknown keys".into());
    }
    let rows = p.get("rows").and_then(|r| r.as_array()).ok_or("projection.rows missing")?;
    if rows.is_empty() {
        return Err("projection.rows empty".into());
    }
    for row in rows {
        serde_json::from_value::<ConversationRow>(row.clone())
            .map_err(|e| format!("projection row invalid: {e}"))?;
    }
    if let Some(blocks) = p.get("content_blocks") {
        let blocks = blocks.as_array().ok_or("content_blocks not array")?;
        if blocks.is_empty() || blocks.len() > crate::conversation_share::content::LIMIT_BLOCKS {
            return Err("content_blocks out of bounds".into());
        }
        for b in blocks {
            validate_block(b)?;
        }
    }
    let integrity = as_obj(o.get("integrity").ok_or("integrity missing")?)?;
    if !integrity
        .keys()
        .all(|k| k == "projection_sha256" || k == "artifact_set_sha256" || k == "content_blocks_sha256")
    {
        return Err("integrity has unknown keys".into());
    }
    req_sha256(integrity.get("projection_sha256"), "projection_sha256")?;
    req_sha256(integrity.get("artifact_set_sha256"), "artifact_set_sha256")?;
    if let Some(b) = integrity.get("content_blocks_sha256") {
        req_sha256(Some(b), "content_blocks_sha256")?;
    }
    let d = as_obj(o.get("disclosure_confirmation").ok_or("disclosure_confirmation missing")?)?;
    if !d.keys().all(|k| k == "version" || k == "accepted_at" || k == "acknowledged_no_secret_detection") {
        return Err("disclosure_confirmation has unknown keys".into());
    }
    if d.get("version").and_then(|x| x.as_u64()) != Some(1) {
        return Err("disclosure version must be 1".into());
    }
    int_nn(d.get("accepted_at"), "accepted_at")?;
    if d.get("acknowledged_no_secret_detection") != Some(&Value::Bool(true)) {
        return Err("disclosure not acknowledged".into());
    }
    Ok(())
}
