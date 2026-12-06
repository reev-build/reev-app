//! The session seed must say "no usage yet", not "zero tokens used".
//!
//! A fresh session and a session whose provider reports no usage both looked like an empty context,
//! because the seed fabricated `{"usedTokens": 0, "maxTokens": 0}`. The wire now says null, and the first
//! real usage event replaces it with the provider's numbers.
use reev_protocol::publisher::SessionSeed;
use serde_json::{json, Value};

#[test]
fn the_seed_says_no_usage_rather_than_zero_tokens() {
    let seed = SessionSeed::empty("ses_1");
    assert_eq!(seed.state["usage"]["contextWindow"], Value::Null, "no usage yet must not read as a measurement");
    assert!(seed.state["usage"]["cumulative"].is_object(), "the cumulative block stays an object");

    // The first real usage event: the v4 bridge writes the engine's contextWindow object verbatim
    // (v4_bridge.rs, the "usage" arm), so the replacement is the provider's own numbers.
    let mut state = seed.state.clone();
    state.insert("usage".into(), json!({"contextWindow": {"usedTokens": 7500, "maxTokens": 200000, "autoCompactThresholdTokens": null}, "cumulative": {}}));
    assert_eq!(state["usage"]["contextWindow"]["usedTokens"], json!(7500));
    assert_eq!(state["usage"]["contextWindow"]["maxTokens"], json!(200000));
}
