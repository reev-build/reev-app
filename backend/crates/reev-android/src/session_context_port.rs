//! `SessionStorePort` over the engine's own session store.
//!
//! `ReadSessionContext` is declared in the contract, implemented in `reev-agent-tools`, and was
//! registered nowhere on device: the tool needs a session store and the host never handed it one.
//! The store it needs already exists - the `FileStore` under `<files>/agent/sessions` that the
//! engine writes and that `SessionSearch` indexes - so this is an adapter, not a second view of the
//! session tree. Every read goes through `FileStore::load`, the same call the engine makes, and
//! nothing here opens a path of its own.
//!
//! The port's contract is the reference's `MessageWithParts` (`{info: {id, role, time: {created}},
//! parts: [...]}`). A `Message` carries the same facts under different names (`id`, `role`, `ts`,
//! `parts`), so the adapter maps them; it does not add a field to the store to make them line up.

use reev_agent_core::{FileStore, Role, SessionStore as _};
use reev_agent_tools::ports::SessionStorePort;
use serde_json::{json, Value};

pub struct FileStoreSessions {
    store: FileStore,
}

impl FileStoreSessions {
    pub fn new(root: impl Into<std::path::PathBuf>) -> std::io::Result<Self> {
        Ok(Self { store: FileStore::new(root)? })
    }
}

fn role_name(role: &Role) -> &'static str {
    match role {
        Role::User => "user",
        Role::Assistant => "assistant",
        Role::Tool => "tool",
    }
}

impl SessionStorePort for FileStoreSessions {
    fn get_session(&self, session_id: &str) -> Result<Option<Value>, String> {
        let loaded = self.store.load(session_id).map_err(|e| e.to_string())?;
        Ok(loaded.map(|l| {
            json!({
                "id": l.meta.session_id,
                "title": l.meta.title,
                "directory": l.meta.cwd,
            })
        }))
    }

    fn messages(&self, session_id: &str) -> Result<Vec<Value>, String> {
        let loaded = self.store.load(session_id).map_err(|e| e.to_string())?;
        let Some(l) = loaded else { return Ok(vec![]) };
        Ok(l.messages
            .iter()
            .map(|m| {
                json!({
                    "info": {
                        "id": m.id,
                        "role": role_name(&m.role),
                        "time": {"created": m.ts},
                    },
                    "parts": serde_json::to_value(&m.parts).unwrap_or(Value::Null),
                })
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reev_agent_core::types::{Message, Part, SessionMeta};
    use reev_agent_tools::session_context::ReadSessionContext;
    use reev_agent_tools::Tool;
    use std::sync::Arc;

    fn store_with_one_session(root: &std::path::Path) -> FileStore {
        let store = FileStore::new(root).unwrap();
        let meta: SessionMeta = serde_json::from_value(serde_json::json!({
            "sessionId": "sess_ctx", "title": "Login fix", "cwd": "/work", "model": null,
            "thoughtLevel": null, "mode": "build", "createdAt": 1, "updatedAt": 1,
            "messageCount": 2, "turnCount": 1, "usage": {"inputTokens": 0, "outputTokens": 0}
        }))
        .unwrap();
        store.save_meta(&meta).unwrap();
        let mut user = Message::user("the login page crashes with a null pointer", None);
        user.id = "m1".into();
        user.ts = 1_700_000_000_000;
        store.append_message("sess_ctx", &user).unwrap();
        let mut assistant = Message::user("assistant reply", None);
        assistant.id = "m2".into();
        assistant.role = Role::Assistant;
        assistant.parts = vec![Part::Text { text: "verify_token() calls unwrap()".into() }];
        store.append_message("sess_ctx", &assistant).unwrap();
        store
    }

    /// The port's shape is the reference's, not ours: `info` with a `time.created`, and `parts` with
    /// the type tag the tool reads. A flat `Message` handed straight through would read as an empty
    /// transcript - every field present, every field in the wrong place.
    #[test]
    fn the_port_speaks_the_reference_shape() {
        let d = tempfile::tempdir().unwrap();
        drop(store_with_one_session(d.path()));
        let port = FileStoreSessions::new(d.path()).unwrap();
        let s = port.get_session("sess_ctx").unwrap().expect("the session is there");
        assert_eq!(s["id"], json!("sess_ctx"));
        assert_eq!(s["title"], json!("Login fix"));
        let msgs = port.messages("sess_ctx").unwrap();
        assert_eq!(msgs.len(), 2, "{msgs:#?}");
        assert_eq!(msgs[0]["info"]["role"], json!("user"));
        assert_eq!(msgs[0]["info"]["time"]["created"], json!(1_700_000_000_000i64));
        assert_eq!(msgs[0]["parts"][0]["type"], json!("text"));
        assert_eq!(msgs[1]["info"]["role"], json!("assistant"));
        assert!(port.get_session("no_such_session").unwrap().is_none(), "a missing session is None, not an error");
        assert!(port.messages("no_such_session").unwrap().is_empty());
    }

    /// End to end, through the tool the model actually calls: the store the engine writes is the
    /// transcript ReadSessionContext reads, and it finds the text in it.
    #[test]
    fn the_tool_reads_the_transcript_the_engine_wrote() {
        let d = tempfile::tempdir().unwrap();
        drop(store_with_one_session(d.path()));
        let tool = ReadSessionContext {
            store: Arc::new(FileStoreSessions::new(d.path()).unwrap()),
            lite: None,
            topic_resource: None,
            artifacts: None,
        };
        let ctx = reev_agent_tools::ctx_for_tests(d.path());
        let out = tool.call(&ctx, json!({"sessionId": "sess_ctx", "query": "null pointer"})).unwrap();
        assert!(!out.is_error, "{}", out.text);
        assert!(out.text.contains("null pointer"), "the transcript text has to come back: {}", out.text);
        // The other half of the same transcript, asked for by its own words: the port hands the tool
        // both messages, not just the one the first query matched.
        let out = tool.call(&ctx, json!({"sessionId": "sess_ctx", "query": "verify_token unwrap"})).unwrap();
        assert!(!out.is_error, "{}", out.text);
        assert!(out.text.contains("verify_token"), "the assistant half has to come back too: {}", out.text);
    }
}
