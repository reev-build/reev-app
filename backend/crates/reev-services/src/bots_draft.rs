//! Draft-option builders from botsService.ts plus session/sessionModeOptions.ts.
//!
//! Pure parts (mode resolution, draft normalization) are free functions; the builders take a
//! host-injected trait for remote connectivity, active-task reads and context writes.

use crate::bots_core::normalize_draft_options;
use crate::bots_workspace::{normalize_agent_provider_to_zcode_agent, BOT_FORCED_MODE, DEFAULT_BOT_ZCODE_PROVIDER};
use serde_json::{json, Map, Value};

// ---------- session/sessionModeOptions.ts ----------

const CANONICAL_SESSION_MODES: [&str; 12] = [
    "default", "yolo", "guarded", "plan", "edit", "acceptEdits", "auto", "dontAsk",
    "bypassPermissions", "autoEdit", "build", "twop",
];

fn read_trimmed_string(v: Option<&Value>) -> Option<String> {
    let s = v?.as_str()?.trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

/// Provider-native modeIds and persisted session modes are different enums; map legacy ids back
/// to their semantic session mode before matching against live config options.
pub fn normalize_persisted_session_mode(mode_id: Option<&str>) -> Option<&'static str> {
    let id = mode_id?.trim();
    if id.is_empty() {
        return None;
    }
    if let Some(m) = CANONICAL_SESSION_MODES.iter().find(|m| **m == id) {
        return Some(m);
    }
    Some(match id {
        "read-only" | "read_only" => "plan",
        "auto_edit" | "auto-edit" | "autoEdit" | "accept_edits" | "accept-edits" => "acceptEdits",
        "full-auto" | "full_auto" => "yolo",
        "agent" => return None,
        "agent-full-access" | "agent_full_access" | "full-access" | "full_access" => "bypassPermissions",
        _ => return None,
    })
}

/// `resolveProviderModeIdFromConfigOptions`: exact match on the mode select first, then a
/// semantic match through the persisted-mode mapping.
pub fn resolve_provider_mode_id_from_config_options(config_options: &[Value], mode_id: Option<&str>) -> Option<String> {
    let requested = mode_id?.trim();
    if requested.is_empty() {
        return None;
    }
    let candidates: Vec<&Value> = config_options
        .iter()
        .find(|o| o.get("category").and_then(Value::as_str) == Some("mode") && o.get("type").and_then(Value::as_str) == Some("select"))
        .and_then(|o| o.get("options"))
        .and_then(Value::as_array)
        .map(|a| a.iter().collect())
        .unwrap_or_default();
    if let Some(exact) = candidates.iter().find(|c| c.get("value").and_then(Value::as_str) == Some(requested)) {
        return exact.get("value").and_then(Value::as_str).map(String::from);
    }
    let persisted = normalize_persisted_session_mode(Some(requested))?;
    candidates
        .iter()
        .find(|c| normalize_persisted_session_mode(c.get("value").and_then(Value::as_str)) == Some(persisted))
        .and_then(|c| c.get("value").and_then(Value::as_str))
        .map(String::from)
}

// ---------- botsService.ts pure helpers ----------

/// `findSelectConfigOption`: thoughtLevel maps to the thought_level category; matches by
/// category or id.
pub fn find_select_config_option<'a>(options: &'a [Value], config_id: &str) -> Option<&'a Value> {
    let category = if config_id == "thoughtLevel" { "thought_level" } else { config_id };
    options.iter().find(|item| {
        item.get("type").and_then(Value::as_str) == Some("select")
            && (item.get("category").and_then(Value::as_str) == Some(category)
                || item.get("id").and_then(Value::as_str) == Some(category))
    })
}

/// `readConfigSelectCurrentValue`.
pub fn read_config_select_current_value(options: &[Value], config_id: &str) -> Option<String> {
    find_select_config_option(options, config_id)
        .and_then(|o| o.get("currentValue"))
        .and_then(Value::as_str)
        .map(String::from)
}

/// `resolveSupportedDraftMode`.
pub fn resolve_supported_draft_mode(options: &[Value], mode: Option<&str>, provider: &str) -> Option<String> {
    let _ = provider;
    let mode = mode?;
    resolve_provider_mode_id_from_config_options(options, Some(mode)).map(|_| mode.to_string())
}

/// The botsService-local `normalizeBotDraftOptions`: keep every field, force the provider to
/// ZCode Agent (legacy third-party CLI providers must not leak into /new).
pub fn normalize_bot_draft_options(draft_options: &Value) -> Value {
    let mut m = draft_options.as_object().cloned().unwrap_or_default();
    let provider = normalize_agent_provider_to_zcode_agent(draft_options.get("provider").and_then(Value::as_str));
    m.insert("provider".into(), json!(provider));
    Value::Object(m)
}

// ---------- builders (host-injected) ----------

#[derive(Debug, Clone, Default)]
pub struct DraftContext {
    pub workspace_path: String,
    pub workspace_identity: Option<String>,
    pub host_id: Option<String>,
    pub group: bool,
    pub active_task_id: Option<String>,
    pub draft_options: Option<Value>,
}

/// Host services the builders need (see the original's isRemoteWorkspaceConnected,
/// readContextActiveTaskMeta, listActiveTaskConfigOptions, taskService.getTaskModelSelection and
/// writeContext).
pub trait DraftOptionsHost {
    fn is_remote_connected(&self, ctx: &DraftContext) -> bool;
    /// The active task's provider, if a task exists.
    fn active_task_provider(&self, ctx: &DraftContext) -> Option<String>;
    /// Live config options for the task; errors in the original collapse to an empty list.
    fn list_config_options(&self, ctx: &DraftContext, task_id: &str) -> Vec<Value>;
    fn task_model_selection(&self, ctx: &DraftContext, task_id: &str) -> Option<Value>;
    fn write_context(&self, ctx: &DraftContext);
}

/// `buildInitializedDraftOptions`: a disconnected remote workspace gets only the provider; the
/// draft must not silently claim a remote runtime. Groups default to "default", DMs to yolo.
pub fn build_initialized_draft_options<H: DraftOptionsHost + ?Sized>(host: &H, ctx: &DraftContext, provider: Option<&str>) -> Value {
    let requested = normalize_agent_provider_to_zcode_agent(provider.or(Some(DEFAULT_BOT_ZCODE_PROVIDER)));
    if ctx.workspace_identity.is_some() && !host.is_remote_connected(ctx) {
        return json!({ "provider": requested });
    }
    let mut m = Map::new();
    m.insert("provider".into(), json!(requested));
    let mode = if ctx.group { "default" } else { BOT_FORCED_MODE };
    m.insert("mode".into(), json!(mode));
    Value::Object(m)
}

/// `buildActiveTaskDraftOptions`: inherit the domain selection (provider, real model selection,
/// explicit thought level) from the active task, never the display value; the mode is always
/// re-resolved against the live config options and bots hard-lock yolo outside groups.
pub fn build_active_task_draft_options<H: DraftOptionsHost + ?Sized>(host: &H, ctx: &DraftContext) -> Value {
    let provider = if ctx.active_task_id.is_some() { host.active_task_provider(ctx) } else { None };
    let Some(task_id) = ctx.active_task_id.clone() else {
        return ctx
            .draft_options
            .as_ref()
            .map(normalize_bot_draft_options)
            .unwrap_or_else(|| build_initialized_draft_options(host, ctx, None));
    };
    let Some(active_provider) = provider else {
        return ctx
            .draft_options
            .as_ref()
            .map(normalize_bot_draft_options)
            .unwrap_or_else(|| build_initialized_draft_options(host, ctx, None));
    };
    let config_options = host.list_config_options(ctx, &task_id);
    let resolved = normalize_agent_provider_to_zcode_agent(Some(&active_provider));
    let base_mode = if ctx.group { "default" } else { BOT_FORCED_MODE };
    let forced_mode = resolve_supported_draft_mode(&config_options, Some(base_mode), resolved);
    let model_selection = host.task_model_selection(ctx, &task_id);
    let mut m = Map::new();
    m.insert("provider".into(), json!(resolved));
    if let Some(sel) = model_selection {
        m.insert("modelSelection".into(), sel);
    }
    if let Some(mode) = forced_mode {
        m.insert("mode".into(), json!(mode));
    }
    Value::Object(m)
}

/// `ensureDraftOptions`: normalize a stored draft and persist the provider fix, or build and
/// persist an initialized draft.
pub fn ensure_draft_options<H: DraftOptionsHost + ?Sized>(host: &H, ctx: &mut DraftContext) -> Value {
    if let Some(existing) = ctx.draft_options.clone() {
        let normalized = normalize_bot_draft_options(&existing);
        if normalized.get("provider") != existing.get("provider") {
            ctx.draft_options = Some(normalized.clone());
            host.write_context(ctx);
        }
        return normalized;
    }
    let draft = build_initialized_draft_options(host, ctx, None);
    ctx.draft_options = Some(draft.clone());
    host.write_context(ctx);
    draft
}

/// `writeDraftOptions`.
pub fn write_draft_options<H: DraftOptionsHost + ?Sized>(host: &H, ctx: &mut DraftContext, draft_options: &Value) -> Value {
    let normalized = normalize_bot_draft_options(draft_options);
    ctx.draft_options = Some(normalized.clone());
    host.write_context(ctx);
    normalized
}

/// The config.ts `normalizeBotDraftOptions` (strict shape) is re-exported for callers that need
/// the storage-facing variant.
pub use crate::bots_core::normalize_draft_options as normalize_draft_options_strict;
