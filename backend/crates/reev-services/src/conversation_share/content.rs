//! Share workflow payload validators (`packages/shared/src/conversation-share-content.ts`).
//! The wire is serde_json::Value; these mirror the zod schemas the collector
//! validates against before a payload may leave the host. String bounds are
//! char counts (JS UTF-16 length approximated, as elsewhere in this port).

use serde_json::{Map, Value};

pub const LIMIT_BLOCKS: usize = 200;
pub const LIMIT_ARTIFACTS: usize = 32;
pub const LIMIT_ITEMS: usize = 256;
pub const LIMIT_JSON_DEPTH: usize = 16;
pub const LIMIT_JSON_BYTES: usize = 32768;
pub const LIMIT_TEXT: usize = 512;
pub const LIMIT_SUMMARY: usize = 2048;
pub const LIMIT_PREVIEW_TEXT: usize = 65536;

const BAD_KEYS: [&str; 3] = ["__proto__", "prototype", "constructor"];

fn is_text(v: &Value) -> bool {
    matches!(v, Value::String(s) if !s.is_empty() && s.chars().count() <= LIMIT_TEXT)
}

fn is_count(v: &Value) -> bool {
    match v {
        Value::Number(n) => n.as_i64().map(|i| i >= 0).unwrap_or(false),
        _ => false,
    }
}

/// `safeJson`: bounded JSON, no executable schemes, no prototype keys.
pub fn safe_json(value: &Value, depth: usize) -> bool {
    if depth > LIMIT_JSON_DEPTH {
        return false;
    }
    match value {
        Value::Null | Value::Bool(_) => true,
        Value::Number(_) => true, // serde_json numbers are finite
        Value::String(s) => {
            s.chars().count() <= 32768 && {
                let lower = s.to_lowercase();
                !(lower.starts_with("file:")
                    || lower.starts_with("data:")
                    || lower.starts_with("javascript:")
                    || lower.starts_with("zcode-artifact:"))
            }
        }
        Value::Array(a) => a.len() <= 1024 && a.iter().all(|e| safe_json(e, depth + 1)),
        Value::Object(o) => o.iter().all(|(k, e)| {
            !BAD_KEYS.contains(&k.as_str())
                && k.chars().count() <= 512
                && safe_json(e, depth + 1)
        }),
    }
}

/// `jsonValue`: safeJson plus a 32768-byte serialized cap.
pub fn json_value_ok(value: &Value) -> bool {
    safe_json(value, 0)
        && serde_json::to_string(value)
            .map(|s| s.as_bytes().len() <= LIMIT_JSON_BYTES)
            .unwrap_or(false)
}

fn strict_keys(o: &Map<String, Value>, allowed: &[&str]) -> bool {
    o.keys().all(|k| allowed.contains(&k.as_str()))
}

/// `field` spec record: {field, label?, unit?} strict. Returns a validated copy.
fn validate_field(v: &Value) -> Result<Value, String> {
    let o = v.as_object().ok_or("field not an object")?;
    if !strict_keys(o, &["field", "label", "unit"]) {
        return Err("field has unknown keys".into());
    }
    if !is_text(o.get("field").ok_or("field.field missing")?) {
        return Err("field.field not text".into());
    }
    for opt in ["label", "unit"] {
        if let Some(x) = o.get(opt) {
            if !is_text(x) {
                return Err(format!("field.{opt} not text"));
            }
        }
    }
    Ok(v.clone())
}

fn opt_text(o: &Map<String, Value>, key: &str) -> Result<(), String> {
    if let Some(x) = o.get(key) {
        if !is_text(x) {
            return Err(format!("{key} not text"));
        }
    }
    Ok(())
}

fn field_array(v: &Value, min: usize, max: usize) -> Result<Vec<Value>, String> {
    let a = v.as_array().ok_or("not an array")?;
    if a.len() < min || a.len() > max {
        return Err("array length out of bounds".into());
    }
    a.iter().map(validate_field).collect()
}

/// `shareArtifactSpecSchemas[kind].parse(spec)`; returns the validated spec copy.
pub fn validate_spec(kind: &str, spec: &Value) -> Result<Value, String> {
    let o = spec.as_object().ok_or("spec not an object")?;
    let mut out = Map::new();
    opt_text(o, "title")?;
    opt_text(o, "description")?;
    for k in ["title", "description"] {
        if let Some(x) = o.get(k) {
            out.insert(k.into(), x.clone());
        }
    }
    let req_text = |o: &Map<String, Value>, key: &str| -> Result<Value, String> {
        let x = o.get(key).ok_or(format!("{key} missing"))?;
        if !is_text(x) {
            return Err(format!("{key} not text"));
        }
        Ok(x.clone())
    };
    match kind {
        "board" => {
            if !strict_keys(o, &["title", "description", "key", "status", "columns", "cardTitle", "detail"]) {
                return Err("board spec has unknown keys".into());
            }
            out.insert("key".into(), req_text(o, "key")?);
            out.insert("status".into(), req_text(o, "status")?);
            let cols = o.get("columns").ok_or("columns missing")?.as_array().ok_or("columns not array")?;
            if cols.is_empty() || cols.len() > 64 || !cols.iter().all(is_text) {
                return Err("columns out of bounds".into());
            }
            out.insert("columns".into(), Value::Array(cols.clone()));
            opt_text(o, "cardTitle")?;
            if let Some(x) = o.get("cardTitle") {
                out.insert("cardTitle".into(), x.clone());
            }
            if let Some(d) = o.get("detail") {
                out.insert("detail".into(), Value::Array(field_array(d, 0, 64)?));
            }
        }
        "table" => {
            if !strict_keys(o, &["title", "description", "columns", "key"]) {
                return Err("table spec has unknown keys".into());
            }
            out.insert(
                "columns".into(),
                Value::Array(field_array(o.get("columns").ok_or("columns missing")?, 1, 64)?),
            );
            opt_text(o, "key")?;
            if let Some(x) = o.get("key") {
                out.insert("key".into(), x.clone());
            }
        }
        "metrics" => {
            if !strict_keys(o, &["title", "description", "metrics"]) {
                return Err("metrics spec has unknown keys".into());
            }
            out.insert(
                "metrics".into(),
                Value::Array(field_array(o.get("metrics").ok_or("metrics missing")?, 1, 64)?),
            );
        }
        "chart" => {
            if !strict_keys(o, &["title", "description", "type", "x", "y", "scale", "baseline"]) {
                return Err("chart spec has unknown keys".into());
            }
            if let Some(t) = o.get("type") {
                if !matches!(t.as_str(), Some("line" | "bar" | "scatter")) {
                    return Err("chart type not enum".into());
                }
                out.insert("type".into(), t.clone());
            }
            out.insert("x".into(), validate_field(o.get("x").ok_or("x missing")?)?);
            let y = o.get("y").ok_or("y missing")?;
            let y = if y.is_array() {
                Value::Array(field_array(y, 1, 64)?)
            } else {
                validate_field(y)?
            };
            out.insert("y".into(), y);
            if let Some(s) = o.get("scale") {
                if !matches!(s.as_str(), Some("linear" | "log")) {
                    return Err("chart scale not enum".into());
                }
                out.insert("scale".into(), s.clone());
            }
            if let Some(b) = o.get("baseline") {
                out.insert("baseline".into(), validate_field(b)?);
            }
        }
        other => return Err(format!("no spec schema for kind {other}")),
    }
    Ok(Value::Object(out))
}

/// `item` schema: {sequence, siteId, ordinal, item} strict with bounded JSON.
pub fn validate_item(v: &Value) -> Result<(), String> {
    let o = v.as_object().ok_or("item not an object")?;
    if !strict_keys(o, &["sequence", "siteId", "ordinal", "item"]) {
        return Err("item has unknown keys".into());
    }
    if !is_count(o.get("sequence").ok_or("sequence missing")?) {
        return Err("sequence not count".into());
    }
    match o.get("siteId") {
        Some(Value::String(s)) if !s.is_empty() && s.chars().count() <= 64 => {}
        _ => return Err("siteId out of bounds".into()),
    }
    if !is_count(o.get("ordinal").ok_or("ordinal missing")?) {
        return Err("ordinal not count".into());
    }
    let item = o.get("item").ok_or("item missing")?;
    if !json_value_ok(item) {
        return Err("item payload unsafe or oversized".into());
    }
    Ok(())
}

const COMMON_KEYS: [&str; 7] =
    ["id", "kind", "title", "version", "primary", "description", "unavailable"];
const FILE_KEYS: [&str; 11] = [
    "id", "kind", "title", "version", "primary", "description", "unavailable",
    "resource_id", "content_type", "preview_text", "bytes",
];
const DATA_KEYS: [&str; 9] = [
    "id", "kind", "title", "version", "primary", "description", "unavailable", "spec", "items",
];

fn validate_common(o: &Map<String, Value>) -> Result<(), String> {
    match o.get("id") {
        Some(Value::String(s)) if !s.is_empty() && s.chars().count() <= 128 => {}
        _ => return Err("id out of bounds".into()),
    }
    if !is_text(o.get("title").ok_or("title missing")?) {
        return Err("title not text".into());
    }
    match o.get("version").and_then(|v| v.as_i64()) {
        Some(v) if v >= 1 && v <= 16 => {}
        _ => return Err("version out of bounds".into()),
    }
    if let Some(p) = o.get("primary") {
        if *p != Value::Bool(true) {
            return Err("primary must be true".into());
        }
    }
    opt_text(o, "description")?;
    if let Some(u) = o.get("unavailable") {
        if !matches!(u.as_str(), Some("source_unavailable" | "unsupported" | "limit_exceeded")) {
            return Err("unavailable not enum".into());
        }
    }
    Ok(())
}

fn validate_preview_text(v: &Value) -> Result<(), String> {
    match v {
        Value::String(s)
            if s.chars().count() <= LIMIT_PREVIEW_TEXT && s.as_bytes().len() <= LIMIT_PREVIEW_TEXT =>
        {
            Ok(())
        }
        _ => Err("preview_text out of bounds".into()),
    }
}

/// `shareWorkflowPayloadSchema.shape.artifacts.element.parse(artifact)`.
pub fn validate_share_artifact(v: &Value) -> Result<(), String> {
    let o = v.as_object().ok_or("artifact not an object")?;
    let kind = o.get("kind").and_then(|k| k.as_str()).ok_or("kind missing")?;
    validate_common(o)?;
    match kind {
        "file" | "markdown" => {
            if !strict_keys(o, &FILE_KEYS) {
                return Err("file artifact has unknown keys".into());
            }
            if let Some(r) = o.get("resource_id") {
                match r {
                    Value::String(s) if !s.is_empty() && s.chars().count() <= 128 => {}
                    _ => return Err("resource_id out of bounds".into()),
                }
            }
            opt_text(o, "content_type")?;
            if let Some(p) = o.get("preview_text") {
                validate_preview_text(p)?;
            }
            if let Some(b) = o.get("bytes") {
                if !is_count(b) {
                    return Err("bytes not count".into());
                }
            }
        }
        "board" | "table" | "metrics" | "chart" => {
            if !strict_keys(o, &DATA_KEYS) {
                return Err("data artifact has unknown keys".into());
            }
            if let Some(s) = o.get("spec") {
                validate_spec(kind, s)?;
            }
            if let Some(items) = o.get("items") {
                let a = items.as_array().ok_or("items not array")?;
                if a.len() > LIMIT_ITEMS {
                    return Err("items over limit".into());
                }
                for i in a {
                    validate_item(i)?;
                }
            }
        }
        _ => return Err("unknown artifact kind".into()),
    }
    let _ = COMMON_KEYS;
    Ok(())
}

const RUN_PICK_KEYS: [&str; 8] = [
    "status", "usage", "phases", "currentPhase", "phaseNames", "phaseAlongside",
    "lastEventSequence", "truncated",
];
const ACTOR_KEYS: [&str; 6] = ["siteId", "ordinal", "name", "status", "phaseName", "model"];
const NODE_KEYS: [&str; 9] = [
    "siteId", "ordinal", "kind", "phase", "outcome", "cached", "actorSiteId", "actorOrdinal",
    "phaseName",
];

/// `shareWorkflowRunSchema.parse({...pick(run), actors, nodes})`.
/// The run comes from our own canonical reducer output, so sub-schema shape is
/// trusted; this enforces the public surface (picked keys, sessionId dropped,
/// 256-entry caps) exactly where the zod parse can fail in the original.
pub fn pick_share_workflow_run(run: &Value) -> Result<Value, String> {
    let o = run.as_object().ok_or("run not an object")?;
    let mut out = Map::new();
    for k in RUN_PICK_KEYS {
        if let Some(x) = o.get(k) {
            out.insert(k.into(), x.clone());
        }
    }
    let pick_each = |key: &str, allowed: &[&str]| -> Result<Vec<Value>, String> {
        let arr = o.get(key).and_then(|v| v.as_array()).ok_or(format!("run.{key} missing"))?;
        if arr.len() > 256 {
            return Err(format!("run.{key} over 256"));
        }
        arr.iter()
            .map(|e| {
                let eo = e.as_object().ok_or(format!("run.{key} entry not object"))?;
                let mut m = Map::new();
                for k in allowed {
                    if let Some(x) = eo.get(*k) {
                        m.insert((*k).into(), x.clone());
                    }
                }
                Ok(Value::Object(m))
            })
            .collect()
    };
    out.insert("actors".into(), Value::Array(pick_each("actors", &ACTOR_KEYS)?));
    out.insert("nodes".into(), Value::Array(pick_each("nodes", &NODE_KEYS)?));
    Ok(Value::Object(out))
}

// ---------- payload + content block (used by confirm-request validation) ----------

/// `shareWorkflowPayloadSchema` (strict).
pub fn validate_share_payload(v: &Value) -> Result<(), String> {
    let o = v.as_object().ok_or("payload not an object")?;
    const KEYS: [&str; 8] = [
        "name", "summary", "completion", "run", "graph", "duration_ms", "artifacts", "unavailable",
    ];
    if !o.keys().all(|k| KEYS.contains(&k.as_str())) {
        return Err("payload has unknown keys".into());
    }
    if !is_text(o.get("name").ok_or("name missing")?) {
        return Err("name not text".into());
    }
    if let Some(s) = o.get("summary") {
        match s {
            Value::String(t) if t.chars().count() <= LIMIT_SUMMARY => {}
            _ => return Err("summary over limit".into()),
        }
    }
    if !o.get("completion").map(|c| c.is_boolean()).unwrap_or(false) {
        return Err("completion missing".into());
    }
    if let Some(run) = o.get("run") {
        if !run.is_object() {
            return Err("run not an object".into());
        }
    }
    if let Some(g) = o.get("graph") {
        // Deviation: causalityGraph deep schema (create-workflow-display.ts) is not
        // ported; the graph is a pass-through from the producer row's display.
        if !g.is_object() {
            return Err("graph not an object".into());
        }
    }
    if let Some(d) = o.get("duration_ms") {
        if !is_count(d) {
            return Err("duration_ms not count".into());
        }
    }
    let artifacts = o
        .get("artifacts")
        .and_then(|a| a.as_array())
        .ok_or("artifacts missing")?;
    if artifacts.len() > LIMIT_ARTIFACTS {
        return Err("artifacts over limit".into());
    }
    for a in artifacts {
        validate_share_artifact(a)?;
    }
    if let Some(u) = o.get("unavailable") {
        if !matches!(u.as_str(), Some("source_unavailable" | "unsupported" | "limit_exceeded")) {
            return Err("unavailable not enum".into());
        }
    }
    Ok(())
}

fn block_id_ok(s: &str, prefix: &str) -> bool {
    s.strip_prefix(prefix)
        .map(|n| {
            !n.is_empty()
                && !n.starts_with('0')
                && n.bytes().all(|b| b.is_ascii_digit())
        })
        .unwrap_or(false)
}

/// `conversationShareContentBlockSchema`: workflow blocks fully validated
/// (incl. the v1/no-preview_text superRefine and the tool media/resource_ids
/// superRefine); tool-presentation display validated shallowly (kind must be a
/// public kind) until toolDisplay.ts lands with the tool snapshot lane.
pub fn validate_content_block(v: &Value) -> Result<(), String> {
    let o = v.as_object().ok_or("block not an object")?;
    const KEYS: [&str; 8] = [
        "id", "type", "version", "product_turn_id", "fallback_row_id", "captured_at",
        "resource_ids", "payload",
    ];
    if !o.keys().all(|k| KEYS.contains(&k.as_str())) {
        return Err("block has unknown keys".into());
    }
    let id = o.get("id").and_then(|x| x.as_str()).ok_or("id missing")?;
    if !block_id_ok(id, "share-content-") {
        return Err("block id malformed".into());
    }
    let type_ = o.get("type").and_then(|x| x.as_str()).ok_or("type missing")?;
    let version = o.get("version").and_then(|x| x.as_u64()).ok_or("version missing")?;
    let pt = o.get("product_turn_id").and_then(|x| x.as_str()).ok_or("product_turn_id missing")?;
    if !block_id_ok(pt, "share-product-turn-") {
        return Err("product_turn_id malformed".into());
    }
    match o.get("fallback_row_id").and_then(|x| x.as_u64()) {
        Some(n) if n >= 1 => {}
        _ => return Err("fallback_row_id not positive int".into()),
    }
    if !is_count(o.get("captured_at").ok_or("captured_at missing")?) {
        return Err("captured_at not count".into());
    }
    let resource_ids = o
        .get("resource_ids")
        .and_then(|x| x.as_array())
        .ok_or("resource_ids missing")?;
    if resource_ids.len() > 32 {
        return Err("resource_ids over 32".into());
    }
    for r in resource_ids {
        match r.as_str() {
            Some(s) if block_id_ok(s, "share-artifact-") => {}
            _ => return Err("resource id malformed".into()),
        }
    }
    let payload = o.get("payload").ok_or("payload missing")?;
    match type_ {
        "workflow" => {
            if version != 1 && version != 2 {
                return Err("workflow block version not 1|2".into());
            }
            validate_share_payload(payload)?;
            if version == 1 {
                if let Some(artifacts) = payload.get("artifacts").and_then(|a| a.as_array()) {
                    for a in artifacts {
                        if a.get("preview_text").is_some() {
                            return Err("text previews require workflow content version 2".into());
                        }
                    }
                }
            }
        }
        "tool-presentation" => {
            if version != 1 {
                return Err("tool-presentation block version must be 1".into());
            }
            let p = payload.as_object().ok_or("tool payload not an object")?;
            if !p.keys().all(|k| k == "display" || k == "agent_type" || k == "app_name" || k == "images") {
                return Err("tool payload has unknown keys".into());
            }
            if let Some(d) = p.get("display") {
                super::tool_display::validate_share_tool_display(d)
                    .map_err(|_| "tool display invalid".to_string())?;
            }
            if let Some(a) = p.get("agent_type") {
                match a.as_str() {
                    Some(s) if !s.trim().is_empty() && s.trim().chars().count() <= 256 => {}
                    _ => return Err("agent_type out of bounds".into()),
                }
            }
            if let Some(a) = p.get("app_name") {
                match a.as_str() {
                    Some(s) if !s.trim().is_empty() && s.trim().chars().count() <= 512 => {}
                    _ => return Err("app_name out of bounds".into()),
                }
            }
            let mut used: Vec<String> = Vec::new();
            if let Some(images) = p.get("images") {
                let images = images.as_array().ok_or("images not array")?;
                if images.len() > 32 {
                    return Err("images over 32".into());
                }
                for img in images {
                    let io = img.as_object().ok_or("image not object")?;
                    if !io.keys().all(|k| k == "resource_id" || k == "mime_type") {
                        return Err("image has unknown keys".into());
                    }
                    let rid = io.get("resource_id").and_then(|r| r.as_str()).ok_or("resource_id missing")?;
                    if !block_id_ok(rid, "share-artifact-") {
                        return Err("image resource_id malformed".into());
                    }
                    let mime = io.get("mime_type").and_then(|m| m.as_str()).ok_or("mime_type missing")?;
                    let lower = mime.to_lowercase();
                    if !lower.starts_with("image/")
                        || !lower[6..].bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'+' || b == b'-')
                        || lower.len() <= 6
                    {
                        return Err("image mime_type malformed".into());
                    }
                    used.push(rid.to_string());
                }
            }
            // superRefine: resource_ids must equal the used image ids exactly.
            let ids: Vec<&str> = resource_ids.iter().filter_map(|r| r.as_str()).collect();
            if ids.len() != used.len()
                || !ids.iter().all(|i| used.iter().any(|u| u == i))
                || !used.iter().all(|u| ids.contains(&u.as_str()))
            {
                return Err("tool media references must match resource_ids".into());
            }
        }
        _ => return Err("block type unknown".into()),
    }
    Ok(())
}
