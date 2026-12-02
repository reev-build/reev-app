//! ToolMedia part -> wire: tool_result content becomes [image..., text] (images first), then project_wire keeps it native
//! for an image model or textifies it for a text-only one.
use reev_agent_core::types::*;
use reev_agent_models::core_adapter::to_wire_messages;
use reev_agent_models::media_parts::{project_wire, MediaPolicy};
use reev_agent_models::types::ApiType;
use serde_json::json;

fn msgs() -> Vec<Message> {
    let m = |role, parts| Message { id: "m".into(), role, parts, ts: 0, turn_id: None, kind: None, keep_from: None };
    vec![
        m(Role::Assistant, vec![Part::ToolCall { id: "t1".into(), name: "js".into(), input: json!({}) }]),
        m(Role::Tool, vec![
            Part::ToolResult { id: "t1".into(), name: "js".into(), output: "chart done".into(), is_error: false },
            Part::ToolMedia { id: "t1".into(), images: vec![ToolImage { media_type: "image/png".into(), base64: "iVBORw0KGgo=".into() }] },
        ]),
    ]
}

#[test]
fn images_precede_text_and_follow_model_capabilities() {
    let w = to_wire_messages(&msgs());
    let c = w[1]["content"][0]["content"].as_array().unwrap().clone();
    assert_eq!(c[0]["type"], "image");
    assert_eq!(c[0]["source"]["data"], "iVBORw0KGgo=");
    assert_eq!(c[1], json!({"type": "text", "text": "chart done"}));
    // image-capable endpoint keeps native parts
    let mut native = w.clone();
    project_wire(&mut native, &MediaPolicy::for_endpoint(ApiType::AnthropicMessages, "https://api.anthropic.com", true, None, None));
    assert!(json!(native).to_string().contains("\"image\""), "{:?}", native);
    // text-only model: no image block reaches the wire
    let mut text = w.clone();
    project_wire(&mut text, &MediaPolicy::for_endpoint(ApiType::AnthropicMessages, "https://api.anthropic.com", false, None, None));
    assert!(!json!(text).to_string().contains("\"base64\""), "{:?}", text);
    // empty media list changes nothing
    let mut ms = msgs();
    ms[1].parts[1] = Part::ToolMedia { id: "t1".into(), images: vec![] };
    assert_eq!(to_wire_messages(&ms)[1]["content"][0]["content"], "chart done");
}
