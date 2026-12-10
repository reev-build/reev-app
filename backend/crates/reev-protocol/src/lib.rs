// Lint policy: TS-mirrored shapes across the protocol lanes; mechanical lints are fixed.
#![allow(clippy::type_complexity)]
#![allow(clippy::too_many_arguments)]
#![allow(clippy::result_large_err)]
#![allow(clippy::large_enum_variant)]
#![allow(clippy::enum_variant_names)]

//! REEV v4 conversation protocol (Rust).
//!
//! Layers, bottom to top:
//! * [`binary`]    crc32 + strict base64 (byte-compatible with the reference TS)
//! * [`wire`]      physical wire frames (`complete` / `fragment`), wire version 3
//! * [`codec`]     encoder: size-measured complete-or-fragment split
//! * [`assembler`] incremental reassembly state machine with all fault codes
//! * [`frame`]     logical topic frames, snapshot, rows, delta ops
//! * [`apply`]     client apply algorithm (snapshot replace, gap -> resync)
//! * [`command`]   command envelope, CAS rules, ack
//! * [`handshake`] explicit version handshake + per-connection scope
//! * [`rpc`]       JSON-over-WebSocket message framing
//! * `ws`          tokio-tungstenite server/client glue with token + Origin checks

#![allow(
    clippy::unnecessary_map_or,
    clippy::int_plus_one,
    clippy::manual_is_multiple_of
)]

#[cfg(feature = "ws")]
pub mod pairing;
pub mod bandwidth;
pub mod preview_origin;
pub mod apply;
pub mod assembler;
pub mod attachments;
pub mod auth_rate;
pub mod backoff;
pub mod binary;
pub mod cli_bridge;
pub mod codec;
pub mod client_action;
pub mod command;
pub mod frame;
pub mod fsearch;
pub mod handshake;
#[cfg(feature = "ws")]
pub mod http_routes;
#[cfg(feature = "ws")]
pub mod hub;
pub mod limits;
pub mod mcp_apps;
pub mod publisher;
pub mod rpc;
pub mod services;
pub mod services_backend;
pub mod services_bots;
pub mod services_remote;
pub mod services_taskgroups;
pub mod services_settings;
pub mod settings_file;
pub mod user_instructions;
pub mod v4_bridge;
pub mod engine_executor;
pub mod wire;
#[cfg(feature = "ws")]
pub mod ws;


/// Lock poisoning is self-healing for this state (it is rebuilt or re-read on the next call), so
/// recover the guard instead of cascading a panic from an unrelated thread - the same wedge class
/// as the engine (overlay 103), tools (104) and android/hub/extensions (107) fixes.
#[allow(dead_code)]
pub(crate) fn lock_recover<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// V4 wire protocol version. Hello / clientHello carry exactly this value.
pub const PROTOCOL_VERSION: u32 = 3;
/// Versions this build can speak. Exactly one today; the handshake reports the list on mismatch.
pub const SUPPORTED_VERSIONS: &[u32] = &[PROTOCOL_VERSION];
