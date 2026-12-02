//! gen-ui hub channel (state slice): shared/src/gen-ui/contract.ts validation +
//! services/gen-ui state storage semantics over an injected store (reev-data owns persistence).
//!
//! Out of scope here by design: readDocument (executor Host file reads), prepareSandbox
//! (desktop Electron sandbox; Android renders the option-A declarative schema instead), the
//! tweak protocol and style variables (presentation layer). buildGenUiModelContext /
//! stripGenUiModelContext are ported as pure helpers; the send-time append call site lives in
//! the engine/hub, not in this crate.

use crate::{ServiceError, ServiceResult};
use serde_json::{json, Map, Value};
use std::sync::{Arc, Mutex};

pub const GEN_UI_HTML_MAX_BYTES: usize = 5_000_000;
pub const GEN_UI_STATE_MAX_BYTES: usize = 16 * 1024;
pub const GEN_UI_STATE_MAX_ENTRIES: usize = 100;
pub const GEN_UI_CONTEXT_MAX_BYTES: usize = 64 * 1024;
pub const GEN_UI_STATE_CONTEXT_KEY: &str = "zcode/genUiState";
pub const GEN_UI_TWEAK_CONTEXT_KEY: &str = "zcode/genUiTweaks";
pub const GEN_UI_STYLE_CONTEXT_KEY: &str = "zcode/genUiStyles";
pub const GEN_UI_STATE_METHOD: &str = "zcode/gen-ui/state";
pub const GEN_UI_FOLLOW_UP_METHOD: &str = "zcode/gen-ui/follow-up";
/// Message `source.kind` for widget-originated user input. Widget actions may only produce
/// user-visible, user-confirmed messages with this tag (no auto-send, no tool calls).
pub const GEN_UI_MESSAGE_SOURCE_KIND: &str = "genUi";
pub const GEN_UI_STATIC_DOMAINS: [&str; 7] = [
    "cdnjs.cloudflare.com",
    "esm.sh",
    "cdn.jsdelivr.net",
    "unpkg.com",
    "fonts.googleapis.com",
    "fonts.gstatic.com",
    "fonts.bunny.net",
];

/// JS string length (UTF-16 code units), which is what zod .min/.max and String.length measure.
pub(crate) fn js_len(s: &str) -> usize {
    s.encode_utf16().count()
}

fn inv<T>(msg: &str) -> ServiceResult<T> {
    Err(ServiceError::Invalid(msg.to_string()))
}

/// `genUiPathSchema`: wire-format check only; the executor owns normalization and filesystem
/// authorization. Exact failure message from the original refine.
pub const GEN_UI_PATH_MESSAGE: &str = "Expected an absolute executor path to a lowercase-hyphenated HTML file";

pub fn is_valid_gen_ui_path(path: &str) -> bool {
    if path.is_empty() || js_len(path) > 4096 {
        return false;
    }
    if path.contains('\0') || path.contains('\r') || path.contains('\n') {
        return false;
    }
    let absolute = path.starts_with('/')
        || path.starts_with("\\\\")
        || (path.len() >= 3
            && path.as_bytes()[0].is_ascii_alphabetic()
            && path.as_bytes()[1] == b':'
            && (path.as_bytes()[2] == b'/' || path.as_bytes()[2] == b'\\'));
    if !absolute {
        return false;
    }
    let segments: Vec<&str> = path.split(['/', '\\']).collect();
    if segments.iter().any(|s| *s == "..") {
        return false;
    }
    let Some(base) = segments.last() else { return false };
    let Some(stem) = base.strip_suffix(".html") else { return false };
    let mut parts = stem.split('-');
    let first = parts.next().unwrap_or("");
    !first.is_empty()
        && first.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && parts.all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
}

pub fn validate_gen_ui_path(path: &str) -> ServiceResult<()> {
    if is_valid_gen_ui_path(path) {
        Ok(())
    } else {
        inv(GEN_UI_PATH_MESSAGE)
    }
}

fn field_string<'a>(obj: &'a Map<String, Value>, key: &str, max: usize, required: bool) -> ServiceResult<Option<&'a str>> {
    match obj.get(key) {
        Some(Value::String(s)) => {
            if s.is_empty() || js_len(s) > max {
                return inv(&format!("{key} must be 1..={max} characters"));
            }
            Ok(Some(s))
        }
        Some(_) => inv(&format!("{key} must be a string")),
        None if required => inv(&format!("{key} is required")),
        None => Ok(None),
    }
}

fn scope_fields(v: &Value) -> ServiceResult<(&str, Option<&str>, &str)> {
    let obj = v.as_object().ok_or_else(|| ServiceError::Invalid("scope must be an object".into()))?;
    let workspace_path = field_string(obj, "workspacePath", 4096, true)?.unwrap();
    let workspace_identity = field_string(obj, "workspaceIdentity", 4096, false)?;
    let session_id = field_string(obj, "sessionId", 512, true)?.unwrap();
    Ok((workspace_path, workspace_identity, session_id))
}

/// `genUiScopeSchema`.
pub fn validate_gen_ui_scope(v: &Value) -> ServiceResult<()> {
    scope_fields(v)?;
    Ok(())
}

/// `genUiStateTargetSchema` (scope + path).
pub fn validate_gen_ui_target(v: &Value) -> ServiceResult<()> {
    scope_fields(v)?;
    let obj = v.as_object().unwrap();
    let path = field_string(obj, "path", 4096, true)?.unwrap();
    validate_gen_ui_path(path)
}

/// `genUiWidgetStateSchema`: strict {modelContent?, privateContent?} with null defaults, JSON-only
/// values (guaranteed by Value), serialized size <= 16 KiB. Returns the normalized record
/// (both keys present, modelContent first).
pub fn normalize_gen_ui_widget_state(v: &Value) -> ServiceResult<Value> {
    let obj = v.as_object().ok_or_else(|| ServiceError::Invalid("state must be an object".into()))?;
    for k in obj.keys() {
        if k != "modelContent" && k != "privateContent" {
            return inv("unrecognized key in widget state");
        }
    }
    let out = json!({
        "modelContent": obj.get("modelContent").cloned().unwrap_or(Value::Null),
        "privateContent": obj.get("privateContent").cloned().unwrap_or(Value::Null),
    });
    let serialized = serde_json::to_string(&out).map_err(|_| ServiceError::ui("reev.error.WIDGET_STATE_INVALID", "Widget state must contain JSON values only"))?;
    if serialized.len() > GEN_UI_STATE_MAX_BYTES {
        return inv("Widget state exceeds 16 KiB");
    }
    Ok(out)
}

/// `buildGenUiScopeKey`: JSON.stringify([identity?.trim() || workspacePath, sessionId]).
pub fn build_gen_ui_scope_key(scope: &Value) -> ServiceResult<String> {
    let (workspace_path, workspace_identity, session_id) = scope_fields(scope)?;
    let head = workspace_identity.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(workspace_path);
    Ok(serde_json::to_string(&json!([head, session_id])).unwrap())
}

/// `buildGenUiStateKey`.
pub fn build_gen_ui_state_key(target: &Value) -> ServiceResult<String> {
    let scope_key = build_gen_ui_scope_key(target)?;
    let path = target.get("path").and_then(Value::as_str).unwrap_or_default();
    Ok(serde_json::to_string(&json!([scope_key, path])).unwrap())
}

/// `buildGenUiModelContext`: newest-100 by path-sorted entries, only non-null modelContent,
/// cumulative JSON length (UTF-16 units) capped at 64 KiB, wrapped in the untrusted-state block
/// with `<` escaped. Deviation: JS localeCompare is approximated by byte ordering (equal for
/// ASCII paths).
pub fn build_gen_ui_model_context(entries: &[Value]) -> String {
    let mut sorted: Vec<&Value> = entries.iter().collect();
    sorted.sort_by(|a, b| {
        a.get("path").and_then(Value::as_str).unwrap_or("").as_bytes().cmp(b.get("path").and_then(Value::as_str).unwrap_or("").as_bytes())
    });
    let mut selected: Vec<Value> = Vec::new();
    for entry in sorted.into_iter().take(GEN_UI_STATE_MAX_ENTRIES) {
        let Ok(state) = normalize_gen_ui_widget_state(entry.get("state").unwrap_or(&Value::Null)) else { continue };
        if state.get("modelContent").is_none_or(Value::is_null) {
            continue;
        }
        let next = json!({"path": entry.get("path").cloned().unwrap_or(Value::Null), "state": state["modelContent"].clone()});
        let mut candidate = selected.clone();
        candidate.push(next.clone());
        if js_len(&serde_json::to_string(&candidate).unwrap()) > GEN_UI_CONTEXT_MAX_BYTES {
            break;
        }
        selected.push(next);
    }
    if selected.is_empty() {
        return String::new();
    }
    let body = serde_json::to_string(&selected).unwrap().replace('<', "\\u003c");
    format!("<untrusted_gen_ui_state>\n{body}\n</untrusted_gen_ui_state>")
}

/// `stripGenUiModelContext`: removes a trailing, well-formed state block; anything malformed
/// stays (the user-visible message is never altered on a guess).
pub fn strip_gen_ui_model_context(content: &str) -> String {
    const CLOSE: &str = "</untrusted_gen_ui_state>";
    const OPEN: &str = "\n\n<untrusted_gen_ui_state>\n";
    let trimmed = content.trim_end();
    let Some(head) = trimmed.strip_suffix(CLOSE) else { return content.to_string() };
    let Some(head) = head.strip_suffix('\n') else { return content.to_string() };
    let Some(start) = head.find(OPEN) else { return content.to_string() };
    let inner = &head[start + OPEN.len()..];
    let ok = serde_json::from_str::<Value>(inner)
        .ok()
        .and_then(|v| v.as_array().cloned())
        .filter(|a| a.len() <= GEN_UI_STATE_MAX_ENTRIES)
        .map(|a| {
            a.iter().all(|e| {
                e.as_object()
                    .filter(|o| o.len() == 2 && o.contains_key("path") && o.contains_key("state"))
                    .and_then(|o| o.get("path"))
                    .and_then(Value::as_str)
                    .map(is_valid_gen_ui_path)
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false);
    if ok {
        content[..start].to_string()
    } else {
        content.to_string()
    }
}

/// `genUiFollowUpSchema` (widget-originated follow-up; the hub only validates — sending the
/// user-confirmed message tagged `genUi` is the client's side).
pub fn validate_gen_ui_follow_up(v: &Value) -> ServiceResult<()> {
    let obj = v.as_object().ok_or_else(|| ServiceError::Invalid("follow-up must be an object".into()))?;
    for k in obj.keys() {
        if k != "prompt" && k != "title" {
            return inv("unrecognized key in follow-up");
        }
    }
    match obj.get("prompt") {
        Some(Value::String(p)) => {
            let t = p.trim();
            if t.is_empty() || js_len(t) > 64 * 1024 {
                return inv("prompt must be 1..=65536 characters after trim");
            }
        }
        Some(_) => return inv("prompt must be a string"),
        None => return inv("prompt is required"),
    }
    field_string(obj, "title", 250, false)?;
    Ok(())
}

// ---------- services/gen-ui state storage (hub side) ----------

/// Injected persistence (ports.ts `GenUiStateStorage` minus the event, which the RPC layer
/// publishes). reev-data implements this over SQLite with its own record cap (the original's
/// 96 KiB MAX_RECORD_BYTES), atomic replacement and cross-process serialization.
pub trait GenUiStateStore: Send + Sync {
    /// Newest-first entries for the scope (already capped at GEN_UI_STATE_MAX_ENTRIES by the
    /// service); each entry is {path, state, updatedAt}.
    fn list_records(&self, scope_key: &str) -> ServiceResult<Vec<Value>>;
    fn read_record(&self, scope_key: &str, path: &str) -> ServiceResult<Option<Value>>;
    /// Persist one record; the service supplies target/state/updatedAt.
    fn write_record(&self, scope_key: &str, target: &Value, state: &Value, updated_at: f64) -> ServiceResult<()>;
    /// Evict all records for the scope key except the given paths.
    fn retain_records(&self, scope_key: &str, keep_paths: &[String]) -> ServiceResult<()>;
}

pub struct GenUiService {
    store: Arc<dyn GenUiStateStore>,
    /// Serializes set_state per scope key (the original's per-scope promise queue + file lock).
    lock: Mutex<()>,
    now: Box<dyn Fn() -> f64 + Send + Sync>,
}

impl GenUiService {
    pub fn new(store: Arc<dyn GenUiStateStore>) -> Self {
        Self::with_clock(store, Box::new(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as f64)
                .unwrap_or(0.0)
        }))
    }
    pub fn with_clock(store: Arc<dyn GenUiStateStore>, now: Box<dyn Fn() -> f64 + Send + Sync>) -> Self {
        Self { store, lock: Mutex::new(()), now }
    }

    /// `getState`.
    pub fn get_state(&self, target: &Value) -> ServiceResult<Value> {
        validate_gen_ui_target(target)?;
        let scope_key = build_gen_ui_scope_key(target)?;
        let path = target.get("path").and_then(Value::as_str).unwrap_or_default();
        Ok(self
            .store
            .read_record(&scope_key, path)?
            .and_then(|r| r.get("state").cloned())
            .unwrap_or(Value::Null))
    }

    /// `setState`: full-snapshot write; evicts oldest records past 100 (newest by updatedAt);
    /// updatedAt is monotonic per scope. Returns {target, state} for the onStateChanged event.
    pub fn set_state(&self, target: &Value, state: &Value) -> ServiceResult<Value> {
        validate_gen_ui_target(target)?;
        let state = normalize_gen_ui_widget_state(state)?;
        let scope_key = build_gen_ui_scope_key(target)?;
        let path = target.get("path").and_then(Value::as_str).unwrap_or_default().to_string();
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let existing = self.store.list_records(&scope_key)?;
        let latest = existing.iter().filter_map(|r| r.get("updatedAt").and_then(Value::as_f64)).fold(0.0_f64, f64::max);
        let updated_at = ((self.now)() as f64).max(latest + 1.0);
        self.store.write_record(&scope_key, target, &state, updated_at)?;
        // Keep the newest 100 including the write; evict the rest.
        let mut kept: Vec<(String, f64)> = existing
            .iter()
            .filter_map(|r| {
                let p = r.get("path").and_then(Value::as_str)?.to_string();
                let u = r.get("updatedAt").and_then(Value::as_f64).unwrap_or(0.0);
                (p != path).then_some((p, u))
            })
            .collect();
        kept.push((path, updated_at));
        kept.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        let keep: Vec<String> = kept.into_iter().take(GEN_UI_STATE_MAX_ENTRIES).map(|(p, _)| p).collect();
        self.store.retain_records(&scope_key, &keep)?;
        Ok(json!({"target": target, "state": state}))
    }

    /// `listState`: newest-first, capped at 100, projected to {path, state}.
    pub fn list_state(&self, scope: &Value) -> ServiceResult<Value> {
        validate_gen_ui_scope(scope)?;
        let scope_key = build_gen_ui_scope_key(scope)?;
        let mut records = self.store.list_records(&scope_key)?;
        records.sort_by(|a, b| {
            let u = |r: &Value| r.get("updatedAt").and_then(Value::as_f64).unwrap_or(0.0);
            u(b).partial_cmp(&u(a)).unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok(Value::Array(
            records
                .into_iter()
                .take(GEN_UI_STATE_MAX_ENTRIES)
                .map(|r| json!({"path": r.get("path").cloned().unwrap_or(Value::Null), "state": r.get("state").cloned().unwrap_or(Value::Null)}))
                .collect(),
        ))
    }
}
