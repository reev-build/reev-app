//! Live stream coalescer (port of `continuousStreamCoalescer.ts`).
//!
//! Thousands of 1-5 character `model.streaming` deltas are merged per frame before they reach the host,
//! so the UI renders once per frame and structured events (tools, permissions, turn end) are not queued
//! behind a pile of tiny packets. Rules, as in the original:
//! - consecutive deltas with the same key (type, kind, session, turn, assistant message); only text_delta / reasoning_delta merge, tool_input_* chunks never do are concatenated;
//! - usage / api-retry style `session.updated` states keep only the latest per key, at their first position;
//! - any other event flushes what is pending first, so relative order is preserved;
//! - a frame flushes after `flush_delay` (16 ms), or at `max_chars` (4096) / `max_events` (128);
//! - `flush_delay` 0 disables batching (every event is emitted at once).
//! The replayable `session/events` log is never coalesced; only the live push is.
use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const FLUSH_DELAY_MS: u64 = 16;
pub const MAX_CHARS: usize = 4096;
pub const MAX_EVENTS: usize = 128;

#[derive(Debug, Clone)]
pub struct CoalesceCfg {
    pub flush_delay: Duration,
    pub max_chars: usize,
    pub max_events: usize,
}
impl Default for CoalesceCfg {
    fn default() -> Self {
        Self { flush_delay: Duration::from_millis(FLUSH_DELAY_MS), max_chars: MAX_CHARS, max_events: MAX_EVENTS }
    }
}

enum Item {
    Chunk { ev: Value, key: String, chars: usize, count: usize },
    State { ev: Value, key: String },
}

#[derive(Default)]
struct State {
    pending: Vec<Item>,
    /// bumped on every flush so a stale timer thread does nothing
    gen: u64,
    timer_armed: bool,
    disposed: bool,
}

pub struct StreamCoalescer {
    cfg: CoalesceCfg,
    emit: Arc<dyn Fn(Value) + Send + Sync>,
    st: Arc<Mutex<State>>,
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

fn chunk_key(ev: &Value) -> Option<String> {
    if ev["type"] != "model.streaming" || ev["payload"]["done"] == true || !ev["payload"]["delta"].is_string() || !matches!(s(&ev["payload"]["kind"]), "text_delta" | "reasoning_delta") {
        return None;
    }
    Some(format!("{}\0{}\0{}\0{}\0{}", s(&ev["type"]), s(&ev["payload"]["kind"]), s(&ev["sessionId"]), s(&ev["turnId"]), s(&ev["payload"]["assistantMessageId"])))
}

/// Pure status updates that arrive at text rate: usage and api-retry. Title / target patches are NOT merged
/// (the original keeps them immediate so the task list stays consistent).
fn state_key(ev: &Value) -> Option<String> {
    if ev["type"] != "session.updated" {
        return None;
    }
    let kind = s(&ev["payload"]["kind"]);
    if !matches!(kind, "usage_update" | "api_retry") {
        return None;
    }
    Some(format!("{}\0{}\0{}", kind, s(&ev["sessionId"]), s(&ev["turnId"])))
}

impl StreamCoalescer {
    pub fn new(cfg: CoalesceCfg, emit: Arc<dyn Fn(Value) + Send + Sync>) -> Arc<Self> {
        Arc::new(Self { cfg, emit, st: Arc::new(Mutex::new(State::default())) })
    }

    fn take(&self, g: &mut State) -> Vec<Value> {
        g.gen += 1;
        g.timer_armed = false;
        std::mem::take(&mut g.pending).into_iter().map(|i| match i {
            Item::Chunk { ev, .. } | Item::State { ev, .. } => ev,
        }).collect()
    }

    fn arm(self: &Arc<Self>, g: &mut State) {
        if g.timer_armed || g.disposed || self.cfg.flush_delay.is_zero() {
            return;
        }
        g.timer_armed = true;
        let (me, gen, d) = (self.clone(), g.gen, self.cfg.flush_delay);
        std::thread::spawn(move || {
            std::thread::sleep(d);
            let evs = {
                let mut g = me.st.lock().unwrap_or_else(|e| e.into_inner());
                if g.gen != gen || g.disposed {
                    return;
                }
                me.take(&mut g)
            };
            for e in evs {
                (me.emit)(e);
            }
        });
    }

    /// Hand one event in. Emission happens outside the internal lock.
    pub fn accept(self: &Arc<Self>, ev: Value) {
        let mut out: Vec<Value> = vec![];
        {
            let mut g = self.st.lock().unwrap_or_else(|e| e.into_inner());
            if g.disposed {
                return;
            }
            if let Some(key) = state_key(&ev) {
                if let Some(Item::State { ev: old, .. }) = g.pending.iter_mut().find(|i| matches!(i, Item::State { key: k, .. } if *k == key)) {
                    *old = ev;
                } else {
                    g.pending.push(Item::State { ev, key });
                    if g.pending.len() >= self.cfg.max_events || self.cfg.flush_delay.is_zero() {
                        out = self.take(&mut g);
                    } else {
                        self.arm(&mut g);
                    }
                }
            } else if let Some(key) = chunk_key(&ev) {
                let n = s(&ev["payload"]["delta"]).chars().count();
                match g.pending.last_mut() {
                    Some(Item::Chunk { ev: last, key: lk, chars, count }) if *lk == key => {
                        let merged = format!("{}{}", s(&last["payload"]["delta"]), s(&ev["payload"]["delta"]));
                        last["payload"]["delta"] = Value::String(merged);
                        *chars += n;
                        *count += 1;
                        if *chars >= self.cfg.max_chars || *count >= self.cfg.max_events {
                            out = self.take(&mut g);
                        }
                    }
                    _ => {
                        g.pending.push(Item::Chunk { ev, key, chars: n, count: 1 });
                        if n >= self.cfg.max_chars || g.pending.len() >= self.cfg.max_events || self.cfg.flush_delay.is_zero() {
                            out = self.take(&mut g);
                        } else {
                            self.arm(&mut g);
                        }
                    }
                }
            } else {
                // structured event: what is pending goes first, then the event itself
                out = self.take(&mut g);
                out.push(ev);
            }
        }
        for e in out {
            (self.emit)(e);
        }
    }

    pub fn flush(&self) {
        let evs = {
            let mut g = self.st.lock().unwrap_or_else(|e| e.into_inner());
            self.take(&mut g)
        };
        for e in evs {
            (self.emit)(e);
        }
    }

    /// Drop pending events and stop accepting new ones.
    pub fn dispose(&self) {
        let mut g = self.st.lock().unwrap_or_else(|e| e.into_inner());
        g.disposed = true;
        g.pending.clear();
        g.gen += 1;
    }
}
