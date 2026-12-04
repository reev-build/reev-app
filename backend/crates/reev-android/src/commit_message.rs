//! Host hook for `review/generateCommitMessage` (see docs/COMMIT_MESSAGE_GEN_HOOK.md): one short,
//! non-streaming model call, no tools, reasoning off. The hub already scrubs the input and caps it
//! to 12000 chars; the cap is applied again here so the hook is safe on its own.
use reev_agent_core::traits::{ModelClient, ModelEvent, ModelRequest};
use reev_agent_core::types::{Message, Cancel};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

pub const MAX_INPUT_CHARS: usize = 12_000;

const SYSTEM: &str = "You write git commit messages. Given a list of changed files (one `status path` per line), \
reply with ONE commit message: an imperative subject line of at most 72 characters, optionally followed by a blank line \
and a short body. Use the language of the file names and paths only if they are not English; otherwise use English. \
No quotes, no code fences, no preamble.";

pub type CommitMessageGen = Arc<dyn Fn(&str) -> Result<String, String> + Send + Sync>;

pub fn generator(client: Arc<dyn ModelClient>) -> CommitMessageGen {
    Arc::new(move |summary: &str| {
        let capped: String = summary.chars().take(MAX_INPUT_CHARS).collect();
        let req = ModelRequest { session_id: None,
            model: None,
            model_selection: None,
            thought_level: Some("disabled".into()),
            system: Some(SYSTEM.into()),
            messages: vec![Message::user(&capped, None)].into(),
            tools: vec![],
        };
        let cancel: Cancel = Arc::new(AtomicBool::new(false));
        let mut out = String::new();
        client.stream(&req, &cancel, &mut |ev| if let ModelEvent::Text(t) = ev { out.push_str(&t) }).map_err(|e| e.to_string())?;
        clean(&out).ok_or_else(|| "empty commit message".to_string())
    })
}

/// Strip fences/quotes the model sometimes adds; `None` when nothing is left.
fn clean(raw: &str) -> Option<String> {
    let t = raw.trim().trim_start_matches("```").trim_end_matches("```").trim();
    let t = t.trim_matches(|c| c == '"' || c == '\'' || c == '`').trim();
    if t.is_empty() { None } else { Some(t.to_string()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reev_agent_core::testing::ScriptedModel;

    #[test]
    fn returns_the_cleaned_model_text_and_caps_the_input() {
        let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("\"Fix the login redirect\"\n".into())]]));
        let g = generator(m.clone());
        let big = "modified src/a.rs\n".repeat(2000);
        assert_eq!(g(&big).unwrap(), "Fix the login redirect");
        let reqs = m.requests.lock().unwrap();
        assert!(reqs[0].tools.is_empty());
        let sent: usize = reqs[0].messages.iter().map(|x| format!("{x:?}").len()).sum();
        assert!(sent < MAX_INPUT_CHARS * 2, "input capped, sent {sent}");
    }

    #[test]
    fn empty_reply_is_an_error_so_the_hub_falls_back() {
        let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("  ".into())]]));
        assert!(generator(m)("x").is_err());
    }
}
