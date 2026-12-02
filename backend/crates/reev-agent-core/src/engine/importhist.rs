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
