//! "Has this session loaded skill X": TS `agent/loaded-skills.ts`.
//!
//! The workflow authoring tools' skill gate reads this: a session may author a script only after a
//! successful `Skill` call for that skill is still in what the model can see. The test is the
//! visible history, not a session flag, so a compaction that pushes the skill body out of the
//! context closes the gate again - the same semantics as Edit requiring a Read whose read state a
//! compaction clears.
//!
//! Two conditions beyond "the call happened" are deliberate, and neither is redundant:
//! - a result carrying `is_error` does not count: the model asked and did not get the manual;
//! - a microcompacted result does not count either. Microcompaction keeps the `ToolResult` part and
//!   empties its body, so `is_error` stays false while the body is gone. The question is what the
//!   model can still see, and it cannot see that. Do not delete this as an `is_error` duplicate.

use crate::types::{Message, Part};
use std::collections::HashSet;

/// The tool the model loads a skill with (TS `SKILL_TOOL_NAME`).
pub const SKILL_TOOL_NAME: &str = "Skill";

/// Whether `skill` is loaded in `all` and still visible: a `Skill` tool call naming it, followed by
/// that call's result, and the result is neither an error nor microcompacted.
pub fn session_has_loaded_skill(all: &[Message], skill: &str) -> bool {
    let mut pending: HashSet<&str> = HashSet::new();
    for i in visible_indices(all) {
        for part in &all[i].parts {
            match part {
                Part::ToolCall { id, name, input } => {
                    if name == SKILL_TOOL_NAME && skill_input_name(input) == Some(skill) {
                        pending.insert(id.as_str());
                    }
                }
                // Matched by call id: what the model got back for that call is the thing that counts.
                Part::ToolResult { id, output, is_error, .. } => {
                    if !*is_error && pending.contains(id.as_str()) && !crate::microcompact::is_cleared(output) {
                        return true;
                    }
                }
                _ => {}
            }
        }
    }
    false
}

/// TS `skillInputNames`: the current `{skill}` shape and the legacy `{name}` one.
fn skill_input_name(input: &serde_json::Value) -> Option<&str> {
    let f = input.as_object()?;
    f.get("skill").or_else(|| f.get("name")).and_then(serde_json::Value::as_str)
}

/// The message indices the model can see, in order: the boundary `engine::model_view` draws (drop
/// everything before the last compaction summary, keep its `keep_from` tail), without cloning the
/// session. The summary row itself is skipped because it carries text only, never a tool part. If
/// that boundary changes, this has to follow it.
fn visible_indices(all: &[Message]) -> Vec<usize> {
    let Some(b) = all.iter().rposition(|m| m.kind.as_deref() == Some("compactSummary")) else {
        return (0..all.len()).collect();
    };
    let k = all[b]
        .keep_from
        .as_ref()
        .and_then(|id| all.iter().position(|m| m.id == *id))
        .filter(|k| *k < b)
        .unwrap_or(b);
    (k..b).chain(b + 1..all.len()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Role;
    use serde_json::json;

    const SKILL: &str = "dynamic-workflows";

    fn msg(id: &str, role: Role, parts: Vec<Part>) -> Message {
        Message { id: id.into(), role, parts, ts: 0, turn_id: None, kind: None, keep_from: None }
    }
    fn ask(id: &str) -> Message {
        msg("a1", Role::Assistant, vec![Part::ToolCall { id: id.into(), name: SKILL_TOOL_NAME.into(), input: json!({"skill": SKILL}) }])
    }
    fn answered(id: &str, output: &str, is_error: bool) -> Message {
        msg("t1", Role::Tool, vec![Part::ToolResult { id: id.into(), name: SKILL_TOOL_NAME.into(), output: output.into(), is_error }])
    }
    fn summary(id: &str, keep_from: Option<&str>) -> Message {
        let mut m = msg(id, Role::User, vec![Part::Text { text: "summary".into() }]);
        m.kind = Some("compactSummary".into());
        m.keep_from = keep_from.map(str::to_string);
        m
    }

    #[test]
    fn a_completed_skill_call_counts() {
        let h = vec![ask("c1"), answered("c1", "<skill_content>…</skill_content>", false)];
        assert!(session_has_loaded_skill(&h, SKILL));
    }

    #[test]
    fn the_legacy_name_input_shape_counts() {
        let call = Part::ToolCall { id: "c1".into(), name: SKILL_TOOL_NAME.into(), input: json!({"name": SKILL}) };
        let h = vec![msg("a1", Role::Assistant, vec![call]), answered("c1", "ok", false)];
        assert!(session_has_loaded_skill(&h, SKILL));
    }

    #[test]
    fn a_pending_or_failed_call_does_not_count() {
        assert!(!session_has_loaded_skill(&[ask("c1")], SKILL));
        assert!(!session_has_loaded_skill(&[ask("c1"), answered("c1", "Skill not found", true)], SKILL));
    }

    #[test]
    fn another_skill_does_not_count() {
        let call = Part::ToolCall { id: "c1".into(), name: SKILL_TOOL_NAME.into(), input: json!({"skill": "pptx"}) };
        let h = vec![msg("a1", Role::Assistant, vec![call]), answered("c1", "ok", false)];
        assert!(!session_has_loaded_skill(&h, SKILL));
        // and a different tool answering the same id is not a Skill result either
        let h = vec![ask("c1"), msg("t1", Role::Tool, vec![Part::ToolResult { id: "c1".into(), name: "Read".into(), output: "ok".into(), is_error: false }])];
        assert!(session_has_loaded_skill(&h, SKILL), "matched by call id");
    }

    #[test]
    fn a_microcompacted_result_does_not_count() {
        let h = vec![ask("c1"), answered("c1", "[cleared 27400 chars of tool output to reclaim context]", false)];
        assert!(!session_has_loaded_skill(&h, SKILL), "the body is gone; the model cannot see the manual");
    }

    #[test]
    fn a_compaction_after_the_call_closes_the_gate() {
        let h = vec![ask("c1"), answered("c1", "manual", false), summary("s1", None)];
        assert!(!session_has_loaded_skill(&h, SKILL));
    }

    #[test]
    fn a_compaction_that_keeps_the_call_in_view_stays_open() {
        // keep_from names the assistant message holding the call: both rows stay visible.
        let h = vec![ask("c1"), answered("c1", "manual", false), summary("s1", Some("a1"))];
        assert!(session_has_loaded_skill(&h, SKILL));
        // and one that keeps from after the call drops it
        let h = vec![ask("c1"), answered("c1", "manual", false), summary("s1", Some("t1"))];
        assert!(!session_has_loaded_skill(&h, SKILL));
    }
}
