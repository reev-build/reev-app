//! Agent memory writes: propose, approve, undo. The extractor (or a memory tool) calls `Engine::memory_propose`;
//! the text is secret-redacted, keyed by workspace id and held as a proposal until the user approves it
//! (`memory/approve`, optionally with edited text). With `memory_approval = false` it is written at once and shown as
//! "memory updated" with undo. Events: `memory.proposed`, `memory.updated`, `memory.rejected`, `memory.undone`.
//! Proposals live in memory only: a restart drops the pending ones (nothing was written yet).
use super::*;

/// Persistence for approved entries, supplied by the host (files under the workspace memory directory).
pub trait MemoryStorePort: Send + Sync {
    /// Append/store an entry; returns a version id that `undo` can revert.
    fn write(&self, workspace_key: &str, topic: &str, text: &str) -> Result<String, String>;
    fn undo(&self, workspace_key: &str, version_id: &str) -> Result<(), String>;
}

#[derive(Clone, Debug)]
pub(crate) struct Proposal {
    pub id: String,
    pub session_id: String,
    pub workspace_key: String,
    pub topic: String,
    pub text: String,
    pub redactions: usize,
    pub version: Option<String>,
    pub state: &'static str, // pending | written | rejected | undone
}

/// The workspace a memory write lands in: `workspaceKey`, which is what `createSession` stores on
/// the session's workspace ref (`rpc.rs:187`, `{workspacePath, workspaceKey}`). `id` and
/// `workspaceId` stay behind it for refs written by other callers, and the session's cwd is the
/// last resort. `memory_approve` hands this same value to `store.write`, so a client that names it
/// names the destination the write actually uses, and a proposal keeps the key it was proposed with
/// even if the session's workspace ref changes later.
fn key_of(m: &SessionMeta) -> String {
    m.workspace
        .as_ref()
        .and_then(|w| w["workspaceKey"].as_str().or_else(|| w["id"].as_str()).or_else(|| w["workspaceId"].as_str()))
        .map(String::from)
        .unwrap_or_else(|| m.cwd.clone())
}

impl Engine {
    fn proposal_json(p: &Proposal) -> Value {
        json!({"proposalId": p.id, "sessionId": p.session_id, "workspaceKey": p.workspace_key, "topic": p.topic, "text": p.text, "redactions": p.redactions, "state": p.state, "versionId": p.version})
    }

    /// Record a memory write request from the agent. Returns the proposal (state `pending`, or `written` when
    /// approval is off).
    pub fn memory_propose(&self, session_id: &str, topic: &str, text: &str) -> Result<Value, RpcError> {
        self.memory_propose_i(session_id, topic, text, false)
    }

    /// `force_pending`: the proposal waits for the user even when `memory_approval` is off (the extractor's rule).
    pub(crate) fn memory_propose_i(&self, session_id: &str, topic: &str, text: &str, force_pending: bool) -> Result<Value, RpcError> {
        let s = self.get(session_id)?;
        if self.0.cfg.memory_store.is_none() {
            return Err(RpcError::invalid("memory store not configured"));
        }
        let (clean, n) = crate::text::redact_secrets(text);
        if clean.trim().is_empty() {
            return Err(RpcError::invalid("empty memory"));
        }
        let key = key_of(&s.meta.lock().unwrap_or_else(|e| e.into_inner()));
        let p = Proposal { id: new_id("mem"), session_id: session_id.to_string(), workspace_key: key, topic: topic.to_string(), text: clean, redactions: n, version: None, state: "pending" };
        self.0.proposals.lock().unwrap_or_else(|e| e.into_inner()).insert(p.id.clone(), p.clone());
        self.emit(&s, "memory.proposed", Self::proposal_json(&p));
        if self.0.cfg.memory_approval || force_pending {
            return Ok(Self::proposal_json(&p));
        }
        self.memory_approve(&p.id, None)
    }

    pub fn memory_approve(&self, id: &str, edited: Option<&str>) -> Result<Value, RpcError> {
        let store = self.0.cfg.memory_store.clone().ok_or_else(|| RpcError::invalid("memory store not configured"))?;
        let mut p = self.take_proposal(id, "pending")?;
        if let Some(e) = edited {
            let (c, n) = crate::text::redact_secrets(e);
            if c.trim().is_empty() {
                self.put_proposal(p);
                return Err(RpcError::invalid("empty memory"));
            }
            p.text = c;
            p.redactions += n;
        }
        match store.write(&p.workspace_key, &p.topic, &p.text) {
            Ok(v) => {
                p.version = Some(v);
                p.state = "written";
            }
            Err(e) => {
                self.put_proposal(p);
                return Err(RpcError::invalid(&format!("memory write failed: {e}")));
            }
        }
        let j = Self::proposal_json(&p);
        let sid = p.session_id.clone();
        self.put_proposal(p);
        if let Ok(s) = self.get(&sid) {
            self.emit(&s, "memory.updated", json!({"proposal": j, "undoable": true}));
        }
        Ok(j)
    }

    pub fn memory_reject(&self, id: &str) -> Result<Value, RpcError> {
        let mut p = self.take_proposal(id, "pending")?;
        p.state = "rejected";
        let (j, sid) = (Self::proposal_json(&p), p.session_id.clone());
        self.put_proposal(p);
        if let Ok(s) = self.get(&sid) {
            self.emit(&s, "memory.rejected", j.clone());
        }
        Ok(j)
    }

    pub fn memory_undo(&self, id: &str) -> Result<Value, RpcError> {
        let store = self.0.cfg.memory_store.clone().ok_or_else(|| RpcError::invalid("memory store not configured"))?;
        let mut p = self.take_proposal(id, "written")?;
        let v = p.version.clone().unwrap_or_default();
        if let Err(e) = store.undo(&p.workspace_key, &v) {
            self.put_proposal(p);
            return Err(RpcError::invalid(&format!("undo failed: {e}")));
        }
        p.state = "undone";
        let (j, sid) = (Self::proposal_json(&p), p.session_id.clone());
        self.put_proposal(p);
        if let Ok(s) = self.get(&sid) {
            self.emit(&s, "memory.undone", j.clone());
        }
        Ok(j)
    }

    pub fn memory_pending(&self, session_id: Option<&str>) -> Value {
        let g = self.0.proposals.lock().unwrap_or_else(|e| e.into_inner());
        let mut v: Vec<&Proposal> = g.values().filter(|p| p.state == "pending" && session_id.map_or(true, |s| s == p.session_id)).collect();
        v.sort_by(|a, b| a.id.cmp(&b.id));
        json!({"proposals": v.into_iter().map(Self::proposal_json).collect::<Vec<_>>()})
    }

    fn take_proposal(&self, id: &str, want: &str) -> Result<Proposal, RpcError> {
        let mut g = self.0.proposals.lock().unwrap_or_else(|e| e.into_inner());
        match g.get(id) {
            None => Err(RpcError::invalid("unknown proposal")),
            Some(p) if p.state != want => Err(RpcError::invalid(&format!("proposal is {}", p.state))),
            Some(_) => Ok(g.remove(id).unwrap()),
        }
    }

    fn put_proposal(&self, p: Proposal) {
        self.0.proposals.lock().unwrap_or_else(|e| e.into_inner()).insert(p.id.clone(), p);
    }
}
