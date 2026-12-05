//! The openai-chat-completions catch-all: a user-added OpenAI-compatible endpoint whose model matches no specific rule.
//! The reference (zcode-builtin.json modelApiRules[2], apps/zcode-cli/packages/adapters/src/model/
//! adaptive-invalid-param-fetch.ts) maps the catch-all's disabled/enabled pair onto real fields, so a plain endpoint gets
//! a working effort control instead of a menu that changes nothing. `max_completion_tokens` is the reference's token name;
//! a server that refuses it is handled by the named-parameter strip (openai.rs strip_rejected_param).
use reev_agent_models::auth::StaticKey;
use reev_agent_models::client::HttpModelClient;
use reev_agent_models::rules::ModelRules;
use reev_agent_models::transport::UreqTransport;
use reev_agent_models::{ApiType, ModelEndpoint, TurnRequest};
use serde_json::{json, Value};
use std::sync::Arc;

fn body(level: &str) -> Value { body_with(level, None) }

fn body_with(level: &str, levels: Option<Vec<String>>) -> Value {
    let ep = ModelEndpoint { api_type: ApiType::OpenAiChat, base_url: "https://api.example.com/v1".into(), model_id: "stub-model".into(), headers: vec![] };
    let c = HttpModelClient::new(ep, Arc::new(StaticKey("k".into())), Arc::new(UreqTransport::new()), &ModelRules::builtin()).unwrap()
        .with_reasoning_levels(levels);
    let mut r = TurnRequest::new("", vec![json!({"role":"user","content":"hi"})]);
    r.reasoning_level = level.into();
    r.max_output_tokens = 4096;
    c.build_body(&r).unwrap()
}

#[test]
fn a_plain_endpoint_gets_the_reference_effort_fields() {
    let b = body("enabled");
    assert_eq!(b["thinking"], json!({"type": "enabled"}), "{b}");
    assert_eq!(b["enable_thinking"], json!(true));
    assert_eq!(b["reasoning_effort"], json!("high"), "the catch-all pair maps enabled to high, like the reference");
    assert_eq!(b["reasoning"], json!({"effort": "high"}));
    assert_eq!(b["max_completion_tokens"], json!(4096), "the reference's token name");
    assert!(b.get("max_tokens").is_none(), "one name only, so a strip-and-retry cannot double the field");
}

#[test]
fn disabled_turns_every_effort_field_off() {
    let b = body("disabled");
    assert_eq!(b["thinking"], json!({"type": "disabled"}));
    assert_eq!(b["enable_thinking"], json!(false));
    assert_eq!(b["reasoning_effort"], json!("none"));
    assert_eq!(b["reasoning"], json!({"effort": "none"}));
}

#[test]
fn a_declared_level_passes_through_unchanged() {
    // a model whose saved levels include a real one (the model editor can add them): the catch-all maps it straight through
    let b = body_with("medium", Some(vec!["disabled".into(), "enabled".into(), "medium".into()]));
    assert_eq!(b["thinking"], json!({"type": "enabled"}));
    assert_eq!(b["enable_thinking"], json!(true));
    assert_eq!(b["reasoning_effort"], json!("medium"));
    assert_eq!(b["reasoning"], json!({"effort": "medium"}));
}
