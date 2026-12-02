//! Conversation share service (channel `conversation-share`): publish/import shared
//! conversations with integrity-checked projections. Port of
//! `packages/services/src/conversation-share/`, layered pure-first:
//! integrity → formatter → projection → artifacts → workflow → http → service.

pub mod api;
pub mod bridge;
pub mod client;
pub mod content;
pub mod discovery;
pub mod formatter;
pub mod import;
pub mod integrity;
pub mod projection;
pub mod rows;
pub mod service;
pub mod tool_display;
pub mod preview;
pub mod workflow;

pub const CHANNEL: &str = "conversation-share";
pub const COMMANDS: &[&str] = &[
    "getCapabilities",
    "preflight",
    "publish",
    "importShare",
    "getImportedConversation",
    "getPreview",
    "getContinuation",
];
