//! Extension services (skills, commands, subagents, plugins, hooks, output styles)
//! ported from the original `packages/services` contract. Pure std + serde_json.

/// Lock poisoning is self-healing for this state (it is rebuilt or re-read on the next call), so
/// recover the guard instead of cascading a panic from an unrelated thread - the same wedge class
/// as the engine (overlay 103) and tools (overlay 104) fixes.
#[allow(dead_code)]
pub(crate) fn lock_recover<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
pub mod agent_runtime;
pub mod automations;
pub mod archive;
pub mod bundles;
pub mod catalog;
pub mod compat;
pub mod commands;
pub mod frontmatter;
pub mod hook_trust;
pub mod hooks;
pub mod instructions;
pub mod instructions_ext;
pub mod live;
pub mod mcp;
pub mod official_mcp;
pub mod memory_stable_read;
pub mod output_style;
pub mod pinning;
pub mod plugin_install;
pub mod plugin_management;
pub mod plugins_agent;
pub mod plugins_seed;
pub mod plugin_sync;
pub mod plugin_sync_market;
pub mod plugins;
pub mod rpc;
pub mod scheduler;
pub mod settings_sync;
pub mod skill_registry;
pub mod skill_sync;
pub mod skills;
pub mod slash;
pub mod starter;
pub mod subagent_runs;
pub mod subagents;
pub mod tool_search;
pub mod tz_offset;
