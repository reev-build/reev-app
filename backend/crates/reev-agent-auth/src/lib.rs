//! reev-agent-auth: subscription/account sign-in for REEV agent model providers.
//!
//! No async runtime and no openssl: blocking `ureq` (rustls + ring) and `ring`. Android-friendly.
//! Never logs tokens: `Debug` impls redact secrets.
pub mod catalog;
pub mod chatgpt;
pub mod codex_legacy;
pub mod device;
pub mod error;
pub mod http;
pub mod jwt;
pub mod loopback;
pub mod manager;
pub mod providers;
pub mod quarantine;
pub mod responses;
pub mod token;
pub mod util;

pub use error::{AuthError, Result};
pub mod registry;
pub mod manage;
