//! The transcript budget: the message log is the only durable copy of full tool output, so it needs a ceiling.
//! These tests drive a real FileStore past the budget and measure the file on disk before and after.
use reev_agent_core::store::{trimmed_tool_output_marker, TRIMMED_TOOL_OUTPUT_PREFIX};
use reev_agent_core::{FileStore, Message, Part, Role, SessionStore};

fn tool_msg(id: &str, bytes: usize) -> Message {
    Message {
        id: id.into(),
        role: Role::Tool,
        parts: vec![Part::ToolResult {
            id: format!("call-{id}"),
            name: "Bash".into(),
            output: "x".repeat(bytes),
            is_error: false,
        }],
        ts: 1,
        turn_id: None,
        kind: None,
        keep_from: None,
    }
}

fn output_of(m: &Message) -> &str {
    m.parts
        .iter()
        .find_map(|p| match p {
            Part::ToolResult { output, .. } => Some(output.as_str()),
            _ => None,
        })
        .expect("tool result")
}

#[test]
fn the_log_is_driven_to_the_budget_and_the_newest_messages_keep_their_output() {
    let t = tempfile::tempdir().unwrap();
    let store = FileStore::new(t.path()).unwrap();
    let sid = "ses_budget";
    store.save_meta(&reev_agent_core::SessionMeta {
        session_id: sid.into(),
        title: "budget".into(),
        cwd: "/w".into(),
        model: None,
        model_selection: None,
        workspace: None,
        thought_level: None,
        mode: reev_agent_core::Mode::Build,
        created_at: 1,
        updated_at: 2,
        message_count: 0,
        turn_count: 0,
        usage: Default::default(),
        parent_session_id: None,
        kind: None,
        workflow_actor: false,
        system_suffix: None,
        system_override: None,
        title_is_auto: false,
        pinned: false,
        archived: false,
        todos: vec![],
        plan_enabled: false,
        background_tasks: vec![],
        followup_mode: String::new(),
        auto_drain_off: false,
        goal: None,
        goal_iterations: 0,
        feedback: Default::default(),
        discarded_contexts: vec![],
        highspeed_metrics: Default::default(),
        intents: Default::default(),
        pending_switch: None,
        switch_seq: 0,
        applied_switch_client_ids: vec![],
        next_seq: 0,
    })
    .expect("meta");
    // 40 messages of 512 KiB each: 20 MB, past a 4 MB budget, with the newest 5 kept whole.
    for i in 0..40 {
        store.append_message(sid, &tool_msg(&format!("m{i:02}"), 512 * 1024)).expect("append");
    }
    let path = t.path().join(sid).join("messages.jsonl");
    let before = std::fs::metadata(&path).unwrap().len();
    assert!(before > 20 * 1024 * 1024, "the log is over budget before the pass: {before}");

    let rep = store.trim_tool_output(sid, 4 * 1024 * 1024, 5).expect("trim").expect("over budget, so it trimmed");
    assert_eq!(rep.bytes_before, before);
    let after = std::fs::metadata(&path).unwrap().len();
    assert_eq!(rep.bytes_after, after, "the report measures the file it wrote");
    assert!(after <= 4 * 1024 * 1024, "the pass brought the log under its budget: {before} -> {after}");

    // The newest five are untouched, whatever the budget said.
    let loaded = store.load(sid).expect("load").expect("session");
    let n = loaded.messages.len();
    assert_eq!(n, 40, "no message is dropped, only degraded");
    for m in &loaded.messages[n - 5..] {
        assert_eq!(output_of(m).len(), 512 * 1024, "a recent message keeps its full output");
    }
    // The oldest carry a marker that states what they had, so the row never claims output it no longer holds.
    let first = output_of(&loaded.messages[0]);
    assert!(first.starts_with(TRIMMED_TOOL_OUTPUT_PREFIX), "oldest row says it was trimmed: {first}");
    assert_eq!(first, trimmed_tool_output_marker(512 * 1024));
    assert!(rep.messages_trimmed >= 1);

    // Idempotent: a second pass has nothing to do.
    assert!(store.trim_tool_output(sid, 4 * 1024 * 1024, 5).expect("trim").is_none());
}

#[test]
fn a_log_under_budget_is_left_alone() {
    let t = tempfile::tempdir().unwrap();
    let store = FileStore::new(t.path()).unwrap();
    let sid = "ses_small";
    store.save_meta(&reev_agent_core::SessionMeta {
        session_id: sid.into(),
        title: "small".into(),
        cwd: "/w".into(),
        model: None,
        model_selection: None,
        workspace: None,
        thought_level: None,
        mode: reev_agent_core::Mode::Build,
        created_at: 1,
        updated_at: 2,
        message_count: 0,
        turn_count: 0,
        usage: Default::default(),
        parent_session_id: None,
        kind: None,
        workflow_actor: false,
        system_suffix: None,
        system_override: None,
        title_is_auto: false,
        pinned: false,
        archived: false,
        todos: vec![],
        plan_enabled: false,
        background_tasks: vec![],
        followup_mode: String::new(),
        auto_drain_off: false,
        goal: None,
        goal_iterations: 0,
        feedback: Default::default(),
        discarded_contexts: vec![],
        highspeed_metrics: Default::default(),
        intents: Default::default(),
        pending_switch: None,
        switch_seq: 0,
        applied_switch_client_ids: vec![],
        next_seq: 0,
    })
    .expect("meta");
    store.append_message(sid, &tool_msg("m0", 1024)).expect("append");
    assert!(store.trim_tool_output(sid, 4 * 1024 * 1024, 5).expect("trim").is_none());
    let loaded = store.load(sid).expect("load").expect("session");
    assert_eq!(output_of(&loaded.messages[0]).len(), 1024, "nothing was touched");
}
