//! Engine events reach the v4 conversation publisher (streaming rows, pending interactions, phase).
use reev_agent_core::testing::{FakeTools, ScriptedModel};
use reev_agent_core::*;
use reev_hub::{build_registry_with_agent, Bootstrap};
use reev_protocol::hub::{Hub, HubConfig};
use reev_protocol::ws::ServerConfig;
use reev_services::cipher::Cipher;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn boot(steps: Vec<Vec<ModelEvent>>) -> (Hub, Engine, tempfile::TempDir) {
    let t = tempfile::tempdir().unwrap();
    let model = Arc::new(ScriptedModel::new(steps));
    let store = Arc::new(FileStore::new(t.path().join("sessions")).unwrap());
    let engine = Engine::new(EngineConfig::new(store, model, Arc::new(FakeTools)));
    let reg = build_registry_with_agent(
        Bootstrap { home: t.path().join("home"), data_dir: t.path().join("data"), cipher: Cipher::from_secret("s"), oauth_adapters: vec![], runtime: None, agent: None, search: None },
        Arc::new(InProcessClient::new(engine.clone())),
    );
    let server = ServerConfig {
        token: Arc::new("t".into()),
        allowed_origins: vec![],
        allow_missing_origin: true,
        allowed_hosts: vec![],
        host_caps: reev_protocol::handshake::HelloMessage::mobile_default_capabilities(),
        auth_rate: None,
    };
    let mut cfg = HubConfig::new(server);
    cfg.services = reg;
    let cfg = cfg.with_engine_executor();
    (Hub::new(cfg), engine, t)
}
fn call(h: &Hub, m: &str, p: Value) -> Value {
    h.config().services.dispatch(&format!("host/zcode-session/{m}"), p).unwrap().unwrap()
}
fn until(f: impl Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn turn_streams_into_conversation_rows() {
    let (h, engine, _t) = boot(vec![
        vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "echo".into(), input: json!({"a": 1}) })],
        vec![ModelEvent::Text("done".into())],
    ]);
    let c = call(&h, "createSession", json!({"workspacePath": "/w", "mode": "build"}));
    let id = c["projection"]["sessionId"].as_str().or_else(|| c["session"]["sessionId"].as_str()).unwrap().to_string();
    call(&h, "sendMessage", json!({"sessionId": id, "text": "hello"}));
    assert!(engine.wait_idle(&id, Duration::from_secs(5)));
    assert!(until(|| h.with_session(&id, |p| p.snapshot().state["control"]["phase"] == "completedSuccess" && p.rows().len() >= 3).unwrap_or(false)));
    let rows: Vec<Value> = h.with_session(&id, |p| p.rows().iter().map(|r| serde_json::to_value(r).unwrap()).collect()).unwrap();
    let kinds: Vec<&str> = rows.iter().map(|r| r["kind"].as_str().unwrap()).collect();
    // turn.started opens the turn with a turnHeader row, so every row below it shifted by one.
    assert_eq!(kinds, ["turnHeader", "userInput", "toolCall", "assistantText"], "{rows:?}");
    assert_eq!(rows[1]["text"], "hello");
    assert_eq!(rows[2]["status"], "success");
    assert_eq!(rows[3]["text"], "done");
}

#[test]
fn permission_request_shows_in_pending_interactions() {
    let (h, engine, _t) = boot(vec![
        vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "write".into(), input: json!({}) })],
        vec![ModelEvent::Text("ok".into())],
    ]);
    let c = call(&h, "createSession", json!({"workspacePath": "/w"}));
    let id = c["projection"]["sessionId"].as_str().or_else(|| c["session"]["sessionId"].as_str()).unwrap().to_string();
    call(&h, "sendMessage", json!({"sessionId": id, "text": "w"}));
    assert!(until(|| h.with_session(&id, |p| p.snapshot().state["pendingInteractions"].as_array().is_some_and(|a| a.len() == 1)).unwrap_or(false)));
    let rid = h.with_session(&id, |p| p.snapshot().state["pendingInteractions"][0]["interactionId"].clone()).unwrap();
    call(&h, "resolveInteraction", json!({"requestId": rid, "answer": {"optionId": "allow_once"}}));
    assert!(engine.wait_idle(&id, Duration::from_secs(5)));
    assert!(until(|| h.with_session(&id, |p| p.snapshot().state["pendingInteractions"] == json!([]) && p.snapshot().state["control"]["phase"] == "completedSuccess").unwrap_or(false)));
}

#[test]
fn v4_commands_drive_the_engine() {
    use reev_protocol::command::parse_command_envelope;
    use reev_protocol::command::AckStatus;
    use reev_protocol::publisher::{ConversationPublisher, PublisherOptions, SessionSeed};
    let (h, engine, _t) = boot(vec![
        vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "write".into(), input: json!({}) })],
        vec![ModelEvent::Text("ok".into())],
    ]);
    let c = call(&h, "createSession", json!({"workspacePath": "/w"}));
    let id = c["projection"]["sessionId"].as_str().or_else(|| c["session"]["sessionId"].as_str()).unwrap().to_string();
    let pubr = ConversationPublisher::new(SessionSeed::empty(&id), "e1".into(), PublisherOptions::default());
    let run = |kind: &str, payload: Value| {
        let env = parse_command_envelope(&json!({"commandId": format!("c-{kind}"), "clientId": "cl", "sessionId": id, "type": kind, "payload": payload, "issuedAt": 1})).unwrap();
        h.config().executor.execute(&env, &pubr)
    };
    assert_eq!(run("sendText", json!({"text": "go"})).status, AckStatus::Accepted);
    assert!(until(|| h.with_session(&id, |p| p.snapshot().state["pendingInteractions"].as_array().is_some_and(|a| a.len() == 1)).unwrap_or(false)));
    let iid = h.with_session(&id, |p| p.snapshot().state["pendingInteractions"][0]["interactionId"].clone()).unwrap();
    assert_eq!(run("resolveInteraction", json!({"interactionId": iid, "answer": {"optionId": "deny"}})).status, AckStatus::Accepted);
    assert!(engine.wait_idle(&id, Duration::from_secs(5)));
    let bad = run("resolveInteraction", json!({"interactionId": "nope", "answer": {"optionId": "deny"}}));
    assert_eq!(bad.status, AckStatus::Failed);
    assert_eq!(run("stop", json!({})).status, AckStatus::Accepted);
    assert_eq!(run("sendText", json!({})).status, AckStatus::Failed);
}

#[test]
fn cancel_background_task_is_wired() {
    use reev_protocol::command::{parse_command_envelope, AckStatus};
    use reev_protocol::publisher::{ConversationPublisher, PublisherOptions, SessionSeed};
    let (h, _engine, _t) = boot(vec![]);
    let c = call(&h, "createSession", json!({"workspacePath": "/w"}));
    let id = c["projection"]["sessionId"].as_str().or_else(|| c["session"]["sessionId"].as_str()).unwrap().to_string();
    assert!(c["projection"]["backgroundJobs"].is_array());
    let svc = |p: Value| h.config().services.dispatch("host/zcode-session/cancelBackgroundTask", p).unwrap();
    assert!(svc(json!({"sessionId": id})).is_err(), "taskId required");
    assert!(svc(json!({"sessionId": id, "taskId": "nope"})).is_err(), "unknown task");
    let pubr = ConversationPublisher::new(SessionSeed::empty(&id), "e1".into(), PublisherOptions::default());
    let env = parse_command_envelope(&json!({"commandId": "c1", "clientId": "cl", "sessionId": id, "type": "cancelBackgroundWork", "payload": {"workId": "nope"}, "issuedAt": 1})).unwrap();
    assert_eq!(h.config().executor.execute(&env, &pubr).status, AckStatus::Failed);
}

#[test]
fn stop_marks_turn_interrupted_and_sessions_stay_separate() {
    let (h, engine, _t) = boot(vec![
        vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "slow".into(), input: json!({}) })],
        vec![ModelEvent::Text("b".into())],
    ]);
    let mk = || {
        let c = call(&h, "createSession", json!({"workspacePath": "/w"}));
        c["projection"]["sessionId"].as_str().or_else(|| c["session"]["sessionId"].as_str()).unwrap().to_string()
    };
    let (a, b) = (mk(), mk());
    call(&h, "sendMessage", json!({"sessionId": a, "text": "go"}));
    assert!(until(|| h.with_session(&a, |p| p.snapshot().state["control"]["phase"] == "running").unwrap_or(false)));
    call(&h, "stopSession", json!({"sessionId": a}));
    assert!(engine.wait_idle(&a, Duration::from_secs(5)));
    assert!(until(|| h.with_session(&a, |p| {
        let ph = &p.snapshot().state["control"]["phase"];
        ph == "completedInterrupted" || ph == "completedSuccess"
    }).unwrap_or(false)));
    // no streaming row is left in "streaming" state
    let open = h.with_session(&a, |p| p.rows().iter().filter(|r| r.rest.get("state").is_some_and(|s| s == "streaming")).count()).unwrap();
    assert_eq!(open, 0);
    // the other session never received rows
    assert!(h.with_session(&b, |p| p.rows().is_empty()).unwrap_or(true));
}

#[test]
fn engine_executor_command_arms() {
    use reev_protocol::command::{parse_command_envelope, AckStatus};
    use reev_protocol::publisher::{ConversationPublisher, PublisherOptions, SessionSeed};
    let (h, _engine, _t) = boot(vec![vec![ModelEvent::Text("a".into())]]);
    let c = call(&h, "createSession", json!({"workspacePath": "/w"}));
    let id = c["projection"]["sessionId"].as_str().or_else(|| c["session"]["sessionId"].as_str()).unwrap().to_string();
    let pubr = ConversationPublisher::new(SessionSeed::empty(&id), "e1".into(), PublisherOptions::default());
    let run = |kind: &str, payload: Value| {
        let env = parse_command_envelope(&json!({"commandId": format!("c-{kind}-{payload}"), "clientId": "cl", "sessionId": id, "type": kind, "payload": payload, "issuedAt": 1, "baseRevision": 0, "baseLogEpoch": "e1"})).unwrap();
        h.config().executor.execute(&env, &pubr)
    };
    for m in ["default", "build", "edit", "plan", "yolo", "guarded", "twop"] {
        assert_eq!(run("switchCollaborationMode", json!({"mode": m})).status, AckStatus::Accepted, "{m}");
    }
    let bad = run("switchCollaborationMode", json!({"mode": "bogus"}));
    assert_eq!(bad.status, AckStatus::Failed);
    assert_eq!(bad.reason_code.as_deref(), Some("proto.invalidPayload"));
    assert_eq!(run("renameSession", json!({"title": "New title"})).status, AckStatus::Accepted);
    assert_eq!(run("setFollowupMode", json!({"mode": "guide"})).status, AckStatus::Accepted);
    assert_eq!(run("setAutoDrain", json!({"autoDrain": true})).status, AckStatus::Accepted);
    assert_eq!(run("deleteQueueItem", json!({"queueItemId": "nope"})).status, AckStatus::Failed);
    // unsupported commands fail loudly, never silently
    let r = run("startSavedWorkflow", json!({}));
    assert_eq!(r.status, AckStatus::Failed);
    assert_eq!(r.reason_code.as_deref(), Some("fault.service.notSupported"));
    assert!(r.message.is_some());
    assert_eq!(run("deleteSession", json!({})).status, AckStatus::Accepted);
}

#[test]
fn create_session_command_without_session_id() {
    use reev_protocol::command::{parse_command_envelope, AckStatus};
    let (h, _engine, _t) = boot(vec![]);
    // An adoptable id (ses_/sess_ prefix + safe charset) is taken as-is and echoed.
    let env = parse_command_envelope(&json!({"commandId": "c1", "clientId": "cl", "sessionId": null, "type": "createSession", "payload": {"workspaceId": "/w", "sessionId": "sess_new-1"}, "issuedAt": 1})).unwrap();
    let r = h.config().executor.execute_detached(&env);
    assert_eq!(r.status, AckStatus::Accepted, "{:?}", r.message);
    assert_eq!(r.result.unwrap()["sessionId"], "sess_new-1");
    assert!(h.config().services.dispatch("host/zcode-session/readSession", json!({"sessionId": "sess_new-1"})).unwrap().is_ok());
    // A non-adoptable id is created under a fresh engine id with an alias: the ack reports
    // the real id, and reads by the requested id still resolve through the alias.
    let env = parse_command_envelope(&json!({"commandId": "c1a", "clientId": "cl", "sessionId": null, "type": "createSession", "payload": {"workspaceId": "/w", "sessionId": "new-1"}, "issuedAt": 1})).unwrap();
    let r = h.config().executor.execute_detached(&env);
    assert_eq!(r.status, AckStatus::Accepted, "{:?}", r.message);
    let real = r.result.unwrap()["sessionId"].as_str().unwrap().to_string();
    assert!(real.starts_with("ses_"), "{real}");
    assert!(h.config().services.dispatch("host/zcode-session/readSession", json!({"sessionId": "new-1"})).unwrap().is_ok());
    let env = parse_command_envelope(&json!({"commandId": "c2", "clientId": "cl", "sessionId": null, "type": "createSession", "payload": {}, "issuedAt": 1})).unwrap();
    assert_eq!(h.config().executor.execute_detached(&env).status, AckStatus::Failed);
}

#[test]
fn engine_turn_upserts_sessions_index() {
    let (h, engine, _t) = boot(vec![vec![ModelEvent::Text("done".into())]]);
    let c = call(&h, "createSession", json!({"workspacePath": "/w"}));
    let id = c["projection"]["sessionId"].as_str().or_else(|| c["session"]["sessionId"].as_str()).unwrap().to_string();
    call(&h, "sendMessage", json!({"sessionId": id, "text": "hi"}));
    assert!(engine.wait_idle(&id, Duration::from_secs(5)));
    assert!(until(|| h.with_index("/w", |p| p.seq()).unwrap_or(0) > 0), "index upserted for the session workspace");
}

#[test]
fn send_text_admission_delivery_and_held_queue() {
    use reev_protocol::command::{parse_command_envelope, AckStatus};
    use reev_protocol::publisher::{ConversationPublisher, PublisherOptions, SessionSeed};
    let (h, engine, _t) = boot(vec![
        vec![ModelEvent::Text("with attachment".into())],
        vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "slow".into(), input: json!({}) })],
        vec![ModelEvent::Text("one".into())],
        vec![ModelEvent::Text("two".into())],
        vec![ModelEvent::Text("three".into())],
    ]);
    let c = call(&h, "createSession", json!({"workspacePath": "/w"}));
    let id = c["projection"]["sessionId"].as_str().or_else(|| c["session"]["sessionId"].as_str()).unwrap().to_string();
    let pubr = ConversationPublisher::new(SessionSeed::empty(&id), "e1".into(), PublisherOptions::default());
    let n = std::sync::atomic::AtomicUsize::new(0);
    let run = |kind: &str, payload: Value| {
        let k = n.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let env = parse_command_envelope(&json!({"commandId": format!("c{k}"), "clientId": "cl", "sessionId": id, "type": kind, "payload": payload, "issuedAt": 1, "baseRevision": 0, "baseLogEpoch": "e1"})).unwrap();
        h.config().executor.execute(&env, &pubr)
    };
    // empty input is refused loudly; attachments are forwarded to the engine
    let r = run("sendText", json!({"text": "  "}));
    assert_eq!((r.status, r.reason_code.as_deref()), (AckStatus::Failed, Some("proto.invalidPayload")));
    let r = run("sendText", json!({"text": "x", "attachments": [{"attachmentId": "a"}]}));
    assert_eq!(r.status, AckStatus::Accepted, "{:?}", r.message);
    assert!(engine.wait_idle(&id, Duration::from_secs(10)));
    // idle: starts now, ack carries inputAccepted
    let r = run("sendText", json!({"text": "go", "mode": "plan"}));
    assert_eq!(r.status, AckStatus::Accepted);
    let res = r.result.unwrap();
    assert_eq!((res["type"].as_str(), res["delivery"].as_str()), (Some("inputAccepted"), Some("startNow")));
    assert!(res["inputId"].as_str().is_some_and(|s| !s.is_empty()));
    assert!(until(|| h.with_session(&id, |p| p.snapshot().state["control"]["phase"] == "running").unwrap_or(false)));
    // running: queued
    let r = run("sendText", json!({"text": "second"}));
    let res = r.result.unwrap();
    assert_eq!(res["delivery"], "queue", "{res} {:?}", call(&h, "readSession", json!({"sessionId": id}))["session"]["status"]);
    let qid = res["inputId"].as_str().unwrap().to_string();
    let q = call(&h, "queueList", json!({"sessionId": id}));
    assert_eq!(q["items"].as_array().unwrap().len(), 1);
    // reorder with beforeQueueItemId null keeps/moves the item to the end
    let r = run("sendText", json!({"text": "third"}));
    let qid3 = r.result.unwrap()["inputId"].as_str().unwrap().to_string();
    assert_eq!(run("reorderQueueItem", json!({"queueItemId": qid, "beforeQueueItemId": null})).status, AckStatus::Accepted);
    let ids = |v: Value| -> Vec<String> { v["items"].as_array().unwrap().iter().map(|i| i["queueItemId"].as_str().unwrap().to_string()).collect() };
    assert_eq!(ids(call(&h, "queueList", json!({"sessionId": id}))), [qid3.clone(), qid.clone()]);
    // held choice: idle + queue>0 + autoDrain off needs a disposition
    assert_eq!(run("setFollowupMode", json!({"mode": "queue"})).status, AckStatus::Accepted);
    assert_eq!(run("setAutoDrain", json!({"autoDrain": false})).status, AckStatus::Accepted);
    assert!(engine.wait_idle(&id, Duration::from_secs(10)));
    let left = ids(call(&h, "queueList", json!({"sessionId": id})));
    assert!(!left.is_empty(), "auto-drain off keeps the queue");
    let r = run("sendText", json!({"text": "after"}));
    assert_eq!(r.reason_code.as_deref(), Some("heldQueueDispositionRequired"));
    let r = run("sendText", json!({"text": "after", "heldQueueDisposition": "keepQueueAndSend", "expectedHeldQueueItemIds": ["stale"]}));
    assert_eq!(r.reason_code.as_deref(), Some("guard.heldQueueConfirmationStale"));
    let r = run("sendText", json!({"text": "after", "heldQueueDisposition": "clearQueueAndSend", "expectedHeldQueueItemIds": left}));
    assert_eq!(r.status, AckStatus::Accepted, "{:?}", r.message);
    assert!(until(|| ids(call(&h, "queueList", json!({"sessionId": id}))).iter().all(|q| !left.contains(q))), "old queue items cleared");
    assert!(engine.wait_idle(&id, Duration::from_secs(10)));
}

#[test]
fn create_session_carries_mode_and_plan_flag() {
    use reev_protocol::command::{parse_command_envelope, AckStatus};
    let (h, _engine, _t) = boot(vec![]);
    let env = parse_command_envelope(&json!({"commandId": "c1", "clientId": "cl", "sessionId": null, "type": "createSession",
        "payload": {"workspaceId": "/w", "sessionId": "s-new", "config": {"mode": "yolo"}}, "issuedAt": 1})).unwrap();
    let r = h.config().executor.execute_detached(&env);
    assert_eq!(r.status, AckStatus::Accepted, "{:?}", r.message);
    let read = call(&h, "readSession", json!({"sessionId": "s-new"}));
    assert_eq!(read["session"]["mode"], "yolo", "{read}");
}

#[test]
fn fork_assistant_and_row_targets_resolve_to_messages() {
    use reev_protocol::command::{parse_command_envelope, AckStatus};
    use reev_protocol::frame::RowKind;
    use reev_protocol::publisher::{ConversationPublisher, PublisherOptions, SessionSeed};
    let (h, engine, _t) = boot(vec![
        vec![ModelEvent::Text("first answer".into())],
        vec![ModelEvent::Text("second answer".into())],
    ]);
    let c = call(&h, "createSession", json!({"workspacePath": "/w"}));
    let id = c["projection"]["sessionId"].as_str().or_else(|| c["session"]["sessionId"].as_str()).unwrap().to_string();
    for t in ["one", "two"] {
        call(&h, "sendMessage", json!({"sessionId": id, "text": t}));
        assert!(engine.wait_idle(&id, Duration::from_secs(5)));
        assert!(until(|| h.with_session(&id, |p| p.snapshot().state["control"]["phase"] != "running" && p.rows().iter().any(|r| r.kind == RowKind::AssistantText && r.rest.get("text").and_then(|x| x.as_str()) == Some(if t == "one" { "first answer" } else { "second answer" }))).unwrap_or(false)));
    }
    let rows = h.with_session(&id, |p| p.rows().to_vec()).unwrap();
    let mut seed = SessionSeed::empty(&id);
    seed.rows = rows.clone();
    let pubr = ConversationPublisher::new(seed, "e1".into(), PublisherOptions::default());
    let run = |kind: &str, row: u64, payload_extra: Value| {
        let mut payload = json!({"target": {"rowId": row, "entityId": format!("e{row}")}});
        for (k, v) in payload_extra.as_object().unwrap() {
            payload[k] = v.clone();
        }
        let env = parse_command_envelope(&json!({"commandId": format!("c-{kind}-{row}"), "clientId": "cl", "sessionId": id, "type": kind, "payload": payload, "issuedAt": 1, "baseRevision": 0, "baseLogEpoch": "e1"})).unwrap();
        h.config().executor.execute(&env, &pubr)
    };
    let asst: Vec<u64> = rows.iter().filter(|r| r.kind == RowKind::AssistantText).map(|r| r.row_id).collect();
    let users: Vec<u64> = rows.iter().filter(|r| r.kind == RowKind::UserInput).map(|r| r.row_id).collect();
    assert_eq!((asst.len(), users.len()), (2, 2));
    // a user row is refused for forkAssistant
    assert_eq!(run("forkAssistant", users[0], json!({})).reason_code.as_deref(), Some("guard.forkAssistantOnly"));
    // an old user row cannot be edited (latest query only)
    assert_eq!(run("editUserQuery", users[0], json!({"newText": "x"})).reason_code.as_deref(), Some("guard.latestQueryEditOnly"));
    // fork at the first answer copies two messages
    let r = run("forkAssistant", asst[0], json!({}));
    assert_eq!(r.status, AckStatus::Accepted, "{:?} {:?}", r.reason_code, r.message);
    let res = r.result.unwrap();
    assert_eq!(res["type"], "forkAssistant");
    let child = res["sessionId"].as_str().unwrap();
    let msgs = call(&h, "readSessionMessages", json!({"sessionId": child}));
    let n = msgs.as_array().map(|a| a.len()).or_else(|| msgs["messages"].as_array().map(|a| a.len())).unwrap();
    assert_eq!(n, 2, "child holds the first turn only: {msgs}");
    // highspeed metrics land on a user row only; bad numbers are refused
    let hs = json!({"regularTps": 40.0, "outputTokens": 120, "durationMs": 3000.0, "highspeedTps": 90.0, "savedDurationMs": 1500.0});
    assert_eq!(run("setHighspeedMetrics", users[1], hs.clone()).status, AckStatus::Accepted);
    assert_ne!(run("setHighspeedMetrics", asst[1], hs.clone()).status, AckStatus::Accepted);
    let mut bad = hs.clone();
    bad["regularTps"] = json!(0);
    assert_ne!(run("setHighspeedMetrics", users[1], bad).status, AckStatus::Accepted);
    // This assertion used to require Accepted, and that is what pinned the defect in place: the
    // handler answered accepted with an empty vec and read nothing, so a snooze that paused no
    // countdown was reported as a success. "i1" is not a waiting question, so the honest answer is a
    // refusal that says so - and the state still rides the ack for whatever is drawing it.
    let sn = run("snoozeInteractionAutoResolution", users[1], json!({"interactionId": "i1"}));
    assert_ne!(sn.status, AckStatus::Accepted, "a prompt that is not waiting cannot be snoozed");
    assert_eq!(sn.reason_code.as_deref(), Some("fault.session.interactionNotSnoozable"));
    assert_eq!(sn.result.as_ref().and_then(|v| v.get("snoozed")).and_then(|v| v.as_bool()), Some(false));
    // unknown row
    assert_eq!(run("forkAssistant", 9999, json!({})).reason_code.as_deref(), Some("fault.command.executionFailed"));
}

#[test]
fn apply_file_rewind_restores_files_from_the_target_turn_on() {
    use reev_protocol::command::{parse_command_envelope, AckStatus};
    use reev_protocol::frame::RowKind;
    use reev_protocol::publisher::{ConversationPublisher, PublisherOptions, SessionSeed};
    use reev_snapshots::{Config, SnapshotRequest, SnapshotStore};
    let (h, engine, t) = boot(vec![vec![ModelEvent::Text("a".into())], vec![ModelEvent::Text("b".into())]]);
    let root = t.path().join("ws");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("f.txt"), "v0\n").unwrap();
    let mut store = SnapshotStore::open(&t.path().join("snaps"), Config::default()).unwrap();
    let c = call(&h, "createSession", json!({"workspacePath": "/w"}));
    let id = c["projection"]["sessionId"].as_str().or_else(|| c["session"]["sessionId"].as_str()).unwrap().to_string();
    for (i, txt) in ["one", "two"].iter().enumerate() {
        call(&h, "sendMessage", json!({"sessionId": id, "text": txt}));
        assert!(engine.wait_idle(&id, Duration::from_secs(5)));
        assert!(until(|| h.with_session(&id, |p| p.rows().iter().filter(|r| r.kind == RowKind::AssistantText).count() > i && p.snapshot().state["control"]["phase"] != "running").unwrap_or(false)));
    }
    let rows = h.with_session(&id, |p| p.rows().to_vec()).unwrap();
    let users: Vec<_> = rows.iter().filter(|r| r.kind == RowKind::UserInput).collect();
    let turn = |i: usize| users[i].rest["turnId"].as_str().unwrap().to_string();
    assert_ne!(turn(0), turn(1));
    // each turn's "tool" edits f.txt: snapshot first, write, record after
    let f = [std::path::PathBuf::from("f.txt")];
    for (i, body) in ["v1\n", "v2\n"].iter().enumerate() {
        let tid = turn(i);
        store.snapshot_before_edit(&SnapshotRequest { session_id: &id, turn_id: &tid, workspace_root: &root, paths: &f, label: None }).unwrap();
        std::fs::write(root.join("f.txt"), body).unwrap();
        store.record_after_edit(&id, &tid, &root, &f).unwrap();
    }
    engine.set_file_rewinder(Arc::new(reev_hub::rewind::SnapshotRewinder::new(store)));
    let mut seed = SessionSeed::empty(&id);
    seed.rows = rows.clone();
    let pubr = ConversationPublisher::new(seed, "e1".into(), PublisherOptions::default());
    let run = |row: u64, n: u32| {
        let env = parse_command_envelope(&json!({"commandId": format!("rw{n}"), "clientId": "cl", "sessionId": id, "type": "applyFileRewind", "payload": {"target": {"rowId": row, "entityId": "x"}}, "issuedAt": 1, "baseRevision": 0, "baseLogEpoch": "e1"})).unwrap();
        h.config().executor.execute(&env, &pubr)
    };
    // an external edit after the agent makes the rewind unsafe and nothing is written
    std::fs::write(root.join("f.txt"), "user edit\n").unwrap();
    let r = run(users[1].row_id, 1);
    assert_eq!(r.status, AckStatus::Accepted);
    let res = r.result.unwrap();
    assert_eq!(res["applied"], false, "{res}");
    assert_eq!(res["preview"]["unsafeFiles"][0]["reason"], "external_modified");
    assert_eq!(std::fs::read_to_string(root.join("f.txt")).unwrap(), "user edit\n");
    // back to the agent's state: rewinding the second turn restores v1, the first turn restores v0
    std::fs::write(root.join("f.txt"), "v2\n").unwrap();
    let res = run(users[1].row_id, 2).result.unwrap();
    assert_eq!(res["applied"], true, "{res}");
    assert_eq!(std::fs::read_to_string(root.join("f.txt")).unwrap(), "v1\n");
    std::fs::write(root.join("f.txt"), "v2\n").unwrap();
    let res = run(users[0].row_id, 3).result.unwrap();
    assert_eq!(res["applied"], true, "{res}");
    assert_eq!(std::fs::read_to_string(root.join("f.txt")).unwrap(), "v0\n");
}

/// Device QA (qa-only-6ee99d2): a follow-up typed into a live session after a turn that made three tool
/// calls vanished - no user row, no reply, no error, and the composer cleared. This drives the same v4
/// command path the app uses and asserts the follow-up starts its own turn.
#[test]
fn follow_up_after_a_tool_call_turn_starts_a_new_turn() {
    use reev_protocol::command::{parse_command_envelope, AckStatus};
    use reev_protocol::publisher::{ConversationPublisher, PublisherOptions, SessionSeed};
    let (h, engine, _t) = boot(vec![
        vec![
            ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "echo".into(), input: json!({"n": 1}) }),
            ModelEvent::ToolCall(ToolCall { id: "c2".into(), name: "echo".into(), input: json!({"n": 2}) }),
            ModelEvent::ToolCall(ToolCall { id: "c3".into(), name: "echo".into(), input: json!({"n": 3}) }),
        ],
        vec![ModelEvent::Text("first done".into())],
        vec![ModelEvent::Text("second done".into())],
    ]);
    let c = call(&h, "createSession", json!({"workspacePath": "/w"}));
    let id = c["projection"]["sessionId"].as_str().or_else(|| c["session"]["sessionId"].as_str()).unwrap().to_string();
    let pubr = ConversationPublisher::new(SessionSeed::empty(&id), "e1".into(), PublisherOptions::default());
    let run = |kind: &str, payload: Value| {
        let tag = payload["text"].as_str().unwrap_or("").to_string();
        let env = parse_command_envelope(&json!({"commandId": format!("c-{kind}-{tag}"), "clientId": "cl", "sessionId": id, "type": kind, "payload": payload, "issuedAt": 1})).unwrap();
        h.config().executor.execute(&env, &pubr)
    };
    assert_eq!(run("sendText", json!({"text": "first", "inputOrigin": "mobile"})).status, AckStatus::Accepted);
    assert!(engine.wait_idle(&id, Duration::from_secs(5)));
    assert!(until(|| h.with_session(&id, |p| p.snapshot().state["control"]["phase"] == "completedSuccess").unwrap_or(false)));
    let q = call(&h, "queueList", json!({"sessionId": id}));
    assert_eq!(q["running"], json!(false), "turn finished but the session still says running: {q}");
    assert_eq!(q["items"], json!([]), "{q}");
    let ack = run("sendText", json!({"text": "follow-up", "inputOrigin": "mobile"}));
    assert_eq!(ack.status, AckStatus::Accepted, "{:?}", ack.message);
    assert!(engine.wait_idle(&id, Duration::from_secs(5)));
    assert!(until(|| h.with_session(&id, |p| p.rows().len() >= 6).unwrap_or(false)));
    let rows: Vec<Value> = h.with_session(&id, |p| p.rows().iter().map(|r| serde_json::to_value(r).unwrap()).collect()).unwrap();
    let users: Vec<&str> = rows.iter().filter(|r| r["kind"] == json!("userInput")).map(|r| r["text"].as_str().unwrap_or("")).collect();
    assert_eq!(users, ["first", "follow-up"], "{rows:?}");
    // The shell settles an accepted send by this key on the row; without it the composer's watchdog fires.
    let cmds: Vec<&str> = rows.iter().filter(|r| r["kind"] == json!("userInput")).map(|r| r["sourceCommandId"].as_str().unwrap_or("")).collect();
    assert_eq!(cmds, ["c-sendText-first", "c-sendText-follow-up"], "{rows:?}");
    assert!(rows.iter().any(|r| r["kind"] == json!("assistantText") && r["text"] == json!("second done")), "{rows:?}");
}

/// Same follow-up check when the three tool calls arrive in three separate model steps (what a real turn
/// looks like), so the steering/drain path between steps is exercised too.
#[test]
fn follow_up_after_separate_tool_steps_starts_a_new_turn() {
    use reev_protocol::command::{parse_command_envelope, AckStatus};
    use reev_protocol::publisher::{ConversationPublisher, PublisherOptions, SessionSeed};
    let (h, engine, _t) = boot(vec![
        vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "echo".into(), input: json!({"n": 1}) })],
        vec![ModelEvent::ToolCall(ToolCall { id: "c2".into(), name: "echo".into(), input: json!({"n": 2}) })],
        vec![ModelEvent::ToolCall(ToolCall { id: "c3".into(), name: "echo".into(), input: json!({"n": 3}) })],
        vec![ModelEvent::Text("first done".into())],
        vec![ModelEvent::Text("second done".into())],
    ]);
    let c = call(&h, "createSession", json!({"workspacePath": "/w"}));
    let id = c["projection"]["sessionId"].as_str().or_else(|| c["session"]["sessionId"].as_str()).unwrap().to_string();
    let pubr = ConversationPublisher::new(SessionSeed::empty(&id), "e1".into(), PublisherOptions::default());
    let run = |kind: &str, payload: Value| {
        let tag = payload["text"].as_str().unwrap_or("").to_string();
        let env = parse_command_envelope(&json!({"commandId": format!("c-{kind}-{tag}"), "clientId": "cl", "sessionId": id, "type": kind, "payload": payload, "issuedAt": 1})).unwrap();
        h.config().executor.execute(&env, &pubr)
    };
    assert_eq!(run("sendText", json!({"text": "first", "inputOrigin": "mobile"})).status, AckStatus::Accepted);
    assert!(engine.wait_idle(&id, Duration::from_secs(5)));
    assert!(until(|| h.with_session(&id, |p| p.snapshot().state["control"]["phase"] == "completedSuccess").unwrap_or(false)));
    let ack = run("sendText", json!({"text": "follow-up", "inputOrigin": "mobile"}));
    assert_eq!(ack.status, AckStatus::Accepted, "{:?}", ack.message);
    assert!(engine.wait_idle(&id, Duration::from_secs(5)));
    assert!(until(|| h.with_session(&id, |p| p.rows().len() >= 6).unwrap_or(false)));
    let rows: Vec<Value> = h.with_session(&id, |p| p.rows().iter().map(|r| serde_json::to_value(r).unwrap()).collect()).unwrap();
    let users: Vec<&str> = rows.iter().filter(|r| r["kind"] == json!("userInput")).map(|r| r["text"].as_str().unwrap_or("")).collect();
    assert_eq!(users, ["first", "follow-up"], "{rows:?}");
    assert!(rows.iter().any(|r| r["kind"] == json!("assistantText") && r["text"] == json!("second done")), "{rows:?}");
}

/// The QA turn went through approvals ("always allow in this session"), which is the other state a turn can
/// leave behind. Same follow-up assertion after an allow-session approval mid-turn.
#[test]
fn follow_up_after_an_allow_session_approval_starts_a_new_turn() {
    use reev_protocol::command::{parse_command_envelope, AckStatus};
    use reev_protocol::publisher::{ConversationPublisher, PublisherOptions, SessionSeed};
    let (h, engine, _t) = boot(vec![
        vec![
            ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "write".into(), input: json!({}) }),
            ModelEvent::ToolCall(ToolCall { id: "c2".into(), name: "write".into(), input: json!({}) }),
            ModelEvent::ToolCall(ToolCall { id: "c3".into(), name: "write".into(), input: json!({}) }),
        ],
        vec![ModelEvent::Text("first done".into())],
        vec![ModelEvent::Text("second done".into())],
    ]);
    let c = call(&h, "createSession", json!({"workspacePath": "/w"}));
    let id = c["projection"]["sessionId"].as_str().or_else(|| c["session"]["sessionId"].as_str()).unwrap().to_string();
    let pubr = ConversationPublisher::new(SessionSeed::empty(&id), "e1".into(), PublisherOptions::default());
    let run = |kind: &str, payload: Value| {
        let tag = payload.get("text").or_else(|| payload.get("interactionId")).and_then(Value::as_str).unwrap_or("x").to_string();
        let env = parse_command_envelope(&json!({"commandId": format!("c-{kind}-{tag}"), "clientId": "cl", "sessionId": id, "type": kind, "payload": payload, "issuedAt": 1})).unwrap();
        h.config().executor.execute(&env, &pubr)
    };
    assert_eq!(run("sendText", json!({"text": "first", "inputOrigin": "mobile"})).status, AckStatus::Accepted);
    assert!(until(|| h.with_session(&id, |p| p.snapshot().state["pendingInteractions"].as_array().is_some_and(|a| a.len() == 1)).unwrap_or(false)));
    let iid = h.with_session(&id, |p| p.snapshot().state["pendingInteractions"][0]["interactionId"].clone()).unwrap();
    assert_eq!(run("resolveInteraction", json!({"interactionId": iid, "answer": {"optionId": "allow_session"}})).status, AckStatus::Accepted);
    assert!(engine.wait_idle(&id, Duration::from_secs(5)));
    assert!(until(|| h.with_session(&id, |p| p.snapshot().state["control"]["phase"] == "completedSuccess").unwrap_or(false)));
    let q = call(&h, "queueList", json!({"sessionId": id}));
    assert_eq!(q["running"], json!(false), "still running after the approved turn: {q}");
    let ack = run("sendText", json!({"text": "follow-up", "inputOrigin": "mobile"}));
    assert_eq!(ack.status, AckStatus::Accepted, "{:?}", ack.message);
    assert!(engine.wait_idle(&id, Duration::from_secs(5)));
    assert!(until(|| h.with_session(&id, |p| p.rows().len() >= 6).unwrap_or(false)));
    let rows: Vec<Value> = h.with_session(&id, |p| p.rows().iter().map(|r| serde_json::to_value(r).unwrap()).collect()).unwrap();
    let users: Vec<&str> = rows.iter().filter(|r| r["kind"] == json!("userInput")).map(|r| r["text"].as_str().unwrap_or("")).collect();
    assert_eq!(users, ["first", "follow-up"], "{rows:?}");
    assert!(rows.iter().any(|r| r["kind"] == json!("assistantText") && r["text"] == json!("second done")), "{rows:?}");
}

// One conversation, not two. A child run started by the Agent tool belongs to its parent's conversation:
// the reference marks those kinds auxiliary (packages/shared/src/zcode-protocol-legacy-types.ts:96,
// `isAuxiliarySessionKind`) and keeps them out of the sessions index, opening the child from the parent's
// tool row instead; its sidebar-isolation e2e asserts the child has no row there.
#[test]
fn a_child_run_is_one_conversation_with_its_parent() {
    let (h, engine, _t) = boot(vec![
        vec![ModelEvent::Text("parent".into())],
        vec![ModelEvent::Text("child".into())],
        vec![ModelEvent::Text("again".into())],
    ]);
    let c = call(&h, "createSession", json!({"workspacePath": "/w"}));
    let parent = c["projection"]["sessionId"].as_str().or_else(|| c["session"]["sessionId"].as_str()).unwrap().to_string();
    call(&h, "sendMessage", json!({"sessionId": parent, "text": "hi"}));
    assert!(engine.wait_idle(&parent, Duration::from_secs(5)));
    assert!(until(|| h.with_index("/w", |p| p.snapshot().sessions.iter().any(|s| s.session_id == parent)).unwrap_or(false)), "the parent's conversation is in the index");

    let child = engine.spawn_subagent(&parent, SubagentRequest { description: "d".into(), prompt: "p".into(), agent_type: "general".into(), parent_tool_call_id: String::new() }, false).unwrap().child_session_id;
    assert!(!child.is_empty() && child != parent, "spawned a child {child}");
    assert!(engine.wait_idle(&child, Duration::from_secs(5)));

    // The user opens the child in a side pane and types: an admitted send is what used to put the child in
    // the index. That sync runs off-thread 250ms after the ack, so wait past that pass before reading.
    call(&h, "sendMessage", json!({"sessionId": child, "text": "again"}));
    assert!(engine.wait_idle(&child, Duration::from_secs(5)));
    std::thread::sleep(Duration::from_millis(700));

    let ids: Vec<String> = h.with_index("/w", |p| p.snapshot().sessions.iter().map(|s| s.session_id.clone()).collect()).unwrap_or_default();
    assert_eq!(ids, vec![parent.clone()], "the index holds one conversation: the parent's");

    // ...and the child stays reachable where the reference puts it: under its parent.
    let subs = engine.handle("session/subagents", json!({"sessionId": parent})).unwrap();
    assert!(subs["subagents"].as_array().unwrap().iter().any(|s| s["sessionId"] == json!(child)), "child listed under its parent: {subs}");
}
