// Lint policy: TS-mirrored callback/registry shapes; mechanical lints are fixed.
#![allow(clippy::type_complexity)]

//! `reev-agent-models`: model-provider layer of the in-process REEV agent (no Node).
pub mod anthropic;
pub mod decode;
pub mod openai;
pub mod optmap;
pub mod auth;
pub mod retry;
pub mod rules;
pub mod rules_feed;
pub mod transport;
pub mod client;
pub mod directory;
pub mod core_adapter;
pub mod shape;
pub mod telemetry;
pub mod routing;
pub mod compaction;
pub mod warm;
pub mod usage;
pub mod quota;
pub mod estimate;
pub mod timing;
pub mod cache_harness;
pub mod breaker;
pub mod capabilities;
pub mod media;
pub mod media_parts;
pub mod runtime;
pub mod provisioning;
pub mod builtin_release;
pub mod health;
pub mod adaptive;
#[cfg(feature = "auth")]
pub mod chatgpt_signin;
pub mod gate;
pub mod selection_guard;
pub mod schema_stats;
pub mod rule_schema;
pub mod arabic;
pub mod mock;
pub mod cache_policy;
pub mod max_tokens;
pub mod route_observe;
pub mod tier_ladder;
pub mod overrides;
pub mod discovery;
#[cfg(feature = "tools")]
pub mod web_net;
#[cfg(feature = "tools")]
pub mod admin_impl;
#[cfg(feature = "tools")]
pub mod personal_admin;
#[cfg(feature = "auth")]
pub mod registry_bridge;
pub mod sse;
pub mod live;
pub mod legacy_reasoning;
pub mod live_ws;
pub mod types;
pub use types::*;

/// `reev_context::build_request` (slim tools, cache breakpoints) without the trailing `<state>` message when
/// there is no dynamic state to send.
pub(crate) fn base_request(req: &TurnRequest, cache: bool) -> serde_json::Value {
    let mut b = reev_context::build_request(&req.system, &req.tools, &req.messages, &req.dynamic_state, cache);
    if req.dynamic_state.is_empty() {
        if let Some(m) = b["messages"].as_array_mut() { m.pop(); }
    }
    b
}
