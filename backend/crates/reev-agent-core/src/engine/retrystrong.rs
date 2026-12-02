//! `session/retryStronger {sessionId, target?}`: re-run the last (or targeted) user turn ONE TURN at the next model tier.
//! The tier order is not the engine's: the host injects `EngineConfig.tier_ladder` (selection -> next selection, None = top;
//! the models lane's router supplies it). The re-run is `editUserQuery` with an execution-scoped selection, so the session's
//! own model is unchanged afterwards. Repeating it on the turn it just produced climbs one more tier.
use super::*;

/// current model selection -> the next stronger selection; `None` = already the top tier.
pub type TierLadder = Arc<dyn Fn(&Value) -> Option<Value> + Send + Sync>;

impl Engine {
    /// (ladder, session, current selection) the next retryStronger would start from.
    fn tier_current(&self, id: &str, target: Option<&str>) -> Result<(TierLadder, Arc<Session>, Value), RpcError> {
        let ladder = self.0.cfg.tier_ladder.clone().ok_or_else(|| RpcError::invalid("tier ladder not configured"))?;
        let s = self.get(id)?;
        let (turn_of_target, session_sel) = {
            let msgs = s.messages.lock().unwrap_or_else(|e| e.into_inner());
            let i = Self::user_index(&msgs, target)?;
            let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            let sel = m.model_selection.clone().or_else(|| m.model.as_ref().map(|x| json!({"modelId": x}))).unwrap_or(Value::Null);
            (msgs[i].turn_id.clone(), sel)
        };
        // a turn this call produced earlier continues from the tier it ran at
        let current = match (&turn_of_target, &*s.tier_state.lock().unwrap_or_else(|e| e.into_inner())) {
            (Some(t), Some((st, sel))) if st == t => sel.clone(),
            _ => session_sel,
        };
        Ok((ladder, s, current))
    }

    /// `session/nextTier`: read-only preview of what retryStronger would run next.
    pub fn next_tier(&self, id: &str, target: Option<&str>) -> Result<Value, RpcError> {
        let (ladder, _s, current) = self.tier_current(id, target)?;
        Ok(match ladder(&current) {
            Some(n) => json!({"alreadyTopTier": false, "tier": n, "current": current}),
            None => json!({"alreadyTopTier": true, "tier": Value::Null, "current": current}),
        })
    }

    pub fn retry_stronger(&self, id: &str, target: Option<&str>) -> Result<Value, RpcError> {
        let (ladder, s, current) = self.tier_current(id, target)?;
        let next = ladder(&current).ok_or_else(|| {
            let mut e = RpcError::new(RpcError::INVALID_PARAMS, "alreadyTopTier");
            e.data = Some(json!({"code": "alreadyTopTier", "tier": current}));
            e
        })?;
        let args = EditArgs { selection: Some(next.clone()), execution: Some(json!({"selectionScope": "execution"})), ..Default::default() };
        let r = self.edit_user_query_ex(id, target, args)?;
        if let Some(t) = r["turnId"].as_str() {
            *s.tier_state.lock().unwrap_or_else(|e| e.into_inner()) = Some((t.to_string(), next.clone()));
        }
        let mut out = json!({"tier": next, "disposition": r["disposition"]});
        for k in ["turnId", "delivery", "queueItemId", "reasonCode"] {
            if !r[k].is_null() {
                out[k] = r[k].clone();
            }
        }
        Ok(out)
    }
}
