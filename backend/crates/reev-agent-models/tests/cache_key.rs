//! The prompt-cache key must survive a rewrite of early history.
//!
//! The key was the FIRST message's id. Compaction rewrites the head of the conversation, so the key changed
//! exactly when a session got long enough to need caching, and every turn after it paid full price. These
//! tests carry the old derivation beside the new one: the negative control is that the old one still moves
//! when the history is rewritten, which is what makes the new one worth anything.
use reev_agent_models::cache_policy::{apply, CachePolicy};
use reev_agent_models::core_adapter::cache_key;
use reev_agent_models::ApiType;
use serde_json::{json, Value};

/// The derivation the engine used before this change, kept here as the negative control.
fn legacy_first_message_key(messages: &[Value]) -> Option<String> {
    messages.first().and_then(|m| m.get("id")).and_then(Value::as_str).map(str::to_string)
}

fn history(ids: &[&str]) -> Vec<Value> {
    ids.iter().map(|id| json!({"id": id, "role": "user", "parts": []})).collect()
}

#[test]
fn a_compaction_rewrite_moves_the_old_key_and_not_the_new_one() {
    let session = "ses_01ABC";
    let before = history(&["m1", "m2", "m3"]);
    // Compaction replaced the early messages with one summary row and kept the tail.
    let after = history(&["m-summary", "m3"]);

    let old_before = legacy_first_message_key(&before);
    let old_after = legacy_first_message_key(&after);
    assert_ne!(old_before, old_after, "negative control: the old key must move on a rewrite, or this test proves nothing");

    assert_eq!(cache_key(session), cache_key(session), "the session key is stable across a rewrite");
    assert_eq!(cache_key(session).as_deref(), Some(session));
    assert_ne!(cache_key("ses_A"), cache_key("ses_B"), "different sessions must not share a cache key");
    assert_eq!(cache_key(""), None, "no session, no key: the field is left off rather than sent empty");
}

#[test]
fn the_key_reaches_the_openai_wire_body() {
    let mut body = json!({"model": "gpt-5", "messages": [{"role": "user", "content": "hi"}]});
    apply(ApiType::OpenAiChat, "https://api.openai.com/v1", &mut body, &CachePolicy::standard(), cache_key("ses_01ABC").as_deref());
    assert_eq!(body["prompt_cache_key"], json!("ses_01ABC"));

    // No session: the field stays off the wire, not empty.
    let mut plain = json!({"model": "gpt-5", "messages": []});
    apply(ApiType::OpenAiChat, "https://api.openai.com/v1", &mut plain, &CachePolicy::standard(), None);
    assert!(plain.get("prompt_cache_key").is_none());
}

#[test]
fn a_non_openai_host_gets_no_key_at_all() {
    let mut body = json!({"messages": []});
    apply(ApiType::OpenAiChat, "https://openrouter.ai/api/v1", &mut body, &CachePolicy::standard(), cache_key("ses_01ABC").as_deref());
    assert!(body.get("prompt_cache_key").is_none(), "unknown gateways reject fields they do not know");
}
