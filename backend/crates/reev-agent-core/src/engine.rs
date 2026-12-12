//! Session engine + agent loop (port of core/runtime turn.ts, steering.ts, command-queue.ts,
//! turn-model-step.ts, events.ts, message-persistence.ts, permission broker flow).
use crate::store::SessionStore;
use crate::text;
use crate::traits::*;
use crate::types::*;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use reev_context::recorder::{Recorder, RequestRec, ToolRec};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

const EVENT_RETENTION: usize = 5000;

/// `session/fork` history target (shared/src/zcode-protocol/index.ts zcodeSessionHistoryTargetSchema).
pub enum ForkTarget {
    /// Fork from the latest checkpoint; without workspace checkpoints this is the full history.
    LatestCheckpoint,
    /// Fork after this message (inclusive).
    Message(String),
    /// Fork at a checkpoint. Checkpoint ids are `cp_<assistantMessageId>` (one per assistant
    /// message) until workspace checkpoints are ported with the tools lane.
    Checkpoint(String),
}

pub type NestedInstructions = Arc<dyn Fn(&str, &str, &HashSet<String>) -> Vec<(String, String)> + Send + Sync>;

pub struct EngineConfig {
    pub store: Arc<dyn SessionStore>,
    pub model: Arc<dyn ModelClient>,
    pub tools: Arc<dyn ToolRuntime>,
    pub default_model: Option<String>,
    pub system_prompt: Option<String>,
    /// cwd for sessions created without one (empty/missing `cwd` in session/create). The host's default
    /// workspace root on Android; None keeps the historical `"."` fallback.
    pub default_cwd: Option<String>,
    /// Safety cap on model steps per turn.
    pub max_steps: usize,
    /// None = wait for the host forever (until interrupted).
    pub permission_timeout: Option<Duration>,
    /// AskUserQuestion auto-resolution: the registry every question wait consults. Defaults to the reference's
    /// 60 s hidden grace and 300 s deadline, enabled; a test replaces it with a fast one, and the host's settings
    /// command talks to it through `Engine::auto_resolution`.
    pub auto_resolution: Arc<crate::auto_resolution::AutoResolution>,
    /// Live source for the permission timeout, read at the start of every permission and elicitation wait: the host
    /// reads its settings file, so a value written while the engine runs reaches the next prompt instead of waiting
    /// for a restart. When wired it wins over `permission_timeout`, the way `catalog_fn` wins over `catalog`; None
    /// keeps the static value (tests, and hosts with no settings file).
    pub permission_timeout_fn: Option<Arc<dyn Fn() -> Option<Duration> + Send + Sync>>,
    /// Model context window in tokens; enables auto-compaction.
    pub context_window: Option<usize>,
    /// Auto-compact when the estimated context reaches this percent of the window.
    pub compact_threshold_pct: usize,
    /// Number of most recent user-turn groups kept verbatim after a compaction.
    pub compact_keep_turns: usize,
    pub hooks: Option<Arc<dyn HookRunner>>,
    /// Background compactor (reev-agent-models); replaces the blocking threshold compaction when set.
    pub compactor: Option<Arc<dyn TurnCompactor>>,
    /// Model middleware handles (warming/metering): activity, session forget, cache hit rate.
    pub middleware: Vec<Arc<dyn ModelMiddleware>>,
    /// Model catalog in `settings.model.available` shape (levels drive setThoughtLevel validation).
    pub catalog: Vec<Value>,
    /// Live catalog source. When set it wins over `catalog` on every snapshot, so a provider added after start
    /// (sign-in, API key) shows up in `settings.model.available` without an app restart.
    pub catalog_fn: Option<Arc<dyn Fn() -> Vec<Value> + Send + Sync>>,
    /// Ask the model for a short title after the first turn (replaces the first-input title).
    pub generate_titles: bool,
    /// Content-free performance log (reev-context recorder). Off unless the user turned it on in settings.
    pub perf_log_consent: bool,
    /// Provider cache TTL plus a safety margin (ms). A changed tool set is applied only once the session has been idle this long.
    pub cache_ttl_ms: u64,
    /// Cost-gated clearing of old tool results / Write inputs (see `microcompact`). None: off.
    pub microcompact: Option<crate::microcompact::MicroCfg>,
    /// USD of a usage figure for the session's model (budget caps of automation runs). None: maxUsd is not enforceable.
    pub automation_cost: Option<crate::automation::CostFn>,
    /// resolves an attachment artifact ref to a data URL (editUserQuery attachments)
    /// Called after every completed turn with `(sessionId, turnId, messages of the turn)`, unless the turn was
    /// submitted with `modelExecution.memoryExtraction: "skip"`. Runs with no engine lock held.
    /// Opt-in: retrieved older history appended (request-only) once the history outgrew the window. Default off.
    pub history_context: Option<crate::histctx::HistoryContextCfg>,
    /// Opt-in: merge live `model.streaming` pushes per frame (see `coalesce`). Default off; the event log is never merged.
    pub stream_coalesce: Option<crate::coalesce::CoalesceCfg>,
    /// Entitlement check for a requested model; Err(reason) refuses the switch (at request and again at apply).
    /// Late tool-set change policy (None = hold until cold/compaction/forced, the previous behavior).
    /// Default off. Some(C): tool results over C tokens reach the model as head + marker + tail; `tool_output_get` fetches the rest.
    pub tool_output_trim_tokens: Option<usize>,
    /// Validate tool-call arguments against the tool schema before execution (default on).
    pub validate_tool_args: bool,
    pub hold_policy: Option<crate::holdpolicy::HoldPolicy>,
    /// `cwd -> budgeted project instructions text` (AGENTS.md / CLAUDE.md / rules after `apply_budget`). Frozen into the
    /// session's system prompt at its first model step so the cached prefix never moves. None/empty = no block.
    pub project_instructions: Option<Arc<dyn Fn(&str) -> String + Send + Sync>>,
    /// `(cwd, touched path, already loaded)` -> new `(path, content)` instruction files to inject lazily after a
    /// Read/Edit/Write/Glob result. They arrive as one system-reminder message at the next step boundary.
    pub nested_instructions: Option<NestedInstructions>,
    /// Session mailbox drain (see `engine::mailbox`): unread messages from other sessions, one formatted block each.
    pub mailbox: Option<mailbox::MailboxDrain>,
    /// Reads a workspace file for `@`-mentions: `(cwd, relative path) -> text`. None = mentions are reported as skipped.
    pub mention_reader: Option<mentions::MentionReader>,
    /// Circuit breaker ladder (steer -> constrain -> stop). None = off (default).
    pub breaker: Option<crate::breaker::BreakerCfg>,
    /// Built-in propose-only memory extractor (one side call per completed turn). None = off (default).
    pub memory_extract: Option<MemExtractCfg>,
    /// Tier order for `session/retryStronger` (selection -> next stronger selection, None = top). Supplied by the router.
    pub tier_ladder: Option<TierLadder>,
    /// Append the "referenced session" reminder when a prompt contains `#sess_...` (reference behavior; default on).
    pub session_reference_reminder: bool,
    /// Where approved agent memory goes (see `engine::memwrite`). None = `memory/*` is unavailable.
    pub memory_store: Option<Arc<dyn memwrite::MemoryStorePort>>,
    /// true (default): agent memory writes wait for the user's approval; false: written at once, shown with undo.
    pub memory_approval: bool,
    /// Subagent supervision: concurrency cap, per-child limits, progress throttle, result cap (see `engine::subwatch`).
    pub subagent_limits: subwatch::SubagentLimits,
    /// Strip ANSI / control / hidden-direction characters from untrusted ingest results (WebFetch, WebSearch, MCP). Default ON.
    pub sanitize_untrusted_output: bool,
    /// Character cap for untrusted ingest results (0 = none). Default 60_000. Applies with `sanitize_untrusted_output`.
    pub untrusted_output_cap_chars: usize,
    /// Subagent-run policy (`host/subagent-runs`): per-step reports, compact/handoff/stop directives, depth limit.
    pub subagent_runs: Option<Arc<dyn subruns::SubagentRunsPort>>,
    /// `cwd -> combined hash` of the project instruction files (`instructions::combined_hash`). Compared once per turn;
    /// a change after the first turn emits `instructions.changed` with a banner. The frozen system prompt is not touched.
    pub instructions_hash: Option<Arc<dyn Fn(&str) -> String + Send + Sync>>,
    /// `cwd -> skill names` currently installed. A change after the first turn appends ONE new `skillsLive` message
    /// (append-only, so the cached prefix is kept); the frozen tool block is not touched.
    pub skills_live: Option<Arc<dyn Fn(&str) -> Vec<String> + Send + Sync>>,
    /// `cwd -> agent-listing block` for the Agent tool's `<system-reminder>` announcement (the heading and the
    /// `- name: description (Tools: ...)` lines are the provider's). Emitted ONCE per session, frozen, never
    /// recomputed or withdrawn: the profile set is fixed for the session and there are no deltas. None = the
    /// tool description's "listed in <system-reminder> messages" points at nothing, which is why a host that
    /// registers the Agent tool installs this. The host gates it on the Agent tool being present.
    pub agent_listing: Option<Arc<dyn Fn(&str) -> Option<String> + Send + Sync>>,
    /// `(cwd, agent name) -> colour name` for the Agent tool call's OWN input. The colour a profile was
    /// given in settings has to reach the transcript, and the result's meta does not survive a reload;
    /// the call's input does, so the engine stamps the colour there before the call is emitted and
    /// stored. None, or a name with no colour, stamps nothing and the card falls back to the name hash.
    pub subagent_color: Option<Arc<dyn Fn(&str, &str) -> Option<String> + Send + Sync>>,
    pub model_gate: Option<Arc<dyn Fn(Option<&str>, Option<&Value>) -> Result<(), String> + Send + Sync>>,
    /// Opt-in gen-ui (option B): one state-context append on user send, stripped for display, plus the prompt block.
    pub gen_ui: Option<crate::genui::GenUiCfg>,
    /// Arabic-first input hygiene: the model sees `text::normalize_user_input` of user messages (the stored original
    /// and the UI keep what the user typed). Pure, so the prefix stays stable. Default off; the Android host turns it on.
    pub normalize_user_input: bool,
    /// Append `text::REPLY_LANGUAGE_RULE` to the system prompt: answer in the user's language, keep code, identifiers
    /// and paths in English and left-to-right. Frozen with the prompt, so it never moves the cache prefix. Default off.
    pub reply_language_rule: bool,
    /// 2P mode (spec §34): live source of the connection facts + custom instructions for the "Database Analysis Mode (2P)"
    /// system-prompt section (`twop::build_section`). Read on every request, used only by `twop` sessions (not workflow
    /// actors, not sessions with a system override); None / Some(None) = no section.
    pub twop_context: Option<Arc<dyn Fn() -> Option<crate::twop::TwopContext> + Send + Sync>>,
    pub memory_extractor: Option<Arc<dyn Fn(&str, &str, &[Message]) + Send + Sync>>,
    pub artifact_reader: Option<Arc<dyn Fn(&str) -> Option<String> + Send + Sync>>,
    /// Bounds on the per-call trajectory file (`session/trajectory`). The defaults are the shipped
    /// ceilings; a test shrinks them so the ceiling itself is what runs.
    pub trajectory_caps: crate::trajectory::Caps,
}

impl EngineConfig {
    pub fn new(store: Arc<dyn SessionStore>, model: Arc<dyn ModelClient>, tools: Arc<dyn ToolRuntime>) -> Self {
        Self { store, model, tools, default_model: None, system_prompt: None, default_cwd: None, max_steps: 200, permission_timeout: Some(Duration::from_secs(120)), permission_timeout_fn: None, auto_resolution: crate::auto_resolution::AutoResolution::with_defaults(), context_window: None, compact_threshold_pct: 100, compact_keep_turns: 1, hooks: None, compactor: None, middleware: vec![], catalog: vec![], catalog_fn: None, generate_titles: false, perf_log_consent: false, cache_ttl_ms: 305_000, microcompact: None, automation_cost: None, artifact_reader: None, memory_extractor: None, history_context: None, stream_coalesce: None, model_gate: None, hold_policy: None, validate_tool_args: true, instructions_hash: None, skills_live: None, agent_listing: None, subagent_color: None, project_instructions: None, nested_instructions: None, subagent_runs: None, tool_output_trim_tokens: None, mailbox: None, mention_reader: None, breaker: None, memory_extract: None, tier_ladder: None, session_reference_reminder: true, memory_store: None, memory_approval: true, subagent_limits: subwatch::SubagentLimits::default(), sanitize_untrusted_output: true, untrusted_output_cap_chars: 60_000, gen_ui: None, normalize_user_input: false, reply_language_rule: false, twop_context: None, trajectory_caps: crate::trajectory::Caps::default() }
    }
}

pub type BudgetHook = Arc<dyn Fn(&str, u64, u64, f64) -> Option<String> + Send + Sync>;

#[derive(Clone, Debug)]
pub(crate) struct QItem {
    pub id: String,
    pub text: String,
    /// goal continuation: starts even when auto-drain is off
    pub forced: bool,
    /// editUserQuery: attachments / quotes / highspeed card carried onto the user message
    pub intent: Option<Value>,
    pub exec: Option<Arc<ExecCfg>>,
    /// The v4 `requestedDelivery` the client was admitted with (`startNow | queue | guide`), echoed back on the
    /// item so a client can tell a guide from a queued follow-up. None for inputs the engine made itself
    /// (goal continuation, mailbox delivery) - no client admitted them, so none is invented.
    pub delivery: Option<String>,
    /// What the client asked for, before any demotion. `delivery` above is what we admitted; this is the
    /// value the command carried on arrival. The two differ exactly when a guide fell back to the queue
    /// (attachments, or a turn already being stopped), and the pair is the fact the reference's
    /// `conversationInputDeliverySchema` exists to carry: "asked for X, got Y".
    pub requested: Option<String>,
    /// Admission sequence: assigned once, when the item enters the queue, from the session's monotonic
    /// counter. Promotion moves an item and must not renumber it, and an index is not a substitute - a
    /// drop renumbers everything behind it, so a client sorting on an index sees a stable list jump.
    pub admission_seq: u64,
    /// The v4 `commandId` the input was admitted with, echoed back on the item as `sourceCommandId` so the
    /// client can settle its optimistic row from the queue instead of waiting on its accepted-input watchdog.
    /// None for inputs no client admitted.
    pub command: Option<String>,
    /// A `session/continue` item: the turn runs the conversation as it stands instead of adding a user row.
    /// The partial answer the cut-off turn already appended is what the model is asked to go on from, so a
    /// user message here would put words in the user's mouth and change what is being continued.
    pub continue_turn: bool,
}

/// Queue item as the client sees it: id, text, and the admitted delivery and command id when there were any.
/// The keys are absent, never null, when nothing was admitted.
pub(crate) fn queue_item_json(i: &QItem) -> Value {
    // `delivery` is the reference's own object, not a bare string: `conversationInputDeliverySchema`
    // (packages/shared/src/zcode-protocol-v4/input-intent.ts:36-42) is `.strict()` with `requested` and
    // `admitted` required, and the client splits its queue on `delivery.admitted === "guide"`. Both keys
    // go out together or neither does: a client send always carries a requested value, and an item
    // nothing admitted has no delivery key at all rather than a half object a strict reader would reject.
    // `fallbackReasonCode` is optional in that schema and stays absent - there is no fallback to name
    // beyond the demotion, which the pair itself already reports.
    let mut v = json!({"queueItemId": i.id, "text": i.text, "order": {"admissionSeq": i.admission_seq}});
    if let Some(a) = &i.delivery {
        // "auto" is a legal request and never a legal admission - it means the engine chooses, and the
        // choice is made where the item is pushed. This is the assertion that keeps it that way.
        debug_assert!(matches!(a.as_str(), "startNow" | "queue" | "guide"), "admitted is never auto: {a}");
        // An item that recorded no request (an older caller) reports the identity rather than a phase we
        // never had: asked for what it got.
        let req = i.requested.clone().unwrap_or_else(|| a.clone());
        v["delivery"] = json!({"requested": req, "admitted": a});
    }
    if let Some(c) = &i.command {
        v["sourceCommandId"] = json!(c);
    }
    v
}

/// What the turn-end does with the queue: `(chain, dropped)`.
///
/// A guide-mode turn that ends without completing used to clear the queue outright. That lost an admitted
/// user send with no userInput row (rows are made from turn.started, and its turn never started), no error
/// and no event, after the composer had already cleared on the accepted ack. An item that carries the
/// admitted command id (see `send_item_delivered`) is a real send: keep it and chain its own turn. A steer
/// (`command: None`) dies with the turn it was steering and comes back in `dropped`, so the caller can say so.
pub(crate) fn turn_end_policy(
    items: &mut std::collections::VecDeque<QItem>,
    outcome: &str,
    chain_flag: bool,
    guide: bool,
    auto: bool,
) -> (bool, Vec<QItem>) {
    let mut dropped = vec![];
    let mut retained_send = false;
    if outcome == "interrupted" && !chain_flag {
        // A user stop ends everything the user had in flight. Anything still queued (a follow-up typed while the
        // turn ran, a steer) belongs to the stopped task: left in the queue it ran BEFORE the next thing the user
        // sends, in either follow-up mode. Only an error or crash keeps an admitted send (below).
        dropped.extend(items.drain(..));
        return (false, dropped);
    }
    if outcome != "completed" && !chain_flag && guide {
        let mut kept = std::collections::VecDeque::with_capacity(items.len());
        for it in items.drain(..) {
            if it.command.is_some() {
                retained_send = true;
                kept.push_back(it);
            } else {
                dropped.push(it);
            }
        }
        *items = kept;
    }
    let forced = items.front().map(|i| i.forced).unwrap_or(false);
    let chain = !items.is_empty()
        && (outcome == "completed" || chain_flag || retained_send)
        && (guide || auto || chain_flag || forced || retained_send);
    (chain, dropped)
}

/// Drain decision for one model step when the session's follow-up mode is "queue" and the turn is past its first
/// step: a per-send guide is injected before this model step instead of waiting for the turn to end, but only
/// guides at the FRONT of the queue - a guide behind an older plain input would overtake it, so it is demoted to
/// a plain follow-up and reported (reference: `guide.noToolBoundary`). Returns how many front items to drain.
pub(crate) fn drain_steerable_front(q: &mut std::collections::VecDeque<QItem>) -> usize {
    let n = q.iter().take_while(|i| i.delivery.as_deref() == Some("guide")).count();
    let blocked = q.iter().skip(n).filter(|i| i.delivery.as_deref() == Some("guide")).count();
    if blocked > 0 {
        for i in q.iter_mut().skip(n) {
            if i.delivery.as_deref() == Some("guide") {
                i.delivery = Some("queue".to_string());
            }
        }
        log::info!("REEV_GUIDE fallback reason=guide.noToolBoundary count={blocked}"); // logcat marker
    }
    n
}

#[cfg(test)]
mod steer_front_tests {
    use super::*;
    use std::collections::VecDeque;

    fn item(id: &str, delivery: Option<&str>) -> QItem {
        QItem { id: id.into(), text: id.into(), forced: false, intent: None, exec: None, delivery: delivery.map(str::to_string), requested: delivery.map(str::to_string), admission_seq: 0, command: None, continue_turn: false }
    }

    fn cmd_item(id: &str, text: &str, command: Option<&str>) -> QItem {
        let mut i = item(id, None);
        i.text = text.into();
        i.command = command.map(str::to_string);
        i
    }

    #[test]
    fn a_failed_turn_keeps_admitted_sends_and_chains_them() {
        let mut q = VecDeque::from(vec![cmd_item("steer", "s", None), cmd_item("send", "x", Some("cmd-1"))]);
        let (chain, dropped) = turn_end_policy(&mut q, "error", false, true, true);
        assert!(chain, "the kept send must start its own turn");
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].id, "send");
        assert_eq!(dropped.len(), 1);
        assert_eq!(dropped[0].id, "steer");
    }

    #[test]
    fn a_user_stop_drops_everything_queued_in_either_mode() {
        for guide in [true, false] {
            let mut q = VecDeque::from(vec![cmd_item("send", "x", Some("cmd-1")), cmd_item("steer", "s", None)]);
            let (chain, dropped) = turn_end_policy(&mut q, "interrupted", false, guide, true);
            assert!(!chain && q.is_empty(), "guide={guide}: a stopped turn must not chain queued work");
            assert_eq!(dropped.len(), 2, "guide={guide}");
        }
        // an interrupted turn that a mailbox asked to continue still continues
        let mut q = VecDeque::from(vec![cmd_item("send", "x", Some("cmd-1"))]);
        let (chain, dropped) = turn_end_policy(&mut q, "interrupted", true, true, true);
        assert!(chain && dropped.is_empty());
    }

    #[test]
    fn steers_alone_die_with_the_turn_and_are_reported() {
        let mut q = VecDeque::from(vec![cmd_item("steer", "s", None)]);
        let (chain, dropped) = turn_end_policy(&mut q, "interrupted", false, true, true);
        assert!(!chain && q.is_empty());
        assert_eq!(dropped.len(), 1);
    }

    #[test]
    fn a_completed_turn_and_queue_mode_drop_nothing() {
        let mut q = VecDeque::from(vec![cmd_item("send", "x", Some("c"))]);
        let (chain, dropped) = turn_end_policy(&mut q, "completed", false, true, true);
        assert!(chain && dropped.is_empty() && q.len() == 1);
        let mut q = VecDeque::from(vec![cmd_item("send", "x", Some("c"))]);
        let (chain, dropped) = turn_end_policy(&mut q, "error", false, false, true);
        assert!(!chain && dropped.is_empty() && q.len() == 1, "queue mode never cleared; behaviour unchanged");
    }

    #[test]
    fn a_new_session_defaults_to_queue_mode() {
        let e = Engine::new(EngineConfig::new(
            std::sync::Arc::new(crate::store::MemStore::default()),
            std::sync::Arc::new(crate::testing::ScriptedModel::new(vec![])),
            std::sync::Arc::new(crate::testing::FakeTools),
        ));
        let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
        assert_eq!(e.handle("session/queue", json!({"sessionId": id})).unwrap()["followupMode"], "queue");
    }

    // The shell settles an accepted send from the queue too, so a queued item reports the client's own id.
    #[test]
    fn admission_seq_is_monotonic_and_survives_promotion() {
        let mut q = Queue::default();
        for (id, d) in [("a", "queue"), ("b", "guide"), ("c", "queue")] {
            let seq = q.admit();
            let mut i = item(id, Some(d));
            i.admission_seq = seq;
            q.items.push_back(i);
        }
        assert_eq!(q.items.iter().map(|i| i.admission_seq).collect::<Vec<_>>(), vec![0, 1, 2]);
        // Promotion moves the item and must not renumber it - the case an index-derived value gets wrong.
        let kept = q.items.back().unwrap().admission_seq;
        assert!(q.promote("c"), "the promotion path finds the item");
        assert_eq!(q.items.front().unwrap().admission_seq, kept, "the promoted item keeps its number");
        assert_eq!(q.items.iter().map(|i| i.admission_seq).collect::<Vec<_>>(), vec![2, 0, 1],
            "it leads the queue and nothing behind it renumbers");
        assert_eq!(q.admit(), 3, "the next admission takes the next number, never a reused one");
        // and the wire carries both the number and the object-shaped delivery
        let v = queue_item_json(q.items.front().unwrap());
        assert_eq!(v["order"]["admissionSeq"], json!(2));
        assert_eq!(v["delivery"], json!({"requested": "queue", "admitted": "queue"}));
    }

    #[test]
    fn queue_item_json_reports_the_admitted_command() {
        let mut i = item("q1", Some("queue"));
        i.command = Some("cmd-9".into());
        let v = queue_item_json(&i);
        assert_eq!(v["sourceCommandId"], json!("cmd-9"));
        assert_eq!(v["delivery"], json!({"requested": "queue", "admitted": "queue"}));
        // nothing admitted: the key stays absent rather than null
        assert!(queue_item_json(&item("q2", None)).get("sourceCommandId").is_none());
    }

    #[test]
    fn a_demoted_guide_reports_what_was_asked_and_what_was_admitted() {
        // The pair is the fact: the client asked for a steer, the engine admitted a queued follow-up.
        // Both keys or neither - a half object is what a strict reader rejects.
        let mut i = item("q1", Some("queue"));
        i.requested = Some("guide".into());
        let v = queue_item_json(&i);
        assert_eq!(v["delivery"], json!({"requested": "guide", "admitted": "queue"}));
        // nothing admitted: no delivery key at all, not a half object and not null
        assert!(queue_item_json(&item("q2", None)).get("delivery").is_none());
    }

    #[test]
    fn auto_is_a_legal_request_and_never_a_legal_admission() {
        // "auto" means the engine chooses; the choice is made where the item is pushed, so a request for
        // it travels as requested:"auto" beside a real admission.
        let mut i = item("q1", Some("queue"));
        i.requested = Some("auto".into());
        let v = queue_item_json(&i);
        assert_eq!(v["delivery"], json!({"requested": "auto", "admitted": "queue"}));
    }

    #[test]
    #[should_panic(expected = "admitted is never auto")]
    fn an_admitted_value_of_auto_is_refused() {
        // The direction, not the word: "auto" is fine as a request and refused as an admission, because
        // the reference's schema allows it in one enum and not the other.
        let v = queue_item_json(&item("q1", Some("auto")));
        let _ = v;
    }

    #[test]
    fn front_guides_drain_and_a_blocked_guide_falls_back_to_queue() {
        // guides at the front go, in admission order
        let mut q = VecDeque::from(vec![item("a", Some("guide")), item("b", Some("guide"))]);
        assert_eq!(drain_steerable_front(&mut q), 2);
        // an older plain input is a barrier: nothing drains and the guide behind it becomes a plain follow-up
        let mut q = VecDeque::from(vec![item("a", None), item("b", Some("guide"))]);
        assert_eq!(drain_steerable_front(&mut q), 0);
        assert_eq!(q[1].delivery.as_deref(), Some("queue"));
        // a guide in front of a barrier still goes; the one behind it falls back
        let mut q = VecDeque::from(vec![item("a", Some("guide")), item("b", None), item("c", Some("guide"))]);
        assert_eq!(drain_steerable_front(&mut q), 1);
        assert_eq!(q[2].delivery.as_deref(), Some("queue"));
        // nothing queued
        let mut q = VecDeque::new();
        assert_eq!(drain_steerable_front(&mut q), 0);
    }
}

/// Parallel-batch counters for one turn (delta L); reported on the turn-completed event.
#[derive(Default)]
struct BatchStats {
    /// Batches of 2+ parallel-safe calls executed concurrently.
    batches: usize,
    /// Calls that ran inside such batches.
    calls: usize,
}

#[derive(Default)]
struct Queue {
    items: VecDeque<QItem>,
    running: bool,
    /// start the next queued item right after this turn, even if it was interrupted (sendQueuedNow)
    chain: bool,
    /// The next admission sequence. Incremented once per admitted item, under the lock that already
    /// guards the push, so two admissions cannot share a number and none can be skipped by a drop.
    next_admission_seq: u64,
}

impl Queue {
    /// The sequence an item is admitted with. Called at every push, before the item exists, so the
    /// number belongs to the admission rather than to the position the item happens to land in.
    fn admit(&mut self) -> u64 {
        let n = self.next_admission_seq;
        self.next_admission_seq += 1;
        n
    }

    /// Move an item to the front without renumbering it. Promotion is a position change: the admission
    /// sequence belongs to the admission, so the item keeps it and nothing behind it moves. Returns
    /// false when the id is not queued. This is the only promotion path - the test calls it too, so
    /// the property is exercised where production runs it rather than reproduced beside it.
    fn promote(&mut self, id: &str) -> bool {
        match self.items.iter().position(|i| i.id == id) {
            Some(at) => {
                let it = self.items.remove(at).expect("index from position()");
                self.items.push_front(QItem { forced: true, ..it });
                true
            }
            None => false,
        }
    }
}

/// The few meta fields the per-step hot path reads; cloning the whole `SessionMeta` (maps of intents,
/// feedback, todos...) on every step and every event costs more as the session grows.
struct MetaLite {
    /// The session this view belongs to - carried so a request can name its own session instead of
    /// the recorder guessing from message order (a compaction would change the guess).
    session_id: String,
    model: Option<String>,
    model_selection: Option<Value>,
    thought_level: Option<String>,
    cwd: String,
    mode: Mode,
    kind: SessionKind,
}
impl MetaLite {
    fn of(s: &Arc<Session>) -> Self {
        let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
        Self { session_id: m.session_id.clone(), model: m.model.clone(), model_selection: m.model_selection.clone(), thought_level: m.thought_level.clone(), cwd: m.cwd.clone(), mode: m.mode, kind: m.kind() }
    }
}
mod ops;
pub mod subruns;
mod instr;
pub mod subwatch;
pub mod actor;
mod mentions;
pub mod memwrite;
mod brk;
mod memextract;
mod retrystrong;
pub use retrystrong::TierLadder;
pub use memextract::MemExtractCfg;
pub mod mailbox;
mod importhist;
mod edit;
mod spill;
mod modelswitch;
pub mod hostside;
mod viewcache;
pub use edit::{check_model_selection_and_execution, map_attachments, EditArgs, ExecCfg, EDIT_QUEUE_FALLBACK_REASON};

/// Why a held tool-set change may be applied at once: the cached prefix is being rewritten anyway, so the
/// cache-saving hold would protect nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolsReset {
    /// A compaction summary landed in the history.
    Compaction,
    /// The user changed the session mode. 2P is the only mode that adds tools, so this is the change that
    /// used to sit behind the hold and made a mid-conversation switch look wired but do nothing.
    ModeChange,
}

impl ToolsReset {
    pub fn as_str(self) -> &'static str {
        match self {
            ToolsReset::Compaction => "compaction",
            ToolsReset::ModeChange => "mode",
        }
    }
}

pub struct Session {
    pub wire: Mutex<crate::wire::WireConv>,
    pub meta: Mutex<SessionMeta>,
    pub messages: Mutex<Vec<Message>>,
    pub events: Mutex<Vec<Event>>,
    next_seq: AtomicU64,
    queue: Mutex<Queue>,
    idle_cv: Condvar,
    /// held for a whole turn incl. its tail, so the next turn never overlaps the previous one's finish
    turn_lock: Mutex<()>,
    /// Set by delete_session: the turn thread removes the session directory when it exits, so a
    /// late tail write never lands after the purge.
    purge: AtomicBool,
    /// The turn about to start is a `session/continue`: it runs from the history as it stands, so it has no
    /// user row. `turn.started` says so, and the wire must not sit on a pending turn waiting for a user
    /// message that will never come. Set by continue_turn, read and cleared by run_turn.
    continue_next: AtomicBool,
    pub status: Mutex<Status>,
    pub phase: Mutex<TurnPhase>,
    cancel: Mutex<Cancel>,
    allow: Mutex<HashSet<String>>,
    /// Denied tool calls (name+input hash -> deny count), to cap approval-card loops: after a
    /// user deny the same call may be retried at most once before it is refused without asking.
    denied: Mutex<HashMap<u64, u32>>,
    /// Turn-scoped deny memory: (turn_id, classes). An identical call (Exact) or any call to the
    /// same host (Host, across WebFetch/Browser/Bash) the user denied this turn is refused without
    /// a new card. A second user deny in one turn aborts the turn (see abort_turn).
    turn_denies: Mutex<(String, Vec<DenyClass>)>,
    /// Set to the running turn's id when the second user deny lands; the tool loop ends the turn.
    abort_turn: Mutex<Option<String>>,
    pub pending_perms: Mutex<Vec<String>>,
    pub todos: crate::types::TodoHandle,
    /// background shell tasks seen in tool results (`ZCodeBackgroundTaskInfo` objects)
    pub bg: Mutex<Vec<Value>>,
    /// Lazily opened content-free performance log (recorder.jsonl in the session dir).
    pub recorder: Mutex<Option<Recorder<std::fs::File>>>,
    /// Trajectory capture bookkeeping for the turn being recorded (trajectory.jsonl in the session dir).
    pub traj: Mutex<crate::trajectory::State>,
    /// `session/debug` network entries (model request lifecycle), newest last, capped.
    pub debug_net: Mutex<std::collections::VecDeque<Value>>,
    /// Tool block frozen at the session's first model step: later tool changes (MCP connect, new skills)
    /// must not move the cached prefix; they are reachable through tool_search instead.
    pub tool_snapshot: Mutex<Option<Vec<ToolSpec>>>,
    /// Names in the live tool set that are not in the frozen block yet (held until the cache is cold).
    pub pending_tool_names: Mutex<HashSet<String>>,
    /// A compaction summary was appended: the history prefix is rewritten anyway, so a held tool-set change applies now.
    /// The reason is kept, not just the flag: a mode change also rewrites the prefix, and the emitted note must name the
    /// real cause instead of calling every reset a compaction.
    pub tools_reset: Mutex<Option<ToolsReset>>,
    pub hold: Mutex<crate::holdpolicy::HoldState>,
    /// invalid tool-call counts: tool name -> (total, this turn)
    pub arg_errors: Mutex<HashMap<String, (u64, u32)>>,
    /// Wall time (ms) of the last model request of this session; drives the cache-cold test.
    pub last_req_ms: AtomicU64,
    /// Project instructions frozen into this session's system prompt at its first model step.
    pub instr_block: Mutex<Option<String>>,
    /// Nested instruction files already injected (paths), and reminders waiting for the next step boundary.
    pub loaded_instr: Mutex<HashSet<String>>,
    pub pending_reminders: Mutex<Vec<String>>,
    /// Set when this session is a policy-tracked subagent run.
    pub sub_run: Mutex<Option<subruns::SubRun>>,
    /// Per-turn live probes: last seen project-instructions hash and skill-name set (None until the first turn).
    pub live_seen: Mutex<(Option<String>, Option<Vec<String>>)>,
    /// The agent listing went out (or the transcript already carried it): one announcement per session.
    pub agent_listing_done: AtomicBool,
    /// Circuit breaker state (None until the first feed; only used when `EngineConfig.breaker` is set).
    pub breaker: Mutex<Option<crate::breaker::Breaker>>,
    pub memx: Mutex<memextract::MemxState>,
    /// (turn id, selection) of the last retryStronger re-run, so a repeat climbs one more tier.
    pub tier_state: Mutex<Option<(String, Value)>>,
    /// Breaker level constrain or above: mutating tools are refused until `breaker/signoff`.
    pub constrained: AtomicBool,
    /// Taint rule (threat model P0-2): set once the current turn consumed untrusted external content.
    pub tainted: AtomicBool,
    /// persisted messages before `messages[0]` (see engine/spill.rs)
    pub(crate) spilled: std::sync::atomic::AtomicUsize,
    /// id of the session's first message (middleware cache key), kept after it spilled
    pub(crate) head_id: Mutex<Option<String>>,
    /// set when a store write failed: nothing may leave memory then
    pub(crate) no_spill: AtomicBool,
    /// Set once the first persist failure is reported (`session.persistError`); further failures stay quiet.
    pub(crate) persist_warned: AtomicBool,
    pub(crate) view: Mutex<viewcache::ViewCache>,
    pub(crate) view_gen: AtomicU64,
    /// per-execution model constraints of the running turn (editUserQuery modelExecution); memory only
    pub(crate) turn_exec: Mutex<Option<Arc<ExecCfg>>>,
    /// Set for unattended automation runs (budget caps, permission parking, forced taint rule).
    pub unattended: Mutex<Option<crate::automation::UnattendedRun>>,
    /// Outcome of the last finished turn (written before the session goes idle); read by `run_actor_turn`.
    pub(crate) last_turn: Mutex<Option<actor::LastTurn>>,
    /// True while the model-written title call is in flight (it runs off the turn thread, see
    /// `title_schedule`); the once-per-session guard and `wait_title` both look at it.
    pub(crate) title_gen: AtomicBool,
}

pub(crate) struct Inner {
    pub cfg: EngineConfig,
    pub sessions: Mutex<HashMap<String, Arc<Session>>>,
    /// Client-chosen ids that were not adoptable (e.g. a shell's draft pane id) mapped to the
    /// real session id created for them, so late commands carrying the draft id still resolve.
    pub aliases: Mutex<HashMap<String, String>>,
    notify: Mutex<Vec<NotifyFn>>,
    coalescer: Mutex<Option<Arc<crate::coalesce::StreamCoalescer>>>,
    host: Mutex<Option<HostRequestFn>>,
    pending: Mutex<HashMap<String, Sender<Result<Value, (i64, String)>>>>,
    running_children: std::sync::atomic::AtomicUsize,
    live_limits: Mutex<subwatch::SubagentLimits>,
    proposals: Mutex<HashMap<String, memwrite::Proposal>>,
    cancelled_children: Mutex<std::collections::HashSet<String>>,
    pub ext: Mutex<Vec<crate::rpc::ExtHandler>>,
    pub rewinder: Mutex<Option<Arc<dyn crate::traits::FileRewinder>>>,
    pub turn_observer: Mutex<Option<Arc<dyn crate::traits::TurnObserver>>>,
    pub budget_hook: Mutex<Option<BudgetHook>>,
    pub unattended_listener: Mutex<Option<crate::automation::UnattendedPermFn>>,
}

/// Window assumed for auto-compaction when `EngineConfig.context_window` is unset.
pub const DEFAULT_WINDOW: usize = 200_000;

/// Wire token for a step's stop reason (`session.updated.stopReason`, wire.rs). One vocabulary, so a
/// provider that cut the answer off or refused cannot be reported as a clean `stop`.
fn stop_reason_token(r: &StopReason) -> &'static str {
    match r {
        StopReason::EndTurn => "stop",
        StopReason::ToolUse => "toolUse",
        StopReason::MaxTokens => "maxTokens",
        StopReason::Refusal => "refusal",
        StopReason::Cancelled => "cancelled",
    }
}

/// Ids the engine can adopt as its own: the `ses_`/`sess_` engine shapes with a path-safe
/// tail. Same rule as `reev_agent_tools::mailbox::valid_session_id` (the mailbox turns a
/// session id into a directory name); duplicated so agent-core does not lean on the tools crate.
/// Session allow-list key for a tool. The edit family (Write/Edit/MultiEdit) shares one
/// grant: "Always allow in this session" on any of them covers file edits as a class, the
/// way the permission card reads. Bash and every other tool stay per-tool.
fn grant_key(name: &str) -> &str {
    match name {
        "Write" | "Edit" | "MultiEdit" => "fs:edit",
        other => other,
    }
}

/// Passive WebView observation: approved once per session (the "browser:read" grant), while
/// page-changing commands keep asking per target. "Always allow" on Browser covers everything.
fn browser_read_method(call: &ToolCall) -> bool {
    call.name == "Browser"
        && matches!(
            call.input.pointer("/command/method").and_then(Value::as_str),
            Some("getState" | "snapshot" | "screenshot" | "getConsoleLogs" | "waitFor")
        )
}

/// Page-changing commands are approved per origin ("browser:nav:<origin>" grant): one approved
/// navigation covers later navigations on the same origin for the session. back/forward/reload
/// carry no URL; they pass once any origin was approved this session (they steer a tab the user
/// already let the agent open).
fn browser_nav_grant(call: &ToolCall) -> Option<String> {
    if call.name != "Browser" {
        return None;
    }
    let method = call.input.pointer("/command/method").and_then(Value::as_str)?;
    if !matches!(method, "navigate" | "newTab") {
        return None;
    }
    let url = call.input.pointer("/command/url").and_then(Value::as_str)?;
    let scheme = url.split("://").next()?;
    let host = url.split("://").nth(1)?.split(['/', '?', '#']).next()?.to_lowercase();
    if host.is_empty() {
        return None;
    }
    Some(format!("browser:nav:{scheme}://{host}"))
}

fn browser_nav_allowed(call: &ToolCall, grants: &std::collections::HashSet<String>) -> bool {
    if call.name != "Browser" {
        return false;
    }
    match call.input.pointer("/command/method").and_then(Value::as_str) {
        Some("navigate" | "newTab") => browser_nav_grant(call).map_or(false, |g| grants.contains(&g)),
        Some("back" | "forward" | "reload") => grants.iter().any(|g| g.starts_with("browser:nav:")),
        _ => false,
    }
}

/// What a user deny blocks for the rest of the turn: the identical call, or every network call
/// to the same host (curl -> wget -> python -> node fallback chains raise one card each without
/// this; device 29d3c22).
#[derive(Clone, Debug, PartialEq)]
enum DenyClass {
    Exact(u64),
    Host(String),
    /// Every call of one tool this turn. Used for Browser: commands like newTab carry no URL, so
    /// a host class cannot cover the follow-up navigate to the same page (device 3a0d21b).
    Tool(String),
}

/// The host a network-ish call targets, when it can be parsed: WebFetch's url, a Browser
/// command's url, or the first http(s) URL in a Bash command line.
fn net_host(call: &ToolCall) -> Option<String> {
    match call.name.as_str() {
        "WebFetch" => call.input.get("url").and_then(Value::as_str).and_then(host_of_loose),
        "Browser" => call.input.pointer("/command/url").and_then(Value::as_str).and_then(host_of_loose),
        "Bash" => call.input.get("command").and_then(Value::as_str).and_then(|c| bash_hosts(c).into_iter().next()),
        _ => None,
    }
}

/// Every host a call reaches: all URLs for Bash, the single target host otherwise.
fn net_hosts_all(call: &ToolCall) -> Vec<String> {
    if call.name.as_str() == "Bash" {
        call.input.get("command").and_then(Value::as_str).map(bash_hosts).unwrap_or_default()
    } else {
        net_host(call).into_iter().collect()
    }
}

/// Every http(s) host mentioned in a Bash command line (for an all-hosts-approved check).
fn bash_hosts(cmd: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut rest = cmd;
    while let Some(i) = rest.find("://") {
        let scheme = &rest[..i];
        let scheme_start = scheme.rfind(|c: char| !c.is_ascii_alphabetic()).map(|j| j + 1).unwrap_or(0);
        if matches!(&scheme[scheme_start..], "http" | "https") {
            if let Some(h) = host_of_loose(&rest[scheme_start..]) {
                if !out.contains(&h) {
                    out.push(h);
                }
            }
        }
        rest = &rest[i + 3..];
    }
    out
}

/// Loose host extraction: scheme://[user@]host[:port][/...] -> lowercase host without port.
fn host_of_loose(url: &str) -> Option<String> {
    let rest = url.split("://").nth(1)?;
    let auth = rest.split(['/', '?', '#', ' ', '"', '\'', ')']).next()?;
    let auth = auth.rsplit('@').next().unwrap_or(auth);
    let h = auth.split(':').next().unwrap_or(auth).to_lowercase();
    if h.is_empty() { None } else { Some(h) }
}

fn adoptable_session_id(id: &str) -> bool {
    id.strip_prefix("sess_")
        .or_else(|| id.strip_prefix("ses_"))
        .map(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-')))
        .unwrap_or(false)
}

#[derive(Clone)]
pub struct Engine(pub(crate) Arc<Inner>);

impl Engine {
    /// The question registry this engine answers from, so a settings command can reach a running engine.
    pub fn auto_resolution(&self) -> Arc<crate::auto_resolution::AutoResolution> {
        self.0.cfg.auto_resolution.clone()
    }
}

enum Decision {
    /// Approved. Carries the permission answer's optional `content` map (the workflow
    /// confirmation's settings, zcode `onRespond` content): folded into the resolved input
    /// via the tools layer's `execute_with_adjustments` before the handler runs.
    Allow(Option<Value>),
    /// Approved by a PermissionRequest hook with a replacement input (executed form only).
    AllowModified(Value),
    Deny(String),
}

/// The durable form of an event: what `append_event` writes, which is not always what the session holds.
///
/// A tool result is the one event whose payload can be megabytes, and the same bytes are already stored
/// in full on the message row for that call, so the event log keeps the size and drops the text. Only the
/// persisted copy is rewritten: the copy in the session's ring and the live wire event keep every byte,
/// so streaming is unchanged. A reader that rebuilds from the event log gets the row instead.
fn persisted_event(ev: &Event) -> std::borrow::Cow<'_, Event> {
    if ev.kind != "tool.result" {
        return std::borrow::Cow::Borrowed(ev);
    }
    let Some(out) = ev.data["output"].as_str().filter(|o| !o.is_empty()) else { return std::borrow::Cow::Borrowed(ev) };
    let bytes = out.len();
    let mut data = ev.data.clone();
    if let Some(o) = data.as_object_mut() {
        o.remove("output");
        o.insert("outputBytes".into(), json!(bytes));
        // The structured result is the same kind of payload as the text: a tool may put a whole
        // provider response in it, and the live wire has no use for it once the session is on disk.
        // Dropped here, beside output, so the two rules cannot drift apart.
        if let Some(m) = o.remove("meta") {
            o.insert("metaBytes".into(), json!(m.to_string().len()));
        }
    }
    std::borrow::Cow::Owned(Event { seq: ev.seq, ts: ev.ts, kind: ev.kind.clone(), data })
}

/// Why a tool call was refused by the permission layer. The sentence the model reads and the code the
/// app matches on are both derived from this one value, so rewording the sentence cannot silently
/// orphan the code (an app that matched the sentence lost its note the moment the words changed).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DenyReason {
    /// The user answered "no".
    UserDenied,
    /// Nobody answered before the permission window closed.
    TimedOut,
    /// The request was cancelled (turn stopped, session closed) rather than answered.
    Cancelled,
}

impl DenyReason {
    /// What the model sees. Unchanged wording: the sentence is the model's, the code is the app's.
    pub(crate) fn sentence(self) -> &'static str {
        match self {
            DenyReason::UserDenied => "denied by user",
            DenyReason::TimedOut => "no answer",
            DenyReason::Cancelled => "permission request cancelled",
        }
    }

    /// What the app matches on. Additive values on the existing `error.code`; anything else keeps
    /// the generic `tool.failed` the bridge has always stamped.
    pub(crate) fn code(self) -> &'static str {
        match self {
            DenyReason::UserDenied => "permission.denied",
            DenyReason::TimedOut => "permission.timeout",
            DenyReason::Cancelled => "permission.cancelled",
        }
    }

}

impl Engine {
    pub fn new(mut cfg: EngineConfig) -> Self {
        let live_limits = cfg.subagent_limits.clone();
        if let Some(g) = &cfg.gen_ui {
            let b = crate::genui::prompt_block(g.output_root.as_deref());
            cfg.system_prompt = Some(match cfg.system_prompt.take() {
                Some(s) if !s.is_empty() => format!("{s}\n\n{b}"),
                _ => b,
            });
        }
        let e = Engine(Arc::new(Inner {
            cfg,
            sessions: Mutex::default(),
            aliases: Mutex::default(),
            notify: Mutex::default(),
            coalescer: Mutex::default(),
            host: Mutex::default(),
            pending: Mutex::default(),
            running_children: std::sync::atomic::AtomicUsize::new(0),
            live_limits: Mutex::new(live_limits),
            proposals: Mutex::default(),
            cancelled_children: Mutex::default(),
            ext: Mutex::default(),
            rewinder: Mutex::default(),
            turn_observer: Mutex::default(),
            budget_hook: Mutex::default(),
            unattended_listener: Mutex::default(),
        }));
        // Tell a client when a question's countdown moves. The grace ending, a snooze and the
        // workspace toggle all go through the registry's notify, so one hook here covers all three
        // without any of them knowing what an event is.
        {
            let me = e.clone();
            e.0.cfg.auto_resolution.set_emitter(Arc::new(
                move |sid: &str, rid: &str, st: &crate::auto_resolution::State| {
                    if let Ok(s) = me.get(sid) {
                        me.emit(&s, "userInput.autoResolution", json!({"requestId": rid, "autoResolution": st.to_json()}));
                    }
                },
            ));
        }
        e
    }

    pub fn set_notification_handler(&self, f: NotifyFn) {
        // the coalescer captured the previous notifier: flush it and let the next event rebuild it
        self.flush_coalescer();
        *self.0.notify.lock().unwrap_or_else(|e| e.into_inner()) = vec![f];
    }
    /// Append a listener instead of replacing the installed one.
    ///
    /// The engine used to hold a single notification slot, and setting it twice silently took the slot:
    /// a second caller (the CLI's one-shot path) that set a handler would leave the hub with no
    /// `session/event` and no `session/telemetry` for the rest of the process - the CLI works and the
    /// app goes quiet, with nothing on screen naming the cause. `set_notification_handler` keeps its
    /// replace semantics; a caller that only wants to observe adds.
    pub fn add_notification_handler(&self, f: NotifyFn) {
        // same coalescer handling as the setter, so the two differ only in replace-vs-append
        self.flush_coalescer();
        self.0.notify.lock().unwrap_or_else(|e| e.into_inner()).push(f);
    }
    fn flush_coalescer(&self) {
        if let Some(c) = self.0.coalescer.lock().unwrap_or_else(|e| e.into_inner()).take() {
            c.flush();
            c.dispose();
        }
    }
    pub fn set_request_handler(&self, f: HostRequestFn) {
        *self.0.host.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }

    /// Answer a host request the engine issued (e.g. `interaction/requestPermission`).
    pub fn respond(&self, id: &Value, result: Value) {
        if let Some(tx) = self.0.pending.lock().unwrap_or_else(|e| e.into_inner()).remove(&id_key(id)) {
            let _ = tx.send(Ok(result));
        }
    }
    pub fn respond_error(&self, id: &Value, code: i64, message: &str) {
        if let Some(tx) = self.0.pending.lock().unwrap_or_else(|e| e.into_inner()).remove(&id_key(id)) {
            let _ = tx.send(Err((code, message.to_string())));
        }
    }

    // ---------- session lifecycle ----------

    pub fn create_session(&self, cwd: &str, model: Option<String>, mode: Option<Mode>, thought: Option<String>, title: Option<String>) -> Result<Value, RpcError> {
        self.create_session_ex(cwd, model, None, None, mode, thought, title, None, None)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_session_ex(&self, cwd: &str, model: Option<String>, selection: Option<Value>, workspace: Option<Value>, mode: Option<Mode>, thought: Option<String>, title: Option<String>, session_id: Option<String>, parent: Option<String>) -> Result<Value, RpcError> {
        self.create_session_kind(cwd, model, selection, workspace, mode, thought, title, session_id, parent, false, None, None, false)
    }

    /// Create a dynamic-workflow actor session: a child of `parent` (the run's parent session) marked as an actor, so it
    /// alone sees `submit_result` / `escalate` and the tools layer lets them run. One per actor; drive it with `run_actor_turn`.
    #[allow(clippy::too_many_arguments)]
    pub fn create_actor_session(&self, cwd: &str, model: Option<String>, selection: Option<Value>, workspace: Option<Value>, mode: Option<Mode>, thought: Option<String>, title: Option<String>, parent: &str, system_suffix: Option<String>) -> Result<Value, RpcError> {
        self.create_session_kind(cwd, model, selection, workspace, mode, thought, title, None, Some(parent.to_string()), true, system_suffix, None, false)
    }

    /// `create_session_ex` plus a per-session system suffix (a workflow persona's `system`), appended to the engine's system
    /// prompt for this session only.
    #[allow(clippy::too_many_arguments)]
    pub fn create_session_with_suffix(&self, cwd: &str, model: Option<String>, selection: Option<Value>, workspace: Option<Value>, mode: Option<Mode>, thought: Option<String>, title: Option<String>, session_id: Option<String>, parent: Option<String>, system_suffix: Option<String>) -> Result<Value, RpcError> {
        self.create_session_kind(cwd, model, selection, workspace, mode, thought, title, session_id, parent, false, system_suffix, None, false)
    }

    /// `create_session_with_suffix` plus a session-level REPLACEMENT for the configured base system prompt. The
    /// project-instructions block still appends to it and the suffix still follows, so the order is
    /// override -> project instructions -> suffix -> reply-language rule. Fixed at creation: the cached prefix
    /// never moves.
    #[allow(clippy::too_many_arguments)]
    pub fn create_session_with_system(&self, cwd: &str, model: Option<String>, selection: Option<Value>, workspace: Option<Value>, mode: Option<Mode>, thought: Option<String>, title: Option<String>, session_id: Option<String>, parent: Option<String>, system_suffix: Option<String>, system_override: Option<String>) -> Result<Value, RpcError> {
        self.create_session_kind(cwd, model, selection, workspace, mode, thought, title, session_id, parent, false, system_suffix, system_override, false)
    }

    #[allow(clippy::too_many_arguments)]
    /// `quiet` suppresses the `SessionStart` hook: an import is history that came from elsewhere, not a session
    /// the user just opened, so a hook that greets a new session has nothing to greet (and a user hook that runs a
    /// command must not run because a file was imported).
    #[allow(clippy::too_many_arguments)]
    fn create_session_kind(&self, cwd: &str, model: Option<String>, selection: Option<Value>, workspace: Option<Value>, mode: Option<Mode>, thought: Option<String>, title: Option<String>, session_id: Option<String>, parent: Option<String>, actor: bool, system_suffix: Option<String>, system_override: Option<String>, quiet: bool) -> Result<Value, RpcError> {
        let now = now_ms();
        // Adopt a caller-chosen id only when it is shaped like an engine id (same rule the
        // session mailbox enforces for path safety). Anything else — a shell's draft pane id,
        // for example — gets a fresh id and an alias so late commands still resolve.
        let session_id = match session_id {
            Some(r) if adoptable_session_id(&r) => r,
            Some(r) => {
                let real = new_id("ses");
                eprintln!("REEV_V4_ACK engine: session id '{r}' not adoptable; created {real} with an alias");
                self.0.aliases.lock().unwrap_or_else(|e| e.into_inner()).insert(r, real.clone());
                real
            }
            None => new_id("ses"),
        };
        // What this session is, decided once at creation: a child of the Agent tool, a workflow actor, or a root.
        let kind = Some(if actor {
            SessionKind::WorkflowActor
        } else if parent.is_some() {
            SessionKind::Subagent
        } else {
            SessionKind::Main
        });
        let meta = SessionMeta {
            session_id,
            title: title.clone().unwrap_or_default(),
            cwd: cwd.to_string(),
            model: model.or_else(|| self.0.cfg.default_model.clone()),
            model_selection: self.complete_selection(selection),
            workspace,
            thought_level: thought,
            mode: mode.unwrap_or(Mode::Build),
            created_at: now,
            updated_at: now,
            message_count: 0,
            turn_count: 0,
            usage: Usage::default(),
            parent_session_id: parent,
            kind,
            workflow_actor: actor,
            system_suffix: system_suffix.filter(|x| !x.trim().is_empty()),
            system_override: system_override.filter(|x| !x.trim().is_empty()),
            title_is_auto: title.is_none(),
            pinned: false,
            archived: false,
            plan_enabled: false,
            todos: vec![],
            background_tasks: vec![],
            // matches the app default (queue): an unsynced session must not sit in guide, where a follow-up
            // queued as a turn ends has no row and (before turn_end_policy) was cleared
            followup_mode: "queue".to_string(),
            auto_drain_off: false,
            goal: None,
            feedback: Default::default(),
            highspeed_metrics: Default::default(),
            intents: Default::default(),
            pending_switch: None,
            switch_seq: 0,
            applied_switch_client_ids: vec![],
            discarded_contexts: vec![],
            next_seq: 0,
        };
        if self.0.sessions.lock().unwrap_or_else(|e| e.into_inner()).contains_key(&meta.session_id) || self.0.cfg.store.load(&meta.session_id).map_err(io_err)?.is_some() {
            return Err(RpcError::new(RpcError::BUSY, format!("session exists: {}", meta.session_id)));
        }
        self.0.cfg.store.save_meta(&meta).map_err(io_err)?;
        let s = Arc::new(Session::new(meta.clone(), vec![], vec![]));
        self.0.sessions.lock().unwrap_or_else(|e| e.into_inner()).insert(meta.session_id.clone(), s.clone());
        if !quiet && meta.parent_session_id.is_none() {
            self.hook(&s, &HookEvent::SessionStart { source: "startup".into() }, meta.mode);
        }
        Ok(json!({"sessionId": meta.session_id, "session": crate::rpc::info(&meta, Status::Idle)}))
    }

    pub(crate) fn get(&self, id: &str) -> Result<Arc<Session>, RpcError> {
        if let Some(s) = self.0.sessions.lock().unwrap_or_else(|e| e.into_inner()).get(id) {
            return Ok(s.clone());
        }
        // a client-chosen id that was not adoptable resolves to the real session (draft-id safety net)
        let alias = self.0.aliases.lock().unwrap_or_else(|e| e.into_inner()).get(id).cloned();
        if let Some(real) = alias {
            if let Some(s) = self.0.sessions.lock().unwrap_or_else(|e| e.into_inner()).get(&real) {
                return Ok(s.clone());
            }
            return self.load(&real);
        }
        self.load(id)
    }

    fn load(&self, id: &str) -> Result<Arc<Session>, RpcError> {
        let l = self.0.cfg.store.load(id).map_err(io_err)?.ok_or_else(|| RpcError::new(RpcError::NOT_FOUND, format!("session not found: {id}")))?;
        let s = Arc::new(Session::new(l.meta, l.messages, l.events));
        // an app kill can leave an orphan tool_use on disk; close it before anyone builds a request
        self.repair_orphan_results(&s, "interrupted: app error");
        self.spill_check(&s);
        let mut g = self.0.sessions.lock().unwrap_or_else(|e| e.into_inner());
        Ok(g.entry(id.to_string()).or_insert(s).clone())
    }

    pub fn resume_session(&self, id: &str) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        // Anchor a persisted pre-workspace cwd the same way session/create anchors a requested
        // one: the resumed session's tools, shell and model-visible cwd all follow meta.cwd, and
        // a files-dir root predating the workspace anchor otherwise keeps writes invisible to the
        // Files panel (device 29d3c22). Same canonical compare (Android symlink spellings).
        if let Some(ws) = self.0.cfg.default_cwd.clone() {
            let canon = |p: &str| std::fs::canonicalize(p).unwrap_or_else(|_| std::path::PathBuf::from(p));
            let old = s.meta.lock().unwrap_or_else(|e| e.into_inner()).cwd.clone();
            if (old.trim().is_empty() || canon(&ws).starts_with(canon(&old))) && canon(&ws) != canon(&old) {
                s.meta.lock().unwrap_or_else(|e| e.into_inner()).cwd = ws;
                self.persist_meta(&s);
            }
        }
        let mut st = s.status.lock().unwrap_or_else(|e| e.into_inner());
        if *st == Status::Closed {
            *st = Status::Idle;
        }
        drop(st);
        let (is_root, mode) = {
            let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            (m.parent_session_id.is_none(), m.mode)
        };
        if is_root {
            self.hook(&s, &HookEvent::SessionStart { source: "resume".into() }, mode);
        }
        Ok(self.snapshot(&s))
    }

    pub fn close_session(&self, id: &str) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        s.cancel.lock().unwrap_or_else(|e| e.into_inner()).store(true, Ordering::SeqCst);
        s.queue.lock().unwrap_or_else(|e| e.into_inner()).items.clear();
        self.kill_background(&s);
        self.0.cfg.tools.stop_session(id);
        let (is_root, mode) = {
            let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            (m.parent_session_id.is_none(), m.mode)
        };
        if is_root {
            self.hook(&s, &HookEvent::SessionEnd { reason: "other".into() }, mode);
        }
        *s.status.lock().unwrap_or_else(|e| e.into_inner()) = Status::Closed;
        self.emit_state(&s);
        // flush meta, drop from memory (a running turn keeps its Arc until it ends)
        self.persist_meta(&s);
        if let Some(c) = &self.0.cfg.compactor {
            c.reset();
        }
        let head = s.head_id.lock().unwrap_or_else(|e| e.into_inner()).clone().or_else(|| s.messages.lock().unwrap_or_else(|e| e.into_inner()).first().map(|m| m.id.clone()));
        if let Some(first) = head {
            for mw in &self.0.cfg.middleware {
                mw.forget_session(&first);
            }
        }
        self.0.sessions.lock().unwrap_or_else(|e| e.into_inner()).remove(id);
        self.0.cfg.tools.forget(id);
        Ok(json!({"sessionId": id, "status": "closed"}))
    }

    /// Delete a session for real: the full close teardown, then removal of the on-disk
    /// directory. A turn still unwinding keeps its Arc<Session> and its tail keeps writing,
    /// so the purge is deferred to the turn thread's exit (the purge flag) - a delete must
    /// never race the writers it is deleting out from under. session/close stays
    /// close-without-delete.
    pub fn delete_session(&self, id: &str) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        s.purge.store(true, Ordering::SeqCst);
        self.close_session(id)?;
        if let Some(_idle) = Self::idle_turn_lock(&s) {
            // no turn running, and a Closed session starts none: safe to purge now
            self.0
                .cfg
                .store
                .delete(id)
                .map_err(|e| RpcError::new(RpcError::INTERNAL, format!("session delete failed: {e}")))?;
        }
        Ok(json!({"sessionId": id, "status": "deleted"}))
    }

    pub(crate) fn snapshot(&self, s: &Arc<Session>) -> Value {
        let meta = s.meta.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let q = s.queue.lock().unwrap_or_else(|e| e.into_inner());
        let st = *s.status.lock().unwrap_or_else(|e| e.into_inner());
        json!({
            "sessionId": meta.session_id,
            "session": crate::rpc::info(&meta, st),
            "status": st,
            "phase": *s.phase.lock().unwrap_or_else(|e| e.into_inner()),
            "queue": q.items.iter().map(queue_item_json).collect::<Vec<_>>(),
            "pendingPermissions": *s.pending_perms.lock().unwrap_or_else(|e| e.into_inner()),
            "lastSeq": s.next_seq.load(Ordering::SeqCst).saturating_sub(1),
        })
    }

    /// Full protocol snapshot for a session (wire.rs shape, including the context meter).
    pub fn wire_snapshot(&self, id: &str) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        Ok(crate::wire::snapshot(self, &s))
    }

    pub fn fork_session(&self, id: &str, target: ForkTarget, expected_revision: Option<u64>) -> Result<Value, RpcError> {
        let src = self.get(id)?;
        // Original: ensureNoActiveTurn(record, "Cannot fork while a prompt is running").
        if *src.status.lock().unwrap_or_else(|e| e.into_inner()) != Status::Idle {
            return Err(RpcError::new(RpcError::BUSY, "Cannot fork while a prompt is running"));
        }
        // A turn that starts right after the status check must not run while we copy the history: hold the turn lock
        // (a new turn waits for it in run_turn, so the copy is one consistent point).
        let _tl = Self::idle_turn_lock(&src).ok_or_else(|| RpcError::new(RpcError::BUSY, "Cannot fork while a prompt is running"))?;
        if src.queue.lock().unwrap_or_else(|e| e.into_inner()).running {
            return Err(RpcError::new(RpcError::BUSY, "Cannot fork while a prompt is running"));
        }
        // Original: assertExpectedRevision → -32009 "Session state revision mismatch".
        if let Some(exp) = expected_revision {
            let actual = crate::wire::revision(&src);
            if exp != actual {
                let mut e = RpcError::new(RpcError::REVISION_CONFLICT, "Session state revision mismatch");
                e.data = Some(json!({"actualRevision": actual, "expectedRevision": exp}));
                return Err(e);
            }
        }
        let msgs = self.all_messages(&src);
        let (cut, target_message_id, target_checkpoint_id) = match target {
            ForkTarget::LatestCheckpoint => {
                // latestCheckpoint resolves to {} upstream: the fork lands on the last
                // checkpointed (assistant) message; with no assistant messages, full history.
                match msgs.iter().rposition(|m| m.role == Role::Assistant) {
                    Some(i) => (i + 1, Some(msgs[i].id.clone()), Some(format!("cp_{}", msgs[i].id))),
                    None => (msgs.len(), None, None),
                }
            }
            ForkTarget::Message(mid) => {
                let i = msgs.iter().position(|x| x.id == mid).ok_or_else(|| RpcError::invalid("target.messageId not found"))?;
                (i + 1, Some(mid), None)
            }
            ForkTarget::Checkpoint(cid) => {
                let mid = cid.strip_prefix("cp_").ok_or_else(|| RpcError::invalid("unknown checkpointId"))?;
                let i = msgs
                    .iter()
                    .position(|x| x.id == mid && x.role == Role::Assistant)
                    .ok_or_else(|| RpcError::invalid("target.checkpointId not found"))?;
                (i + 1, None, Some(cid))
            }
        };
        let mut meta = src.meta.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let now = now_ms();
        meta.session_id = new_id("ses");
        meta.parent_session_id = Some(id.to_string());
        // A fork is a root the user owns, not a child run. It keeps parent_session_id as lineage - the row shows
        // where it came from - but its kind is Main: inherited, a fork of a subagent would come back a Subagent
        // and lose the ability to spawn children of its own.
        meta.kind = Some(SessionKind::Main);
        meta.created_at = now;
        meta.updated_at = now;
        meta.message_count = cut;
        meta.usage = Usage::default();
        meta.turn_count = 0;
        // the fork has its own (empty) event log: the source's counter is not a floor for it
        meta.next_seq = 0;
        self.0.cfg.store.save_meta(&meta).map_err(io_err)?;
        for m in &msgs[..cut] {
            self.0.cfg.store.append_message(&meta.session_id, m).map_err(io_err)?;
        }
        let s = Arc::new(Session::new(meta.clone(), msgs[..cut].to_vec(), vec![]));
        self.0.sessions.lock().unwrap_or_else(|e| e.into_inner()).insert(meta.session_id.clone(), s.clone());
        // Response wording mirrors methods/workspace-fork.ts (no workspace restore in this lane).
        let response = match &target_message_id {
            Some(mid) => format!("Forked session {} from message {}: copied {} messages and restored 0 files to the fork point.", meta.session_id, mid, cut),
            None => format!("Forked session {}: copied {} messages to the fork point.", meta.session_id, cut),
        };
        let mut out = json!({
            "forkedSessionId": meta.session_id,
            "parentSessionId": id,
            "response": response,
            "snapshot": crate::wire::snapshot(self, &s),
        });
        if let Some(m) = target_message_id {
            out["targetMessageId"] = json!(m);
        }
        if let Some(c) = target_checkpoint_id {
            out["targetCheckpointId"] = json!(c);
        }
        Ok(out)
    }

    // ---------- config setters ----------

    pub fn set_config(&self, id: &str, model: Option<String>, thought: Option<String>, mode: Option<Mode>) -> Result<Value, RpcError> {
        self.set_config_ex(id, model, None, thought, mode)
    }

    pub fn set_config_ex(&self, id: &str, model: Option<String>, selection: Option<Value>, thought: Option<String>, mode: Option<Mode>) -> Result<Value, RpcError> {
        self.set_config_plan(id, model, selection, thought, mode, None)
    }

    pub fn set_config_plan(&self, id: &str, model: Option<String>, selection: Option<Value>, thought: Option<String>, mode: Option<Mode>, plan: Option<bool>) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        let mut changed_mode = false;
        {
            let mut m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            if model.is_some() {
                m.model = model;
            }
            let had_selection = selection.is_some();
            if selection.is_some() {
                m.model_selection = self.complete_selection(selection);
            }
            if thought.is_some() {
                m.thought_level = thought;
            } else if had_selection {
                // A selection that names its level sets the session's level too: the send path reads
                // `thought_level` first, so the two must not disagree.
                if let Some(l) = crate::engine::modelswitch::selection_level(&m.model_selection) {
                    m.thought_level = Some(l);
                }
            }
            if let Some(md) = mode {
                if md != m.mode {
                    // A mode change can change the tool block (2P is the one mode that adds tools), the
                    // user asked for it, and the 2P prompt section changes with it - so the prefix is
                    // being rewritten regardless. Apply the new block on the next request instead of
                    // holding it until the provider cache goes cold.
                    changed_mode = true;
                }
                m.mode = md;
            }
            if let Some(pe) = plan {
                m.plan_enabled = pe;
            }
            m.updated_at = now_ms();
        }
        self.persist_meta(&s);
        if changed_mode {
            *s.tools_reset.lock().unwrap_or_else(|e| e.into_inner()) = Some(ToolsReset::ModeChange);
        }
        let meta = s.meta.lock().unwrap_or_else(|e| e.into_inner()).clone();
        self.emit(&s, "config.changed", json!({"model": meta.model, "thoughtLevel": meta.thought_level, "mode": meta.mode}));
        self.emit_state(&s);
        Ok(json!({"session": crate::rpc::info(&meta, *s.status.lock().unwrap_or_else(|e| e.into_inner()))}))
    }

    /// Reference `completeNewModelSelection` (provider/src/model-selection-config.ts:58-73): a selection
    /// built when a client picks a model, or on a fresh session, carries the model's highest declared
    /// reasoning level (`values.at(-1)`). Construction only: execution never fills one, so a stored
    /// selection that still lacks a level fails validation at send time
    /// (packages/provider/src/registry.ts:129-150).
    /// A model whose level list is empty keeps the selection as it is.
    fn complete_selection(&self, selection: Option<Value>) -> Option<Value> {
        let mut sel = selection?;
        if !sel.is_object() {
            return Some(sel);
        }
        if sel.pointer("/options/reasoningLevel").and_then(Value::as_str).is_some_and(|l| !l.is_empty()) {
            return Some(sel);
        }
        let (Some(pid), Some(mid)) = (sel["providerId"].as_str(), sel["modelId"].as_str()) else {
            return Some(sel);
        };
        let level = self
            .0
            .cfg
            .catalog_now()
            .iter()
            .find(|c| {
                c.pointer("/ref/providerId").and_then(Value::as_str) == Some(pid)
                    && c.pointer("/ref/modelId").and_then(Value::as_str) == Some(mid)
            })
            .and_then(|c| c.pointer("/reasoning/levels").and_then(Value::as_array))
            .and_then(|l| l.iter().filter_map(|x| x["value"].as_str()).next_back().map(String::from));
        if let Some(l) = level {
            if !sel["options"].is_object() {
                sel["options"] = json!({});
            }
            sel["options"]["reasoningLevel"] = json!(l);
        }
        Some(sel)
    }

    // ---------- send / interrupt ----------

    /// Start a turn, or queue the input if one is running (steering: it is injected before the next
    /// model step of the running turn).
    pub fn send(&self, id: &str, text: &str) -> Result<Value, RpcError> {
        self.send_item(id, text, None, None)
    }

    /// Message a subagent from outside its own turn loop: the sidebar's message action. The text joins the
    /// child's queue the same way a user follow-up joins a root session's, so it is delivered at the child's
    /// next turn boundary (queue mode) or as a steer (guide mode).
    ///
    /// Only a live child takes one. A root session is not a subagent, and a child that has finished its turn
    /// sits idle with nothing waiting on it: queueing there would start an orphan turn whose result nobody
    /// reads, so it is refused instead of quietly spending tokens.
    pub fn steer(&self, id: &str, text: &str) -> Result<Value, RpcError> {
        if text.trim().is_empty() {
            return Err(RpcError::invalid("empty input"));
        }
        let s = self.get(id)?;
        let parent = s.meta.lock().unwrap_or_else(|e| e.into_inner()).parent_session_id.clone();
        let Some(parent) = parent else {
            return Err(RpcError::invalid("not a subagent session"));
        };
        let status = *s.status.lock().unwrap_or_else(|e| e.into_inner());
        let queued = s.queue.lock().unwrap_or_else(|e| e.into_inner()).items.len();
        if status == Status::Closed || (status == Status::Idle && queued == 0) {
            return Err(RpcError::new(RpcError::BUSY, "subagent is no longer running"));
        }
        let send = self.send_item(id, text, None, None)?;
        Ok(json!({"sessionId": id, "parentSessionId": parent, "status": "queued", "send": send}))
    }

    pub(crate) fn send_item(&self, id: &str, text: &str, intent: Option<Value>, exec: Option<Arc<ExecCfg>>) -> Result<Value, RpcError> {
        self.send_item_delivered(id, text, intent, exec, None, None)
    }

    /// `send_item` with the client's admitted `requestedDelivery` (`startNow | queue | guide`) carried onto the
    /// queue item, so the item can say what the client asked for instead of the engine guessing.
    pub(crate) fn send_item_delivered(&self, id: &str, text: &str, intent: Option<Value>, exec: Option<Arc<ExecCfg>>, delivery: Option<String>, command: Option<String>) -> Result<Value, RpcError> {
        let has_extra = intent.as_ref().map_or(false, |i| ["attachments", "conversationQuotes"].iter().any(|k| i[*k].as_array().map_or(false, |a| !a.is_empty())) || i["mentionText"].as_str().map_or(false, |m| !m.is_empty()));
        if text.trim().is_empty() && !has_extra {
            return Err(RpcError::invalid("empty input"));
        }
        let s = self.get(id)?;
        if *s.status.lock().unwrap_or_else(|e| e.into_inner()) == Status::Closed {
            return Err(RpcError::new(RpcError::BUSY, "session is closed"));
        }
        // the one place the widget state is appended; everything shown to the user strips it again
        let text = &self.with_gen_ui_state(&s, text);
        // Reference rule: a guide that carries attachments is never a guide - a steer cannot carry files, so it
        // is admitted as a plain queued follow-up instead of silently becoming a fast one.
        let has_att = intent.as_ref().map_or(false, |i| i["attachments"].as_array().map_or(false, |a| !a.is_empty()));
        // What the client asked for, captured before any demotion - `delivery` becomes what we admit.
        let requested = delivery.clone();
        let mut delivery = delivery;
        if delivery.as_deref() == Some("guide") && has_att {
            log::info!("REEV_GUIDE fallback reason=guide.attachments"); // logcat marker
            delivery = Some("queue".to_string());
        }
        let mut item = QItem { id: new_id("q"), text: text.to_string(), forced: false, intent, exec, delivery, requested, command, admission_seq: 0, continue_turn: false };
        let mut q = s.queue.lock().unwrap_or_else(|e| e.into_inner());
        // The sequence belongs to the admission, not to the position: taken under the queue lock that
        // will also do the push, so two admissions cannot share a number.
        item.admission_seq = q.admit();
        if q.running {
            // A turn already being stopped cannot take a steer: the guide falls back to the queue.
            if item.delivery.as_deref() == Some("guide")
                && s.cancel.lock().unwrap_or_else(|e| e.into_inner()).load(Ordering::SeqCst)
            {
                log::info!("REEV_GUIDE fallback reason=guide.turnInterrupted"); // logcat marker
                item.delivery = Some("queue".to_string());
            }
            // "auto" asked the engine to choose; with a turn already running the choice is the queue.
            if item.delivery.as_deref() == Some("auto") {
                item.delivery = Some("queue".to_string());
            }
            q.items.push_back(item.clone());
            let n = q.items.len();
            drop(q);
            self.emit_queue(&s);
            return Ok(json!({"queued": true, "queueLength": n, "queueItemId": item.id}));
        }
        q.running = true;
        // "auto" with no turn running: the choice is to start now, never the word itself.
        if item.delivery.as_deref() == Some("auto") {
            item.delivery = Some("startNow".to_string());
        }
        q.items.push_back(item);
        drop(q);
        let turn_id = self.spawn_turn(&s)?;
        Ok(json!({"turnId": turn_id, "queued": false}))
    }

    /// Start a turn thread for a session whose queue.running is already set.
    pub(crate) fn spawn_turn(&self, s: &Arc<Session>) -> Result<String, RpcError> {
        *s.cancel.lock().unwrap_or_else(|e| e.into_inner()) = Arc::new(AtomicBool::new(false));
        let turn_id = new_id("turn");
        let id = s.meta.lock().unwrap_or_else(|e| e.into_inner()).session_id.clone();
        let (eng, sess, tid) = (self.clone(), s.clone(), turn_id.clone());
        std::thread::Builder::new()
            .name(format!("agent-turn-{id}"))
            .spawn(move || {
                let obs = eng.0.turn_observer.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let (sid, cwd) = {
                    let m = sess.meta.lock().unwrap_or_else(|e| e.into_inner());
                    (m.session_id.clone(), m.cwd.clone())
                };
                // observer calls run outside every engine lock
                if let Some(o) = &obs {
                    o.turn_started(&sid, &tid, &cwd);
                }
                // a panic in run_turn must not leave the session "Running" with a stuck queue
                if let Err(panic) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| eng.run_turn(&sess, &tid))) {
                    let msg = panic.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| panic.downcast_ref::<String>().cloned()).unwrap_or_else(|| "turn panicked".into());
                    {
                        let mut q = sess.queue.lock().unwrap_or_else(|e| e.into_inner());
                        q.running = false;
                        q.items.clear();
                    }
                    *sess.status.lock().unwrap_or_else(|e| e.into_inner()) = Status::Idle;
                    // the panicked turn died mid-phase; reset it or the next turn's phase
                    // transition asserts (debug) / runs from a stale phase (release)
                    *sess.phase.lock().unwrap_or_else(|e| e.into_inner()) = TurnPhase::Idle;
                    // the dying turn may have written a tool_use whose result never landed
                    eng.repair_orphan_results(&sess, "interrupted: app error");
                    if let Some(o) = &obs {
                        o.turn_finished(&sid, &tid);
                    }
                    eng.emit(&sess, "turn.error", json!({"turnId": tid, "error": format!("internal error: {msg}"), "usage": Usage::default(), "steps": 0}));
                    sess.idle_cv.notify_all();
                }
                // a purged session's directory goes only after this turn's writers have stopped
                if sess.purge.load(Ordering::SeqCst) {
                    let _ = eng.0.cfg.store.delete(&sid);
                }
            })
            .map_err(|e| {
                s.queue.lock().unwrap_or_else(|e| e.into_inner()).running = false;
                RpcError::new(RpcError::INTERNAL, e.to_string())
            })?;
        Ok(turn_id)
    }

    pub fn stop(&self, id: &str, clear_queue: bool) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        if clear_queue {
            s.queue.lock().unwrap_or_else(|e| e.into_inner()).items.clear();
        }
        s.cancel.lock().unwrap_or_else(|e| e.into_inner()).store(true, Ordering::SeqCst);
        let running = s.queue.lock().unwrap_or_else(|e| e.into_inner()).running;
        self.kill_background(&s);
        self.0.cfg.tools.stop_session(id);
        Ok(json!({"stopped": running}))
    }

    /// Block until the session is idle (tests / headless callers).
    pub fn wait_idle(&self, id: &str, timeout: Duration) -> bool {
        let Ok(s) = self.get(id) else { return true };
        let end = std::time::Instant::now() + timeout;
        loop {
            {
                let mut q = s.queue.lock().unwrap_or_else(|e| e.into_inner());
                while q.running {
                    let now = std::time::Instant::now();
                    if now >= end {
                        return false;
                    }
                    q = s.idle_cv.wait_timeout(q, end - now).unwrap_or_else(|e| e.into_inner()).0;
                }
            }
            // the finishing turn still holds turn_lock until its tail (events, status) is done
            drop(s.turn_lock.lock().unwrap_or_else(|e| e.into_inner()));
            if !s.queue.lock().unwrap_or_else(|e| e.into_inner()).running {
                return true;
            }
        }
    }

    /// Wait for the off-thread model title to finish. `wait_idle` does not cover it on purpose: the
    /// title call runs after the turn is idle, so call this after `wait_idle` when the title matters.
    pub fn wait_title(&self, id: &str, timeout: Duration) -> bool {
        let Ok(s) = self.get(id) else { return true };
        let end = std::time::Instant::now() + timeout;
        loop {
            if !s.title_gen.load(Ordering::SeqCst) {
                return true;
            }
            if std::time::Instant::now() >= end {
                return false;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    // ---------- the agent loop ----------

    fn set_phase(&self, s: &Arc<Session>, next: TurnPhase) {
        let mut p = s.phase.lock().unwrap_or_else(|e| e.into_inner());
        debug_assert!(*p == next || p.can_transition_to(next), "bad phase {:?} -> {:?}", *p, next);
        *p = next;
        drop(p);
        self.emit_state(s);
    }

    fn run_turn(&self, s: &Arc<Session>, turn_id: &str) {
        let _turn_guard = s.turn_lock.lock().unwrap_or_else(|e| e.into_inner());
        let sid = s.meta.lock().unwrap_or_else(|e| e.into_inner()).session_id.clone();
        let cancel = s.cancel.lock().unwrap_or_else(|e| e.into_inner()).clone();
        *s.status.lock().unwrap_or_else(|e| e.into_inner()) = Status::Running;
        // A continue turn has no user row; it says so, so nothing downstream waits for one.
        let continuing = s.continue_next.swap(false, Ordering::SeqCst);
        self.emit(s, "turn.started", if continuing { json!({"turnId": turn_id, "continue": true}) } else { json!({"turnId": turn_id}) });
        self.live_probes(s, turn_id);
        self.set_phase(s, TurnPhase::ProcessingInput);
        let mut turn_usage = Usage::default();
        let mut steps = 0usize;
        let mut produced = false;
        let mut outcome = "completed";
        let mut err_msg: Option<String> = None;
        // One compaction-and-retry per turn: a provider that overflows again after the context was
        // compacted is not recoverable by trying a third time.
        let mut overflow_retried = false;
        // Stream recoveries spent this turn: the reference budget, STREAM_RECOVERY_MAX_RETRIES
        // (streaming-recovery.ts:14).
        let mut stream_recoveries: u32 = 0;
        let mut err_kind: Option<(String, bool)> = None;
        let mut first = true;
        s.tainted.store(false, Ordering::SeqCst); // taint is per user turn (threat model P0-2)
        for v in s.arg_errors.lock().unwrap_or_else(|e| e.into_inner()).values_mut() {
            v.1 = 0;
        }
        let mut stop_hook_used = false;
        // delta L: runaway-loop guard (per turn) and parallel-batch counters
        let mut loop_guard = crate::loopguard::LoopGuard::default();
        // Warnings the guard issued for calls that are allowed to run: the sentence rides the
        // result of the call it is about, keyed by call id.
        let mut loop_warnings: Vec<(String, String)> = Vec::new();
        let mut sched = BatchStats::default();
        // Reasoning effort is chosen once per user turn: changing it mid-turn invalidates the message cache.
        let mut turn_thought: Option<Option<String>> = None;
        // retrieved history block: asked once per user turn, kept identical across its steps
        let mut hist_block: Option<Option<String>> = None;

        'turn: loop {
            // steering: inject queued inputs before each model step
            let guide = s.meta.lock().unwrap_or_else(|e| e.into_inner()).followup_mode != "queue";
            let drained: Vec<QItem> = {
                let mut q = s.queue.lock().unwrap_or_else(|e| e.into_inner());
                if guide {
                    q.items.drain(..).collect()
                } else if steps == 0 {
                    q.items.pop_front().into_iter().collect()
                } else {
                    // A per-send guide steers even when the session's follow-up mode is "queue".
                    let n = drain_steerable_front(&mut q.items);
                    q.items.drain(..n).collect()
                }
            };
            if !drained.is_empty() {
                self.emit_queue(s);
            }
            for item in drained {
                if item.continue_turn {
                    // `session/continue`: the user asked for the rest of an answer that was cut off. The
                    // history already holds the partial reply, so this turn runs from the history exactly as
                    // it stands - no user row, no rewind, and nothing the user already saw is rewritten.
                    // Only Engine::continue_turn ever queues one of these, and it queues exactly one, so no
                    // second continue can start itself from here.
                    if steps == 0 {
                        *s.turn_exec.lock().unwrap_or_else(|e| e.into_inner()) = item.exec.clone();
                    }
                    continue;
                }
                let t = item.text.clone();
                let mode = s.meta.lock().unwrap_or_else(|e| e.into_inner()).mode;
                let h = self.hook(s, &HookEvent::UserPromptSubmit { prompt: t.clone() }, mode);
                if let Some(r) = h.block {
                    // a blocking prompt hook drops the input and tells the user
                    self.emit(s, "input.blocked", json!({"turnId": turn_id, "reason": r}));
                    continue;
                }
                if steps == 0 {
                    *s.turn_exec.lock().unwrap_or_else(|e| e.into_inner()) = item.exec.clone();
                }
                let mut um = Message::user(&t, Some(turn_id.to_string()));
                if let Some(mut intent) = item.intent.clone() {
                    if let Some(mt) = intent["mentionText"].as_str().filter(|m| !m.is_empty()) {
                        um.parts.push(Part::Text { text: mt.to_string() });
                    }
                    let refs = intent["attachments"].as_array().cloned().unwrap_or_default();
                    if !refs.is_empty() {
                        let rd = self.0.cfg.artifact_reader.clone();
                        let mapped = edit::map_attachments(&refs, rd.as_deref().map(|f| f as &dyn Fn(&str) -> Option<String>));
                        um.parts.extend(edit::attachment_parts(&mapped));
                        intent["mapped"] = json!(mapped);
                    }
                    s.meta.lock().unwrap_or_else(|e| e.into_inner()).intents.insert(um.id.clone(), intent);
                }
                self.append_message(s, um);
                self.brk(s, crate::breaker::Ev::UserPrompt);
                if !t.trim().is_empty() {
                    self.maybe_auto_title(s, crate::genui::strip_model_context(&t));
                }
                if let Some(c) = h.context {
                    let mut m = Message::user(&c, Some(turn_id.to_string()));
                    m.kind = Some("hookContext".into());
                    self.append_message(s, m);
                }
                if self.0.cfg.session_reference_reminder {
                    if let Some(body) = crate::session_refs::referenced_session_reminder(&t) {
                        let mut m = Message::user(&body, Some(turn_id.to_string()));
                        m.kind = Some("hookContext".into());
                        self.append_message(s, m);
                    }
                }
                self.mailbox_on_prompt(s, turn_id);
                if !first {
                    self.emit(s, "input.steered", json!({"turnId": turn_id}));
                }
                first = false;
            }
            if cancel.load(Ordering::SeqCst) {
                outcome = "interrupted";
                break;
            }
            if let Some(why) = self.brk_beat(s, turn_id) {
                outcome = "error";
                err_msg = Some(why);
                break;
            }
            if steps >= self.0.cfg.max_steps {
                outcome = "error";
                err_msg = Some(format!("step limit {} reached", self.0.cfg.max_steps));
                err_kind = Some(("step_limit".to_string(), true));
                break;
            }
            if let Some(why) = self.budget_exceeded(s, &turn_usage) {
                outcome = "error";
                err_msg = Some(why);
                break;
            }
            steps += 1;
            self.set_phase_loose(s, TurnPhase::AwaitingModelResponse);

            let now_step = now_ms();
            for mw in &self.0.cfg.middleware {
                mw.note_activity(now_step);
            }
            if let Some(c) = self.0.cfg.compactor.clone() {
                // Background compactor: poll before each step; apply only when due and ready.
                // The window is resolved live from the session's current model first (a mid-session
                // switch compacts against the new window, not the build-time one), then the
                // configured default, then DEFAULT_WINDOW. The badge shares the first two steps and
                // stops there on purpose: with no window it draws the count and no arc rather than a
                // share of a number nobody knows, which is why it does not take the fallback.
                let meta = MetaLite::of(s);
                // Compaction has to act on a number even when no window is known, so it keeps a
                // fallback - named here, never presented as the model's window.
                let win = self.live_context_window(s).map(|w| w as usize).unwrap_or(DEFAULT_WINDOW);
                let view = self.view_arc(s);
                let (m, sys, tl) = self.request_parts(s, &view);
                let est = m + sys + tl;
                c.note_activity(now_step);
                {
                    let tools = s.tool_snapshot.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default();
                    c.set_request_template(ModelRequest { session_id: Some(meta.session_id.clone()), model: meta.model.clone(), model_selection: meta.model_selection.clone(), thought_level: meta.thought_level.clone(), system: self.system_for(s), messages: Default::default(), tools });
                }
                if let Some(m) = c.poll(&view, est as u64, win as u64, now_step) {
                    self.emit(s, "compact.started", json!({"turnId": turn_id, "reason": "auto", "estimatedTokens": est}));
                    self.append_message(s, m);
                    let after = estimate_tokens(&model_view(&s.messages.lock().unwrap_or_else(|e| e.into_inner())));
                    self.emit(s, "compact.completed", json!({"compacted": true, "background": true, "estimatedTokensBefore": est, "estimatedTokensAfter": after}));
                    self.emit_context_estimate(s, after as u64);
                }
            } else {
                // Live window first, then the configured one, then the default: compact against the
                // model actually selected, or the whole history stays resident and is sent to the
                // model (measured 35 KB RSS/turn in the tool-heavy soak)
                let meta = MetaLite::of(s);
                // Compaction has to act on a number even when no window is known, so it keeps a
                // fallback - named here, never presented as the model's window.
                let win = self.live_context_window(s).map(|w| w as usize).unwrap_or(DEFAULT_WINDOW);
                let view = self.view_arc(s);
                let (m, sys, tl) = self.request_parts(s, &view);
                let est = m + sys + tl;
                // Reference policy: reserve output space, then the buffer; percent only scales below 100.
                let thr = crate::compact_prompt::auto_compact_threshold(win, None, Some(self.0.cfg.compact_threshold_pct));
                if est >= thr {
                    self.emit(s, "compact.started", json!({"turnId": turn_id, "reason": "auto", "estimatedTokens": est}));
                    match self.compact_inner(s, &cancel) {
                        Ok(v) => {
                            let after = v.get("estimatedTokensAfter").and_then(Value::as_u64).unwrap_or(0);
                            self.emit(s, "compact.completed", v);
                            self.emit_context_estimate(s, after);
                        }
                        Err(m) => self.emit(s, "compact.failed", json!({"message": m})),
                    }
                }
            }
            self.subagent_step(s, &turn_id, &cancel);
            if cancel.load(Ordering::SeqCst) {
                outcome = "interrupted"; // a stop/handoff directive ends the run before another model request
                break;
            }
            self.announce_agent_listing(s, &turn_id);
            self.flush_reminders(s, &turn_id);
            self.micro_step(s, &turn_id);
            // response boundary: a queued model switch takes effect before the next request is built
            self.apply_pending_switch(s, "step");
            let meta = MetaLite::of(s);
            let thought = turn_thought.get_or_insert_with(|| meta.thought_level.clone()).clone();
            // window nearly full (same 90% line as the forced microcompact): correctness beats cache cost.
            // Measured against the live model's window, not the build-time default.
            let ctx_chars = estimate_tokens(&self.view_arc(s));
            let live_win = self.0.cfg.model.context_window(meta.model.as_deref(), meta.model_selection.as_ref())
                .map(|w| w as usize)
                .or(self.0.cfg.context_window)
                .unwrap_or(DEFAULT_WINDOW);
            let forced = ctx_chars * 100 >= live_win * 90;
            let tools = self.effective_tools(s, forced, ctx_chars / 3);
            let exec = s.turn_exec.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let mut view = self.view_arc(s);
            if let Some(h) = self.0.cfg.history_context.clone() {
                // Compaction has to act on a number even when no window is known, so it keeps a
                // fallback - named here, never presented as the model's window.
                let win = self.live_context_window(s).map(|w| w as usize).unwrap_or(DEFAULT_WINDOW);
                if hist_block.is_none() {
                    let outgrew = self.spilled(s) > 0 || estimate_tokens(&view) >= win || s.messages.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|m| m.kind.as_deref() == Some("compactSummary"));
                    let query = view.iter().rev().find(|m| m.role == Role::User && m.kind.is_none()).map(|m| m.text()).unwrap_or_default();
                    hist_block = Some(if outgrew && h.wants(&sid, &query) {
                        let q = crate::histctx::HistoryContextQuery { session_id: sid.clone(), query, max_bytes: win * 4 * h.budget_pct / 100, recent: h.recent };
                        h.provider.history_context(&q).filter(|b| !b.trim().is_empty()).map(|b| {
                            let mut b = b;
                            if b.len() > q.max_bytes {
                                let mut cut = q.max_bytes;
                                while !b.is_char_boundary(cut) {
                                    cut -= 1;
                                }
                                b.truncate(cut);
                            }
                            b
                        })
                    } else {
                        None
                    });
                    if let Some(Some(b)) = &hist_block {
                        self.emit(s, "history.context", json!({"turnId": turn_id, "bytes": b.len(), "banner": crate::banner::history_context(turn_id, b.len() as u64)}));
                    }
                }
                if let Some(Some(b)) = &hist_block {
                    let mut m = Message::user(&format!("[Earlier history, retrieved]\n{b}"), Some(turn_id.to_string()));
                    m.kind = Some("historyContext".into());
                    let mut v = (*view).clone();
                    v.push(m);
                    view = Arc::new(v);
                }
            }
            let req = ModelRequest { session_id: Some(meta.session_id.clone()),
                model: meta.model.clone(),
                model_selection: exec.as_ref().and_then(|x| x.effective(&meta.model_selection)).or_else(|| meta.model_selection.clone()),
                thought_level: thought,
                system: self.system_for(s),
                messages: view,
                tools,
            };
            let step_msg_id = new_id("msg");
            // The workspace the call is made in, for the facts the host resolves against it (the
            // subagent profile's colour is one): read once here, not under the meta lock while the
            // provider streams.
            let turn_cwd = meta.cwd.clone();
            let (mut text_buf, mut reason_buf, mut calls) = (String::new(), String::new(), Vec::<ToolCall>::new());
            // The provider's own signature for the reasoning block (Anthropic thinking). Stored with the part and
            // replayed verbatim: a signature we regenerate is not the one the provider gave us.
            let mut reason_sig: Option<String> = None;
            let mut streaming = false;
            let rec_t0 = now_ms();
            let mut first_chunk_ms = 0u64; // time of the first streamed event: ttfb for the recorder
            let mut step_usage = Usage::default();
            let n_events = std::cell::Cell::new(0u32);
            // Built before the stream so the closure that projects events can report on the same request:
            // a stall is a fact about this request, and a fact needs its requestId while the call is running.
            let rid = new_id("req");
            let (prov, mid) = match &req.model_selection {
                Some(sel) => (sel["providerId"].as_str().unwrap_or("").to_string(), sel["modelId"].as_str().unwrap_or("").to_string()),
                None => (String::new(), meta.model.clone().unwrap_or_default()),
            };
            // The attempt in force and the client's own budget, kept as they are reported rather than
            // assumed: the retry announcement is the only place that knows either number, and a fact that
            // hardcodes attempt 1 is a field that exists and lies.
            let attempt_no = std::cell::Cell::new(1u32);
            let max_attempts_no = std::cell::Cell::new(1u32);
            let fact = |status: &str, extra: Value| {
                let mut f = json!({"kind": "model.request.status", "requestId": rid, "status": status, "providerId": prov, "modelId": mid, "transport": "http", "attempt": attempt_no.get(), "maxAttempts": max_attempts_no.get(), "turnId": turn_id});
                for (k, v) in extra.as_object().cloned().unwrap_or_default() {
                    f[k] = v;
                }
                f
            };
            let res = {
                let mut emit = |ev: ModelEvent| {
                    n_events.set(n_events.get() + 1);
                    // A retry notice is not the first chunk: the wait that follows produces no tokens, so
                    // counting it here would report ttft for a request that has not answered yet.
                    if first_chunk_ms == 0 && !matches!(ev, ModelEvent::Usage(_) | ModelEvent::RetryScheduled { .. } | ModelEvent::Stalled { .. }) {
                        first_chunk_ms = now_ms();
                    }
                    if !streaming {
                        streaming = true;
                        self.set_phase_loose(s, TurnPhase::Streaming);
                    }
                    match ev {
                        ModelEvent::Text(t) => {
                            self.emit(s, "text.delta", json!({"turnId": turn_id, "text": t, "messageId": step_msg_id}));
                            text_buf.push_str(&t);
                        }
                        ModelEvent::ReasoningSignature(sig) => {
                            // display never sees it: it is provenance for the wire, not conversation
                            reason_sig = Some(sig);
                        }
                        ModelEvent::Reasoning(t) => {
                            self.emit(s, "reasoning.delta", json!({"turnId": turn_id, "text": t, "messageId": step_msg_id}));
                            reason_buf.push_str(&t);
                        }
                        ModelEvent::ToolInput { id, name, fragment } => {
                            // preview only (clients accumulate `fragment`); the final `tool.call` carries the parsed input
                            self.emit(s, "tool.input.delta", json!({"turnId": turn_id, "messageId": step_msg_id, "id": id, "name": name, "fragment": fragment}));
                        }
                        ModelEvent::ToolCall(mut c) => {
                            self.stamp_subagent_color(&turn_cwd, &mut c);
                            self.emit(s, "tool.call", json!({"turnId": turn_id, "messageId": step_msg_id, "id": c.id, "name": c.name, "input": c.input}));
                            calls.push(c);
                        }
                        ModelEvent::RetryScheduled { delay_ms, next_attempt, reason, status_code, retry_after_ms, max_attempts } => {
                            // The provider refused and the client is about to wait. Without this the turn
                            // says nothing at all until the retry lands, for as long as the hint allows.
                            // `attempt` is the attempt that just failed, which is what the retry line names;
                            // it rides beside nextAttempt because the two are one number apart and deriving
                            // either from the other is how a line ends up saying "attempt 2 of 11" forever.
                            let failed_attempt = next_attempt.saturating_sub(1).max(1);
                            attempt_no.set(next_attempt);
                            max_attempts_no.set(max_attempts);
                            self.emit(s, "model.retry", json!({"turnId": turn_id, "attempt": failed_attempt, "delayMs": delay_ms, "nextAttempt": next_attempt, "reason": reason, "statusCode": status_code, "retryAfterMs": retry_after_ms, "maxAttempts": max_attempts}));
                        }
                        ModelEvent::Stalled { idle_ms, timeout_ms } => {
                            // Reporting only: the read that produced this is already failing, and the error
                            // path below is untouched. Both numbers come from the request that stalled - the
                            // idle measured on the client's clock and the timeout the transport stated for it -
                            // so nothing here is a configured default wearing the name of an effective value.
                            self.telemetry(&sid, fact("model_stream_stalled", json!({"idleMs": idle_ms, "timeoutMs": timeout_ms})));
                        }
                        ModelEvent::Usage(u) => {
                            turn_usage.add(&u);
                            step_usage.add(&u);
                            self.brk_usage(s, &turn_usage);
                            // Publish the fill of the context window (o125): provider truth for used
                            // (what the provider billed as this request's prompt), the live window of
                            // the current model (so a mid-session switch reports the new window, not the
                            // build-time one), and the running session cumulative. Values copied out of
                            // the meta lock before emit; no lock is held across the client call or emit.
                            let used = u.input_tokens + u.cache_read_tokens + u.cache_creation;
                            let win = self.live_context_window(s);
                            let cum = {
                                let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
                                let mut c = m.usage.clone();
                                c.add(&turn_usage);
                                c
                            };
                            // Session-aggregate cache hit rate (nullable: no billable input yet
                            // means no rate, not a zero) and the context-menu breakdown. Both
                            // computed before the emit; no lock is held across it.
                            let cache_denom = cum.input_tokens + cum.cache_read_tokens;
                            let hit_rate = if cache_denom > 0 {
                                json!(cum.cache_read_tokens as f64 / cache_denom as f64)
                            } else {
                                Value::Null
                            };
                            let breakdown = self.usage_breakdown(s);
                            self.emit(s, "usage", json!({"turnId": turn_id, "messageId": step_msg_id, "usage": u,
                                "breakdown": breakdown, "cache": {"hitRate": hit_rate},
                                "contextWindow": {"usedTokens": used, "maxTokens": win.unwrap_or(0), "autoCompactThresholdTokens": null, "source": "provider"},
                                "cumulative": {"inputTokens": cum.input_tokens, "outputTokens": cum.output_tokens, "cacheReadTokens": cum.cache_read_tokens, "cacheWriteTokens": cum.cache_creation}}));
                        }
                    }
                };
                let t0 = now_ms();
            self.telemetry(&sid, fact("model_request_started", json!({})));
                let mut r = self.0.cfg.model.stream(&req, &cancel, &mut emit);
                // execution selection failed before anything streamed: same turn continues on the original model
                if let (Err(e), Some(x)) = (&r, &exec) {
                    if n_events.get() == 0 && !cancel.load(Ordering::SeqCst) {
                        if let Some((reason, target)) = x.fallback_for(e, &meta.model_selection) {
                            x.fell_back.store(true, Ordering::SeqCst);
                            self.emit(s, "model.selection.fallback", json!({"turnId": turn_id, "reason": reason, "from": {"providerId": prov, "modelId": mid}, "to": target}));
                            let mut req2 = req.clone();
                            req2.model_selection = Some(target);
                            r = self.0.cfg.model.stream(&req2, &cancel, &mut emit);
                        }
                    }
                }
                match &r {
                    Ok(_) => self.telemetry(&sid, fact("model_request_completed", json!({"durationMs": now_ms() - t0}))),
                    Err(e) => self.telemetry(&sid, fact("model_request_failed", json!({"durationMs": now_ms() - t0, "reason": e.message, "retryable": e.retryable}))),
                }
                r
            };
            let step_t = self.0.cfg.model.last_call_timings();
            self.with_recorder(s, |rec| {
                let tv = serde_json::to_value(&req.tools).unwrap_or(Value::Null);
                let th = rec.hash_args(&reev_context::canonical(&tv));
                let sh = rec.hash_args(req.system.as_deref().unwrap_or(""));
                rec.request(&RequestRec { connect_ms: step_t.map(|t| t.0).unwrap_or(0), ttfb_ms: match step_t { Some((_, t)) if t > 0 => t, _ => if first_chunk_ms > 0 { first_chunk_ms.saturating_sub(rec_t0) } else { 0 } },
                    start_ms: rec_t0,
                    end_ms: now_ms(),
                    model: req.model_selection.as_ref().and_then(|sel| sel["modelId"].as_str()).map(str::to_string).or_else(|| req.model.clone()).unwrap_or_default(),
                    // The level that actually went out: the session's own level, else the one the
                    // selection carried. Recording req.thought_level alone wrote "" for every session
                    // whose level came from the selection, so effort diagnostics read empty while a
                    // level was being sent.
                    effort: req.thought_level.clone().or_else(|| req.model_selection.as_ref().and_then(|s| s.pointer("/options/reasoningLevel")).and_then(Value::as_str).map(String::from)).unwrap_or_default(),
                    input_tokens: step_usage.input_tokens,
                    cache_read_tokens: step_usage.cache_read_tokens,
                    cache_creation_tokens: step_usage.cache_creation,
                    output_tokens: step_usage.output_tokens,
                    message_count: req.messages.len() as u32,
                    tool_count: req.tools.len() as u32,
                    tools_hash: th,
                    system_hash: sh,
                    side_request: false,
                });
            });

            // The trajectory sheet's data: what this call sent, what came back and the usage the
            // provider reported. Bounded by `cfg.trajectory_caps`, and never allowed to fail the turn.
            {
                let mut resp: Vec<Part> = Vec::new();
                if !reason_buf.is_empty() {
                    resp.push(Part::Reasoning { text: reason_buf.clone(), signature: reason_sig.clone() });
                }
                if !text_buf.is_empty() {
                    resp.push(Part::Text { text: text_buf.clone() });
                }
                for c in &calls {
                    resp.push(Part::ToolCall { id: c.id.clone(), name: c.name.clone(), input: c.input.clone() });
                }
                self.capture_trajectory(s, &meta.session_id, &rid, &turn_id, crate::trajectory::source_of(meta.kind), &req, &resp, &step_usage, rec_t0, res.as_ref().ok());
            }

            // Did this step show the user anything, or run anything? A step with no text and no tool call
            // is the loop's own signal that there is nothing to wait for - the goal continuation reads it
            // at the end of the turn instead of re-queueing and waiting for a timer to notice.
            produced |= !text_buf.is_empty() || !calls.is_empty();
            // A stream that failed after it had already shown the user text used to end the turn with the
            // partial on screen: the app drew "half an ans", the recovered answer followed it, and nothing
            // said which was real. The reference recovers in place (streaming-recovery.ts:154-198): discard
            // the partial, anchor at the last committed tool result, re-issue the step. Budget is its 10
            // (:14, :48), and a rate-limited or quota-walled attempt ends recovery at once - the same check
            // the client makes for its own loop (client.rs:382).
            if let Err(e) = &res {
                const STREAM_RECOVERY_MAX: u32 = 10;
                fn recovery_refused(kind: &str) -> bool {
                    matches!(kind, "rate_limited" | "quota" | "quota_exceeded" | "circuit_open")
                }
                let text_chars = text_buf.chars().count();
                let reason_chars = reason_buf.chars().count();
                if text_chars + reason_chars > 0 && stream_recoveries < STREAM_RECOVERY_MAX && !recovery_refused(&e.kind) {
                    stream_recoveries += 1;
                    self.emit(s, "message.discarded", json!({"turnId": turn_id, "messageId": step_msg_id,
                        "discardedChars": text_chars, "discardedReasoningChars": reason_chars,
                        "reason": e.kind, "attempt": stream_recoveries, "max": STREAM_RECOVERY_MAX}));
                    self.emit(s, "model.retry", json!({"turnId": turn_id, "messageId": step_msg_id,
                        "reason": e.kind, "attempt": stream_recoveries, "max": STREAM_RECOVERY_MAX}));
                    continue;
                }
            }

            // persist assistant message (even partial)
            let mut parts = vec![];
            if !reason_buf.is_empty() {
                parts.push(Part::Reasoning { text: reason_buf, signature: reason_sig });
            }
            if !text_buf.is_empty() {
                parts.push(Part::Text { text: text_buf });
            }
            for c in &calls {
                parts.push(Part::ToolCall { id: c.id.clone(), name: c.name.clone(), input: c.input.clone() });
            }
            if !parts.is_empty() {
                let m = Message { id: step_msg_id.clone(), role: Role::Assistant, parts, ts: now_ms(), turn_id: Some(turn_id.to_string()), kind: None, keep_from: None };
                let mid = m.id.clone();
                self.append_message(s, m);
                let mut done = json!({"turnId": turn_id, "messageId": mid, "toolCallCount": calls.len()});
                // How this step really ended: wire.rs reports it as `session.updated.stopReason`, and it
                // was a hardcoded "stop" there before, whatever the provider had said.
                if let Ok(st) = &res {
                    done["stopReason"] = json!(stop_reason_token(st));
                }
                // The live window of the model this step ran on, through the one resolver every other
                // surface uses, so the step payload and the usage event cannot disagree about it. Omitted
                // when nobody knows the window: the client's meter then draws a count and no arc, which is
                // what the badge does in the same state.
                if let Some(w) = self.live_context_window(s) {
                    done["contextWindow"] = json!(w);
                }
                self.emit(s, "message.completed", done);
            }

            let stop = match res {
                Ok(st) => st,
                Err(e) => {
                    // A typed context overflow is a recoverable condition, not the end of the turn: the
                    // provider is saying the request is bigger than the window it accepts. Compact once
                    // and retry the step. Without this the error ended the turn with no answer and no
                    // reason the user could act on - the transcript kept only his own message.
                    if e.kind == "context_overflow" && !overflow_retried {
                        overflow_retried = true;
                        self.emit(s, "compact.started", json!({"turnId": turn_id, "reason": "context_overflow"}));
                        let recovered = match self.compact_inner(s, &cancel) {
                            Ok(v) => {
                                let after = v.get("estimatedTokensAfter").and_then(Value::as_u64).unwrap_or(0);
                                self.emit(s, "compact.completed", v);
                                self.emit_context_estimate(s, after);
                                true
                            }
                            Err(m) => {
                                // A compaction that could not summarise may still have trimmed the view;
                                // the retry is the only way to know, and a second overflow ends the turn.
                                self.emit(s, "compact.failed", json!({"message": m}));
                                false
                            }
                        };
                        self.emit(s, "turn.notice", json!({"turnId": turn_id, "notice": if recovered { "context overflow: compacted, retrying" } else { "context overflow: compaction failed, retrying once" }}));
                        continue;
                    }
                    outcome = "error";
                    err_msg = Some(if overflow_retried { format!("{e} (compacted and retried once)") } else { e.to_string() });
                    err_kind = Some((e.kind.clone(), e.is_permanent()));
                    self.brk(s, crate::breaker::Ev::ApiError);
                    self.emit(s, "model.error", json!({"turnId": turn_id, "kind": e.kind, "message": e.message, "retryable": e.retryable, "permanent": e.is_permanent()}));
                    // keep history valid: unanswered calls get error results
                    self.fill_missing_results(s, &calls, "model error before tool execution", turn_id);
                    break;
                }
            };

            if cancel.load(Ordering::SeqCst) || stop == StopReason::Cancelled {
                self.fill_missing_results(s, &calls, "interrupted by user", turn_id);
                outcome = "interrupted";
                break;
            }

            if calls.is_empty() {
                self.set_phase_loose(s, TurnPhase::AggregatingResults);
                if self.mailbox_on_stop(s, turn_id) {
                    continue;
                }
                if !stop_hook_used {
                    let mode = s.meta.lock().unwrap_or_else(|e| e.into_inner()).mode;
                    if let Some(r) = self.hook(s, &HookEvent::Stop, mode).block {
                        stop_hook_used = true;
                        let mut m = Message::user(&r, Some(turn_id.to_string()));
                        m.kind = Some("hookContext".into());
                        self.append_message(s, m);
                        continue;
                    }
                }
                // end of turn unless more steering input arrived meanwhile
                let q = s.queue.lock().unwrap_or_else(|e| e.into_inner());
                if q.items.is_empty() || !guide_now(s) {
                    drop(q);
                    self.turn_notice(s, &turn_id, stop);
                    break 'turn;
                }
                continue;
            }

            // tools: permissions are decided in call order; consecutive allowed, parallel-safe calls
            // run concurrently, results are always recorded in call order.
            self.set_phase_loose(s, TurnPhase::SchedulingTools);
            let mut ctx = ToolContext { subagents: Some(self.subagent_broker(s, &cancel)), input: self.input_broker(s, &cancel, turn_id), turn_id: turn_id.to_string(), session_id: sid.clone(), cwd: meta.cwd.clone(), mode: meta.mode, todos: s.todos.clone(), session_kind: meta.kind };
            let mut batch: Vec<&ToolCall> = vec![];
            for (i, call) in calls.iter().enumerate() {
                if cancel.load(Ordering::SeqCst) {
                    self.flush_batch(s, &mut batch, &ctx, &cancel, turn_id, &mut sched, &mut loop_guard, &mut loop_warnings);
                    self.fill_missing_results(s, &calls[i..], "interrupted by user", turn_id);
                    outcome = "interrupted";
                    break 'turn;
                }
                if s.pending_tool_names.lock().unwrap_or_else(|e| e.into_inner()).contains(&call.name) {
                    self.flush_batch(s, &mut batch, &ctx, &cancel, turn_id, &mut sched, &mut loop_guard, &mut loop_warnings);
                    {
                        let ctx_tok = estimate_tokens(&self.view_arc(s)) / 3;
                        let mut h = s.hold.lock().unwrap_or_else(|e| e.into_inner());
                        *h.wants.entry(call.name.clone()).or_insert(0) += 1;
                        h.stats.wasted_requests += 1;
                        h.stats.wasted_ctx_tokens += ctx_tok as u64;
                    }
                    self.record_tool(s, call, ToolOutput { content: "tool not available yet".into(), is_error: true }, turn_id, now_ms());
                    continue;
                }
                if call.name == crate::trim::GET_TOOL && self.0.cfg.tool_output_trim_tokens.is_some() {
                    self.flush_batch(s, &mut batch, &ctx, &cancel, turn_id, &mut sched, &mut loop_guard, &mut loop_warnings);
                    let out = self.tool_output_get(s, &call.input);
                    self.record_tool(s, call, out, turn_id, now_ms());
                    continue;
                }
                // truncated / unparsable arguments (providers set `_arguments_error`): never execute, tell the model
                if let Some(msg) = call.input.get("_arguments_error").and_then(Value::as_str) {
                    self.flush_batch(s, &mut batch, &ctx, &cancel, turn_id, &mut sched, &mut loop_guard, &mut loop_warnings);
                    self.record_tool(s, call, ToolOutput { content: msg.to_string(), is_error: true }, turn_id, now_ms());
                    continue;
                }
                // schema check: a malformed call is refused with a corrective error and never reaches permission/execution
                if self.0.cfg.validate_tool_args {
                    let schema = {
                        let snap = s.tool_snapshot.lock().unwrap_or_else(|e| e.into_inner());
                        snap.as_ref().and_then(|v| v.iter().find(|t| t.name == call.name).map(|t| t.input_schema.clone()))
                    };
                    if let Some(schema) = schema {
                        let problems = crate::argcheck::check(&schema, &call.input);
                        if !problems.is_empty() {
                            self.flush_batch(s, &mut batch, &ctx, &cancel, turn_id, &mut sched, &mut loop_guard, &mut loop_warnings);
                            let attempt = {
                                let mut m = s.arg_errors.lock().unwrap_or_else(|e| e.into_inner());
                                let e = m.entry(call.name.clone()).or_insert((0, 0));
                                e.0 += 1;
                                e.1 += 1;
                                e.1
                            };
                            self.emit(s, "tool.argsInvalid", json!({"turnId": turn_id, "id": call.id, "name": call.name, "attempt": attempt, "problems": problems}));
                            let msg = crate::argcheck::corrective(&call.name, &schema, &problems, attempt, &call.input);
                            self.record_tool(s, call, ToolOutput { content: msg, is_error: true }, turn_id, now_ms());
                            continue;
                        }
                    }
                }
                // runaway-loop early stop (delta L): the guard compares outcomes, so what it acts on
                // is the call AFTER the identical results it saw. A refused call does not run; a
                // warned call (a poller under the first threshold) runs with the sentence attached.
                if let Some(trip) = loop_guard.check(call) {
                    let (kind, action) = match trip.action {
                        crate::loopguard::GuardAction::Refuse => ("loop_guard.blocked", "refused"),
                        crate::loopguard::GuardAction::Warn => ("loop_guard.warned", "warned"),
                    };
                    self.emit(s, kind, json!({"turnId": turn_id, "id": call.id, "name": call.name, "reason": trip.why.clone(), "observedCount": trip.observed, "threshold": trip.threshold, "action": action}));
                    if trip.action == crate::loopguard::GuardAction::Refuse {
                        self.flush_batch(s, &mut batch, &ctx, &cancel, turn_id, &mut sched, &mut loop_guard, &mut loop_warnings);
                        self.record_tool(s, call, ToolOutput { content: trip.why, is_error: true }, turn_id, now_ms());
                        continue;
                    }
                    loop_warnings.push((call.id.clone(), trip.why));
                }
                let par = self.0.cfg.tools.is_parallel_safe(call);
                if !par {
                    self.flush_batch(s, &mut batch, &ctx, &cancel, turn_id, &mut sched, &mut loop_guard, &mut loop_warnings);
                }
                let mode = s.meta.lock().unwrap_or_else(|e| e.into_inner()).mode;
                ctx.mode = mode;
                let mut deny_code: Option<&'static str> = None;
                let decision = self.decide(s, call, &ctx, mode, &cancel, turn_id, &mut deny_code);
                if let Decision::AllowModified(v) = decision {
                    // PermissionRequest hook replaced the input: run it on its own; the stored history keeps the model's call
                    self.flush_batch(s, &mut batch, &ctx, &cancel, turn_id, &mut sched, &mut loop_guard, &mut loop_warnings);
                    let modified = ToolCall { input: v, ..call.clone() };
                    self.set_phase_loose(s, TurnPhase::ExecutingTools);
                    self.emit(s, "tool.started", json!({"turnId": turn_id, "id": call.id, "name": call.name, "inputModifiedByHook": true}));
                    let t0 = now_ms();
                    let out = self.0.cfg.tools.execute(&modified, &ctx, &cancel);
                    self.maybe_prefetch(&modified, &out, &ctx);
                    let mut out = self.fence_untrusted(call, out);
                    loop_guard.observe(call, &out);
                    if let Some(i) = loop_warnings.iter().position(|(id, _)| id == &call.id) {
                        let (_, w) = loop_warnings.remove(i);
                        out.content = format!("{}\n\n{w}", out.content);
                    }
                    self.record_tool(s, call, out, turn_id, t0);
                    continue;
                }
                match decision {
                    Decision::AllowModified(_) => unreachable!("handled above"),
                    Decision::Allow(c) if par && c.is_none() => batch.push(call),
                    Decision::Allow(c) => {
                        // Adjustments take the sequential path (tools that accept them are never
                        // parallel-safe); flush so batch order is preserved when one slips through.
                        self.flush_batch(s, &mut batch, &ctx, &cancel, turn_id, &mut sched, &mut loop_guard, &mut loop_warnings);
                        self.set_phase_loose(s, TurnPhase::ExecutingTools);
                        self.emit(s, "tool.started", json!({"turnId": turn_id, "id": call.id, "name": call.name}));
                        let t0 = now_ms();
                        let out = match &c {
                            Some(adj) => self.0.cfg.tools.execute_with_adjustments(call, &ctx, &cancel, adj),
                            None => self.0.cfg.tools.execute(call, &ctx, &cancel),
                        };
                        self.maybe_prefetch(call, &out, &ctx);
                        let mut out = self.fence_untrusted(call, out);
                        loop_guard.observe(call, &out);
                        if let Some(i) = loop_warnings.iter().position(|(id, _)| id == &call.id) {
                            let (_, w) = loop_warnings.remove(i);
                            out.content = format!("{}\n\n{w}", out.content);
                        }
                        self.record_tool(s, call, out, turn_id, t0);
                    }
                    Decision::Deny(r) => {
                        self.flush_batch(s, &mut batch, &ctx, &cancel, turn_id, &mut sched, &mut loop_guard, &mut loop_warnings);
                        self.record_tool_with_code(s, call, ToolOutput { content: format!("Permission denied: {r}"), is_error: true }, turn_id, now_ms(), deny_code);
                        // A second user deny this turn aborts the turn: fill the remaining
                        // calls and stop instead of letting the model retry through them.
                        let abort = s.abort_turn.lock().unwrap_or_else(|e| e.into_inner()).take();
                        if abort.as_deref() == Some(turn_id) {
                            self.fill_missing_results(s, &calls[i + 1..], "turn stopped after repeated user denies", turn_id);
                            outcome = "denied";
                            break 'turn;
                        }
                    }
                }
            }
            self.flush_batch(s, &mut batch, &ctx, &cancel, turn_id, &mut sched, &mut loop_guard, &mut loop_warnings);
            self.sync_todos(s);
            self.mailbox_after_tools(s, turn_id);
            self.set_phase_loose(s, TurnPhase::AggregatingResults);
        }

        // ---- finish ----
        // the turn's file changes are final: close the snapshot window before the session can go idle
        if let Some(o) = self.0.turn_observer.lock().unwrap_or_else(|e| e.into_inner()).clone() {
            let sid = s.meta.lock().unwrap_or_else(|e| e.into_inner()).session_id.clone();
            o.turn_finished(&sid, turn_id);
        }
        *s.last_turn.lock().unwrap_or_else(|e| e.into_inner()) = Some(actor::LastTurn { turn_id: turn_id.to_string(), outcome: outcome.to_string(), error: err_msg.clone(), error_kind: err_kind.as_ref().map(|k| k.0.clone()), permanent: err_kind.as_ref().map_or(false, |k| k.1), usage: turn_usage.clone(), steps: steps as u64 });
        if let Some(u) = s.unattended.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            u.outcome = Some(outcome.to_string());
            u.error = err_msg.clone();
        }
        self.goal_after_turn(s, outcome, &turn_usage, produced);
        let (chain, dropped) = {
            let (guide, auto) = {
                let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
                (m.followup_mode != "queue", !m.auto_drain_off)
            };
            let mut q = s.queue.lock().unwrap_or_else(|e| e.into_inner());
            let flag = std::mem::take(&mut q.chain);
            let (chain, dropped) = turn_end_policy(&mut q.items, outcome, flag, guide, auto);
            if !chain {
                q.running = false;
            }
            (chain, dropped)
        };
        if !dropped.is_empty() {
            // never silent: a steer that died with its turn says so, with the ids and a short excerpt
            log::info!("REEV_GUIDE dropped reason=guide.turnEnd outcome={outcome} count={}", dropped.len()); // logcat marker
            self.emit(
                s,
                "input.dropped",
                json!({
                    "reason": "guide.turnEnd",
                    "outcome": outcome,
                    "items": dropped.iter().map(|i| json!({"queueItemId": i.id, "excerpt": i.text.chars().take(80).collect::<String>()})).collect::<Vec<_>>(),
                }),
            );
        }
        s.idle_cv.notify_all();
        self.set_phase_loose(s, if outcome == "error" { TurnPhase::Error } else { TurnPhase::Completing });
        {
            let mut m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            m.turn_count += 1;
            m.usage.add(&turn_usage);
            m.updated_at = now_ms();
        }
        self.persist_meta(s);
        let ev = match outcome {
            "interrupted" => "turn.interrupted",
            "error" => "turn.error",
            _ => "turn.completed",
        };
        let mut done = json!({"turnId": turn_id, "usage": turn_usage, "steps": steps, "error": err_msg,
            "batches": sched.batches, "batchedCalls": sched.calls, "sched": self.0.cfg.tools.sched_stats(&sid)});
        // `error` stays the flattened string every existing consumer reads (CLI wire, tests). The
        // siblings are what a transcript row needs to word a failure without printing raw JSON: the
        // code, and whether a retry could help. No human-facing text is built here - the app owns the
        // wording in its l10n table keyed by this code.
        // A turn with no error carries no error fields at all. Filling them from a default wrote
        // `errorKind: "failed", errorPermanent: true` onto every successful turn, which is a lie on the
        // wire: the app words a banner and a retry affordance from these, and a success must not read as a
        // permanent failure. Absent means "no error", which is what a client should treat it as.
        if let Some((k, permanent)) = &err_kind {
            done["errorKind"] = json!(k);
            done["errorRetryable"] = json!(!*permanent);
            done["errorPermanent"] = json!(*permanent);
        }
        if let Some(x) = s.turn_exec.lock().unwrap_or_else(|e| e.into_inner()).clone() {
            // execution constraints the host needs after the turn: memory extractor skips, off-peak ticket echo
            if x.memory_skip {
                done["memoryExtraction"] = json!("skip");
            }
            if let Some(o) = &x.off_peak {
                done["offPeak"] = o.clone();
            }
        }
        self.emit(s, ev, done);
        if ev == "turn.completed" {
            let skip = s.turn_exec.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map_or(false, |x| x.memory_skip);
            if let (false, Some(f)) = (skip, self.0.cfg.memory_extractor.clone()) {
                let turn: Vec<Message> = s.messages.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|m| m.turn_id.as_deref() == Some(turn_id)).cloned().collect();
                f(&sid, turn_id, &turn);
            }
            if !skip {
                self.memx_schedule(s);
            }
        }
        self.apply_pending_switch(s, "turnEnd");
        self.set_phase_loose(s, TurnPhase::Idle);
        let mut st = s.status.lock().unwrap_or_else(|e| e.into_inner());
        if *st != Status::Closed {
            *st = Status::Idle;
        }
        drop(st);
        self.emit_state(s);
        // Model-written title: after the session is idle and off the turn thread, so a slow or
        // failing title call never holds this turn (or the next queued one) open.
        if ev == "turn.completed" && self.0.cfg.generate_titles {
            self.title_schedule(s);
        }
        if chain {
            let _ = self.spawn_turn(s);
        }
    }

    /// Phase update that tolerates repeats / skipped optional hops (state is advisory for the UI).
    fn set_phase_loose(&self, s: &Arc<Session>, next: TurnPhase) {
        let mut p = s.phase.lock().unwrap_or_else(|e| e.into_inner());
        if *p == next {
            return;
        }
        *p = next;
        drop(p);
        self.emit_state(s);
    }

    /// Speculative prefetch trigger (delta L): mine the completed call for likely next reads
    /// and warm the tool layer's read cache off the critical path.
    fn maybe_prefetch(&self, call: &ToolCall, out: &ToolOutput, ctx: &ToolContext) {
        if out.content.starts_with("Permission denied") || out.content.starts_with("[loop guard]") {
            return;
        }
        let hints = self.0.cfg.tools.prefetch_hints(call, out);
        if !hints.is_empty() {
            self.0.cfg.tools.prefetch(hints, ctx);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn flush_batch(&self, s: &Arc<Session>, batch: &mut Vec<&ToolCall>, ctx: &ToolContext, cancel: &Cancel, turn_id: &str, sched: &mut BatchStats, guard: &mut crate::loopguard::LoopGuard, warnings: &mut Vec<(String, String)>) {
        if batch.is_empty() {
            return;
        }
        if batch.len() > 1 {
            sched.batches += 1;
            sched.calls += batch.len();
            self.emit(s, "sched.batch", json!({"turnId": turn_id, "size": batch.len()}));
        }
        self.set_phase_loose(s, TurnPhase::ExecutingTools);
        for c in batch.iter() {
            self.emit(s, "tool.started", json!({"turnId": turn_id, "id": c.id, "name": c.name}));
        }
        let tools = &self.0.cfg.tools;
        let bt0 = now_ms();
        let outs: Vec<ToolOutput> = if batch.len() == 1 {
            vec![tools.execute(batch[0], ctx, cancel)]
        } else {
            std::thread::scope(|sc| {
                let hs: Vec<_> = batch.iter().map(|c| sc.spawn(move || tools.execute(c, ctx, cancel))).collect();
                hs.into_iter().map(|h| h.join().unwrap_or(ToolOutput { content: "tool panicked".into(), is_error: true })).collect()
            })
        };
        for (c, o) in batch.drain(..).zip(outs) {
            self.maybe_prefetch(c, &o, ctx);
            let mut o = self.fence_untrusted(c, o);
            // the guard compares outcomes, so it learns the result here, before the model does
            guard.observe(c, &o);
            if let Some(i) = warnings.iter().position(|(id, _)| id == &c.id) {
                let (_, w) = warnings.remove(i);
                o.content = format!("{}\n\n{w}", o.content);
            }
            self.record_tool(s, c, o, turn_id, bt0);
        }
    }

    /// Run `f` with the session's content-free performance recorder, opening it on first use.
    /// Writes nothing unless the user turned the log on (`perf_log_consent`).
    fn with_recorder(&self, s: &Arc<Session>, f: impl FnOnce(&mut Recorder<std::fs::File>)) {
        if !self.0.cfg.perf_log_consent {
            return;
        }
        let mut guard = s.recorder.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            let sid = s.meta.lock().unwrap_or_else(|e| e.into_inner()).session_id.clone();
            let (Some(path), Some(salt_path)) = (self.0.cfg.store.recorder_path(&sid), self.0.cfg.store.recorder_salt_path()) else {
                return;
            };
            let Ok(salt) = reev_context::recorder::load_or_create_salt(&salt_path) else { return };
            let Ok(file) = std::fs::OpenOptions::new().create(true).append(true).open(path) else { return };
            *guard = Some(Recorder::new(file, true, salt));
        }
        if let Some(r) = guard.as_mut() {
            f(r);
        }
    }

    /// Record one model call for the trajectory sheet: the request that went out, the response that came
    /// back and the usage the provider reported, one bounded line per call in the session's
    /// `trajectory.jsonl`.
    ///
    /// Never fails a turn: a trajectory that cannot be written is a missing sheet, not a broken
    /// conversation.
    #[allow(clippy::too_many_arguments)]
    fn capture_trajectory(&self, s: &Arc<Session>, sid: &str, request_id: &str, turn_id: &str, source: &str, req: &ModelRequest, response: &[Part], usage: &Usage, started_ms: u64, finish: Option<&StopReason>) {
        let caps = self.0.cfg.trajectory_caps;
        // A side call is not part of any turn: it must not reset the running turn's counter, and the
        // turn ceiling is about the turn, not about side requests.
        let side = turn_id == crate::trajectory::SIDE_TURN;
        let seq = if side {
            0
        } else {
            let mut st = s.traj.lock().unwrap_or_else(|e| e.into_inner());
            if st.turn_id.as_deref() != Some(turn_id) {
                st.turn_id = Some(turn_id.to_string());
                st.seq = 0;
                st.dropped = false;
            }
            if st.seq >= caps.records_per_turn {
                st.mark_dropped(turn_id);
                return;
            }
            let seq = st.seq;
            st.seq += 1;
            seq
        };
        let (request_messages, mut truncated) = crate::trajectory::request(req.system.as_deref(), req.messages.as_slice(), &caps);
        let (response_message, cut_response) = match crate::trajectory::response(response, &caps) {
            Some((m, c)) => (Some(m), c),
            None => (None, false),
        };
        truncated |= cut_response;
        let model_id = req.model_selection.as_ref().and_then(|sel| sel["modelId"].as_str().map(str::to_string)).or_else(|| req.model.clone());
        let rec = crate::trajectory::Record {
            request_id: request_id.to_string(),
            turn_id: turn_id.to_string(),
            seq,
            source: source.to_string(),
            model_id,
            started_at: crate::trajectory::iso8601(started_ms),
            duration_ms: now_ms().saturating_sub(started_ms),
            finish_reason: finish.map(|f| crate::trajectory::finish_reason(f).to_string()),
            usage: Some(crate::trajectory::Tokens::of(usage)),
            request_messages,
            response_message,
            truncated,
        };
        let line = crate::trajectory::encode(rec, &caps);
        let _ = self.0.cfg.store.append_trajectory(sid, &line, caps.file_bytes);
    }

    /// `session/trajectory`: a turn's model calls, oldest first. Without `turnId`, the most recent
    /// calls of the session up to `limit`. `truncated` says the capture dropped something: the
    /// per-turn ceiling, or the limit asked for here.
    pub fn trajectory_records(&self, id: &str, turn_id: Option<&str>, limit: Option<usize>) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        let lines = self.0.cfg.store.read_trajectory(id).unwrap_or_default();
        let mut records: Vec<Value> = lines
            .iter()
            .filter_map(|l| crate::trajectory::parse(l))
            .filter(|v| turn_id.map_or(true, |t| v["turnId"].as_str() == Some(t)))
            .collect();
        let dropped = s.traj.lock().unwrap_or_else(|e| e.into_inner()).truncated_for(turn_id);
        // The file bound can drop the oldest records of the turn being read. A turn whose first kept
        // record is not its first call is short, and saying so needs no bookkeeping: seq is in the line.
        let rolled = records.first().and_then(|v| v["seq"].as_u64()).is_some_and(|q| q > 0);
        let limit = limit.unwrap_or(usize::MAX).max(1);
        let over = records.len() > limit;
        if over {
            records = records.split_off(records.len() - limit);
        }
        Ok(json!({"turnId": turn_id, "records": records, "count": records.len(), "truncated": dropped || over || rolled}))
    }

    /// A cache keep-alive ping touched the provider cache for this session: the cache-cold test (tool set,
    /// microcompact gate) measures idle time from here.
    pub fn note_cache_touch(&self, session_id: &str) {
        if let Ok(s) = self.get(session_id) {
            s.last_req_ms.store(now_ms(), Ordering::SeqCst);
        }
    }

    /// Same, keyed by the first message of the model view (what a warming layer sees in its requests).
    pub fn note_cache_touch_head(&self, first_message_id: &str) {
        let list: Vec<Arc<Session>> = self.0.sessions.lock().unwrap_or_else(|e| e.into_inner()).values().cloned().collect();
        for s in list {
            let head = model_view(&s.messages.lock().unwrap_or_else(|e| e.into_inner())).first().map(|m| m.id.clone());
            if head.as_deref() == Some(first_message_id) {
                s.last_req_ms.store(now_ms(), Ordering::SeqCst);
            }
        }
    }

    // ---------- unattended automation runs ----------

    pub fn set_unattended_listener(&self, f: crate::automation::UnattendedPermFn) {
        *self.0.unattended_listener.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }

    /// Scheduler-side budget check `(runId, turns, tokens, usd) -> exceeded cap` run before every step of an unattended run.
    pub fn set_budget_hook(&self, h: BudgetHook) {
        *self.0.budget_hook.lock().unwrap_or_else(|e| e.into_inner()) = Some(h);
    }

    /// Tag a session as an unattended run: budget caps, parked permissions, forced taint rule.
    pub fn mark_unattended(&self, session_id: &str, run: crate::automation::UnattendedRun) {
        if let Ok(s) = self.get(session_id) {
            *s.unattended.lock().unwrap_or_else(|e| e.into_inner()) = Some(run);
        }
    }

    /// The live status of a session, or `None` when no running session holds this id. Deliberately does not
    /// load from the store: a stored session is not a running one, and a liveness probe built on this has to
    /// be able to answer "gone" for a child whose process died.
    pub fn live_status(&self, id: &str) -> Option<Status> {
        let s = self.0.sessions.lock().unwrap_or_else(|e| e.into_inner()).get(id)?.clone();
        let st = *s.status.lock().unwrap_or_else(|e| e.into_inner());
        Some(st)
    }

    pub fn pending_permission_ids(&self, session_id: &str) -> Vec<String> {
        self.get(session_id).map(|s| s.pending_perms.lock().unwrap_or_else(|e| e.into_inner()).clone()).unwrap_or_default()
    }

    /// `None` when the session is not an unattended run. `done` once its turn finished.
    pub fn unattended_snapshot(&self, session_id: &str) -> Option<crate::automation::RunSnapshot> {
        let s = self.get(session_id).ok()?;
        let u = s.unattended.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
        let running = s.queue.lock().unwrap_or_else(|e| e.into_inner()).running;
        let msgs = s.messages.lock().unwrap_or_else(|e| e.into_inner());
        let last_text = msgs.iter().rev().find(|m| m.role == Role::Assistant && !m.text().trim().is_empty()).map(|m| m.text()).unwrap_or_default();
        let files = crate::automation::changed_files(&msgs);
        drop(msgs);
        let m = s.meta.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let cost = self.0.cfg.automation_cost.as_ref().and_then(|f| f(m.model_selection.as_ref(), m.model.as_deref(), &m.usage)).unwrap_or(0.0);
        Some(crate::automation::RunSnapshot { done: !running && u.outcome.is_some(), outcome: u.outcome.unwrap_or_default(), error: u.error, last_text, changed_files: files, cost_usd: cost })
    }

    /// Budget check before each model step of an unattended run; counts the step it allows.
    fn budget_exceeded(&self, s: &Arc<Session>, turn_usage: &Usage) -> Option<String> {
        let (run_id, budget, steps) = {
            let g = s.unattended.lock().unwrap_or_else(|e| e.into_inner());
            let u = g.as_ref()?;
            (u.run_id.clone(), u.budget.clone(), u.steps)
        };
        if budget.max_turns > 0 && steps >= budget.max_turns {
            return Some(format!("budget exceeded: {} model steps", budget.max_turns));
        }
        let (mut usage, sel, model) = {
            let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            (m.usage.clone(), m.model_selection.clone(), m.model.clone())
        };
        usage.add(turn_usage);
        let tokens = usage.input_tokens + usage.output_tokens + usage.cache_creation;
        if budget.max_tokens > 0 && tokens >= budget.max_tokens {
            return Some(format!("budget exceeded: {} tokens", budget.max_tokens));
        }
        let cost = self.0.cfg.automation_cost.as_ref().and_then(|f| f(sel.as_ref(), model.as_deref(), &usage));
        if budget.max_usd > 0.0 {
            if let Some(c) = cost {
                if c >= budget.max_usd {
                    return Some(format!("budget exceeded: ${:.2}", budget.max_usd));
                }
            }
        }
        // the scheduler's own budget (it can be edited while the run lives); called with no engine lock held
        let hook = self.0.budget_hook.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(cap) = hook.and_then(|h| h(&run_id, steps, tokens, cost.unwrap_or(0.0))) {
            return Some(format!("budget exceeded: scheduler {cap}"));
        }
        if let Some(u) = s.unattended.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            u.steps += 1;
        }
        None
    }

    /// Before each model step: clear old tool results / big tool inputs when the cost gate says it pays.
    /// Must run before `effective_tools`, which stamps `last_req_ms`.
    fn micro_step(&self, s: &Arc<Session>, turn_id: &str) {
        let Some(mc) = self.0.cfg.microcompact.clone() else { return };
        let (sid, sel, model) = {
            let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            (m.session_id.clone(), m.model_selection.clone(), m.model.clone())
        };
        let Some(mut cfg) = (mc.cfg_for)(sel.as_ref(), model.as_deref()) else { return };
        if let Some(w) = self.0.cfg.context_window {
            cfg.window = w;
        }
        let last = s.last_req_ms.load(Ordering::SeqCst);
        let expired = last != 0 && now_ms().saturating_sub(last) >= self.0.cfg.cache_ttl_ms;
        let (plan, all) = {
            let mut msgs = s.messages.lock().unwrap_or_else(|e| e.into_inner());
            let Some(p) = crate::microcompact::plan(&msgs, &sid, &cfg, expired, &mc.store) else { return };
            *msgs = p.messages.clone();
            s.view_dirty();
            (p, msgs.clone())
        };
        let _ = self.persist_resident(s, &all);
        self.with_recorder(s, |rec| {
            for i in &plan.infos {
                rec.clear(&reev_context::recorder::ClearRec { name: i.name.clone(), args_hash: rec.hash_args(&i.input_json), tokens: i.tokens as u64, age_requests: i.age_requests });
            }
        });
        let reason = if plan.forced { "window" } else if plan.cold { "cacheCold" } else { "savingsBeatRewrite" };
        let banner = crate::banner::context_cleared(turn_id, plan.cleared as u64, plan.tokens_removed as u64, reason);
        self.emit(s, "context.cleared", json!({"turnId": turn_id, "cleared": plan.cleared, "tokensRemoved": plan.tokens_removed, "reason": reason, "netValue": plan.net_value, "banner": banner}));
    }

    /// Tool block for the next request. The set is frozen per session so the cached prefix stays byte-stable.
    /// A changed set is held back until the provider cache is cold (idle >= `cache_ttl_ms`); a removed tool
    /// (permission revoked) is applied at once. New tools stay callable-as-error ("not available yet") while held.
    pub(crate) fn effective_tools(&self, s: &Arc<Session>, forced: bool, ctx_tokens: usize) -> Vec<ToolSpec> {
        let reset = s.tools_reset.lock().unwrap_or_else(|e| e.into_inner()).take();
        // The mode is passed in because the block depends on it: twop advertises the eight Db*
        // contracts, every other mode leaves them deferred. It is a session fact, so the block stays
        // a pure function of the session.
        let mode = s.meta.lock().unwrap_or_else(|e| e.into_inner()).mode;
        let mut live = self.0.cfg.tools.specs(mode);
        // submit_result / escalate exist only for workflow actor sessions (the tools layer re-gates the call and fails closed)
        if s.meta.lock().unwrap_or_else(|e| e.into_inner()).kind() != SessionKind::WorkflowActor {
            live.retain(|t| !ACTOR_ONLY_TOOLS.contains(&t.name.as_str()));
        }
        // 2P tools ride only in twop mode (reference §34 includeDbTools; shared registry, so the
        // surface is filtered per session mode - switching modes changes the set through the
        // normal snapshot/hold logic below).
        if mode != Mode::Twop {
            live.retain(|t| !TWOP_DB_TOOLS.contains(&t.name.as_str()));
        }
        if self.0.cfg.tool_output_trim_tokens.is_some() {
            live.push(ToolSpec { name: crate::trim::GET_TOOL.into(), description: "Read part of a tool result that was trimmed. Args: id (the id in the trim marker), offset (tokens, default 0), limit (tokens).".into(), input_schema: json!({"type": "object", "properties": {"id": {"type": "string"}, "offset": {"type": "integer"}, "limit": {"type": "integer"}}, "required": ["id"]}) });
        }
        let now = now_ms();
        let last = s.last_req_ms.swap(now, Ordering::SeqCst);
        let mut note: Option<Value> = None;
        let out = {
            let mut snap = s.tool_snapshot.lock().unwrap_or_else(|e| e.into_inner());
            let mut pending = s.pending_tool_names.lock().unwrap_or_else(|e| e.into_inner());
            let mut hold = s.hold.lock().unwrap_or_else(|e| e.into_inner());
            match snap.as_ref() {
                None => {
                    pending.clear();
                    *snap = Some(live);
                }
                Some(cur) if *cur != live => {
                    let live_names: HashSet<&str> = live.iter().map(|t| t.name.as_str()).collect();
                    let removed = cur.iter().any(|t| !live_names.contains(t.name.as_str()));
                    let cold = last != 0 && now.saturating_sub(last) >= self.0.cfg.cache_ttl_ms;
                    let have: HashSet<&str> = cur.iter().map(|t| t.name.as_str()).collect();
                    let added: Vec<String> = live.iter().filter(|t| !have.contains(t.name.as_str())).map(|t| t.name.clone()).collect();
                    let free = removed || cold || forced || reset.is_some();
                    // the policy may also pay for the rewrite when it is cheaper than the expected waste
                    let paid = if free {
                        None
                    } else {
                        self.0.cfg.hold_policy.as_ref().and_then(|hp| {
                            if ctx_tokens < hp.apply_below_tokens {
                                Some("smallContext")
                            } else {
                                let need = crate::holdpolicy::wants_to_apply(ctx_tokens);
                                added.iter().any(|n| hold.wants.get(n).copied().unwrap_or(0) >= need).then_some("wanted")
                            }
                        })
                    };
                    if free || paid.is_some() {
                        match paid {
                            Some("smallContext") => hold.stats.applied_small_ctx += 1,
                            Some(_) => hold.stats.applied_wanted += 1,
                            None => hold.stats.applied_free += 1,
                        }
                        let reason = paid.unwrap_or(if cold { "cold" } else if let Some(r) = reset { r.as_str() } else if forced { "forced" } else { "removed" });
                        if self.0.cfg.hold_policy.is_some() {
                            note = Some(json!({"state": "applied", "reason": reason, "tools": added, "contextTokens": ctx_tokens}));
                        }
                        hold.wants.clear();
                        hold.last_held.clear();
                        pending.clear();
                        *snap = Some(live);
                    } else {
                        *pending = added.iter().cloned().collect();
                        if self.0.cfg.hold_policy.is_some() && hold.last_held != added {
                            hold.stats.held += 1;
                            hold.last_held = added.clone();
                            note = Some(json!({"state": "held", "tools": added, "contextTokens": ctx_tokens, "appliesWhen": {"cache": "cold", "compaction": true, "wantsToApply": crate::holdpolicy::wants_to_apply(ctx_tokens), "belowTokens": self.0.cfg.hold_policy.as_ref().map(|h| h.apply_below_tokens)}}));
                        }
                    }
                }
                Some(_) => {
                    pending.clear();
                    hold.last_held.clear();
                }
            }
            snap.clone().unwrap_or_default()
        };
        if let Some(n) = note {
            self.emit(s, "tools.held", n);
        }
        out
    }

    /// Full text of a result by tool-call id (the id in the trim marker), windowed and capped.
    pub(crate) fn tool_output_get(&self, s: &Arc<Session>, input: &Value) -> ToolOutput {
        let cap = self.0.cfg.tool_output_trim_tokens.unwrap_or(8000);
        let Some(id) = input["id"].as_str() else { return ToolOutput { content: "id required".into(), is_error: true } };
        let full = {
            let msgs = s.messages.lock().unwrap_or_else(|e| e.into_inner());
            msgs.iter().flat_map(|m| m.parts.iter()).find_map(|p| match p {
                Part::ToolResult { id: i, output, .. } if i == id => Some(output.clone()),
                _ => None,
            })
        };
        match full {
            Some(f) => ToolOutput { content: crate::trim::window(&f, input["offset"].as_u64().unwrap_or(0) as usize, input["limit"].as_u64().map(|x| x as usize), cap), is_error: false },
            None => ToolOutput { content: format!("no tool result with id {id} in the resident history"), is_error: true },
        }
    }

    /// Invalid tool-call counters: {tool: {total, thisTurn}}.
    pub fn arg_error_stats(&self, id: &str) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        let m = s.arg_errors.lock().unwrap_or_else(|e| e.into_inner());
        Ok(json!({"tools": m.iter().map(|(k, v)| (k.clone(), json!({"total": v.0, "thisTurn": v.1}))).collect::<serde_json::Map<_, _>>(), "total": m.values().map(|v| v.0).sum::<u64>()}))
    }

    /// Counters for the hold-vs-apply sim: `held`, `applied_*`, `wasted_requests`, `wasted_ctx_tokens`.
    pub fn hold_stats(&self, id: &str) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        let h = s.hold.lock().unwrap_or_else(|e| e.into_inner());
        let st = &h.stats;
        Ok(json!({"held": st.held, "appliedSmallCtx": st.applied_small_ctx, "appliedWanted": st.applied_wanted, "appliedFree": st.applied_free,
            "wastedRequests": st.wasted_requests, "wastedCtxTokens": st.wasted_ctx_tokens, "heldNow": h.last_held, "wants": h.wants}))
    }

    /// Measured effect of tool-output trim on this session, computed from the resident messages (pure and idempotent,
    /// so repeated calls and view rebuilds never double count). `getCalls`/`getTokens` are the redo cost R in tokens:
    /// what the model had to read back through `tool_output_get`. Trim stays opt-in; this only measures it.
    pub fn trim_stats(&self, id: &str) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        let cap = self.0.cfg.tool_output_trim_tokens;
        let msgs = s.messages.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let view = model_view(&msgs);
        let (mut results, mut before, mut sent, mut gets, mut get_tok) = (0u64, 0u64, 0u64, 0u64, 0u64);
        let mut by_tool: std::collections::BTreeMap<String, (u64, u64)> = std::collections::BTreeMap::new();
        for m in &view {
            for p in &m.parts {
                if let Part::ToolResult { name, output, .. } = p {
                    if name == crate::trim::GET_TOOL {
                        gets += 1;
                        get_tok += crate::trim::tokens(output) as u64;
                    }
                }
            }
            let Some(c) = cap else { continue };
            if let Some(t) = crate::trim::trim_message(m, c) {
                for (a, b) in m.parts.iter().zip(t.parts.iter()) {
                    if let (Part::ToolResult { name, output: o1, .. }, Part::ToolResult { output: o2, .. }) = (a, b) {
                        if o1 != o2 {
                            let (x, y) = (crate::trim::tokens(o1) as u64, crate::trim::tokens(o2) as u64);
                            results += 1;
                            before += x;
                            sent += y;
                            let e = by_tool.entry(name.clone()).or_default();
                            e.0 += 1;
                            e.1 += x.saturating_sub(y);
                        }
                    }
                }
            }
        }
        Ok(json!({"enabled": cap.is_some(), "capTokens": cap, "trimmedResults": results, "tokensBefore": before, "tokensSent": sent,
            "tokensSaved": before.saturating_sub(sent), "getCalls": gets, "getTokens": get_tok,
            "netTokensSaved": before.saturating_sub(sent) as i64 - get_tok as i64,
            "byTool": by_tool.into_iter().map(|(k, (n, sv))| (k, json!({"results": n, "tokensSaved": sv}))).collect::<serde_json::Map<_, _>>()}))
    }

    /// Executed results of untrusted-ingest tools only: sanitized, capped and fenced (engine refusals are not wrapped).
    fn fence_untrusted(&self, call: &ToolCall, mut out: ToolOutput) -> ToolOutput {
        if self.0.cfg.sanitize_untrusted_output && is_untrusted_ingest(&call.name) {
            out.content = crate::text::wrap_untrusted(&call.name, &out.content, self.0.cfg.untrusted_output_cap_chars);
        }
        out
    }

    fn record_tool(&self, s: &Arc<Session>, call: &ToolCall, out: ToolOutput, turn_id: &str, started_ms: u64) {
        self.record_tool_with_code(s, call, out, turn_id, started_ms, None);
    }

    /// As `record_tool`, with a stable code for a refusal the permission layer produced. The code
    /// rides the tool.result payload as its own key (`errorCode`), never the text: the app matches
    /// the code and falls back to the sentence only when an older engine sent none.
    fn record_tool_with_code(&self, s: &Arc<Session>, call: &ToolCall, mut out: ToolOutput, turn_id: &str, started_ms: u64, error_code: Option<&'static str>) {
        if self.0.cfg.breaker.is_some() {
            let mutated = !out.is_error && self.0.cfg.tools.is_mutating(call);
            self.brk_call(s, call, mutated);
        }
        if is_untrusted_ingest(&call.name) {
            if !out.is_error {
                s.tainted.store(true, Ordering::SeqCst);
            }
        }
        self.with_recorder(s, |rec| {
            let args_json = serde_json::to_string(&call.input).unwrap_or_default();
            let ah = rec.hash_args(&args_json);
            rec.tool(&ToolRec { name: call.name.clone(), start_ms: started_ms, end_ms: now_ms(), args_bytes: args_json.len() as u64, result_bytes: out.content.len() as u64, is_error: out.is_error, args_hash: ah });
        });
        if self.0.cfg.hooks.is_some() && !out.content.starts_with("Permission denied") {
            let mode = s.meta.lock().unwrap_or_else(|e| e.into_inner()).mode;
            // a failed call runs PostToolUseFailure (with the error, before the model sees it) instead of PostToolUse
            let ev = if out.is_error {
                let interrupt = s.cancel.lock().unwrap_or_else(|e| e.into_inner()).load(Ordering::SeqCst);
                HookEvent::PostToolUseFailure { call: call.clone(), error: out.content.clone(), is_interrupt: interrupt }
            } else {
                HookEvent::PostToolUse { call: call.clone(), output: out.content.clone(), is_error: false }
            };
            let h = self.hook(s, &ev, mode);
            if let Some(c) = h.context {
                out.content.push_str(&format!("\n[hook] {c}"));
            }
        }
        // The engine owns the permission mode (tools run with manage_mode=false), so mode-switching tools must be applied here.
        if !out.is_error && (call.name == "ExitPlanMode" || call.name == "EnterPlanMode") {
            let cur = s.meta.lock().unwrap_or_else(|e| e.into_inner()).mode;
            let target = if call.name == "EnterPlanMode" { Some(Mode::Plan) } else if cur == Mode::Plan { Some(Mode::Edit) } else { None };
            // an approved exit also drops the read-only overlay, or the model is told "approved" and stays blocked
            if call.name == "ExitPlanMode" && s.meta.lock().unwrap_or_else(|e| e.into_inner()).plan_enabled {
                let sid = s.meta.lock().unwrap_or_else(|e| e.into_inner()).session_id.clone();
                let _ = self.set_config_plan(&sid, None, None, None, None, Some(false));
            }
            if let Some(t) = target {
                if t != cur {
                    let sid = s.meta.lock().unwrap_or_else(|e| e.into_inner()).session_id.clone();
                    let _ = self.set_config_plan(&sid, None, None, None, Some(t), None);
                }
            }
        }
        self.track_background(s, call, &out);
        // `meta` is the tool's structured result (ToolOutput.meta). It has to cross here or it does
        // not cross at all: a tool that returns {"pending_approval": true} is telling the UI that
        // nothing changed yet, and a wire that drops the flag leaves the card rendering the result
        // as a success - the user reads that the change was made when it was only proposed.
        let mut payload = json!({"turnId": turn_id, "id": call.id, "name": call.name, "isError": out.is_error, "output": out.content});
        if let Some(c) = error_code {
            payload["errorCode"] = json!(c);
        }
        // The core's ToolOutput carries text and an error flag only, so the structured result comes
        // back from the tool layer through the same take-once hook the media rides.
        if let Some(m) = self.0.cfg.tools.take_result_meta(call) {
            payload["meta"] = m;
        }
        self.emit(s, "tool.result", payload);
        // MCP Apps: a successful result that carries a UI descriptor is announced to the hub (never for errors)
        let ui = self.0.cfg.tools.take_result_ui(call);
        if let (Some(d), false) = (ui, out.is_error) {
            if let Some(ui) = d.get("ui").filter(|u| !u.is_null()) {
                let sid = s.meta.lock().unwrap_or_else(|e| e.into_inner()).session_id.clone();
                let payload = json!({"sessionId": sid, "toolCallId": call.id, "serverName": d.get("serverName").cloned().unwrap_or(Value::Null), "ui": ui, "input": call.input});
                self.emit(s, "mcp-apps.toolResult", payload.clone());
                // callback with the notify lock released (see emit): hosts re-enter their own locks here
                let notify = self.0.notify.lock().unwrap_or_else(|e| e.into_inner()).clone();
                for n in notify {
                    n("mcp-apps/toolResult", payload.clone());
                }
            }
        }
        if !out.is_error {
            self.queue_nested_instructions(s, call);
        }
        // images the tool returned (js `meta.images`): validated, sniffed, size-capped; rejected ones leave a note in the text
        let (media, mut notes) = if out.is_error { (vec![], vec![]) } else { crate::media_project::project_images(self.0.cfg.tools.output_media(call)) };
        let mut content = out.content;
        for n in notes.drain(..) {
            content.push_str("\n");
            content.push_str(&n);
        }
        let mut parts = vec![Part::ToolResult { id: call.id.clone(), name: call.name.clone(), output: content, is_error: out.is_error }];
        if !media.is_empty() {
            parts.push(Part::ToolMedia { id: call.id.clone(), images: media });
        }
        self.append_message(
            s,
            Message {
                id: new_id("msg"),
                role: Role::Tool,
                parts,
                ts: now_ms(),
                turn_id: Some(turn_id.to_string()),
                kind: None,
                keep_from: None,
            },
        );
    }

    /// Mirror the tools' background-task protocol (Bash run_in_background / TaskOutput / TaskStop) into
    /// `session.bg`, which backs the projection's `backgroundJobs` and `session/cancelBackgroundTask`.
    pub(crate) fn track_background(&self, s: &Arc<Session>, call: &ToolCall, out: &ToolOutput) {
        let mut bg = s.bg.lock().unwrap_or_else(|e| e.into_inner());
        let tid = call.input["task_id"].as_str().unwrap_or("");
        match call.name.as_str() {
            "Bash" if !out.is_error => {
                if let Some(rest) = out.content.split("running in background with id ").nth(1) {
                    let id = rest.split(|c: char| c.is_whitespace()).next().unwrap_or("").trim_end_matches('.');
                    if !id.is_empty() {
                        let cmd = call.input["command"].as_str().unwrap_or("");
                        bg.retain(|t| t["taskId"] != id);
                        bg.push(json!({"taskId": id, "toolCallId": call.id, "toolName": "Bash", "taskKind": "bash", "command": cmd, "description": call.input["description"].as_str().filter(|d| !d.is_empty()),
                            "status": "running", "cancellable": true, "startedAt": now_ms()}));
                    }
                }
            }
            "TaskOutput" if !out.is_error => {
                if let Some(t) = bg.iter_mut().find(|t| t["taskId"] == tid) {
                    let head = out.content.lines().next().unwrap_or("");
                    let st = if head.starts_with("[completed]") {
                        "completed"
                    } else if head.starts_with("[failed") {
                        "failed"
                    } else {
                        "running"
                    };
                    t["status"] = json!(st);
                    if st != "running" {
                        t["completedAt"] = json!(now_ms());
                        t["cancellable"] = json!(false);
                    }
                    let tail: String = out.content.chars().rev().take(2000).collect::<Vec<_>>().into_iter().rev().collect();
                    t["outputTail"] = json!(tail);
                    t["outputBytes"] = json!(out.content.len());
                }
            }
            "TaskStop" if !out.is_error => {
                if let Some(t) = bg.iter_mut().find(|t| t["taskId"] == tid) {
                    if t["status"] == "running" {
                        t["status"] = json!(if out.content.contains("already finished") { "completed" } else { "cancelled" });
                        t["completedAt"] = json!(now_ms());
                        t["cancellable"] = json!(false);
                    }
                }
            }
            _ => {}
        }
        let snap = bg.clone();
        drop(bg);
        let changed = {
            let mut m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            if m.background_tasks != snap {
                m.background_tasks = snap;
                true
            } else {
                false
            }
        };
        if changed {
            self.persist_meta(s);
        }
    }

    /// Kill every running background task of the session (session stop / close).
    pub(crate) fn kill_background(&self, s: &Arc<Session>) {
        let ids: Vec<String> = s.bg.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|t| t["status"] == "running").filter_map(|t| t["taskId"].as_str().map(String::from)).collect();
        for id in ids {
            let _ = self.cancel_background_task(s, &id);
        }
    }

    /// `session/cancelBackgroundTask`: stop the task through the tool runtime (TaskStop).
    pub(crate) fn cancel_background_task(&self, s: &Arc<Session>, task_id: &str) -> Result<Value, RpcError> {
        let known = s.bg.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|t| t["taskId"] == task_id).cloned();
        let Some(t) = known else { return Err(RpcError::new(RpcError::NOT_FOUND, format!("Background task not found: {task_id}"))) };
        if t["status"] != "running" {
            return Ok(json!({"cancelled": false, "reason": format!("Task is not running ({})", t["status"].as_str().unwrap_or("")), "snapshot": t, "status": t["status"], "taskId": task_id}));
        }
        let meta = s.meta.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let ctx = ToolContext { subagents: None, input: None, turn_id: String::new(), session_id: meta.session_id.clone(), cwd: meta.cwd.clone(), mode: meta.mode, todos: s.todos.clone(), session_kind: meta.kind() };
        let call = ToolCall { id: new_id("call"), name: "TaskStop".into(), input: json!({"task_id": task_id}) };
        let out = self.0.cfg.tools.execute(&call, &ctx, &Arc::new(AtomicBool::new(false)));
        self.track_background(s, &call, &out);
        let t = s.bg.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|t| t["taskId"] == task_id).cloned().unwrap_or(t);
        let cancelled = !out.is_error && t["status"] == "cancelled";
        let mut r = json!({"cancelled": cancelled, "snapshot": t, "status": t["status"], "taskId": task_id});
        if !cancelled {
            r["reason"] = json!(if out.is_error { out.content.clone() } else { "Task already finished".to_string() });
        }
        self.emit_state(s);
        Ok(r)
    }

    /// Persist todos if a tool changed them and tell subscribers.
    pub(crate) fn sync_todos(&self, s: &Arc<Session>) {
        let cur = s.todos.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let changed = {
            let mut m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            if m.todos != cur {
                m.todos = cur.clone();
                true
            } else {
                false
            }
        };
        if changed {
            self.persist_meta(s);
            self.emit(s, "todos.updated", json!({"todos": cur}));
        }
    }

    fn fill_missing_results(&self, s: &Arc<Session>, calls: &[ToolCall], why: &str, turn_id: &str) {
        for c in calls {
            let answered = s.messages.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|m| m.parts.iter().any(|p| matches!(p, Part::ToolResult { id, .. } if *id == c.id)));
            if answered {
                continue;
            }
            self.append_message(
                s,
                Message {
                    id: new_id("msg"),
                    role: Role::Tool,
                    parts: vec![Part::ToolResult { id: c.id.clone(), name: c.name.clone(), output: why.to_string(), is_error: true }],
                    ts: now_ms(),
                    turn_id: Some(turn_id.to_string()),
                    kind: None,
                    keep_from: None,
                },
            );
        }
    }

    /// A crash or panic between the assistant tool_use row and its tool_result leaves an orphan the
    /// providers reject outright: Anthropic 400s on an unpaired tool_use id, Gemini 400s on the
    /// empty-name functionResponse an orphan result maps to. Close each orphan with an error result
    /// so the session stays sendable. Runs once at load and from the turn panic branch.
    fn repair_orphan_results(&self, s: &Arc<Session>, why: &str) -> usize {
        let orphans: Vec<(String, String, Option<String>)> = {
            let msgs = s.messages.lock().unwrap_or_else(|e| e.into_inner());
            let answered: std::collections::HashSet<String> = msgs
                .iter()
                .flat_map(|m| m.parts.iter())
                .filter_map(|p| match p {
                    Part::ToolResult { id, .. } => Some(id.clone()),
                    _ => None,
                })
                .collect();
            let mut out = vec![];
            for m in msgs.iter() {
                if m.role != Role::Assistant {
                    continue;
                }
                for p in &m.parts {
                    if let Part::ToolCall { id, name, .. } = p {
                        if !answered.contains(id) {
                            out.push((id.clone(), name.clone(), m.turn_id.clone()));
                        }
                    }
                }
            }
            out
        };
        let n = orphans.len();
        for (id, name, tid) in orphans {
            self.append_message(
                s,
                Message {
                    id: new_id("msg"),
                    role: Role::Tool,
                    parts: vec![Part::ToolResult { id, name, output: why.to_string(), is_error: true }],
                    ts: now_ms(),
                    turn_id: tid,
                    kind: None,
                    keep_from: None,
                },
            );
        }
        n
    }

    /// `deny_code` is an out-parameter rather than a second return value: the decision itself has a
    /// dozen return sites, and the only thing worth carrying is the one refusal the permission layer
    /// produced. Carrying the value from the match that knows it is what keeps the row's code from
    /// being recovered out of the sentence afterwards.
    fn decide(&self, s: &Arc<Session>, call: &ToolCall, ctx: &ToolContext, mode: Mode, cancel: &Cancel, turn_id: &str, deny_code: &mut Option<&'static str>) -> Decision {
        let tools = &self.0.cfg.tools;
        // PreToolUse hooks run in every mode (no admission gate); plan mode only tells them to stay read-only.
        if let Some(r) = self.hook(s, &HookEvent::PreToolUse { call: call.clone() }, mode).block {
            return Decision::Deny(format!("blocked by hook: {r}"));
        }
        if s.constrained.load(Ordering::SeqCst) && tools.is_mutating(call) {
            return Decision::Deny("circuit breaker: read-only until the user or orchestrator signs off (breaker/signoff)".into());
        }
        let plan = mode == Mode::Plan || s.meta.lock().unwrap_or_else(|e| e.into_inner()).plan_enabled;
        if plan && plan_blocks(tools.as_ref(), call) {
            return Decision::Deny("plan mode is read-only".into());
        }
        // leaving plan mode is the user's decision: always ask, whatever the mode, "always allow" memory or taint state
        let exit_plan = plan && call.name == "ExitPlanMode";
        let mut need = tools.permission(call, ctx);
        // taint rule: after untrusted content entered this turn, external-send tools always need approval
        // (yolo/twop never ask by design; the tainted flag is cleared when the next user turn starts).
        // Unattended automation runs get the rule in every mode: nobody is watching them.
        let unattended = s.unattended.lock().unwrap_or_else(|e| e.into_inner()).is_some();
        let mut forced_ask = false;
        if taint_forces_ask(tools.as_ref(), call, &need, s.tainted.load(Ordering::SeqCst), unattended, mode) {
            forced_ask = true;
            need = PermissionNeed::Ask {
                title: format!("Allow {} after reading untrusted content?", call.name),
                detail: "This turn read content from outside the workspace (web or MCP). Sending data out needs your approval.".into(),
                edit: false,
                dangerous: true,
            };
            s.allow.lock().unwrap_or_else(|e| e.into_inner()).remove(grant_key(&call.name));
        }
        // alwaysAsk tools (tools-lane contract `ToolRuntime::always_ask`): prompt even in yolo/twop, ignoring "always allow" memory
        let critical = if matches!(need, PermissionNeed::Deny(_)) { None } else { tools.critical_ask(call) };
        // the tool's own alwaysAsk flag can be lifted by the reference owner rule (resolved input proves it safe); the receipt
        // the tools layer demands for alwaysAsk tools is registered here because no prompt will produce it
        let tool_flag = !matches!(need, PermissionNeed::Deny(_)) && tools.always_ask_for(call);
        let exempt = tool_flag && critical.is_none() && !forced_ask && !exit_plan && tools.ask_exempt(call, ctx);
        if exempt {
            let sid = s.meta.lock().unwrap_or_else(|e| e.into_inner()).session_id.clone();
            tools.allow_for_session(&sid, &call.name, None);
        }
        let always = !matches!(need, PermissionNeed::Deny(_)) && ((tool_flag && !exempt) || critical.is_some());
        if always {
            if let PermissionNeed::Ask { dangerous, .. } = &mut need { *dangerous = true; forced_ask = true; }
            else if matches!(need, PermissionNeed::Allow) {
                forced_ask = true;
                let detail = match &critical { Some(r) => format!("{r}\n{}", call.input), None => call.input.to_string() };
                need = PermissionNeed::Ask { title: format!("Allow {}?", call.name), detail, edit: false, dangerous: true };
            }
            s.allow.lock().unwrap_or_else(|e| e.into_inner()).remove(grant_key(&call.name));
        }
        if exempt && !matches!(need, PermissionNeed::Deny(_)) {
            return Decision::Allow(None);
        }
        match need {
            PermissionNeed::Allow if exit_plan => self.ask_host(s, call, "Approve plan", &call.input.to_string(), false, cancel, turn_id, None, deny_code),
            PermissionNeed::Allow => Decision::Allow(None),
            PermissionNeed::Deny(r) => Decision::Deny(r),
            PermissionNeed::Ask { title, detail, edit, dangerous } => {
                let deny_key = {
                    use std::hash::{Hash, Hasher};
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    call.name.hash(&mut h);
                    call.input.to_string().hash(&mut h);
                    h.finish()
                };
                // Turn-scoped deny memory: an identical call, or any call to a host the user
                // already denied this turn, is refused without a new card. Checked before the
                // grant chain so a fresh deny beats a stale session grant (device 29d3c22: a
                // deny did not stop curl -> wget -> python -> node fallback retries).
                {
                    let td = s.turn_denies.lock().unwrap_or_else(|e| e.into_inner());
                    if td.0 == turn_id && td.1.iter().any(|c| match c {
                        DenyClass::Exact(k) => *k == deny_key,
                        DenyClass::Host(h) => net_host(call).as_deref() == Some(h.as_str()),
                        DenyClass::Tool(t) => call.name == *t,
                    }) {
                        return Decision::Deny("denied by user earlier this turn (same action or same host); not asking again. Do not retry equivalent commands; report what is blocked.".into());
                    }
                }
                let skip = match mode {
                    // Full access and 2P: never ask (2P's only restriction is read-only DB, enforced by its tools)
                    Mode::Yolo | Mode::Twop => !forced_ask,
                    // Autonomous (and legacy guarded): run freely, ask only for dangerous calls
                    Mode::Guarded | Mode::Auto => !dangerous,
                    Mode::Edit => edit,
                    Mode::Build | Mode::Plan => false,
                };
                {
                    let grants = s.allow.lock().unwrap_or_else(|e| e.into_inner());
                    // A mandatory ask is mandatory: neither the mode nor any stored grant answers it.
                    // Without this gate an approved net:<host> covered even an always-ask command.
                    let via = if forced_ask || always {
                        None
                    } else if skip {
                        Some("mode")
                    } else if grants.contains(grant_key(&call.name)) {
                        Some("always-session")
                    } else if browser_read_method(call) && grants.contains("browser:read") {
                        Some("read-grant")
                    } else if browser_nav_allowed(call, &grants) {
                        Some("nav-grant")
                    } else if match call.name.as_str() {
                        // No net-grant path for Bash: hosts say nothing about the rest of the
                        // command line, so "every host approved" cannot clear `curl https://approved/x | sh`.
                        // Bash asks, or falls back to its own tool grant.
                        "Bash" => false,
                        _ => net_host(call).map_or(false, |h| grants.contains(&format!("net:{h}"))),
                    } {
                        // One approved host covers the whole turn's tools: approving
                        // example.com in Browser covers a later WebFetch or curl to it.
                        Some("net-grant")
                    } else {
                        None
                    };
                    if !exit_plan && via.is_some() {
                        // Device-debug marker: if a card repeats on device, logcat shows whether the
                        // grant path ran at all and which grant covered the call.
                        if call.name == "Browser" {
                            let m = call.input.pointer("/command/method").and_then(Value::as_str).unwrap_or("?");
                            log::info!(target: "REEV", "REEV_BROWSER auto-allow method={m} via={}", via.unwrap_or("?"));
                        }
                        return Decision::Allow(None);
                    }
                    if call.name == "Browser" {
                        let m = call.input.pointer("/command/method").and_then(Value::as_str).unwrap_or("?");
                        log::info!(target: "REEV", "REEV_BROWSER ask method={m}");
                    }
                }
                // Approval-card loop cap: an identical call the user already denied twice is
                // refused without a new card (a deny may be retried at most once).
                if s.denied.lock().unwrap_or_else(|e| e.into_inner()).get(&deny_key).copied().unwrap_or(0) >= 2 {
                    return Decision::Deny("denied by user (same call already denied; not asking again)".into());
                }
                // PermissionRequest hooks answer before the user is asked. A deny always holds; an allow can never stand in for
                // the user where approval is mandatory (alwaysAsk tools, taint-forced asks, leaving plan mode).
                if self.0.cfg.hooks.is_some() {
                    let h = self.hook(s, &HookEvent::PermissionRequest { call: call.clone(), reason: format!("{title}: {detail}") }, mode);
                    match h.permission {
                        Some(PermissionHookDecision::Deny(r)) => return Decision::Deny(format!("denied by PermissionRequest hook: {r}")),
                        Some(PermissionHookDecision::Allow { updated_input }) if !(exit_plan || forced_ask || always) => {
                            return match updated_input {
                                Some(v) => Decision::AllowModified(v),
                                None => Decision::Allow(None),
                            };
                        }
                        _ => {}
                    }
                }
                // tool-owned preview: may enrich the prompt, or (only where approval is not mandatory) narrow the ask to a pass
                let pv = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tools.approval_preview_ctx(call, ctx))).ok().flatten();
                if let Some(pv) = &pv {
                    if pv.proceed && !(exit_plan || forced_ask || always) {
                        return Decision::Allow(None);
                    }
                }
                let d = self.ask_host(s, call, &title, &detail, dangerous, cancel, turn_id, pv.as_ref(), deny_code);
                if always && matches!(d, Decision::Allow(_)) {
                    let sid = s.meta.lock().unwrap_or_else(|e| e.into_inner()).session_id.clone();
                    tools.allow_for_session(&sid, &call.name, None);
                }
                // Browser approvals chain (approval once per session or domain): one approved read
                // covers later reads; approving a page change implies reads (the user sent the agent
                // to that page) and navigations chain per origin.
                if matches!(d, Decision::Allow(_)) {
                    let mut grants = s.allow.lock().unwrap_or_else(|e| e.into_inner());
                    if call.name == "Browser" {
                        grants.insert("browser:read".to_string());
                        if let Some(g) = browser_nav_grant(call) {
                            log::info!(target: "REEV", "REEV_BROWSER granted {g}");
                            grants.insert(g);
                        }
                    }
                    // Approving a network call approves its host for the session across tools.
                    for h in net_hosts_all(call) {
                        grants.insert(format!("net:{h}"));
                    }
                }
                if matches!(&d, Decision::Deny(r) if r == "denied by user") {
                    *s.denied.lock().unwrap_or_else(|e| e.into_inner()).entry(deny_key).or_insert(0) += 1;
                    let mut td = s.turn_denies.lock().unwrap_or_else(|e| e.into_inner());
                    if td.0 != turn_id {
                        *td = (turn_id.to_string(), vec![]);
                    }
                    let deny_count = td.1.iter().filter(|c| matches!(c, DenyClass::Exact(_))).count() + 1;
                    td.1.push(DenyClass::Exact(deny_key));
                    for h in net_hosts_all(call) {
                        if !td.1.contains(&DenyClass::Host(h.clone())) {
                            td.1.push(DenyClass::Host(h));
                        }
                    }
                    // A denied Browser command covers the whole tool for the turn: newTab has no
                    // URL, so host classes alone cannot stop the navigate retry after it.
                    if call.name == "Browser" && !td.1.contains(&DenyClass::Tool("Browser".into())) {
                        td.1.push(DenyClass::Tool("Browser".into()));
                    }
                    drop(td);
                    // The model sees the reason in the tool result, so it must say what to do next.
                    return if deny_count >= 2 {
                        *s.abort_turn.lock().unwrap_or_else(|e| e.into_inner()) = Some(turn_id.to_string());
                        Decision::Deny("denied by user (2nd deny this turn); the turn was stopped. Do not retry.".into())
                    } else {
                        Decision::Deny("denied by user. Do not retry this action or an equivalent one (same host or same command) this turn; report what is blocked and ask how to proceed.".into())
                    };
                }
                d
            }
        }
    }

    fn hook(&self, s: &Arc<Session>, ev: &HookEvent, mode: Mode) -> HookOutcome {
        let Some(h) = &self.0.cfg.hooks else { return HookOutcome::default() };
        let (sid, cwd) = {
            let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            (m.session_id.clone(), m.cwd.clone())
        };
        let plan = mode == Mode::Plan || s.meta.lock().unwrap_or_else(|e| e.into_inner()).plan_enabled;
        let started = now_ms();
        let out = h.run(ev, mode, plan, &sid, &cwd);
        let ended = now_ms();
        self.telemetry(&sid, json!({"kind": "hookInvocation", "hookInvocationId": new_id("hook"), "hookEventName": hook_event_name(ev), "state": "completed",
            "startedAt": started, "endedAt": ended, "durationMs": ended - started, "blocked": out.block.is_some(), "hasContext": out.context.is_some(),
            "anchorToolCallId": match ev { HookEvent::PreToolUse { call } | HookEvent::PostToolUse { call, .. } | HookEvent::PostToolUseFailure { call, .. } | HookEvent::PermissionRequest { call, .. } => json!(call.id), _ => Value::Null }}));
        if out.block.is_some() || out.context.is_some() {
            self.emit(s, "hook.result", json!({"blocked": out.block, "hasContext": out.context.is_some()}));
        }
        out
    }

        fn ask_host(&self, s: &Arc<Session>, call: &ToolCall, title: &str, detail: &str, dangerous: bool, cancel: &Cancel, turn_id: &str, pv: Option<&crate::ApprovalPreview>, deny_code: &mut Option<&'static str>) -> Decision {
        let host = self.0.host.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let unattended = s.unattended.lock().unwrap_or_else(|e| e.into_inner()).is_some();
        if host.is_none() && !unattended {
            return Decision::Deny("no host available to approve".into());
        }
        let mode0 = s.meta.lock().unwrap_or_else(|e| e.into_inner()).mode;
        self.hook(s, &HookEvent::Notification { message: format!("{} needs permission: {title}", call.name) }, mode0);
        let sid = s.meta.lock().unwrap_or_else(|e| e.into_inner()).session_id.clone();
        let rid = perm_id();
        let (tx, rx) = channel();
        self.0.pending.lock().unwrap_or_else(|e| e.into_inner()).insert(rid.clone(), tx);
        s.pending_perms.lock().unwrap_or_else(|e| e.into_inner()).push(rid.clone());
        *s.status.lock().unwrap_or_else(|e| e.into_inner()) = Status::WaitingPermission;
        self.set_phase_loose(s, TurnPhase::AwaitingPermission);
        // CLI `ZCodePermissionRequestParams` (strict): host answers with the chosen option's `response`.
        let no_always = pv.map_or(false, |p| p.no_always_allow);
        // The chosen option's `response` is what a shell echoes back verbatim; embedding the
        // `optionId` in it keeps the session scope attached when the client only returns the
        // response object (an Android client did exactly that, so "always allow" never stuck).
        let mut options = vec![json!({"optionId": "allow_once", "kind": "allow_once", "name": "Allow once", "response": {"decision": "allow", "reason": "Approved once", "optionId": "allow_once"}})];
        if !no_always {
            options.push(json!({"optionId": "allow_session", "kind": "allow_always", "name": "Always allow in this session", "description": "Do not ask again for this tool in this session", "response": {"decision": "allow", "reason": "Approved for this session", "optionId": "allow_session"}}));
        }
        options.push(json!({"optionId": "deny", "kind": "deny", "name": "Deny", "response": {"decision": "deny", "reason": "Denied by user", "optionId": "deny"}}));
        let mut params = json!({"requestId": rid, "sessionId": sid, "turnId": turn_id, "toolCallId": call.id, "toolName": call.name, "input": call.input,
            "reason": if detail.is_empty() { title.to_string() } else { format!("{title}: {detail}") },
            "riskLevel": if dangerous { "high" } else { "medium" },
            "options": options});
        let display = pv.and_then(|p| p.display.clone());
        if let Some(d) = &display {
            params["display"] = d.clone();
        }
        let mut ev = json!({"requestId": rid, "toolCallId": call.id, "toolName": call.name, "title": title, "detail": detail,
            "riskLevel": if dangerous { "high" } else { "medium" }});
        if let Some(d) = display {
            ev["display"] = d;
        }
        if no_always {
            ev["optionsPolicy"] = json!("no-always-allow");
        }
        self.emit(s, "permission.requested", ev);
        if let Some(host) = host {
            host(Value::String(rid.clone()), "interaction/requestPermission", params);
        }
        if unattended {
            let what: String = format!("{}: {}", call.name, if detail.is_empty() { title } else { detail }).chars().take(200).collect();
            let l = self.0.unattended_listener.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if let Some(l) = l {
                l(&sid, &what);
            }
        }
        let started = std::time::Instant::now();
        // A prompt nobody answers (app backgrounded, the notification left untouched) must not pin
        // the turn forever: on timeout the request is denied with reason "no answer". A respond()
        // arriving after the removal below is a silent no-op by design - a late "always allow" must
        // never grant retroactively.
        // Read once per prompt, not once per poll: a wait costs one settings read however long it
        // lasts, and a change made during a wait applies to the next prompt.
        let limit = self.0.cfg.permission_timeout_now();
        let mut timed_out = false;
        let result = loop {
            match rx.recv_timeout(Duration::from_millis(50)) {
                Ok(r) => break Some(r),
                Err(RecvTimeoutError::Timeout) => {
                    if cancel.load(Ordering::SeqCst) {
                        break None;
                    }
                    if let Some(t) = limit {
                        if started.elapsed() > t {
                            timed_out = true;
                            break None;
                        }
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break None,
            }
        };
        self.0.pending.lock().unwrap_or_else(|e| e.into_inner()).remove(&rid);
        s.pending_perms.lock().unwrap_or_else(|e| e.into_inner()).retain(|x| *x != rid);
        *s.status.lock().unwrap_or_else(|e| e.into_inner()) = Status::Running;
        self.set_phase_loose(s, TurnPhase::ExecutingTools);
        let (dec, label) = match result {
            Some(Ok(v)) => {
                // Tolerate the shapes shells answer with: the bare response object, the option
                // wrapper {"optionId": ..., "response": {...}}, or a decision under any of the
                // known keys. An optionId alone must never fall through to a deny.
                let inner = v.get("response").filter(|r| r.is_object()).unwrap_or(&v);
                let oid = inner
                    .get("optionId")
                    .or_else(|| v.get("optionId"))
                    .and_then(Value::as_str);
                let d = inner
                    .get("decision")
                    .or_else(|| inner.get("outcome"))
                    .or_else(|| v.get("decision"))
                    .or_else(|| v.get("outcome"))
                    .and_then(Value::as_str)
                    .unwrap_or_else(|| oid.unwrap_or("deny"));
                let always = matches!(oid, Some("allow_session") | Some("allow_always") | Some("allowAlways") | Some("always"))
                    || matches!(d, "allowAlways" | "always" | "allow_always")
                    || v.get("permissionUpdates").and_then(Value::as_array).map_or(false, |a| !a.is_empty());
                // Confirmation-window content (zcode `onRespond` content): an optional settings
                // map the shell attached to the answer; forwarded on Allow to the tool's
                // applyInputAdjustments. Objects only - a malformed content is dropped, not denied.
                let content = inner
                    .get("content")
                    .or_else(|| v.get("content"))
                    .cloned()
                    .filter(|c| c.is_object());
                match if always && matches!(d, "allow" | "allow_session" | "allow_always" | "allowOnce") { "allowAlways" } else { d } {
                    "allow" | "allowOnce" | "approved" | "selected" | "allow_once" => (Decision::Allow(content.clone()), "allow"),
                    "allowAlways" | "always" | "allow_session" | "allow_always" => {
                        s.allow.lock().unwrap_or_else(|e| e.into_inner()).insert(grant_key(&call.name).to_string());
                        (Decision::Allow(content), "allowAlways")
                    }
                    _ => { *deny_code = Some(DenyReason::UserDenied.code()); (Decision::Deny(DenyReason::UserDenied.sentence().into()), "deny") }
                }
            }
            Some(Err((_, m))) => (Decision::Deny(m), "deny"),
            None if timed_out => { *deny_code = Some(DenyReason::TimedOut.code()); (Decision::Deny(DenyReason::TimedOut.sentence().into()), "deny") }
            None => { *deny_code = Some(DenyReason::Cancelled.code()); (Decision::Deny(DenyReason::Cancelled.sentence().into()), "cancelled") }
        };
        let mut resolved = json!({"requestId": rid, "toolCallId": call.id, "decision": label});
        if timed_out {
            resolved["reason"] = json!("no answer");
        }
        self.emit(s, "permission.resolved", resolved);
        dec
    }

    /// The colour a subagent profile was given in settings, stamped onto the Agent call's own input.
    /// The input is the half of a tool call the transcript keeps and re-reads on reload, so a card that
    /// reads the colour from here paints it on a live run and after a reload alike; a card reading the
    /// result's meta would look right until the session was reopened. A profile with no colour stamps
    /// nothing, which leaves the card on the name hash it has always used.
    fn stamp_subagent_color(&self, cwd: &str, call: &mut ToolCall) {
        let Some(resolve) = self.0.cfg.subagent_color.clone() else { return };
        if !matches!(call.name.as_str(), "Agent" | "Task") {
            return;
        }
        let Some(input) = call.input.as_object_mut() else { return };
        // A colour already on the call is the model's own or an earlier stamp: never overwritten.
        if input.contains_key("color") {
            return;
        }
        let name = input
            .get("subagent_type")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("general-purpose")
            .to_string();
        if let Some(color) = resolve(cwd, &name) {
            input.insert("color".into(), json!(color));
        }
    }

    /// Child sessions: created with `parent_session_id`, run as a normal turn on a worker thread, and
    /// stopped together with the parent turn. Depth is capped (a child cannot spawn grandchildren).
    fn subagent_broker(&self, s: &Arc<Session>, cancel: &Cancel) -> SubagentBroker {
        let (eng, parent, cancel) = (self.clone(), s.clone(), cancel.clone());
        SubagentBroker(Arc::new(move |req| {
            if let Some(port) = eng.0.cfg.subagent_runs.clone() {
                return eng.run_policy_subagent(&parent, &cancel, &port, &req, None);
            }
            eng.run_plain_subagent(&parent, &cancel, &req, None)
        }))
    }

    /// Plain (no policy port) child run. `started` receives `(childSessionId, "")` once the child exists.
    pub(crate) fn run_plain_subagent(&self, parent: &Arc<Session>, cancel: &Cancel, req: &SubagentRequest, started: Option<&dyn Fn(&str, &str)>) -> Result<String, String> {
        let pm = parent.meta.lock().unwrap_or_else(|e| e.into_inner()).clone();
        // Gate on what the session IS, not on whether it has a parent: lineage was a proxy for kind, and it read
        // every fork as a child. A Subagent and a WorkflowActor still cannot spawn; a fork can - the reference
        // builds a fork a real subagent port and lets it spawn, and its child is a subagent_child with the port
        // off, so depth is 1 from any root and a fork does not reset it.
        //
        // Two notes for whoever changes this next. `!= Main` frees a fork only because a fork is stamped Main:
        // give forks a kind of their own and this refuses them, which the reference does not. And the reference's
        // own test is `kind == Subagent`, so this is stricter than the reference for a WorkflowActor - it refuses
        // that one through the tool allowlist instead. That last part is the parity lane's inference, not its
        // measurement.
        if pm.kind() != SessionKind::Main {
            return Err("subagents cannot spawn subagents".into());
        }
        let title = if req.description.is_empty() { req.agent_type.clone() } else { req.description.clone() };
        let _slot = self.acquire_child_slot(cancel)?;
        let v = self
            .create_session_ex(&pm.cwd, pm.model.clone(), pm.model_selection.clone(), pm.workspace.clone(), Some(pm.mode), pm.thought_level.clone(), Some(title), None, Some(pm.session_id.clone()))
            .map_err(|e| e.message)?;
        let cid = v["sessionId"].as_str().or_else(|| v.pointer("/session/sessionId").and_then(Value::as_str)).ok_or("no child id")?.to_string();
        let child = self.get(&cid).map_err(|e| e.message)?;
        child.meta.lock().unwrap_or_else(|e| e.into_inner()).plan_enabled = pm.plan_enabled;
        self.emit_subagent(parent, "subagent.started", json!({"childSessionId": cid, "agentType": req.agent_type, "description": req.description, "parentToolCallId": req.parent_tool_call_id}));
        if let Some(f) = started {
            f(&cid, "");
        }
        let inherit = parent.turn_exec.lock().unwrap_or_else(|e| e.into_inner()).clone().filter(|x| x.subagents_inherit());
        self.send_item(&cid, &req.prompt, None, inherit).map_err(|e| e.message)?;
        let mut w = subwatch::ChildWatch::new();
        let deadline_ms = self.0.cfg.subagent_limits.deadline_ms;
        let started_ms = now_ms();
        loop {
            // Checked before the idle wait: an expired deadline must end the run now, not after the next
            // poll. The step and token limits cannot see a child that is blocked on a socket.
            if let Some(d) = deadline_ms {
                if now_ms().saturating_sub(started_ms) >= d {
                    let _ = self.stop(&cid, true);
                    self.wait_idle(&cid, Duration::from_secs(5));
                    let out = self.child_result(&child);
                    self.emit_subagent(parent, "subagent.finished", json!({"childSessionId": cid, "ok": false, "timedOut": true, "reason": "deadline", "usage": self.child_finished_usage(&child, &w)}));
                    return Err(format!("fault.agent.subagentDeadline: the subagent ran longer than {}s and was stopped; partial output: {out}", d / 1000));
                }
            }
            if self.wait_idle(&cid, Duration::from_millis(50)) {
                break;
            }
            if cancel.load(Ordering::SeqCst) {
                let _ = self.stop(&cid, true);
                self.wait_idle(&cid, Duration::from_secs(5));
                self.emit_subagent(parent, "subagent.finished", json!({"childSessionId": cid, "ok": false, "usage": self.child_finished_usage(&child, &w)}));
                return Err("interrupted".into());
            }
            match self.watch_child(parent, &child, &cid, &mut w) {
                subwatch::Watch::Ok => {}
                subwatch::Watch::UserCancelled => {
                    let _ = self.stop(&cid, true);
                    self.wait_idle(&cid, Duration::from_secs(5));
                    self.emit_subagent(parent, "subagent.finished", json!({"childSessionId": cid, "ok": false, "cancelled": true, "usage": self.child_finished_usage(&child, &w)}));
                    return Err("cancelled by user".into());
                }
                subwatch::Watch::Limit(why) => {
                    let _ = self.stop(&cid, true);
                    self.wait_idle(&cid, Duration::from_secs(5));
                    let out = self.child_result(&child);
                    self.emit_subagent(parent, "subagent.finished", json!({"childSessionId": cid, "ok": false, "stopped": true, "reason": why, "usage": self.child_finished_usage(&child, &w)}));
                    return Err(format!("subagent stopped: {why}; partial output: {out}"));
                }
            }
        }
        let out = self.child_result(&child);
        self.emit_subagent(parent, "subagent.finished", json!({"childSessionId": cid, "ok": true, "usage": self.child_finished_usage(&child, &w)}));
        self.hook(parent, &HookEvent::SubagentStop { description: req.description.clone() }, pm.mode);
        Ok(out)
    }

    /// Broker for `interaction/requestUserInput`: emits userInput.requested, asks the host, blocks the
    /// calling tool until answered (or the turn is interrupted), then emits userInput.resolved.
    fn input_broker(&self, s: &Arc<Session>, cancel: &Cancel, turn_id: &str) -> Option<InputBroker> {
        self.0.host.lock().unwrap_or_else(|e| e.into_inner()).as_ref()?;
        let (eng, sess, cancel, turn) = (self.clone(), s.clone(), cancel.clone(), turn_id.to_string());
        Some(InputBroker(Arc::new(move |req| eng.request_user_input(&sess, &cancel, &turn, req))))
    }

    fn request_user_input(&self, s: &Arc<Session>, cancel: &Cancel, turn_id: &str, req: UserInputRequest) -> UserInputResponse {
        let cancelled = |why: &str| UserInputResponse { action: "cancel".into(), content: None, reason: Some(why.into()) };
        let Some(host) = self.0.host.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return cancelled("no host available") };
        let sid = s.meta.lock().unwrap_or_else(|e| e.into_inner()).session_id.clone();
        let rid = input_id();
        let (tx, rx) = channel();
        self.0.pending.lock().unwrap_or_else(|e| e.into_inner()).insert(rid.clone(), tx);
        *s.status.lock().unwrap_or_else(|e| e.into_inner()) = Status::WaitingPermission;
        let mut params = json!({"requestId": rid, "sessionId": sid, "turnId": turn_id, "prompt": req.prompt});
        if let Some(t) = &req.tool_call_id {
            params["toolCallId"] = json!(t);
        }
        if let Some(t) = &req.tool_name {
            params["toolName"] = json!(t);
        }
        if let Some(q) = &req.questions {
            params["questions"] = q.clone();
        }
        // A question is governed by its own clocks, never by the permission timeout: the reference's
        // eligibility test is questions-only, and its deadline answers with an empty answer set instead of
        // cancelling, so the turn still cannot be pinned while the switch is on. With the switch off there is
        // no timeout at all - the question waits until it is answered or the turn is interrupted, which is what
        // the setting says it does.
        let slot = self.0.cfg.auto_resolution.register(&sid, &rid);
        // The clock the app has to draw. It is created before the request goes out, so this is the one
        // moment the app can learn when the ring starts (visibleAt) and when it runs out (deadlineAt);
        // without it the badge has no deadline to ring against and isSnoozed reads a field nothing sends.
        let mut asked = json!({"requestId": rid, "prompt": req.prompt, "questions": req.questions});
        if let Some(st) = slot.snapshot() {
            asked["autoResolution"] = st.to_json();
        }
        self.emit(s, "userInput.requested", asked);
        host(Value::String(rid.clone()), "interaction/requestUserInput", params);
        let mut auto_resolved = false;
        let result = loop {
            match rx.recv_timeout(Duration::from_millis(50)) {
                Ok(r) => break Some(r),
                Err(RecvTimeoutError::Timeout) => {
                    if cancel.load(Ordering::SeqCst) {
                        break None;
                    }
                    let now = crate::auto_resolution::now_ms();
                    let before = slot.snapshot().map(|x| x.phase);
                    if let Some(st) = slot.advance(now) {
                        if Some(st.phase) != before {
                            self.0.cfg.auto_resolution.publish(&rid);
                        }
                    }
                    if slot.is_due(now) {
                        auto_resolved = true;
                        break Some(Ok(json!({"action": "accept", "content": {"answers": {}}})));
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break None,
            }
        };
        self.0.cfg.auto_resolution.unregister(&sid, &rid);
        self.0.pending.lock().unwrap_or_else(|e| e.into_inner()).remove(&rid);
        {
            let mut st = s.status.lock().unwrap_or_else(|e| e.into_inner());
            if *st == Status::WaitingPermission {
                *st = Status::Running;
            }
        }
        let resp = match result {
            Some(Ok(v)) => UserInputResponse {
                action: v.get("action").and_then(Value::as_str).unwrap_or("cancel").to_string(),
                content: v.get("content").cloned(),
                reason: v.get("reason").and_then(Value::as_str).map(String::from),
            },
            Some(Err((_, m))) => cancelled(&m),
            None => cancelled("interrupted"),
        };
        let mut resolved = json!({"requestId": rid, "value": resp.content, "action": resp.action, "cancelled": resp.action != "accept"});
        if let Some(r) = &resp.reason {
            resolved["reason"] = json!(r);
        }
        if auto_resolved {
            // The existing `reason` field, not a new one: the app already shows it for the cancelled cases, and
            // an answer nobody gave must not read as one somebody gave.
            resolved["reason"] = json!("auto-resolution");
        }
        self.emit(s, "userInput.resolved", resolved);
        resp
    }

    // ---------- compaction ----------

    /// `session/compact`: summarize older history with the model; recent turns stay verbatim.
    /// The turn lock of a session that is not running a turn. A turn that just ended may still hold it for its
    /// tail (events, status), so retry briefly while nothing is queued as running; None = really busy.
    fn idle_turn_lock(s: &Arc<Session>) -> Option<std::sync::MutexGuard<'_, ()>> {
        for _ in 0..100 {
            match s.turn_lock.try_lock() {
                Ok(g) => return Some(g),
                Err(std::sync::TryLockError::Poisoned(p)) => return Some(p.into_inner()),
                Err(std::sync::TryLockError::WouldBlock) => {
                    if s.queue.lock().unwrap_or_else(|e| e.into_inner()).running {
                        return None;
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
        }
        None
    }

    pub fn compact(&self, id: &str) -> Result<Value, RpcError> {
        self.compact_with(id, None)
    }

    /// Manual compaction with optional caller focus instructions (Claude Code / pi style `/compact <focus>`).
    /// The focus text only extends the final summary request (cache prefix untouched), is capped, and is not stored.
    pub fn compact_with(&self, id: &str, instructions: Option<&str>) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        if s.queue.lock().unwrap_or_else(|e| e.into_inner()).running {
            return Err(RpcError::new(RpcError::BUSY, "a turn is running"));
        }
        // One compaction at a time, and no turn starts under it: hold the turn lock for the whole rewrite.
        let _tl = Self::idle_turn_lock(&s).ok_or_else(|| RpcError::new(RpcError::BUSY, "a turn or another compaction is running"))?;
        if s.queue.lock().unwrap_or_else(|e| e.into_inner()).running {
            return Err(RpcError::new(RpcError::BUSY, "a turn is running"));
        }
        let cancel: Cancel = Arc::new(AtomicBool::new(false));
        self.emit(&s, "compact.started", json!({"reason": "manual"}));
        match self.compact_core_i(&s, &cancel, None, instructions) {
            Ok(v) => {
                let after = v.get("estimatedTokensAfter").and_then(Value::as_u64).unwrap_or(0);
                self.emit(&s, "compact.completed", v.clone());
                self.emit_context_estimate(&s, after);
                Ok(v)
            }
            Err(m) => {
                self.emit(&s, "compact.failed", json!({"message": m}));
                Err(RpcError::new(RpcError::INTERNAL, m))
            }
        }
    }

    /// The one resolver for "how big is this session's window": the live model first (a mid-session
    /// switch reports the new window, not the build-time one), then the configured default, and None
    /// when neither knows. None is a real answer rather than a zero: the badge draws no arc and the
    /// popup prints no percentage, because a share of a window nobody knows is a fabricated number.
    /// Compaction is the one caller that has to act on something, and it names its own fallback where
    /// it uses one.
    pub(crate) fn live_context_window(&self, s: &Arc<Session>) -> Option<u64> {
        let meta = MetaLite::of(s);
        self.0.cfg.model.context_window(meta.model.as_deref(), meta.model_selection.as_ref())
            .or_else(|| self.0.cfg.context_window.map(|w| w as u64))
    }

    /// The whole request as three numbers: the model view, the system prompt and the tool schemas.
    ///
    /// All three are sent on every request and fill the same window, so the compaction trigger, the
    /// popup's headline and the popup's rows are built from this one split. Before this, the trigger
    /// and the headline counted the messages only while the popup drew system and tools as rows,
    /// which is how a number and the rows under it came to disagree.
    pub(crate) fn request_parts(&self, s: &Arc<Session>, view: &[Message]) -> (usize, usize, usize) {
        let msgs = estimate_tokens(view);
        let system = self.system_for(s).map(|x| reev_context::est_tokens(&x)).unwrap_or(0);
        let tools = s.tool_snapshot.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default();
        let tools_tok = serde_json::to_string(&tools.iter().map(|t| json!({"name": t.name, "description": t.description, "input_schema": t.input_schema})).collect::<Vec<_>>())
            .map(|x| reev_context::est_tokens(&x))
            .unwrap_or(0);
        (msgs, system, tools_tok)
    }

    /// After a compaction the view has been rewritten, so the fill the provider last billed describes a
    /// context that no longer exists. Publish the engine's own estimate of the rewritten view on the same
    /// key the badge reads, tagged `estimate` so nothing downstream can mistake it for a provider count.
    /// The next provider usage event replaces it, which is the only thing that should.
    fn emit_context_estimate(&self, s: &Arc<Session>, after: u64) {
        self.emit(s, "context.estimate", json!({
            "usedTokens": after,
            "maxTokens": self.live_context_window(s).unwrap_or(0),
            "source": "estimate",
        }));
    }

    /// Split of the context estimate. `estimatedTokens` is EXACTLY what the compaction trigger compares:
    /// the model view plus the system prompt and the tool schemas, which are sent on every request and
    /// fill the same window. The provider's own count, when there is one, rides beside it as
    /// `providerTokens` - it measures what was billed, not what is there now.
    pub fn context_breakdown(&self, id: &str) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        let view = self.view_arc(&s);
        // The summary and instruction blocks are drawn as their own rows; the rest of the view is the
        // `messages` row. Both halves come from the whole-view estimate the trigger uses, so the rows add
        // up to exactly the number the trigger compares, not to a per-message sum a few tokens off it.
        let (mut summary, mut instr) = (0usize, 0usize);
        for m in view.iter() {
            let n = estimate_tokens(std::slice::from_ref(m));
            match m.kind.as_deref() {
                Some("compactSummary") => summary += n,
                Some("instructionsNested") | Some("sharedContext") | Some("skillsLive") | Some("hookContext") | Some("historyContext") | Some("agentListing") => instr += n,
                _ => {}
            }
        }
        let (view_tok, system, tools_tok) = self.request_parts(&s, &view);
        let msgs = view_tok.saturating_sub(summary + instr);
        // The headline is the whole request: the rows below decompose it, so it is their sum.
        let est = msgs + summary + instr + system + tools_tok;
        // The provider's own count, when it has one, rides as its own line rather than as the headline:
        // it measures a different thing (what was billed last time) and cannot be forced to agree with
        // an estimate without lying about one of them.
        let provider = s.meta.lock().unwrap_or_else(|e| e.into_inner()).usage.input_tokens;
        // The popup answers "how full is the context", and it may only print a share of a window that is
        // known. The badge refuses to invent a denominator when the host cannot resolve one; the popup
        // inherits that refusal rather than resolving 200k and printing a share of it. Compaction still
        // has to act on a number, so the threshold it reports keeps its fallback, named here.
        let win = self.live_context_window(&s).map(|w| w as usize);
        let thr = crate::compact_prompt::auto_compact_threshold(win.unwrap_or(DEFAULT_WINDOW), None, Some(self.0.cfg.compact_threshold_pct));
        Ok(json!({
            "estimatedTokens": est, "contextWindow": win.unwrap_or(0),
            "usedPct": win.filter(|w| *w > 0).map(|w| est * 100 / w),
            "compactThresholdPct": self.0.cfg.compact_threshold_pct, "compactAtTokens": thr,
            "breakdown": {"summary": summary, "memoryInstructions": instr, "messages": msgs, "system": system, "tools": tools_tok},
            "providerTokens": if provider > 0 { json!(provider) } else { Value::Null },
            "countedInEstimate": ["summary", "memoryInstructions", "messages", "system", "tools"],
            "outsideEstimate": [], "messageCount": view.len(),
        }))
    }

    /// The context-menu breakdown riding the per-step `usage` event. Fixed source order
    /// (the shell sorts by its BREAKDOWN_SOURCE_ORDER, not by size); sources with no
    /// tokens are omitted rather than emitted as zero rows. `messages` and `skills` use
    /// the same estimator as the compaction trigger; prompts and schemas use it too, so this
    /// breakdown and `session/contextBreakdown` cannot report one block at two sizes. This engine has no
    /// separate meta-user-context or tool-prompt block, so those sources never appear.
    fn usage_breakdown(&self, s: &Arc<Session>) -> Vec<Value> {
        let view = self.view_arc(s);
        let (mut msgs, mut skills) = (0usize, 0usize);
        for m in view.iter() {
            let n = estimate_tokens(std::slice::from_ref(m));
            if m.kind.as_deref() == Some("skillsLive") {
                skills += n;
            } else {
                msgs += n;
            }
        }
        let system = self.system_for(s).map(|x| reev_context::est_tokens(&x)).unwrap_or(0);
        let tools = s.tool_snapshot.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default();
        let schema_tokens = |t: &crate::types::ToolSpec| {
            serde_json::to_string(&json!({"name": t.name, "description": t.description, "input_schema": t.input_schema}))
                .map(|x| reev_context::est_tokens(&x))
                .unwrap_or(0)
        };
        let (mut sys_tools, mut mcp_tools) = (0usize, 0usize);
        for t in &tools {
            if t.name.starts_with("mcp__") {
                mcp_tools += schema_tokens(t);
            } else {
                sys_tools += schema_tokens(t);
            }
        }
        let mut out = Vec::new();
        let mut push = |source: &str, tokens: usize| {
            if tokens > 0 {
                out.push(json!({"source": source, "tokens": tokens}));
            }
        };
        push("messages", msgs);
        push("system_prompt", system);
        push("skills", skills);
        push("system_tool_schemas", sys_tools);
        push("mcp_tool_schemas", mcp_tools);
        out
    }

    /// "Summarize from here": fold everything before the chosen user message into a summary and keep that
    /// message and everything after it verbatim. Same append-only rewrite as `compact`.
    pub fn compact_from(&self, id: &str, message_id: &str) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        let _tl = Self::idle_turn_lock(&s).ok_or_else(|| RpcError::new(RpcError::BUSY, "a turn or another compaction is running"))?;
        if s.queue.lock().unwrap_or_else(|e| e.into_inner()).running {
            return Err(RpcError::new(RpcError::BUSY, "a turn is running"));
        }
        {
            let view = model_view(&s.messages.lock().unwrap_or_else(|e| e.into_inner()));
            match view.iter().position(|m| m.id == message_id) {
                None => return Err(RpcError::invalid("messageId is not in the current model view")),
                Some(0) => return Err(RpcError::invalid("nothing before that message to summarize")),
                Some(i) if view[i].role != Role::User || view[i].kind.is_some() => return Err(RpcError::invalid("messageId must be a user message")),
                _ => {}
            }
        }
        let cancel: Cancel = Arc::new(AtomicBool::new(false));
        self.emit(&s, "compact.started", json!({"reason": "manual", "from": message_id}));
        match self.compact_core(&s, &cancel, Some(message_id)) {
            Ok(v) => {
                let after = v.get("estimatedTokensAfter").and_then(Value::as_u64).unwrap_or(0);
                self.emit(&s, "compact.completed", v.clone());
                self.emit_context_estimate(&s, after);
                Ok(v)
            }
            Err(m) => {
                self.emit(&s, "compact.failed", json!({"message": m}));
                Err(RpcError::new(RpcError::INTERNAL, m))
            }
        }
    }

    fn compact_inner(&self, s: &Arc<Session>, cancel: &Cancel) -> Result<Value, String> {
        self.brk(s, crate::breaker::Ev::CompactionStart);
        let r = self.compact_inner0(s, cancel);
        self.brk(s, crate::breaker::Ev::CompactionEnd);
        r
    }

    fn compact_inner0(&self, s: &Arc<Session>, cancel: &Cancel) -> Result<Value, String> {
        self.compact_core(s, cancel, None)
    }

    fn compact_core(&self, s: &Arc<Session>, cancel: &Cancel, upto: Option<&str>) -> Result<Value, String> {
        self.compact_core_i(s, cancel, upto, None)
    }

    fn compact_core_i(&self, s: &Arc<Session>, cancel: &Cancel, upto: Option<&str>, instructions: Option<&str>) -> Result<Value, String> {
        let trig = if s.queue.lock().unwrap_or_else(|e| e.into_inner()).running { "auto" } else { "manual" };
        let mode = s.meta.lock().unwrap_or_else(|e| e.into_inner()).mode;
        self.hook(s, &HookEvent::PreCompact { trigger: trig.into() }, mode);
        let view = model_view(&s.messages.lock().unwrap_or_else(|e| e.into_inner()));
        // keep the last N groups starting at a user message (never split a tool-call/result pair)
        let user_idx: Vec<usize> = view.iter().enumerate().filter(|(_, m)| m.role == Role::User && m.kind.is_none()).map(|(i, _)| i).collect();
        let keep_n = self.0.cfg.compact_keep_turns.max(1);
        let cut = match upto {
            Some(mid) => view.iter().position(|m| m.id == mid).filter(|i| *i > 0).ok_or("messageId is not in the current model view")?,
            None => {
                if user_idx.len() <= keep_n {
                    return Err("nothing to compact".into());
                }
                user_idx[user_idx.len() - keep_n]
            }
        };
        let (old, keep_from_id) = (&view[..cut], view[cut].id.clone());
        let mut msgs = old.to_vec();
        let focus = instructions.map(str::trim).filter(|f| !f.is_empty()).map(|f| f.chars().take(4000).collect::<String>());
        // Reference `buildCompactPrompt`: preamble + nine-section spec + focus block + trailer.
        // The instruction is not a user turn: mark it so history retrieval and the history index never
        // treat the (5 KB) compact prompt as something the user said.
        let mut cm = Message::user(&crate::compact_prompt::compact_prompt(focus.as_deref()), None);
        cm.kind = Some("compactPrompt".into());
        msgs.push(cm);
        let meta = s.meta.lock().unwrap_or_else(|e| e.into_inner()).clone();
        // Reuse the cached prefix: same frozen tool block, system, thinking level and model selection as the turn
        // requests; the summary instruction is the last user message and `toolChoice: none` forbids tool calls.
        let tools = s.tool_snapshot.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default();
        let req = ModelRequest { session_id: Some(meta.session_id.clone()), model: meta.model.clone(), model_selection: with_tool_choice_none(meta.model_selection.clone()), thought_level: meta.thought_level.clone(), system: self.system_for(s), messages: msgs.into(), tools };
        let mut summary = String::new();
        let mut usage = Usage::default();
        let t0 = now_ms();
        {
            let mut emit = |ev: ModelEvent| match ev {
                ModelEvent::Text(t) => summary.push_str(&t),
                ModelEvent::Usage(u) => usage.add(&u),
                _ => {}
            };
            self.0.cfg.model.stream(&req, cancel, &mut emit).map_err(|e| e.to_string())?;
        }
        s.last_req_ms.store(now_ms(), Ordering::SeqCst); // the call touched the provider cache
        let side_t = self.0.cfg.model.last_call_timings();
        self.with_recorder(s, |rec| {
            let sh = rec.hash_args(req.system.as_deref().unwrap_or(""));
            rec.request(&RequestRec { connect_ms: side_t.map(|t| t.0).unwrap_or(0), ttfb_ms: side_t.map(|t| t.1).unwrap_or(0), start_ms: t0, end_ms: now_ms(), model: req.model.clone().unwrap_or_default(), effort: String::new(), input_tokens: usage.input_tokens, cache_read_tokens: usage.cache_read_tokens, cache_creation_tokens: 0, output_tokens: usage.output_tokens, message_count: req.messages.len() as u32, tool_count: 0, tools_hash: 0, system_hash: sh, side_request: true });
        });
        // Reference `formatCompactSummary`: drop the analysis block, keep the summary (or the reply as written).
        let summary = crate::compact_prompt::format_compact_summary(&summary);
        if summary.is_empty() {
            return Err("empty summary".into());
        }
        let before = estimate_tokens(&view);
        let mut m = Message::user(&format!("[Conversation summary]\n{summary}"), None);
        m.kind = Some("compactSummary".into());
        m.keep_from = Some(keep_from_id.clone());
        // The boundary has to be nameable from the event log alone. Before this, `compact.completed`
        // carried counts and token estimates but not which message is the summary or which message
        // survived as the head, so a reader of events.jsonl could not tell which message rows were still
        // live after the rewrite, and a reader of messages.jsonl could not tell which events described
        // them. The two logs stay different on purpose (the event log is the append-only history and is
        // never rewritten; the message log is the current transcript), and these two ids are what let a
        // reader reconcile them instead of guessing from order.
        let summary_id = m.id.clone();
        self.append_message(s, m);
        let after = estimate_tokens(&model_view(&s.messages.lock().unwrap_or_else(|e| e.into_inner())));
        s.meta.lock().unwrap_or_else(|e| e.into_inner()).usage.add(&usage);
        self.persist_meta(s);
        Ok(json!({"compacted": true, "summarizedMessages": cut, "summaryId": summary_id, "keepFrom": keep_from_id, "estimatedTokensBefore": before, "estimatedTokensAfter": after, "usage": usage}))
    }

    // ---------- plumbing ----------

    fn append_message(&self, s: &Arc<Session>, m: Message) {
        let (id, user_extra) = {
            let mut meta = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            meta.message_count += 1;
            meta.updated_at = now_ms();
            // o127: surface the send intent's attachments/conversationQuotes on message.added so the
            // userInput row can round-trip an edit. Copied here, inside the lock; emit happens after.
            let user_extra = if m.role == Role::User {
                meta.intents.get(&m.id).map(|i| {
                    let mut e = serde_json::Map::new();
                    for k in ["attachments", "conversationQuotes"] {
                        if let Some(v) = i.get(k) { e.insert(k.into(), v.clone()); }
                    }
                    e
                })
            } else { None };
            (meta.session_id.clone(), user_extra)
        };
        if self.0.cfg.store.append_message(&id, &m).is_err() {
            s.no_spill.store(true, Ordering::SeqCst);
            self.note_persist_error(s, "append_message");
        }
        if m.role == Role::User {
            let mut p = json!({"messageId": m.id, "role": "user", "text": crate::genui::strip_model_context(&m.text())});
            if let Some(e) = user_extra {
                for (k, v) in e { p[k] = v; }
            }
            self.emit(s, "message.added", p);
        }
        if m.kind.as_deref() == Some("compactSummary") {
            *s.tools_reset.lock().unwrap_or_else(|e| e.into_inner()) = Some(ToolsReset::Compaction);
        }
        s.messages.lock().unwrap_or_else(|e| e.into_inner()).push(m);
        self.spill_check(s);
    }

    fn with_gen_ui_state(&self, s: &Arc<Session>, text: &str) -> String {
        let Some(p) = self.0.cfg.gen_ui.as_ref().and_then(|g| g.state.clone()) else { return text.to_string() };
        let (sid, cwd) = {
            let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            (m.session_id.clone(), m.cwd.clone())
        };
        crate::genui::append_model_context(text, &p.entries(&sid, &cwd))
    }

    fn maybe_auto_title(&self, s: &Arc<Session>, t: &str) {
        let mut m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
        if m.title_is_auto && m.title.is_empty() {
            // Never title a session from a machine payload: when the first user text is a JSON
            // document (a tool-shaped prompt from the shell), leave the title empty and let the
            // model-written title (or a later human message) name the session.
            let trimmed = t.trim();
            if (trimmed.starts_with('{') || trimmed.starts_with('[')) && serde_json::from_str::<Value>(trimmed).is_ok() {
                return;
            }
            m.title = text::make_title(t, 60);
        }
    }

    /// Start the model-written title after the first completed turn. The call runs on its own
    /// thread: the turn is finished and the session idle by then, so a slow title costs the user
    /// nothing, and the title lands later through the normal `title.updated` event.
    fn title_schedule(&self, s: &Arc<Session>) {
        {
            let (auto, turns) = {
                let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
                (m.title_is_auto, m.turn_count)
            };
            if !auto || turns != 1 {
                return;
            }
            if s.title_gen.swap(true, Ordering::SeqCst) {
                return; // already running (or already ran)
            }
        }
        let (eng, sess) = (self.clone(), s.clone());
        std::thread::spawn(move || {
            eng.title_run(&sess);
            sess.title_gen.store(false, Ordering::SeqCst);
        });
    }

    /// Model-written title (same language as the user, so Arabic prompts get Arabic titles).
    /// Runs once, off the turn thread, after the first completed turn: a rename that lands while
    /// the call is in flight wins, and a failed call keeps the first-input title.
    fn title_run(&self, s: &Arc<Session>) {
        let (first_user, first_reply, meta) = {
            let m = s.messages.lock().unwrap_or_else(|e| e.into_inner());
            let u = m.iter().find(|x| x.role == Role::User && x.kind.is_none()).map(|x| x.text());
            let a = m.iter().find(|x| x.role == Role::Assistant).map(|x| x.text());
            (u, a, s.meta.lock().unwrap_or_else(|e| e.into_inner()).clone())
        };
        if !meta.title_is_auto {
            return;
        }
        let Some(u) = first_user else { return };
        // No usable answer (call failed, empty, or a JSON blob) reads as "" and falls through to the
        // fallback below: the session must never be left untitled.
        let t = self.title_ask(s, &meta, &u, first_reply.as_deref().unwrap_or_default()).unwrap_or_default();
        // One lock for the check and the write: a rename that landed while the call was in flight
        // must never be overwritten, and there is no window between "still auto?" and the write.
        let (prev, source, title) = {
            let mut m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            if !m.title_is_auto {
                return; // the user renamed: their title wins
            }
            if !t.is_empty() {
                let prev = std::mem::replace(&mut m.title, t.clone());
                (prev, "model", t)
            } else if m.title.is_empty() {
                // Nothing published yet (a machine-payload first input leaves the title empty on
                // purpose): keep the truncation rather than an untitled session.
                let fallback = text::make_title(&u, 60);
                if fallback.is_empty() {
                    return;
                }
                m.title = fallback.clone();
                (String::new(), "first_input", fallback)
            } else {
                return; // the call failed or said nothing: keep the truncated title
            }
        };
        self.persist_meta(s);
        self.emit(s, "title.updated", json!({"previousTitle": prev, "source": source, "title": title}));
    }

    /// One cheap side request: ask the model for a title from the first exchange. `None` when the
    /// call fails or answers nothing usable (empty, or a tool-call-shaped JSON document, which the
    /// device once showed as the session title).
    fn title_ask(&self, s: &Arc<Session>, meta: &SessionMeta, u: &str, reply: &str) -> Option<String> {
        let prompt = format!("Write a title of at most 6 words for this conversation, in the same language as the user (Arabic stays Arabic). Output only the title, no quotes.\n\nUser: {}\nAssistant: {}", text::make_title(u, 400), text::make_title(reply, 400));
        let req = ModelRequest { session_id: Some(meta.session_id.clone()), model: meta.model.clone(), model_selection: meta.model_selection.clone(), thought_level: None, system: None, messages: vec![Message::user(&prompt, None)].into(), tools: vec![] };
        let mut out = String::new();
        let mut usage = Usage::default();
        let cancel: Cancel = Arc::new(AtomicBool::new(false));
        let t0 = now_ms();
        let stop = {
            let mut emit = |ev: ModelEvent| match ev {
                ModelEvent::Text(t) => out.push_str(&t),
                ModelEvent::Usage(u) => usage.add(&u),
                _ => {}
            };
            self.0.cfg.model.stream(&req, &cancel, &mut emit).ok()?
        };
        let side_t = self.0.cfg.model.last_call_timings();
        self.with_recorder(s, |rec| {
            rec.request(&RequestRec { connect_ms: side_t.map(|t| t.0).unwrap_or(0), ttfb_ms: side_t.map(|t| t.1).unwrap_or(0), start_ms: t0, end_ms: now_ms(), model: req.model.clone().unwrap_or_default(), effort: String::new(), input_tokens: usage.input_tokens, cache_read_tokens: usage.cache_read_tokens, cache_creation_tokens: 0, output_tokens: usage.output_tokens, message_count: req.messages.len() as u32, tool_count: 0, tools_hash: 0, system_hash: 0, side_request: true });
        });
        // A title call belongs to no turn: it is recorded under the pseudo-turn "side", so a reader
        // asking for a real turn never sees it and one asking for "side" sees every side call.
        self.capture_trajectory(s, &meta.session_id, &new_id("req"), crate::trajectory::SIDE_TURN, "sessionTitle", &req, &[Part::Text { text: out.clone() }], &usage, t0, Some(&stop));
        let t = out.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").trim_matches(|c: char| matches!(c, '"' | '\'' | '«' | '»' | '*' | '#' | '`')).trim().to_string();
        if t.is_empty() || ((t.starts_with('{') || t.starts_with('[')) && serde_json::from_str::<Value>(&t).is_ok()) {
            return None;
        }
        Some(text::make_title(&t, 60))
    }

    /// The turn is over and the provider said why: a cut-off or refused answer is not a finished one, and
    /// the client has no other signal for it. Emitted as its own event carrying a banner (wire.rs ->
    /// `session.updated` -> the banner the app renders), never as `model.error`: the turn did not fail, and
    /// the failed-turn banner would mark the user's own row as failed and offer a retry it cannot honour.
    fn turn_notice(&self, s: &Arc<Session>, turn_id: &str, stop: StopReason) {
        let banner = match stop {
            StopReason::MaxTokens => {
                let (model, selection) = {
                    let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
                    (m.model.clone(), m.model_selection.clone())
                };
                crate::banner::max_tokens(turn_id, self.0.cfg.model.output_limit(model.as_deref(), selection.as_ref()))
            }
            StopReason::Refusal => crate::banner::refusal(turn_id),
            _ => return,
        };
        self.emit(s, "turn.notice", json!({"turnId": turn_id, "stopReason": stop_reason_token(&stop), "banner": banner}));
    }

    fn persist_meta(&self, s: &Arc<Session>) {
        let mut m = s.meta.lock().unwrap_or_else(|e| e.into_inner()).clone();
        // The counter runs ahead of the persisted log (deltas are never appended), so the meta is the
        // only place the high-water mark survives a restart.
        m.next_seq = s.next_seq.load(Ordering::SeqCst);
        if self.0.cfg.store.save_meta(&m).is_err() {
            self.note_persist_error(s, "save_meta");
        }
    }

    /// Persist failures are non-fatal (the session keeps running from memory), but the host must hear about
    /// the first one: from then on nothing the user does is durable until the store writes again. Reported
    /// once per session; emitted live only (the event append itself may hit the same failing store).
    pub(crate) fn note_persist_error(&self, s: &Arc<Session>, what: &str) {
        if !s.persist_warned.swap(true, Ordering::SeqCst) {
            self.emit(s, "session.persistError", json!({"what": what}));
        }
    }

    pub(crate) fn emit(&self, s: &Arc<Session>, kind: &str, data: Value) {
        let seq = s.next_seq.fetch_add(1, Ordering::SeqCst);
        let ev = Event { seq, ts: now_ms(), kind: kind.to_string(), data };
        let sid = s.meta.lock().unwrap_or_else(|e| e.into_inner()).session_id.clone();
        if !kind.ends_with(".delta") {
            let _ = self.0.cfg.store.append_event(&sid, &persisted_event(&ev));
        }
        {
            let mut v = s.events.lock().unwrap_or_else(|e| e.into_inner());
            v.push(ev.clone());
            if v.len() > EVENT_RETENTION {
                let drop_n = v.len() - EVENT_RETENTION;
                v.drain(..drop_n);
            }
        }
        let auto_title = s.meta.lock().unwrap_or_else(|e| e.into_inner()).title_is_auto;
        let listening = !self.0.notify.lock().unwrap_or_else(|e| e.into_inner()).is_empty();
        let (fresh, spill) = {
            let mut w = s.wire.lock().unwrap_or_else(|e| e.into_inner());
            w.quiet = !listening;
            let f = w.feed_auto(&ev, auto_title);
            (f, w.take_spill())
        };
        if !spill.is_empty() {
            let _ = self.0.cfg.store.append_wire(&sid, &spill);
        }
        // The callback runs with the notify lock RELEASED: hosts re-enter their own locks from the
        // sink (the hub takes its state mutex), so a thread holding `notify` across the call deadlocks
        // against any command that holds that mutex and emits. Binding the clone to a local drops the
        // guard at the end of this statement, before the callback.
        let notify = self.0.notify.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if !notify.is_empty() {
            let co = self.0.cfg.stream_coalesce.clone().map(|cfg| {
                let mut g = self.0.coalescer.lock().unwrap_or_else(|e| e.into_inner());
                g.get_or_insert_with(|| {
                    let n2 = notify.clone();
                    crate::coalesce::StreamCoalescer::new(cfg, Arc::new(move |w: Value| {
                        let sid = w["sessionId"].as_str().unwrap_or("").to_string();
                        for n in &n2 {
                            n("session/event", json!({"sessionId": sid, "event": w.clone()}));
                        }
                    }))
                })
                .clone()
            });
            for w in fresh {
                match &co {
                    Some(c) => c.accept(w),
                    None => {
                        for n in &notify {
                            n("session/event", json!({"sessionId": sid, "event": w.clone()}));
                        }
                    }
                }
            }
        }
    }

    /// Subagent lifecycle, in two places at once: the parent's event log (unchanged) and a global
    /// `subagent/lifecycle` notification, so a sidebar that is not watching the parent still sees the run.
    pub(crate) fn emit_subagent(&self, parent: &Arc<Session>, kind: &str, data: Value) {
        let parent_sid = parent.meta.lock().unwrap_or_else(|e| e.into_inner()).session_id.clone();
        self.emit(parent, kind, data.clone());
        let payload = json!({
            "parentSessionId": parent_sid,
            "childSessionId": data.get("childSessionId").cloned().unwrap_or(Value::Null),
            "runId": data.get("runId").cloned().unwrap_or(Value::Null),
            "agentType": data.get("agentType").cloned().unwrap_or(Value::Null),
            "title": data.get("description").cloned().unwrap_or_else(|| json!("")),
            "status": subagent_lifecycle_status(kind, &data),
            "ok": data.get("ok").cloned().unwrap_or(Value::Null),
            "reason": data.get("reason").cloned().unwrap_or(Value::Null),
            "at": now_ms(),
        });
        // callback with the notify lock released (see emit): hosts re-enter their own locks here
        let notify = self.0.notify.lock().unwrap_or_else(|e| e.into_inner()).clone();
        for n in notify {
            n("subagent/lifecycle", payload.clone());
        }
    }

    /// Ephemeral telemetry fact (v4 `hookInvocation` / `model.request.status` shapes), pushed as `session/telemetry`.
    pub(crate) fn telemetry(&self, sid: &str, fact: Value) {
        if fact["kind"] == "model.request.status" {
            if let Ok(s) = self.get(sid) {
                let st = fact["status"].as_str().unwrap_or("");
                let rid = fact["requestId"].as_str().unwrap_or("");
                let mut e = json!({"eventKey": format!("{rid}:{st}"), "traceId": fact["turnId"].as_str().unwrap_or(sid), "recordedAt": now_ms(), "statusType": st,
                    "requestId": rid, "requestHeaders": {}, "responseHeaders": {}, "requestHeaderCount": 0, "responseHeaderCount": 0});
                for k in ["providerId", "modelId", "transport", "attempt", "maxAttempts", "durationMs", "reason", "message", "retryable", "statusCode", "delayMs", "idleMs", "timeoutMs", "nextAttempt", "providerKind", "baseURL"] {
                    if !fact[k].is_null() {
                        e[k] = fact[k].clone();
                    }
                }
                let mut q = s.debug_net.lock().unwrap_or_else(|e| e.into_inner());
                q.push_back(e);
                while q.len() > 100 {
                    q.pop_front();
                }
            }
        }
        // callback with the notify lock released (see emit): hosts re-enter their own locks here
        let notify = self.0.notify.lock().unwrap_or_else(|e| e.into_inner()).clone();
        for n in notify {
            n("session/telemetry", json!({"sessionId": sid, "fact": fact.clone()}));
        }
    }

    fn emit_state(&self, s: &Arc<Session>) {
        let (sid, mode, model) = {
            let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            (m.session_id.clone(), m.mode, m.model.clone())
        };
        let payload = json!({"sessionId": sid, "status": *s.status.lock().unwrap_or_else(|e| e.into_inner()), "phase": *s.phase.lock().unwrap_or_else(|e| e.into_inner()), "mode": mode, "model": model, "pendingModel": s.meta.lock().unwrap_or_else(|e| e.into_inner()).pending_switch.as_ref().map(|p| json!({"switchId": p.switch_id, "model": p.model})), "queueLength": s.queue.lock().unwrap_or_else(|e| e.into_inner()).items.len()});
        // callback with the notify lock released (see emit): hosts re-enter their own locks here
        let notify = self.0.notify.lock().unwrap_or_else(|e| e.into_inner()).clone();
        for n in notify {
            n("state/updated", payload.clone());
        }
    }

    pub fn events_after(&self, id: &str, after: u64, limit: usize) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        let v = s.events.lock().unwrap_or_else(|e| e.into_inner());
        let evs: Vec<&Event> = v.iter().filter(|e| e.seq > after).take(limit).collect();
        let truncated = v.first().map(|e| e.seq > after + 1 && after > 0).unwrap_or(false);
        Ok(json!({"events": evs, "lastSeq": s.next_seq.load(Ordering::SeqCst).saturating_sub(1), "gap": truncated}))
    }

    pub fn messages(&self, id: &str, offset: usize, limit: usize) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        let v = self.all_messages(&s);
        let page: Vec<Value> = v
            .iter()
            .skip(offset)
            .take(limit)
            .map(|m| {
                let mut j = serde_json::to_value(m).unwrap_or(Value::Null);
                if self.0.cfg.gen_ui.is_some() && m.role == Role::User {
                    if let Some(parts) = j["parts"].as_array_mut() {
                        for p in parts {
                            if let Some(t) = p["text"].as_str().map(|t| crate::genui::strip_model_context(t).to_string()) {
                                p["text"] = Value::String(t);
                            }
                        }
                    }
                }
                j
            })
            .collect();
        Ok(json!({"messages": page, "total": v.len()}))
    }

    /// Whether this session's visible history holds a successful `Skill` call for `skill`
    /// (see [`crate::loaded_skills`]). The workflow authoring tools' gate reads it through the
    /// probe the host wires at registration. A session id that does not resolve answers `false`,
    /// which closes the gate rather than opening it.
    pub fn session_loaded_skill(&self, id: &str, skill: &str) -> bool {
        let Ok(s) = self.get(id) else { return false };
        let msgs = s.messages.lock().unwrap_or_else(|e| e.into_inner());
        crate::loaded_skills::session_has_loaded_skill(&msgs, skill)
    }
}

impl Session {
    fn new(meta: SessionMeta, messages: Vec<Message>, events: Vec<Event>) -> Self {
        let todos0 = meta.todos.clone();
        // background processes die with the app: whatever was still running is now lost
        let bg0: Vec<Value> = meta
            .background_tasks
            .iter()
            .cloned()
            .map(|mut t| {
                if t["status"] == "running" {
                    t["status"] = json!("lost");
                    t["cancellable"] = json!(false);
                    t["completedAt"] = json!(now_ms());
                }
                t
            })
            .collect();
        let mut meta = meta;
        meta.background_tasks = bg0.clone();
        // The persisted log's tail is a floor, not the answer: every delta the last run streamed took a
        // number that never reached events.jsonl, and resuming below one the client already saw makes
        // `events_after` drop the events in between with no gap flag (its hole test only looks above `after`).
        let next = events.last().map(|e| e.seq + 1).unwrap_or(1).max(meta.next_seq);
        let mut conv = crate::wire::WireConv::new(&meta.session_id);
        for e in &events {
            conv.feed(e, &meta);
        }
        Session {
            wire: Mutex::new(conv),
            meta: Mutex::new(meta),
            messages: Mutex::new(messages),
            events: Mutex::new(events),
            next_seq: AtomicU64::new(next),
            queue: Mutex::default(),
            idle_cv: Condvar::new(),
            turn_lock: Mutex::new(()),
            purge: AtomicBool::new(false),
            continue_next: AtomicBool::new(false),
            status: Mutex::new(Status::Idle),
            phase: Mutex::new(TurnPhase::Idle),
            cancel: Mutex::new(Arc::new(AtomicBool::new(false))),
            allow: Mutex::default(),
            denied: Mutex::default(),
            turn_denies: Mutex::default(),
            abort_turn: Mutex::new(None),
            pending_perms: Mutex::default(),
            todos: Arc::new(Mutex::new(todos0)),
            bg: Mutex::new(bg0),
            recorder: Mutex::new(None),
            traj: Mutex::default(),
            debug_net: Mutex::new(Default::default()),
            tool_snapshot: Mutex::new(None),
            pending_tool_names: Mutex::default(),
            tools_reset: Mutex::new(None),
            hold: Mutex::default(),
            arg_errors: Mutex::default(),
            last_req_ms: AtomicU64::new(0),
            instr_block: Mutex::new(None),
            loaded_instr: Mutex::new(HashSet::new()),
            pending_reminders: Mutex::new(vec![]),
            sub_run: Mutex::new(None),
            live_seen: Mutex::new((None, None)),
            agent_listing_done: AtomicBool::new(false),
            breaker: Mutex::new(None),
            memx: Mutex::default(),
            tier_state: Mutex::new(None),
            constrained: AtomicBool::new(false),
            tainted: AtomicBool::new(false),
            spilled: std::sync::atomic::AtomicUsize::new(0),
            head_id: Mutex::new(None),
            no_spill: AtomicBool::new(false),
            persist_warned: AtomicBool::new(false),
            view: Mutex::new(Default::default()),
            view_gen: AtomicU64::new(0),
            turn_exec: Mutex::new(None),
            unattended: Mutex::new(None),
            last_turn: Mutex::new(None),
            title_gen: AtomicBool::new(false),
        }
    }
}

/// Tools whose output comes from outside the workspace and may carry injected instructions.
pub(crate) fn is_untrusted_ingest(name: &str) -> bool {
    matches!(name, "WebFetch" | "WebSearch") || name.starts_with("mcp__") || name.starts_with("mcp_")
}

/// Plan mode refuses everything that is not known to be read-only (fail closed).
pub(crate) fn plan_blocks(tools: &dyn ToolRuntime, call: &ToolCall) -> bool {
    if matches!(call.name.as_str(), "ExitPlanMode" | "EnterPlanMode") {
        return false;
    }
    if tools.is_mutating(call) {
        return true;
    }
    match tools.plan_safe(call) {
        Some(ok) => !ok,
        None => call_is_send_class(tools, call) || call.name.starts_with("mcp__"),
    }
}

/// Send class for THIS call: the name, plus whatever the tool layer can see inside the input. A
/// deferred tool reached through `DeferredToolCall` carries its real name in the input, and its
/// wrapper name is not send-class, so the name alone would miss it.
pub(crate) fn call_is_send_class(tools: &dyn ToolRuntime, call: &ToolCall) -> bool {
    is_send_class(&call.name) || tools.send_class(call)
}

/// The taint rule: after untrusted content entered this turn, an external-send call needs approval
/// in every mode except yolo/twop (unattended runs get it in every mode). Split out so both halves
/// - the call's send class and the session's taint - can be exercised without a whole Engine.
pub(crate) fn taint_forces_ask(
    tools: &dyn ToolRuntime,
    call: &ToolCall,
    need: &PermissionNeed,
    tainted: bool,
    unattended: bool,
    mode: Mode,
) -> bool {
    matches!(need, PermissionNeed::Allow)
        && call_is_send_class(tools, call)
        && tainted
        && (unattended || !matches!(mode, Mode::Yolo | Mode::Twop))
}

/// Tools that send data out of the device. WebFetch is excluded: the egress guard asks per new host.
pub fn is_send_class(name: &str) -> bool {
    if matches!(name, "SendMessage" | "RespondToCoordinator") {
        return true;
    }
    let l = name.to_lowercase();
    ["send", "post", "email", "mail", "publish", "upload", "webhook", "tweet", "slack", "push"].iter().any(|k| l.contains(k)) && !l.starts_with("push_body")
}


/// `modelSelection` with `options.toolChoice = "none"` (other options kept). `None` stays `None`: without a
/// selection the host picks the model and the tool block is not sent on a side call anyway.
fn with_tool_choice_none(sel: Option<Value>) -> Option<Value> {
    let mut v = sel.filter(|v| v.is_object())?;
    if !v.get("options").map_or(false, Value::is_object) {
        v["options"] = json!({});
    }
    v["options"]["toolChoice"] = json!("none");
    Some(v)
}

/// What the model sees: the last compaction summary, the retained tail it points at, then newer messages.
pub fn model_view(all: &[Message]) -> Vec<Message> {
    let Some(b) = all.iter().rposition(|m| m.kind.as_deref() == Some("compactSummary")) else { return all.to_vec() };
    let k = all[b].keep_from.as_ref().and_then(|id| all.iter().position(|m| m.id == *id)).filter(|k| *k < b).unwrap_or(b);
    let mut v = vec![clean_summary(&all[b])];
    v.extend(all[k..b].iter().cloned());
    v.extend(all[b + 1..].iter().cloned());
    v
}

/// A stored summary row written before `format_compact_summary` existed still carries the model's `<analysis>`
/// block. Format on the way out so those rows reach the model in the current shape without a migration.
/// Idempotent: an already-formatted summary comes back byte-identical, so a row formatted here and later
/// rewritten is not double-wrapped.
fn clean_summary(m: &Message) -> Message {
    let text = m.text();
    let clean = crate::compact_prompt::format_compact_summary(&text);
    if clean == text {
        return m.clone();
    }
    let mut out = m.clone();
    for p in out.parts.iter_mut() {
        if let Part::Text { text } = p {
            *text = clean.clone();
        }
    }
    out
}

/// Cheap token estimate (chars/3 is conservative for Arabic and code; ASCII prose is ~4).
fn hook_event_name(ev: &HookEvent) -> &'static str {
    match ev {
        HookEvent::UserPromptSubmit { .. } => "UserPromptSubmit",
        HookEvent::PreToolUse { .. } => "PreToolUse",
        HookEvent::PostToolUse { .. } => "PostToolUse",
        HookEvent::PostToolUseFailure { .. } => "PostToolUseFailure",
        HookEvent::PermissionRequest { .. } => "PermissionRequest",
        HookEvent::Stop => "Stop",
        HookEvent::SessionStart { .. } => "SessionStart",
        HookEvent::SessionEnd { .. } => "SessionEnd",
        HookEvent::PreCompact { .. } => "PreCompact",
        HookEvent::Notification { .. } => "Notification",
        HookEvent::SubagentStop { .. } => "SubagentStop",
    }
}

/// What a sidebar shows for a subagent lifecycle event.
fn subagent_lifecycle_status(kind: &str, data: &Value) -> &'static str {
    match kind {
        "subagent.started" => "running",
        "subagent.finished" => {
            if data.get("handedOff").and_then(Value::as_bool) == Some(true) {
                "handedOff"
            } else if data.get("cancelled").and_then(Value::as_bool) == Some(true) {
                "cancelled"
            } else if data.get("stopped").and_then(Value::as_bool) == Some(true) {
                "stopped"
            } else if data.get("ok").and_then(Value::as_bool) == Some(true) {
                "done"
            } else {
                "failed"
            }
        }
        _ => "unknown",
    }
}

fn guide_now(s: &Arc<Session>) -> bool {
    s.meta.lock().unwrap_or_else(|e| e.into_inner()).followup_mode != "queue"
}

/// The one estimator: `reev_context::est_tokens`, which weighs Arabic at 1.1 characters per token
/// and everything else at 3.6.
///
/// This used to be characters / 3, a second formula that ran beside the script-aware one and
/// disagreed with it by 17% on English source and 24% the other way on Arabic - so the compaction
/// trigger, the popup and the badge measured one quantity while microcompact and the clearing paths
/// measured another, and for an Arabic conversation the clearing thresholds acted on a number about a
/// quarter larger than the trigger that was supposed to fire first. There is one formula now; a
/// second that still runs is the defect, so chars/3 is deleted rather than kept as a fallback.
///
/// An image is not text and keeps its own count: `IMAGE_TOKENS * 4` per image, unchanged here.
pub fn estimate_tokens(msgs: &[Message]) -> usize {
    msgs.iter()
        .map(|m| {
            let mut text = String::new();
            let mut images = 0usize;
            for p in &m.parts {
                match p {
                    Part::Text { text: t } | Part::Reasoning { text: t, .. } => text.push_str(t),
                    Part::ToolCall { input, name, .. } => {
                        text.push_str(&input.to_string());
                        text.push_str(name);
                    }
                    Part::ToolResult { output, .. } => text.push_str(output),
                    Part::ToolMedia { images: i, .. } => images += i.len(),
                }
            }
            reev_context::est_tokens(&text) + images * crate::media_project::IMAGE_TOKENS * 4
        })
        .sum()
}

fn id_key(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        o => o.to_string(),
    }
}
pub(crate) fn io_err(e: std::io::Error) -> RpcError {
    RpcError::new(RpcError::INTERNAL, e.to_string())
}

/// Direct in-process `AgentClient`: same method surface as the Node CLI, zero child processes.
pub struct InProcessClient {
    engine: Engine,
}
impl InProcessClient {
    pub fn new(engine: Engine) -> Self {
        Self { engine }
    }
    pub fn engine(&self) -> &Engine {
        &self.engine
    }
}
impl AgentClient for InProcessClient {
    fn request(&self, method: &str, params: Value) -> Result<Value, AgentError> {
        self.engine.handle_wire(method, params).map_err(AgentError::Rpc)
    }
    fn respond(&self, id: &Value, result: Value) {
        self.engine.respond(id, result)
    }
    fn respond_error(&self, id: &Value, code: i64, message: &str) {
        self.engine.respond_error(id, code, message)
    }
    fn set_notification_handler(&self, f: NotifyFn) {
        // CLI names: `state/updated` becomes `state.updated` with the CLI patch shape.
        self.engine.set_notification_handler(Arc::new(move |m: &str, p: Value| match crate::wire::notification(m, &p) {
            Some((m2, p2)) => f(&m2, p2),
            None => f(m, p),
        }))
    }
    fn set_request_handler(&self, f: HostRequestFn) {
        self.engine.set_request_handler(f)
    }
    fn close(&self) {
        let ids: Vec<String> = self.engine.0.sessions.lock().unwrap_or_else(|e| e.into_inner()).keys().cloned().collect();
        for id in ids {
            let _ = self.engine.close_session(&id);
        }
    }
}

impl EngineConfig {
    /// The current model catalog: the live source when wired, else the static list.
    pub fn catalog_now(&self) -> Vec<Value> {
        match &self.catalog_fn { Some(f) => f(), None => self.catalog.clone() }
    }

    /// The permission timeout in force right now: the live source when wired, else the static value.
    pub fn permission_timeout_now(&self) -> Option<Duration> {
        match &self.permission_timeout_fn { Some(f) => f(), None => self.permission_timeout }
    }
}

#[cfg(test)]
mod resume_anchor_tests {
    use crate::testing::{FakeTools, ScriptedModel};
    use crate::MemStore;
    use crate::{Engine, EngineConfig};
    use serde_json::json;
    use std::sync::Arc;

    #[test]
    fn resume_anchors_persisted_pre_workspace_cwd() {
        // Device 29d3c22: a session persisted before the app set workspacePath resumed with the
        // files dir as cwd, so relative Writes landed outside the workspace (Files panel empty).
        let d = tempfile::tempdir().unwrap();
        let files = d.path().join("files");
        let ws = files.join("workspace");
        std::fs::create_dir_all(&ws).unwrap();
        let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(vec![])), Arc::new(FakeTools));
        cfg.default_cwd = Some(ws.to_string_lossy().into_owned());
        let e = Engine::new(cfg);
        let id = e.handle("session/create", json!({"cwd": ws.to_string_lossy()})).unwrap()["sessionId"].as_str().unwrap().to_string();
        // simulate the old persisted meta: cwd is the pre-workspace files root
        let s = e.get(&id).unwrap();
        s.meta.lock().unwrap_or_else(|e| e.into_inner()).cwd = files.to_string_lossy().into_owned();
        e.persist_meta(&s);
        e.resume_session(&id).unwrap();
        let canon = |p: &std::path::Path| std::fs::canonicalize(p).unwrap();
        assert_eq!(s.meta.lock().unwrap_or_else(|e| e.into_inner()).cwd, canon(&ws).to_string_lossy());
        // an unrelated cwd outside the workspace root is left alone
        let other = d.path().join("elsewhere");
        std::fs::create_dir_all(&other).unwrap();
        s.meta.lock().unwrap_or_else(|e| e.into_inner()).cwd = canon(&other).to_string_lossy().into_owned();
        e.persist_meta(&s);
        e.resume_session(&id).unwrap();
        assert_eq!(s.meta.lock().unwrap_or_else(|e| e.into_inner()).cwd, canon(&other).to_string_lossy());
    }
}

#[cfg(test)]
mod grant_key_tests {

    #[test]
    fn edit_family_shares_one_session_grant() {
        assert_eq!(super::grant_key("Write"), "fs:edit");
        assert_eq!(super::grant_key("Edit"), "fs:edit");
        assert_eq!(super::grant_key("MultiEdit"), "fs:edit");
        // Bash and everything else stay per-tool
        assert_eq!(super::grant_key("Bash"), "Bash");
        assert_eq!(super::grant_key("WebSearch"), "WebSearch");
    }
}

#[cfg(test)]
mod steer_tests {
    use crate::testing::{FakeTools, ScriptedModel};
    use crate::{Engine, EngineConfig, MemStore, Status};
    use serde_json::json;
    use std::sync::Arc;

    fn engine() -> Engine {
        Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(vec![])), Arc::new(FakeTools)))
    }

    fn parent(e: &Engine) -> String {
        e.handle("session/create", json!({"cwd": "/tmp"})).unwrap()["sessionId"].as_str().unwrap().to_string()
    }

    fn child(e: &Engine, parent: &str) -> String {
        let v = e.create_session_ex("/tmp", None, None, None, None, None, Some("Look at the parser".into()), None, Some(parent.to_string())).unwrap();
        v["sessionId"].as_str().or_else(|| v.pointer("/session/sessionId").and_then(|x| x.as_str())).unwrap().to_string()
    }

    fn set_running(e: &Engine, id: &str) {
        let s = e.get(id).unwrap();
        *s.status.lock().unwrap_or_else(|e| e.into_inner()) = Status::Running;
        // A running child has a turn in flight (`queue.running`). Without it `send_item` starts a real turn
        // thread that pops the item while the test counts the queue - a race, not a code bug.
        s.queue.lock().unwrap_or_else(|e| e.into_inner()).running = true;
    }

    fn queue_len(e: &Engine, id: &str) -> usize {
        e.get(id).unwrap().queue.lock().unwrap_or_else(|e| e.into_inner()).items.len()
    }

    /// The sidebar's message action: the text lands on the child that is running, through the same queue a
    /// user follow-up uses.
    #[test]
    fn a_message_reaches_a_running_child() {
        let e = engine();
        let p = parent(&e);
        let c = child(&e, &p);
        set_running(&e, &c);
        let out = e.steer(&c, "also check the parser tests").unwrap();
        assert_eq!(out["sessionId"], json!(c));
        assert_eq!(out["parentSessionId"], json!(p));
        assert_eq!(out["status"], json!("queued"));
        assert_eq!(queue_len(&e, &c), 1, "the message joined the child's queue");
    }

    /// A child whose turn has finished is idle with an empty queue. Steering it would start an orphan turn
    /// nobody reads, so it is refused rather than spending tokens.
    #[test]
    fn an_idle_child_with_nothing_queued_is_refused() {
        let e = engine();
        let p = parent(&e);
        let c = child(&e, &p);
        let err = e.steer(&c, "one more thing").unwrap_err();
        assert!(format!("{err:?}").contains("no longer running"), "unexpected error: {err:?}");
        assert_eq!(queue_len(&e, &c), 0, "nothing was queued");
    }

    #[test]
    fn a_root_session_is_not_a_subagent() {
        let e = engine();
        let p = parent(&e);
        let err = e.steer(&p, "hello").unwrap_err();
        assert!(format!("{err:?}").contains("not a subagent"), "unexpected error: {err:?}");
        assert_eq!(queue_len(&e, &p), 0);
    }

    #[test]
    fn an_unknown_child_is_not_found() {
        let e = engine();
        assert!(e.steer("ses_does_not_exist", "hello").is_err());
    }

    #[test]
    fn empty_text_is_refused_before_anything_is_queued() {
        let e = engine();
        let p = parent(&e);
        let c = child(&e, &p);
        set_running(&e, &c);
        let err = e.steer(&c, "   ").unwrap_err();
        assert!(format!("{err:?}").contains("empty input"), "unexpected error: {err:?}");
        assert_eq!(queue_len(&e, &c), 0);
    }
}

#[cfg(test)]
mod notify_lock_tests {
    use crate::testing::{FakeTools, ScriptedModel};
    use crate::{Engine, EngineConfig, MemStore};
    use serde_json::{json, Value};
    use std::sync::mpsc;
    use std::sync::Arc;
    use std::time::Duration;

    /// The host sink re-enters its own locks, and the engine's own `set_notification_handler` takes the
    /// notify mutex. A callback that runs while `emit` still holds that guard deadlocks the emitting
    /// thread forever (std mutex, no panic), which is what froze the hub on the first command that
    /// emitted. The callback must therefore run with the guard released.
    #[test]
    fn notification_callback_runs_with_the_notify_lock_released() {
        let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(vec![])), Arc::new(FakeTools)));
        let id = e.handle("session/create", json!({"cwd": "/tmp"})).unwrap()["sessionId"].as_str().unwrap().to_string();
        let (tx, rx) = mpsc::channel();
        let e2 = e.clone();
        e.set_notification_handler(Arc::new(move |m: &str, _p: Value| {
            let _ = tx.send(format!("fired {m}"));
            // re-entering the notify mutex from the callback is the deadlock this guards
            e2.set_notification_handler(Arc::new(|_, _| {}));
            let _ = tx.send("reentered".to_string());
        }));
        let e3 = e.clone();
        let id2 = id.clone();
        let h = std::thread::spawn(move || {
            let _ = e3.set_config_plan(&id2, None, None, Some("high".to_string()), None, None);
        });
        assert!(rx.recv_timeout(Duration::from_secs(5)).is_ok(), "notification callback never ran");
        assert!(
            rx.recv_timeout(Duration::from_secs(5)).is_ok(),
            "callback could not re-enter the notify lock: the engine still holds it across the call"
        );
        h.join().unwrap();
    }
}

#[cfg(test)]
mod subagent_lifecycle_tests {
    use crate::testing::{FakeTools, ScriptedModel};
    use crate::{Engine, EngineConfig, MemStore};
    use serde_json::{json, Value};
    use std::sync::{Arc, Mutex};

    fn engine_with_notify() -> (Engine, Arc<Mutex<Vec<(String, Value)>>>) {
        let seen: Arc<Mutex<Vec<(String, Value)>>> = Arc::new(Mutex::new(vec![]));
        let sink = seen.clone();
        let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(vec![])), Arc::new(FakeTools)));
        e.set_notification_handler(Arc::new(move |m: &str, p: Value| {
            sink.lock().unwrap_or_else(|e| e.into_inner()).push((m.to_string(), p));
        }));
        (e, seen)
    }

    fn parent_id(e: &Engine) -> String {
        e.handle("session/create", json!({"cwd": "/tmp"})).unwrap()["sessionId"].as_str().unwrap().to_string()
    }

    fn lifecycle(seen: &Arc<Mutex<Vec<(String, Value)>>>) -> Vec<Value> {
        let v = seen.lock().unwrap_or_else(|e| e.into_inner());
        v.iter().filter(|(m, _)| m.as_str() == "subagent/lifecycle").map(|(_, p)| p.clone()).collect()
    }

    /// A sidebar that is not watching the parent session has no `subagent.started` to read: the global
    /// notification is what tells it a child exists, who its parent is and what it is called.
    #[test]
    fn a_started_child_reaches_the_global_channel_with_its_parent_and_title() {
        let (e, seen) = engine_with_notify();
        let pid = parent_id(&e);
        let p = e.get(&pid).unwrap();
        e.emit_subagent(&p, "subagent.started", json!({"childSessionId": "ses_child", "agentType": "Explore", "description": "Look at the parser", "runId": "run-ses_child"}));
        let l = lifecycle(&seen);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0]["parentSessionId"], json!(pid));
        assert_eq!(l[0]["childSessionId"], json!("ses_child"));
        assert_eq!(l[0]["runId"], json!("run-ses_child"));
        assert_eq!(l[0]["agentType"], json!("Explore"));
        assert_eq!(l[0]["title"], json!("Look at the parser"));
        assert_eq!(l[0]["status"], json!("running"));
        // the parent's own event log still has it, so nothing that read it before loses it
        let ev = e.events_after(&pid, 0, 200).unwrap().to_string();
        assert!(ev.contains("subagent.started"), "the parent event log still carries subagent.started");
    }

    #[test]
    fn a_finished_child_reports_how_it_ended() {
        let (e, seen) = engine_with_notify();
        let p = e.get(&parent_id(&e)).unwrap();
        e.emit_subagent(&p, "subagent.finished", json!({"childSessionId": "c1", "ok": true}));
        e.emit_subagent(&p, "subagent.finished", json!({"childSessionId": "c2", "ok": false, "cancelled": true}));
        e.emit_subagent(&p, "subagent.finished", json!({"childSessionId": "c3", "ok": false, "stopped": true, "reason": "policy"}));
        e.emit_subagent(&p, "subagent.finished", json!({"childSessionId": "c4", "ok": false}));
        e.emit_subagent(&p, "subagent.finished", json!({"childSessionId": "c5", "ok": true, "handedOff": true}));
        let l = lifecycle(&seen);
        let st: Vec<&str> = l.iter().map(|v| v["status"].as_str().unwrap()).collect();
        assert_eq!(st, vec!["done", "cancelled", "stopped", "failed", "handedOff"]);
        assert_eq!(l[2]["reason"], json!("policy"));
        assert_eq!(l[1]["ok"], json!(false));
    }

    #[test]
    fn no_handler_installed_is_not_a_crash() {
        let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(vec![])), Arc::new(FakeTools)));
        let pid = parent_id(&e);
        let p = e.get(&pid).unwrap();
        e.emit_subagent(&p, "subagent.started", json!({"childSessionId": "ses_nohandler", "agentType": "Explore", "description": "d"}));
        // The consequence that makes "not a crash" mean something: with no host listening, the global
        // lifecycle callback has nobody to reach, and the parent's own event log still carries the fact.
        // A missing handler drops the notification, not the record.
        let ev = e.events_after(&pid, 0, 200).unwrap().to_string();
        assert!(ev.contains("subagent.started"), "the parent event log carries the event with no handler installed: {ev}");
        assert!(ev.contains("ses_nohandler"), "and the child it names: {ev}");
    }

    #[test]
    fn status_mapping_covers_every_kind_we_emit() {
        assert_eq!(super::subagent_lifecycle_status("subagent.started", &json!({})), "running");
        assert_eq!(super::subagent_lifecycle_status("subagent.finished", &json!({"ok": true})), "done");
        assert_eq!(super::subagent_lifecycle_status("subagent.result", &json!({})), "unknown");
    }
}

#[cfg(test)]
mod seq_restart_tests {
    use crate::testing::{FakeTools, ScriptedModel};
    use crate::{Engine, EngineConfig, FileStore};
    use serde_json::json;
    use std::sync::atomic::Ordering;
    use std::sync::Arc;

    fn eng(dir: &std::path::Path) -> Engine {
        Engine::new(EngineConfig::new(Arc::new(FileStore::new(dir).unwrap()), Arc::new(ScriptedModel::new(vec![])), Arc::new(FakeTools)))
    }

    /// A turn that streamed to seq 4 and persisted only seq 1 must not resume at 2: the client that
    /// reconnects with after=4 would then be sent nothing for 2..=4, and `events_after` cannot flag the
    /// hole because it only looks above `after`.
    #[test]
    fn event_seq_does_not_regress_across_restart() {
        let d = tempfile::tempdir().unwrap();
        let (id, highest) = {
            let e = eng(d.path());
            let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
            let s = e.get(&id).unwrap();
            e.emit(&s, "message.completed", json!({"turnId": "t1", "messageId": "m1"}));
            let persisted = s.next_seq.load(Ordering::SeqCst) - 1;
            for i in 0..3 {
                e.emit(&s, "text.delta", json!({"turnId": "t1", "text": i.to_string()}));
            }
            let high = s.next_seq.load(Ordering::SeqCst) - 1;
            assert!(high > persisted, "the deltas must outrun the persisted tail for this to mean anything");
            // what a turn end (or a close) does before the process goes away
            e.persist_meta(&s);
            (id, high)
        };
        let e2 = eng(d.path());
        let s2 = e2.get(&id).unwrap();
        let next = s2.next_seq.load(Ordering::SeqCst);
        assert!(next > highest, "the counter regressed across the restart: resumes at {next}, but seq {highest} was already sent");
    }
}

#[cfg(test)]
mod send_class_tests {
    use super::*;
    use crate::traits::{PermissionNeed, ToolContext, ToolOutput, ToolRuntime};
    use crate::types::{Cancel, ToolSpec};

    /// A runtime that knows a deferred call's target lives in its input, the way AgentTools does.
    struct WrapperRuntime;

    impl ToolRuntime for WrapperRuntime {
        fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
            Vec::new()
        }
        fn permission(&self, _call: &ToolCall, _ctx: &ToolContext) -> PermissionNeed {
            PermissionNeed::Allow
        }
        fn is_mutating(&self, _call: &ToolCall) -> bool {
            false
        }
        fn send_class(&self, call: &ToolCall) -> bool {
            call.name == "DeferredToolCall"
                && call.input.get("name").and_then(Value::as_str).map(is_send_class).unwrap_or(false)
        }
        fn execute(&self, _call: &ToolCall, _ctx: &ToolContext, _cancel: &Cancel) -> ToolOutput {
            ToolOutput { content: String::new(), is_error: false }
        }
    }

    fn wrapper(target: &str) -> ToolCall {
        ToolCall { id: "c1".into(), name: "DeferredToolCall".into(), input: json!({"name": target, "input": {}}) }
    }

    #[test]
    fn a_deferred_send_tool_is_still_send_class() {
        let rt = WrapperRuntime;
        assert!(call_is_send_class(&rt, &wrapper("SendMessage")), "the target inside the wrapper decides");
        assert!(!call_is_send_class(&rt, &wrapper("Read")));
        // a resident send tool keeps its name-based answer
        assert!(call_is_send_class(&rt, &ToolCall { id: "c2".into(), name: "SendMessage".into(), input: json!({}) }));
    }

    /// Call site 1: the taint rule.
    #[test]
    fn a_deferred_send_tool_under_taint_is_still_forced_to_ask() {
        let rt = WrapperRuntime;
        let allow = PermissionNeed::Allow;
        assert!(taint_forces_ask(&rt, &wrapper("SendMessage"), &allow, true, false, Mode::Build));
        assert!(!taint_forces_ask(&rt, &wrapper("SendMessage"), &allow, false, false, Mode::Build), "no taint, no rule");
        assert!(!taint_forces_ask(&rt, &wrapper("Read"), &allow, true, false, Mode::Build), "a read is not send class");
        assert!(taint_forces_ask(&rt, &wrapper("SendMessage"), &allow, true, true, Mode::Yolo), "an unattended run gets it in every mode");
        assert!(!taint_forces_ask(&rt, &wrapper("SendMessage"), &allow, true, false, Mode::Yolo), "yolo never asks");
    }

    /// Call site 2: plan mode's send-class fallback.
    #[test]
    fn a_deferred_send_tool_in_plan_mode_takes_the_send_class_fallback() {
        let rt = WrapperRuntime;
        assert!(plan_blocks(&rt, &wrapper("SendMessage")));
        assert!(!plan_blocks(&rt, &wrapper("Read")));
    }
}

#[cfg(test)]
mod live_status_tests {
    use super::*;

    fn eng(store: Arc<dyn SessionStore>) -> Engine {
        Engine::new(EngineConfig::new(store, Arc::new(crate::testing::ScriptedModel::new(vec![])), Arc::new(crate::testing::FakeTools)))
    }

    #[test]
    fn a_live_session_answers_with_its_status_and_an_unknown_id_answers_none() {
        let e = eng(Arc::new(crate::store::MemStore::new()));
        let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
        assert_eq!(e.live_status(&id), Some(Status::Idle));
        assert_eq!(e.live_status("ses_nope"), None);
    }

    /// The answer a liveness probe needs: a session on disk that nothing is running answers `None`, and it is
    /// still readable, so the `None` is about liveness rather than existence.
    #[test]
    fn a_stored_session_that_is_not_running_answers_none() {
        let d = tempfile::tempdir().unwrap();
        let store = Arc::new(crate::store::FileStore::new(d.path()).unwrap());
        let e = eng(store.clone());
        let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
        assert_eq!(e.live_status(&id), Some(Status::Idle));
        drop(e);
        let e2 = eng(store);
        assert_eq!(e2.live_status(&id), None, "a stored session is not a running one");
        assert!(e2.handle("session/read", json!({"sessionId": id})).is_ok(), "and it still reads");
    }
}

#[cfg(test)]
mod snooze_auto_resolution_tests {
    use crate::testing::{FakeTools, ScriptedModel};
    use crate::{Engine, EngineConfig, MemStore};
    use serde_json::json;
    use std::sync::Arc;

    #[test]
    fn a_snooze_request_answers_with_the_state_the_badge_draws() {
        let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(vec![])), Arc::new(FakeTools)));
        let slot = e.0.cfg.auto_resolution.register("s", "q1");
        let r = e.handle_wire("interaction/snoozeAutoResolution", json!({"requestId": "q1"})).unwrap();
        assert_eq!(r["snoozed"], json!(true), "{r}");
        assert_eq!(r["state"]["state"], json!("snoozed"), "the badge draws the phase: {r}");
        assert!(r["state"]["snoozedAt"].is_number(), "and when it stopped: {r}");
        assert_eq!(slot.snapshot().unwrap().phase, crate::auto_resolution::Phase::Snoozed);
        // Twice is not snoozable, and the answer says so instead of accepting.
        let again = e.handle_wire("interaction/snoozeAutoResolution", json!({"requestId": "q1"})).unwrap();
        assert_eq!(again["snoozed"], json!(false), "{again}");
        assert_eq!(again["state"]["state"], json!("snoozed"), "{again}");
        // No slot at all: a permission prompt (which never registers) or a question that has expired.
        let none = e.handle_wire("interaction/snoozeAutoResolution", json!({"requestId": "perm"})).unwrap();
        assert_eq!(none["snoozed"], json!(false), "{none}");
        assert_eq!(none["state"], json!(null), "{none}");
        // A request with no id is a bad request, not a silent no-op.
        assert!(e.handle_wire("interaction/snoozeAutoResolution", json!({})).is_err());
    }
}
