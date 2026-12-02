//! reev-index: sessions-index topic (port of sessions-index.ts, sessions-index-projection.ts,
//! sessions-index-fanout-throttle.ts, sessions-index-publisher.ts, sessions-index-publisher-registry.ts).
//!
//! Boundary: the CLI owns conversation projection. This crate takes already-derived
//! [`ConversationFacts`] (the fields `deriveSessionSummary` reads from a ConversationSnapshot),
//! so no snapshot/row-kind schema is duplicated here. `workflowActivity` is an opaque JSON value:
//! its derivation stays in the CLI, equality is JSON equality exactly as in the TS projection.
pub mod projection;
pub mod publisher;
pub mod throttle;
pub mod types;
pub use projection::{derive_session_summary, ConversationFacts, PendingFact, PendingKind, SessionsIndexProjection, SummaryExtra};
pub use publisher::{Base, PublisherRegistry, Reservation, SessionsIndexPublisher, SubscribeResult, SubscribeMode};
pub use throttle::{FanoutThrottle, WORKFLOW_PROGRESS_INDEX_FANOUT_MS};
pub use types::*;
