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

/// Hard cap on relay depth; the delivery side owns the number (a sender-supplied value is never trusted).
pub const HOP_CAP: u8 = 12;
/// A drained hop count only applies to what the same session sends within this window.
const HOP_MEMORY_MS: u128 = 600_000;
/// Sender of harness bounces. Never bounced itself.
pub const SYSTEM_SENDER: &str = "sess_system";

/// Speech act. request/query/propose obligate a reply; inform/note/done/refuse are terminal (no reply is routed back).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Request,
    Query,
    Propose,
    Inform,
    Note,
    Done,
    Refuse,
}
impl Act {
    pub fn as_str(&self) -> &'static str {
        match self {
            Act::Request => "request",
            Act::Query => "query",
            Act::Propose => "propose",
            Act::Inform => "inform",
            Act::Note => "note",
            Act::Done => "done",
            Act::Refuse => "refuse",
        }
    }
    pub fn parse(s: &str) -> Option<Act> {
        Some(match s {
            "request" => Act::Request,
            "query" => Act::Query,
            "propose" => Act::Propose,
            "inform" => Act::Inform,
            "note" => Act::Note,
            "done" => Act::Done,
            "refuse" => Act::Refuse,
            _ => return None,
        })
    }
    pub fn obligates_reply(&self) -> bool {
        matches!(self, Act::Request | Act::Query | Act::Propose)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Envelope {
    pub message_id: String,
    pub from_session_id: String,
    pub to_session_id: String,
    pub content: String,
    pub created_at: String,
    /// Relay depth, set by the delivery side only (0 = direct). Whatever a sender writes here is overwritten.
    pub hops: u8,
    pub act: Option<Act>,
    pub conversation: Option<String>,
    pub in_reply_to: Option<String>,
}

/// What `route` did with a message.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Delivered(PathBuf),
    /// same message id already in unread/ or read/: not written twice
    Duplicate(PathBuf),
    /// a reply to a terminal act (or to a bounce) is not routed
    DroppedTerminalReply,
    /// relay depth past `HOP_CAP`: dropped and logged in `<root>/dropped.log`
    DroppedHopCap(u8),
    /// undeliverable: the sender got a `refuse` notice from `sess_system` instead
    Bounced(String),
}

impl Envelope {
    pub fn to_json(&self) -> Value {
        let mut v = json!({"version": 1, "messageId": self.message_id, "fromSessionId": self.from_session_id,
               "toSessionId": self.to_session_id, "content": self.content, "createdAt": self.created_at});
        let o = v.as_object_mut().expect("object");
        if self.hops > 0 {
            o.insert("hops".into(), json!(self.hops));
        }
        if let Some(a) = self.act {
            o.insert("act".into(), json!(a.as_str()));
        }
        if let Some(c) = &self.conversation {
            o.insert("conversation".into(), json!(c));
        }
        if let Some(r) = &self.in_reply_to {
            o.insert("inReplyTo".into(), json!(r));
        }
        v
    }
    pub fn parse(text: &str) -> Result<Envelope, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
        if v.get("version") != Some(&json!(1)) {
            return Err("Invalid session mailbox envelope".into());
        }
        match (s("messageId"), s("fromSessionId"), s("toSessionId"), s("content"), s("createdAt")) {
            (Some(message_id), Some(from_session_id), Some(to_session_id), Some(content), Some(created_at)) => {
                // delivery-side clamp: a hand-written file can never carry more than the cap
                let hops = v.get("hops").and_then(Value::as_u64).unwrap_or(0).min(HOP_CAP as u64) as u8;
                Ok(Envelope { message_id, from_session_id, to_session_id, content, created_at, hops, act: s("act").and_then(|a| Act::parse(&a)), conversation: s("conversation"), in_reply_to: s("inReplyTo") })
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
    /// does this session exist? None = any well-formed id is deliverable
    exists: Option<Box<dyn Fn(&str) -> bool + Send + Sync>>,
}

type HopMemory = std::sync::Mutex<std::collections::HashMap<String, (u8, std::time::Instant)>>;
/// Process-wide (the drain side and the sending side hold separate `FsMailbox` values): `<root>/<session>` -> hops of what it last drained.
fn hop_memory() -> &'static HopMemory {
    static M: std::sync::OnceLock<HopMemory> = std::sync::OnceLock::new();
    M.get_or_init(Default::default)
}

fn safe_name(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '_' }).collect()
}

impl FsMailbox {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into(), exists: None }
    }

    /// Recipient existence probe; a message to an unknown session is bounced to its sender.
    pub fn with_exists(mut self, f: impl Fn(&str) -> bool + Send + Sync + 'static) -> Self {
        self.exists = Some(Box::new(f));
        self
    }

    fn hop_key(&self, session: &str) -> String {
        format!("{}/{session}", self.root.display())
    }

    fn sender_hops(&self, from: &str) -> u8 {
        let g = hop_memory().lock().unwrap_or_else(|e| e.into_inner());
        match g.get(&self.hop_key(from)) {
            Some((h, at)) if at.elapsed().as_millis() < HOP_MEMORY_MS => h.saturating_add(1),
            _ => 0,
        }
    }

    fn find_existing(&self, session: &str, message_id: &str) -> Option<PathBuf> {
        let suffix = format!("-{}.json", safe_name(message_id));
        for kind in ["unread", "read"] {
            let Ok(dir) = self.session_dir(session, kind) else { continue };
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.filter_map(|e| e.ok()) {
                if e.file_name().to_str().map_or(false, |n| n.ends_with(&suffix)) {
                    return Some(e.path());
                }
            }
        }
        None
    }

    fn log_drop(&self, why: &str, env: &Envelope) {
        use std::io::Write;
        let _ = std::fs::create_dir_all(&self.root);
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(self.root.join("dropped.log")) {
            let _ = writeln!(f, "{}\t{}\t{}\t{}\t{}", env.created_at, why, safe_name(&env.message_id), safe_name(&env.from_session_id), safe_name(&env.to_session_id));
        }
    }

    /// The reply rule: is `env` a reply to a message whose act is terminal?
    fn replies_to_terminal(&self, env: &Envelope) -> bool {
        let Some(orig) = env.in_reply_to.as_deref() else { return false };
        // the original sits in the mailbox of whoever it was sent to: the reply's sender
        let Some(p) = self.find_existing(&env.from_session_id, orig) else { return false };
        let Ok(text) = std::fs::read_to_string(p) else { return false };
        Envelope::parse(&text).ok().and_then(|o| o.act).map_or(false, |a| !a.obligates_reply())
    }

    fn bounce(&self, env: &Envelope, why: &str) -> Outcome {
        if env.from_session_id != SYSTEM_SENDER && valid_session_id(&env.from_session_id) {
            let n = Envelope {
                message_id: format!("bounce-{}", safe_name(&env.message_id)),
                from_session_id: SYSTEM_SENDER.into(),
                to_session_id: env.from_session_id.clone(),
                content: format!("Undeliverable to {}: {why}. Message {} was not delivered.", safe_name(&env.to_session_id), safe_name(&env.message_id)),
                created_at: env.created_at.clone(),
                hops: 0,
                act: Some(Act::Refuse),
                conversation: env.conversation.clone(),
                in_reply_to: Some(env.message_id.clone()),
            };
            let _ = self.write(&n);
        }
        Outcome::Bounced(why.into())
    }

    fn write(&self, env: &Envelope) -> Result<PathBuf, String> {
        let dir = self.session_dir(&env.to_session_id, "unread")?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let name = format!("{}-{}.json", safe_name(&env.created_at), safe_name(&env.message_id));
        let tmp = dir.join(format!(".{name}.tmp"));
        let path = dir.join(&name);
        std::fs::write(&tmp, serde_json::to_vec(&env.to_json()).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
        Ok(path)
    }

    /// Harness-owned routing: hops are set here (never taken from the sender), duplicates by message id are not
    /// written twice, replies to terminal acts are dropped, past the hop cap is dropped and logged, and an
    /// undeliverable message is bounced back to its sender as a `refuse` from `sess_system`.
    pub fn route(&self, env: &Envelope) -> Outcome {
        if !valid_session_id(&env.from_session_id) {
            return Outcome::Bounced(format!("Invalid session id: {}", env.from_session_id));
        }
        if !valid_session_id(&env.to_session_id) {
            return self.bounce(env, "invalid recipient id");
        }
        if self.exists.as_ref().map_or(false, |f| !f(&env.to_session_id)) {
            return self.bounce(env, "no such session");
        }
        if let Some(p) = self.find_existing(&env.to_session_id, &env.message_id) {
            return Outcome::Duplicate(p);
        }
        if self.replies_to_terminal(env) {
            self.log_drop("terminal-reply", env);
            return Outcome::DroppedTerminalReply;
        }
        let mut e = env.clone();
        e.hops = if e.from_session_id == SYSTEM_SENDER { 0 } else { self.sender_hops(&e.from_session_id) };
        if e.hops > HOP_CAP {
            self.log_drop("hop-cap", env);
            return Outcome::DroppedHopCap(e.hops);
        }
        match self.write(&e) {
            Ok(p) => Outcome::Delivered(p),
            Err(er) => self.bounce(env, &er),
        }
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

    /// Writer side: file name `<created_at>-<message_id>.json`, so name order is delivery order. Goes through `route`.
    pub fn deliver(&self, env: &Envelope) -> Result<PathBuf, String> {
        match self.route(env) {
            Outcome::Delivered(p) | Outcome::Duplicate(p) => Ok(p),
            Outcome::DroppedTerminalReply => Err("dropped: reply to a terminal act".into()),
            Outcome::DroppedHopCap(h) => Err(format!("dropped: hop cap {HOP_CAP} exceeded ({h})")),
            Outcome::Bounced(why) => Err(format!("undeliverable: {why}")),
        }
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
        let mut out: Vec<Envelope> = vec![];
        for n in names {
            let (from, to): (&Path, &Path) = (&unread.join(&n), &read.join(&n));
            let text = std::fs::read_to_string(from).map_err(|e| e.to_string())?;
            out.push(Envelope::parse(&text)?);
            std::fs::rename(from, to).map_err(|e| e.to_string())?;
        }
        if let Some(h) = out.iter().map(|e| e.hops).max() {
            hop_memory().lock().unwrap_or_else(|e| e.into_inner()).insert(self.hop_key(session_id), (h, std::time::Instant::now()));
        }
        Ok(out)
    }
}

fn escape_attr(v: &str) -> String {
    v.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;")
}

fn extra_attrs(m: &Envelope) -> String {
    let mut s = String::new();
    if let Some(a) = m.act {
        s.push_str(&format!(" act=\"{}\"", a.as_str()));
        if !a.obligates_reply() {
            s.push_str(" reply_expected=\"false\"");
        }
    }
    if let Some(c) = &m.conversation {
        s.push_str(&format!(" conversation=\"{}\"", escape_attr(c)));
    }
    if let Some(r) = &m.in_reply_to {
        s.push_str(&format!(" in_reply_to=\"{}\"", escape_attr(r)));
    }
    s
}

pub fn format_mailbox_messages(messages: &[Envelope]) -> String {
    messages
        .iter()
        .map(|m| {
            [
                format!(
                    "<session-message source=\"mailbox\" message_id=\"{}\" from_session=\"{}\" created_at=\"{}\"{}>",
                    escape_attr(&m.message_id),
                    escape_attr(&m.from_session_id),
                    escape_attr(&m.created_at),
                    extra_attrs(m)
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
        Envelope { message_id: id.into(), from_session_id: "sess_a".into(), to_session_id: "sess_b".into(), content: content.into(), created_at: at.into(), ..Default::default() }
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

    fn e2(id: &str, from: &str, to: &str, act: Option<Act>, reply: Option<&str>) -> Envelope {
        Envelope { message_id: id.into(), from_session_id: from.into(), to_session_id: to.into(), content: "x".into(), created_at: format!("2026-12-02T01:00:{id}"), act, in_reply_to: reply.map(Into::into), ..Default::default() }
    }

    #[test]
    fn dedupe_by_message_id_in_unread_and_read() {
        let d = tempfile::tempdir().unwrap();
        let mb = FsMailbox::new(d.path());
        assert!(matches!(mb.route(&e2("m1", "sess_a", "sess_b", None, None)), Outcome::Delivered(_)));
        assert!(matches!(mb.route(&e2("m1", "sess_a", "sess_b", None, None)), Outcome::Duplicate(_)));
        mb.drain_unread("sess_b", None).unwrap();
        assert!(matches!(mb.route(&e2("m1", "sess_a", "sess_b", None, None)), Outcome::Duplicate(_)));
        assert!(mb.drain_unread("sess_b", None).unwrap().is_empty());
    }

    #[test]
    fn terminal_acts_get_no_reply_and_obligating_acts_do() {
        let d = tempfile::tempdir().unwrap();
        let mb = FsMailbox::new(d.path());
        mb.route(&e2("i1", "sess_a", "sess_b", Some(Act::Inform), None));
        mb.route(&e2("q1", "sess_a", "sess_b", Some(Act::Request), None));
        assert_eq!(mb.route(&e2("r1", "sess_b", "sess_a", Some(Act::Inform), Some("i1"))), Outcome::DroppedTerminalReply);
        assert!(matches!(mb.route(&e2("r2", "sess_b", "sess_a", Some(Act::Done), Some("q1"))), Outcome::Delivered(_)));
        assert!(Act::Propose.obligates_reply() && !Act::Refuse.obligates_reply());
        let m = mb.drain_unread("sess_a", None).unwrap();
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].in_reply_to.as_deref(), Some("q1"));
        let t = format_mailbox_messages(&m);
        assert!(t.contains("act=\"done\"") && t.contains("reply_expected=\"false\"") && t.contains("in_reply_to=\"q1\""));
    }

    #[test]
    fn hops_are_harness_owned_and_capped() {
        let d = tempfile::tempdir().unwrap();
        let mb = FsMailbox::new(d.path());
        // a sender-supplied number is overwritten
        let mut e = e2("h0", "sess_a", "sess_b", None, None);
        e.hops = 200;
        mb.route(&e);
        assert_eq!(mb.drain_unread("sess_b", None).unwrap()[0].hops, 0);
        // a hand-written file is clamped at parse
        let p = Envelope::parse(r#"{"version":1,"messageId":"z","fromSessionId":"sess_a","toSessionId":"sess_b","content":"c","createdAt":"t","hops":250}"#).unwrap();
        assert_eq!(p.hops, HOP_CAP);
        // a ping-pong chain: each side relays what it just read; dropped and logged past the cap
        let (mut a, mut b) = ("sess_a", "sess_b");
        let mut last = None;
        for i in 0..20 {
            let o = mb.route(&e2(&format!("p{i:02}"), a, b, Some(Act::Request), None));
            if !matches!(o, Outcome::Delivered(_)) {
                last = Some((i, o));
                break;
            }
            mb.drain_unread(b, None).unwrap();
            std::mem::swap(&mut a, &mut b);
        }
        let (i, o) = last.expect("chain must be cut");
        assert!(matches!(o, Outcome::DroppedHopCap(h) if h == HOP_CAP + 1), "{i} {o:?}");
        assert!(std::fs::read_to_string(d.path().join("dropped.log")).unwrap().contains("hop-cap"));
    }

    #[test]
    fn undeliverable_is_bounced_to_sender_not_lost() {
        let d = tempfile::tempdir().unwrap();
        let mb = FsMailbox::new(d.path()).with_exists(|s| s != "sess_gone");
        assert!(matches!(mb.route(&e2("u1", "sess_a", "sess_gone", Some(Act::Request), None)), Outcome::Bounced(_)));
        assert!(matches!(mb.route(&e2("u2", "sess_a", "bad id", None, None)), Outcome::Bounced(_)));
        let m = mb.drain_unread("sess_a", None).unwrap();
        assert_eq!(m.len(), 2);
        assert!(m.iter().all(|x| x.from_session_id == SYSTEM_SENDER && x.act == Some(Act::Refuse)));
        assert!(m[0].content.contains("Undeliverable"));
        // a bounce is terminal: replying to it is dropped
        let _ = mb.route(&e2("u3", "sess_a", SYSTEM_SENDER, Some(Act::Inform), Some(&m[0].message_id)));
        assert!(mb.drain_unread("sess_a", None).unwrap().is_empty(), "no bounce of a bounce");
    }
}
