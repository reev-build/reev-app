//! Engine side of the circuit breaker ladder (`crate::breaker`, opt-in via `EngineConfig.breaker`).
//! Feeds the pure policy from the turn loop and acts on its level once per model step:
//! steer = one appended `hookContext` message (sent at most once per 10 minutes per trip kind), constrain = mutating
//! tools are refused until sign-off, stop (only with `allow_stop`) = the turn ends with outcome `breaker`.
use super::*;
use crate::breaker::{call_key, Breaker, Ev, Level};

impl Engine {
    pub(crate) fn brk(&self, s: &Arc<Session>, ev: Ev) {
        let Some(cfg) = self.0.cfg.breaker.clone() else { return };
        let now = now_ms();
        let mut g = s.breaker.lock().unwrap_or_else(|e| e.into_inner());
        g.get_or_insert_with(|| Breaker::new(cfg, now)).observe(ev, now);
    }

    pub(crate) fn brk_call(&self, s: &Arc<Session>, call: &ToolCall, ok_mutation: bool) {
        if self.0.cfg.breaker.is_none() {
            return;
        }
        self.brk(s, Ev::ToolCall { key: call_key(&call.name, &call.input) });
        if ok_mutation {
            self.brk(s, Ev::FileChange);
        }
    }

    pub(crate) fn brk_usage(&self, s: &Arc<Session>, turn_usage: &Usage) {
        if self.0.cfg.breaker.is_none() {
            return;
        }
        let (mut u, sel, model) = {
            let m = s.meta.lock().unwrap_or_else(|e| e.into_inner());
            (m.usage.clone(), m.model_selection.clone(), m.model.clone())
        };
        u.add(turn_usage);
        let cost = self.0.cfg.automation_cost.as_ref().and_then(|f| f(sel.as_ref(), model.as_deref(), &u)).unwrap_or(0.0);
        // cache reads are not billable work: excluded from the cap figure
        self.brk(s, Ev::Usage { out_tokens: u.output_tokens, billable: u.input_tokens + u.output_tokens + u.cache_creation, cost });
    }

    /// One beat at a step boundary. Returns `Some(reason)` when the turn must end (hard stop, only if allowed).
    pub(crate) fn brk_beat(&self, s: &Arc<Session>, turn_id: &str) -> Option<String> {
        let Some(cfg) = self.0.cfg.breaker.clone() else { return None };
        let now = now_ms();
        if cfg.floor_token_cap.is_some() || cfg.floor_cost_cap.is_some() {
            // floor-wide: sum every session's spend (Arcs copied first; no lock held across another)
            let all: Vec<Arc<Session>> = self.0.sessions.lock().unwrap_or_else(|e| e.into_inner()).values().cloned().collect();
            let (mut tok, mut cost) = (0u64, 0f64);
            for o in &all {
                if let Some(b) = o.breaker.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                    let (t, c) = b.spent();
                    tok += t;
                    cost += c;
                }
            }
            if crate::breaker::floor_exceeded(tok, cost, cfg.floor_token_cap, cfg.floor_cost_cap).is_some() {
                if let Some(b) = s.breaker.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                    b.force_trip(crate::breaker::Trip::FloorCap);
                }
            }
        }
        let d = {
            let mut g = s.breaker.lock().unwrap_or_else(|e| e.into_inner());
            g.get_or_insert_with(|| Breaker::new(cfg.clone(), now)).beat(now)
        }; // lock released before emit / append
        s.constrained.store(d.level >= Level::Constrain, Ordering::SeqCst);
        if d.changed || !d.trips.is_empty() {
            self.emit(s, "breaker.level", json!({"turnId": turn_id, "level": format!("{:?}", d.level).to_lowercase(), "trips": d.trips.iter().map(|t| t.name()).collect::<Vec<_>>()}));
        }
        if let Some(msg) = d.steer {
            let mut m = Message::user(&msg, Some(turn_id.to_string()));
            m.kind = Some("hookContext".into());
            self.append_message(s, m);
        }
        if d.level == Level::Stop {
            return Some("circuit breaker stop: repeated trips; ask the user before continuing".into());
        }
        None
    }

    /// `breaker/signoff`: the user or orchestrator clears the ladder.
    pub fn breaker_signoff(&self, id: &str) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        if let Some(b) = s.breaker.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            b.reset(now_ms());
        }
        s.constrained.store(false, Ordering::SeqCst);
        self.emit(&s, "breaker.level", json!({"level": "healthy", "trips": [], "signoff": true}));
        Ok(json!({"level": "healthy"}))
    }

    pub fn breaker_state(&self, id: &str) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        let lvl = s.breaker.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|b| b.level()).unwrap_or(Level::Healthy);
        Ok(json!({"enabled": self.0.cfg.breaker.is_some(), "level": format!("{:?}", lvl).to_lowercase(), "constrained": s.constrained.load(Ordering::SeqCst)}))
    }
}
