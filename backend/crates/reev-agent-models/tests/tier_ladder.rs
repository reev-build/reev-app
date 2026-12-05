use reev_agent_models::directory::ProviderDirectory;
use reev_agent_models::routing::RoutePolicy;
use reev_agent_models::tier_ladder::TierLadder;
use reev_agent_models::usage::{PriceTable, UsageStore};
use serde_json::{json, Value};
use std::sync::Arc;

fn prov(id: &str, key: Option<&str>) -> Value {
    let access = match key { Some(k) => json!({"type":"api-key","apiKey":k}), None => json!({"type":"api-key","apiKey":""}) };
    json!({"providerId":id,"config":{"api":{"type":"openai-chat-completions","baseUrl":"http://127.0.0.1:1"},"access":access,"builtinModelIds":["deepseek-v4-flash"]}})
}
fn dir() -> Arc<ProviderDirectory> { Arc::new(ProviderDirectory::fixed(vec![prov("a", Some("k")), prov("b", Some("k")), prov("c", None)], None)) }
fn cur(p: &str) -> Value { json!({"providerId": p, "modelId": "deepseek-v4-flash", "options": {"reasoningLevel": "max"}}) } // top level: the next press changes model

#[test]
fn unpriced_ladder_keeps_catalog_order_and_skips_unusable_providers() {
    let l = TierLadder::new(dir());
    let names: Vec<_> = l.ladder().iter().map(|s| s["providerId"].as_str().unwrap().to_string()).collect();
    assert_eq!(names, ["a", "b"], "provider c has no key: not usable");
    assert_eq!(l.next_stronger(&cur("a")).unwrap()["providerId"], "b");
    assert!(l.next_stronger(&cur("b")).is_none(), "top rung");
    assert!(l.next_stronger(&cur("c")).is_none(), "not on the ladder: no guess");
}

#[test]
fn prices_order_the_ladder_weakest_to_strongest() {
    let u = Arc::new(UsageStore::in_memory().unwrap());
    u.set_prices(PriceTable::from_catalog(&json!({"a":{"models":{"deepseek-v4-flash":{"cost":{"input":1.0,"output":9.0}}}},"b":{"models":{"deepseek-v4-flash":{"cost":{"input":1.0,"output":2.0}}}}}), "t")).unwrap();
    let l = TierLadder::new(dir()).with_prices(u);
    assert_eq!(l.next_stronger(&cur("b")).unwrap()["providerId"], "a", "b is cheaper so a is the stronger rung");
    assert!(l.next_stronger(&cur("a")).is_none());
}

#[test]
fn routing_policy_pair_wins_and_selection_shape_is_a_model_selection() {
    let mut p = RoutePolicy::default();
    p.cheap_model = Some("b/deepseek-v4-flash".into()); p.hard_model = Some("a/deepseek-v4-flash".into());
    let f = TierLadder::new(dir()).with_routing(p).into_fn();
    let next = f(&cur("b")).unwrap();
    assert_eq!((next["providerId"].as_str(), next["modelId"].as_str()), (Some("a"), Some("deepseek-v4-flash")));
    assert!(f(&cur("a")).is_none());
}

#[test]
fn reasoning_level_steps_up_first_then_the_next_model() {
    let l = TierLadder::new(dir());
    let rules = dir().rules();
    let levels: Vec<String> = dir().usable_catalog(&rules)[0]["reasoning"]["levels"].as_array().map(|a| a.iter().map(|x| x["value"].as_str().unwrap().to_string()).collect()).unwrap_or_default();
    println!("levels: {levels:?}");
    assert!(levels.len() >= 2, "test model has reasoning levels");
    // walk: every press is strictly stronger until the ladder ends; same model first, then provider b, then None
    let mut sel = json!({"providerId":"a","modelId":"deepseek-v4-flash","options":{"reasoningLevel": levels[0]}});
    let mut path = vec![(sel["providerId"].as_str().unwrap().to_string(), levels[0].clone())];
    for _ in 0..20 {
        let Some(n) = l.next_stronger(&sel) else { break };
        path.push((n["providerId"].as_str().unwrap().into(), n["options"]["reasoningLevel"].as_str().unwrap_or("").into()));
        sel = n;
    }
    let a_steps = path.iter().filter(|p| p.0 == "a").count();
    assert!(a_steps >= 2, "level steps on a first: {path:?}");
    assert_eq!(path.iter().position(|p| p.0 == "b").unwrap(), a_steps, "b only after a is at its top level: {path:?}");
    assert_eq!(path.last().unwrap().0, "b");
    let b: Vec<_> = path.iter().filter(|p| p.0 == "b").map(|p| p.1.as_str()).collect();
    assert_eq!(b, ["high", "max"], "b is entered at its default level, then steps to its top");
}

#[test]
fn a_rung_is_entered_one_level_below_its_top_and_can_step_up() {
    let l = TierLadder::new(dir());
    let rung = &l.ladder()[0];
    // deepseek-v4-flash declares disabled/low/high/max. The catalog default is now "max" (parity), so the
    // ladder keeps its own entry level, one below the top: a press still steps up inside the model.
    assert_eq!(rung["options"]["reasoningLevel"], json!("high"), "{rung}");
    let n = l.next_stronger(rung).unwrap();
    assert_eq!((n["providerId"].as_str(), n["options"]["reasoningLevel"].as_str()), (Some("a"), Some("max")), "{n}");
    // a selection with no level counts as the entry level, so the first press is still a level step
    let n = l.next_stronger(&json!({"providerId":"a","modelId":"deepseek-v4-flash"})).unwrap();
    assert_eq!(n["options"]["reasoningLevel"], json!("max"), "{n}");
}
