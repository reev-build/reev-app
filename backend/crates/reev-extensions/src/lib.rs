//! Extension services (skills, commands, subagents, plugins, hooks, output styles)
//! ported from the original `packages/services` contract. Pure std + serde_json.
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
pub mod live;
pub mod mcp;
pub mod output_style;
pub mod pinning;
pub mod plugin_management;
pub mod plugins;
pub mod rpc;
pub mod scheduler;
pub mod official_mcp;
pub mod memory_stable_read;
pub mod skill_sync;
pub mod skills;
pub mod slash;
pub mod starter;
pub mod subagents;
pub mod tool_search;
