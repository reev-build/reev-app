//! Port of `engine/replay-order.ts`: a resume replays the first life's settle order, not only its
//! answers. Cached settlements park at their release point until every earlier entry has been
//! released; the parked ones then go out in journaled order. An instance the gate has no entry for
//! passes straight through, and on settlement the gate opens for good.
//!
//! The reference defers releases to a microtask; here the host calls `Engine::end_slice()` at its
//! await points (see engine.rs) and the queue is drained then.

use crate::journal::{Journal, ListEvents, ListNodes};
use crate::types::*;
use std::collections::{HashMap, HashSet};

/// What a held instance does once released (the reference closes over these).
#[derive(Debug, Clone)]
pub enum Release {
    CachedAsk { instance: InstanceRef, recorded: NodeRecord, ticket: u64, facts: serde_json::Value },
    CachedWorld { instance: InstanceRef, recorded: NodeRecord, ticket: u64 },
}

pub struct ReplayOrder {
    order: Vec<String>,
    position: HashMap<String, usize>,
    cursor: usize,
    parked: HashMap<String, Release>,
    queue: Vec<Release>,
    opened: bool,
}

impl ReplayOrder {
    pub fn new(order: Vec<String>) -> Self {
        let position = order.iter().enumerate().map(|(i, k)| (k.clone(), i)).collect();
        Self { order, position, cursor: 0, parked: HashMap::new(), queue: vec![], opened: false }
    }
    pub fn empty() -> Self {
        Self::new(vec![])
    }
    pub fn recorded(&self) -> &[String] {
        &self.order
    }
    /// Some(release) = run it now (synchronously); None = parked (and possibly queued for the next slice).
    pub fn hold(&mut self, instance: &InstanceRef, release: Release) -> Option<Release> {
        let key = instance.key();
        let at = self.position.get(&key).copied();
        if self.opened || at.is_none() || at.unwrap() < self.cursor {
            return Some(release);
        }
        self.parked.insert(key, release);
        self.pump();
        None
    }
    fn pump(&mut self) {
        while self.cursor < self.order.len() {
            let key = &self.order[self.cursor];
            let Some(rel) = self.parked.remove(key) else { break };
            self.cursor += 1;
            self.queue.push(rel);
        }
    }
    /// Releases the engine must run at the end of the current slice, in order.
    pub fn take_queue(&mut self) -> Vec<Release> {
        std::mem::take(&mut self.queue)
    }
    /// The run settled: nothing may stay parked. Returns every release to run now, in journaled order.
    pub fn open(&mut self) -> Vec<Release> {
        if self.opened {
            return vec![];
        }
        self.opened = true;
        let mut out = std::mem::take(&mut self.queue);
        for i in self.cursor..self.order.len() {
            if let Some(rel) = self.parked.remove(&self.order[i]) {
                out.push(rel);
            }
        }
        self.cursor = self.order.len();
        let mut rest: Vec<(String, Release)> = self.parked.drain().collect();
        rest.sort_by(|a, b| a.0.cmp(&b.0));
        out.extend(rest.into_iter().map(|(_, r)| r));
        out
    }
}

/// Rows a resume reads: work rows (ask/world) without results; artifact rows with results.
pub fn read_replay_rows(journal: &dyn Journal, run_id: &str) -> (Vec<NodeRecord>, Vec<NodeRecord>) {
    (
        journal.list_nodes(run_id, &ListNodes::kinds(&REPLAY_WORK_KINDS, false)),
        journal.list_nodes(run_id, &ListNodes::kinds(&[NodeKind::Artifact], true)),
    )
}

/// First-settle order of the instances a replay will actually resolve. Artifact content rows are
/// claimed only once the artifact engine stage lands (they do not exist in this stage).
pub fn recover_settle_order(journal: &dyn Journal, run_id: &str, nodes: &[NodeRecord]) -> ReplayOrder {
    let mut claimable = HashSet::new();
    for n in nodes {
        if n.status == NodeStatus::Running || n.kind == NodeKind::Report || n.kind == NodeKind::Artifact {
            continue;
        }
        claimable.insert(n.instance().key());
    }
    if claimable.is_empty() {
        return ReplayOrder::empty();
    }
    let types = ["node-settled", "artifact-published", "artifact-failed"];
    let events = journal.list_events(run_id, &ListEvents { types: Some(&types), report_items_limit: Some(0), after_sequence: None, limit: None });
    let mut order = vec![];
    let mut seen = HashSet::new();
    for s in events {
        let Some(inst) = s.event.get("instance").and_then(InstanceRef::from_json) else { continue };
        let key = inst.key();
        if seen.contains(&key) || !claimable.contains(&key) {
            continue;
        }
        seen.insert(key.clone());
        order.push(key);
    }
    ReplayOrder::new(order)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rel(i: &InstanceRef) -> Release {
        Release::CachedWorld { instance: i.clone(), recorded: NodeRecord::new("r", i, NodeKind::WorldRead, "h", NodeStatus::Completed), ticket: 0 }
    }
    fn key_of(r: &Release) -> String {
        match r {
            Release::CachedWorld { instance, .. } | Release::CachedAsk { instance, .. } => instance.key(),
        }
    }
    #[test]
    fn parked_until_earlier_released_then_in_journaled_order() {
        let (a, b, c) = (InstanceRef::new("w", 1), InstanceRef::new("w", 2), InstanceRef::new("w", 3));
        let mut g = ReplayOrder::new(vec![b.key(), a.key()]);
        assert!(g.hold(&a, rel(&a)).is_none());
        assert!(g.take_queue().is_empty(), "a waits for b");
        assert!(g.hold(&b, rel(&b)).is_none());
        let q: Vec<String> = g.take_queue().iter().map(key_of).collect();
        assert_eq!(q, vec!["w@2", "w@1"]);
        assert!(g.hold(&c, rel(&c)).is_some(), "unknown instance passes through");
    }
    #[test]
    fn open_releases_everything_and_stays_open() {
        let (a, b) = (InstanceRef::new("w", 1), InstanceRef::new("w", 2));
        let mut g = ReplayOrder::new(vec![a.key(), b.key()]);
        g.hold(&b, rel(&b));
        let out: Vec<String> = g.open().iter().map(key_of).collect();
        assert_eq!(out, vec!["w@2"]);
        assert!(g.hold(&a, rel(&a)).is_some());
        assert!(g.open().is_empty());
    }
}
