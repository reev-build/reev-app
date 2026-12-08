//! `session/create {importedHistory}`: seed a new session with history that came from elsewhere.
//!  - `sharedContext {title?, markdown, createdAt?, provenance{shareId, contextId?, status?, ...}}`: ONE model-visible,
//!    UI-hidden user message holding the markdown (kind `sharedContext`, no `message.added`), plus a persisted
//!    `session.historyImported` event that carries the provenance (contextId defaults to `legacy-shared-context-<sid>`,
//!    status to `pending`).
//!  - any other source (e.g. `claudeCode`) `{messages:[{role,content,timestamp?}], createdAt?, title?}`: the messages are
//!    appended in order as ordinary history. Timestamps are made strictly increasing so the order never flips.
//! Import never runs the model and never needs a bound model. Input is validated BEFORE the session is created, so a bad
//! import leaves no half-made session behind.
use super::*;

impl Engine {
    pub(crate) fn validate_imported_history(h: &Value) -> Result<(), RpcError> {
        if h.is_null() {
            return Ok(());
        }
        let src = h.get("source").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or_else(|| RpcError::invalid("importedHistory.source is required"))?;
        if src == "sharedContext" {
            h.get("markdown").and_then(Value::as_str).ok_or_else(|| RpcError::invalid("importedHistory.markdown must be a string"))?;
            h.pointer("/provenance/shareId").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or_else(|| RpcError::invalid("importedHistory.provenance.shareId is required"))?;
            return Ok(());
        }
        let msgs = h.get("messages").and_then(Value::as_array).ok_or_else(|| RpcError::invalid("importedHistory.messages must be an array"))?;
        for (i, m) in msgs.iter().enumerate() {
            if !matches!(m.get("role").and_then(Value::as_str), Some("user" | "assistant")) || m.get("content").and_then(Value::as_str).is_none() {
                return Err(RpcError::invalid(format!("importedHistory.messages[{i}] needs role user|assistant and string content")));
            }
        }
        Ok(())
    }

    /// `session/import {sessionId, cwd, importedHistory, title?, mode?, workspace?, workspaceIdentity?}`: the same
    /// seeding as `session/create {importedHistory}`, plus the three things an importer needs that a create does not:
    ///
    ///  - **A caller-chosen id, enforced.** The id is the import's identity: derive it from the source (a Claude Code
    ///    session's uuid), and a second import of the same source collides instead of making a second copy. An id that
    ///    is not adoptable is refused rather than aliased, because an aliased import would be unfindable by the id the
    ///    importer derived and every retry would import again.
    ///  - **A collision is an answer, not a failure.** When the id is already taken - resident or on disk - the result
    ///    is `{alreadyImported: true}`, so a re-scan of a directory full of sessions reports what it found instead of
    ///    failing on the work it already did.
    ///  - **The source's own times.** `createdAt`/`updatedAt` come from the imported history, so the row sorts and
    ///    reads as when the conversation happened, not as when it was copied.
    ///
    /// No model call and no turn: the messages are history, not a prompt. No `SessionStart` hook either (see
    /// `create_session_kind`'s `quiet`). Validation runs before anything is written, so a refused import leaves no
    /// half-made session behind and the same id can be retried after the input is fixed.
    pub(crate) fn import_session(&self, p: &Value) -> Result<Value, RpcError> {
        let session_id = p.get("sessionId").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| RpcError::invalid("sessionId is required"))?;
        if !adoptable_session_id(session_id) {
            return Err(RpcError::invalid(format!("sessionId is not adoptable (needs a ses_/sess_ prefix): {session_id}")));
        }
        let h = p.get("importedHistory").cloned().unwrap_or(Value::Null);
        if h.is_null() {
            return Err(RpcError::invalid("importedHistory is required"));
        }
        Engine::validate_imported_history(&h)?;
        if h.get("source").and_then(Value::as_str) != Some("sharedContext") && h.get("messages").and_then(Value::as_array).is_none_or(|m| m.is_empty()) {
            return Err(RpcError::invalid("importedHistory.messages is empty: nothing to import"));
        }
        let raw_cwd = p.get("cwd").and_then(Value::as_str).or_else(|| p.pointer("/workspace/workspacePath").and_then(Value::as_str)).unwrap_or("").trim().to_string();
        if raw_cwd.is_empty() {
            return Err(RpcError::invalid("cwd is required"));
        }
        // Already imported: the id is taken. Answer, do not fail, and write nothing.
        let taken = self.0.sessions.lock().unwrap_or_else(|e| e.into_inner()).contains_key(session_id) || self.0.cfg.store.load(session_id).map_err(io_err)?.is_some();
        if taken {
            return Ok(json!({"imported": false, "alreadyImported": true, "sessionId": session_id, "messageCount": 0}));
        }
        let mode = match p.get("mode").and_then(Value::as_str) {
            Some(m) => Some(Mode::parse(m).ok_or_else(|| RpcError::invalid(format!("unknown mode {m}")))?),
            None => None,
        };
        let ws = p.get("workspace").cloned().filter(Value::is_object).or_else(|| {
            let key = p.get("workspaceKey").and_then(Value::as_str).unwrap_or(&raw_cwd);
            let mut w = json!({"workspacePath": raw_cwd, "workspaceKey": key});
            if let Some(i) = p.get("workspaceIdentity").and_then(Value::as_str).filter(|i| !i.is_empty()) {
                w["workspaceIdentity"] = json!(i);
            }
            Some(w)
        });
        // The title rides on the history when the importer has one, so both callers agree on where it comes from.
        let title = h.get("title").and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()).map(String::from).or_else(|| p.get("title").and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()).map(String::from));
        self.create_session_kind(&raw_cwd, None, None, ws, mode, None, title, Some(session_id.to_string()), None, false, None, None, true)?;
        self.apply_imported_history(session_id, &h)?;
        let s = self.get(session_id)?;
        let msgs = self.all_messages(&s);
        let first = msgs.first().map(|m| m.ts);
        let last = msgs.last().map(|m| m.ts);
        let declared = h.get("createdAt").and_then(Value::as_u64);
        // Written through the resident session's own meta, not a copy: `session/list` answers from the resident
        // row, so a copy saved to disk alone would leave the sidebar reading "imported just now".
        let out_meta = {
            let mut meta = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            meta.created_at = match (declared, first) {
                (Some(c), Some(f)) => c.min(f),
                (Some(c), None) => c,
                (None, Some(f)) => f,
                (None, None) => meta.created_at,
            };
            meta.updated_at = last.unwrap_or(meta.created_at).max(meta.created_at);
            meta.clone()
        };
        self.0.cfg.store.save_meta(&out_meta).map_err(io_err)?;
        Ok(json!({"imported": true, "alreadyImported": false, "sessionId": session_id, "messageCount": out_meta.message_count, "session": crate::rpc::info(&out_meta, Status::Idle)}))
    }

    /// Apply an already validated import to a freshly created session.
    pub(crate) fn apply_imported_history(&self, session_id: &str, h: &Value) -> Result<(), RpcError> {
        if h.is_null() {
            return Ok(());
        }
        let s = self.get(session_id)?;
        let src = h.get("source").and_then(Value::as_str).unwrap_or("").to_string();
        let created = h.get("createdAt").and_then(Value::as_u64);
        let now = now_ms();
        if src == "sharedContext" {
            let at = created.unwrap_or(now);
            let prov = h.get("provenance").cloned().unwrap_or(Value::Null);
            let context_id = prov.get("contextId").and_then(Value::as_str).map(String::from).unwrap_or_else(|| format!("legacy-shared-context-{session_id}"));
            let status = prov.get("status").and_then(Value::as_str).unwrap_or("pending").to_string();
            let mut m = Message::user(h.get("markdown").and_then(Value::as_str).unwrap_or(""), None);
            m.ts = at;
            m.kind = Some("sharedContext".into());
            self.append_message_hidden(&s, m);
            if let Some(t) = h.get("title").and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()) {
                let mut meta = s.meta.lock().unwrap_or_else(|e| e.into_inner());
                meta.title = t.to_string();
                meta.title_is_auto = false;
            }
            let mut p = prov;
            p["contextId"] = json!(context_id);
            p["status"] = json!(status);
            self.emit(&s, "session.historyImported", json!({"source": src, "messageCount": 1, "provenance": p}));
            return Ok(());
        }
        let msgs = h.get("messages").and_then(Value::as_array).cloned().unwrap_or_default();
        let base = created.or_else(|| msgs.first().and_then(|m| m.get("timestamp")).and_then(Value::as_u64)).unwrap_or(now);
        let mut last = base.saturating_sub(1);
        for (i, m) in msgs.iter().enumerate() {
            let raw = m.get("timestamp").and_then(Value::as_u64).unwrap_or(base + i as u64);
            let ts = if raw > last { raw } else { last + 1 };
            last = ts;
            let text = m.get("content").and_then(Value::as_str).unwrap_or("");
            let mut msg = if m.get("role").and_then(Value::as_str) == Some("user") {
                Message::user(text, None)
            } else {
                Message { id: new_id("msg"), role: Role::Assistant, parts: vec![Part::Text { text: text.to_string() }], ts, turn_id: None, kind: None, keep_from: None }
            };
            msg.ts = ts;
            msg.kind = Some("imported".into());
            self.append_message_hidden(&s, msg.clone());
            if msg.role == Role::User {
                self.emit(&s, "message.added", json!({"messageId": msg.id, "role": "user", "text": text}));
            }
        }
        if let Some(t) = h.get("title").and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()) {
            let mut meta = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            meta.title = t.to_string();
            meta.title_is_auto = false;
        }
        self.emit(&s, "session.historyImported", json!({"source": src, "messageCount": msgs.len()}));
        Ok(())
    }

    /// Like `append_message` but never announces the message to the UI (the caller emits what the UI should see).
    pub(crate) fn append_message_hidden(&self, s: &Arc<Session>, m: Message) {
        let id = {
            let mut meta = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            meta.message_count += 1;
            meta.updated_at = now_ms();
            meta.session_id.clone()
        };
        if self.0.cfg.store.append_message(&id, &m).is_err() {
            s.no_spill.store(true, Ordering::SeqCst);
        }
        s.messages.lock().unwrap_or_else(|e| e.into_inner()).push(m);
        s.view_dirty();
    }
}

impl Engine {
    /// Once per user turn: project-instructions hash and skills set vs the last seen values. The first turn only records
    /// the baseline. Never holds `meta`/`live_seen` while calling the probes or emitting.
    pub(crate) fn live_probes(&self, s: &Arc<Session>, turn_id: &str) {
        if self.0.cfg.instructions_hash.is_none() && self.0.cfg.skills_live.is_none() {
            return;
        }
        let cwd = s.meta.lock().unwrap_or_else(|e| e.into_inner()).cwd.clone();
        let hash = self.0.cfg.instructions_hash.as_ref().map(|f| f(&cwd));
        let skills = self.0.cfg.skills_live.as_ref().map(|f| {
            let mut v = f(&cwd);
            v.sort();
            v.dedup();
            v
        });
        let (old_hash, old_skills) = {
            let mut g = s.live_seen.lock().unwrap_or_else(|e| e.into_inner());
            let old = g.clone();
            if hash.is_some() {
                g.0 = hash.clone();
            }
            if skills.is_some() {
                g.1 = skills.clone();
            }
            old
        };
        if let (Some(o), Some(n)) = (&old_hash, &hash) {
            if o != n {
                self.emit(s, "instructions.changed", json!({"turnId": turn_id, "banner": crate::banner::instructions_changed(turn_id)}));
            }
        }
        if let (Some(o), Some(n)) = (&old_skills, &skills) {
            if o != n {
                let added: Vec<&String> = n.iter().filter(|x| !o.contains(x)).collect();
                let removed: Vec<&String> = o.iter().filter(|x| !n.contains(x)).collect();
                let fmt = |v: &[&String]| v.iter().map(|x| x.as_str()).collect::<Vec<_>>().join(", ");
                let mut text = String::from("[Skills updated]");
                if !added.is_empty() {
                    text.push_str(&format!("\nNow available: {}", fmt(&added)));
                }
                if !removed.is_empty() {
                    text.push_str(&format!("\nNo longer available: {}", fmt(&removed)));
                }
                let mut m = Message::user(&text, Some(turn_id.to_string()));
                m.kind = Some("skillsLive".into());
                self.append_message_hidden(s, m);
                self.emit(s, "skills.live", json!({"turnId": turn_id, "added": added, "removed": removed}));
            }
        }
    }
}
