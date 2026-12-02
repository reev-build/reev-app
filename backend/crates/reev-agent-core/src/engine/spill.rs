//! Resident message window. `s.messages` holds the recent tail; older rows live only in the store and are
//! counted in `s.spilled`. Rows the model still needs (from the last compaction summary's `keep_from` on) are
//! never spilled, so a session without compaction keeps its whole history resident.
use super::*;

/// Resident rows above which the oldest spillable rows leave memory.
pub(crate) const RESIDENT_ROWS: usize = 600;
/// Hysteresis: spill only once this many rows can go, so the work is batched.
const SPILL_BATCH: usize = 200;

impl Engine {
    /// Drop spillable rows from the front of the resident list. Called after each append and after a load.
    pub(crate) fn spill_check(&self, s: &Arc<Session>) {
        if s.no_spill.load(Ordering::SeqCst) {
            return;
        }
        let mut msgs = s.messages.lock().unwrap_or_else(|e| e.into_inner());
        if msgs.len() < RESIDENT_ROWS + SPILL_BATCH {
            return;
        }
        // first row the model view needs: the retained head of the newest summary, else everything
        let need = match msgs.iter().rposition(|m| m.kind.as_deref() == Some("compactSummary")) {
            None => 0,
            Some(b) => msgs[b].keep_from.as_ref().and_then(|id| msgs.iter().position(|m| m.id == *id)).filter(|k| *k < b).unwrap_or(b),
        };
        let n = (msgs.len() - RESIDENT_ROWS).min(need);
        if n < SPILL_BATCH {
            return;
        }
        {
            let mut h = s.head_id.lock().unwrap_or_else(|e| e.into_inner());
            if h.is_none() {
                *h = msgs.first().map(|m| m.id.clone());
            }
        }
        msgs.drain(..n);
        s.view_dirty();
        msgs.shrink_to(RESIDENT_ROWS + SPILL_BATCH * 2);
        s.spilled.fetch_add(n, Ordering::SeqCst);
    }

    /// Rows currently resident (the rest is spilled to the store).
    pub fn resident_rows(&self, id: &str) -> usize {
        self.get(id).map(|s| s.messages.lock().unwrap_or_else(|e| e.into_inner()).len()).unwrap_or(0)
    }

    /// Per-structure sizes of a session (leak hunting; counts and approximate heap bytes).
    #[doc(hidden)]
    pub fn debug_sizes(&self, id: &str) -> serde_json::Value {
        let Ok(s) = self.get(id) else { return serde_json::Value::Null };
        let msgs = s.messages.lock().unwrap_or_else(|e| e.into_inner());
        let evs = s.events.lock().unwrap_or_else(|e| e.into_inner());
        let mb: usize = msgs.iter().map(|m| serde_json::to_string(m).map(|x| x.len()).unwrap_or(0)).sum();
        let eb: usize = evs.iter().map(|e| e.data.to_string().len() + e.kind.len()).sum();
        let w = s.wire.lock().unwrap_or_else(|e| e.into_inner());
        serde_json::json!({"msgs": msgs.len(), "msgs_cap": msgs.capacity(), "msg_bytes": mb, "events": evs.len(), "events_cap": evs.capacity(), "event_bytes": eb,
            "wire": w.debug_sizes(), "bg": s.bg.lock().unwrap_or_else(|e| e.into_inner()).len(), "debug_net": s.debug_net.lock().unwrap_or_else(|e| e.into_inner()).len(),
            "allow": s.allow.lock().unwrap_or_else(|e| e.into_inner()).len(), "pending_tool_names": s.pending_tool_names.lock().unwrap_or_else(|e| e.into_inner()).len()})
    }

    pub(crate) fn spilled(&self, s: &Arc<Session>) -> usize {
        s.spilled.load(Ordering::SeqCst)
    }

    /// The whole history (spilled prefix read from the store + resident tail). Read-only: the resident window
    /// is left as it is.
    pub fn all_messages(&self, s: &Arc<Session>) -> Vec<Message> {
        let (tail, spilled, sid) = {
            let m = s.messages.lock().unwrap_or_else(|e| e.into_inner());
            (m.clone(), s.spilled.load(Ordering::SeqCst), s.meta.lock().unwrap_or_else(|e| e.into_inner()).session_id.clone())
        };
        if spilled == 0 {
            return tail;
        }
        let mut all = self.0.cfg.store.load(&sid).ok().flatten().map(|l| l.messages).unwrap_or_default();
        all.truncate(spilled);
        all.extend(tail);
        all
    }

    pub(crate) fn total_messages(&self, s: &Arc<Session>) -> usize {
        let m = s.messages.lock().unwrap_or_else(|e| e.into_inner());
        m.len() + s.spilled.load(Ordering::SeqCst)
    }

    /// Bring the spilled prefix back into memory (history rewrites: edit, rewind, shared-context removal).
    pub(crate) fn unspill(&self, s: &Arc<Session>) {
        if s.spilled.load(Ordering::SeqCst) == 0 {
            return;
        }
        let all = self.all_messages(s);
        let mut m = s.messages.lock().unwrap_or_else(|e| e.into_inner());
        *m = all;
        s.view_dirty();
        s.spilled.store(0, Ordering::SeqCst);
    }

    /// True when some message (resident or spilled) matches.
    pub(crate) fn any_message(&self, s: &Arc<Session>, f: impl Fn(&Message) -> bool) -> bool {
        if s.messages.lock().unwrap_or_else(|e| e.into_inner()).iter().any(&f) {
            return true;
        }
        s.spilled.load(Ordering::SeqCst) > 0 && self.all_messages(s).iter().any(&f)
    }

    /// Persist a rewritten resident list: the spilled prefix stays untouched in the store.
    pub(crate) fn persist_resident(&self, s: &Arc<Session>, resident: &[Message]) -> std::io::Result<()> {
        let sid = s.meta.lock().unwrap_or_else(|e| e.into_inner()).session_id.clone();
        self.0.cfg.store.replace_messages_from(&sid, s.spilled.load(Ordering::SeqCst), resident)
    }
}
