//! Highspeed card service behavior tests (semantics from highspeedCardService.ts; the TS package
//! has no service-level contract test).
use reev_services::highspeed as hs;
use serde_json::{json, Value};
use std::sync::Arc;

fn svc(scenario: &str) -> hs::HighspeedCardService {
    hs::HighspeedCardService::new(hs::HighspeedOptions {
        transport: Arc::new(hs::MockTransport::new(scenario)),
        ..Default::default()
    })
}
fn params() -> Value {
    json!({"taskId": "t1", "providerId": "account:zai-individual-coding-plan", "model": "glm-x", "reasoningLevel": "high"})
}

#[test]
fn automation_turns_never_draw() {
    let s = svc("hit-fast");
    let mut p = params();
    p["automationId"] = json!("a1");
    let r = s.call("prepareTurn", &[p]).unwrap();
    assert_eq!(r, json!({"kind": "fallback", "reason": "automation", "nextDrawAt": Value::Null}));
}

#[test]
fn non_whitelisted_provider_degrades_without_drawing() {
    let s = svc("hit-fast");
    let mut p = params();
    p["providerId"] = json!("account:some-custom");
    let r = s.call("prepareTurn", &[p]).unwrap();
    assert_eq!(r["kind"], json!("fallback"));
    assert_eq!(r["reason"], json!("unavailable"));
}

#[test]
fn draw_hit_accelerates_with_full_execution_material() {
    let s = svc("hit-fast");
    let r = s.call("prepareTurn", &[params()]).unwrap();
    assert_eq!(r["kind"], json!("accelerated"));
    assert_eq!(r["card"]["taskId"], json!("t1"));
    assert_eq!(r["card"]["provider"], json!("builtin:zai-coding-plan"));
    assert_eq!(r["card"]["model"], json!("glm-x"));
    let ex = &r["execution"];
    // Endpoint swap only: hidden provider id, request model, session reasoning level kept.
    assert_eq!(ex["modelSelection"], json!({"providerId": "account:zai-highspeed-card", "modelId": "glm-x", "options": {"reasoningLevel": "high"}}));
    assert_eq!(ex["requestAuth"]["apiKey"], json!("mock-zcode-jwt"));
    let headers = &ex["requestAuth"]["headers"];
    assert_eq!(headers["Authorization"], json!("Bearer mock-zcode-jwt"));
    assert_eq!(headers["X-Bigmodel-Authorization"], json!("Bearer mock-coding-plan-jwt"));
    assert_eq!(headers["Bigmodel-Target-Type"], json!("PERSONAL"));
    assert_eq!(headers["X-Highspeed-Card-ID"], r["card"]["cardId"]);
    let fb = &ex["selectionFallback"];
    assert_eq!(fb["providerId"], json!("account:zai-highspeed-card"));
    assert_eq!(fb["rules"][0], json!({"reason": "highspeed_card_expired", "providerErrorCode": "3402"}));
    assert_eq!(fb["rules"][1], json!({"reason": "highspeed_request_failed"}));
    // Fallback target is the submitted session selection, independent of the card.
    assert_eq!(fb["target"], json!({"providerId": "account:zai-individual-coding-plan", "modelId": "glm-x", "options": {"reasoningLevel": "high"}}));
}

#[test]
fn cached_card_accelerates_without_redraw() {
    let s = svc("hit-fast");
    let first = s.call("prepareTurn", &[params()]).unwrap();
    let second = s.call("prepareTurn", &[params()]).unwrap();
    assert_eq!(second["kind"], json!("accelerated"));
    assert_eq!(second["card"]["cardId"], first["card"]["cardId"]);
    let snap = s.call("getSnapshot", &[]).unwrap();
    assert_eq!(snap["drawing"], json!(false));
    assert!(snap["card"]["cardId"].is_string());
    assert!(snap["nextDrawAt"].is_i64());
}

#[test]
fn foreign_card_falls_back_for_other_task() {
    let s = svc("existing-foreign-task-card");
    let r = s.call("prepareTurn", &[params()]).unwrap();
    assert_eq!(r["kind"], json!("fallback"));
    assert_eq!(r["reason"], json!("foreign-card"));
    assert_eq!(r["card"]["taskId"], json!("mock-foreign-task"));
}

#[test]
fn expired_card_is_dropped_and_counts_as_miss() {
    let s = svc("expired-card");
    let r = s.call("prepareTurn", &[params()]).unwrap();
    assert_eq!(r["kind"], json!("fallback"));
    assert_eq!(r["reason"], json!("draw-miss"));
    assert!(r["nextDrawAt"].is_i64());
    let snap = s.call("getSnapshot", &[]).unwrap();
    assert_eq!(snap["card"], Value::Null);
}

#[test]
fn miss_sets_cooldown_and_cooldown_blocks_redraw() {
    let s = svc("miss");
    let r = s.call("prepareTurn", &[params()]).unwrap();
    assert_eq!(r["kind"], json!("fallback"));
    assert_eq!(r["reason"], json!("draw-miss"));
    let next = r["nextDrawAt"].as_i64().unwrap();
    let r = s.call("prepareTurn", &[params()]).unwrap();
    assert_eq!(r, json!({"kind": "fallback", "reason": "cooldown", "nextDrawAt": next}));
}

#[test]
fn slow_draw_times_out_but_lands_for_the_next_turn() {
    let s = svc("hit-after-timeout");
    let mut p = params();
    p["waitBudgetMs"] = json!(100);
    let r = s.call("prepareTurn", &[p]).unwrap();
    assert_eq!(r["kind"], json!("fallback"));
    assert_eq!(r["reason"], json!("draw-timeout"));
    // The in-flight draw is unaffected by gates and settles in the background.
    let mut p2 = params();
    p2["waitBudgetMs"] = json!(3000);
    let r = s.call("prepareTurn", &[p2]).unwrap();
    assert_eq!(r["kind"], json!("accelerated"));
    assert_eq!(r["card"]["taskId"], json!("t1"));
}

#[test]
fn gates_block_new_draws() {
    let s = hs::HighspeedCardService::new(hs::HighspeedOptions {
        transport: Arc::new(hs::MockTransport::new("hit-fast")),
        resolve_model_covered: Box::new(|_, _| Ok(false)),
        ..Default::default()
    });
    let r = s.call("prepareTurn", &[params()]).unwrap();
    assert_eq!(r["reason"], json!("unavailable"));
    let s = hs::HighspeedCardService::new(hs::HighspeedOptions {
        transport: Arc::new(hs::MockTransport::new("hit-fast")),
        resolve_coding_plan_supported: Box::new(|| Ok(false)),
        ..Default::default()
    });
    let r = s.call("prepareTurn", &[params()]).unwrap();
    assert_eq!(r["reason"], json!("no-coding-plan"));
}

#[test]
fn session_default_mode_accelerates_without_execution() {
    let s = hs::HighspeedCardService::new(hs::HighspeedOptions {
        transport: Arc::new(hs::MockTransport::new("hit-fast")),
        inference_mode: hs::InferenceMode::SessionDefault,
        ..Default::default()
    });
    let r = s.call("prepareTurn", &[params()]).unwrap();
    assert_eq!(r["kind"], json!("accelerated"));
    assert!(r.get("execution").is_none());
    // Draw set the cooldown; accelerated reports it (or the card expiry when absent).
    assert!(r["nextDrawAt"].as_i64().unwrap() <= r["card"]["expiresAt"].as_i64().unwrap());
}

#[test]
fn invalidate_card_only_matches_current_card() {
    let s = svc("hit-fast");
    let r = s.call("prepareTurn", &[params()]).unwrap();
    let card_id = r["card"]["cardId"].as_str().unwrap().to_string();
    assert_eq!(s.call("invalidateCard", &[json!("other")]).unwrap(), json!(false));
    assert_eq!(s.call("invalidateCard", &[json!(card_id)]).unwrap(), json!(true));
    let snap = s.call("getSnapshot", &[]).unwrap();
    assert_eq!(snap["card"], Value::Null);
}

#[test]
fn healthy_returns_usage() {
    let s = svc("hit-fast");
    let r = s.call("healthy", &[json!("hsc_1")]).unwrap();
    assert_eq!(
        r,
        json!({"cardId": "hsc_1", "promptTokens": 12_000, "completionTokens": 8_000, "durationSeconds": 90})
    );
}

#[test]
fn auth_headers_normalize_bearer_and_require_team_identity() {
    let auth = hs::InferenceAuth {
        zcode_jwt: "jwt".into(),
        family: "zai".into(),
        coding_plan_authorization: "Bearer plan".into(),
        target_type: "PERSONAL".into(),
        organization_id: None,
        project_id: None,
    };
    let h: std::collections::HashMap<_, _> = hs::build_coding_plan_auth_headers(&auth).unwrap().into_iter().collect();
    assert_eq!(h["Authorization"], "Bearer jwt");
    assert_eq!(h["X-Bigmodel-Authorization"], "Bearer plan");
    assert_eq!(h["Bigmodel-Target-Type"], "PERSONAL");
    let team = hs::InferenceAuth { target_type: "TEAM".into(), ..auth };
    assert!(hs::build_coding_plan_auth_headers(&team).is_err());
    let team = hs::InferenceAuth { organization_id: Some("o".into()), project_id: Some("p".into()), ..team };
    let h: std::collections::HashMap<_, _> = hs::build_coding_plan_auth_headers(&team).unwrap().into_iter().collect();
    assert_eq!(h["Bigmodel-Organization"], "o");
    assert_eq!(h["Bigmodel-Project"], "p");
}

#[test]
fn draw_provider_whitelist_mapping() {
    assert_eq!(hs::resolve_draw_provider_id("account:zai-individual-coding-plan"), Some("builtin:zai-coding-plan"));
    assert_eq!(hs::resolve_draw_provider_id("account:zai-team-coding-plan"), Some("builtin:zai-coding-plan"));
    assert_eq!(hs::resolve_draw_provider_id("account:bigmodel-individual-coding-plan"), Some("builtin:bigmodel-coding-plan"));
    assert_eq!(hs::resolve_draw_provider_id("account:bigmodel-team-coding-plan"), Some("builtin:bigmodel-coding-plan"));
    assert_eq!(hs::resolve_draw_provider_id("builtin:zai-coding-plan"), None);
    assert_eq!(hs::resolve_draw_provider_id("account:zai-highspeed-card"), None);
}

#[test]
fn bad_params_are_invalid_payload() {
    let s = svc("hit-fast");
    assert!(s.call("prepareTurn", &[json!({"providerId": "x"})]).is_err());
    assert!(s.call("invalidateCard", &[]).is_err());
    assert!(s.call("nope", &[]).is_err());
}
