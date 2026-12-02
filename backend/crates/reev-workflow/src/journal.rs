//! Port of `JournalStorePort` + `InMemoryJournalStore` (production contract: terminal status writes
//! coalesce `failure`/`result`, a non-terminal flip clears every settlement field).

use crate::types::*;
use serde_json::Value;
use std::collections::HashMap;

pub struct ListNodes<'a> {
    pub kinds: Option<&'a [NodeKind]>,
    pub with_result: bool,
    pub limit: Option<usize>,
    pub max_result_bytes: Option<usize>,
}
impl<'a> ListNodes<'a> {
    pub fn kinds(kinds: &'a [NodeKind], with_result: bool) -> Self {
        Self { kinds: Some(kinds), with_result, limit: None, max_result_bytes: None }
    }
    pub fn all(with_result: bool) -> Self {
        Self { kinds: None, with_result, limit: None, max_result_bytes: None }
    }
}

pub struct ListEvents<'a> {
    /// None = all types
    pub types: Option<&'a [&'a str]>,
    /// None = whole items; Some(n) = report events after the n-th lose their `item`
    pub report_items_limit: Option<usize>,
    pub after_sequence: Option<u64>,
    pub limit: Option<usize>,
}
impl<'a> ListEvents<'a> {
    pub fn all() -> Self {
        Self { types: None, report_items_limit: None, after_sequence: None, limit: None }
    }
}

pub trait Journal: Send {
    fn create_run(&mut self, record: RunRecord) -> Result<(), String>;
    fn get_run(&self, run_id: &str) -> Option<RunRecord>;
    fn update_run_status(&mut self, run_id: &str, status: RunStatus, settlement: Option<RunSettlementRecord>);
    fn update_run_usage(&mut self, run_id: &str, spent_tokens: u64);
    fn update_run_caps(&mut self, run_id: &str, caps: Caps);
    /// The second writer of `script_text` / `script_hash` after `create_run` (a hole fill's effective
    /// script). The two columns are written together, always: resume compares one against the other.
    /// Nothing else in the row is touched.
    fn update_run_script(&mut self, run_id: &str, text: &str, hash: &str);
    fn put_actor(&mut self, record: ActorRecord);
    fn get_actor(&self, run_id: &str, site_id: &str, ordinal: u32) -> Option<ActorRecord>;
    fn list_actors(&self, run_id: &str, name: Option<&str>, with_persona: bool) -> Vec<ActorRecord>;
    fn put_node(&mut self, record: NodeRecord);
    fn get_node(&self, run_id: &str, site_id: &str, ordinal: u32, with_result: bool) -> Option<NodeRecord>;
    fn list_nodes(&self, run_id: &str, opts: &ListNodes) -> Vec<NodeRecord>;
    fn count_nodes(&self, run_id: &str, kind: NodeKind) -> usize;
    fn sum_result_bytes(&self, run_id: &str, kind: NodeKind) -> usize;
    fn append_event(&mut self, run_id: &str, event: Value) -> StoredEvent;
    fn list_events(&self, run_id: &str, opts: &ListEvents) -> Vec<StoredEvent>;
}

fn result_bytes(n: &NodeRecord) -> usize {
    n.result.as_ref().map(|v| serde_json::to_string(v).map(|s| s.len()).unwrap_or(0)).unwrap_or(0)
}

#[derive(Default)]
struct RunBucket {
    actors: Vec<ActorRecord>,
    actor_ix: HashMap<String, usize>,
    nodes: Vec<NodeRecord>,
    node_ix: HashMap<String, usize>,
    events: Vec<StoredEvent>,
}

pub struct MemoryJournal {
    runs: HashMap<String, RunRecord>,
    buckets: HashMap<String, RunBucket>,
    clock: Box<dyn Fn() -> i64 + Send>,
}

impl Default for MemoryJournal {
    fn default() -> Self {
        Self::new()
    }
}
impl MemoryJournal {
    pub fn new() -> Self {
        Self::with_clock(|| {
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
        })
    }
    pub fn with_clock(f: impl Fn() -> i64 + Send + 'static) -> Self {
        Self { runs: HashMap::new(), buckets: HashMap::new(), clock: Box::new(f) }
    }
    fn k(site: &str, ord: u32) -> String {
        format!("{site}@{ord}")
    }
}

impl Journal for MemoryJournal {
    fn create_run(&mut self, record: RunRecord) -> Result<(), String> {
        if self.runs.contains_key(&record.run_id) {
            return Err(format!("journal: run {} already exists", record.run_id));
        }
        self.buckets.insert(record.run_id.clone(), RunBucket::default());
        self.runs.insert(record.run_id.clone(), record);
        Ok(())
    }
    fn get_run(&self, run_id: &str) -> Option<RunRecord> {
        self.runs.get(run_id).cloned()
    }
    fn update_run_status(&mut self, run_id: &str, status: RunStatus, s: Option<RunSettlementRecord>) {
        let Some(r) = self.runs.get_mut(run_id) else { return };
        r.status = Some(status);
        if !status.is_terminal() {
            r.failure = None;
            r.result = None;
            r.stop_reason = None;
            r.superseded_by = None;
            return;
        }
        let s = s.unwrap_or_default();
        r.stop_reason = s.stop_reason;
        r.superseded_by = s.superseded_by;
        if s.failure.is_some() {
            r.failure = s.failure;
        }
        if s.result.is_some() {
            r.result = s.result;
        }
    }
    fn update_run_usage(&mut self, run_id: &str, spent_tokens: u64) {
        if let Some(r) = self.runs.get_mut(run_id) {
            r.spent_tokens = spent_tokens;
        }
    }
    fn update_run_caps(&mut self, run_id: &str, caps: Caps) {
        if let Some(r) = self.runs.get_mut(run_id) {
            r.caps = Some(caps);
        }
    }
    fn update_run_script(&mut self, run_id: &str, text: &str, hash: &str) {
        if let Some(r) = self.runs.get_mut(run_id) {
            r.script_text = Some(text.to_string());
            r.script_hash = Some(hash.to_string());
        }
    }
    fn put_actor(&mut self, record: ActorRecord) {
        let Some(b) = self.buckets.get_mut(&record.run_id) else { return };
        let k = Self::k(&record.site_id, record.ordinal);
        match b.actor_ix.get(&k) {
            Some(&i) => b.actors[i] = record,
            None => {
                b.actor_ix.insert(k, b.actors.len());
                b.actors.push(record);
            }
        }
    }
    fn get_actor(&self, run_id: &str, site_id: &str, ordinal: u32) -> Option<ActorRecord> {
        let b = self.buckets.get(run_id)?;
        b.actor_ix.get(&Self::k(site_id, ordinal)).map(|&i| b.actors[i].clone())
    }
    fn list_actors(&self, run_id: &str, name: Option<&str>, with_persona: bool) -> Vec<ActorRecord> {
        let Some(b) = self.buckets.get(run_id) else { return vec![] };
        b.actors
            .iter()
            .filter(|a| name.map(|n| a.name.as_deref() == Some(n)).unwrap_or(true))
            .map(|a| {
                let mut c = a.clone();
                if !with_persona {
                    c.persona = None;
                }
                c
            })
            .collect()
    }
    fn put_node(&mut self, record: NodeRecord) {
        let Some(b) = self.buckets.get_mut(&record.run_id) else { return };
        let k = Self::k(&record.site_id, record.ordinal);
        match b.node_ix.get(&k) {
            Some(&i) => b.nodes[i] = record,
            None => {
                b.node_ix.insert(k, b.nodes.len());
                b.nodes.push(record);
            }
        }
    }
    fn get_node(&self, run_id: &str, site_id: &str, ordinal: u32, with_result: bool) -> Option<NodeRecord> {
        let b = self.buckets.get(run_id)?;
        let mut n = b.node_ix.get(&Self::k(site_id, ordinal)).map(|&i| b.nodes[i].clone())?;
        if !with_result {
            n.result = None;
        }
        Some(n)
    }
    fn list_nodes(&self, run_id: &str, o: &ListNodes) -> Vec<NodeRecord> {
        let Some(b) = self.buckets.get(run_id) else { return vec![] };
        let mut v: Vec<&NodeRecord> = b.nodes.iter().filter(|n| o.kinds.map(|k| k.contains(&n.kind)).unwrap_or(true)).collect();
        if let Some(l) = o.limit {
            v.truncate(l);
        }
        if let Some(max) = o.max_result_bytes {
            let mut kept = vec![];
            let mut total = 0usize;
            for n in v {
                let bytes = result_bytes(n);
                if !kept.is_empty() && total + bytes > max {
                    break;
                }
                kept.push(n);
                total += bytes;
            }
            v = kept;
        }
        v.into_iter()
            .map(|n| {
                let mut c = n.clone();
                if !o.with_result {
                    c.result = None;
                }
                c
            })
            .collect()
    }
    fn count_nodes(&self, run_id: &str, kind: NodeKind) -> usize {
        self.buckets.get(run_id).map(|b| b.nodes.iter().filter(|n| n.kind == kind).count()).unwrap_or(0)
    }
    fn sum_result_bytes(&self, run_id: &str, kind: NodeKind) -> usize {
        self.buckets.get(run_id).map(|b| b.nodes.iter().filter(|n| n.kind == kind).map(result_bytes).sum()).unwrap_or(0)
    }
    fn append_event(&mut self, run_id: &str, event: Value) -> StoredEvent {
        let now = (self.clock)();
        let b = self.buckets.entry(run_id.to_string()).or_default();
        let s = StoredEvent { sequence: b.events.len() as u64, event, time_created: Some(now) };
        b.events.push(s.clone());
        s
    }
    fn list_events(&self, run_id: &str, o: &ListEvents) -> Vec<StoredEvent> {
        let Some(b) = self.buckets.get(run_id) else { return vec![] };
        let mut stripped = std::collections::HashSet::new();
        if let Some(limit) = o.report_items_limit {
            let mut rank = 0usize;
            for s in &b.events {
                if ev_type(&s.event) != "report" {
                    continue;
                }
                rank += 1;
                if rank > limit {
                    stripped.insert(s.sequence);
                }
            }
        }
        let mut out: Vec<StoredEvent> = b
            .events
            .iter()
            .filter(|e| o.types.map(|t| t.contains(&ev_type(&e.event))).unwrap_or(true) && o.after_sequence.map(|a| e.sequence > a).unwrap_or(true))
            .cloned()
            .collect();
        if let Some(l) = o.limit {
            out.truncate(l);
        }
        for e in out.iter_mut() {
            if stripped.contains(&e.sequence) {
                if let Value::Object(m) = &mut e.event {
                    m.remove("item");
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn run(id: &str) -> RunRecord {
        RunRecord { run_id: id.into(), caps: Some(Caps { max_concurrency: 2 }), status: Some(RunStatus::Running), ..Default::default() }
    }

    #[test]
    fn duplicate_run_rejected_and_events_are_monotonic() {
        let mut j = MemoryJournal::new();
        j.create_run(run("r")).unwrap();
        assert!(j.create_run(run("r")).is_err());
        assert_eq!(j.append_event("r", ev("log", json!({"message":"a"}))).sequence, 0);
        assert_eq!(j.append_event("r", ev("log", json!({"message":"b"}))).sequence, 1);
        let after = j.list_events("r", &ListEvents { after_sequence: Some(0), ..ListEvents::all() });
        assert_eq!(after.len(), 1);
        assert_eq!(after[0].event["message"], "b");
    }

    #[test]
    fn terminal_status_coalesces_and_running_clears() {
        let mut j = MemoryJournal::new();
        j.create_run(run("r")).unwrap();
        j.update_run_status("r", RunStatus::Errored, Some(RunSettlementRecord { failure: Some(json!({"code":"DriverError","message":"x"})), ..Default::default() }));
        j.update_run_status("r", RunStatus::Errored, Some(RunSettlementRecord::default()));
        assert!(j.get_run("r").unwrap().failure.is_some());
        j.update_run_status("r", RunStatus::Completed, Some(RunSettlementRecord { result: Some(Value::Null), ..Default::default() }));
        assert_eq!(j.get_run("r").unwrap().result, Some(Value::Null));
        j.update_run_status("r", RunStatus::Running, None);
        let r = j.get_run("r").unwrap();
        assert!(r.failure.is_none() && r.result.is_none() && r.stop_reason.is_none());
    }

    #[test]
    fn report_items_stripped_after_nth_and_kinds_filter() {
        let mut j = MemoryJournal::new();
        j.create_run(run("r")).unwrap();
        for i in 0..4 {
            j.append_event("r", ev("report", json!({"instance":{"siteId":"report#1","ordinal":i+1},"item":format!("i{i}")})));
        }
        let ev2 = j.list_events("r", &ListEvents { report_items_limit: Some(2), ..ListEvents::all() });
        assert!(ev2[1].event.get("item").is_some() && ev2[2].event.get("item").is_none() && ev2[3].event.get("item").is_none());
        let inst = InstanceRef::new("ask#1", 1);
        let mut n = NodeRecord::new("r", &inst, NodeKind::Ask, "abcd0000", NodeStatus::Completed);
        n.result = Some(json!("مرحبا"));
        j.put_node(n);
        assert_eq!(j.count_nodes("r", NodeKind::Ask), 1);
        assert_eq!(j.sum_result_bytes("r", NodeKind::Ask), "\"مرحبا\"".len());
        assert!(j.get_node("r", "ask#1", 1, false).unwrap().result.is_none());
        assert!(j.list_nodes("r", &ListNodes::kinds(&[NodeKind::Report], true)).is_empty());
    }
}
