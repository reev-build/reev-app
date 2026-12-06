//! Backgrounded-app notifications: the hub's `HubConfig.notifier` (approval needed, run finished) forwarded to the
//! Kotlin side through a JNI sink. The hub calls the notifier under its lock, so `emit` only enqueues; a worker thread
//! owns the (possibly slow) JNI call. Only ids, kinds and phases leave Rust: no session title, tool name, input,
//! command text or option label, so a lock-screen notification can never carry them. The one addition is
//! `options: [{optionId, kind}]` - an opaque id and `allowOnce | allowAlways | deny` - because a notification's
//! Allow and Deny buttons have to answer with the request's own optionId and nothing else will be accepted.
//! `approvalResolved` is the other direction: that request is gone, so the notification that carries its
//! buttons is cancelled by the same id it was posted under.
use serde_json::{json, Value};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, OnceLock};

pub type Sink = Arc<dyn Fn(&str) + Send + Sync>;

#[derive(Default)]
pub struct NotifyBridge {
    tx: Mutex<Option<Sender<String>>>,
}

impl NotifyBridge {
    /// Install (Some) or remove (None) the sink. Replacing stops the previous worker.
    pub fn set_sink(&self, sink: Option<Sink>) {
        let mut g = self.tx.lock().unwrap_or_else(|e| e.into_inner());
        *g = None; // dropping the old sender ends the old worker
        if let Some(sink) = sink {
            let (tx, rx) = channel::<String>();
            std::thread::spawn(move || {
                while let Ok(line) = rx.recv() {
                    sink(&line);
                }
            });
            *g = Some(tx);
        }
    }

    /// Non-blocking; dropped when no sink is installed.
    pub fn emit(&self, n: &Value) {
        let kind = n["kind"].as_str().unwrap_or("");
        if !matches!(kind, "approvalNeeded" | "approvalResolved" | "runCompleted") {
            return;
        }
        // Projected, not copied: this is the last gate before a lock screen, so a label a producer adds later
        // must not ride along. An option is its id and its kind, and nothing else.
        let options: Vec<Value> = n["options"]
            .as_array()
            .map(|a| a.iter().filter_map(|o| Some(json!({"optionId": o["optionId"].as_str()?, "kind": o["kind"].as_str()?}))).collect())
            .unwrap_or_default();
        let slim = json!({"kind": kind, "sessionId": n["sessionId"], "interactionId": n["interactionId"], "phase": n["phase"],
            "options": options});
        if let Some(tx) = self.tx.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            let _ = tx.send(slim.to_string());
        }
    }
}

pub fn global() -> &'static NotifyBridge {
    static G: OnceLock<NotifyBridge> = OnceLock::new();
    G.get_or_init(NotifyBridge::default)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn forwards_only_ids_and_kind_and_never_blocks_without_sink() {
        let b = NotifyBridge::default();
        b.emit(&json!({"kind": "runCompleted", "sessionId": "s"})); // no sink: dropped, no panic
        let (tx, rx) = channel::<String>();
        let tx = Mutex::new(tx);
        b.set_sink(Some(Arc::new(move |l: &str| { let _ = tx.lock().unwrap().send(l.to_string()); })));
        b.emit(&json!({"kind": "approvalNeeded", "sessionId": "s1", "interactionId": "i1", "toolName": "Bash", "title": "secret title", "detail": "rm -rf",
            "options": [{"optionId": "allow_once", "kind": "allowOnce", "label": "Allow once"}, {"optionId": "deny", "kind": "deny", "label": "Deny"}]}));
        let got: Value = serde_json::from_str(&rx.recv_timeout(Duration::from_secs(2)).unwrap()).unwrap();
        assert_eq!(got["kind"], "approvalNeeded");
        assert_eq!(got["sessionId"], "s1");
        assert_eq!(got["interactionId"], "i1");
        // The buttons' ids and kinds go out; their labels do not, and neither does anything else the row carried.
        assert_eq!(got["options"], json!([{"optionId": "allow_once", "kind": "allowOnce"}, {"optionId": "deny", "kind": "deny"}]), "{got}");
        let raw = got.to_string();
        assert!(
            !raw.contains("Bash") && !raw.contains("secret title") && !raw.contains("rm -rf") && !raw.contains("Allow once"),
            "only ids, kinds and phases leave Rust: {raw}"
        );
        // A request that left the pending set: same id out, no options, so the shade drops the notification
        // that was posted for it. It has to pass this gate or the Kotlin side never hears about it.
        b.emit(&json!({"kind": "approvalResolved", "sessionId": "s1", "interactionId": "i1", "toolName": "Bash"}));
        let gone: Value = serde_json::from_str(&rx.recv_timeout(Duration::from_secs(2)).unwrap()).unwrap();
        assert_eq!(gone["kind"], "approvalResolved");
        assert_eq!(gone["interactionId"], "i1", "the id that was posted, so the same notification is cancelled");
        assert!(!gone.to_string().contains("Bash"), "a resolution carries no more than the ids: {gone}");
        b.emit(&json!({"kind": "somethingElse"}));
        assert!(rx.recv_timeout(Duration::from_millis(200)).is_err(), "unknown kinds are not forwarded");
        b.set_sink(None);
        b.emit(&json!({"kind": "runCompleted", "sessionId": "s"}));
        assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
    }
}
