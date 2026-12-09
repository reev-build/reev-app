//! reev-agent-core: session engine + agent loop of the zcode CLI, ported to Rust.
//!
//! Layout: `types` (messages, events, errors), `traits` (ModelClient / ToolRuntime / AgentClient:
//! the seams other tracks implement), `store` (session persistence), `engine` (turns, queue,
//! interrupts, permissions, event stream), `rpc` (JSON-RPC method surface of `app-server --stdio`).
//! Everything is synchronous + threads (no async runtime) so it links cleanly into Android builds.
pub mod breaker;
pub mod compact_prompt;
pub mod media_budget;
pub mod media_project;
pub mod session_refs;
pub mod tool_input_stream;
pub mod argcheck;
pub mod automation;
pub mod auto_resolution;
pub mod banner;
pub mod coalesce;
pub mod engine;
pub mod eval;
pub mod filechanges;
pub mod genui;
pub mod goal_read;
pub mod histctx;
pub mod holdpolicy;
pub mod hooks;
pub mod loaded_skills;
pub mod loopguard;
pub mod microcompact;
pub mod offpeak;
pub mod rpc;
pub mod store;
pub mod taskindex;
pub mod trajectory;
pub mod testing;
pub mod text;
pub mod traits;
pub mod trim;
pub mod twop;
pub mod types;
pub mod wire;

pub use histctx::{HistoryTrigger, HistoryContextCfg, HistoryContextProvider, HistoryContextQuery};
pub use coalesce::{CoalesceCfg, StreamCoalescer};
pub use goal_read::GoalReadTools;
pub use hooks::CommandHookRunner;
pub use loopguard::{LoopGuard, LoopGuardConfig};
pub use engine::BudgetHook;
pub use automation::{AutomationPort, AutomationRunner, Budget, UnattendedRun};
pub use microcompact::{CfgFor, MicroCfg, RecallBackend, RecallStore};
pub use engine::{MemExtractCfg, TierLadder};
pub use engine::{Engine, EngineConfig, InProcessClient, NestedInstructions};
pub use engine::hostside::HostSample;
pub use engine::subruns::{SpawnedSubagent, SubagentRunsPort, SubRun};
pub use engine::subwatch::SubagentLimits;
pub use engine::memwrite::MemoryStorePort;
pub use store::{FileStore, MemStore, SessionStore};
pub use traits::*;
pub use types::*;
