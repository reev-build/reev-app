//! A journal that survives app restarts: [`MemoryJournal`] plus an append-only JSON-lines log
//! (one file per run, `<dir>/<run id>.jsonl`). Every mutation is appended as one line; opening a file replays the
//! lines into a fresh `MemoryJournal`, so a run can be resumed by replay after the process died.
//!
//! The log is private storage, not a wire format: it mirrors the `Journal` calls one to one.
use crate::journal::{Journal, ListEvents, ListNodes, MemoryJournal};
use crate::types::*;
use serde_json::{json, Map, Value};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

pub struct FileJournal {
    mem: MemoryJournal,
    file: Option<File>,
    path: PathBuf,
}

fn s(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).map(str::to_string)
}
fn u(v: &Value, k: &str) -> Option<u64> {
    v.get(k).and_then(Value::as_u64)
}
fn nn(v: &Value, k: &str) -> Option<Value> {
    v.get(k).filter(|x| !x.is_null()).cloned()
}
fn put(m: &mut Map<String, Value>, k: &str, v: Option<Value>) {
    if let Some(v) = v {
        m.insert(k.to_string(), v);
    }
}
fn ps(v: &Option<String>) -> Option<Value> {
    v.as_ref().map(|x| json!(x))
}

fn persona_json(p: &Persona) -> Value {
    let mut m = Map::new();
    put(&mut m, "name", ps(&p.name));
    put(&mut m, "system", ps(&p.system));
    put(&mut m, "model", ps(&p.model));
    Value::Object(m)
}
fn persona_from(v: &Value) -> Persona {
    Persona { name: s(v, "name"), system: s(v, "system"), model: s(v, "model") }
}

fn run_json(r: &RunRecord) -> Value {
    let mut m = Map::new();
    m.insert("runId".into(), json!(r.run_id));
    put(&mut m, "parentSessionId", ps(&r.parent_session_id));
    put(&mut m, "cwd", ps(&r.cwd));
    put(&mut m, "name", ps(&r.name));
    put(&mut m, "toolCallId", ps(&r.tool_call_id));
    put(&mut m, "scriptText", ps(&r.script_text));
    put(&mut m, "scriptHash", ps(&r.script_hash));
    put(&mut m, "args", r.args.clone());
    put(&mut m, "resumedFrom", ps(&r.resumed_from));
    put(&mut m, "caps", r.caps.map(|c| c.to_json()));
    m.insert("spentTokens".into(), json!(r.spent_tokens));
    put(&mut m, "status", r.status.map(|x| json!(x.as_str())));
    put(&mut m, "stopReason", r.stop_reason.map(|x| json!(x.as_str())));
    put(&mut m, "supersededBy", ps(&r.superseded_by));
    put(&mut m, "failure", r.failure.clone());
    put(&mut m, "result", r.result.clone());
    Value::Object(m)
}
fn run_from(v: &Value) -> RunRecord {
    RunRecord {
        run_id: s(v, "runId").unwrap_or_default(),
        parent_session_id: s(v, "parentSessionId"),
        cwd: s(v, "cwd"),
        name: s(v, "name"),
        tool_call_id: s(v, "toolCallId"),
        script_text: s(v, "scriptText"),
        script_hash: s(v, "scriptHash"),
        args: nn(v, "args"),
        resumed_from: s(v, "resumedFrom"),
        caps: v.get("caps").and_then(|c| u(c, "maxConcurrency")).map(|n| Caps { max_concurrency: n as u32 }),
        spent_tokens: u(v, "spentTokens").unwrap_or(0),
        status: s(v, "status").and_then(|x| RunStatus::parse(&x)),
        stop_reason: s(v, "stopReason").and_then(|x| StopReason::parse(&x)),
        superseded_by: s(v, "supersededBy"),
        failure: nn(v, "failure"),
        result: nn(v, "result"),
    }
}

fn settlement_json(x: &RunSettlementRecord) -> Value {
    let mut m = Map::new();
    put(&mut m, "stopReason", x.stop_reason.map(|r| json!(r.as_str())));
    put(&mut m, "supersededBy", ps(&x.superseded_by));
    put(&mut m, "failure", x.failure.clone());
    put(&mut m, "result", x.result.clone());
    Value::Object(m)
}
fn settlement_from(v: &Value) -> RunSettlementRecord {
    RunSettlementRecord { stop_reason: s(v, "stopReason").and_then(|x| StopReason::parse(&x)), superseded_by: s(v, "supersededBy"), failure: nn(v, "failure"), result: nn(v, "result") }
}

fn kind_from(x: &str) -> Option<NodeKind> {
    NODE_KINDS.iter().copied().find(|k| k.as_str() == x)
}
fn node_status_from(x: &str) -> Option<NodeStatus> {
    [NodeStatus::Running, NodeStatus::Completed, NodeStatus::Failed].into_iter().find(|k| k.as_str() == x)
}

fn node_json(n: &NodeRecord) -> Value {
    let mut m = Map::new();
    m.insert("runId".into(), json!(n.run_id));
    m.insert("siteId".into(), json!(n.site_id));
    m.insert("ordinal".into(), json!(n.ordinal));
    m.insert("kind".into(), json!(n.kind.as_str()));
    put(&mut m, "actorSiteId", ps(&n.actor_site_id));
    put(&mut m, "actorOrdinal", n.actor_ordinal.map(|x| json!(x)));
    put(&mut m, "actorSeq", n.actor_seq.map(|x| json!(x)));
    m.insert("inputHash".into(), json!(n.input_hash));
    m.insert("status".into(), json!(n.status.as_str()));
    put(&mut m, "result", n.result.clone());
    put(&mut m, "error", n.error.clone());
    put(&mut m, "stats", n.stats.map(|x| x.to_json()));
    put(&mut m, "artifactId", ps(&n.artifact_id));
    put(&mut m, "input", n.input.clone());
    put(&mut m, "messageBoundary", n.message_boundary.map(|x| json!(x)));
    Value::Object(m)
}
fn node_from(v: &Value) -> Option<NodeRecord> {
    Some(NodeRecord {
        run_id: s(v, "runId")?,
        site_id: s(v, "siteId")?,
        ordinal: u(v, "ordinal")? as u32,
        kind: kind_from(&s(v, "kind")?)?,
        actor_site_id: s(v, "actorSiteId"),
        actor_ordinal: u(v, "actorOrdinal").map(|x| x as u32),
        actor_seq: u(v, "actorSeq").map(|x| x as u32),
        input_hash: s(v, "inputHash").unwrap_or_default(),
        status: node_status_from(&s(v, "status")?)?,
        result: nn(v, "result"),
        error: nn(v, "error"),
        stats: v.get("stats").filter(|x| x.is_object()).map(|x| AskStats {
            tokens: u(x, "tokens").unwrap_or(0),
            tool_calls: u(x, "toolCalls").unwrap_or(0),
            turns: u(x, "turns").unwrap_or(0),
            world_tool_calls: u(x, "worldToolCalls"),
        }),
        artifact_id: s(v, "artifactId"),
        input: nn(v, "input"),
        message_boundary: u(v, "messageBoundary").map(|x| x as u32),
    })
}

fn actor_json(a: &ActorRecord) -> Value {
    let mut m = Map::new();
    m.insert("runId".into(), json!(a.run_id));
    m.insert("siteId".into(), json!(a.site_id));
    m.insert("ordinal".into(), json!(a.ordinal));
    put(&mut m, "name", ps(&a.name));
    put(&mut m, "persona", a.persona.as_ref().map(persona_json));
    put(&mut m, "sessionId", ps(&a.session_id));
    put(&mut m, "resolvedModel", ps(&a.resolved_model));
    Value::Object(m)
}
fn actor_from(v: &Value) -> Option<ActorRecord> {
    Some(ActorRecord {
        run_id: s(v, "runId")?,
        site_id: s(v, "siteId")?,
        ordinal: u(v, "ordinal")? as u32,
        name: s(v, "name"),
        persona: v.get("persona").filter(|x| x.is_object()).map(persona_from),
        session_id: s(v, "sessionId"),
        resolved_model: s(v, "resolvedModel"),
    })
}

impl FileJournal {
    /// Open (replaying an existing log) or create `path`. A malformed or truncated last line (a crash mid-write) is skipped.
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("journal dir: {e}"))?;
        }
        let mut mem = MemoryJournal::new();
        if path.exists() {
            let f = File::open(path).map_err(|e| format!("journal open: {e}"))?;
            for line in BufReader::new(f).lines().map_while(Result::ok) {
                if let Ok(v) = serde_json::from_str::<Value>(&line) {
                    Self::apply(&mut mem, &v);
                }
            }
        }
        let file = OpenOptions::new().create(true).append(true).open(path).map_err(|e| format!("journal open: {e}"))?;
        Ok(Self { mem, file: Some(file), path: path.to_path_buf() })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn apply(mem: &mut MemoryJournal, v: &Value) {
        match v.get("op").and_then(Value::as_str).unwrap_or("") {
            "run" => {
                if let Some(r) = v.get("r") {
                    let _ = mem.create_run(run_from(r));
                }
            }
            "status" => {
                if let (Some(id), Some(st)) = (s(v, "runId"), s(v, "status").and_then(|x| RunStatus::parse(&x))) {
                    mem.update_run_status(&id, st, v.get("settlement").filter(|x| x.is_object()).map(settlement_from));
                }
            }
            "usage" => {
                if let (Some(id), Some(n)) = (s(v, "runId"), u(v, "spentTokens")) {
                    mem.update_run_usage(&id, n);
                }
            }
            "caps" => {
                if let (Some(id), Some(n)) = (s(v, "runId"), u(v, "maxConcurrency")) {
                    mem.update_run_caps(&id, Caps { max_concurrency: n as u32 });
                }
            }
            "script" => {
                if let (Some(id), Some(t), Some(h)) = (s(v, "runId"), s(v, "text"), s(v, "hash")) {
                    mem.update_run_script(&id, &t, &h);
                }
            }
            "actor" => {
                if let Some(a) = v.get("a").and_then(actor_from) {
                    mem.put_actor(a);
                }
            }
            "node" => {
                if let Some(n) = v.get("n").and_then(node_from) {
                    mem.put_node(n);
                }
            }
            "event" => {
                if let (Some(id), Some(e)) = (s(v, "runId"), v.get("e")) {
                    mem.append_event(&id, e.clone());
                }
            }
            _ => {}
        }
    }

    fn log(&mut self, v: Value) {
        if let Some(f) = self.file.as_mut() {
            let mut line = v.to_string();
            line.push('\n');
            if f.write_all(line.as_bytes()).and_then(|_| f.flush()).is_err() {
                // disk trouble: keep running in memory rather than killing the run
                self.file = None;
            }
        }
    }
}

impl Journal for FileJournal {
    fn create_run(&mut self, record: RunRecord) -> Result<(), String> {
        let j = run_json(&record);
        self.mem.create_run(record)?;
        self.log(json!({"op": "run", "r": j}));
        Ok(())
    }
    fn get_run(&self, run_id: &str) -> Option<RunRecord> {
        self.mem.get_run(run_id)
    }
    fn update_run_status(&mut self, run_id: &str, status: RunStatus, settlement: Option<RunSettlementRecord>) {
        let st = settlement.as_ref().map(settlement_json);
        self.mem.update_run_status(run_id, status, settlement);
        let mut m = json!({"op": "status", "runId": run_id, "status": status.as_str()});
        if let Some(st) = st {
            m["settlement"] = st;
        }
        self.log(m);
    }
    fn update_run_usage(&mut self, run_id: &str, spent_tokens: u64) {
        self.mem.update_run_usage(run_id, spent_tokens);
        self.log(json!({"op": "usage", "runId": run_id, "spentTokens": spent_tokens}));
    }
    fn update_run_caps(&mut self, run_id: &str, caps: Caps) {
        self.mem.update_run_caps(run_id, caps);
        self.log(json!({"op": "caps", "runId": run_id, "maxConcurrency": caps.max_concurrency}));
    }
    fn update_run_script(&mut self, run_id: &str, text: &str, hash: &str) {
        self.mem.update_run_script(run_id, text, hash);
        self.log(json!({"op": "script", "runId": run_id, "text": text, "hash": hash}));
    }
    fn put_actor(&mut self, record: ActorRecord) {
        let j = actor_json(&record);
        self.mem.put_actor(record);
        self.log(json!({"op": "actor", "a": j}));
    }
    fn get_actor(&self, run_id: &str, site_id: &str, ordinal: u32) -> Option<ActorRecord> {
        self.mem.get_actor(run_id, site_id, ordinal)
    }
    fn list_actors(&self, run_id: &str, name: Option<&str>, with_persona: bool) -> Vec<ActorRecord> {
        self.mem.list_actors(run_id, name, with_persona)
    }
    fn put_node(&mut self, record: NodeRecord) {
        let j = node_json(&record);
        self.mem.put_node(record);
        self.log(json!({"op": "node", "n": j}));
    }
    fn get_node(&self, run_id: &str, site_id: &str, ordinal: u32, with_result: bool) -> Option<NodeRecord> {
        self.mem.get_node(run_id, site_id, ordinal, with_result)
    }
    fn list_nodes(&self, run_id: &str, opts: &ListNodes) -> Vec<NodeRecord> {
        self.mem.list_nodes(run_id, opts)
    }
    fn count_nodes(&self, run_id: &str, kind: NodeKind) -> usize {
        self.mem.count_nodes(run_id, kind)
    }
    fn sum_result_bytes(&self, run_id: &str, kind: NodeKind) -> usize {
        self.mem.sum_result_bytes(run_id, kind)
    }
    fn append_event(&mut self, run_id: &str, event: Value) -> StoredEvent {
        let stored = self.mem.append_event(run_id, event.clone());
        self.log(json!({"op": "event", "runId": run_id, "e": event}));
        stored
    }
    fn list_events(&self, run_id: &str, opts: &ListEvents) -> Vec<StoredEvent> {
        self.mem.list_events(run_id, opts)
    }
}

/// Ids of the runs under `dir` whose journal says they never settled (status pending or running): the ones to resume
/// after a restart. A run file that cannot be read is skipped.
pub fn unsettled_runs(dir: &Path) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    let mut out = vec![];
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("jsonl") {
            continue;
        }
        let Some(id) = p.file_stem().and_then(|x| x.to_str()).map(str::to_string) else { continue };
        if let Ok(j) = FileJournal::open(&p) {
            if let Some(r) = j.get_run(&id) {
                if !r.status.map(|s| s.is_terminal()).unwrap_or(false) {
                    out.push(id);
                }
            }
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fj-{name}-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn a_journal_survives_reopen_with_runs_actors_nodes_and_events() {
        let dir = tmp("a");
        let p = dir.join("run-1.jsonl");
        {
            let mut j = FileJournal::open(&p).unwrap();
            j.create_run(RunRecord { run_id: "run-1".into(), script_text: Some("x".into()), script_hash: Some("h".into()), caps: Some(Caps { max_concurrency: 3 }), status: Some(RunStatus::Running), args: Some(json!({"a": 1})), ..Default::default() }).unwrap();
            j.put_actor(ActorRecord { run_id: "run-1".into(), site_id: "agent#1".into(), ordinal: 1, name: Some("Ann".into()), persona: Some(Persona { name: Some("Ann".into()), system: Some("be brief".into()), model: None }), ..Default::default() });
            let mut n = NodeRecord::new("run-1", &InstanceRef::new("ask#1", 1), NodeKind::Ask, "hash", NodeStatus::Completed);
            n.result = Some(json!("done"));
            n.stats = Some(AskStats { tokens: 9, tool_calls: 1, turns: 2, world_tool_calls: None });
            j.put_node(n);
            j.append_event("run-1", ev("log", json!({"message": "hi"})));
            j.update_run_usage("run-1", 9);
            j.update_run_script("run-1", "y", "h2");
        }
        let j = FileJournal::open(&p).unwrap();
        let r = j.get_run("run-1").unwrap();
        assert_eq!((r.script_text.as_deref(), r.script_hash.as_deref(), r.spent_tokens), (Some("y"), Some("h2"), 9));
        assert_eq!(r.caps, Some(Caps { max_concurrency: 3 }));
        assert_eq!(r.args, Some(json!({"a": 1})));
        assert_eq!(j.get_actor("run-1", "agent#1", 1).unwrap().persona.unwrap().system.as_deref(), Some("be brief"));
        let n = j.get_node("run-1", "ask#1", 1, true).unwrap();
        assert_eq!((n.result, n.stats.unwrap().tokens, n.kind, n.status), (Some(json!("done")), 9, NodeKind::Ask, NodeStatus::Completed));
        assert_eq!(j.list_events("run-1", &ListEvents::all()).len(), 1);
        assert_eq!(unsettled_runs(&dir), vec!["run-1".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settled_runs_are_not_resumable_and_a_torn_last_line_is_skipped() {
        let dir = tmp("b");
        let p = dir.join("run-2.jsonl");
        {
            let mut j = FileJournal::open(&p).unwrap();
            j.create_run(RunRecord { run_id: "run-2".into(), status: Some(RunStatus::Running), ..Default::default() }).unwrap();
            j.update_run_status("run-2", RunStatus::Completed, Some(RunSettlementRecord { result: Some(json!({"ok": true})), ..Default::default() }));
        }
        std::fs::OpenOptions::new().append(true).open(&p).unwrap().write_all(b"{\"op\":\"usage\",\"runI").unwrap();
        let j = FileJournal::open(&p).unwrap();
        let r = j.get_run("run-2").unwrap();
        assert_eq!((r.status, r.result), (Some(RunStatus::Completed), Some(json!({"ok": true}))));
        assert!(unsettled_runs(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
