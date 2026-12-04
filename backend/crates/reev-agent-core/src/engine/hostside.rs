//! Host-side services for MCP client features (sampling): a one-shot model call that never touches a session's
//! history or tools, and a user approval prompt over the normal host permission channel.
use super::*;

/// What an MCP server asked the host model to complete (already validated and capped by the sampling gate).
pub struct HostSample {
    pub server: String,
    pub system: Option<String>,
    pub messages: Vec<(String, String)>,
    pub max_tokens: u32,
    pub temperature: Option<f64>,
}

impl Engine {
    /// Send a host notification (`mcp-apps/uiMessage` etc.) to the attached listener; false when none is attached.
    pub fn host_notify(&self, method: &str, params: Value) -> bool {
        let n = self.0.notify.lock().unwrap_or_else(|e| e.into_inner()).clone();
        match n {
            Some(n) => {
                n(method, params);
                true
            }
            None => false,
        }
    }
    /// One text completion on the session's active model: no tools, `toolChoice: none`, isolated from the session
    /// history (so it can never read or change it), counted as a side request in the session's usage.
    /// Returns (model id, stop reason, text). The model is the host's choice; the server's hints are not used.
    pub fn host_sample(&self, session_id: Option<&str>, req: &HostSample) -> Result<(String, String, String), String> {
        let s = match session_id {
            Some(id) => Some(self.get(id).map_err(|e| e.message)?),
            None => None,
        };
        let (model, selection) = match &s {
            Some(s) => {
                let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
                (m.model.clone(), m.model_selection.clone())
            }
            None => (self.0.cfg.default_model.clone(), None),
        };
        if model.is_none() && selection.is_none() {
            return Err("no model configured".into());
        }
        let mut msgs = vec![];
        for (role, text) in &req.messages {
            msgs.push(if role == "assistant" {
                Message { id: new_id("msg"), role: Role::Assistant, parts: vec![Part::Text { text: text.clone() }], ts: now_ms(), turn_id: None, kind: None, keep_from: None }
            } else {
                Message::user(text, None)
            });
        }
        let mr = ModelRequest { session_id: None, model: model.clone(), model_selection: with_tool_choice_none(selection), thought_level: None, system: req.system.clone(), messages: msgs.into(), tools: vec![] };
        let cancel: Cancel = Arc::new(AtomicBool::new(false));
        let (mut text, mut usage) = (String::new(), Usage::default());
        let stop = {
            let mut emit = |ev: ModelEvent| match ev {
                ModelEvent::Text(t) => text.push_str(&t),
                ModelEvent::Usage(u) => usage.add(&u),
                _ => {}
            };
            self.0.cfg.model.stream(&mr, &cancel, &mut emit).map_err(|e| e.to_string())?
        };
        // the server asked for at most max_tokens: clip what a provider that ignores the cap returned
        let cap_chars = (req.max_tokens as usize).saturating_mul(8).max(64);
        if text.chars().count() > cap_chars {
            text = text.chars().take(cap_chars).collect();
        }
        if let Some(s) = &s {
            s.meta.lock().unwrap_or_else(|e| e.into_inner()).usage.add(&usage);
            self.persist_meta(s);
            self.emit(s, "mcp.sampling", json!({"server": req.server, "inputTokens": usage.input_tokens, "outputTokens": usage.output_tokens}));
        }
        let stop = match stop {
            StopReason::MaxTokens => "maxTokens",
            _ => "endTurn",
        };
        Ok((model.unwrap_or_default(), stop.into(), text))
    }

    /// Ask the user (through the host's permission channel) before an MCP server's request is served.
    /// No host, no answer within the permission timeout (default 120 s), or any answer except allow = false.
    pub fn host_approval(&self, session_id: Option<&str>, tool_name: &str, title: &str, detail: &str) -> bool {
        let Some(host) = self.0.host.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return false };
        let s = session_id.and_then(|id| self.get(id).ok());
        let rid = format!("perm-{}", self.0.next_req.fetch_add(1, Ordering::SeqCst));
        let (tx, rx) = channel();
        self.0.pending.lock().unwrap_or_else(|e| e.into_inner()).insert(rid.clone(), tx);
        let params = json!({"requestId": rid, "sessionId": session_id, "toolName": tool_name, "input": {"detail": detail},
            "reason": format!("{title}: {detail}"), "riskLevel": "medium",
            "options": [
                {"optionId": "allow_once", "kind": "allow_once", "name": "Allow once", "response": {"decision": "allow", "reason": "Approved once"}},
                {"optionId": "deny", "kind": "deny", "name": "Deny", "response": {"decision": "deny", "reason": "Denied by user"}}
            ]});
        if let Some(s) = &s {
            self.emit(s, "permission.requested", json!({"requestId": rid, "toolName": tool_name, "title": title, "detail": detail, "riskLevel": "medium"}));
        }
        host(Value::String(rid.clone()), "interaction/requestPermission", params);
        let wait = self.0.cfg.permission_timeout.unwrap_or(Duration::from_secs(120));
        let res = rx.recv_timeout(wait);
        self.0.pending.lock().unwrap_or_else(|e| e.into_inner()).remove(&rid);
        let ok = match res {
            Ok(Ok(v)) => matches!(v.get("decision").or_else(|| v.get("outcome")).and_then(Value::as_str), Some("allow") | Some("allowOnce") | Some("approved") | Some("selected")),
            _ => false,
        };
        if let Some(s) = &s {
            self.emit(s, "permission.resolved", json!({"requestId": rid, "toolName": tool_name, "decision": if ok { "allow" } else { "deny" }}));
        }
        ok
    }
}
