//! Projection graph types, wire-shape-true to the reference's `@zcode/dynamic-workflow`
//! projections (analysis/causality-graph-types.ts, flow-graph.ts, handoff-graph.ts). These are
//! the analyzer's OUTPUT vocabulary; the bounds layer (o122) turns them into the confirmation
//! wire graph (contracts `CreateWorkflowCausalityGraphSchema`). Field presence matches the
//! reference: optional fields are ABSENT, never null.
use serde::{Deserialize, Serialize};

/// The single lane every `files.*` read runs in.
pub const WORKSPACE_LANE: &str = "workspace";
/// The main agent's lane: where every open hole waits.
pub const MAIN_LANE: &str = "main";
/// Lane of an ask whose receiver the analysis could not resolve to any actor site.
pub const UNKNOWN_LANE: &str = "unknown";
/// The terminal marker: the artifact the script returns.
pub const SINK_ID: &str = "sink";
/// Phase id when the script declares no phase vocabulary.
pub const UNPHASED: &str = "unphased";
/// The reference's root sequence region id; loop regions are added by apply_loop_regions.
pub const SEQ_ROOT: &str = "seq#1";
/// Fan-out families expand per member up to this count, then collapse to one `many` card.
pub const FANOUT_EXPAND_CAP: u32 = 8;
/// Control-flow terminal node ids.
pub const FLOW_ENTRY: &str = "entry";
pub const FLOW_SINK: &str = "sink";
pub const FLOW_ABORT: &str = "abort";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepKind {
    Ask,
    #[serde(rename = "world-read")]
    WorldRead,
    Hole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Certainty {
    Always,
    Maybe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OrderKind {
    Data,
    Control,
    Fifo,
    Seq,
    Carry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RegionKind {
    Seq,
    Parallel,
    Loop,
    Fanout,
    Branch,
    Shared,
}

/// 1-based, prelude-stripped location in the author's script.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteLoc {
    pub line: u32,
    pub column: u32,
}

/// The static shape of a name that only forms at run time (template with holes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamePattern {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub id: String,
    pub kind: StepKind,
    pub label: String,
    #[serde(rename = "labelPattern", skip_serializing_if = "Option::is_none")]
    pub label_pattern: Option<NamePattern>,
    pub loc: SiteLoc,
    pub lane: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lanes: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    pub region: String,
    pub certainty: Certainty,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repeat: Option<RepeatKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RepeatKind {
    Stack,
    Serial,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Region {
    pub id: String,
    pub kind: RegionKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loc: Option<SiteLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bound: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrderEdge {
    pub from: String,
    pub to: String,
    pub kind: OrderKind,
    pub certainty: Certainty,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exact: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lane {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(rename = "namePattern", skip_serializing_if = "Option::is_none")]
    pub name_pattern: Option<NamePattern>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loc: Option<SiteLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub families: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Phase {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loc: Option<SiteLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CausalityGraph {
    pub steps: Vec<Step>,
    pub regions: Vec<Region>,
    pub lanes: Vec<Lane>,
    pub edges: Vec<OrderEdge>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sink: Option<Sink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phases: Option<Vec<Phase>>,
    #[serde(rename = "phaseEdges", skip_serializing_if = "Option::is_none")]
    pub phase_edges: Option<Vec<OrderEdge>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sink {
    #[serde(rename = "fedBy")]
    pub fed_by: Vec<String>,
}

// ---------------------------------------------------------------- control flow

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FlowNodeKind {
    Issue,
    Mark,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlowNode {
    pub id: String,
    pub kind: FlowNodeKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site: Option<String>,
    pub phase: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alongside: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detached: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FlowEdgeKind {
    Next,
    Branch,
    Loop,
    Exit,
    Fork,
    Join,
    Jump,
    Throw,
    MayThrow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FlowVia {
    Continue,
    Break,
    Return,
    Recur,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlowEdge {
    pub from: String,
    pub to: String,
    pub kind: FlowEdgeKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub via: Option<FlowVia>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlowPhase {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loc: Option<SiteLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alongside: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlowHole {
    #[serde(rename = "siteId")]
    pub site_id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub type_text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tail: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControlFlowGraph {
    pub nodes: Vec<FlowNode>,
    pub edges: Vec<FlowEdge>,
    #[serde(rename = "phaseEdges", skip_serializing_if = "Option::is_none")]
    pub phase_edges: Option<Vec<FlowEdge>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phases: Option<Vec<FlowPhase>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub holes: Option<Vec<FlowHole>>,
}

// ---------------------------------------------------------------- handoff

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HandoffParticipant {
    pub id: String,
    pub phase: String,
    pub lane: String,
    pub steps: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub member: Option<HandoffMember>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub many: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HandoffMember {
    pub index: u32,
    pub of: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Handoff {
    pub from: String,
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub back: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub types: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HandoffGraph {
    pub participants: Vec<HandoffParticipant>,
    pub handoffs: Vec<Handoff>,
}

// ---------------------------------------------------------------- analysis payload

/// The analysis result's graph payload plus the honest-labelling flags (parent 11:06):
/// the preview must be able to say whether it shows one recording or a union of runs and
/// whether any branch point was decided by a stub rather than by real data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalysisGraphs {
    pub causality: CausalityGraph,
    pub flow: ControlFlowGraph,
    pub handoff: HandoffGraph,
    /// How many recording runs were unioned into these graphs (1 = single path).
    #[serde(rename = "unionRuns")]
    pub union_runs: u32,
    /// True when any control-flow branch was decided by a stub outcome, not real data.
    #[serde(rename = "stubDecided")]
    pub stub_decided: bool,
}

// ---------------------------------------------------------------- recording (o121)
#[cfg(feature = "quickjs")]
pub mod record {
    //! Recording analysis run (o121): the graph producer the Rust front end chose in place of the
    //! reference's static interpreter. The script EXECUTES in QuickJS against the engine in
    //! analysis mode: asks settle with stubs per the policy, world reads settle empty, holes are
    //! stub-released WITHOUT a recorded fill (they stay open in the graph), and the journal is then
    //! projected into the reference's projection vocabulary. Bounded multi-path recording (parent
    //! 11:06): [`super::analyze`] unions an Approve, a Deny and a Mixed run (cap: 3), so both arms
    //! of most ask-result branches appear; a branch decided by a stub is flagged, never hidden.
    use crate::engine::{Driver, Engine, EngineConfig};
    use crate::errors::{ErrorCode, WorkflowError};
    use crate::journal::MemoryJournal;
    use crate::script::driver::{DriveOutcome, ScriptDriver};
    use crate::script::qjs::SandboxLimits;
    use crate::types::*;
    use serde_json::{json, Value as Json};
    use std::sync::{Arc, Mutex};

    /// How one recording run settles asks/world reads that would park the script.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum StubPolicy {
        Approve,
        Deny,
        /// Deterministic alternation, so a third run covers what the two pure runs miss.
        Mixed,
    }

    /// One finished recording: the journaled facts plus the run's own outcome.
    #[derive(Debug)]
    pub struct Recording {
        pub status: RunStatus,
        pub nodes: Vec<NodeRecord>,
        pub actors: Vec<ActorRecord>,
        pub events: Vec<Json>,
        pub artifact: Option<Json>,
        pub error: Option<String>,
        /// Call-site locs per site id, captured from JS stack frames by the driver (source coords).
        pub locs: std::collections::BTreeMap<String, (u32, u32)>,
        /// True when at least one parked site was settled by a stub (i.e. always, when the script
        /// asks anything) — kept per run so the union can say WHERE policies diverged.
        pub stubbed_sites: Vec<String>,
    }

    struct RecDriver(Arc<Mutex<Vec<Json>>>);
    impl Driver for RecDriver {
        fn create_actor_session(&mut self, a: &ActorRef, _p: &Persona, _s: Option<&Json>) -> Result<SessionRef, String> {
            Ok(SessionRef { id: format!("analysis-{}", a.key()) })
        }
        fn start_ask(&mut self, _s: &SessionRef, _i: &InstanceRef, _m: &AskMessage) {}
        fn respond_to_submit(&mut self, _i: &InstanceRef, _v: &SubmitVerdict) {}
        fn cancel_ask(&mut self, _i: &InstanceRef) {}
        fn start_world_read(&mut self, _i: &InstanceRef, _op: &str, _a: &[Json]) {}
        fn emit(&mut self, e: &Json) {
            self.0.lock().unwrap_or_else(|x| x.into_inner()).push(e.clone());
        }
    }

    /// Empty-but-shaped stub for a world read, so scripts that iterate the result take the
    /// empty-arm path instead of dying on a JS type error (world.run is refused, as on device).
    fn world_stub(op: &str) -> Json {
        match op {
            "glob" | "grep" | "git-changedFiles" | "git-log" => json!([]),
            "read" | "git-diff" | "git-status" => json!(""),
            _ => Json::Null,
        }
    }

    fn settle_stub(e: &mut Engine, inst: &InstanceRef, kind: NodeKind, approve: bool, op: Option<&str>) {
        match (kind, approve) {
            (NodeKind::Ask, true) => {
                let typed = e.ask_specs().get(&inst.site_id).map(|s| s.typed).unwrap_or(false);
                if typed {
                    // analysis mode's validator accepts every payload; the stub stands in for the model's answer
                    e.ask_submit_attempted(inst, &Json::Null);
                } else {
                    // distinctive per site so the projection's result-in-input taint can see the flow
                    let stub_answer = format!("stub-answer-{}-{}", inst.site_id, inst.ordinal);
                    e.ask_turn_ended(inst, &stub_answer);
                }
            }
            (NodeKind::Ask, false) => {
                e.fail_node(inst, WorkflowError::new(ErrorCode::Cancelled, "analysis stub: ask denied"));
            }
            (NodeKind::WorldRead, true) => e.world_read_done(inst, crate::engine::WorldOutcome::Ok(world_stub(op.unwrap_or("")))),
            (NodeKind::WorldRead, false) => {
                e.world_read_done(inst, crate::engine::WorldOutcome::Err(WorkflowError::new(ErrorCode::Cancelled, "analysis stub: read denied")))
            }
            // world.run is refused in analysis (and on device): fail it in every policy
            (NodeKind::WorldRun, _) => {
                e.world_read_done(inst, crate::engine::WorldOutcome::Err(WorkflowError::new(ErrorCode::DriverError, "world.run is not available in analysis")))
            }
            _ => {}
        }
    }

    /// Drive one recording to settlement. A run parked with no live nodes and no open holes hits
    /// the reference's own hang (a promise nothing resolves); the recording stops there with the
    /// graph of what issued before the hang.
    pub fn record_run(script_ts: &str, policy: StubPolicy) -> Result<Recording, WorkflowError> {
        // The driver takes already-stripped JS; run the same front end the production path uses
        // (this is what lowers hole<T>(...) to __host.hole and erases ask result types).
        let (js, diags, _hash) = crate::script::TsFrontEnd::compile(script_ts);
        let script_js = js.ok_or_else(|| WorkflowError {
            code: ErrorCode::ValidationFailed,
            message: format!("script does not compile: {}", diags.first().map(|d| d.message.as_str()).unwrap_or("unknown")),
            violations: None,
            final_text: None,
            mismatch: None,
            provider_stop: None,
        })?;
        let script_js = script_js.as_str();
        let events = Arc::new(Mutex::new(vec![]));
        let cfg = EngineConfig::new("analysis-1", Caps { max_concurrency: 64 }, Box::new(|_s, _v| vec![]));
        let e = Engine::new(cfg, Box::new(MemoryJournal::new()), Box::new(RecDriver(events.clone())))?;
        let mut d = ScriptDriver::new(e, script_js.to_string(), SandboxLimits::default())?;
        let mut stubbed: Vec<String> = vec![];
        let mut mixed_idx = 0u32;
        loop {
            match d.drive()? {
                DriveOutcome::Settled => break,
                DriveOutcome::Parked => {
                    let holes = d.with_engine_mut(|e| e.stub_open_holes());
                    if !holes.is_empty() {
                        stubbed.extend(holes);
                        continue;
                    }
                    let lives: Vec<(InstanceRef, NodeKind, Option<String>)> = d.with_engine(|e| {
                        e.nodes(&NODE_KINDS, false)
                            .into_iter()
                            .filter(|n| n.status == NodeStatus::Running)
                            .map(|n| {
                                let op = n.input.as_ref().and_then(|i| i.get("op")).and_then(Json::as_str).map(str::to_string);
                                (n.instance(), n.kind, op)
                            })
                            .collect()
                    });
                    if lives.is_empty() {
                        break;
                    }
                    for (inst, kind, op) in lives {
                        let approve = match policy {
                            StubPolicy::Approve => true,
                            StubPolicy::Deny => false,
                            StubPolicy::Mixed => {
                                mixed_idx += 1;
                                mixed_idx % 2 == 1
                            }
                        };
                        stubbed.push(inst.site_id.clone());
                        d.with_engine_mut(|e| settle_stub(e, &inst, kind, approve, op.as_deref()));
                    }
                }
            }
        }
        let (status, nodes, actors, artifact, error) = d.with_engine(|e| {
            let (artifact, error) = match e.settlement() {
                Some(RunSettlement::Completed { artifact }) => (Some(artifact.clone()), None),
                Some(RunSettlement::Errored { error }) => (None, Some(error.message.clone())),
                _ => (None, None),
            };
            (
                e.status(),
                e.nodes(&NODE_KINDS, true),
                e.journal().list_actors(e.run_id(), None, true),
                artifact,
                error,
            )
        });
        stubbed.sort();
        stubbed.dedup();
        let events = events.lock().unwrap_or_else(|x| x.into_inner()).clone();
        let locs = d.site_locs().into_iter().collect();
        Ok(Recording { status, nodes, actors, events, artifact, error, stubbed_sites: stubbed, locs })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn records_a_simple_run() {
            let js = r#"const a = agent("helper"); const ans = await a.ask("say hi"); report({answer: ans}); return ans;"#;
            let r = record_run(js, StubPolicy::Approve).unwrap();
            assert_eq!(r.status, RunStatus::Completed, "error: {:?}", r.error);
            assert!(matches!(&r.artifact, Some(serde_json::Value::String(a)) if a.starts_with("stub-answer-")), "artifact: {:?}", r.artifact);
            assert_eq!(r.actors.len(), 1);
            let kinds: Vec<_> = r.nodes.iter().map(|n| n.kind).collect();
            assert!(kinds.contains(&NodeKind::Ask) && kinds.contains(&NodeKind::Report), "{kinds:?}");
        }

        #[test]
        fn deny_policy_takes_the_other_arm() {
            let js = r#"const a = agent("x"); let r; try { r = await a.ask("go"); } catch (e) { r = "denied"; } return r;"#;
            let ok = record_run(js, StubPolicy::Approve).unwrap();
            assert!(matches!(&ok.artifact, Some(serde_json::Value::String(a)) if a.starts_with("stub-answer-")));
            let no = record_run(js, StubPolicy::Deny).unwrap();
            assert_eq!(no.artifact, Some(json!("denied")), "error: {:?}", no.error);
        }
    }
}

/// o130: one branch arm (a braced then / else block, or the holder of an `else if` chain).
/// Positions are 1-based (line, column) in the author's script.
#[derive(Debug, Clone)]
pub struct IfArm {
    /// Region loc: the `{` of a block arm, the `if` keyword of an else-if holder.
    pub loc: (u32, u32),
    pub end: (u32, u32),
    /// True for the else-if holder (it only contains the nested arms).
    pub holder: bool,
}

/// One if / else-if / else chain: the condition texts and the LEAF arms (blocks with bodies).
#[derive(Debug, Clone)]
pub struct IfStmt {
    pub start: (u32, u32),
    pub end: (u32, u32),
    /// Condition source spans as ((start line, col), (end line, col)), one per `if`/`else if`.
    pub conds: Vec<((u32, u32), (u32, u32))>,
    /// Indices into the arm list of each leaf block arm, in source order.
    pub leaves: Vec<usize>,
    pub has_else: bool,
}

fn ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
}

fn word_at(script: &str, at: usize, w: &str) -> bool {
    let b = script.as_bytes();
    script[at..].starts_with(w) && (at + w.len() >= b.len() || !ident_byte(b[at + w.len()])) && (at == 0 || !ident_byte(b[at - 1]))
}

/// `if` statements with braced bodies (braceless bodies are not recognised: no region, the
/// recording keeps them in the enclosing region). Text heuristic: strings/comments containing
/// `if (...) {` can false-positive; harmless unless a recorded step lies inside.
pub fn if_statements(script: &str) -> (Vec<IfArm>, Vec<IfStmt>) {
    use super::{line_col, match_close};
    let bytes = script.as_bytes();
    let mut arms: Vec<IfArm> = vec![];
    let mut stmts: Vec<IfStmt> = vec![];
    let mut consumed: std::collections::BTreeSet<usize> = Default::default();
    let skip_ws = |mut i: usize| {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        i
    };
    let mut from = 0;
    while let Some(off) = script[from..].find("if") {
        let at = from + off;
        from = at + 2;
        if consumed.contains(&at) || !word_at(script, at, "if") {
            continue;
        }
        let mut stmt = IfStmt { start: line_col(script, at), end: (0, 0), conds: vec![], leaves: vec![], has_else: false };
        let mut cur = at; // position of the current `if` keyword
        let mut holders: Vec<usize> = vec![];
        let mut end_byte;
        let ok = loop {
            let open = skip_ws(cur + 2);
            if open >= bytes.len() || bytes[open] != b'(' {
                break false;
            }
            let Some(close) = match_close(bytes, open) else { break false };
            stmt.conds.push((line_col(script, open + 1), line_col(script, close)));
            let b = skip_ws(close + 1);
            if b >= bytes.len() || bytes[b] != b'{' {
                break false;
            }
            let Some(bc) = match_close(bytes, b) else { break false };
            arms.push(IfArm { loc: line_col(script, b), end: line_col(script, bc), holder: false });
            stmt.leaves.push(arms.len() - 1);
            end_byte = bc + 1;
            let e = skip_ws(end_byte);
            if e < bytes.len() && word_at(script, e, "else") {
                let n = skip_ws(e + 4);
                if n < bytes.len() && word_at(script, n, "if") {
                    consumed.insert(n);
                    arms.push(IfArm { loc: line_col(script, n), end: (0, 0), holder: true });
                    holders.push(arms.len() - 1);
                    cur = n;
                    continue;
                }
                if n < bytes.len() && bytes[n] == b'{' {
                    if let Some(ec) = match_close(bytes, n) {
                        arms.push(IfArm { loc: line_col(script, n), end: line_col(script, ec), holder: false });
                        stmt.leaves.push(arms.len() - 1);
                        stmt.has_else = true;
                        end_byte = ec + 1;
                    }
                }
            }
            break true;
        };
        if !ok {
            // malformed / braceless: drop what this chain pushed
            for h in &holders {
                arms[*h].end = (0, 0);
            }
            if stmt.leaves.is_empty() {
                continue;
            }
            end_byte = arms[*stmt.leaves.last().unwrap()].end.0 as usize; // unused below
            let _ = end_byte;
        }
        stmt.end = line_col(script, {
            // end of the last leaf (its closing brace)
            let last = *stmt.leaves.last().unwrap();
            let (l, c) = arms[last].end;
            let mut off = 0usize;
            for _ in 1..l {
                off += script[off..].find('\n').map(|n| n + 1).unwrap_or(0);
            }
            off + c as usize - 1
        });
        for h in &holders {
            arms[*h].end = stmt.end;
        }
        stmts.push(stmt);
    }
    (arms, stmts)
}

/// o126: static loop scan — the recording can't see control flow, so loop regions come from
/// the source: `for`/`while` headers at line start + brace matching give (header line,
/// column, end line), 1-based. Heuristic: a lone brace inside a string/comment can shift an
/// end line; conventional braced-loop style is exact. Brace-less one-line bodies get no span.
pub(crate) fn loop_spans(script: &str) -> Vec<(u32, u32, u32)> {
    let lines: Vec<&str> = script.lines().collect();
    let mut spans = vec![];
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim_start();
        let kw = if t.starts_with("for") {
            Some(3)
        } else if t.starts_with("while") {
            Some(5)
        } else {
            None
        };
        let Some(n) = kw else { continue };
        let boundary = t.chars().nth(n).is_some_and(|c| !(c.is_ascii_alphanumeric() || c == '_' || c == '$'));
        if !boundary {
            continue;
        }
        let mut depth = 0i32;
        let mut started = false;
        let mut end = i;
        'scan: for (li, l) in lines.iter().enumerate().skip(i) {
            for c in l.chars() {
                if c == '{' {
                    depth += 1;
                    started = true;
                } else if c == '}' {
                    depth -= 1;
                }
                if started && depth == 0 {
                    end = li;
                    break 'scan;
                }
            }
        }
        if started {
            spans.push((i as u32 + 1, (line.len() - t.len()) as u32 + 1, end as u32 + 1));
        }
    }
    spans.sort_by_key(|s| s.0);
    spans
}

/// o131: branch statements inside a loop/fanout whose flow the nested rewrite does NOT
/// model: a sibling branch statement or a nested loop/fanout shares the same body. Their
/// flow edges stay the recording's raw union; surface the statement's (line, column) so the
/// caller can say so (9099 notice) instead of leaving the graph silently approximate.
pub fn unmodelled_nested_branch_flow(script: &str, g: &AnalysisGraphs) -> Vec<(u32, u32)> {
    let (arms, stmts) = if_statements(script);
    if stmts.is_empty() || g.causality.steps.is_empty() {
        return vec![];
    }
    let inside = |p: (u32, u32), a: &IfArm| a.loc <= p && p <= a.end;
    let used: Vec<bool> =
        arms.iter().map(|a| g.causality.steps.iter().any(|s| s.kind != StepKind::Hole && inside((s.loc.line, s.loc.column), a))).collect();
    // enclosing loop / fanout spans (line granularity), recomputed like apply_branch_regions
    let mut outer: Vec<(u32, u32)> = vec![];
    for sp in loop_spans(script) {
        if g.causality.steps.iter().any(|s| sp.0 <= s.loc.line && s.loc.line <= sp.2) {
            outer.push((sp.0, sp.2));
        }
    }
    for sp in fanout_map_spans(script) {
        if g.causality.steps.iter().any(|s| s.kind != StepKind::Hole && sp.line <= s.loc.line && s.loc.line <= sp.end_line) {
            outer.push((sp.line, sp.end_line));
        }
    }
    let mut out = vec![];
    for stmt in &stmts {
        let leaf_used: Vec<usize> = stmt.leaves.iter().copied().filter(|i| used[*i]).collect();
        if leaf_used.is_empty() {
            continue;
        }
        let Some(outer_r) = outer
            .iter()
            .filter(|o| o.0 <= stmt.start.0 && stmt.end.0 <= o.1)
            .min_by_key(|o| o.1 - o.0)
            .copied()
        else {
            continue;
        };
        let sibling_branch = stmts.iter().any(|t| {
            t.start != stmt.start
                && outer_r.0 <= t.start.0
                && t.end.0 <= outer_r.1
                && t.leaves.iter().any(|li| used[*li])
        });
        let nested_region = outer.iter().any(|o| *o != outer_r && outer_r.0 < o.0 && o.1 <= outer_r.1);
        // no recorded step in any arm: the unreached-arm notice already says so
        let any_step = leaf_used.iter().any(|&li| {
            g.causality.steps.iter().any(|s| s.kind != StepKind::Hole && inside((s.loc.line, s.loc.column), &arms[li]))
        });
        if (sibling_branch || nested_region) && any_step {
            out.push(stmt.start);
        }
    }
    out
}

/// o130: braced if/else arms that mention a site primitive in the source but hold NO recorded
/// step. The recording runs the script against stub policies; an arm no policy reaches leaves
/// no trace in the graph, so the graph would look complete while missing it. Returns each such
/// arm's (line, column) so the caller can surface it (code 9099) instead of staying silent.
pub fn unreached_branch_arms(script: &str, g: &AnalysisGraphs) -> Vec<(u32, u32)> {
    let (arms, _) = if_statements(script);
    let lines: Vec<&str> = script.lines().collect();
    let mut out = vec![];
    for a in arms.iter().filter(|a| !a.holder) {
        let text = (a.loc.0..=a.end.0).filter_map(|l| lines.get(l as usize - 1)).copied().collect::<Vec<_>>().join("\n");
        let has_site = text.contains(".ask(") || text.contains("world.") || text.contains("agent(");
        let has_step = g.causality.steps.iter().any(|s| a.loc <= (s.loc.line, s.loc.column) && (s.loc.line, s.loc.column) <= a.end);
        if has_site && !has_step {
            out.push(a.loc);
        }
    }
    out
}

/// o128: one `.map(` fanout call whose callback body mentions a site primitive. Span =
/// (receiver line, receiver column, end line). Text heuristic like the 9099 warning scan:
/// paren matching does not skip strings/comments; conventional style is exact.
pub struct FanoutSpan {
    pub line: u32,
    pub col: u32,
    pub end_line: u32,
    /// The callback creates an agent — recorded flat (the reference rejects fixed-name
    /// agents in loops/fanouts with 9006); the 9099 warning stays for this case.
    pub has_agent: bool,
    /// The callback body has an explicit `return` — the reference marks the tail's join
    /// edge via "return" then (an expression-bodied callback joins without via).
    pub has_return: bool,
}

/// `.map(` calls whose callback text mentions a site primitive (`.ask(`, `world.`, `agent(`),
/// in source order. Shared by the recording analyzer's region building and the 9099 warning so
/// the warning can never linger over a case the analyzer actually handles.
pub fn fanout_map_spans(script: &str) -> Vec<FanoutSpan> {
    let bytes = script.as_bytes();
    let mut out = Vec::new();
    let mut search_from = 0usize;
    while let Some(off) = script[search_from..].find(".map(") {
        let at = search_from + off;
        let open = at + 4;
        let mut depth = 0i32;
        let mut end = None;
        for (i, &b) in bytes.iter().enumerate().skip(open) {
            match b {
                b'(' | b'{' | b'[' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(i);
                        break;
                    }
                }
                b'}' | b']' => depth -= 1,
                _ => {}
            }
        }
        let inner = &script[open + 1..end.unwrap_or(script.len())];
        if inner.contains(".ask(") || inner.contains("agent(") || inner.contains("world.") {
            // receiver start: walk back over the identifier before the dot
            let mut rs = at;
            while rs > 0 && (bytes[rs - 1].is_ascii_alphanumeric() || matches!(bytes[rs - 1], b'_' | b'$')) {
                rs -= 1;
            }
            let line = script[..rs].matches('\n').count() as u32 + 1;
            let line_start = script[..rs].rfind('\n').map(|i| i + 1).unwrap_or(0) as u32;
            let col = rs as u32 - line_start + 1;
            let end_line = match end {
                Some(e) => script[..e].matches('\n').count() as u32 + 1,
                None => script.matches('\n').count() as u32 + 1,
            };
            out.push(FanoutSpan { line, col, end_line, has_agent: inner.contains("agent("), has_return: inner.contains("return") });
        }
        search_from = end.unwrap_or(script.len()).max(at + 5);
    }
    out
}

#[cfg(feature = "quickjs")]
pub mod project {
    //! Journal -> projection graphs (o121), reference semantics where the recording can see them:
    //! fifo edges per actor chain, `data` edges by result-in-input containment, sink fed by the
    //! nodes whose result IS the returned artifact, flow `next`/`jump via return`/`may-throw`
    //! from observed runs, handoff participants per (phase, lane). RECORDING-SEMANTIC DIVERGENCES
    //! from the static analyzer (documented, golden-diff-normalized): step `label` is the lane
    //! name (the binding identifier is invisible at runtime), `loc` is a placeholder until the
    //! facade captures call sites, `certainty` is coverage over the 3 policy runs (static
    //! reachability in the reference), loop regions come from a static source scan (apply_loop_regions), and `may-throw` only
    //! covers arms some policy run actually failed.
    use super::record::{record_run, Recording, StubPolicy};
    use super::*;
    use crate::errors::WorkflowError;
    use crate::types::{NodeKind, NodeRecord, NodeStatus};
    use std::collections::{BTreeMap, BTreeSet};

    /// The facade mints `agent#N` / `read#N`; the reference vocabulary says `actor#N` /
    /// `world-read#N`. Translate at the projection boundary.
    fn ref_id(site_id: &str) -> String {
        match site_id.split_once('#') {
            Some(("agent", n)) => format!("actor#{n}"),
            Some(("read", n)) => format!("world-read#{n}"),
            _ => site_id.to_string(),
        }
    }

    fn placeholder_loc() -> SiteLoc {
        SiteLoc { line: 1, column: 1 }
    }

    fn loc_of(locs: &std::collections::BTreeMap<String, (u32, u32)>, facade_site_id: &str) -> SiteLoc {
        locs
            .get(facade_site_id)
            .map(|&(line, column)| SiteLoc { line, column })
            .unwrap_or_else(placeholder_loc)
    }

    fn json_type(v: &serde_json::Value) -> &'static str {
        match v {
            serde_json::Value::Null => "null",
            serde_json::Value::Bool(_) => "boolean",
            serde_json::Value::Number(_) => "number",
            serde_json::Value::String(_) => "string",
            serde_json::Value::Array(_) => "array",
            serde_json::Value::Object(_) => "object",
        }
    }

    /// One node whose settled result feeds a later node's instructions: the recording's
    /// approximation of the reference's static taint. Short results (< 8 chars) are ignored to
    /// keep accidental substring hits out.
    fn result_text(n: &NodeRecord) -> Option<String> {
        match n.result.as_ref()? {
            serde_json::Value::String(s) if s.len() >= 8 => Some(s.clone()),
            _ => None,
        }
    }

    fn instructions_of(n: &NodeRecord) -> Option<&str> {
        n.input.as_ref()?.get("instructions")?.as_str()
    }

    #[derive(Default)]
    struct OneRun {
        steps: Vec<Step>,
        lanes: Vec<Lane>,
        phases: Vec<Phase>,
        phase_of_step: BTreeMap<String, String>,
        edges: Vec<OrderEdge>,
        /// (from, to, value type) for data edges — handoff types need it.
        data_edges: Vec<(String, String, String)>,
        holes: Vec<FlowHole>,
        sink: Option<Sink>,
        flow_nodes: Vec<FlowNode>,
        flow_edges: Vec<FlowEdge>,
    }

    fn project_one(r: &Recording) -> OneRun {
        let mut out = OneRun::default();
        let mut lanes: Vec<Lane> = r
            .actors
            .iter()
            .map(|a| Lane { id: ref_id(&a.site_id), name: a.name.clone(), name_pattern: None, loc: r.locs.get(&a.site_id).map(|&(line, column)| SiteLoc { line, column }), families: None })
            .collect();
        let lane_name: BTreeMap<String, String> = r
            .actors
            .iter()
            .map(|a| (ref_id(&a.site_id), a.name.clone().unwrap_or_else(|| ref_id(&a.site_id))))
            .collect();

        // Phases from phase-entered events, first-reach order.
        let mut ordinal: BTreeMap<String, u32> = BTreeMap::new();
        for e in &r.events {
            if e.get("type").and_then(serde_json::Value::as_str) == Some("phase-entered") {
                if let Some(name) = e.get("name").and_then(serde_json::Value::as_str) {
                    if !ordinal.contains_key(name) {
                        let n = ordinal.len() as u32 + 1;
                        ordinal.insert(name.to_string(), n);
                        out.phases.push(Phase { id: format!("phase#{n}"), name: Some(name.to_string()), loc: None, fill: None });
                    }
                }
            }
        }
        // Current-phase-at-issue, walked against node-queued events.
        let mut current: Option<String> = None;
        let mut phase_of_site: BTreeMap<String, String> = BTreeMap::new();
        {
            let mut evs = r.events.iter();
            for n in &r.nodes {
                for e in evs.by_ref() {
                    if e.get("type").and_then(serde_json::Value::as_str) == Some("phase-entered") {
                        current = e.get("name").and_then(serde_json::Value::as_str).and_then(|nm| ordinal.get(nm)).map(|i| format!("phase#{i}"));
                    }
                    if e.get("type").and_then(serde_json::Value::as_str) == Some("node-queued")
                        && e.pointer("/instance/siteId").and_then(serde_json::Value::as_str) == Some(n.site_id.as_str())
                    {
                        break;
                    }
                }
                if let Some(c) = &current {
                    // o126: a repeated (looped) site keeps the phase of its FIRST execution
                    phase_of_site.entry(n.site_id.clone()).or_insert_with(|| c.clone());
                }
            }
        }

        let mut has_world = false;
        let mut issue_instances: Vec<(String, String)> = vec![]; // (flow node id, site ref id), first appearance per site
        let mut seen_sites: BTreeSet<String> = BTreeSet::new(); // o126: one step/flow node per call site
        for n in &r.nodes {
            let (kind, lane) = match n.kind {
                NodeKind::Ask => (
                    StepKind::Ask,
                    n.actor_site_id.as_deref().map(ref_id).unwrap_or_else(|| UNKNOWN_LANE.to_string()),
                ),
                NodeKind::WorldRead | NodeKind::WorldRun => {
                    has_world = true;
                    (StepKind::WorldRead, WORKSPACE_LANE.to_string())
                }
                NodeKind::Report | NodeKind::Artifact => continue,
            };
            let id = ref_id(&n.site_id);
            if !seen_sites.insert(id.clone()) {
                continue; // o126: a loop's repeat executions of one call site collapse to its first node
            }
            let step_loc = loc_of(&r.locs, &n.site_id);
            let label = match n.kind {
                NodeKind::Ask => lane_name.get(&lane).cloned().unwrap_or_else(|| id.clone()),
                _ => n.input.as_ref().and_then(|i| i.get("op")).and_then(serde_json::Value::as_str).unwrap_or(&id).to_string(),
            };
            let phase = phase_of_site.get(&n.site_id).cloned();
            out.steps.push(Step {
                id: id.clone(),
                kind,
                label,
                label_pattern: None,
                lane: lane.clone(),
                lanes: None,
                source: None,
                region: SEQ_ROOT.to_string(),
                certainty: Certainty::Always,
                phase: phase.clone(),
                repeat: None,
                fill: None,
                loc: step_loc,
            });
            let fid = format!("{}@{}", id, n.ordinal);
            out.flow_nodes.push(FlowNode {
                id: fid.clone(),
                kind: FlowNodeKind::Issue,
                site: Some(id.clone()),
                phase: phase.clone().unwrap_or_else(|| UNPHASED.to_string()),
                alongside: None,
                detached: None,
            });
            issue_instances.push((fid, id));
        }
        // fifo per actor chain (issue order within the run).
        let mut per_actor: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for s in &out.steps {
            if s.kind == StepKind::Ask {
                per_actor.entry(s.lane.clone()).or_default().push(s.id.clone());
            }
        }
        for chain in per_actor.values() {
            for w in chain.windows(2) {
                out.edges.push(OrderEdge { from: w[0].clone(), to: w[1].clone(), kind: OrderKind::Fifo, certainty: Certainty::Always, exact: None });
            }
        }
        // data edges: a later node's instructions contain an earlier node's string result.
        let producers: Vec<&NodeRecord> = r.nodes.iter().filter(|n| matches!(n.kind, NodeKind::Ask | NodeKind::WorldRead)).collect();
        for (yi, y) in producers.iter().enumerate() {
            let Some(instr) = instructions_of(y) else { continue };
            for x in &producers[..yi] {
                let Some(res) = result_text(x) else { continue };
                if instr.contains(&res) {
                    let (from, to) = (ref_id(&x.site_id), ref_id(&y.site_id));
                    if from != to && !out.edges.iter().any(|e| e.from == from && e.to == to && e.kind == OrderKind::Data) {
                        out.edges.push(OrderEdge { from: from.clone(), to: to.clone(), kind: OrderKind::Data, certainty: Certainty::Always, exact: Some(true) });
                        out.data_edges.push((from, to, json_type(x.result.as_ref().unwrap()).to_string()));
                    }
                }
            }
        }
        // flow edges: next between consecutive issue instances in run order.
        for w in issue_instances.windows(2) {
            out.flow_edges.push(FlowEdge { from: w[0].0.clone(), to: w[1].0.clone(), kind: FlowEdgeKind::Next, via: None });
        }
        if let Some(first) = issue_instances.first() {
            out.flow_edges.push(FlowEdge { from: "entry".into(), to: first.0.clone(), kind: FlowEdgeKind::Next, via: None });
        }
        // may-throw: ask instances observed failing (the deny arm) jump to sink on throw.
        for n in &r.nodes {
            if n.kind == NodeKind::Ask && n.status == NodeStatus::Failed {
                out.flow_edges.push(FlowEdge { from: format!("{}@{}", ref_id(&n.site_id), n.ordinal), to: "sink".into(), kind: FlowEdgeKind::MayThrow, via: None });
            }
        }
        // sink + jump via return: the nodes whose settled result IS the run artifact.
        if let Some(a) = &r.artifact {
            if !a.is_null() {
                let mut fed: Vec<String> = vec![];
                for n in &r.nodes {
                    if matches!(n.kind, NodeKind::Ask | NodeKind::WorldRead) && n.status == NodeStatus::Completed && n.result.as_ref() == Some(a) {
                        let id = ref_id(&n.site_id);
                        if fed.contains(&id) {
                            continue; // o126: one feeder per site, not per execution
                        }
                        fed.push(id);
                        out.flow_edges.push(FlowEdge { from: format!("{}@{}", ref_id(&n.site_id), n.ordinal), to: "sink".into(), kind: FlowEdgeKind::Jump, via: Some(FlowVia::Return) });
                    }
                }
                if !fed.is_empty() {
                    out.sink = Some(Sink { fed_by: fed });
                }
            }
        }
        // o126: a script that ends without returning the last site's result still reaches the
        // sink — straight-line fall-through (reference flow edge kind "next"). Completed runs
        // only: a policy-failed run reaches the sink through its may-throw edges, not fall-through.
        if r.status == crate::types::RunStatus::Completed {
            if let Some((last_fid, _)) = issue_instances.last() {
            let lf = last_fid.clone();
            if !out.flow_edges.iter().any(|e| e.from == lf && e.to == "sink") {
                out.flow_edges.push(FlowEdge { from: lf, to: "sink".into(), kind: FlowEdgeKind::Next, via: None });
            }
            }
        }
        // Open holes (no fills occur in analysis recordings).
        let mut hole_seen: BTreeSet<String> = BTreeSet::new();
        for e in &r.events {
            if e.get("type").and_then(serde_json::Value::as_str) == Some("hole-reached") {
                let site = e.pointer("/instance/siteId").and_then(serde_json::Value::as_str).unwrap_or("").to_string();
                let name = e.get("name").and_then(serde_json::Value::as_str).unwrap_or("").to_string();
                if !site.is_empty() && hole_seen.insert(site.clone()) {
                    out.holes.push(FlowHole { site_id: site.clone(), name: name.clone(), type_text: "unknown".into(), phase: None, tail: None });
                    let hole_loc = loc_of(&r.locs, &site);
                    out.steps.push(Step {
                        id: site.clone(),
                        kind: StepKind::Hole,
                        label: name,
                        label_pattern: None,
                        loc: hole_loc,
                        lane: MAIN_LANE.into(),
                        lanes: None,
                        source: None,
                        region: SEQ_ROOT.into(),
                        certainty: Certainty::Always,
                        phase: None,
                        repeat: None,
                        fill: None,
                    });
                }
            }
        }
        if has_world && !lanes.iter().any(|l| l.id == WORKSPACE_LANE) {
            lanes.push(Lane { id: WORKSPACE_LANE.into(), name: None, name_pattern: None, loc: None, families: None });
        }
        if !out.holes.is_empty() && !lanes.iter().any(|l| l.id == MAIN_LANE) {
            lanes.push(Lane { id: MAIN_LANE.into(), name: None, name_pattern: None, loc: None, families: None });
        }
        out.lanes = lanes;
        out
    }

    fn merge_into(base: &mut OneRun, other: OneRun) {
        let mut have: BTreeSet<String> = base.steps.iter().map(|s| s.id.clone()).collect();
        for st in other.steps {
            if have.insert(st.id.clone()) {
                base.steps.push(st);
            }
        }
        let mut have_l: BTreeSet<String> = base.lanes.iter().map(|l| l.id.clone()).collect();
        for l in other.lanes {
            if have_l.insert(l.id.clone()) {
                base.lanes.push(l);
            } else if l.loc.is_some() {
                if let Some(b) = base.lanes.iter_mut().find(|b| b.id == l.id) {
                    if b.loc.is_none() {
                        b.loc = l.loc;
                    }
                }
            }
        }
        let mut have_p: BTreeSet<String> = base.phases.iter().map(|p| p.id.clone()).collect();
        for p in other.phases {
            if have_p.insert(p.id.clone()) {
                base.phases.push(p);
            }
        }
        for (k, v) in other.phase_of_step {
            base.phase_of_step.entry(k).or_insert(v);
        }
        let mut have_e: BTreeSet<(String, String, String)> = base.edges.iter().map(|e| (e.from.clone(), e.to.clone(), format!("{:?}", e.kind))).collect();
        for e in other.edges {
            if have_e.insert((e.from.clone(), e.to.clone(), format!("{:?}", e.kind))) {
                base.edges.push(e);
            }
        }
        let mut have_d: BTreeSet<(String, String)> = base.data_edges.iter().map(|(a, b, _)| (a.clone(), b.clone())).collect();
        for d in other.data_edges {
            if have_d.insert((d.0.clone(), d.1.clone())) {
                base.data_edges.push(d);
            }
        }
        let mut have_h: BTreeSet<String> = base.holes.iter().map(|h| h.site_id.clone()).collect();
        for h in other.holes {
            if have_h.insert(h.site_id.clone()) {
                base.holes.push(h);
            }
        }
        let mut have_fn: BTreeSet<String> = base.flow_nodes.iter().map(|n| n.id.clone()).collect();
        for n in other.flow_nodes {
            if have_fn.insert(n.id.clone()) {
                base.flow_nodes.push(n);
            }
        }
        let mut have_fe: BTreeSet<(String, String, String)> = base.flow_edges.iter().map(|e| (e.from.clone(), e.to.clone(), format!("{:?}", e.kind))).collect();
        for e in other.flow_edges {
            if have_fe.insert((e.from.clone(), e.to.clone(), format!("{:?}", e.kind))) {
                base.flow_edges.push(e);
            }
        }
        if let Some(s2) = other.sink {
            match &mut base.sink {
                None => base.sink = Some(s2),
                Some(s1) => {
                    for f in s2.fed_by {
                        if !s1.fed_by.contains(&f) {
                            s1.fed_by.push(f);
                        }
                    }
                }
            }
        }
    }

    /// QuickJS's frame column lands on the last-evaluated argument sub-expression when the call
    /// has non-trivial args (`b.ask("build " + plan)` -> the `plan` column), while the reference's
    /// static analyzer reports the callee start. Snap each captured column to the rightmost
    /// call-expression start (`ident(`) at or before it on the same source line. Hole sites are
    /// lowered by strip (columns shift), so their locs stay approximate — documented divergence.
    fn adjust_locs(script: &str, graphs: &mut AnalysisGraphs) {
        let lines: Vec<&str> = script.lines().collect();
        let snap = |loc: &mut SiteLoc| {
            let Some(line) = lines.get(loc.line as usize - 1) else { return };
            // o130: the stripped JS drops each line's leading indentation, so a raw column inside an
            // indented block is short by that indent; restore it before snapping to the call.
            loc.column += (line.len() - line.trim_start().len()) as u32;
            let mut best: Option<u32> = None;
            let bytes = line.as_bytes();
            let mut i = 0usize;
            while i < bytes.len() {
                let c = bytes[i] as char;
                if c == '(' {
                    // walk back over the identifier
                    let mut j = i;
                    while j > 0 && {
                        let p = bytes[j - 1] as char;
                        p.is_ascii_alphanumeric() || p == '_' || p == '$'
                    } {
                        j -= 1;
                    }
                    if j < i {
                        let col = (j + 1) as u32;
                        if col <= loc.column {
                            best = Some(col);
                        }
                    }
                }
                i += 1;
                if i as u32 > loc.column + 1 {
                    break;
                }
            }
            if let Some(col) = best {
                loc.column = col;
            }
        };
        for s in &mut graphs.causality.steps {
            snap(&mut s.loc);
        }
        for l in &mut graphs.causality.lanes {
            if let Some(loc) = &mut l.loc {
                snap(loc);
            }
        }
    }


    /// o126: assign loop regions onto the recorded union (reference: causality-graph-types.ts).
    /// A step whose call-site line falls inside a span joins its innermost loop region with
    /// `repeat: serial`; each region with body sites adds a causality `carry` edge body-tail ->
    /// body-head and flow `loop` (tail -> head) plus `exit` edges (tail -> after-region and
    /// pre-head -> after-region, replacing the tail's plain next/fall-through route). Region
    /// numbering follows header source order, matching the reference's static walk.
    fn apply_loop_regions(script: &str, graphs: &mut AnalysisGraphs) {
        let spans = loop_spans(script);
        if spans.is_empty() || graphs.causality.steps.is_empty() {
            return;
        }
        let step_line = |s: &Step| s.loc.line;
        let contains = |sp: &(u32, u32, u32), line: u32| sp.0 <= line && line <= sp.2;
        // a span is used when it contains at least one step's call site (directly or via nesting)
        let used: Vec<bool> = spans
            .iter()
            .map(|sp| graphs.causality.steps.iter().any(|s| contains(sp, step_line(s))))
            .collect();
        if !used.iter().any(|u| *u) {
            return;
        }
        // region ids in header source order over used spans
        let mut region_id: Vec<Option<String>> = vec![None; spans.len()];
        let mut n = 0u32;
        for (i, u) in used.iter().enumerate() {
            if *u {
                n += 1;
                region_id[i] = Some(format!("loop#{n}"));
            }
        }
        // parent: innermost other used span strictly containing this span's header
        let parent_of = |i: usize| -> Option<String> {
            let mut best: Option<usize> = None;
            for (j, sp) in spans.iter().enumerate() {
                if j == i || !used[j] {
                    continue;
                }
                if sp.0 < spans[i].0 && contains(sp, spans[i].2) {
                    if best.is_none_or(|b| (sp.2 - sp.0) < (spans[b].2 - spans[b].0)) {
                        best = Some(j);
                    }
                }
            }
            best.and_then(|b| region_id[b].clone())
        };
        for (i, sp) in spans.iter().enumerate() {
            if !used[i] {
                continue;
            }
            graphs.causality.regions.push(Region {
                id: region_id[i].clone().unwrap(),
                kind: RegionKind::Loop,
                parent: Some(parent_of(i).unwrap_or_else(|| SEQ_ROOT.to_string())),
                loc: Some(SiteLoc { line: sp.0, column: sp.1 }),
                bound: None,
                label: None,
            });
        }
        // innermost used span per step; region + repeat
        let mut span_of_step: Vec<Option<usize>> = vec![];
        for s in &mut graphs.causality.steps {
            let mut inner: Option<usize> = None;
            for (i, sp) in spans.iter().enumerate() {
                if used[i] && contains(sp, s.loc.line) {
                    if inner.is_none_or(|b| (sp.2 - sp.0) < (spans[b].2 - spans[b].0)) {
                        inner = Some(i);
                    }
                }
            }
            if let Some(i) = inner {
                if s.kind != StepKind::Hole {
                    s.region = region_id[i].clone().unwrap();
                    s.repeat = Some(RepeatKind::Serial);
                }
            }
            span_of_step.push(inner);
        }
        // per used span with DIRECT body steps: carry + flow loop/exit edges
        let chain: Vec<String> = graphs.flow.nodes.iter().map(|n| n.id.clone()).collect();
        let node_site = |node_id: &str| node_id.split('@').next().unwrap_or(node_id).to_string();
        for (i, _sp) in spans.iter().enumerate() {
            if !used[i] {
                continue;
            }
            let mut body_loc: Vec<(u32, u32, String)> = graphs
                .causality
                .steps
                .iter()
                .enumerate()
                .filter(|(si, s)| span_of_step[*si] == Some(i) && s.kind != StepKind::Hole)
                .map(|(_, s)| (s.loc.line, s.loc.column, s.id.clone()))
                .collect();
            body_loc.sort(); // o131: source order, not first-execution order
            let body: Vec<String> = body_loc.into_iter().map(|x| x.2).collect();
            if body.is_empty() {
                continue;
            }
            let (head_site, tail_site) = (body[0].clone(), body[body.len() - 1].clone());
            // carry: body tail -> body head (dedup against existing edges)
            if !graphs.causality.edges.iter().any(|e| e.from == tail_site && e.to == head_site && e.kind == OrderKind::Carry) {
                graphs.causality.edges.push(OrderEdge {
                    from: tail_site.clone(),
                    to: head_site.clone(),
                    kind: OrderKind::Carry,
                    certainty: Certainty::Maybe,
                    exact: None,
                });
            }
            let head_node = format!("{head_site}@1");
            let tail_node = format!("{tail_site}@1");
            // after-node: first chain node after the tail whose site is outside this span
            let tail_pos = chain.iter().position(|n| *n == tail_node);
            let after: String = match tail_pos {
                Some(p) => chain[p + 1..]
                    .iter()
                    .find(|n| {
                        let site = node_site(n);
                        graphs
                            .causality
                            .steps
                            .iter()
                            .find(|s| s.id == site)
                            .is_none_or(|s| !contains(&spans[i], s.loc.line))
                    })
                    .cloned()
                    .unwrap_or_else(|| "sink".into()),
                None => "sink".into(),
            };
            let pre = match chain.iter().position(|n| *n == head_node) {
                Some(0) | None => "entry".to_string(),
                Some(p) => chain[p - 1].clone(),
            };
            // the tail's plain next route to the after-node becomes the region's exit route
            graphs.flow.edges.retain(|e| !(e.from == tail_node && e.to == after && e.kind == FlowEdgeKind::Next));
            for (from, to, kind) in [
                (tail_node.clone(), head_node.clone(), FlowEdgeKind::Loop),
                (tail_node.clone(), after.clone(), FlowEdgeKind::Exit),
                (pre, after.clone(), FlowEdgeKind::Exit),
            ] {
                if (from != to || kind == FlowEdgeKind::Loop)
                    && !graphs.flow.edges.iter().any(|e| e.from == from && e.to == to && e.kind == kind)
                {
                    graphs.flow.edges.push(FlowEdge { from, to, kind, via: None });
                }
            }
        }
    }

    /// o128: Array.map fanout regions (reference region kind "fanout", label "map"). Steps
    /// inside the callback get the innermost fanout region, repeat "serial" and certainty
    /// Maybe (the reference marks fanout bodies maybe: the array can be empty). Causality:
    /// self-carry per direct site and NO fifo between the body's sites — fanout iterations
    /// are independent. Flow: outside next-edges into the head become "fork", the tail's
    /// outward next route becomes "join" (via "return" when the callback body returns
    /// explicitly), and entry jumps to the sink for the zero-item path. The causality sink
    /// is fed by the tail when nothing else feeds it (reference: the join feeds the sink).
    fn apply_fanout_regions(script: &str, graphs: &mut AnalysisGraphs) {
        let spans = super::fanout_map_spans(script);
        if spans.is_empty() || graphs.causality.steps.is_empty() {
            return;
        }
        let loops = loop_spans(script);
        let contains = |line: u32, sp: &super::FanoutSpan| sp.line <= line && line <= sp.end_line;
        let size = |sp: &super::FanoutSpan| sp.end_line - sp.line;
        // used spans: contain at least one non-Hole step
        let used: Vec<bool> = spans
            .iter()
            .map(|sp| graphs.causality.steps.iter().any(|s| s.kind != StepKind::Hole && contains(s.loc.line, sp)))
            .collect();
        if !used.iter().any(|u| *u) {
            return;
        }
        let mut region_id: Vec<Option<String>> = vec![None; spans.len()];
        let mut n = 0u32;
        for (i, u) in used.iter().enumerate() {
            if *u {
                n += 1;
                region_id[i] = Some(format!("fanout#{n}"));
            }
        }
        // used loop spans with their region ids, recomputed with apply_loop_regions' rule
        let mut loop_regions: Vec<((u32, u32, u32), String)> = vec![];
        {
            let mut ln = 0u32;
            for sp in &loops {
                let lused = graphs.causality.steps.iter().any(|s| sp.0 <= s.loc.line && s.loc.line <= sp.2);
                if lused {
                    ln += 1;
                    loop_regions.push((*sp, format!("loop#{ln}")));
                }
            }
        }
        // parent: innermost used fanout or loop span strictly containing this span
        let parent_of = |i: usize| -> String {
            let mut best: Option<String> = None;
            let mut best_size = u32::MAX;
            for (j, sp) in spans.iter().enumerate() {
                if j == i || !used[j] {
                    continue;
                }
                if sp.line < spans[i].line && spans[i].end_line <= sp.end_line && size(sp) < best_size {
                    best = region_id[j].clone();
                    best_size = size(sp);
                }
            }
            for (lp, lid) in &loop_regions {
                if lp.0 < spans[i].line && spans[i].end_line <= lp.2 && lp.2 - lp.0 < best_size {
                    best = Some(lid.clone());
                    best_size = lp.2 - lp.0;
                }
            }
            best.unwrap_or_else(|| SEQ_ROOT.to_string())
        };
        for (i, sp) in spans.iter().enumerate() {
            if !used[i] {
                continue;
            }
            graphs.causality.regions.push(Region {
                id: region_id[i].clone().unwrap(),
                kind: RegionKind::Fanout,
                parent: Some(parent_of(i)),
                loc: Some(SiteLoc { line: sp.line, column: sp.col }),
                bound: None,
                label: Some("map".into()),
            });
        }
        // steps: innermost fanout wins; a step already in a loop region is stolen only when
        // the fanout span is strictly inside that loop's span (fanout-in-loop).
        for s in &mut graphs.causality.steps {
            if s.kind == StepKind::Hole {
                continue;
            }
            let mut inner: Option<usize> = None;
            for (i, sp) in spans.iter().enumerate() {
                if used[i] && contains(s.loc.line, sp) {
                    if inner.is_none_or(|b| size(&spans[i]) < size(&spans[b])) {
                        inner = Some(i);
                    }
                }
            }
            let Some(i) = inner else { continue };
            let steal = if s.region == SEQ_ROOT {
                true
            } else {
                loop_regions
                    .iter()
                    .any(|(lp, lid)| *lid == s.region && lp.0 < spans[i].line && spans[i].end_line <= lp.2)
            };
            if steal {
                s.region = region_id[i].clone().unwrap();
                s.repeat = Some(RepeatKind::Serial);
                s.certainty = Certainty::Maybe;
            }
        }
        // per used span with DIRECT body steps: carry, fifo removal, fork/join flow edges
        let chain: Vec<String> = graphs.flow.nodes.iter().map(|n| n.id.clone()).collect();
        for (i, sp) in spans.iter().enumerate() {
            if !used[i] {
                continue;
            }
            let rid = region_id[i].clone().unwrap();
            let mut body_loc: Vec<(u32, u32, String)> = graphs
                .causality
                .steps
                .iter()
                .filter(|s| s.kind != StepKind::Hole && s.region == rid)
                .map(|s| (s.loc.line, s.loc.column, s.id.clone()))
                .collect();
            body_loc.sort(); // o131: source order, not first-execution order
            let body: Vec<String> = body_loc.into_iter().map(|x| x.2).collect();
            if body.is_empty() {
                continue;
            }
            let (head_site, tail_site) = (body[0].clone(), body[body.len() - 1].clone());
            // self-carry per body site (iterations of one site carry into the next iteration)
            for site in &body {
                if !graphs.causality.edges.iter().any(|e| e.from == *site && e.to == *site && e.kind == OrderKind::Carry) {
                    graphs.causality.edges.push(OrderEdge {
                        from: site.clone(),
                        to: site.clone(),
                        kind: OrderKind::Carry,
                        certainty: Certainty::Maybe,
                        exact: None,
                    });
                }
            }
            // fanout iterations are independent: no fifo between the body's sites
            graphs.causality.edges.retain(|e| {
                !(e.kind == OrderKind::Fifo && body.iter().any(|b| *b == e.from) && body.iter().any(|b| *b == e.to))
            });
            let head_node = format!("{head_site}@1");
            let tail_node = format!("{tail_site}@1");
            let body_node = |id: &str| body.iter().any(|b| *b == id.split('@').next().unwrap_or(id));
            // outside -> head next-edges fork; the tail's outward next route joins
            for e in &mut graphs.flow.edges {
                if e.kind == FlowEdgeKind::Next && e.to == head_node && !body_node(&e.from) {
                    e.kind = FlowEdgeKind::Fork;
                }
                if e.kind == FlowEdgeKind::Next && e.from == tail_node && !body_node(&e.to) {
                    e.kind = FlowEdgeKind::Join;
                    if sp.has_return {
                        e.via = Some(FlowVia::Return);
                    }
                }
            }
            // zero-item path: the node before the head skips the fanout entirely (reference:
            // entry jumps to the sink via "return" when the fanout heads the script)
            let pre = match chain.iter().position(|n| *n == head_node) {
                Some(0) | None => "entry".to_string(),
                Some(p) => chain[p - 1].clone(),
            };
            if pre == "entry"
                && !graphs.flow.edges.iter().any(|e| e.from == "entry" && e.to == "sink")
            {
                graphs.flow.edges.push(FlowEdge { from: "entry".into(), to: "sink".into(), kind: FlowEdgeKind::Jump, via: Some(FlowVia::Return) });
            }
            // the join feeds the sink when nothing else does
            if graphs.causality.sink.is_none() {
                graphs.causality.sink = Some(Sink { fed_by: vec![tail_site.clone()] });
            }
        }
    }

    /// o130: if/else branch regions (reference kind "branch", one region per braced arm, id in
    /// source order of the arm's loc; else-if chains nest through a holder region at the `if`
    /// keyword). Steps in an arm get the innermost arm's region and certainty Maybe. Causality:
    /// the first step of each leaf arm gets a `control` edge from every step the condition
    /// depends on (text taint: identifiers assigned from asks/world reads, or asks in the
    /// condition itself); fifo between consecutive steps of a lane is rebuilt for lanes that
    /// hold branch steps (no skip edges across a branch). Flow (only for statements wholly
    /// outside loops/fanouts): P -branch-> each leaf arm head, P -branch-> after when there is no
    /// final else (a jump to the sink when nothing follows), arm tails flow to after.
    fn apply_branch_regions(script: &str, graphs: &mut AnalysisGraphs) {
        let (arms, stmts) = super::if_statements(script);
        if arms.is_empty() || graphs.causality.steps.is_empty() {
            return;
        }
        let pos = |s: &Step| (s.loc.line, s.loc.column);
        let inside = |p: (u32, u32), a: &super::IfArm| a.loc <= p && p <= a.end;
        let used: Vec<bool> =
            arms.iter().map(|a| graphs.causality.steps.iter().any(|s| s.kind != StepKind::Hole && inside(pos(s), a))).collect();
        if !used.iter().any(|u| *u) {
            return;
        }
        let mut order: Vec<usize> = (0..arms.len()).filter(|i| used[*i]).collect();
        order.sort_by_key(|i| arms[*i].loc);
        let mut rid: Vec<Option<String>> = vec![None; arms.len()];
        for (n, i) in order.iter().enumerate() {
            rid[*i] = Some(format!("branch#{}", n + 1));
        }
        // enclosing loop / fanout regions (line granularity), ids recomputed like their builders
        let mut outer: Vec<(u32, u32, String)> = vec![]; // (first line, last line, region id)
        {
            let mut n = 0;
            for sp in loop_spans(script) {
                if graphs.causality.steps.iter().any(|s| sp.0 <= s.loc.line && s.loc.line <= sp.2) {
                    n += 1;
                    outer.push((sp.0, sp.2, format!("loop#{n}")));
                }
            }
            let mut n = 0;
            for sp in super::fanout_map_spans(script) {
                if graphs.causality.steps.iter().any(|s| s.kind != StepKind::Hole && sp.line <= s.loc.line && s.loc.line <= sp.end_line) {
                    n += 1;
                    outer.push((sp.line, sp.end_line, format!("fanout#{n}")));
                }
            }
        }
        let size = |i: usize| (arms[i].end.0 - arms[i].loc.0, arms[i].end.1 as i64 - arms[i].loc.1 as i64);
        for &i in &order {
            let a = &arms[i];
            let mut best: Option<(usize, (u32, i64))> = None;
            for &j in &order {
                if j != i && arms[j].loc < a.loc && a.end <= arms[j].end && best.is_none_or(|(_, sz)| size(j) < sz) {
                    best = Some((j, size(j)));
                }
            }
            let mut parent = best.and_then(|(j, _)| rid[j].clone());
            let mut psize = best.map(|(j, _)| (arms[j].end.0 - arms[j].loc.0) as i64).unwrap_or(i64::MAX);
            for (l0, l1, id) in &outer {
                if *l0 < a.loc.0 && a.end.0 <= *l1 && ((l1 - l0) as i64) < psize {
                    parent = Some(id.clone());
                    psize = (l1 - l0) as i64;
                }
            }
            graphs.causality.regions.push(Region {
                id: rid[i].clone().unwrap(),
                kind: RegionKind::Branch,
                parent: Some(parent.unwrap_or_else(|| SEQ_ROOT.to_string())),
                loc: Some(SiteLoc { line: a.loc.0, column: a.loc.1 }),
                bound: None,
                label: None,
            });
        }
        // steps -> innermost used arm
        for st in &mut graphs.causality.steps {
            if st.kind == StepKind::Hole {
                continue;
            }
            let p = (st.loc.line, st.loc.column);
            let Some(i) = order.iter().copied().filter(|&i| inside(p, &arms[i])).max_by_key(|&i| arms[i].loc) else { continue };
            let take = if st.region == SEQ_ROOT {
                true
            } else {
                // a loop/fanout region keeps the step when it sits INSIDE the arm
                outer.iter().find(|o| o.2 == st.region).map(|o| arms[i].loc.0 > o.0).unwrap_or(false)
            };
            if take {
                st.region = rid[i].clone().unwrap();
                st.certainty = Certainty::Maybe;
            }
        }
        // ---- causality: taint sources per statement, control edges, lane fifo rebuild ----
        let step_ids_on_line = |line: u32, g: &AnalysisGraphs| -> Vec<String> {
            g.causality.steps.iter().filter(|s| s.kind != StepKind::Hole && s.loc.line == line).map(|s| s.id.clone()).collect()
        };
        let lines: Vec<&str> = script.lines().collect();
        let idents = |t: &str| -> Vec<String> {
            let b = t.as_bytes();
            let mut out = vec![];
            let mut i = 0;
            while i < b.len() {
                if super::ident_byte(b[i]) && !b[i].is_ascii_digit() {
                    let st = i;
                    while i < b.len() && super::ident_byte(b[i]) {
                        i += 1;
                    }
                    if st == 0 || b[st - 1] != b'.' {
                        out.push(t[st..i].to_string());
                    }
                } else {
                    i += 1;
                }
            }
            out
        };
        for stmt in &stmts {
            let leaf_used: Vec<usize> = stmt.leaves.iter().copied().filter(|i| used[*i]).collect();
            if leaf_used.is_empty() {
                continue;
            }
            // taint map from assignment lines before the statement
            let mut taint: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
            for (ln, text) in lines.iter().enumerate() {
                let ln = ln as u32 + 1;
                if ln >= stmt.start.0 {
                    break;
                }
                let t = text.trim_start();
                let t = ["const ", "let ", "var "].iter().find_map(|k| t.strip_prefix(k)).unwrap_or(t);
                let Some(eq) = t.find('=') else { continue };
                if t[eq..].starts_with("==") || t[eq..].starts_with("=>") {
                    continue;
                }
                let lhs = t[..eq].trim();
                if lhs.is_empty() || !lhs.bytes().all(super::ident_byte) {
                    continue;
                }
                let mut srcs: BTreeSet<String> = step_ids_on_line(ln, graphs).into_iter().collect();
                for id in idents(&t[eq + 1..]) {
                    if let Some(ts) = taint.get(&id) {
                        srcs.extend(ts.iter().cloned());
                    }
                }
                if !srcs.is_empty() {
                    taint.entry(lhs.to_string()).or_default().extend(srcs);
                }
            }
            let mut sources: BTreeSet<String> = BTreeSet::new();
            for (cs, ce) in &stmt.conds {
                for ln in cs.0..=ce.0 {
                    sources.extend(step_ids_on_line(ln, graphs));
                    if let Some(text) = lines.get(ln as usize - 1) {
                        for id in idents(text) {
                            if let Some(ts) = taint.get(&id) {
                                sources.extend(ts.iter().cloned());
                            }
                        }
                    }
                }
            }
            for &li in &leaf_used {
                let first = graphs
                    .causality
                    .steps
                    .iter()
                    .filter(|s| s.kind != StepKind::Hole && inside((s.loc.line, s.loc.column), &arms[li]))
                    .min_by_key(|s| (s.loc.line, s.loc.column))
                    .map(|s| s.id.clone());
                let Some(first) = first else { continue };
                for src in &sources {
                    if *src == first {
                        continue;
                    }
                    graphs.causality.edges.retain(|e| !(e.from == *src && e.to == first && e.kind == OrderKind::Fifo));
                    if !graphs.causality.edges.iter().any(|e| e.from == *src && e.to == first && e.kind == OrderKind::Control) {
                        graphs.causality.edges.push(OrderEdge { from: src.clone(), to: first.clone(), kind: OrderKind::Control, certainty: Certainty::Maybe, exact: None });
                    }
                }
            }
        }
        // lane fifo rebuild for lanes holding branch steps: consecutive steps only
        let branch_ids: BTreeSet<String> = (1..=order.len()).map(|n| format!("branch#{n}")).collect();
        let lanes_with: BTreeSet<String> =
            graphs.causality.steps.iter().filter(|s| branch_ids.contains(&s.region)).map(|s| s.lane.clone()).collect();
        for lane in lanes_with {
            let mut seq: Vec<(u32, u32, String, Certainty)> = graphs
                .causality
                .steps
                .iter()
                .filter(|s| s.lane == lane && s.kind != StepKind::Hole)
                .map(|s| (s.loc.line, s.loc.column, s.id.clone(), s.certainty))
                .collect();
            seq.sort_by_key(|x| (x.0, x.1));
            let ids: BTreeSet<String> = seq.iter().map(|x| x.2.clone()).collect();
            graphs.causality.edges.retain(|e| !(e.kind == OrderKind::Fifo && ids.contains(&e.from) && ids.contains(&e.to)));
            for w in seq.windows(2) {
                let (a, b) = (&w[0], &w[1]);
                let linked = graphs.causality.edges.iter().any(|e| e.from == a.2 && e.to == b.2);
                if !linked {
                    let cert = if a.3 == Certainty::Maybe || b.3 == Certainty::Maybe { Certainty::Maybe } else { Certainty::Always };
                    graphs.causality.edges.push(OrderEdge { from: a.2.clone(), to: b.2.clone(), kind: OrderKind::Fifo, certainty: cert, exact: None });
                }
            }
        }
        // ---- flow ----
        let in_outer = |l: u32| outer.iter().any(|o| o.0 <= l && l <= o.1);
        let mut chain: Vec<(u32, u32, String)> = graphs
            .flow
            .nodes
            .iter()
            .filter_map(|n| {
                let site = n.id.split('@').next().unwrap_or(&n.id);
                graphs.causality.steps.iter().find(|s| s.id == site).map(|s| (s.loc.line, s.loc.column, n.id.clone()))
            })
            .collect();
        chain.sort();
        for stmt in &stmts {
            let leaf_used: Vec<usize> = stmt.leaves.iter().copied().filter(|i| used[*i]).collect();
            if leaf_used.is_empty() {
                continue;
            }
            if in_outer(stmt.start.0) {
                // o131: branch inside a loop/fanout body (reference flow-graph.ts). Sources
                // reaching the statement connect to each arm head and, without a final else,
                // to the statement's continuation. Every edge takes the MOST SIGNIFICANT
                // transition on its path: next < branch/fork < exit/join/jump < loop; an
                // upgrade drops `via`, a kept kind keeps it (retype's tie rule).
                let rank = |k: FlowEdgeKind| -> u8 {
                    match k {
                        FlowEdgeKind::Next => 0,
                        FlowEdgeKind::Branch | FlowEdgeKind::Fork => 1,
                        FlowEdgeKind::Exit | FlowEdgeKind::Join | FlowEdgeKind::Jump => 2,
                        FlowEdgeKind::Loop => 3,
                        FlowEdgeKind::Throw | FlowEdgeKind::MayThrow => 4,
                    }
                };
                let ranked = |k: FlowEdgeKind, v: Option<FlowVia>, up: FlowEdgeKind| -> (FlowEdgeKind, Option<FlowVia>) {
                    if rank(up) > rank(k) {
                        (up, None)
                    } else {
                        (k, v)
                    }
                };
                let Some(outer_r) = outer
                    .iter()
                    .filter(|o| o.0 <= stmt.start.0 && stmt.end.0 <= o.1)
                    .min_by_key(|o| o.1 - o.0)
                    .cloned()
                else {
                    continue;
                };
                let is_loop = outer_r.2.starts_with("loop#");
                // Not modelled (9099 notice via unmodelled_nested_branch_flow): a sibling
                // branch statement or a nested loop/fanout shares the same body.
                let sibling_branch = stmts.iter().any(|t| {
                    t.start != stmt.start
                        && outer_r.0 <= t.start.0
                        && t.end.0 <= outer_r.1
                        && t.leaves.iter().any(|li| used[*li])
                });
                let nested_region = outer.iter().any(|o| o.2 != outer_r.2 && outer_r.0 < o.0 && o.1 <= outer_r.1);
                if sibling_branch || nested_region {
                    continue;
                }
                let span = super::IfArm { loc: stmt.start, end: stmt.end, holder: false };
                let inner: Vec<&(u32, u32, String)> = chain.iter().filter(|c| inside((c.0, c.1), &span)).collect();
                if inner.is_empty() {
                    continue;
                }
                let inner_ids: BTreeSet<String> = inner.iter().map(|c| c.2.clone()).collect();
                // the enclosing region's direct body sites in source order
                let mut body: Vec<(u32, u32, String)> = graphs
                    .causality
                    .steps
                    .iter()
                    .filter(|s| s.kind != StepKind::Hole && outer_r.0 <= s.loc.line && s.loc.line <= outer_r.1)
                    .map(|s| (s.loc.line, s.loc.column, s.id.clone()))
                    .collect();
                body.sort();
                body.dedup();
                let body_ids: BTreeSet<String> = body.iter().map(|b| b.2.clone()).collect();
                let site_of = |nid: &str| nid.split('@').next().unwrap_or(nid).to_string();
                let step_at = |nid: &str| graphs.causality.steps.iter().find(|s| s.id == site_of(nid));
                let outside_o = |nid: &str| {
                    nid == "entry" || step_at(nid).is_none_or(|s| s.loc.line < outer_r.0 || s.loc.line > outer_r.1)
                };
                let is_first = !body.iter().any(|b| (b.0, b.1) < stmt.start);
                let cont = body.iter().find(|b| (b.0, b.1) > stmt.end).map(|b| format!("{}@1", b.2));
                let arm_nodes = |li: usize| -> Vec<String> {
                    chain.iter().filter(|c| inside((c.0, c.1), &arms[li])).map(|c| c.2.clone()).collect()
                };
                let arm_returns = |li: usize| -> bool {
                    let a = &arms[li];
                    (a.loc.0..=a.end.0).any(|l| lines.get(l as usize - 1).is_some_and(|t| t.trim_start().starts_with("return")))
                };
                // Sources reaching the statement: edges into its inner nodes, plus (when it
                // heads the body) the outside region's edges into any body step. A plain Next
                // from a step located after the statement is the cross-iteration shadow of
                // the loop-back edge, not a real source.
                let mut sources: Vec<(String, FlowEdgeKind, Option<FlowVia>)> = vec![];
                let mut outside_sources: Vec<(String, FlowEdgeKind, Option<FlowVia>)> = vec![];
                for e in &graphs.flow.edges {
                    let to_inner = inner_ids.contains(&e.to);
                    let from_inner = inner_ids.contains(&e.from);
                    if to_inner && !from_inner {
                        let shadow =
                            e.kind == FlowEdgeKind::Next && step_at(&e.from).is_some_and(|s| (s.loc.line, s.loc.column) > stmt.end);
                        if !shadow {
                            sources.push((e.from.clone(), e.kind, e.via));
                        }
                    } else if is_first && !from_inner && outside_o(&e.from) && body_ids.contains(&site_of(&e.to)) {
                        outside_sources.push((e.from.clone(), e.kind, e.via));
                    }
                }
                for s2 in outside_sources.iter() {
                    if !sources.contains(s2) {
                        sources.push(s2.clone());
                    }
                }
                // the region's closing routes (used when the statement ends the body)
                let body_head_node = body.first().map(|b| format!("{}@1", b.2)).unwrap_or_default();
                let after = graphs
                    .flow
                    .edges
                    .iter()
                    .find(|e| e.kind == FlowEdgeKind::Exit && body_ids.contains(&site_of(&e.from)))
                    .map(|e| e.to.clone())
                    .unwrap_or_else(|| "sink".to_string());
                let join_target = graphs
                    .flow
                    .edges
                    .iter()
                    .find(|e| e.kind == FlowEdgeKind::Join && body_ids.contains(&site_of(&e.from)))
                    .map(|e| e.to.clone())
                    .unwrap_or_else(|| "sink".to_string());
                // drop the recording's union routes into the statement and its raw arm exits
                graphs.flow.edges.retain(|e| {
                    let to_inner = inner_ids.contains(&e.to);
                    let from_inner = inner_ids.contains(&e.from);
                    if to_inner && !from_inner {
                        return false;
                    }
                    if is_first && !from_inner && outside_o(&e.from) && body_ids.contains(&site_of(&e.to)) {
                        return false;
                    }
                    if from_inner && e.kind == FlowEdgeKind::Next {
                        if !to_inner {
                            return false;
                        }
                        let (fa, fb) = (
                            leaf_used.iter().find(|&&li| arm_nodes(li).contains(&e.from)),
                            leaf_used.iter().find(|&&li| arm_nodes(li).contains(&e.to)),
                        );
                        if fa != fb {
                            return false;
                        }
                    }
                    true
                });
                let mut add = |from: String, to: String, kind: FlowEdgeKind, via: Option<FlowVia>| {
                    if !graphs.flow.edges.iter().any(|e| e.from == from && e.to == to && e.kind == kind) {
                        graphs.flow.edges.push(FlowEdge { from, to, kind, via });
                    }
                };
                for &li in &leaf_used {
                    let nodes = arm_nodes(li);
                    let (Some(head), Some(tail)) = (nodes.first().cloned(), nodes.last().cloned()) else { continue };
                    for (f, k, v) in &sources {
                        let (k2, v2) = ranked(*k, *v, FlowEdgeKind::Branch);
                        add(f.clone(), head.clone(), k2, v2);
                    }
                    match &cont {
                        Some(c) => add(tail, c.clone(), FlowEdgeKind::Next, None),
                        None => {
                            if is_loop {
                                add(tail.clone(), body_head_node.clone(), FlowEdgeKind::Loop, None);
                                add(tail, after.clone(), FlowEdgeKind::Exit, None);
                            } else {
                                let via = if arm_returns(li) { Some(FlowVia::Return) } else { None };
                                add(tail, join_target.clone(), FlowEdgeKind::Join, via);
                            }
                        }
                    }
                }
                if !stmt.has_else {
                    for (f, k, v) in &sources {
                        match &cont {
                            Some(c) => {
                                let (k2, v2) = ranked(*k, *v, FlowEdgeKind::Branch);
                                add(f.clone(), c.clone(), k2, v2);
                            }
                            None => {
                                if is_loop {
                                    let (k2, v2) = ranked(*k, *v, FlowEdgeKind::Loop);
                                    add(f.clone(), body_head_node.clone(), k2, v2);
                                    let (k3, v3) = ranked(*k, *v, FlowEdgeKind::Exit);
                                    add(f.clone(), after.clone(), k3, v3);
                                } else {
                                    let skip_returns = (stmt.end.0 + 1..=outer_r.1)
                                        .any(|l| lines.get(l as usize - 1).is_some_and(|t| t.trim_start().starts_with("return")));
                                    let (k2, v2) = ranked(*k, *v, FlowEdgeKind::Join);
                                    let via = if k2 == FlowEdgeKind::Join {
                                        if skip_returns {
                                            Some(FlowVia::Return)
                                        } else {
                                            None
                                        }
                                    } else {
                                        v2
                                    };
                                    add(f.clone(), join_target.clone(), k2, via);
                                }
                            }
                        }
                    }
                }
                // a branch heading a loop body: the outside sources also skip the whole loop
                if is_first && is_loop {
                    for (f, k, v) in &outside_sources {
                        let (k2, v2) = ranked(*k, *v, FlowEdgeKind::Exit);
                        add(f.clone(), after.clone(), k2, v2);
                    }
                }
                continue;
            }
            let span = super::IfArm { loc: stmt.start, end: stmt.end, holder: false };
            let inner: Vec<&(u32, u32, String)> = chain.iter().filter(|c| inside((c.0, c.1), &span)).collect();
            if inner.is_empty() || inner.iter().any(|c| in_outer(c.0)) {
                continue;
            }
            let first_idx = chain.iter().position(|c| c.2 == inner[0].2).unwrap();
            let last_idx = chain.iter().position(|c| c.2 == inner[inner.len() - 1].2).unwrap();
            let pre = if first_idx == 0 { "entry".to_string() } else { chain[first_idx - 1].2.clone() };
            let after: Option<String> = chain.get(last_idx + 1).map(|c| c.2.clone());
            let inner_ids: BTreeSet<String> = inner.iter().map(|c| c.2.clone()).collect();
            let arm_nodes = |li: usize| -> Vec<String> {
                chain.iter().filter(|c| inside((c.0, c.1), &arms[li])).map(|c| c.2.clone()).collect()
            };
            // drop the recording's union routes into / out of / across the statement
            graphs.flow.edges.retain(|e| {
                if e.kind != FlowEdgeKind::Next {
                    return true;
                }
                let into = e.from == pre && (inner_ids.contains(&e.to) || after.as_deref() == Some(e.to.as_str()) || (after.is_none() && e.to == "sink"));
                let across = inner_ids.contains(&e.from) && e.to != "sink" && !inner_ids.contains(&e.to) || (inner_ids.contains(&e.from) && inner_ids.contains(&e.to) && {
                    let (fa, fb) = (leaf_used.iter().find(|&&li| arm_nodes(li).contains(&e.from)), leaf_used.iter().find(|&&li| arm_nodes(li).contains(&e.to)));
                    fa != fb
                });
                !(into || across)
            });
            let tail_to_sink = chain.last().and_then(|c| {
                graphs.flow.edges.iter().find(|e| e.from == c.2 && e.to == "sink" && matches!(e.kind, FlowEdgeKind::Jump | FlowEdgeKind::Next)).map(|e| (e.kind, e.via))
            });
            let mut add = |from: String, to: String, kind: FlowEdgeKind, via: Option<FlowVia>| {
                if !graphs.flow.edges.iter().any(|e| e.from == from && e.to == to && e.kind == kind) {
                    graphs.flow.edges.push(FlowEdge { from, to, kind, via });
                }
            };
            for &li in &leaf_used {
                let nodes = arm_nodes(li);
                let (Some(head), Some(tail)) = (nodes.first().cloned(), nodes.last().cloned()) else { continue };
                add(pre.clone(), head, FlowEdgeKind::Branch, None);
                match &after {
                    Some(a) => add(tail, a.clone(), FlowEdgeKind::Next, None),
                    None => {
                        if let Some((k, v)) = tail_to_sink {
                            add(tail, "sink".into(), k, v);
                        }
                    }
                }
            }
            if !stmt.has_else {
                match &after {
                    Some(a) => add(pre.clone(), a.clone(), FlowEdgeKind::Branch, None),
                    None => {
                        if let Some((k, v)) = tail_to_sink {
                            add(pre.clone(), "sink".into(), k, v);
                        }
                    }
                }
            }
        }
    }


    /// o127: the driver mints site ids per run in EXECUTION order, so policy arms that reach
    /// call sites in different orders assign the same id to different sites and the union would
    /// merge them into one bogus step. Renumber canonically across ALL runs before projection:
    /// one id per (kind, loc, lane key), ordinals in source order. Sites with no captured loc
    /// keep per-run minting shifted above the canonical range (no canonical key exists for them;
    /// two loc-less sites can still collide across runs — the pre-existing blind spot).
    fn canonicalize_site_ids(runs: &mut [Recording]) {
        // Canonical keys: (kind, loc, lane/name disambiguator) for every locatable site.
        let mut keys: BTreeSet<(String, (u32, u32), String)> = BTreeSet::new();
        for r in runs.iter() {
            let actor_key: BTreeMap<String, String> = r
                .actors
                .iter()
                .map(|a| {
                    let k = a.name.clone().unwrap_or_else(|| format!("@{:?}", r.locs.get(&a.site_id)));
                    (a.site_id.clone(), k)
                })
                .collect();
            for a in &r.actors {
                if let Some(&loc) = r.locs.get(&a.site_id) {
                    keys.insert(("agent".into(), loc, actor_key[&a.site_id].clone()));
                }
            }
            for n in &r.nodes {
                let kind = n.site_id.split('#').next().unwrap_or("").to_string();
                if !matches!(kind.as_str(), "ask" | "read") {
                    continue;
                }
                let Some(&loc) = r.locs.get(&n.site_id) else { continue };
                let dis = if kind == "ask" {
                    n.actor_site_id.as_deref().and_then(|s| actor_key.get(s)).cloned().unwrap_or_default()
                } else {
                    String::new()
                };
                keys.insert((kind, loc, dis));
            }
        }
        // Canonical ids: ordinals per kind in source order (loc, then disambiguator).
        let mut canonical: BTreeMap<(String, (u32, u32), String), String> = BTreeMap::new();
        let mut next: BTreeMap<String, u64> = BTreeMap::new();
        for (kind, loc, dis) in keys {
            let n = next.entry(kind.clone()).or_insert(0);
            *n += 1;
            let id = format!("{kind}#{n}");
            canonical.insert((kind, loc, dis), id);
        }
        // Per-run remap, then loc-less sites shifted above the canonical range per kind.
        for r in runs.iter_mut() {
            let actor_key: BTreeMap<String, String> = r
                .actors
                .iter()
                .map(|a| {
                    let k = a.name.clone().unwrap_or_else(|| format!("@{:?}", r.locs.get(&a.site_id)));
                    (a.site_id.clone(), k)
                })
                .collect();
            let mut remap: BTreeMap<String, String> = BTreeMap::new();
            let mut hi: BTreeMap<String, u64> = next.clone();
            let mut old_ids: BTreeSet<String> = BTreeSet::new();
            old_ids.extend(r.actors.iter().map(|a| a.site_id.clone()));
            old_ids.extend(r.nodes.iter().map(|n| n.site_id.clone()));
            old_ids.extend(r.nodes.iter().filter_map(|n| n.actor_site_id.clone()));
            for old in &old_ids {
                let kind = old.split('#').next().unwrap_or("").to_string();
                let loc = r.locs.get(old).copied();
                let dis = match (kind.as_str(), loc) {
                    ("agent", Some(_)) => actor_key.get(old).cloned().unwrap_or_default(),
                    ("ask", Some(_)) => r
                        .nodes
                        .iter()
                        .find(|n| &n.site_id == old)
                        .and_then(|n| n.actor_site_id.as_deref())
                        .and_then(|s| actor_key.get(s))
                        .cloned()
                        .unwrap_or_default(),
                    _ => String::new(),
                };
                let new = match loc {
                    Some(l) => canonical.get(&(kind.clone(), l, dis)).cloned(),
                    None => None,
                };
                let new = new.unwrap_or_else(|| {
                    let h = hi.entry(kind.clone()).or_insert(0);
                    *h += 1;
                    format!("{kind}#{h}")
                });
                if &new != old {
                    remap.insert(old.clone(), new);
                }
            }
            if remap.is_empty() {
                continue;
            }
            let map = |id: &str| remap.get(id).cloned().unwrap_or_else(|| id.to_string());
            r.locs = r.locs.iter().map(|(k, v)| (map(k), *v)).collect();
            r.stubbed_sites = r.stubbed_sites.iter().map(|s| map(s)).collect();
            for a in &mut r.actors {
                a.site_id = map(&a.site_id);
            }
            for n in &mut r.nodes {
                n.site_id = map(&n.site_id);
                if let Some(a) = &mut n.actor_site_id {
                    *a = map(a);
                }
            }
            for e in &mut r.events {
                let old = e.pointer("/instance/siteId").and_then(serde_json::Value::as_str).map(|s| s.to_string());
                if let Some(s) = old {
                    let m = map(&s);
                    if m != s {
                        if let Some(v) = e.pointer_mut("/instance/siteId") {
                            *v = serde_json::Value::String(m);
                        }
                    }
                }
            }
        }
    }

    /// Bounded multi-path recording (cap: 3 runs — approve / deny / mixed), unioned. Steps only
    /// some policies reached are `maybe`; `stub_decided` flags any policy-settled branch.
    pub fn analyze_recorded(script_ts: &str) -> Result<AnalysisGraphs, WorkflowError> {
        let runs = [StubPolicy::Approve, StubPolicy::Deny, StubPolicy::Mixed];
        let mut recorded: Vec<Recording> = Vec::new();
        for p in runs {
            recorded.push(record_run(script_ts, p)?);
        }
        canonicalize_site_ids(&mut recorded);
        let mut stubbed_any = false;
        let mut per_step_runs: BTreeMap<String, u32> = BTreeMap::new();
        let mut projected: Vec<OneRun> = vec![];
        for r in &recorded {
            if !r.stubbed_sites.is_empty() {
                stubbed_any = true;
            }
            let mut seen_here: BTreeSet<String> = BTreeSet::new();
            for n in &r.nodes {
                if matches!(n.kind, NodeKind::Ask | NodeKind::WorldRead | NodeKind::WorldRun) {
                    seen_here.insert(ref_id(&n.site_id));
                }
            }
            for id in seen_here {
                *per_step_runs.entry(id).or_insert(0) += 1;
            }
            projected.push(project_one(r));
        }
        let mut it = projected.into_iter();
        let mut base = it.next().unwrap();
        for o in it {
            merge_into(&mut base, o);
        }
        for s in &mut base.steps {
            if s.kind != StepKind::Hole && per_step_runs.get(&s.id).copied().unwrap_or(0) < 3 {
                s.certainty = Certainty::Maybe;
            }
        }
        let has_steps = !base.steps.is_empty();
        let has_phases = !base.phases.is_empty();
        // Handoff: participants per (phase, lane); a handoff for every cross-lane data edge.
        let mut participants: Vec<HandoffParticipant> = vec![];
        for l in &base.lanes {
            if l.id == MAIN_LANE || l.id == WORKSPACE_LANE {
                continue;
            }
            let steps: Vec<String> = base.steps.iter().filter(|s| s.lane == l.id).map(|s| s.id.clone()).collect();
            if steps.is_empty() {
                continue;
            }
            participants.push(HandoffParticipant {
                id: format!("{UNPHASED}:{}", l.id),
                phase: UNPHASED.into(),
                lane: l.id.clone(),
                steps,
                member: None,
                many: None,
            });
        }
        let lane_of = |step_id: &str| base.steps.iter().find(|s| s.id == step_id).map(|s| s.lane.clone());
        let mut handoffs: Vec<Handoff> = vec![];
        for (from, to, ty) in &base.data_edges {
            let (Some(lf), Some(lt)) = (lane_of(from), lane_of(to)) else { continue };
            if lf != lt {
                let t = ty.clone();
                let (fid, tid) = (format!("{UNPHASED}:{lf}"), format!("{UNPHASED}:{lt}"));
                if let Some(h) = handoffs.iter_mut().find(|h: &&mut Handoff| h.from == fid && h.to == tid) {
                    let ts = h.types.get_or_insert_with(Vec::new);
                    if !ts.contains(&t) {
                        ts.push(t);
                    }
                } else {
                    handoffs.push(Handoff { from: fid, to: tid, back: None, types: Some(vec![t]) });
                }
            }
        }
        let causality = CausalityGraph {
            steps: base.steps,
            regions: if has_steps { vec![Region { id: SEQ_ROOT.into(), kind: RegionKind::Seq, parent: None, loc: None, bound: None, label: None }] } else { vec![] },
            lanes: base.lanes,
            edges: base.edges,
            sink: base.sink,
            phases: if has_phases { Some(base.phases) } else { None },
            phase_edges: None,
        };
        let flow = ControlFlowGraph {
            nodes: base.flow_nodes,
            edges: base.flow_edges,
            phase_edges: None,
            phases: None,
            holes: if base.holes.is_empty() { None } else { Some(base.holes) },
        };
        let handoff = HandoffGraph { participants, handoffs };
        let mut graphs = AnalysisGraphs { causality, flow, handoff, union_runs: 3, stub_decided: stubbed_any };
        adjust_locs(script_ts, &mut graphs);
        apply_loop_regions(script_ts, &mut graphs);
        apply_fanout_regions(script_ts, &mut graphs);
        apply_branch_regions(script_ts, &mut graphs);
        // o130: with a top-level `return` the flow reaches the sink THROUGH it (jump via return),
        // whether or not the returned value comes from the last site; without one the last node
        // falls through (next).
        if script_ts.lines().any(|l| l.starts_with("return")) {
            for e in &mut graphs.flow.edges {
                if e.to == "sink" && e.kind == FlowEdgeKind::Next {
                    e.kind = FlowEdgeKind::Jump;
                    e.via = Some(FlowVia::Return);
                }
            }
        }
        Ok(graphs)
    }


    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn simple_script_projects_reference_shape() {
            let js = r#"const reviewer = agent("reviewer");
const note = await reviewer.ask("Review the README");
report({ note });
return note;"#;
            let g = analyze_recorded(js).unwrap();
            assert!(g.stub_decided);
            assert_eq!(g.union_runs, 3);
            let ask = g.causality.steps.iter().find(|s| s.kind == StepKind::Ask).expect("an ask step");
            assert_eq!(ask.id, "ask#1");
            assert_eq!(ask.lane, "actor#1");
            assert_eq!(ask.region, SEQ_ROOT);
            assert_eq!(ask.label, "reviewer");
            assert_eq!(g.causality.regions.len(), 1);
            assert_eq!(g.causality.regions[0].id, SEQ_ROOT);
            assert_eq!(g.causality.sink.as_ref().expect("sink").fed_by, vec!["ask#1".to_string()]);
            let f = &g.flow;
            assert!(f.nodes.iter().any(|n| n.id == "ask#1@1" && n.kind == FlowNodeKind::Issue));
            assert!(f.edges.iter().any(|e| e.from == "entry" && e.to == "ask#1@1" && e.kind == FlowEdgeKind::Next));
            assert!(f.edges.iter().any(|e| e.from == "ask#1@1" && e.to == "sink" && e.kind == FlowEdgeKind::Jump && e.via == Some(FlowVia::Return)));
        }

        #[test]
        fn fifo_and_data_edges_match_reference() {
            let js = r#"const a = agent("planner");
const b = agent("builder");
const plan = await a.ask("plan it");
const made = await b.ask("build " + plan);
return made;"#;
            let g = analyze_recorded(js).unwrap();
            let data = g.causality.edges.iter().find(|e| e.kind == OrderKind::Data).expect("a data edge");
            assert_eq!(data.from, "ask#1");
            assert_eq!(data.to, "ask#2");
            assert_eq!(data.exact, Some(true));
            assert!(!g.causality.edges.iter().any(|e| e.kind == OrderKind::Fifo));
            assert_eq!(g.causality.sink.as_ref().expect("sink").fed_by, vec!["ask#2".to_string()]);
            let h = g.handoff.handoffs.iter().find(|h| h.from == "unphased:actor#1" && h.to == "unphased:actor#2").expect("a handoff");
            assert_eq!(h.types, Some(vec!["string".to_string()]));
            assert_eq!(g.handoff.participants.len(), 2);
        }

        #[test]
        fn same_actor_chain_is_fifo() {
            let js = r#"const a = agent("x");
await a.ask("first");
const r = await a.ask("second");
return r;"#;
            let g = analyze_recorded(js).unwrap();
            let fifo = g.causality.edges.iter().find(|e| e.kind == OrderKind::Fifo).expect("fifo edge");
            assert_eq!(fifo.from, "ask#1");
            assert_eq!(fifo.to, "ask#2");
        }

        #[test]
        fn branch_arms_union_with_recording_certainty() {
            let js = r#"const a = agent("x");
let r;
try {
  await a.ask("go");
  r = await a.ask("approved arm");
} catch (e) {
  r = "denied";
}
return r;"#;
            let g = analyze_recorded(js).unwrap();
            let second = g.causality.steps.iter().find(|s| s.id == "ask#2").expect("approve-arm ask in the union");
            assert_eq!(second.certainty, Certainty::Maybe, "only the approve run reaches it");
            let first = g.causality.steps.iter().find(|s| s.id == "ask#1").expect("first ask");
            assert_eq!(first.certainty, Certainty::Always);
            assert!(g.flow.edges.iter().any(|e| e.kind == FlowEdgeKind::MayThrow && e.from == "ask#1@1"), "the deny arm's failure is recorded");
        }

        #[test]
        fn open_holes_project_with_main_lane() {
            let js = r#"const v = await hole<string>("pick a number");
report({v});
return v;"#;
            let g = analyze_recorded(js).unwrap();
            let holes = g.flow.holes.expect("holes");
            assert_eq!(holes.len(), 1);
            assert_eq!(holes[0].name, "pick a number");
            assert!(g.causality.steps.iter().any(|s| s.kind == StepKind::Hole && s.lane == MAIN_LANE));
            assert!(g.causality.lanes.iter().any(|l| l.id == MAIN_LANE));
        }
    }
}
