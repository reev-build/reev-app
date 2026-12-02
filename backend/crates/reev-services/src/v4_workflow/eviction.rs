//! Port of workflow-runs-eviction.ts: making room when tables are full.
use super::entries::{instance_key, InstanceRef};
use super::limits::*;
use super::unlisted::{add_to_unlisted_bucket, with_unlisted_buckets, UnlistedDelta};
use serde_json::Value;

fn is_failed(node: &Value) -> bool {
    matches!(get_str(node, "outcome"), Some("failed") | Some("cancelled"))
}

/// admitsNewEntry: only runs that ever overflowed (`truncated`) tighten.
pub fn admits_new_entry(run: &Value, live: bool) -> bool {
    get(run, "truncated") != Some(&Value::Bool(true)) || live
}

#[derive(Clone)]
struct Candidate {
    index: usize,
    phase_name: Option<String>,
    failed: bool,
}

#[derive(Clone)]
struct Group {
    index: usize,
    phase_name: Option<String>,
    failed: bool,
    node_indexes: Vec<usize>,
    finished: bool,
    idle: bool,
    zero_node: bool,
}

/// listedGroups: all NON-live groups in actor-table order. A listed node is required
/// to form a group bucket; zero-node actors are their own class.
fn listed_groups(run: &Value) -> Vec<Group> {
    let nodes = arr(run, "nodes").cloned().unwrap_or_default();
    let actors = arr(run, "actors").cloned().unwrap_or_default();
    let mut owned: std::collections::HashMap<String, (Vec<usize>, bool, bool, bool)> = std::collections::HashMap::new();
    for (index, node) in nodes.iter().enumerate() {
        let (Some(a_site), Some(a_ord)) = (get_str(node, "actorSiteId"), get(node, "actorOrdinal").and_then(as_num)) else { continue };
        let key = format!("{a_site}\0{a_ord}");
        let bucket = owned.entry(key).or_insert((vec![], false, false, false));
        bucket.0.push(index);
        match get_str(node, "phase") {
            Some("queued") => bucket.2 = true,
            Some("settled") => {}
            _ => bucket.1 = true,
        }
        if is_failed(node) { bucket.3 = true; }
    }
    let mut groups = vec![];
    for (index, actor) in actors.iter().enumerate() {
        let key = instance_key(&InstanceRef {
            site_id: get_str(actor, "siteId").unwrap_or("").to_string(),
            ordinal: get(actor, "ordinal").and_then(as_num).unwrap_or(0.0) as i64,
        });
        let bucket = owned.get(&key);
        if bucket.map_or(false, |b| b.1) { continue; } // live
        groups.push(Group {
            index,
            phase_name: get_str(actor, "phaseName").map(str::to_string),
            failed: bucket.map_or(false, |b| b.3),
            node_indexes: bucket.map_or_else(Vec::new, |b| b.0.clone()),
            finished: bucket.map_or(false, |b| !b.2),
            idle: bucket.map_or(false, |b| b.2),
            zero_node: bucket.is_none(),
        });
    }
    groups
}

fn loose_settled_nodes(run: &Value) -> Vec<Candidate> {
    let nodes = arr(run, "nodes").cloned().unwrap_or_default();
    let mut out = vec![];
    for (index, node) in nodes.iter().enumerate() {
        if get(node, "actorSiteId").is_some() || get_str(node, "phase") != Some("settled") { continue; }
        out.push(Candidate { index, phase_name: get_str(node, "phaseName").map(str::to_string), failed: is_failed(node) });
    }
    out
}

fn own_settled_nodes(run: &Value, owner: &InstanceRef) -> Vec<Candidate> {
    let nodes = arr(run, "nodes").cloned().unwrap_or_default();
    let mut out = vec![];
    for (index, node) in nodes.iter().enumerate() {
        if get_str(node, "actorSiteId") != Some(owner.site_id.as_str())
            || get(node, "actorOrdinal").and_then(as_num) != Some(owner.ordinal as f64) { continue; }
        if get_str(node, "phase") != Some("settled") { continue; }
        out.push(Candidate { index, phase_name: get_str(node, "phaseName").map(str::to_string), failed: is_failed(node) });
    }
    out
}

/// pickVictim: unfailed first, then the most crowded phase, then earliest in table.
fn pick_victim(candidates: &[Candidate]) -> Option<Candidate> {
    if candidates.is_empty() { return None; }
    let unfailed: Vec<&Candidate> = candidates.iter().filter(|c| !c.failed).collect();
    let pool: Vec<&Candidate> = if unfailed.is_empty() { candidates.iter().collect() } else { unfailed };
    let mut crowd: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for c in &pool { *crowd.entry(c.phase_name.as_deref().unwrap_or("")).or_insert(0) += 1; }
    let mut best = pool[0];
    let mut best_crowd = crowd.get(best.phase_name.as_deref().unwrap_or("")).copied().unwrap_or(0);
    for c in &pool {
        let size = crowd.get(c.phase_name.as_deref().unwrap_or("")).copied().unwrap_or(0);
        if size > best_crowd { best = c; best_crowd = size; }
    }
    Some(best.clone())
}

fn same_actor(actor: &Value, r: &InstanceRef) -> bool {
    get_str(actor, "siteId") == Some(r.site_id.as_str())
        && get(actor, "ordinal").and_then(as_num) == Some(r.ordinal as f64)
}

fn owns_listed_node(run: &Value, actor: &Value) -> bool {
    arr(run, "nodes").map_or(false, |nodes| nodes.iter().any(|node| {
        get_str(node, "actorSiteId") == get_str(actor, "siteId")
            && get(node, "actorOrdinal").and_then(as_num) == get(actor, "ordinal").and_then(as_num)
    }))
}

fn evict_group(run: Value, group: &Group, limits: &WorkflowRunEntryLimits) -> Value {
    let actors = arr(&run, "actors").cloned().unwrap_or_default();
    let nodes = arr(&run, "nodes").cloned().unwrap_or_default();
    let actor = &actors[group.index];
    let evicted: Vec<Value> = group.node_indexes.iter().map(|i| nodes[*i].clone()).collect();
    let delta = UnlistedDelta {
        actors: 1,
        actors_settled: i64::from(group.finished),
        actors_failed: if group.finished && group.failed { 1 } else { 0 },
        settled: 0,
    };
    let next = with_unlisted_evictions(run, &evicted, Some((get_str(actor, "phaseName").map(str::to_string), delta)), limits);
    let mut next = next;
    let actors = arr(&next, "actors").cloned().unwrap_or_default();
    let nodes_now = arr(&next, "nodes").cloned().unwrap_or_default();
    // Filter by identity, not index: with_unlisted_evictions doesn't reorder, but indexes are
    // from the pre-eviction tables; recompute against current tables via the same indexes.
    set(&mut next, "actors", Value::Array(actors.into_iter().enumerate().filter(|(i, _)| *i != group.index).map(|(_, v)| v).collect()));
    let dropped: std::collections::HashSet<usize> = group.node_indexes.iter().copied().collect();
    set(&mut next, "nodes", Value::Array(nodes_now.into_iter().enumerate().filter(|(i, _)| !dropped.contains(i)).map(|(_, v)| v).collect()));
    set(&mut next, "truncated", Value::Bool(true));
    next
}

fn evict_single_node(run: Value, candidate: &Candidate, limits: &WorkflowRunEntryLimits) -> Value {
    let nodes = arr(&run, "nodes").cloned().unwrap_or_default();
    let node = nodes[candidate.index].clone();
    let mut next = with_unlisted_evictions(run, std::slice::from_ref(&node), None, limits);
    let nodes_now = arr(&next, "nodes").cloned().unwrap_or_default();
    set(&mut next, "nodes", Value::Array(nodes_now.into_iter().enumerate().filter(|(i, _)| *i != candidate.index).map(|(_, v)| v).collect()));
    set(&mut next, "truncated", Value::Bool(true));
    next
}

/// withUnlistedEvictions: evicted nodes counted in run-level counters + per-phase buckets.
fn with_unlisted_evictions(
    run: Value,
    nodes: &[Value],
    agent: Option<(Option<String>, UnlistedDelta)>,
    limits: &WorkflowRunEntryLimits,
) -> Value {
    let mut buckets = arr(&run, "unlistedByPhase").cloned();
    if let Some((phase_name, delta)) = agent {
        buckets = add_to_unlisted_bucket(buckets.as_ref(), phase_name.as_deref(), delta, limits.max_phases);
    }
    let mut settled_count = 0i64;
    for node in nodes {
        if get_str(node, "phase") != Some("settled") { continue; }
        settled_count += 1;
        buckets = add_to_unlisted_bucket(buckets.as_ref(), get_str(node, "phaseName"), UnlistedDelta { settled: 1, ..Default::default() }, limits.max_phases);
    }
    let usage = get(&run, "usage").cloned().unwrap_or_else(|| Value::Object(serde_json::Map::new()));
    let mut usage = usage;
    let unlisted = get(&usage, "nodesUnlisted").and_then(as_int).unwrap_or(0) + nodes.len() as i64;
    set(&mut usage, "nodesUnlisted", Value::from(unlisted));
    let settled_total = get(&usage, "nodesUnlistedSettled").and_then(as_int).unwrap_or(0) + settled_count;
    if settled_total > 0 { set(&mut usage, "nodesUnlistedSettled", Value::from(settled_total)); } else { remove(&mut usage, "nodesUnlistedSettled"); }
    let mut next = run;
    set(&mut next, "usage", usage);
    with_unlisted_buckets(next, buckets)
}

/// withRoomForActor: actor table full -> evict one finished group for a live newcomer.
pub fn with_room_for_actor(run: Value, r: &InstanceRef, limits: &WorkflowRunEntryLimits) -> Value {
    let actors = arr(&run, "actors").cloned().unwrap_or_default();
    if actors.len() < limits.max_actors { return run; }
    if actors.iter().any(|a| same_actor(a, r)) { return run; }
    let candidates: Vec<Candidate> = listed_groups(&run).into_iter().filter(|g| g.finished)
        .map(|g| Candidate { index: g.index, phase_name: g.phase_name.clone(), failed: g.failed }).collect();
    let Some(victim_c) = pick_victim(&candidates) else { return run };
    let victim = listed_groups(&run).into_iter().find(|g| g.index == victim_c.index).expect("group");
    evict_group(run, &victim, limits)
}

fn spare_groups(run: &Value, owner: Option<&InstanceRef>) -> Vec<Group> {
    let groups = listed_groups(run);
    let Some(owner) = owner else { return groups };
    let actors = arr(run, "actors").cloned().unwrap_or_default();
    groups.into_iter().filter(|g| !same_actor(&actors[g.index], owner)).collect()
}

fn pick_group_victim(run: &Value, owner: Option<&InstanceRef>, allow_zero_node: bool) -> Option<Group> {
    let groups = spare_groups(run, owner);
    let finished: Vec<Candidate> = groups.iter().filter(|g| g.finished)
        .map(|g| Candidate { index: g.index, phase_name: g.phase_name.clone(), failed: g.failed }).collect();
    if let Some(v) = pick_victim(&finished) {
        return groups.into_iter().find(|g| g.index == v.index);
    }
    // Idle: latest in table (FIFO: last created is dispatched last).
    if let Some(g) = groups.iter().rev().find(|g| g.idle) { return Some(g.clone()); }
    if allow_zero_node {
        if let Some(g) = groups.iter().rev().find(|g| g.zero_node) { return Some(g.clone()); }
    }
    None
}

/// withRoomForNode: node table full -> settled loose node, else a finished group.
fn with_room_for_node(run: Value, r: &InstanceRef, owner: Option<&InstanceRef>, limits: &WorkflowRunEntryLimits) -> Value {
    let nodes = arr(&run, "nodes").cloned().unwrap_or_default();
    if nodes.len() < limits.max_nodes { return run; }
    if nodes.iter().any(|n| {
        get_str(n, "siteId") == Some(r.site_id.as_str()) && get(n, "ordinal").and_then(as_num) == Some(r.ordinal as f64)
    }) { return run; }
    let loose = loose_settled_nodes(&run);
    if let Some(v) = pick_victim(&loose) { return evict_single_node(run, &v, limits); }
    let finished: Vec<Candidate> = spare_groups(&run, owner).into_iter().filter(|g| g.finished)
        .map(|g| Candidate { index: g.index, phase_name: g.phase_name.clone(), failed: g.failed }).collect();
    let Some(victim_c) = pick_victim(&finished) else { return run };
    let victim = spare_groups(&run, owner).into_iter().find(|g| g.index == victim_c.index).expect("group");
    evict_group(run, &victim, limits)
}

pub struct WorkflowNodeSeating {
    pub run: Value,
    pub admit_new: bool,
    pub activated: bool,
}

pub struct Seat<'a> {
    pub event_type: &'a str,
    pub r: &'a InstanceRef,
    pub actor_ref: Option<&'a InstanceRef>,
    pub actor: Option<&'a Value>,
    pub born: bool,
    pub advances_water_mark: bool,
}

/// seatWorkflowNode: single entry for seating, B2 rejection and activation.
pub fn seat_workflow_node(run: Value, seat: &Seat, limits: &WorkflowRunEntryLimits) -> WorkflowNodeSeating {
    let by_birth = admits_new_entry(&run, seat.born && seat.advances_water_mark);
    if !seat.advances_water_mark {
        return WorkflowNodeSeating { run, admit_new: by_birth, activated: false };
    }
    if seat.event_type == "node-dispatched" && seat.actor.is_some() && get(&run, "truncated") == Some(&Value::Bool(true)) {
        return activate_instance(run, seat.r, seat.actor.expect("actor"), limits);
    }
    if seat.born && get(&run, "truncated") == Some(&Value::Bool(true))
        && seat.actor_ref.is_some()
        && !arr(&run, "actors").map_or(false, |actors| actors.iter().any(|a| same_actor(a, seat.actor_ref.expect("actor_ref"))))
    {
        return WorkflowNodeSeating { run, admit_new: false, activated: false };
    }
    if seat.event_type != "node-queued" {
        return WorkflowNodeSeating { run, admit_new: by_birth, activated: false };
    }
    WorkflowNodeSeating {
        run: with_room_for_node(run, seat.r, seat.actor_ref, limits),
        admit_new: by_birth,
        activated: false,
    }
}

/// activateInstance: dispatch-time seating with birth facts; actor slot first, then node slot.
fn activate_instance(run: Value, r: &InstanceRef, actor: &Value, limits: &WorkflowRunEntryLimits) -> WorkflowNodeSeating {
    let actor_ref = InstanceRef {
        site_id: get_str(actor, "siteId").unwrap_or("").to_string(),
        ordinal: get(actor, "ordinal").and_then(as_num).unwrap_or(0.0) as i64,
    };
    let node_listed = arr(&run, "nodes").map_or(false, |nodes| nodes.iter().any(|n| {
        get_str(n, "siteId") == Some(r.site_id.as_str()) && get(n, "ordinal").and_then(as_num) == Some(r.ordinal as f64)
    }));
    let actor_listed = arr(&run, "actors").map_or(false, |actors| actors.iter().any(|a| same_actor(a, &actor_ref)));
    if node_listed && actor_listed {
        return WorkflowNodeSeating { run, admit_new: true, activated: false };
    }
    let mut next = run.clone();
    if !actor_listed && arr(&next, "actors").map_or(0, |a| a.len()) >= limits.max_actors {
        let Some(victim) = pick_group_victim(&next, None, true) else {
            return WorkflowNodeSeating { run, admit_new: false, activated: false };
        };
        next = evict_group(next, &victim, limits);
    }
    if !node_listed && arr(&next, "nodes").map_or(0, |n| n.len()) >= limits.max_nodes {
        let own = own_settled_nodes(&next, &actor_ref);
        if let Some(own) = own.into_iter().next() {
            next = evict_single_node(next, &own, limits);
        } else {
            let loose = loose_settled_nodes(&next);
            if let Some(v) = pick_victim(&loose) {
                next = evict_single_node(next, &v, limits);
            } else {
                let Some(victim) = pick_group_victim(&next, Some(&actor_ref), false) else {
                    return WorkflowNodeSeating { run, admit_new: false, activated: false };
                };
                next = evict_group(next, &victim, limits);
            }
        }
    }
    if !actor_listed {
        let phase = get_str(actor, "phaseName").map(str::to_string);
        let buckets = add_to_unlisted_bucket(arr(&next, "unlistedByPhase").cloned().as_ref(),
            phase.as_deref(), UnlistedDelta { actors: -1, ..Default::default() }, limits.max_phases);
        let mut with_actor = next;
        let mut actors = arr(&with_actor, "actors").cloned().unwrap_or_default();
        actors.push(actor.clone());
        set(&mut with_actor, "actors", Value::Array(actors));
        next = with_unlisted_buckets(with_actor, buckets);
    }
    // `activated` = a previously unlisted node returned to the table
    // (the caller discounts nodesUnlisted by one).
    WorkflowNodeSeating { run: next, admit_new: true, activated: !node_listed }
}

/// absorbRefusedActor: a refused actor-created leaves only its birth-phase bucket mark.
pub fn absorb_refused_actor(run: Value, phase_name: Option<&str>, limits: &WorkflowRunEntryLimits) -> Value {
    let buckets = add_to_unlisted_bucket(arr(&run, "unlistedByPhase").cloned().as_ref(),
        phase_name, UnlistedDelta { actors: 1, ..Default::default() }, limits.max_phases);
    with_unlisted_buckets(run, buckets)
}

/// absorbRefusedSettledNode: born-settled rejection marks the bucket + drops the orphan actor.
pub fn absorb_refused_settled_node(run: Value, node: &Value, limits: &WorkflowRunEntryLimits) -> Value {
    let mut buckets = add_to_unlisted_bucket(arr(&run, "unlistedByPhase").cloned().as_ref(),
        get_str(node, "phaseName"), UnlistedDelta { settled: 1, ..Default::default() }, limits.max_phases);
    let owner = match (get_str(node, "actorSiteId"), get(node, "actorOrdinal").and_then(as_num)) {
        (Some(s), Some(o)) => Some(InstanceRef { site_id: s.to_string(), ordinal: o as i64 }),
        _ => None,
    };
    let actors = arr(&run, "actors").cloned().unwrap_or_default();
    let index = owner.as_ref().and_then(|o| actors.iter().position(|a| same_actor(a, o)));
    let orphan = index.map_or(false, |i| !owns_listed_node(&run, &actors[i]));
    let mut run = run;
    if let Some(i) = index.filter(|_| orphan) {
        let actor_phase = get_str(&actors[i], "phaseName").map(str::to_string);
        buckets = add_to_unlisted_bucket(buckets.as_ref(), actor_phase.as_deref(), UnlistedDelta {
            actors: 1, actors_settled: 1, actors_failed: i64::from(is_failed(node)), settled: 0,
        }, limits.max_phases);
        let mut next_actors = actors;
        next_actors.remove(i);
        set(&mut run, "actors", Value::Array(next_actors));
    }
    with_unlisted_buckets(run, buckets)
}

/// workflowRunTablesForNewLife: overflowed runs restart from empty tables.
pub fn workflow_run_tables_for_new_life(run: &Value) -> (Vec<Value>, Vec<Value>) {
    if get(run, "truncated") != Some(&Value::Bool(true)) {
        return (arr(run, "actors").cloned().unwrap_or_default(), arr(run, "nodes").cloned().unwrap_or_default());
    }
    (vec![], vec![])
}
