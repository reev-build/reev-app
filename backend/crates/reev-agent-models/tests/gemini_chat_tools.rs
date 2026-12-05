//! The Gemini Chat path: `api.type = openai-chat-completions` against `generativelanguage.googleapis.com/v1beta/openai/`
//! (the `google-ai-studio-rest` template, the provider form's "Chat" format). That endpoint is Gemini's own Schema parser,
//! so tool parameters go through the same whitelist as the Live setup frame; without it the first send dies with
//! `schema at top-level requires unspecified property 'title'` (device run, shipped build).
//!
//! Why it happens at all: `reev_context::slim_tools` deletes every key named `title` on the way out (lib.rs:502), which
//! includes a *property* named `title`, while `required` keeps the name. A dangling `required` entry is exactly what Gemini
//! rejects, and `clean_schema` is the boundary that repairs it.
use reev_agent_models::auth::StaticKey;
use reev_agent_models::client::HttpModelClient;
use reev_agent_models::rules::ModelRules;
use reev_agent_models::transport::UreqTransport;
use reev_agent_models::{ApiType, ModelEndpoint, TurnRequest};
use serde_json::json;
use std::sync::Arc;

fn body(base_url: &str, model: &str, level: &str) -> serde_json::Value {
    let ep = ModelEndpoint { api_type: ApiType::OpenAiChat, base_url: base_url.into(), model_id: model.into(), headers: vec![] };
    let c = HttpModelClient::new(ep, Arc::new(StaticKey("k".into())), Arc::new(UreqTransport::new()), &ModelRules::builtin()).unwrap();
    let mut r = TurnRequest::new("", vec![json!({"role":"user","content":"hi"})]);
    r.reasoning_level = level.into();
    // the shape that broke the device send: a `title` schema annotation, a property named `title`, and a oneOf-only
    // property named in `required`
    r.tools = vec![json!({"name":"CronCreate","description":"Create a schedule",
        "input_schema":{"type":"object","title":"CronCreate","properties":{"prompt":{"type":"string"},"title":{"oneOf":[{"type":"string"}]},"note":{"type":"string"}},"required":["prompt","title"],"additionalProperties":false}})];
    c.build_body(&r).unwrap()
}

#[test]
fn the_gemini_chat_path_sends_only_schema_fields_gemini_accepts() {
    let b = body("https://generativelanguage.googleapis.com/v1beta/openai/", "gemini-3.8-flash", "high");
    let p = &b["tools"][0]["function"]["parameters"];
    assert_eq!(p, &json!({"type":"object","properties":{"prompt":{"type":"string"},"note":{"type":"string"}},"required":["prompt"]}), "{p}");
    assert!(b["tools"][0]["function"]["name"] == "CronCreate", "the declaration itself is untouched");
}

#[test]
fn other_openai_compatible_endpoints_are_not_rewritten() {
    // slim_tools already removed the `title` property and left `required` naming it; a non-Google endpoint gets exactly
    // that, because only the Google boundary repairs it.
    let b = body("https://api.example.com/v1", "stub-model", "enabled");
    let p = &b["tools"][0]["function"]["parameters"];
    assert!(p["properties"].get("title").is_none(), "slim_tools dropped the title property");
    assert_eq!(p["required"], json!(["prompt","title"]), "and left required naming it");
    assert_eq!(p["properties"]["note"], json!({"type":"string"}));
}
