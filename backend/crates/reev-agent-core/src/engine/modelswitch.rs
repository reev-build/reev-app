//! Mid-run model switching. A model change while a turn is running is a *pending switch*: it is stored in
//! `SessionMeta` (so it survives disconnects and restarts) and applied at the next response boundary, never
//! in the middle of a stream or tool call. See the module docs in REPORT-modelswitch.md for the edge cases.
use super::*;

const SEEN_IDS: usize = 16;

fn same(a_model: &Option<String>, a_sel: &Option<Value>, b_model: &Option<String>, b_sel: &Option<Value>) -> bool {
    let id = |m: &Option<String>, s: &Option<Value>| s.as_ref().and_then(|v| v["modelId"].as_str()).map(String::from).or_else(|| m.clone());
    let prov = |s: &Option<Value>| s.as_ref().and_then(|v| v["providerId"].as_str()).map(String::from);
    // The reasoning level is part of the target: picking another level on the same model is a real switch,
    // not "already active". Without this the pill's pick was dropped as a no-op and the session kept sending
    // the level it was created with.
    let level = |s: &Option<Value>| s.as_ref().and_then(|v| v.pointer("/options/reasoningLevel")).and_then(Value::as_str).map(String::from);
    id(a_model, a_sel) == id(b_model, b_sel) && prov(a_sel) == prov(b_sel) && level(a_sel) == level(b_sel)
}

/// The reasoning level a selection carries, if it names one.
pub(crate) fn selection_level(sel: &Option<Value>) -> Option<String> {
    sel.as_ref().and_then(|v| v.pointer("/options/reasoningLevel")).and_then(Value::as_str).filter(|l| !l.is_empty()).map(String::from)
}

fn target_json(m: &Option<String>, s: &Option<Value>) -> Value {
    json!({"model": m, "modelSelection": s})
}

impl Engine {
    fn is_running(&self, s: &Arc<Session>) -> bool {
        s.queue.lock().unwrap_or_else(|e| e.into_inner()).running
    }

    fn gate(&self, model: &Option<String>, sel: &Option<Value>) -> Result<(), String> {
        match &self.0.cfg.model_gate {
            Some(g) => g(model.as_deref(), sel.as_ref()),
            None => Ok(()),
        }
    }

    /// Request a model change. Idle session: applied now. Running: queued, applied at the next response boundary.
    /// `client_id` makes the call idempotent (a client that lost the reply or reconnects can resend it).
    pub fn set_model_switch(&self, id: &str, model: Option<String>, selection: Option<Value>, client_id: Option<String>, propagate: bool) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        if model.is_none() && selection.is_none() {
            return Err(RpcError::invalid("model required"));
        }
        // A client picking a model builds the selection here, so this is construction, not execution:
        // the highest declared reasoning level goes on (reference completeNewModelSelection).
        let selection = self.complete_selection(selection);
        // sessions that reach here with a bare selection take the id from it
        let model = model.or_else(|| selection.as_ref().and_then(|v| v["modelId"].as_str()).map(String::from));
        if let Some(cid) = &client_id {
            let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            let dup = m.applied_switch_client_ids.contains(cid) || m.pending_switch.as_ref().map_or(false, |p| p.client_id.as_deref() == Some(cid.as_str()));
            drop(m);
            if dup {
                let mut st = self.model_state_of(&s);
                st["duplicate"] = json!(true);
                return Ok(st);
            }
        }
        if let Err(reason) = self.gate(&model, &selection) {
            self.emit(&s, "model.switchFailed", json!({"stage": "queue", "to": target_json(&model, &selection), "code": "unentitled", "reason": reason, "clientSwitchId": client_id}));
            return Err(RpcError::new(RpcError::INVALID_PARAMS, format!("model not available: {reason}")));
        }
        let running = self.is_running(&s);
        let (switch_id, from, superseded, reverted) = {
            let mut m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            let from = target_json(&m.model, &m.model_selection);
            let old = m.pending_switch.take();
            let to_active = same(&model, &selection, &m.model, &m.model_selection);
            if to_active {
                // asking for the model already active: drops any pending switch
                m.updated_at = now_ms();
                (String::new(), from, old.map(|p| p.switch_id), true)
            } else {
                m.switch_seq += 1;
                let sw = new_id("sw");
                m.pending_switch = Some(PendingSwitch { switch_id: sw.clone(), model: model.clone(), model_selection: selection.clone(), queued_at: now_ms(), client_id: client_id.clone(), origin: "user".into() });
                (sw, from, old.map(|p| p.switch_id), false)
            }
        };
        if let Some(cid) = &client_id {
            if reverted {
                let mut m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
                m.applied_switch_client_ids.push(cid.clone());
                let n = m.applied_switch_client_ids.len();
                if n > SEEN_IDS {
                    m.applied_switch_client_ids.drain(..n - SEEN_IDS);
                }
            }
        }
        if let Some(old) = &superseded {
            self.emit(&s, if reverted { "model.switchCancelled" } else { "model.switchSuperseded" }, json!({"switchId": old, "reason": if reverted { "reverted" } else { "newer switch" }, "by": switch_id}));
        }
        if reverted {
            self.persist_meta(&s);
            self.emit_state(&s);
            return Ok(self.model_state_of(&s));
        }
        // subagent policy: in-flight children keep their pinned model; `propagate` queues the same switch on each
        let children = self.running_children(id);
        let mut propagated = vec![];
        if propagate {
            for c in &children {
                if self.set_child_switch(c, &model, &selection).is_ok() {
                    propagated.push(c.clone());
                }
            }
        }
        self.persist_meta(&s);
        if running {
            self.emit(&s, "model.switchQueued", json!({"switchId": switch_id, "from": from, "to": target_json(&model, &selection), "clientSwitchId": client_id,
                "supersedes": superseded, "appliesAt": "nextResponseBoundary",
                "subagents": {"policy": if propagate { "propagate" } else { "pinned" }, "inFlight": children, "propagatedTo": propagated}}));
            self.emit_state(&s);
            // the turn may have ended between the check and the store: apply at once if so
            if !self.is_running(&s) {
                self.apply_pending_switch(&s, "idle");
            }
        } else {
            self.apply_pending_switch(&s, "idle");
        }
        Ok(self.model_state_of(&s))
    }

    fn set_child_switch(&self, child_id: &str, model: &Option<String>, sel: &Option<Value>) -> Result<(), RpcError> {
        let c = self.get(child_id)?;
        {
            let mut m = c.meta.lock().unwrap_or_else(|e| e.into_inner());
            if same(model, sel, &m.model, &m.model_selection) {
                return Ok(());
            }
            m.switch_seq += 1;
            m.pending_switch = Some(PendingSwitch { switch_id: new_id("sw"), model: model.clone(), model_selection: sel.clone(), queued_at: now_ms(), client_id: None, origin: "parent".into() });
        }
        self.persist_meta(&c);
        let sw = c.meta.lock().unwrap_or_else(|e| e.into_inner()).pending_switch.clone();
        self.emit(&c, "model.switchQueued", json!({"switchId": sw.map(|p| p.switch_id), "to": target_json(model, sel), "origin": "parent", "appliesAt": "nextResponseBoundary"}));
        self.emit_state(&c);
        if !self.is_running(&c) {
            self.apply_pending_switch(&c, "idle");
        }
        Ok(())
    }

    fn running_children(&self, parent: &str) -> Vec<String> {
        let list: Vec<(String, Arc<Session>)> = self.0.sessions.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        let mut out: Vec<String> = list
            .into_iter()
            .filter(|(_, c)| c.meta.lock().unwrap_or_else(|e| e.into_inner()).parent_session_id.as_deref() == Some(parent) && self.is_running(c))
            .map(|(k, _)| k)
            .collect();
        out.sort();
        out
    }

    /// Apply the pending switch, if any. Called at response boundaries (turn start, between steps, turn end),
    /// on idle, and on reconcile. Returns true when the active model changed.
    pub(crate) fn apply_pending_switch(&self, s: &Arc<Session>, boundary: &str) -> bool {
        let Some(p) = s.meta.lock().unwrap_or_else(|e| e.into_inner()).pending_switch.clone() else { return false };
        // the entitlement may have changed while it waited: re-check, and keep the old model if it no longer holds
        if let Err(reason) = self.gate(&p.model, &p.model_selection) {
            let from = {
                let mut m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
                m.pending_switch = None;
                target_json(&m.model, &m.model_selection)
            };
            self.persist_meta(s);
            self.emit(s, "model.switchFailed", json!({"switchId": p.switch_id, "stage": "apply", "boundary": boundary, "code": "unentitled", "reason": reason, "to": target_json(&p.model, &p.model_selection), "stillActive": from}));
            self.emit_state(s);
            return false;
        }
        let from = {
            let mut m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            if m.pending_switch.as_ref().map(|x| x.switch_id.as_str()) != Some(p.switch_id.as_str()) {
                return false; // superseded or cancelled concurrently
            }
            m.pending_switch = None;
            let from = target_json(&m.model, &m.model_selection);
            m.model = p.model.clone();
            m.model_selection = p.model_selection.clone();
            // The turn's request reads the session's `thought_level` before the selection's level, so a switch
            // that carries a level must move the session's level with it; otherwise the level picked on the pill
            // never reaches the wire and every turn keeps the level the session was created with.
            if let Some(l) = selection_level(&p.model_selection) {
                m.thought_level = Some(l);
            }
            m.updated_at = now_ms();
            if let Some(cid) = &p.client_id {
                m.applied_switch_client_ids.push(cid.clone());
                let n = m.applied_switch_client_ids.len();
                if n > SEEN_IDS {
                    m.applied_switch_client_ids.drain(..n - SEEN_IDS);
                }
            }
            from
        };
        self.persist_meta(s);
        self.emit(s, "model.switchApplied", json!({"switchId": p.switch_id, "from": from, "to": target_json(&p.model, &p.model_selection), "boundary": boundary, "queuedAt": p.queued_at, "origin": p.origin, "cacheReset": true}));
        let meta = s.meta.lock().unwrap_or_else(|e| e.into_inner()).clone();
        self.emit(s, "config.changed", json!({"model": meta.model, "thoughtLevel": meta.thought_level, "mode": meta.mode}));
        self.emit_state(s);
        true
    }

    pub fn cancel_model_switch(&self, id: &str, switch_id: Option<&str>) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        let old = {
            let mut m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            match (&m.pending_switch, switch_id) {
                (Some(p), Some(w)) if p.switch_id != w => None,
                _ => m.pending_switch.take(),
            }
        };
        if let Some(p) = old {
            self.persist_meta(&s);
            self.emit(&s, "model.switchCancelled", json!({"switchId": p.switch_id, "reason": "cancelled"}));
            self.emit_state(&s);
        }
        Ok(self.model_state_of(&s))
    }

    fn model_state_of(&self, s: &Arc<Session>) -> Value {
        let m = s.meta.lock().unwrap_or_else(|e| e.into_inner()).clone();
        json!({
            "active": target_json(&m.model, &m.model_selection),
            "pending": m.pending_switch.as_ref().map(|p| json!({"switchId": p.switch_id, "to": target_json(&p.model, &p.model_selection), "queuedAt": p.queued_at, "clientSwitchId": p.client_id, "origin": p.origin})),
            "switchSeq": m.switch_seq,
            "running": self.is_running(s),
        })
    }

    /// Reconcile after a reconnect or restart. A pending switch on an idle session is applied now (nothing is
    /// running to wait for). `clientSwitchSeq` lets the client learn whether it missed changes.
    pub fn model_state(&self, id: &str, client_seq: Option<u64>) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        let mut applied = false;
        if !self.is_running(&s) {
            applied = self.apply_pending_switch(&s, "reconnect");
        }
        let mut st = self.model_state_of(&s);
        st["appliedOnReconcile"] = json!(applied);
        if let Some(c) = client_seq {
            st["clientStale"] = json!(c != st["switchSeq"].as_u64().unwrap_or(0));
        }
        let children: Vec<Value> = {
            let list: Vec<(String, Arc<Session>)> = self.0.sessions.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|(k, v)| (k.clone(), v.clone())).collect();
            list.into_iter()
                .filter(|(_, c)| c.meta.lock().unwrap_or_else(|e| e.into_inner()).parent_session_id.as_deref() == Some(id))
                .map(|(k, c)| {
                    let mut v = self.model_state_of(&c);
                    v["sessionId"] = json!(k);
                    v
                })
                .collect()
        };
        st["subagents"] = json!(children);
        Ok(st)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_only_change_is_not_the_same_selection() {
        let high = Some(json!({"providerId": "p", "modelId": "m", "options": {"reasoningLevel": "high"}}));
        let low = Some(json!({"providerId": "p", "modelId": "m", "options": {"reasoningLevel": "low"}}));
        assert!(!same(&None, &high, &None, &low), "a level-only change must be applied, not reverted as already active");
        assert!(same(&None, &high, &None, &high));
        assert!(!same(&None, &high, &None, &None), "dropping the level is a change too");
    }
}
