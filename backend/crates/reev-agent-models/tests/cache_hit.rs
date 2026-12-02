//! Prompt-cache hit-rate harness over real request bodies from `HttpModelClient::build_body`, per provider API.
use reev_agent_models::auth::StaticKey;
use reev_agent_models::cache_harness::{segments, CacheSim};
use reev_agent_models::cache_policy::CachePolicy;
use reev_agent_models::client::HttpModelClient;
use reev_agent_models::rules::ModelRules;
use reev_agent_models::transport::UreqTransport;
use reev_agent_models::types::*;
use serde_json::{json, Value};
use std::sync::Arc;

/// (label, api, model, base url)
const TARGETS: [(&str, ApiType, &str, &str); 4] = [
    ("anthropic-compat GLM", ApiType::AnthropicMessages, "GLM-5.3", "https://open.bigmodel.cn/api/anthropic"),
    ("anthropic first-party", ApiType::AnthropicMessages, "claude-sonnet-5", "https://api.anthropic.com"),
    ("openai chat", ApiType::OpenAiChat, "gpt-5.4", "https://api.openai.com/v1"),
    ("openai responses", ApiType::OpenAiResponses, "gpt-5.4", "https://api.openai.com/v1"),
];

fn client(api: ApiType, model: &str, url: &str) -> HttpModelClient {
    let ep = ModelEndpoint { api_type: api, base_url: url.into(), model_id: model.into(), headers: vec![] };
    HttpModelClient::new(ep, Arc::new(StaticKey("k".into())), Arc::new(UreqTransport::new()), &ModelRules::builtin()).unwrap()
        .with_cache_policy(CachePolicy::standard(), Some("sess-1".into()))
}
fn tools(n: usize) -> Vec<Value> {
    (0..n).map(|i| json!({"name":format!("tool_{i:02}"),"description":format!("Tool number {i}. ").repeat(12),"input_schema":{"type":"object","properties":{"path":{"type":"string"},"mode":{"type":"string"}}}})).collect()
}
/// Append-only: turn k is turn k-1 plus the assistant reply and the next user message.
fn history(turns: usize) -> Vec<Value> {
    let mut m = vec![];
    for i in 0..turns.max(1) {
        m.push(json!({"role":"user","content":format!("سؤال رقم {i}: اشرح لي الملف ده بالتفصيل. ").repeat(6)}));
        if i + 1 < turns { m.push(json!({"role":"assistant","content":[{"type":"text","text":format!("رد رقم {i}: ده الشرح. ").repeat(8)}]})); }
    }
    m
}
fn req(turns: usize, tools: Vec<Value>, system: &str, dynamic: &str) -> TurnRequest {
    let mut r = TurnRequest::new(system, history(turns));
    r.tools = tools;
    r.dynamic_state = dynamic.into();
    r.reasoning_level = "enabled".into();
    r.max_output_tokens = 2048;
    r
}
fn body(c: &HttpModelClient, mut r: TurnRequest) -> Value {
    if c.build_body(&r).is_err() { r.reasoning_level = "high".into(); }
    c.build_body(&r).unwrap()
}
const SYS: &str = "أنت مساعد برمجة. You are a coding agent. Be concise.";

#[test]
fn append_only_conversation_hits_the_cache_on_every_provider_api() {
    for (label, api, model, url) in TARGETS {
        let c = client(api, model, url);
        let mut sim = CacheSim::new(4096);
        let mut rates = vec![];
        for turn in 1..=12 {
            let h = sim.observe(model, api, &body(&c, req(turn, tools(8), SYS, "")));
            rates.push(h.rate);
            if turn >= 2 { assert!(h.diverged_at.is_none(), "{label} turn {turn}: prefix diverged at segment {:?}", h.diverged_at); }
        }
        assert_eq!(rates[0], 0.0, "{label}: first call has nothing cached");
        // the first turns are below the 4 KB cache minimum; from the point the prefix is cacheable it must hit
        assert!(rates[3..].iter().all(|r| *r > 0.80), "{label}: {rates:?}");
        assert!(rates.windows(2).skip(3).all(|w| w[1] >= w[0]), "{label}: hit rate only grows: {rates:?}");
        assert!(rates[8..].iter().all(|r| *r > 0.90), "{label}: hit rate grows with history: {rates:?}");
    }
}

#[test]
fn volatile_state_per_turn_does_not_break_the_prefix() {
    for (label, api, model, url) in TARGETS {
        let c = client(api, model, url);
        let mut sim = CacheSim::new(4096);
        let mut last = 0.0;
        for turn in 1..=6 {
            let dynamic = format!("الوقت الآن {turn}:00, git status: {} files changed", turn * 3);
            last = sim.observe(model, api, &body(&c, req(turn, tools(8), SYS, &dynamic))).rate;
        }
        assert!(last > 0.80, "{label}: {last}");
    }
}

#[test]
fn moving_cache_breakpoints_and_routing_keys_are_not_prefix_changes() {
    let c = client(ApiType::AnthropicMessages, "claude-sonnet-5", "https://api.anthropic.com");
    let b1 = body(&c, req(3, tools(8), SYS, ""));
    let b2 = body(&c, req(4, tools(8), SYS, ""));
    let (s1, s2) = (segments(ApiType::AnthropicMessages, &b1), segments(ApiType::AnthropicMessages, &b2));
    assert!(s1.iter().zip(&s2).take_while(|(a, b)| a == b).count() >= s1.len() - 1, "only the last old message may differ");
    assert!(!s1.iter().any(|s| s.contains("cache_control")), "markers are stripped before comparing");
    let o = client(ApiType::OpenAiResponses, "gpt-5.4", "https://api.openai.com/v1");
    let ob = body(&o, req(2, tools(2), SYS, ""));
    assert!(ob["prompt_cache_key"].is_string());
    assert!(!segments(ApiType::OpenAiResponses, &ob).iter().any(|s| s.contains("sess-1")));
}

#[test]
fn the_harness_catches_the_regressions_that_cost_money() {
    let (api, model, url) = (ApiType::AnthropicMessages, "GLM-5.3", "https://open.bigmodel.cn/api/anthropic");
    let c = client(api, model, url);
    let t = tools(8);
    let observe_pair = |a: TurnRequest, b: TurnRequest| { let mut s = CacheSim::new(4096); s.observe(model, api, &body(&c, a)); s.observe(model, api, &body(&c, b)) };
    // 1. tools registered in another order: the client sorts them, so the prefix is unchanged
    let mut shuffled = t.clone(); shuffled.swap(1, 5);
    let h = observe_pair(req(4, t.clone(), SYS, ""), req(5, shuffled, SYS, ""));
    assert!(h.diverged_at.is_none() && h.rate > 0.8, "{h:?}");
    // 1b. a tool description edited between calls: diverges inside the tool list, nothing is cached
    let mut edited = t.clone(); edited[1]["description"] = json!("changed");
    let h = observe_pair(req(4, t.clone(), SYS, ""), req(5, edited, SYS, ""));
    assert_eq!((h.diverged_at, h.rate), (Some(1), 0.0));
    // 2. a timestamp in the system prompt: diverges at the system segment, tools alone are below the minimum or only partly cached
    let h = observe_pair(req(4, t.clone(), "System. Now: 10:00", ""), req(5, t.clone(), "System. Now: 10:01", ""));
    assert_eq!(h.diverged_at, Some(8));
    assert!(h.rate < 0.5, "{}", h.rate);
    // 3. an edited early message (history rewrite): diverges there, later turns cannot be served from cache
    let mut r2 = req(5, t.clone(), SYS, "");
    r2.messages[2] = json!({"role":"user","content":"edited"});
    let h = observe_pair(req(4, t.clone(), SYS, ""), r2);
    assert_eq!(h.diverged_at, Some(8 + 1 + 2));
    // 4. identical repeat: everything cached
    let h = observe_pair(req(4, t.clone(), SYS, ""), req(4, t.clone(), SYS, ""));
    assert!((h.rate - 1.0).abs() < 1e-9 && h.diverged_at.is_none());
}

#[test]
fn caches_are_per_model_so_switching_models_mid_conversation_starts_cold() {
    let (api, url) = (ApiType::AnthropicMessages, "https://open.bigmodel.cn/api/anthropic");
    let (a, b) = (client(api, "GLM-5.3", url), client(api, "GLM-5.3-Flash", url));
    let mut sim = CacheSim::new(4096);
    assert_eq!(sim.observe("GLM-5.3", api, &body(&a, req(3, tools(8), SYS, ""))).rate, 0.0);
    assert_eq!(sim.observe("GLM-5.3-Flash", api, &body(&b, req(4, tools(8), SYS, ""))).rate, 0.0, "other model: cold");
    assert!(sim.observe("GLM-5.3", api, &body(&a, req(4, tools(8), SYS, ""))).rate > 0.8, "original model still warm");
}

#[test]
fn prompts_below_the_provider_minimum_are_not_cached() {
    let (api, model, url) = TARGETS[0].1.clone().into_parts();
    let c = client(api, model, url);
    let mut sim = CacheSim::new(4096);
    sim.observe(model, api, &body(&c, req(0, vec![], "s", "")));
    let h = sim.observe(model, api, &body(&c, req(0, vec![], "s", "")));
    assert!(h.below_minimum && h.rate == 0.0);
}
trait Parts { fn into_parts(self) -> (ApiType, &'static str, &'static str); }
impl Parts for ApiType { fn into_parts(self) -> (ApiType, &'static str, &'static str) { (self, "GLM-5.3", "https://open.bigmodel.cn/api/anthropic") } }
