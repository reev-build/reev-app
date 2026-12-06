//! On-device `SubagentPort`: `Agent`/`Task` launch child engine sessions, `SendMessage` delivers through the shared
//! session mailbox (`files_dir/agent/mailbox`, the same root the engine drains).
//!
//! * `agentId` is minted here (`agent_<hex>`), persisted in `files_dir/agent/subagent-agents.json` as
//!   agentId -> child session id, so `SendMessage` keeps working across restarts. A raw `sess_` id is accepted as `to`.
//! * Children are created by `Engine::spawn_subagent` (inherit model/mode/workspace, policy-run registration, limits).
//!   Background children report back through the parent's mailbox (see `watch_background`).
//! * The engine does not exist when the tool registry is built, so it is installed later with `set_engine`.
use reev_agent_core::traits::SubagentRequest;
use reev_agent_core::{Engine, Part, Role};
use reev_agent_tools::mailbox::{valid_session_id, Envelope, FsMailbox};
use reev_agent_tools::ports::{CallOptions, SubagentPort};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub struct DevicePort {
    engine: OnceLock<Engine>,
    mailbox: FsMailbox,
    mailbox_root: PathBuf,
    map_path: PathBuf,
    lock: Mutex<()>,
}

fn now_ms() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}

impl DevicePort {
    pub fn new(files_dir: &std::path::Path) -> Self {
        let agent = files_dir.join("agent");
        Self { engine: OnceLock::new(), mailbox: FsMailbox::new(agent.join("mailbox")), mailbox_root: agent.join("mailbox"), map_path: agent.join("subagent-agents.json"), lock: Mutex::new(()) }
    }

    pub fn set_engine(&self, e: Engine) {
        let _ = self.engine.set(e);
    }

    fn load(&self) -> serde_json::Map<String, Value> {
        std::fs::read_to_string(&self.map_path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    fn remember(&self, agent_id: &str, session_id: &str, parent: &str) -> Result<(), String> {
        let _g = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut m = self.load();
        m.insert(agent_id.to_string(), json!({"sessionId": session_id, "parent": parent}));
        if let Some(d) = self.map_path.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        let tmp = self.map_path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec(&Value::Object(m)).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &self.map_path).map_err(|e| e.to_string())
    }

    fn is_child(&self, session_id: &str) -> bool {
        self.load().values().any(|v| v["sessionId"] == session_id)
    }

    /// agentId (or raw sess_ id) -> (agentId, session id)
    fn resolve(&self, to: &str) -> Option<(String, String)> {
        if let Some(v) = self.load().get(to) {
            return v["sessionId"].as_str().map(|s| (to.to_string(), s.to_string()));
        }
        if valid_session_id(to) {
            let agent = self.load().iter().find(|(_, v)| v["sessionId"] == to).map(|(k, _)| k.clone()).unwrap_or_else(|| to.to_string());
            return Some((agent, to.to_string()));
        }
        None
    }

    /// Background child: when it ends, mail its final text to the parent and wake the parent if it is idle.
    fn watch_background(&self, eng: Engine, parent: String, child: String, agent_id: String) {
        let mailbox = FsMailbox::new(self.mailbox_root.clone());
        std::thread::spawn(move || {
            while !eng.wait_idle(&child, Duration::from_secs(1)) {}
            // a child that never ran a turn is idle at once: give the first turn a moment to start
            std::thread::sleep(Duration::from_millis(200));
            while !eng.wait_idle(&child, Duration::from_secs(1)) {}
            let (text, _) = DevicePort::last_assistant_text(&eng, &child);
            let text = if text.trim().is_empty() { "(Subagent completed but returned no output.)".to_string() } else { text };
            let env = Envelope {
                message_id: format!("msg_{:x}", now_ms()),
                from_session_id: child.clone(),
                to_session_id: parent.clone(),
                content: format!("Background agent {agent_id} finished.\n{text}"),
                created_at: format!("{:020}", now_ms()),
                act: Some(reev_agent_tools::mailbox::Act::Done),
                ..Default::default()
            };
            if mailbox.deliver(&env).is_ok() && eng.wait_idle(&parent, Duration::from_millis(0)) {
                let _ = eng.send(&parent, "A background agent finished; its result is in your session mailbox.");
            }
        });
    }

    fn engine(&self) -> Result<&Engine, String> {
        self.engine.get().ok_or_else(|| "agent engine is not ready".to_string())
    }

    fn last_assistant_text(eng: &Engine, sid: &str) -> (String, usize) {
        let v = eng.messages(sid, 0, usize::MAX).unwrap_or_default();
        let msgs: Vec<reev_agent_core::Message> = serde_json::from_value(v["messages"].clone()).unwrap_or_default();
        let tools = msgs.iter().flat_map(|m| m.parts.iter()).filter(|p| matches!(p, Part::ToolCall { .. })).count();
        let text = msgs
            .iter()
            .rev()
            .find(|m| m.role == Role::Assistant && m.parts.iter().any(|p| matches!(p, Part::Text { text: t } if !t.trim().is_empty())))
            .map(|m| m.parts.iter().filter_map(|p| if let Part::Text { text } = p { Some(text.as_str()) } else { None }).collect::<Vec<_>>().join("\n"))
            .unwrap_or_default();
        (text, tools)
    }
}

impl SubagentPort for DevicePort {
    fn launch(&self, request: Value, _options: &CallOptions) -> Result<Value, String> {
        let eng = self.engine()?.clone();
        let parent = request["sessionId"].as_str().unwrap_or_default().to_string();
        let prompt = request["prompt"].as_str().unwrap_or_default().to_string();
        if prompt.trim().is_empty() {
            return Err("prompt is empty".into());
        }
        let background = request["runInBackground"].as_bool().unwrap_or(false);
        let req = SubagentRequest {
            description: request["description"].as_str().unwrap_or_default().to_string(),
            prompt: prompt.clone(),
            agent_type: request["agentType"].as_str().unwrap_or("general-purpose").to_string(),
            // Carried by the Agent tool's launch request (reev-agent-tools/src/agent.rs:71). Absent for a
            // spawn with no parent call: that is an empty id, not a reason to drop the key downstream.
            parent_tool_call_id: request["parentToolCallId"].as_str().unwrap_or_default().to_string(),
        };
        // The engine owns the child: model/mode/workspace inheritance, policy run registration, depth + concurrency
        // limits, progress and cancel. We only add the agentId namespace (for SendMessage) on top.
        let started = Instant::now();
        let sp = eng.spawn_subagent(&parent, req, background)?;
        let sid = sp.child_session_id.clone();
        let agent_id = reev_agent_core::new_id("agent");
        self.remember(&agent_id, &sid, &parent)?;
        if background {
            self.watch_background(eng, parent, sid, agent_id.clone());
            return Ok(json!({"status": "async_launched", "agentId": agent_id, "canReadOutputFile": false, "description": request["description"], "prompt": prompt}));
        }
        let (_, tool_uses) = Self::last_assistant_text(&eng, &sid);
        Ok(json!({
            "status": "completed", "agentId": agent_id, "content": [{"type": "text", "text": sp.text}],
            "totalToolUseCount": tool_uses, "totalDurationMs": started.elapsed().as_millis() as u64, "prompt": prompt
        }))
    }

    fn send_message(&self, request: Value, _options: &CallOptions) -> Result<Value, String> {
        let message_id = format!("msg_{:x}", now_ms());
        let to = request["to"].as_str().unwrap_or_default();
        let fail = |agent: &str, e: String| Ok(json!({"status": "failed", "messageId": message_id, "agentId": agent, "error": e}));
        let Some((agent_id, child)) = self.resolve(to) else {
            return fail(to, format!("unknown agent '{to}'"));
        };
        let from = request["sessionId"].as_str().unwrap_or_default().to_string();
        if !valid_session_id(&from) {
            return fail(&agent_id, "sender session id is invalid".into());
        }
        let env = Envelope {
            message_id: message_id.clone(),
            from_session_id: from,
            to_session_id: child.clone(),
            content: request["message"].as_str().unwrap_or_default().to_string(),
            created_at: format!("{:020}", now_ms()),
            act: request["act"].as_str().and_then(reev_agent_tools::mailbox::Act::parse),
            conversation: request["conversation"].as_str().map(str::to_string),
            in_reply_to: request["inReplyTo"].as_str().map(str::to_string),
            ..Default::default()
        };
        if let Err(e) = self.mailbox.deliver(&env) {
            return fail(&agent_id, e);
        }
        // An idle child only drains its mailbox on its next submit: nudge it so the message is read now.
        let mut delivery = "queued";
        if let Ok(eng) = self.engine() {
            if eng.wait_idle(&child, Duration::from_millis(0)) {
                let nudge = "You have a new message in your session mailbox.";
                if eng.send(&child, nudge).is_ok() {
                    delivery = "delivered";
                }
            }
        }
        Ok(json!({"status": "success", "messageId": message_id, "agentId": agent_id, "delivery": delivery}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, DevicePort, Engine, String) {
        let t = tempfile::tempdir().unwrap();
        let (_a, eng) = crate::inproc::build_mock_agent(&t.path().join("files"), &t.path().join("cache"), &t.path().join("ws")).unwrap();
        let port = DevicePort::new(&t.path().join("files"));
        port.set_engine(eng.clone());
        let parent = eng.create_session_ex("/tmp", None, None, None, None, None, None, Some("sess_parent1".into()), None).unwrap()["sessionId"].as_str().unwrap().to_string();
        (t, port, eng, parent)
    }

    #[test]
    fn launch_runs_child_and_send_message_uses_mailbox_and_map() {
        let (t, port, eng, parent) = setup();
        let o = CallOptions { model: None, model_override: None };
        let out = port.launch(json!({"sessionId": parent, "prompt": "say hi", "description": "t", "workingDirectory": "/tmp"}), &o).unwrap();
        assert_eq!(out["status"], "completed", "{out}");
        let agent = out["agentId"].as_str().unwrap().to_string();
        assert!(agent.starts_with("agent_"));
        // map survives a fresh port (restart)
        let port2 = DevicePort::new(&t.path().join("files"));
        port2.set_engine(eng.clone());
        let r = port2.send_message(json!({"sessionId": parent, "to": agent, "message": "ping"}), &o).unwrap();
        assert_eq!(r["status"], "success", "{r}");
        assert_eq!(r["delivery"], "delivered");
        eng.wait_idle(port2.resolve(&agent).unwrap().1.as_str(), Duration::from_secs(20));
        let bad = port2.send_message(json!({"sessionId": parent, "to": "agent_nope", "message": "x"}), &o).unwrap();
        assert_eq!(bad["status"], "failed");
    }

    #[test]
    fn child_cannot_launch_and_empty_prompt_rejected() {
        let (_t, port, eng, parent) = setup();
        let o = CallOptions { model: None, model_override: None };
        assert!(port.launch(json!({"sessionId": parent, "prompt": " ", "workingDirectory": "/tmp"}), &o).is_err());
        let out = port.launch(json!({"sessionId": parent, "prompt": "go", "workingDirectory": "/tmp"}), &o).unwrap();
        let child = port.resolve(out["agentId"].as_str().unwrap()).unwrap().1;
        let e = port.launch(json!({"sessionId": child, "prompt": "again", "workingDirectory": "/tmp"}), &o).unwrap_err();
        assert!(e.contains("cannot spawn") || e.contains("depth"), "{e}");
        let _ = eng;
    }

    #[test]
    fn background_child_mails_its_result_to_the_parent() {
        let (t, port, _eng, parent) = setup();
        let o = CallOptions { model: None, model_override: None };
        let out = port.launch(json!({"sessionId": parent, "prompt": "work", "runInBackground": true, "workingDirectory": "/tmp"}), &o).unwrap();
        assert_eq!(out["status"], "async_launched", "{out}");
        let base = t.path().join("files/agent/mailbox").join(&parent);
        let found = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(100));
            ["unread", "read"].iter().any(|d| std::fs::read_dir(base.join(d)).map(|r| r.count() > 0).unwrap_or(false))
        });
        assert!(found, "no result mail for parent in {}", base.display());
    }
}
