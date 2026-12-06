//! The two per-session paths the index carries, and the rule they follow: derived from the sessions root and the
//! session id, reported by the host, never stored. A projection built without a root reports none rather than
//! guessing a directory, which is the case a surface has to be able to tell apart from a missing file.
use reev_index::{ConversationFacts, SessionPhase, SessionsIndexProjection, SummaryExtra, TitleSource};

fn facts(id: &str) -> ConversationFacts {
    ConversationFacts {
        session_id: id.into(),
        title: "a session".into(),
        title_source: TitleSource::Default,
        phase: SessionPhase::Draft,
        session_ended: false,
        has_background_work: false,
        workflow_activity: None,
        pending: vec![],
        goal_status: None,
        change_summary: None,
        last_assistant_text: None,
    }
}

#[test]
fn the_index_reports_each_session_transcript_and_event_log_from_the_root() {
    let mut idx = SessionsIndexProjection::new("ws-1", "list-epoch-1");
    idx.set_sessions_root("/data/files/agent/sessions");
    let deltas = idx.upsert_from_conversation(&facts("ses_abc"), &SummaryExtra::new(1, 2));
    assert_eq!(deltas.len(), 1);
    let s = &idx.get_snapshot().sessions[0];
    assert_eq!(
        s.session_file_path.as_deref(),
        Some("/data/files/agent/sessions/ses_abc/messages.jsonl")
    );
    assert_eq!(
        s.event_log_path.as_deref(),
        Some("/data/files/agent/sessions/ses_abc/events.jsonl")
    );
    // Derived, not accumulated: a second upsert of the same session is a no-op delta and the paths do not change.
    assert_eq!(idx.upsert_from_conversation(&facts("ses_abc"), &SummaryExtra::new(1, 2)).len(), 0);
}

#[test]
fn a_projection_with_no_root_reports_no_paths_rather_than_guessing() {
    let mut idx = SessionsIndexProjection::new("ws-1", "list-epoch-1");
    idx.upsert_from_conversation(&facts("ses_abc"), &SummaryExtra::new(1, 2));
    let s = &idx.get_snapshot().sessions[0];
    assert!(s.session_file_path.is_none());
    assert!(s.event_log_path.is_none());
}

#[test]
fn the_paths_are_absent_from_the_wire_when_they_are_unknown() {
    // A reader that got `null` could not tell "no path" from "path not computed"; the field is omitted instead,
    // which is the same shape every other optional field on this summary uses.
    let mut idx = SessionsIndexProjection::new("ws-1", "list-epoch-1");
    idx.upsert_from_conversation(&facts("ses_abc"), &SummaryExtra::new(1, 2));
    let json = serde_json::to_value(&idx.get_snapshot().sessions[0]).expect("json");
    assert!(json.get("sessionFilePath").is_none());
    assert!(json.get("eventLogPath").is_none());

    idx.set_sessions_root("/root");
    idx.upsert_from_conversation(&facts("ses_def"), &SummaryExtra::new(1, 3));
    let with = idx
        .get_snapshot()
        .sessions
        .into_iter()
        .find(|s| s.session_id == "ses_def")
        .expect("session");
    let json = serde_json::to_value(&with).expect("json");
    assert_eq!(json["sessionFilePath"], "/root/ses_def/messages.jsonl");
    assert_eq!(json["eventLogPath"], "/root/ses_def/events.jsonl");
}
