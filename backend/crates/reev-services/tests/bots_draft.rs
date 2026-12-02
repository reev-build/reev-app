use reev_services::bots_draft::*;
use serde_json::{json, Value};
use std::cell::RefCell;

fn mode_options(values: &[&str]) -> Value {
    json!({
        "type": "select",
        "category": "mode",
        "options": values.iter().map(|v| json!({"value": v, "name": v})).collect::<Vec<_>>(),
        "currentValue": values.first().copied().unwrap_or(""),
    })
}

#[test]
fn persisted_mode_mapping_covers_legacy_ids() {
    assert_eq!(normalize_persisted_session_mode(Some("default")), Some("default"));
    assert_eq!(normalize_persisted_session_mode(Some("read-only")), Some("plan"));
    assert_eq!(normalize_persisted_session_mode(Some("accept_edits")), Some("acceptEdits"));
    assert_eq!(normalize_persisted_session_mode(Some("full-auto")), Some("yolo"));
    assert_eq!(normalize_persisted_session_mode(Some("agent-full-access")), Some("bypassPermissions"));
    assert_eq!(normalize_persisted_session_mode(Some("agent")), None);
    assert_eq!(normalize_persisted_session_mode(Some("  ")), None);
    assert_eq!(normalize_persisted_session_mode(None), None);
}

#[test]
fn provider_mode_id_prefers_exact_then_semantic() {
    let opts = vec![mode_options(&["plan", "acceptEdits", "yolo"])];
    assert_eq!(resolve_provider_mode_id_from_config_options(&opts, Some("yolo")).as_deref(), Some("yolo"));
    assert_eq!(resolve_provider_mode_id_from_config_options(&opts, Some("read-only")).as_deref(), Some("plan"));
    assert_eq!(resolve_provider_mode_id_from_config_options(&opts, Some("agent")), None);
    assert_eq!(resolve_provider_mode_id_from_config_options(&[], Some("yolo")), None);
}

#[test]
fn supported_draft_mode_drops_unknown_modes() {
    let opts = vec![mode_options(&["default", "yolo"])];
    assert_eq!(resolve_supported_draft_mode(&opts, Some("yolo"), "glm").as_deref(), Some("yolo"));
    assert_eq!(resolve_supported_draft_mode(&opts, Some("nope"), "glm"), None);
    assert_eq!(resolve_supported_draft_mode(&opts, None, "glm"), None);
}

#[test]
fn normalize_draft_forces_zcode_provider_and_keeps_fields() {
    let draft = json!({"provider": "claude-code", "mode": "default", "modelSelection": {"providerId": "p", "modelId": "m"}});
    let n = normalize_bot_draft_options(&draft);
    assert_eq!(n["provider"], "glm");
    assert_eq!(n["mode"], "default");
    assert_eq!(n["modelSelection"]["modelId"], "m");
}

struct Host {
    connected: bool,
    task_provider: Option<String>,
    options: Vec<Value>,
    selection: Option<Value>,
    writes: RefCell<Vec<Value>>,
}

impl DraftOptionsHost for Host {
    fn is_remote_connected(&self, _ctx: &DraftContext) -> bool { self.connected }
    fn active_task_provider(&self, _ctx: &DraftContext) -> Option<String> { self.task_provider.clone() }
    fn list_config_options(&self, _ctx: &DraftContext, _id: &str) -> Vec<Value> { self.options.clone() }
    fn task_model_selection(&self, _ctx: &DraftContext, _id: &str) -> Option<Value> { self.selection.clone() }
    fn write_context(&self, ctx: &DraftContext) { self.writes.borrow_mut().push(ctx.draft_options.clone().unwrap()); }
}

fn base() -> Host {
    Host { connected: true, task_provider: None, options: vec![], selection: None, writes: RefCell::new(vec![]) }
}

#[test]
fn initialized_draft_group_default_dm_yolo_and_disconnected_remote() {
    let h = base();
    let mut ctx = DraftContext::default();
    let v = build_initialized_draft_options(&h, &ctx, None);
    assert_eq!(v, json!({"provider": "glm", "mode": "yolo"}));
    ctx.group = true;
    assert_eq!(build_initialized_draft_options(&h, &ctx, Some("claude-code")), json!({"provider": "glm", "mode": "default"}));
    let mut remote = ctx.clone();
    remote.workspace_identity = Some("h/w".into());
    let hc = Host { connected: false, ..base() };
    assert_eq!(build_initialized_draft_options(&hc, &remote, None), json!({"provider": "glm"}));
}

#[test]
fn active_task_draft_inherits_selection_and_forces_supported_mode() {
    let h = Host {
        task_provider: Some("codex".into()),
        options: vec![mode_options(&["default", "plan"])],
        selection: Some(json!({"providerId": "p", "modelId": "m", "options": {"reasoningLevel": "high"}})),
        ..base()
    };
    let mut ctx = DraftContext { group: true, active_task_id: Some("t1".into()), ..Default::default() };
    let v = build_active_task_draft_options(&h, &ctx);
    assert_eq!(v["provider"], "glm");
    assert_eq!(v["modelSelection"]["options"]["reasoningLevel"], "high");
    assert_eq!(v["mode"], "default");
    ctx.group = false;
    let v2 = build_active_task_draft_options(&h, &ctx);
    assert_eq!(v2.get("mode"), None, "yolo not in config options, so it is dropped");
}

#[test]
fn active_task_missing_falls_back_to_stored_or_initialized() {
    let h = base();
    let ctx = DraftContext { draft_options: Some(json!({"provider": "old", "mode": "default"})), ..Default::default() };
    assert_eq!(build_active_task_draft_options(&h, &ctx), json!({"provider": "glm", "mode": "default"}));
    let ctx2 = DraftContext { active_task_id: Some("t".into()), group: true, ..Default::default() };
    assert_eq!(build_active_task_draft_options(&h, &ctx2), json!({"provider": "glm", "mode": "default"}));
}

#[test]
fn ensure_draft_persists_provider_fix_only_when_changed() {
    let h = base();
    let mut ctx = DraftContext { draft_options: Some(json!({"provider": "old"})) , ..Default::default() };
    let v = ensure_draft_options(&h, &mut ctx);
    assert_eq!(v["provider"], "glm");
    assert_eq!(h.writes.borrow().len(), 1);
    let _ = ensure_draft_options(&h, &mut ctx);
    assert_eq!(h.writes.borrow().len(), 1, "no rewrite when the provider is already ZCode Agent");
    let mut empty = DraftContext::default();
    let v = ensure_draft_options(&h, &mut empty);
    assert_eq!(v, json!({"provider": "glm", "mode": "yolo"}));
    assert_eq!(h.writes.borrow().len(), 2);
}

#[test]
fn write_draft_normalizes_and_persists() {
    let h = base();
    let mut ctx = DraftContext::default();
    let v = write_draft_options(&h, &mut ctx, &json!({"provider": "x", "mode": "default"}));
    assert_eq!(v["provider"], "glm");
    assert_eq!(ctx.draft_options.as_ref().unwrap()["mode"], "default");
    assert_eq!(h.writes.borrow().len(), 1);
}

#[test]
fn find_select_matches_thought_level_category_or_id() {
    let opts = vec![
        json!({"type": "select", "category": "thought_level", "currentValue": "high"}),
        json!({"type": "number", "category": "mode"}),
    ];
    assert_eq!(read_config_select_current_value(&opts, "thoughtLevel").as_deref(), Some("high"));
    assert!(find_select_config_option(&opts, "mode").is_none(), "non-select entries do not match");
}
