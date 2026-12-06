//! Lightweight memory extractor (port of zcode `memory/extraction.ts`, minus the tool loop): after a completed
//! turn, ONE side model call reads that turn and proposes durable notes. Proposals go through
//! `Engine::memory_propose`, so they are secret-redacted and wait for approval (`EngineConfig::memory_approval`).
//! Same gates as the reference: skip when the turn has no user prose (>= 3 words) and when the assistant already
//! wrote a memory file itself.
use reev_agent_core::{Cancel, Engine, Message, ModelClient, ModelEvent, ModelRequest, Part, Role};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, OnceLock};

const MIN_USER_WORDS: usize = 3;
const MAX_TRANSCRIPT_CHARS: usize = 8_000;
const MAX_PROPOSALS: usize = 3;

pub type EngineCell = Arc<OnceLock<Engine>>;

fn words(s: &str) -> usize {
    s.split_whitespace().count()
}

/// Reference `containsEligibleUserProse`: a real (non-synthetic) user message with enough words.
pub fn has_user_prose(turn: &[Message]) -> bool {
    turn.iter().any(|m| m.role == Role::User && m.kind.is_none() && words(&m.text()) >= MIN_USER_WORDS && !m.text().trim_start().starts_with("<system-reminder>"))
}

/// Reference `containsDirectMemoryWrite`: a Write/Edit-style tool call whose path is inside the agent memory dir.
pub fn wrote_memory_directly(turn: &[Message]) -> bool {
    turn.iter().filter(|m| m.role == Role::Assistant).flat_map(|m| m.parts.iter()).any(|p| match p {
        Part::ToolCall { name, input, .. } if matches!(name.to_lowercase().as_str(), "write" | "edit" | "multiedit") => {
            let path = input.get("file_path").or_else(|| input.get("path")).and_then(|v| v.as_str()).unwrap_or("");
            path.contains("/agent/memory/")
        }
        _ => false,
    })
}

fn transcript(turn: &[Message]) -> String {
    let mut out = String::new();
    for m in turn {
        let who = match m.role {
            Role::User if m.kind.is_none() => "User",
            Role::Assistant => "Assistant",
            _ => continue,
        };
        let t = m.text();
        if t.trim().is_empty() || t.trim_start().starts_with("<system-reminder>") {
            continue;
        }
        out.push_str(&format!("{who}: {}\n\n", t.trim()));
    }
    if out.chars().count() > MAX_TRANSCRIPT_CHARS {
        let keep: String = out.chars().skip(out.chars().count() - MAX_TRANSCRIPT_CHARS).collect();
        return format!("(earlier part omitted)\n{keep}");
    }
    out
}

pub fn build_prompt(turn: &[Message]) -> String {
    format!(
        "You are the memory extraction step. Read the conversation turn below and decide whether it holds anything worth saving to the user's persistent project memory: durable preferences, project facts, decisions, conventions, or things the user explicitly asked you to remember. Do NOT save: code you can re-read, one-off task details, temporary state, secrets, tokens, passwords or keys.\n\
If the user explicitly asks you to remember something, save it. If nothing is worth saving, output exactly: Nothing to save.\n\
Otherwise output at most {MAX_PROPOSALS} notes, each as two lines then a blank line:\nTOPIC: <short lowercase topic, 1-3 words>\nNOTE: <one self-contained sentence or two>\n\n--- TURN ---\n{}",
        transcript(turn)
    )
}

/// Parse the model output into (topic, note) pairs. Anything not in the TOPIC/NOTE shape is ignored.
pub fn parse_notes(out: &str) -> Vec<(String, String)> {
    let mut notes = vec![];
    let mut topic: Option<String> = None;
    for line in out.lines() {
        let l = line.trim();
        if let Some(t) = l.strip_prefix("TOPIC:") {
            topic = Some(t.trim().to_string());
        } else if let Some(n) = l.strip_prefix("NOTE:") {
            if let Some(t) = topic.take() {
                let (t, n) = (t.trim(), n.trim());
                if !t.is_empty() && !n.is_empty() {
                    notes.push((t.to_string(), n.to_string()));
                }
            }
        }
        if notes.len() >= MAX_PROPOSALS {
            break;
        }
    }
    notes
}

/// Gate + one model call + proposals through `propose(topic, note)`. Returns how many were proposed.
pub fn run_extraction(model: &dyn ModelClient, turn: &[Message], propose: &mut dyn FnMut(&str, &str) -> bool) -> usize {
    if !has_user_prose(turn) || wrote_memory_directly(turn) {
        return 0;
    }
    let req = ModelRequest { session_id: None, model: None, model_selection: None, thought_level: None, system: None, messages: vec![Message::user(&build_prompt(turn), None)].into(), tools: vec![] };
    let cancel: Cancel = Arc::new(AtomicBool::new(false));
    let mut out = String::new();
    let mut emit = |ev: ModelEvent| {
        if let ModelEvent::Text(t) = ev {
            out.push_str(&t);
        }
    };
    if model.stream(&req, &cancel, &mut emit).is_err() {
        return 0;
    }
    parse_notes(&out).iter().filter(|(t, n)| propose(t, n)).count()
}

/// The `EngineConfig::memory_extractor` hook. Runs on a detached thread so the turn is never delayed;
/// failures are dropped (the reference also leaves its cursor and moves on).
pub fn hook(model: Arc<dyn ModelClient>, engine: EngineCell) -> Arc<dyn Fn(&str, &str, &[Message]) + Send + Sync> {
    Arc::new(move |sid: &str, _turn: &str, turn: &[Message]| {
        if !has_user_prose(turn) || wrote_memory_directly(turn) {
            return;
        }
        let (model, engine, sid, turn) = (model.clone(), engine.clone(), sid.to_string(), turn.to_vec());
        let _ = std::thread::Builder::new().name("memory-extract".into()).spawn(move || {
            let Some(eng) = engine.get() else { return };
            let n = run_extraction(model.as_ref(), &turn, &mut |topic, note| eng.memory_propose(&sid, topic, note).is_ok());
            if n > 0 {
                log::info!("REEV memory extractor proposed {n} note(s) for {sid}");
            }
        });
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use reev_agent_core::{ModelError, StopReason};
    use serde_json::json;

    struct Fake(String);
    impl ModelClient for Fake {
        fn stream_timeout_ms(&self) -> Option<u64> { None }
        fn stream(&self, _r: &ModelRequest, _c: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
            emit(ModelEvent::Text(self.0.clone()));
            Ok(StopReason::EndTurn)
        }
    }
    fn asst(text: &str) -> Message {
        let mut m = Message::user(text, None);
        m.role = Role::Assistant;
        m
    }

    #[test]
    fn proposes_parsed_notes_and_skips_nothing_to_save() {
        let turn = vec![Message::user("please remember that we deploy with fastlane", None), asst("ok")];
        let mut got = vec![];
        let n = run_extraction(&Fake("TOPIC: deploy\nNOTE: Deploys use fastlane.\n\nTOPIC: x\nNOTE: second\n".into()), &turn, &mut |t, n| { got.push((t.to_string(), n.to_string())); true });
        assert_eq!(n, 2);
        assert_eq!(got[0], ("deploy".to_string(), "Deploys use fastlane.".to_string()));
        assert_eq!(run_extraction(&Fake("Nothing to save.".into()), &turn, &mut |_, _| true), 0);
    }

    #[test]
    fn gates_short_prose_and_direct_memory_writes() {
        let short = vec![Message::user("ok thanks", None)];
        assert_eq!(run_extraction(&Fake("TOPIC: a\nNOTE: b".into()), &short, &mut |_, _| true), 0);
        let mut w = asst("saving");
        w.parts.push(Part::ToolCall { id: "1".into(), name: "Write".into(), input: json!({"file_path": "/data/agent/memory/ws/notes.md"}) });
        let turn = vec![Message::user("remember the staging url is internal", None), w];
        assert!(wrote_memory_directly(&turn));
        assert_eq!(run_extraction(&Fake("TOPIC: a\nNOTE: b".into()), &turn, &mut |_, _| true), 0);
    }

    #[test]
    fn caps_notes_and_ignores_malformed_output() {
        let out = "NOTE: orphan\nTOPIC: a\nNOTE: 1\nTOPIC: b\nNOTE: 2\nTOPIC: c\nNOTE: 3\nTOPIC: d\nNOTE: 4";
        assert_eq!(parse_notes(out).len(), 3);
        assert!(parse_notes("garbage").is_empty());
    }
}
