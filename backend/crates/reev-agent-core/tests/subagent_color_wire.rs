//! The colour a subagent profile was given in settings has to reach the transcript, not only the
//! frame that was on screen when the call was made: it rides the Agent call's own input, which the
//! store keeps and a reload re-reads. The result's meta does not survive that trip, which is why the
//! colour must not live there.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

type ColorFn = Arc<dyn Fn(&str, &str) -> Option<String> + Send + Sync>;

fn tool_call(id: &str, name: &str, input: serde_json::Value) -> ModelEvent {
    ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input })
}

/// One turn with the scripted call, then the stored tool-call inputs as a reload would find them.
fn stored_inputs(call: ModelEvent, color: Option<ColorFn>) -> Vec<(String, serde_json::Value)> {
    let model = Arc::new(ScriptedModel::new(vec![vec![call], vec![ModelEvent::Text("done".into())]]));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), model, Arc::new(FakeTools));
    cfg.subagent_color = color;
    let e = Engine::new(cfg);
    let v = e.create_session_ex("/w", None, None, None, None, None, None, None, None).unwrap();
    let id = v["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "hi"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let v = e.messages(&id, 0, usize::MAX).unwrap();
    let msgs: Vec<Message> = serde_json::from_value(v["messages"].clone()).expect("stored messages decode");
    msgs.iter()
        .flat_map(|m| m.parts.iter())
        .filter_map(|p| match p {
            Part::ToolCall { id, input, .. } => Some((id.clone(), input.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn the_agent_call_carries_the_profile_colour_into_the_stored_transcript() {
    let inputs = stored_inputs(
        tool_call("c1", "Agent", json!({"description": "d", "prompt": "p", "subagent_type": "Explore"})),
        Some(Arc::new(|_cwd: &str, name: &str| (name == "Explore").then(|| "blue".to_string()))),
    );
    let (_, input) = inputs.iter().find(|(id, _)| id == "c1").expect("the Agent call is stored");
    assert_eq!(input["color"], json!("blue"), "the stored call carries the configured colour: {input}");
    assert_eq!(input["subagent_type"], json!("Explore"), "the model's own arguments are untouched: {input}");
}

// Negative control: a definition that never had a colour stamps nothing, so the card keeps the
// name-hash colour it has always drawn.
#[test]
fn a_profile_with_no_colour_stamps_nothing() {
    let inputs = stored_inputs(
        tool_call("c1", "Agent", json!({"description": "d", "prompt": "p", "subagent_type": "plain"})),
        Some(Arc::new(|_cwd: &str, _name: &str| None)),
    );
    let (_, input) = inputs.iter().find(|(id, _)| id == "c1").expect("the Agent call is stored");
    assert!(input.get("color").is_none(), "no colour, no key: {input}");
}

#[test]
fn a_tool_that_is_not_the_agent_is_untouched() {
    let inputs = stored_inputs(
        tool_call("c1", "Bash", json!({"command": "ls"})),
        Some(Arc::new(|_cwd: &str, _name: &str| Some("blue".into()))),
    );
    let (_, input) = inputs.iter().find(|(id, _)| id == "c1").expect("the Bash call is stored");
    assert!(input.get("color").is_none(), "only the Agent call carries a colour: {input}");
}

#[test]
fn a_colour_already_on_the_call_is_not_overwritten() {
    let inputs = stored_inputs(
        tool_call("c1", "Agent", json!({"description": "d", "prompt": "p", "subagent_type": "Explore", "color": "pink"})),
        Some(Arc::new(|_cwd: &str, _name: &str| Some("blue".into()))),
    );
    let (_, input) = inputs.iter().find(|(id, _)| id == "c1").expect("the Agent call is stored");
    assert_eq!(input["color"], json!("pink"), "a colour already on the call wins: {input}");
}
