//! First run: no saved default model selection. The directory picks a usable default instead of failing.
use reev_agent_models::directory::ProviderDirectory;
use serde_json::json;

fn rule(id: &str, access: serde_json::Value, models: &[&str]) -> serde_json::Value {
    json!({"providerId": id, "providerName": id, "config": {"api": {"type": "openai-chat-completions", "baseUrl": "https://x.example/v1"}, "access": access, "builtinModelIds": models}})
}

#[test]
fn nothing_connected_gives_a_clear_setup_error() {
    let d = ProviderDirectory::fixed(vec![rule("p1", json!({"type":"api-key","apiKey":""}), &["deepseek-v4-flash"])], None);
    assert!(d.default_selection(&d.rules()).is_none());
    let e = d.find(None).unwrap_err().to_string();
    assert!(e.contains("no provider is set up yet") && !e.contains("usable default"), "{e}");
}

#[test]
fn a_provider_with_a_key_becomes_the_default_with_its_default_reasoning_level() {
    let d = ProviderDirectory::fixed(vec![rule("nokey", json!({"type":"api-key","apiKey":""}), &["deepseek-v4-flash"]), rule("p2", json!({"type":"api-key","apiKey":"sk-1"}), &["deepseek-v4-flash"])], None);
    let sel = d.default_selection(&d.rules()).unwrap();
    assert_eq!((sel["providerId"].as_str(), sel["modelId"].as_str()), (Some("p2"), Some("deepseek-v4-flash")));
    // The default level is the model's highest declared value (reference completeNewModelSelection,
    // packages/provider/src/model-selection-config.ts:58-73 `values.at(-1)`); deepseek-v4-flash declares
    // ["disabled","low","high","max"], so a fresh selection carries "max".
    assert_eq!(sel["options"]["reasoningLevel"], "max");
    let f = d.find(None).unwrap();
    assert_eq!((f.rule["providerId"].as_str(), f.model_id.as_str(), f.reasoning_level.as_deref()), (Some("p2"), "deepseek-v4-flash", Some("max")));
    assert!(d.find(Some("")).is_ok(), "an empty model string is the same as none");
}

#[test]
fn an_entitled_account_beats_an_api_key_and_a_saved_default_beats_both() {
    let acct = json!({"providerId":"account:chatgpt-plan","providerName":"plan","config":{"api":{"type":"openai-responses","baseUrl":"https://api.openai.com/v1"},"access":{"type":"token-source","accountType":"chatgpt","bearer":true,"entitled":true},"builtinModelIds":["gpt-5"]}});
    let key = rule("p2", json!({"type":"api-key","apiKey":"sk-1"}), &["deepseek-v4-flash"]);
    let d = ProviderDirectory::fixed(vec![key.clone(), acct.clone()], None);
    assert_eq!(d.default_selection(&d.rules()).unwrap()["providerId"], "account:chatgpt-plan");
    let d = ProviderDirectory::fixed(vec![key, acct], Some(json!({"providerId":"p2","modelId":"deepseek-v4-flash"})));
    assert_eq!(d.find(None).unwrap().rule["providerId"], "p2", "the user's saved default wins");
    // a fail-closed (not entitled) account is never the default
    let off = json!({"providerId":"account:chatgpt-plan","providerName":"plan","config":{"api":{"type":"openai-responses","baseUrl":"https://api.openai.com/v1"},"access":{"type":"token-source","accountType":"chatgpt","entitled":false},"builtinModelIds":["gpt-5"]}});
    let d = ProviderDirectory::fixed(vec![off], None);
    assert!(d.default_selection(&d.rules()).is_none());
}
