//! Session mailbox: port of `adapters/src/mailbox/index.ts` (file-backed `drainUnread`) and the
//! formatting half of `core/src/hooks/session-mailbox.ts`.
//!
//! Layout: `<root>/<sess_id>/unread/*.json` and `.../read/*.json`. `drain_unread` takes the
//! first `limit` (default 20) unread entries in file-name order, validates each envelope, and moves
//! it to `read/`. The hook wiring (UserPromptSubmit / PostToolUse / Stop) stays in the engine;
//! [`mailbox_hook_plan`] gives it the decision: enqueue one pending input per message after a tool
//! use, otherwise inject one `additionalContext` block (and keep the turn going on Stop).

use serde_json::{json, Value};
use std::path::{Component, Path, PathBuf};

pub const MAILBOX_DRAIN_LIMIT: usize = 20;

#[derive(Debug, Clone, PartialEq)]
pub struct Envelope {
    pub message_id: String,
    pub from_session_id: String,
    pub to_session_id: String,
    pub content: String,
    pub created_at: String,
}

impl Envelope {
    pub fn to_json(&self) -> Value {
        json!({"version": 1, "messageId": self.message_id, "fromSessionId": self.from_session_id,
               "toSessionId": self.to_session_id, "content": self.content, "createdAt": self.created_at})
    }
    pub fn parse(text: &str) -> Result<Envelope, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
        if v.get("version") != Some(&json!(1)) {
            return Err("Invalid session mailbox envelope".into());
        }
        match (s("messageId"), s("fromSessionId"), s("toSessionId"), s("content"), s("createdAt")) {
            (Some(message_id), Some(from_session_id), Some(to_session_id), Some(content), Some(created_at)) => {
                Ok(Envelope { message_id, from_session_id, to_session_id, content, created_at })
            }
            _ => Err("Invalid session mailbox envelope".into()),
        }
    }
}

/// `SessionMailboxPort`.
pub trait SessionMailbox: Send + Sync {
    fn drain_unread(&self, session_id: &str, limit: Option<usize>) -> Result<Vec<Envelope>, String>;
}

/// `^sess?_[A-Za-z0-9._-]+$` (`ses_` is the engine's own id form for sessions it creates itself, e.g. subagent children)
pub fn valid_session_id(id: &str) -> bool {
    id.strip_prefix("sess_").or_else(|| id.strip_prefix("ses_")).map(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))).unwrap_or(false)
}

pub struct FsMailbox {
    root: PathBuf,
}

impl FsMailbox {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn session_dir(&self, session_id: &str, kind: &str) -> Result<PathBuf, String> {
        if !valid_session_id(session_id) {
            return Err(format!("Invalid session id: {session_id}"));
        }
        let dir = self.root.join(session_id).join(kind);
        // Defense in depth (the id pattern already forbids separators): never leave the root.
        if dir.strip_prefix(&self.root).map(|r| r.components().any(|c| matches!(c, Component::ParentDir))).unwrap_or(true) {
            return Err(format!("Session mailbox path escapes root: {session_id}"));
        }
        Ok(dir)
    }

    /// Writer side (the reference's writer lives with whatever delivers sibling-session messages):
    /// file name `<created_at>-<message_id>.json`, so name order is delivery order.
    pub fn deliver(&self, env: &Envelope) -> Result<PathBuf, String> {
        if !valid_session_id(&env.from_session_id) {
            return Err(format!("Invalid session id: {}", env.from_session_id));
        }
        let dir = self.session_dir(&env.to_session_id, "unread")?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let safe = |s: &str| s.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '_' }).collect::<String>();
        let name = format!("{}-{}.json", safe(&env.created_at), safe(&env.message_id));
        let tmp = dir.join(format!(".{name}.tmp"));
        let path = dir.join(&name);
        std::fs::write(&tmp, serde_json::to_vec(&env.to_json()).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
        Ok(path)
    }
}

impl SessionMailbox for FsMailbox {
    fn drain_unread(&self, session_id: &str, limit: Option<usize>) -> Result<Vec<Envelope>, String> {
        let unread = self.session_dir(session_id, "unread")?;
        let read = self.session_dir(session_id, "read")?;
        std::fs::create_dir_all(&unread).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&read).map_err(|e| e.to_string())?;
        let mut names: Vec<String> = std::fs::read_dir(&unread)
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok())
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| n.ends_with(".json"))
            .collect();
        names.sort();
        names.truncate(limit.unwrap_or(MAILBOX_DRAIN_LIMIT));
        let mut out = vec![];
        for n in names {
            let (from, to): (&Path, &Path) = (&unread.join(&n), &read.join(&n));
            let text = std::fs::read_to_string(from).map_err(|e| e.to_string())?;
            out.push(Envelope::parse(&text)?);
            std::fs::rename(from, to).map_err(|e| e.to_string())?;
        }
        Ok(out)
    }
}

fn escape_attr(v: &str) -> String {
    v.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;")
}

pub fn format_mailbox_messages(messages: &[Envelope]) -> String {
    messages
        .iter()
        .map(|m| {
            [
                format!(
                    "<session-message source=\"mailbox\" message_id=\"{}\" from_session=\"{}\" created_at=\"{}\">",
                    escape_attr(&m.message_id),
                    escape_attr(&m.from_session_id),
                    escape_attr(&m.created_at)
                ),
                "For reference only. Verify against raw source before acting.".to_string(),
                String::new(),
                m.content.clone(),
                "</session-message>".to_string(),
            ]
            .join("\n")
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HookEvent {
    UserPromptSubmit,
    PostToolUse,
    Stop,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MailboxHookPlan {
    /// Nothing unread.
    None,
    /// One queued input per message (PostToolUse with a pending-input queue available).
    EnqueueInputs(Vec<String>),
    /// Inject as `hookSpecificOutput.additionalContext`; `continue_turn` on Stop.
    AdditionalContext { text: String, continue_turn: bool },
}

pub fn mailbox_hook_plan(event: HookEvent, can_enqueue: bool, messages: &[Envelope]) -> MailboxHookPlan {
    if messages.is_empty() {
        return MailboxHookPlan::None;
    }
    if event == HookEvent::PostToolUse && can_enqueue {
        return MailboxHookPlan::EnqueueInputs(messages.iter().map(|m| format_mailbox_messages(std::slice::from_ref(m))).collect());
    }
    MailboxHookPlan::AdditionalContext { text: format_mailbox_messages(messages), continue_turn: event == HookEvent::Stop }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(id: &str, at: &str, content: &str) -> Envelope {
        Envelope { message_id: id.into(), from_session_id: "sess_a".into(), to_session_id: "sess_b".into(), content: content.into(), created_at: at.into() }
    }

    #[test]
    fn drain_moves_in_name_order_with_limit_and_arabic() {
        let d = tempfile::tempdir().unwrap();
        let mb = FsMailbox::new(d.path());
        mb.deliver(&env("m2", "2026-12-02T01:00:02Z", "ثانيًا")).unwrap();
        mb.deliver(&env("m1", "2026-12-02T01:00:01Z", "أولًا 😀")).unwrap();
        mb.deliver(&env("m3", "2026-12-02T01:00:03Z", "third")).unwrap();
        let first = mb.drain_unread("sess_b", Some(2)).unwrap();
        assert_eq!(first.iter().map(|e| e.message_id.as_str()).collect::<Vec<_>>(), ["m1", "m2"]);
        assert_eq!(first[0].content, "أولًا 😀");
        let rest = mb.drain_unread("sess_b", None).unwrap();
        assert_eq!(rest.len(), 1);
        assert!(mb.drain_unread("sess_b", None).unwrap().is_empty());
        assert_eq!(std::fs::read_dir(d.path().join("sess_b/read")).unwrap().count(), 3);
    }

    #[test]
    fn rejects_bad_ids_and_invalid_envelopes() {
        let d = tempfile::tempdir().unwrap();
        let mb = FsMailbox::new(d.path());
        for bad in ["../x", "sess_", "sess_a/b", "other", "sess_a b"] {
            assert!(mb.drain_unread(bad, None).is_err(), "{bad}");
        }
        let dir = d.path().join("sess_c/unread");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.json"), r#"{"version":2}"#).unwrap();
        assert_eq!(mb.drain_unread("sess_c", None).unwrap_err(), "Invalid session mailbox envelope");
        // an invalid envelope is not moved
        assert!(dir.join("a.json").exists());
        assert!(Envelope::parse("not json").is_err());
    }

    #[test]
    fn format_escapes_attributes_and_hook_plan() {
        let m = env("a\"<&", "t", "body");
        let t = format_mailbox_messages(&[m.clone()]);
        assert_eq!(
            t,
            "<session-message source=\"mailbox\" message_id=\"a&quot;&lt;&amp;\" from_session=\"sess_a\" created_at=\"t\">\nFor reference only. Verify against raw source before acting.\n\nbody\n</session-message>"
        );
        assert_eq!(mailbox_hook_plan(HookEvent::Stop, true, &[]), MailboxHookPlan::None);
        assert!(matches!(mailbox_hook_plan(HookEvent::PostToolUse, true, &[m.clone(), m.clone()]), MailboxHookPlan::EnqueueInputs(v) if v.len() == 2));
        assert!(matches!(mailbox_hook_plan(HookEvent::PostToolUse, false, &[m.clone()]), MailboxHookPlan::AdditionalContext { continue_turn: false, .. }));
        assert!(matches!(mailbox_hook_plan(HookEvent::Stop, true, &[m]), MailboxHookPlan::AdditionalContext { continue_turn: true, .. }));
    }
}
