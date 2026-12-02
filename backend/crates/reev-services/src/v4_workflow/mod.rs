//! v4 workflowRuns live-state reducer: a faithful Rust port of the TS
//! family `packages/shared/src/zcode-protocol-v4/workflow-runs*.ts` (+workflow-artifact.ts).
//! One journal progress event -> Option<WorkflowRunsState> (None = no semantic change,
//! idempotent replay). Pure: no clock, no I/O. Run state is serde_json::Value with
//! preserve_order, mirroring the TS object's optional-key / spread semantics 1:1;
//! the reducer exit reorders keys to the schema declaration order (canonical_workflow_run).
//! The key-level diff/apply half (workflow-runs-delta.ts) is NOT ported: its only
//! consumer is the subscription frame path, which the hub does not serve. Deviation flagged.
pub mod limits;
pub mod entries;
pub mod tables;
pub mod unlisted;
pub mod caps;
pub mod actor_status;
pub mod actor_session;
pub mod artifacts;
pub mod artifact;
pub mod concurrency;
pub mod holes;
pub mod phases;
pub mod node_progress;
pub mod eviction;
pub mod started;
pub mod delta;
pub mod reducer;

pub use limits::{WorkflowRunEntryLimits, ENTRY_LIMITS, WORKFLOW_RUNS_LIMITS};
pub use reducer::{reduce_workflow_runs_state, WorkflowRunProgressEnvelope, WorkflowRunsState};
