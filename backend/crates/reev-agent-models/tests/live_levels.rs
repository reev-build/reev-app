//! Gemini Live thinking levels, per the Live API's own thinking table
//! (https://ai.google.dev/gemini-api/docs/live-guide#thinking): Gemini 4 Live and 3.1 Flash Live Preview take
//! `thinkingLevel` minimal|low|medium|high, so those families declare exactly those levels. 3.8 Live does not
//! support `thinkingLevel` and 2.5 Flash Live Preview takes `thinkingBudget` instead, so both declare nothing:
//! a level the API rejects would turn a working send into `reasoning-level-not-supported`, and a level the
//! setup frame cannot carry would be a control that does nothing.
use reev_agent_models::rules::ModelRules;
use reev_agent_models::ApiType;

fn levels(model: &str) -> Vec<String> {
    ModelRules::builtin()
        .resolve(model, ApiType::GoogleLive, "https://generativelanguage.googleapis.com")
        .unwrap()
        .info
        .reasoning_levels
}

#[test]
fn live_declares_the_documented_thinking_levels_only() {
    let documented: Vec<String> = ["minimal", "low", "medium", "high"].iter().map(|s| s.to_string()).collect();
    assert_eq!(levels("gemini-4-live"), documented);
    assert_eq!(levels("gemini-3.1-flash-live-preview"), documented);
    assert!(levels("gemini-3.8-live").is_empty(), "3.8 Live takes no thinkingLevel");
    assert!(levels("gemini-3.8-live-extended-thinking").is_empty());
    assert!(levels("gemini-2.5-flash-live-preview").is_empty(), "2.5 Flash Live takes thinkingBudget, which the setup frame does not send");
}
