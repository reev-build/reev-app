// Lint policy for the port: registry-shaped Value graphs and TS-mirrored function/error
// shapes trip these structurally; fixing them means fighting the reference design.
// Mechanical lints are fixed, not allowed.
#![allow(clippy::type_complexity)] // handler/registry maps mirror the TS shapes
#![allow(clippy::too_many_arguments)] // arity mirrors the TS function signatures
#![allow(clippy::result_large_err)] // error enums mirror TS throw shapes; boxing is a later perf pass
#![allow(clippy::large_enum_variant)] // variant sizes mirror the TS union shapes

//! REEV host services (settings, credentials, OAuth session store, provider config, model selection).
//! Sync core with file-lock + atomic-write persistence, compatible with the original `~/.zcode/v2` files.
/// Lock poisoning is self-healing for this state (it is rebuilt or re-read on the next call), so
/// recover the guard instead of cascading a panic from an unrelated thread - the same wedge class
/// as the engine (overlay 103), tools (104), android/hub/extensions (107) and protocol (108) fixes.
#[allow(dead_code)]
pub(crate) fn lock_recover<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub mod bot_project_runtime;
pub mod bots_types;
pub mod bots_messages;
pub mod bots_status;
pub mod bots_core;
pub mod bots_draft;
pub mod bots_topic;
pub mod bots_service;
pub mod bots_workspace;
pub mod bots_weixin;
pub mod bots_providers;
pub mod bots_feishu_provider;
pub mod bots_feishu;
pub mod bots_feishu_adapter;
pub mod bots_channel_reply;
pub mod bots_repo;
pub mod bots_reply;
pub mod cipher;
pub mod db_driver;
pub mod device_auth;
pub mod model_provider;
pub mod net_guard;
pub mod off_peak;
pub mod automation_schedule;
pub mod auto_archive;
pub mod tls_cert;
pub mod tls_front;
pub mod coding_plan;
pub mod conversation_share;
pub mod subagent_context;
pub mod v4_workflow;
pub mod credential;
pub mod db_profile;
pub mod db_arabic;
pub mod db_domain;
pub mod db_search;
pub mod db_entities;
pub mod db_meta;
pub mod db_meta_tools;
pub mod error;
pub mod execution_profile;
pub mod fsutil;
pub mod highspeed;
pub mod host_misc;
pub mod host_stores;
pub mod http_ureq;
pub mod oauth;
pub mod oauth_unauthorized;
pub mod oauth_providers;
pub mod paths;
pub mod project;
pub mod project_token;
pub mod provider_config;
pub mod provider_connect;
pub mod providers_api;
pub mod remote_projects;
pub mod rpc;
pub mod settings;
pub mod command_file_parser;
pub mod gen_ui;
pub mod gen_ui_references;
pub mod gen_ui_files;
pub mod settings_sync;
pub mod skill_sync;
pub mod usage_monitor;
pub mod usage_quota;
pub mod account_auth;
pub mod account_connection;
pub mod coding_plan_availability;
pub mod usage_stats;
pub mod mcp_quota;
pub mod vault;

pub use error::{ServiceError, ServiceResult};
