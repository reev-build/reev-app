//! A provider's base URL is matched the way the reference matches it
//! (packages/provider/src/config/model-config.ts:548-559): the host is
//! case-insensitive, and a default port or a trailing slash does not change which configuration a provider is.
//! Path and query case are part of the identity and stay as sent, and nothing is percent-decoded.
use reev_agent_models::rules::ModelRules;
use reev_agent_models::types::ApiType;
use serde_json::json;

fn resolved(base: &str) -> serde_json::Value {
    ModelRules::builtin()
        .resolve_identity("GLM-5.3", ApiType::AnthropicMessages, base, Some("account:zai-individual-coding-plan"), None, &[])
        .expect("GLM-5.3 resolves")
        .config
}

#[test]
fn a_base_url_with_an_uppercase_host_keeps_the_provider_site_capabilities() {
    // The provider-site rules for api.z.ai set these four; the reference fires them on any host casing.
    let lower = resolved("https://api.z.ai/api/anthropic");
    assert_eq!(lower["properties"]["supportsNativeWebSearch"], json!(true), "{lower}");
    let upper = resolved("https://API.Z.AI/api/anthropic");
    assert_eq!(upper["properties"]["supportsNativeWebSearch"], json!(true), "the host is case-insensitive: {upper}");
    assert_eq!(upper["properties"]["supportsMidConversationSystem"], json!(true), "{upper}");
    assert_eq!(upper["properties"]["inputFormat"]["supportsImage"], json!(true), "{upper}");
    assert_eq!(upper["properties"]["inputFormat"]["supportsVideo"], json!(true), "{upper}");
    assert_eq!(upper, lower, "an uppercase host resolves exactly like a lowercase one");
}

#[test]
fn a_default_port_and_trailing_slashes_do_not_change_the_identity() {
    let plain = resolved("https://api.z.ai/api/anthropic");
    for spelling in ["https://api.z.ai/api/anthropic/", "https://api.z.ai:443/api/anthropic", "https://api.z.ai:443/api/anthropic//"] {
        assert_eq!(resolved(spelling), plain, "{spelling} is the same provider");
    }
}

#[test]
fn the_path_stays_case_sensitive() {
    // Only the host is lowercased: a provider whose path differs in case is a different endpoint, so the
    // api.z.ai site rules must not fire for it.
    let other = resolved("https://api.z.ai/API/anthropic");
    assert_ne!(other["properties"].get("supportsNativeWebSearch"), Some(&json!(true)), "path case is identity: {other}");
}
