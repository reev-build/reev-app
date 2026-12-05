//! The Gemini Chat path: `api.type = openai-chat-completions` against `generativelanguage.googleapis.com/v1beta/openai/`
//! (the `google-ai-studio-rest` template, the provider form's "Chat" format). That endpoint is Gemini's own Schema parser,
//! so tool parameters go through the same whitelist as the Live setup frame; without it the first send dies with
//! `schema at top-level requires unspecified property 'title'` (device run, shipped build).
//!
//! Why it happens at all: `reev_context::slim_tools` strips schema annotations, and before it learned the difference it also
//! stripped a *property* named `title` while `required` kept the name - a dangling `required` entry, which is exactly what
//! Gemini rejects. That is fixed upstream (`slim_value` keeps `title` inside a `properties` map); what remains is that
//! Gemini's Schema subset cannot carry `oneOf` at all, so `clean_schema` is still the boundary that drops the property and
//! its `required` name together.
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
    // slim_tools keeps a property named `title` (it is a declared argument, not an annotation) and still strips the
    // top-level `title` annotation, so a non-Google endpoint gets a consistent schema: every `required` name is declared.
    // Only the Google boundary repairs the rest, because only Gemini refuses `oneOf`.
    let b = body("https://api.example.com/v1", "stub-model", "enabled");
    let p = &b["tools"][0]["function"]["parameters"];
    assert!(p.get("title").is_none(), "the top-level title annotation is still stripped");
    assert_eq!(p["properties"]["title"], json!({"oneOf":[{"type":"string"}]}), "the declared argument survives");
    assert_eq!(p["properties"]["note"], json!({"type":"string"}));
    assert_eq!(p["required"], json!(["prompt","title"]));
    let declared: Vec<&String> = p["properties"].as_object().unwrap().keys().collect();
    for name in p["required"].as_array().unwrap() { assert!(declared.iter().any(|d| *d == name.as_str().unwrap()), "{name} is required but not declared: {p}"); }
}
