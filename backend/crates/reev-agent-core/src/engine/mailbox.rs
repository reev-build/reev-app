//! Session mailbox wiring (the engine half of `core/src/hooks/session-mailbox.ts`; file format and plan live in
//! `reev-agent-tools::mailbox`). Messages other sessions left for this one are taken at three points:
//! * user prompt submit: one context block after the user message;
//! * after a tool batch: one queued input per message when steering is on (they arrive as the next user inputs),
//!   otherwise one context block;
//! * when the model would stop: one context block and the turn goes on.
//! The host supplies `EngineConfig.mailbox`: `(session id, limit) -> one formatted block per message`, already
//! marked as untrusted reference text (`<session-message ...>` envelope), and it must move what it returns to "read".
use super::*;

pub type MailboxDrain = Arc<dyn Fn(&str, usize) -> Vec<String> + Send + Sync>;
pub const MAILBOX_LIMIT: usize = 20;

impl Engine {
    pub(crate) fn drain_mailbox(&self, s: &Arc<Session>) -> Vec<String> {
        let Some(f) = self.0.cfg.mailbox.clone() else { return vec![] };
        let sid = s.meta.lock().unwrap_or_else(|e| e.into_inner()).session_id.clone();
        f(&sid, MAILBOX_LIMIT) // never under a lock
    }

    fn mailbox_context(&self, s: &Arc<Session>, turn_id: &str, blocks: &[String]) {
        let mut m = Message::user(&blocks.join("\n\n"), Some(turn_id.to_string()));
        m.kind = Some("hookContext".into());
        self.append_message(s, m);
        self.emit(s, "mailbox.delivered", json!({"turnId": turn_id, "count": blocks.len()}));
    }

    /// After the user message: unread mail becomes context for this request.
    pub(crate) fn mailbox_on_prompt(&self, s: &Arc<Session>, turn_id: &str) {
        let b = self.drain_mailbox(s);
        if !b.is_empty() {
            self.mailbox_context(s, turn_id, &b);
        }
    }

    /// After a tool batch has been recorded.
    pub(crate) fn mailbox_after_tools(&self, s: &Arc<Session>, turn_id: &str) {
        let b = self.drain_mailbox(s);
        if b.is_empty() {
            return;
        }
        if guide_now(s) {
            let mut q = s.queue.lock().unwrap_or_else(|e| e.into_inner());
            for text in &b {
                let admission_seq = q.admit();
                q.items.push_back(QItem { id: new_id("q"), text: text.clone(), forced: false, intent: None, exec: None, delivery: None, requested: None, admission_seq, command: None, continue_turn: false });
            }
            drop(q);
            self.emit(s, "mailbox.delivered", json!({"turnId": turn_id, "count": b.len(), "as": "input"}));
        } else {
            self.mailbox_context(s, turn_id, &b);
        }
    }

    /// The model produced no tool calls: true when mail arrived and the turn should continue.
    pub(crate) fn mailbox_on_stop(&self, s: &Arc<Session>, turn_id: &str) -> bool {
        let b = self.drain_mailbox(s);
        if b.is_empty() {
            return false;
        }
        self.mailbox_context(s, turn_id, &b);
        true
    }
}
