//! Model-facing history, kept as one shared allocation across steps.
//!
//! `model_view` clones the whole history on every step: O(steps x history) for a long turn. History is
//! append-only between rewrites, so the view of the next step is the previous view plus the new rows.
//! `Arc::make_mut` extends in place when the previous request is gone (the normal case) and copies only
//! if a model client still holds it. Every site that rewrites resident rows (microcompact, edit/rewind,
//! shared-context removal, spill/unspill) calls `Session::view_dirty`, which forces a rebuild.
use super::*;

#[derive(Default)]
pub(crate) struct ViewCache {
    view: Option<Arc<Vec<Message>>>,
    /// resident rows already mapped into `view`
    mapped: usize,
    last_id: String,
    gen: u64,
}

impl Session {
    pub(crate) fn view_dirty(&self) {
        self.view_gen.fetch_add(1, Ordering::SeqCst);
    }
}

impl Engine {
    /// The model's copy of a stored message (tool-output trim, when enabled); pure, so the prefix stays stable.
    fn for_model(&self, m: &Message) -> Message {
        if self.0.cfg.normalize_user_input && m.role == Role::User && m.kind.is_none() {
            let mut c = m.clone();
            for p in c.parts.iter_mut() {
                if let Part::Text { text } = p {
                    *text = crate::text::normalize_user_input(text);
                }
            }
            return c;
        }
        match self.0.cfg.tool_output_trim_tokens {
            Some(c) => crate::trim::trim_message(m, c).unwrap_or_else(|| m.clone()),
            None => m.clone(),
        }
    }

    /// `model_view(resident)` as a shared vector, built incrementally.
    pub(crate) fn view_arc(&self, s: &Arc<Session>) -> Arc<Vec<Message>> {
        let mut c = s.view.lock().unwrap_or_else(|e| e.into_inner());
        let msgs = s.messages.lock().unwrap_or_else(|e| e.into_inner());
        let gen = s.view_gen.load(Ordering::SeqCst);
        let valid = c.view.is_some()
            && c.gen == gen
            && c.mapped > 0
            && c.mapped <= msgs.len()
            && msgs[c.mapped - 1].id == c.last_id
            && !msgs[c.mapped..].iter().any(|m| m.kind.as_deref() == Some("compactSummary"));
        if valid {
            if c.mapped < msgs.len() {
                let at = c.mapped;
                let v = Arc::make_mut(c.view.as_mut().expect("checked"));
                v.extend(msgs[at..].iter().map(|m| self.for_model(m)));
            }
        } else {
            c.view = Some(Arc::new(model_view(&msgs).iter().map(|m| self.for_model(m)).collect()));
        }
        c.mapped = msgs.len();
        c.last_id = msgs.last().map(|m| m.id.clone()).unwrap_or_default();
        c.gen = gen;
        Arc::clone(c.view.as_ref().expect("set above"))
    }
}
