//! o122: display-graph bounding, a faithful Rust port of the reference's
//! `create-workflow-graph-bounds.ts` (+ `create-workflow-graph-fold.ts` and the analyzer's
//! `reduceOrdering` from `causality-reduce.ts`). Pure graph-value transforms: full analysis
//! graphs in, contract-shaped bounded display graph out. Caps + referential integrity only; no
//! semantics change. The fold is the ONLY edge-deletion point for the phase layer.

use super::graphs::{
    CausalityGraph, ControlFlowGraph, FlowEdgeKind, HandoffGraph, NamePattern, OrderKind, StepKind,
    UNPHASED,
};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

pub const MAX_STEPS: usize = 64;
pub const MAX_LANES: usize = 32;
pub const MAX_PARTICIPANTS: usize = 64;
pub const MAX_HANDOFFS: usize = 256;
pub const MAX_HANDOFF_TYPES: usize = 8;
pub const MAX_PHASES: usize = 32;
pub const MAX_PHASE_EDGES: usize = 128;
pub const MAX_ID_CHARS: usize = 64;
pub const MAX_NAME_CHARS: usize = 128;
pub const MAX_HOLES: usize = MAX_PHASES;

pub const FLOW_ENTRY: &str = "entry";
pub const FLOW_SINK: &str = "sink";
pub const FLOW_ABORT: &str = "abort";

// ------------------------------------------------------------ display wire types (contract shape)

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DisplayStep {
    pub id: String,
    pub kind: StepKind,
    pub label: String,
    #[serde(rename = "labelPattern", skip_serializing_if = "Option::is_none")]
    pub label_pattern: Option<NamePattern>,
    pub line: u32,
    pub column: u32,
    pub lane: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lanes: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repeat: Option<super::graphs::RepeatKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DisplayLane {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(rename = "namePattern", skip_serializing_if = "Option::is_none")]
    pub name_pattern: Option<NamePattern>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DisplayParticipant {
    pub id: String,
    pub phase: String,
    pub lane: String,
    pub steps: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub member: Option<super::graphs::HandoffMember>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub many: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DisplayHandoff {
    pub from: String,
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub back: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub types: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DisplayPhase {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alongside: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DisplayEdge {
    pub from: String,
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub back: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DisplayStream {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DisplayHole {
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

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct DisplayGraph {
    pub steps: Vec<DisplayStep>,
    pub lanes: Vec<DisplayLane>,
    pub participants: Vec<DisplayParticipant>,
    pub handoffs: Vec<DisplayHandoff>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phases: Option<Vec<DisplayPhase>>,
    #[serde(rename = "phaseEdges", skip_serializing_if = "Option::is_none")]
    pub phase_edges: Option<Vec<DisplayEdge>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exits: Option<Vec<String>>,
    #[serde(rename = "phaseStreams", skip_serializing_if = "Option::is_none")]
    pub phase_streams: Option<Vec<DisplayStream>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sink: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub holes: Option<Vec<DisplayHole>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub truncated: Option<bool>,
}

// ------------------------------------------------------------ text bounds

/// Truncate to `max` UTF-16 code units (the reference slices JS strings), never splitting a
/// surrogate pair: char-boundary iteration gives exactly the reference's surrogate-safe result.
pub fn bound_graph_text(value: &str, max: usize) -> String {
    let mut units = 0usize;
    let mut end = value.len();
    for (i, ch) in value.char_indices() {
        let w = ch.len_utf16();
        if units + w > max {
            end = i;
            break;
        }
        units += w;
    }
    if units <= max {
        end = value.len();
    }
    value[..end].to_string()
}

fn bound_name_pattern(pattern: &Option<NamePattern>) -> Option<NamePattern> {
    let p = pattern.as_ref()?;
    let head = p.head.as_deref().map(|h| bound_graph_text(h, MAX_NAME_CHARS)).unwrap_or_default();
    let tail = p.tail.as_deref().map(|t| bound_graph_text(t, MAX_NAME_CHARS)).unwrap_or_default();
    if head.is_empty() && tail.is_empty() {
        return None;
    }
    Some(NamePattern {
        head: if head.is_empty() { None } else { Some(head) },
        tail: if tail.is_empty() { None } else { Some(tail) },
    })
}

// ------------------------------------------------------------ reduceOrdering (typed transitive reduction)

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RedEdge {
    from: usize,
    to: usize,
    kind: OrderKind,
    carry_of: Option<OrderKind>,
}

fn justified_by(kind: OrderKind) -> &'static [OrderKind] {
    match kind {
        OrderKind::Control | OrderKind::Data => &[OrderKind::Data, OrderKind::Control],
        OrderKind::Fifo => &[OrderKind::Data, OrderKind::Control, OrderKind::Fifo],
        OrderKind::Seq => &[OrderKind::Data, OrderKind::Control, OrderKind::Fifo, OrderKind::Seq],
        OrderKind::Carry => &[],
    }
}

fn underlying_of(e: &RedEdge) -> OrderKind {
    e.carry_of.unwrap_or(OrderKind::Data)
}

/// Port of `reduceOrdering`: forward edges first (each decided against the surviving set, in
/// input order), then carries (one forward leg, exactly one carry hop, one forward leg).
/// `edges` are node-INDEX edges; returns the surviving subset in input order.
fn reduce_ordering(edges: &[RedEdge]) -> Vec<RedEdge> {
    let mut dropped: HashSet<usize> = HashSet::new();
    let mut outgoing: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut carry_outgoing: HashMap<usize, Vec<usize>> = HashMap::new();
    for (i, e) in edges.iter().enumerate() {
        if e.kind == OrderKind::Carry {
            carry_outgoing.entry(e.from).or_default().push(i);
        } else {
            outgoing.entry(e.from).or_default().push(i);
        }
    }
    let reaches = |from: usize, to: usize, allowed: &[OrderKind], dropped: &HashSet<usize>| -> bool {
        let mut seen: HashSet<usize> = HashSet::from([from]);
        let mut stack: Vec<usize> = vec![];
        for &i in outgoing.get(&from).map(|v| v.as_slice()).unwrap_or(&[]) {
            let e = &edges[i];
            if e.to == to || !allowed.contains(&e.kind) || dropped.contains(&i) {
                continue;
            }
            if seen.insert(e.to) {
                stack.push(e.to);
            }
        }
        while let Some(node) = stack.pop() {
            for &i in outgoing.get(&node).map(|v| v.as_slice()).unwrap_or(&[]) {
                let e = &edges[i];
                if !allowed.contains(&e.kind) || dropped.contains(&i) {
                    continue;
                }
                if e.to == to {
                    return true;
                }
                if seen.insert(e.to) {
                    stack.push(e.to);
                }
            }
        }
        false
    };
    for (i, e) in edges.iter().enumerate() {
        if e.kind == OrderKind::Carry || e.from == e.to {
            continue;
        }
        if reaches(e.from, e.to, justified_by(e.kind), &dropped) {
            dropped.insert(i);
        }
    }
    // carry minimization: two-state walk (carry hop spent or not) over surviving edges.
    let carry_witness = |cand: usize, allowed: &[OrderKind], dropped: &HashSet<usize>| -> bool {
        let (cfrom, cto) = (edges[cand].from, edges[cand].to);
        let mut seen: HashSet<(usize, u8)> = HashSet::from([(cfrom, 0u8)]);
        let mut stack: Vec<(usize, u8)> = vec![(cfrom, 0u8)];
        while let Some((node, spent)) = stack.pop() {
            for &i in outgoing.get(&node).map(|v| v.as_slice()).unwrap_or(&[]) {
                let e = &edges[i];
                if !allowed.contains(&e.kind) || dropped.contains(&i) {
                    continue;
                }
                if spent == 1 && e.to == cto {
                    return true;
                }
                if seen.insert((e.to, spent)) {
                    stack.push((e.to, spent));
                }
            }
            if spent == 1 {
                continue;
            }
            for &i in carry_outgoing.get(&node).map(|v| v.as_slice()).unwrap_or(&[]) {
                if i == cand || dropped.contains(&i) || !allowed.contains(&underlying_of(&edges[i])) {
                    continue;
                }
                let to = edges[i].to;
                if to == cto {
                    return true;
                }
                if seen.insert((to, 1)) {
                    stack.push((to, 1));
                }
            }
        }
        false
    };
    for (i, e) in edges.iter().enumerate() {
        if e.kind != OrderKind::Carry {
            continue;
        }
        let allowed = justified_by(underlying_of(e));
        if carry_witness(i, allowed, &dropped) {
            dropped.insert(i);
        }
    }
    edges.iter().enumerate().filter(|(i, _)| !dropped.contains(i)).map(|(_, e)| *e).collect()
}

// ------------------------------------------------------------ foldPhaseEdges

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawEdge {
    pub from: usize,
    pub to: usize,
    pub back: bool,
}

/// Pair fold (first-seen order; `back` is the conjunction of members; self-loops dropped).
fn fold_pairs(raw: &[RawEdge]) -> Vec<RawEdge> {
    let mut order: Vec<(usize, usize)> = vec![];
    let mut by_key: HashMap<(usize, usize), RawEdge> = HashMap::new();
    for e in raw {
        if e.from == e.to {
            continue;
        }
        let key = (e.from, e.to);
        match by_key.get_mut(&key) {
            None => {
                order.push(key);
                by_key.insert(key, *e);
            }
            Some(seen) => seen.back = seen.back && e.back,
        }
    }
    order.into_iter().map(|k| by_key[&k]).collect()
}

/// Node -> SCC representative over FORWARD edges only, by mutual reachability (the reference's
/// O(n^2) walk; phase graphs are capped at 32 nodes).
fn components_of(folded: &[RawEdge]) -> HashMap<usize, usize> {
    let mut nodes: Vec<usize> = vec![];
    let mut next: HashMap<usize, Vec<usize>> = HashMap::new();
    for e in folded {
        for id in [e.from, e.to] {
            if !nodes.contains(&id) {
                nodes.push(id);
            }
        }
        if !e.back {
            next.entry(e.from).or_default().push(e.to);
        }
    }
    let mut reach: HashMap<usize, HashSet<usize>> = HashMap::new();
    for &start in &nodes {
        let mut reached: HashSet<usize> = HashSet::new();
        let mut stack: Vec<usize> = next.get(&start).cloned().unwrap_or_default();
        while let Some(node) = stack.pop() {
            if !reached.insert(node) {
                continue;
            }
            stack.extend(next.get(&node).cloned().unwrap_or_default());
        }
        reach.insert(start, reached);
    }
    let mut component_of: HashMap<usize, usize> = HashMap::new();
    for &node in &nodes {
        if component_of.contains_key(&node) {
            continue;
        }
        component_of.insert(node, node);
        for &other in reach.get(&node).unwrap_or(&HashSet::new()) {
            if component_of.contains_key(&other) {
                continue;
            }
            if reach.get(&other).map(|r| r.contains(&node)).unwrap_or(false) {
                component_of.insert(other, node);
            }
        }
    }
    component_of
}

/// Port of `foldPhaseEdges`: pair fold, SCC over forward edges, typed reduction on the
/// condensation (back edges enter as carry with underlying seq), expand back, input order kept.
pub fn fold_phase_edges(raw: &[RawEdge]) -> Vec<RawEdge> {
    let folded = fold_pairs(raw);
    let component_of = components_of(&folded);
    let component = |id: usize| *component_of.get(&id).unwrap_or(&id);

    let mut order: Vec<(usize, usize, bool)> = vec![];
    let mut by_key: HashMap<(usize, usize, bool), RedEdge> = HashMap::new();
    for e in &folded {
        let from = component(e.from);
        let to = component(e.to);
        if from == to {
            continue;
        }
        let key = (from, to, e.back);
        if by_key.contains_key(&key) {
            continue;
        }
        order.push(key);
        by_key.insert(
            key,
            if e.back {
                RedEdge { from, to, kind: OrderKind::Carry, carry_of: Some(OrderKind::Seq) }
            } else {
                RedEdge { from, to, kind: OrderKind::Seq, carry_of: None }
            },
        );
    }
    let condensed: Vec<RedEdge> = order.iter().map(|k| by_key[k]).collect();
    let kept: HashSet<(usize, usize, bool)> = reduce_ordering(&condensed)
        .into_iter()
        .map(|e| (e.from, e.to, e.kind == OrderKind::Carry))
        .collect();
    folded
        .into_iter()
        .filter(|e| {
            let from = component(e.from);
            let to = component(e.to);
            from == to || kept.contains(&(from, to, e.back))
        })
        .collect()
}

// ------------------------------------------------------------ fill marks

fn fill_mark_two(a: Option<&super::graphs::FlowPhase>, b: Option<&super::graphs::Phase>) -> Option<String> {
    for cand in [a.map(|p| &p.fill), b.map(|p| &p.fill)].into_iter().flatten() {
        if let Some(f) = cand {
            if !f.is_empty() {
                return Some(bound_graph_text(f, MAX_ID_CHARS));
            }
        }
    }
    None
}

// ------------------------------------------------------------ the bounding pass

/// Port of `boundCausalityGraph`. Trim order is fixed (steps, then lanes they reference, then
/// edges/sink filtered to survivors); referential integrity beats retention.
pub fn bound_causality_graph(
    graph: &CausalityGraph,
    flow: Option<&ControlFlowGraph>,
    handoff: Option<&HandoffGraph>,
) -> DisplayGraph {
    let mut truncated = graph.steps.len() > MAX_STEPS;
    let head_steps = &graph.steps[..graph.steps.len().min(MAX_STEPS)];

    // 1. lanes the surviving steps stand in, in graph lane order.
    let mut wanted: HashSet<&str> = HashSet::new();
    for s in head_steps {
        wanted.insert(&s.lane);
        for l in s.lanes.as_deref().unwrap_or(&[]) {
            wanted.insert(l);
        }
    }
    let lane_list: Vec<_> = graph.lanes.iter().filter(|l| wanted.contains(l.id.as_str())).collect();
    truncated = truncated || lane_list.len() > MAX_LANES;
    let kept_lanes = &lane_list[..lane_list.len().min(MAX_LANES)];
    let lane_ids: HashSet<&str> = kept_lanes.iter().map(|l| l.id.as_str()).collect();

    // 2. steps whose own lane got dropped have nowhere to sit.
    let steps: Vec<_> = head_steps.iter().filter(|s| lane_ids.contains(s.lane.as_str())).collect();
    truncated = truncated || steps.len() < head_steps.len();
    let step_ids: HashSet<&str> = steps.iter().map(|s| s.id.as_str()).collect();

    // 3. participants + handoffs (the analyzer's projection; cards narrow to surviving steps).
    let lane_ok = |lane: &str| lane_ids.contains(lane);
    let empty_participants = vec![];
    let src_participants = handoff.map(|h| &h.participants).unwrap_or(&empty_participants);
    let mut participant_list: Vec<DisplayParticipant> = vec![];
    for p in src_participants {
        if !lane_ok(&p.lane) {
            continue;
        }
        let member_steps: Vec<String> = p
            .steps
            .iter()
            .filter(|id| step_ids.contains(id.as_str()))
            .take(MAX_STEPS)
            .map(|id| bound_graph_text(id, MAX_ID_CHARS))
            .collect();
        if member_steps.is_empty() {
            continue;
        }
        participant_list.push(DisplayParticipant {
            id: bound_graph_text(&p.id, MAX_ID_CHARS),
            phase: bound_graph_text(&p.phase, MAX_ID_CHARS),
            lane: bound_graph_text(&p.lane, MAX_ID_CHARS),
            steps: member_steps,
            member: p.member.clone(),
            many: if p.many == Some(true) { Some(true) } else { None },
        });
    }
    truncated = truncated || participant_list.len() < src_participants.len();
    truncated = truncated || participant_list.len() > MAX_PARTICIPANTS;
    let participants: Vec<_> = participant_list.into_iter().take(MAX_PARTICIPANTS).collect();
    let participant_ids: HashSet<&str> = participants.iter().map(|p| p.id.as_str()).collect();
    let empty_handoffs = vec![];
    let src_handoffs = handoff.map(|h| &h.handoffs).unwrap_or(&empty_handoffs);
    let handoff_list: Vec<DisplayHandoff> = src_handoffs
        .iter()
        .filter(|e| participant_ids.contains(e.from.as_str()) && participant_ids.contains(e.to.as_str()))
        .map(|e| {
            let types: Vec<String> = e
                .types
                .as_deref()
                .unwrap_or(&[])
                .iter()
                .take(MAX_HANDOFF_TYPES)
                .map(|t| bound_graph_text(t, MAX_NAME_CHARS))
                .filter(|t| !t.is_empty())
                .collect();
            DisplayHandoff {
                from: bound_graph_text(&e.from, MAX_ID_CHARS),
                to: bound_graph_text(&e.to, MAX_ID_CHARS),
                back: if e.back == Some(true) { Some(true) } else { None },
                types: if types.is_empty() { None } else { Some(types) },
            }
        })
        .collect();
    truncated = truncated || handoff_list.len() < src_handoffs.len();
    truncated = truncated || handoff_list.len() > MAX_HANDOFFS;
    let handoffs: Vec<_> = handoff_list.into_iter().take(MAX_HANDOFFS).collect();

    let sink: Vec<String> = graph
        .sink
        .as_ref()
        .map(|s| {
            s.fed_by
                .iter()
                .filter(|id| step_ids.contains(id.as_str()))
                .take(MAX_STEPS)
                .map(|id| bound_graph_text(id, MAX_ID_CHARS))
                .collect()
        })
        .unwrap_or_default();

    // 4. phases: all-or-nothing vocabulary from the CONTROL-FLOW projection.
    let declared = flow.and_then(|f| f.phases.as_deref());
    let phase_ids: HashSet<&str> = declared.unwrap_or(&[]).iter().map(|p| p.id.as_str()).collect();
    // intern phase ids for the fold's index-based edges
    fn id_of<'a>(id: &'a str, list: &mut Vec<&'a str>) -> usize {
        match list.iter().position(|&x| x == id) {
            Some(i) => i,
            None => {
                list.push(id);
                list.len() - 1
            }
        }
    }
    let mut id_list: Vec<&str> = vec![];
    let mut raw_phase_edges: Vec<RawEdge> = vec![];
    let mut exit_set: HashSet<&str> = HashSet::new();
    for e in flow.and_then(|f| f.phase_edges.as_deref()).unwrap_or(&[]) {
        if e.from == FLOW_ENTRY || e.from == FLOW_ABORT || e.to == FLOW_ABORT {
            continue;
        }
        if !phase_ids.contains(e.from.as_str()) {
            continue;
        }
        if e.to == FLOW_SINK {
            exit_set.insert(e.from.as_str());
            continue;
        }
        if !phase_ids.contains(e.to.as_str()) {
            continue;
        }
        let (from, to) = (id_of(&e.from, &mut id_list), id_of(&e.to, &mut id_list));
        raw_phase_edges.push(RawEdge { from, to, back: e.kind == FlowEdgeKind::Loop });
    }
    let phase_edges: Vec<DisplayEdge> = fold_phase_edges(&raw_phase_edges)
        .into_iter()
        .map(|e| DisplayEdge {
            from: bound_graph_text(id_list[e.from], MAX_ID_CHARS),
            to: bound_graph_text(id_list[e.to], MAX_ID_CHARS),
            back: if e.back { Some(true) } else { None },
        })
        .collect();

    // phase streams: data edges between mutually-alongside phases.
    let mut alongside: HashSet<(String, String)> = HashSet::new();
    for p in declared.unwrap_or(&[]) {
        for id in p.alongside.as_deref().unwrap_or(&[]) {
            alongside.insert((p.id.clone(), id.clone()));
            alongside.insert((id.clone(), p.id.clone()));
        }
    }
    let mut phase_streams: Vec<DisplayStream> = vec![];
    let mut seen_streams: HashSet<(String, String)> = HashSet::new();
    for e in graph.phase_edges.as_deref().unwrap_or(&[]) {
        if e.kind != OrderKind::Data || e.from == e.to {
            continue;
        }
        if !phase_ids.contains(e.from.as_str()) || !phase_ids.contains(e.to.as_str()) {
            continue;
        }
        let key = (e.from.clone(), e.to.clone());
        if !alongside.contains(&key) || seen_streams.contains(&key) {
            continue;
        }
        seen_streams.insert(key);
        phase_streams.push(DisplayStream {
            from: bound_graph_text(&e.from, MAX_ID_CHARS),
            to: bound_graph_text(&e.to, MAX_ID_CHARS),
        });
    }

    let phase_vocabulary_dropped = declared.is_some()
        && (declared.unwrap().len() > MAX_PHASES
            || phase_edges.len() > MAX_PHASE_EDGES
            || phase_streams.len() > MAX_PHASE_EDGES);
    truncated = truncated || phase_vocabulary_dropped;
    let emit_phases = declared.is_some() && !phase_vocabulary_dropped;

    let bound_phases: Vec<DisplayPhase> = declared
        .unwrap_or(&[])
        .iter()
        .map(|p| {
            let name = p.name.as_deref().filter(|n| !n.is_empty()).map(|n| bound_graph_text(n, MAX_NAME_CHARS));
            let mut al: Vec<String> = vec![];
            let mut al_seen: HashSet<&str> = HashSet::new();
            for id in p.alongside.as_deref().unwrap_or(&[]) {
                if id == &p.id || !phase_ids.contains(id.as_str()) || al_seen.contains(id.as_str()) {
                    continue;
                }
                if al.len() >= MAX_PHASES {
                    break;
                }
                al_seen.insert(id);
                al.push(bound_graph_text(id, MAX_ID_CHARS));
            }
            DisplayPhase {
                id: bound_graph_text(&p.id, MAX_ID_CHARS),
                name,
                line: p.loc.as_ref().map(|l| l.line),
                column: p.loc.as_ref().map(|l| l.column),
                alongside: if al.is_empty() { None } else { Some(al) },
                fill: fill_mark_two(Some(p), graph.phases.as_deref().and_then(|ps| ps.iter().find(|c| c.id == p.id))),
            }
        })
        .collect();
    let exits: Vec<String> = declared
        .unwrap_or(&[])
        .iter()
        .filter(|p| exit_set.contains(p.id.as_str()))
        .map(|p| bound_graph_text(&p.id, MAX_ID_CHARS))
        .collect();

    let bound_lanes: Vec<DisplayLane> = kept_lanes
        .iter()
        .map(|l| DisplayLane {
            id: bound_graph_text(&l.id, MAX_ID_CHARS),
            name: l.name.as_deref().filter(|n| !n.is_empty()).map(|n| bound_graph_text(n, MAX_NAME_CHARS)),
            name_pattern: bound_name_pattern(&l.name_pattern),
            line: l.loc.as_ref().map(|x| x.line),
            column: l.loc.as_ref().map(|x| x.column),
        })
        .collect();

    let bound_steps: Vec<DisplayStep> = steps
        .iter()
        .map(|s| {
            let lanes: Vec<String> = s
                .lanes
                .as_deref()
                .unwrap_or(&[])
                .iter()
                .filter(|l| lane_ids.contains(l.as_str()))
                .map(|l| bound_graph_text(l, MAX_ID_CHARS))
                .collect();
            let label = if s.label.is_empty() { s.id.clone() } else { bound_graph_text(&s.label, MAX_NAME_CHARS) };
            DisplayStep {
                id: bound_graph_text(&s.id, MAX_ID_CHARS),
                kind: s.kind.clone(),
                label,
                label_pattern: bound_name_pattern(&s.label_pattern),
                line: s.loc.line,
                column: s.loc.column,
                lane: bound_graph_text(&s.lane, MAX_ID_CHARS),
                lanes: if lanes.len() > 1 { Some(lanes) } else { None },
                source: s.source.as_ref().map(|x| bound_graph_text(x, MAX_ID_CHARS)),
                phase: if emit_phases && s.phase.is_some() && phase_ids.contains(s.phase.as_deref().unwrap()) {
                    s.phase.as_ref().map(|p| bound_graph_text(p, MAX_ID_CHARS))
                } else {
                    None
                },
                repeat: s.repeat,
                fill: s.fill.as_deref().filter(|f| !f.is_empty()).map(|f| bound_graph_text(f, MAX_ID_CHARS)),
            }
        })
        .collect();

    let bound_participants: Vec<DisplayParticipant> = participants
        .into_iter()
        .map(|p| {
            if emit_phases && phase_ids.contains(p.phase.as_str()) {
                p
            } else {
                DisplayParticipant { phase: UNPHASED.to_string(), ..p }
            }
        })
        .collect();

    // 5. open holes: source order, capped; phase follows the step rule.
    let open = flow.and_then(|f| f.holes.as_deref()).unwrap_or(&[]);
    truncated = truncated || open.len() > MAX_HOLES;
    let holes: Vec<DisplayHole> = open
        .iter()
        .take(MAX_HOLES)
        .map(|h| DisplayHole {
            site_id: bound_graph_text(&h.site_id, MAX_ID_CHARS),
            name: if h.name.is_empty() { h.site_id.clone() } else { bound_graph_text(&h.name, MAX_NAME_CHARS) },
            type_text: if h.type_text.is_empty() { "unknown".into() } else { bound_graph_text(&h.type_text, MAX_NAME_CHARS) },
            phase: if emit_phases && h.phase.is_some() && phase_ids.contains(h.phase.as_deref().unwrap()) {
                h.phase.as_ref().map(|p| bound_graph_text(p, MAX_ID_CHARS))
            } else {
                None
            },
            tail: if h.tail == Some(true) { Some(true) } else { None },
        })
        .collect();

    DisplayGraph {
        steps: bound_steps,
        lanes: bound_lanes,
        participants: bound_participants,
        handoffs,
        phases: if emit_phases { Some(bound_phases) } else { None },
        phase_edges: if emit_phases { Some(phase_edges) } else { None },
        exits: if emit_phases { Some(exits) } else { None },
        phase_streams: if emit_phases && !phase_streams.is_empty() { Some(phase_streams) } else { None },
        sink: if sink.is_empty() { None } else { Some(sink) },
        holes: if holes.is_empty() { None } else { Some(holes) },
        truncated: if truncated { Some(true) } else { None },
    }
}

#[cfg(test)]
mod tests {
    //! Port of packages/core/tests/create-workflow-graph-bounds-holes.test.ts (4 tests).
    use super::*;
    use crate::script::graphs::*;

    fn step(id: &str) -> Step {
        Step {
            id: id.into(),
            kind: StepKind::Ask,
            label: id.into(),
            label_pattern: None,
            loc: SiteLoc { line: 1, column: 1 },
            lane: "actor#1".into(),
            lanes: None,
            source: None,
            region: "root".into(),
            certainty: Certainty::Always,
            phase: None,
            repeat: None,
            fill: None,
        }
    }

    fn graph_with(holes: Option<Vec<FlowHole>>, step_extra_fill: Option<&str>) -> (CausalityGraph, ControlFlowGraph) {
        let mut filled = step("hole#1/ask#1");
        filled.phase = Some("hole#1".into());
        filled.fill = step_extra_fill.map(str::to_string);
        let mut open = step("hole#2");
        open.kind = StepKind::Hole;
        open.label = "收尾".into();
        open.lane = MAIN_LANE.into();
        open.phase = Some("phase#1".into());
        let mut first = step("ask#1");
        first.phase = Some("phase#1".into());
        let causality = CausalityGraph {
            steps: vec![first, filled, open],
            regions: vec![],
            lanes: vec![
                Lane { id: "actor#1".into(), name: Some("a".into()), name_pattern: None, loc: None, families: None },
                Lane { id: MAIN_LANE.into(), name: None, name_pattern: None, loc: None, families: None },
            ],
            edges: vec![],
            sink: None,
            phases: Some(vec![
                Phase { id: "phase#1".into(), name: Some("A".into()), loc: None, fill: None },
                Phase { id: "hole#1".into(), name: Some("决定分组".into()), loc: None, fill: None },
            ]),
            phase_edges: None,
        };
        let flow = ControlFlowGraph {
            nodes: vec![],
            edges: vec![],
            phase_edges: None,
            phases: Some(vec![
                FlowPhase { id: "phase#1".into(), name: Some("A".into()), loc: None, alongside: None, fill: None },
                FlowPhase { id: "hole#1".into(), name: Some("决定分组".into()), loc: None, alongside: None, fill: Some("hole#1".into()) },
            ]),
            holes,
        };
        (causality, flow)
    }

    #[test]
    fn copies_open_holes_in_order_and_fill_marks() {
        let (c, f) = graph_with(
            Some(vec![FlowHole { site_id: "hole#2".into(), name: "收尾".into(), type_text: "string[]".into(), phase: Some("phase#1".into()), tail: Some(true) }]),
            Some("hole#1"),
        );
        let bound = bound_causality_graph(&c, Some(&f), None);
        let holes = bound.holes.expect("holes");
        assert_eq!(holes.len(), 1);
        assert_eq!(holes[0].site_id, "hole#2");
        assert_eq!(holes[0].name, "收尾");
        assert_eq!(holes[0].type_text, "string[]");
        assert_eq!(holes[0].phase.as_deref(), Some("phase#1"));
        assert_eq!(holes[0].tail, Some(true));
        assert_eq!(bound.steps.iter().find(|s| s.id == "hole#1/ask#1").unwrap().fill.as_deref(), Some("hole#1"));
        assert!(bound.steps.iter().find(|s| s.id == "ask#1").unwrap().fill.is_none());
        assert_eq!(bound.phases.as_ref().unwrap().iter().find(|p| p.id == "hole#1").unwrap().fill.as_deref(), Some("hole#1"));
        assert!(bound.phases.as_ref().unwrap().iter().find(|p| p.id == "phase#1").unwrap().fill.is_none());
        let open_step = bound.steps.iter().find(|s| s.id == "hole#2").unwrap();
        assert_eq!(open_step.kind, StepKind::Hole);
        assert_eq!(open_step.lane, MAIN_LANE);
        assert!(bound.lanes.iter().any(|l| l.id == MAIN_LANE));
        assert!(bound.truncated.is_none());
    }

    #[test]
    fn holes_absent_when_none_and_unlisted_phase_dropped() {
        let (c, f) = graph_with(None, None);
        let bound = bound_causality_graph(&c, Some(&f), None);
        assert!(bound.holes.is_none(), "no holes key when the script has none");

        let (c2, f2) = graph_with(
            Some(vec![FlowHole { site_id: "hole#2".into(), name: "收尾".into(), type_text: "T".into(), phase: Some("phase#9".into()), tail: None }]),
            None,
        );
        let bound2 = bound_causality_graph(&c2, Some(&f2), None);
        let holes2 = bound2.holes.expect("holes");
        assert_eq!(holes2.len(), 1);
        assert_eq!(holes2[0].site_id, "hole#2");
        assert_eq!(holes2[0].type_text, "T");
        assert!(holes2[0].phase.is_none(), "a phase the vocabulary lost is dropped");
    }

    #[test]
    fn caps_holes_at_32_and_flags_truncation() {
        let many: Vec<FlowHole> = (0..40)
            .map(|i| FlowHole { site_id: format!("hole#{}", i + 2), name: format!("h{i}"), type_text: "T".into(), phase: None, tail: None })
            .collect();
        let (c, f) = graph_with(Some(many), None);
        let bound = bound_causality_graph(&c, Some(&f), None);
        let holes = bound.holes.expect("holes");
        assert_eq!(holes.len(), 32);
        assert_eq!(holes[0].site_id, "hole#2");
        assert_eq!(bound.truncated, Some(true));
    }

    #[test]
    fn keeps_nested_fill_marks_and_nested_open_holes() {
        let (mut c, mut f) = graph_with(
            Some(vec![FlowHole { site_id: "hole#1/hole#1/hole#2".into(), name: "更深".into(), type_text: "Deep".into(), phase: Some("phase#1".into()), tail: None }]),
            Some("hole#1/hole#1"),
        );
        f.phases.as_mut().unwrap()[1].fill = Some("hole#1/hole#1".into());
        c.phases.as_mut().unwrap()[1].fill = None;
        let bound = bound_causality_graph(&c, Some(&f), None);
        assert_eq!(bound.steps.iter().find(|s| s.id == "hole#1/ask#1").unwrap().fill.as_deref(), Some("hole#1/hole#1"));
        assert_eq!(bound.phases.as_ref().unwrap().iter().find(|p| p.id == "hole#1").unwrap().fill.as_deref(), Some("hole#1/hole#1"));
        let holes = bound.holes.expect("holes");
        assert_eq!(holes.len(), 1);
        assert_eq!(holes[0].site_id, "hole#1/hole#1/hole#2");
        assert_eq!(holes[0].name, "更深");
        assert_eq!(holes[0].type_text, "Deep");
        assert_eq!(holes[0].phase.as_deref(), Some("phase#1"));
    }

    #[test]
    fn fold_reduces_only_on_the_condensation() {
        // Two disjoint branch pairs reusing the same phase names: 选择 -> 甲, 选择 -> 乙,
        // 甲 -> 乙, plus 乙 -> 甲 (a cycle through both). On the RAW graph a naive reduction
        // would delete 选择 -> 甲 (witnessed via 乙); on the condensation 甲 and 乙 are one
        // component, so 选择 -> 甲 survives. (The fold module's doc example.)
        // ids: 0=选择 1=甲 2=乙
        let raw = vec![
            RawEdge { from: 0, to: 1, back: false },
            RawEdge { from: 0, to: 2, back: false },
            RawEdge { from: 1, to: 2, back: false },
            RawEdge { from: 2, to: 1, back: false },
        ];
        let out = fold_phase_edges(&raw);
        assert!(out.contains(&RawEdge { from: 0, to: 1, back: false }), "选择->甲 must survive");
        assert!(out.contains(&RawEdge { from: 0, to: 2, back: false }), "选择->乙 must survive");
        // inside-component edges always survive
        assert!(out.contains(&RawEdge { from: 1, to: 2, back: false }));
        assert!(out.contains(&RawEdge { from: 2, to: 1, back: false }));
    }

    #[test]
    fn fold_collapses_pairs_and_drops_self_loops() {
        let raw = vec![
            RawEdge { from: 0, to: 1, back: false },
            RawEdge { from: 0, to: 1, back: true },
            RawEdge { from: 1, to: 1, back: false },
            RawEdge { from: 1, to: 2, back: true },
        ];
        let out = fold_phase_edges(&raw);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0], RawEdge { from: 0, to: 1, back: false }, "any forward fact wins over back");
        assert_eq!(out[1], RawEdge { from: 1, to: 2, back: true });
    }
}
