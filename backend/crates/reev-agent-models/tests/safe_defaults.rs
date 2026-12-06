//! The 128k / 8k safe defaults are for a model no rule produced a window for. A catch-all that fired is
//! evidence about the model, so its window survives: overwriting it is not conservative, it truncates context.
use reev_agent_models::rules::ModelRules;
use reev_agent_models::types::ApiType;
use serde_json::json;

#[test]
fn a_catch_all_that_fired_is_not_overwritten_by_the_safe_defaults() {
    let r = ModelRules::builtin()
        .resolve_identity("an-id-nothing-names", ApiType::AnthropicMessages, "https://api.z.ai/api/anthropic", None, None, &[])
        .expect("resolves");
    assert_eq!(r.info.context_window, 1_000_000, "the catch-all said 1M: {}", r.config);
    assert_eq!(r.config["_capabilitySource"], json!("builtin"), "{}", r.config);
}

#[test]
fn a_model_nothing_matches_at_all_still_gets_a_bound() {
    let empty = ModelRules::from_json(&json!({
        "modelRules": [], "modelApiRules": [], "providerSiteRules": [],
        "templateModelRules": [], "builtinProviderModelRules": []
    }))
    .expect("empty rule set");
    let r = empty.resolve_identity("x", ApiType::AnthropicMessages, "", None, None, &[]).expect("resolves");
    assert_eq!(r.info.context_window, 128_000, "{}", r.config);
    assert_eq!(r.config["_capabilitySource"], json!("default"), "{}", r.config);
}
