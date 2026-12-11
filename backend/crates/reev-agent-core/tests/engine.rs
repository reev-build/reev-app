use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn tc(id: &str, name: &str, input: Value) -> ModelEvent {
    ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input })
}
fn engine_with(steps: Vec<Vec<ModelEvent>>, store: Arc<dyn SessionStore>) -> (Engine, Arc<ScriptedModel>) {
    let m = Arc::new(ScriptedModel::new(steps));
    (Engine::new(EngineConfig::new(store, m.clone(), Arc::new(FakeTools))), m)
}
fn new_session(e: &Engine) -> String {
    e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string()
}
fn kinds(e: &Engine, id: &str) -> Vec<String> {
    e.handle("session/events", json!({"sessionId": id})).unwrap()["events"].as_array().unwrap().iter().map(|x| x["type"].as_str().unwrap().to_string()).collect()
}

#[test]
fn agent_listing_goes_out_once_and_stays() {
    let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("ok".into())], vec![ModelEvent::Text("again".into())]]));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools));
    cfg.agent_listing = Some(Arc::new(|cwd: &str| {
        Some(format!("Available agent types and the tools they have access to:\n- general-purpose: all round work (Tools: *) [{cwd}]"))
    }));
    let e = Engine::new(cfg);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    // it reaches the model, wrapped as a system reminder, and carries the session cwd
    {
        let reqs = m.requests.lock().unwrap();
        let hit = reqs[0].messages.iter().filter(|x| x.text().contains("Available agent types")).collect::<Vec<_>>();
        assert_eq!(hit.len(), 1, "one listing in the first request");
        assert!(hit[0].text().starts_with("<system-reminder>") && hit[0].text().ends_with("</system-reminder>"));
        assert!(hit[0].text().contains("[/w]"), "cwd is passed to the provider: {}", hit[0].text());
    }
    // a second turn does not announce it again
    e.handle("session/send", json!({"sessionId": id, "text": "again"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    {
        let reqs = m.requests.lock().unwrap();
        let last = reqs.last().unwrap();
        assert_eq!(last.messages.iter().filter(|x| x.text().contains("Available agent types")).count(), 1, "still exactly one");
    }
    let msgs = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    let listings = msgs["messages"].as_array().unwrap().iter().filter(|x| x["kind"] == "agentListing").count();
    assert_eq!(listings, 1, "{msgs}");
    // and it is counted as instructions context, not as a user message
    let b = e.context_breakdown(&id).unwrap();
    assert!(b["breakdown"]["memoryInstructions"].as_u64().unwrap() > 0, "{b}");
}

#[test]
fn simple_turn_and_arabic_title() {
    let (e, _) = engine_with(vec![vec![ModelEvent::Text("أهلاً ".into()), ModelEvent::Text("بيك".into()), ModelEvent::Usage(Usage { input_tokens: 5, output_tokens: 2, ..Default::default() })]], Arc::new(MemStore::new()));
    let id = new_session(&e);
    let r = e.handle("session/send", json!({"sessionId": id, "text": "\u{200F}ازيك يا باشا"})).unwrap();
    assert_eq!(r["queued"], false);
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    assert_eq!(m["total"], 2);
    assert_eq!(m["messages"][1]["parts"][0]["text"], "أهلاً بيك");
    let s = e.handle("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(s["session"]["title"], "ازيك يا باشا");
    assert_eq!(s["session"]["usage"]["inputTokens"], 5);
    assert_eq!(s["status"], "idle");
    let k = kinds(&e, &id);
    assert_eq!(k.first().unwrap(), "turn.started");
    assert!(k.contains(&"turn.completed".to_string()));
}

#[test]
fn tool_loop_runs_and_feeds_results_back() {
    let (e, model) = engine_with(vec![vec![tc("c1", "echo", json!({"x": "مرحبا"}))], vec![ModelEvent::Text("done".into())]], Arc::new(MemStore::new()));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let reqs = model.requests.lock().unwrap();
    assert_eq!(reqs.len(), 2);
    let last = reqs[1].messages.last().unwrap();
    assert_eq!(last.role, Role::Tool);
    assert!(matches!(&last.parts[0], Part::ToolResult { output, is_error: false, .. } if output.contains("مرحبا")));
}

#[test]
fn permission_allow_deny_always_and_modes() {
    let steps = vec![
        vec![tc("c1", "write", json!({"p": 1}))],
        vec![tc("c2", "write", json!({"p": 2}))],
        vec![ModelEvent::Text("ok".into())],
    ];
    let (e, _) = engine_with(steps, Arc::new(MemStore::new()));
    let asked = Arc::new(Mutex::new(vec![]));
    let (a2, e2) = (asked.clone(), e.clone());
    // first request: allowAlways, so the second write must not ask again
    e.set_request_handler(Arc::new(move |id, method, params| {
        assert_eq!(method, "interaction/requestPermission");
        a2.lock().unwrap().push(params["toolName"].as_str().unwrap().to_string());
        let e3 = e2.clone();
        std::thread::spawn(move || e3.respond(&id, json!({"decision": "allowAlways"})));
    }));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "w"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(asked.lock().unwrap().len(), 1);
    let k = kinds(&e, &id);
    assert!(k.contains(&"permission.requested".to_string()) && k.contains(&"permission.resolved".to_string()));
    assert_eq!(k.iter().filter(|x| *x == "tool.started").count(), 2);
}

#[test]
fn permission_allow_session_echoed_response_shapes() {
    // Android shell regression: the client echoes back the chosen option's `response`
    // object (no top-level optionId), and "always allow in this session" must still stick.
    // Covered shapes: bare echoed response, and the {"optionId", "response"} wrapper.
    for answer in [
        json!({"decision": "allow", "reason": "Approved for this session", "optionId": "allow_session"}),
        json!({"optionId": "allow_session", "response": {"decision": "allow", "reason": "Approved for this session", "optionId": "allow_session"}}),
        json!({"optionId": "allow_session"}),
    ] {
        let steps = vec![
            vec![tc("c1", "write", json!({"p": 1}))],
            vec![tc("c2", "write", json!({"p": 2}))],
            vec![ModelEvent::Text("ok".into())],
        ];
        let (e, _) = engine_with(steps, Arc::new(MemStore::new()));
        let asked = Arc::new(Mutex::new(0usize));
        let (a2, e2) = (asked.clone(), e.clone());
        let reply = answer.clone();
        e.set_request_handler(Arc::new(move |id, method, params| {
            assert_eq!(method, "interaction/requestPermission");
            // every option's response must carry its optionId so an echoing client preserves the scope
            for opt in params["options"].as_array().unwrap() {
                assert_eq!(opt["response"]["optionId"], opt["optionId"]);
            }
            *a2.lock().unwrap() += 1;
            let e3 = e2.clone();
            let reply = reply.clone();
            std::thread::spawn(move || e3.respond(&id, reply));
        }));
        let id = new_session(&e);
        e.handle("session/send", json!({"sessionId": id, "text": "w"})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(5)));
        assert_eq!(*asked.lock().unwrap(), 1, "answer {answer} must grant the tool for the session");
        let k = kinds(&e, &id);
        assert_eq!(k.iter().filter(|x| *x == "tool.started").count(), 2, "answer {answer}");
    }
}

#[test]
fn permission_denied_and_plan_mode_and_bypass() {
    // deny
    let (e, _) = engine_with(vec![vec![tc("c1", "write", json!({}))], vec![ModelEvent::Text("ok".into())]], Arc::new(MemStore::new()));
    let e2 = e.clone();
    e.set_request_handler(Arc::new(move |id, _, _| {
        let e3 = e2.clone();
        std::thread::spawn(move || e3.respond(&id, json!({"decision": "deny"})));
    }));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "w"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    assert!(m["messages"][2]["parts"][0]["output"].as_str().unwrap().contains("denied by user"));

    // plan mode: denied without asking host
    let (e, _) = engine_with(vec![vec![tc("c1", "write", json!({}))], vec![ModelEvent::Text("ok".into())]], Arc::new(MemStore::new()));
    let id = e.handle("session/create", json!({"cwd": "/", "mode": "plan"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "w"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    assert!(m["messages"][2]["parts"][0]["output"].as_str().unwrap().contains("plan mode"));

    // bypass + acceptEdits: no host needed
    for mode in ["yolo", "edit"] {
        let (e, _) = engine_with(vec![vec![tc("c1", "write", json!({}))], vec![ModelEvent::Text("ok".into())]], Arc::new(MemStore::new()));
        let id = e.handle("session/create", json!({"cwd": "/"})).unwrap()["sessionId"].as_str().unwrap().to_string();
        e.handle("session/setMode", json!({"sessionId": id, "mode": mode})).unwrap();
        e.handle("session/send", json!({"sessionId": id, "text": "w"})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(5)));
        let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
        assert!(m["messages"][2]["parts"][0]["output"].as_str().unwrap().starts_with("write:"), "{mode}");
    }
}

#[test]
fn interrupt_during_tool_keeps_history_valid() {
    let (e, _) = engine_with(vec![vec![tc("c1", "slow", json!({})), tc("c2", "echo", json!({}))]], Arc::new(MemStore::new()));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    std::thread::sleep(Duration::from_millis(60));
    assert_eq!(e.handle("session/stop", json!({"sessionId": id})).unwrap()["stopped"], true);
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let k = kinds(&e, &id);
    assert!(k.contains(&"turn.interrupted".to_string()));
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    // user, assistant(2 calls), 2 tool results (one cancelled, one filled)
    assert_eq!(m["total"], 4);
    // session is usable again
    let (e2, _) = (&e, ());
    assert_eq!(e2.handle("session/read", json!({"sessionId": id})).unwrap()["status"], "idle");
}

#[test]
fn steering_injects_into_the_running_turn_and_starts_no_second_turn() {
    // The old body sent without a delivery and only counted requests, which a queued message draining
    // into a second turn also produces - it passed with steering switched off. This sends a guide into
    // a running turn and requires the guide to reach the model inside that same turn.
    let m = Arc::new({
        let mut m = ScriptedModel::new(vec![vec![tc("c1", "echo", json!({"x": 1}))], vec![ModelEvent::Text("b".into())]]);
        m.delay_ms = 80;
        m
    });
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools)));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "first"})).unwrap();
    std::thread::sleep(Duration::from_millis(20));
    let q = e.handle("session/send", json!({"sessionId": id, "text": "second", "requestedDelivery": "guide"})).unwrap();
    assert_eq!(q["queued"], true);
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let reqs = m.requests.lock().unwrap();
    assert_eq!(reqs.len(), 2);
    let second: Vec<String> = reqs[1].messages.iter().filter(|x| x.role == Role::User).map(|x| x.text()).collect();
    let steered = second.iter().filter(|t| t.contains("second")).count();
    assert_eq!(steered, 1, "the guide must appear in the next step's request exactly once: {second:?}");
    drop(reqs);
    let k = kinds(&e, &id);
    assert_eq!(k.iter().filter(|x| *x == "turn.started").count(), 1, "a steered guide must not start a second turn: {k:?}");
}

#[test]
fn model_error_ends_turn_with_error_and_session_recovers() {
    let (e, _) = engine_with(vec![], Arc::new(MemStore::new())); // script exhausted -> error
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "x"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let k = kinds(&e, &id);
    assert!(k.contains(&"turn.error".to_string()));
    assert_eq!(e.handle("session/read", json!({"sessionId": id})).unwrap()["status"], "idle");
}

#[test]
fn a_stalled_stream_after_content_recovers_instead_of_ending_the_turn() {
    // A stream that emits text and then fails retryably is what a stalled model stream looks like from
    // here: the client reports StreamEvent::Stalled and returns Network (reev-agent-models/src/client.rs
    // :447-454). The turn must re-issue the step, drop the partial row and show the retry line, instead of
    // leaving a truncated answer with an error under it.
    let steps = vec![
        (vec![ModelEvent::Text("half an ans".into())], Some(ModelError { kind: "network".into(), message: "stream stalled".into(), retryable: true })),
        (vec![ModelEvent::Text("the whole answer".into())], None),
    ];
    let m = Arc::new(ScriptedModel::new_failing_after(steps));
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools)));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let k = kinds(&e, &id);
    assert!(k.contains(&"message.discarded".to_string()), "the partial row has to be discarded: {k:?}");
    assert!(k.contains(&"model.retry".to_string()), "the retry line has to show: {k:?}");
    assert!(!k.contains(&"turn.error".to_string()), "a recovered stream must not end the turn in an error: {k:?}");
    assert_eq!(m.requests.lock().unwrap().len(), 2, "the step is re-issued, not the turn");
    let msgs = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    let text: String = msgs["messages"].as_array().unwrap().iter()
        .filter(|x| x["role"] == "assistant")
        .map(|x| x["parts"][0]["text"].as_str().unwrap_or("").to_string())
        .collect();
    assert!(text.contains("the whole answer"), "the recovered text is what is stored: {msgs}");
    assert!(!text.contains("half an ans"), "the discarded tail must not be stored: {msgs}");
}

#[test]
fn a_rate_limited_failure_is_not_recovered() {
    // A provider that is rate-limiting us answers the next attempt the same way, so the remaining budget
    // is not spent on it: the turn ends with the error the app already words, after one request.
    let steps = vec![(vec![ModelEvent::Text("half".into())], Some(ModelError { kind: "rate_limited".into(), message: "429".into(), retryable: true }))];
    let m = Arc::new(ScriptedModel::new_failing_after(steps));
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools)));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let k = kinds(&e, &id);
    assert!(!k.contains(&"message.discarded".to_string()), "no recovery for a rate limit: {k:?}");
    assert_eq!(m.requests.lock().unwrap().len(), 1, "no second request is spent on a rate limit");
}

#[test]
fn an_empty_model_step_adds_no_assistant_row_and_no_completion() {
    // A step that emits nothing must leave no assistant row and no message.completed: an empty row is a
    // blank bubble in the app and a completion for a message that does not exist. The turn ends here.
    // Only three paths continue past an empty step, and each appends a message before it does: the
    // mailbox drain, a Stop hook, and guide-mode steering. A queued message is not steerable at the end of
    // a step, so queue mode ends the turn too - which is why the second scripted step below never runs.
    let steps = vec![vec![], vec![ModelEvent::Text("never".into())]];
    let (e, m) = engine_with(steps, Arc::new(MemStore::new()));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let msgs = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    let assistants: Vec<_> = msgs["messages"].as_array().unwrap().iter().filter(|x| x["info"]["role"] == "assistant").collect();
    assert!(assistants.is_empty(), "an empty step leaves no assistant row: {msgs}");
    let ev = e.handle("session/events", json!({"sessionId": id})).unwrap();
    let completed = ev["events"].as_array().unwrap().iter().filter(|x| x["type"] == "message.completed").count();
    assert_eq!(completed, 0, "no message.completed for a step that produced nothing: {ev}");
    assert_eq!(m.requests.lock().unwrap().len(), 1, "the turn ends after the empty step instead of asking the model again");
}

#[test]
fn a_clean_turn_carries_no_error_fields_at_all() {
    // turn.completed on a successful turn used to carry errorKind "failed", errorRetryable false and
    // errorPermanent true, filled from a default when no error had occurred. The app words its failure
    // banner and its retry affordance from those, so a success read as a permanent failure. Absent is the
    // only honest value: a client that sees no kind has nothing to word a failure from.
    let (e, _) = engine_with(vec![vec![ModelEvent::Text("ok".into())]], Arc::new(MemStore::new()));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let ev = e.handle("session/events", json!({"sessionId": id})).unwrap();
    let done = ev["events"].as_array().unwrap().iter().find(|x| x["type"] == "turn.completed").expect("turn.completed");
    for k in ["errorKind", "errorRetryable", "errorPermanent"] {
        assert!(done["data"].get(k).is_none(), "a clean turn must not report {k}: {}", done["data"]);
    }
}

#[test]
fn a_failed_turn_still_carries_the_three_error_fields() {
    // The other half of the rule: a turn that really failed keeps its code and its two flags, so the app
    // can still word the banner and decide whether Retry is live.
    let (e, _) = engine_with(vec![], Arc::new(MemStore::new())); // script exhausted -> error
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "x"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let ev = e.handle("session/events", json!({"sessionId": id})).unwrap();
    let err = ev["events"].as_array().unwrap().iter().find(|x| x["type"] == "turn.error").expect("turn.error");
    assert_eq!(err["data"]["errorKind"], "script", "the kind the model reported: {}", err["data"]);
    assert_eq!(err["data"]["errorRetryable"], true, "a script error is not permanent: {}", err["data"]);
    assert_eq!(err["data"]["errorPermanent"], false, "{}", err["data"]);
}

#[test]
fn persistence_resume_list_fork_across_engines() {
    let dir = tempfile::tempdir().unwrap();
    let store: Arc<dyn SessionStore> = Arc::new(FileStore::new(dir.path()).unwrap());
    let (e, _) = engine_with(vec![vec![ModelEvent::Text("رد".into())]], store.clone());
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "سؤال"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    e.handle("session/close", json!({"sessionId": id})).unwrap();

    // brand new engine, same dir (app restart)
    let store2: Arc<dyn SessionStore> = Arc::new(FileStore::new(dir.path()).unwrap());
    let (e2, m2) = engine_with(vec![vec![ModelEvent::Text("تاني".into())]], store2);
    let list = e2.handle("session/list", json!({})).unwrap();
    assert_eq!(list["sessions"][0]["sessionId"], id.as_str());
    let r = e2.handle("session/resume", json!({"sessionId": id})).unwrap();
    assert_eq!(r["session"]["messageCount"], 2);
    assert!(r["lastSeq"].as_u64().unwrap() > 0);
    e2.handle("session/send", json!({"sessionId": id, "text": "كمان"})).unwrap();
    assert!(e2.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(m2.requests.lock().unwrap()[0].messages.len(), 3); // history survived restart
    let ev = e2.handle("session/events", json!({"sessionId": id})).unwrap();
    let seqs: Vec<u64> = ev["events"].as_array().unwrap().iter().map(|x| x["seq"].as_u64().unwrap()).collect();
    assert!(seqs.windows(2).all(|w| w[0] < w[1]), "seq strictly increasing across restart");

    let first_id = e2.handle("session/messages", json!({"sessionId": id, "limit": 1})).unwrap()["messages"][0]["id"].as_str().unwrap().to_string();
    let f = e2.handle("session/fork", json!({"sessionId": id, "target": {"kind": "message", "messageId": first_id}})).unwrap();
    let fid = f["forkedSessionId"].as_str().unwrap();
    assert_eq!(e2.handle("session/messages", json!({"sessionId": fid})).unwrap()["total"], 1);
    assert_eq!(f["parentSessionId"], id.as_str());
    assert_eq!(f["targetMessageId"], first_id.as_str());
    assert!(f["snapshot"]["session"]["sessionId"].as_str().is_some(), "v4 result carries snapshot");
    assert!(f["snapshot"]["session"]["parentSessionId"].as_str() == Some(id.as_str()), "parent on summary keeps untitled-fork title working");
    assert!(e2.handle("session/resume", json!({"sessionId": "nope"})).is_err());
}

#[test]
fn fork_v4_targets_and_revision_guard() {
    let dir = tempfile::tempdir().unwrap();
    let store: Arc<dyn SessionStore> = Arc::new(FileStore::new(dir.path()).unwrap());
    let (e, _) = engine_with(vec![vec![ModelEvent::Text("أول".into())], vec![ModelEvent::Text("ثاني".into())]], store);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "واحد"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    e.handle("session/send", json!({"sessionId": id, "text": "اتنين"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));

    // expectedRevision mismatch → -32009 with actual/expected in data
    let err = e.handle("session/fork", json!({"sessionId": id, "expectedRevision": 9999})).unwrap_err();
    assert_eq!(err.code, -32009);
    assert_eq!(err.data.as_ref().unwrap()["expectedRevision"], 9999);
    assert!(err.data.as_ref().unwrap()["actualRevision"].as_u64().is_some());

    // default target latestCheckpoint: lands on the last assistant message, exposes checkpointId
    let f = e.handle("session/fork", json!({"sessionId": id})).unwrap();
    let fid = f["forkedSessionId"].as_str().unwrap().to_string();
    assert_eq!(f["parentSessionId"], id.as_str());
    let cp = f["targetCheckpointId"].as_str().expect("checkpoint id on latestCheckpoint fork");
    assert!(cp.starts_with("cp_"));
    let total = e.handle("session/messages", json!({"sessionId": fid})).unwrap()["total"].as_u64().unwrap();
    assert_eq!(total, 4, "two user + two assistant messages copied");
    assert!(f["response"].as_str().unwrap().contains("Forked session"));

    // correct expectedRevision passes
    let actual = e.handle("session/events", json!({"sessionId": id})).unwrap()["events"].as_array().unwrap().len() as u64
        + e.handle("session/messages", json!({"sessionId": id})).unwrap()["total"].as_u64().unwrap();
    let f2 = e.handle("session/fork", json!({"sessionId": id, "expectedRevision": actual})).unwrap();
    assert!(f2["forkedSessionId"].as_str().is_some());

    // checkpoint target round-trips through the id handed out by a previous fork
    let f3 = e.handle("session/fork", json!({"sessionId": id, "target": {"kind": "checkpoint", "checkpointId": cp}})).unwrap();
    assert_eq!(f3["targetCheckpointId"], cp);
    assert_eq!(e.handle("session/messages", json!({"sessionId": f3["forkedSessionId"]})).unwrap()["total"], 4);

    // unknown ids are invalid params, unknown kind rejected
    assert!(e.handle("session/fork", json!({"sessionId": id, "target": {"kind": "message", "messageId": "nope"}})).is_err());
    assert!(e.handle("session/fork", json!({"sessionId": id, "target": {"kind": "weird"}})).is_err());
}

#[test]
fn fork_rejects_while_prompt_running() {
    // model is delayed → status stays Running while the turn is in flight
    let dir = tempfile::tempdir().unwrap();
    let store: Arc<dyn SessionStore> = Arc::new(FileStore::new(dir.path()).unwrap());
    let m = Arc::new({
        let mut m = ScriptedModel::new(vec![vec![ModelEvent::Text("خلصت".into())]]);
        m.delay_ms = 500;
        m
    });
    let e = Engine::new(EngineConfig::new(store, m, Arc::new(FakeTools)));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "انتظر"})).unwrap();
    std::thread::sleep(Duration::from_millis(50));
    let err = e.handle("session/fork", json!({"sessionId": id})).unwrap_err();
    assert_eq!(err.code, -32005, "fork while running is rejected like the original");
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert!(e.handle("session/fork", json!({"sessionId": id})).is_ok(), "fork allowed once idle");
}

#[test]
fn file_store_tolerates_torn_line_and_rejects_bad_ids() {
    let dir = tempfile::tempdir().unwrap();
    let st = FileStore::new(dir.path()).unwrap();
    let (e, _) = engine_with(vec![vec![ModelEvent::Text("ok".into())]], Arc::new(FileStore::new(dir.path()).unwrap()));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "hi"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().append(true).open(dir.path().join(&id).join("messages.jsonl")).unwrap();
    f.write_all(b"{\"id\":\"torn").unwrap();
    assert_eq!(st.load(&id).unwrap().unwrap().messages.len(), 2);
    assert!(st.load("../etc").is_err());
}

#[test]
fn notifications_and_inprocess_client_and_extensions() {
    let (e, _) = engine_with(vec![vec![ModelEvent::Text("x".into())]], Arc::new(MemStore::new()));
    let seen = Arc::new(Mutex::new(vec![]));
    let s2 = seen.clone();
    let c = InProcessClient::new(e.clone());
    c.set_notification_handler(Arc::new(move |m, _| s2.lock().unwrap().push(m.to_string())));
    e.add_extension(Arc::new(|m, _| if m == "plugins/list" { Some(Ok(json!({"plugins": []}))) } else { None }));
    assert_eq!(c.request("plugins/list", json!({})).unwrap()["plugins"], json!([]));
    assert!(matches!(c.request("nope/x", json!({})), Err(AgentError::Rpc(r)) if r.code == RpcError::METHOD_NOT_FOUND));
    let caps = c.request("runtime/capabilities", json!({})).unwrap();
    assert_eq!(caps["inProcess"], true);
    let id = c.request("session/create", json!({"cwd": "/"})).unwrap()["session"]["sessionId"].as_str().unwrap().to_string();
    let r = c.request("session/send", json!({"sessionId": id, "content": "hi"})).unwrap();
    assert_eq!(r["accepted"], true);
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let s = seen.lock().unwrap();
    assert!(s.iter().any(|m| m == "state.updated") && s.iter().any(|m| m == "session/event"));
    assert!(c.request("session/send", json!({"sessionId": id})).is_err());
    assert!(c.request("session/setMode", json!({"sessionId": id, "mode": "bogus"})).is_err());
}

#[test]
fn phase_machine_matches_cli_table() {
    use TurnPhase::*;
    // Every cell, against the reference table (apps/zcode-cli/packages/core/src/agent/turn-state.ts:233,
    // canTransitionTo). The five cells we knowingly allow and the reference forbids are recorded as
    // decisions, not left out: each is a loosening, none adds a state the engine needs, and none is
    // enforced in a release build - the only consumer of the table is the debug_assert in engine.rs.
    const PHASES: [TurnPhase; 10] =
        [Idle, ProcessingInput, AwaitingModelResponse, Streaming, SchedulingTools, ExecutingTools, AggregatingResults, AwaitingPermission, Completing, Error];
    const ALLOWED_DRIFT: [(TurnPhase, TurnPhase); 5] = [
        (ProcessingInput, Error),      // we allow it; the reference goes ProcessingInput -> Completing
        (SchedulingTools, Completing), // we allow it; the reference ends a tool step through AggregatingResults
        (ExecutingTools, Completing),  // same: we can complete straight out of execution
        (AwaitingPermission, SchedulingTools), // we allow a denied schedule to be rescheduled
        (AwaitingPermission, Completing),      // and a denied step to complete the turn
    ];
    let reference = |from: TurnPhase, to: TurnPhase| -> bool {
        let ok: &[TurnPhase] = match from {
            Idle => &[ProcessingInput],
            ProcessingInput => &[AwaitingModelResponse, Completing],
            AwaitingModelResponse => &[Streaming, Completing, Error],
            Streaming => &[SchedulingTools, AggregatingResults, Completing, Error],
            SchedulingTools => &[ExecutingTools, AwaitingPermission, Error],
            ExecutingTools => &[AggregatingResults, AwaitingPermission, Error],
            AggregatingResults => &[AwaitingModelResponse, SchedulingTools, Completing, Error],
            AwaitingPermission => &[ExecutingTools, Error],
            Completing => &[Idle],
            Error => &[Idle],
        };
        ok.contains(&to)
    };
    let mut wrong = Vec::new();
    for from in PHASES {
        for to in PHASES {
            let ours = from.can_transition_to(to);
            let theirs = reference(from, to);
            if ours == theirs {
                continue;
            }
            if theirs {
                wrong.push(format!("{from:?} -> {to:?}: the reference allows it and we do not"));
            } else if !ALLOWED_DRIFT.contains(&(from, to)) {
                wrong.push(format!("{from:?} -> {to:?}: we allow it, the reference does not, and it is not a recorded decision"));
            }
        }
    }
    assert!(wrong.is_empty(), "the phase table drifted: {wrong:#?}");
    for (from, to) in ALLOWED_DRIFT {
        assert!(from.can_transition_to(to), "a recorded allowance that no longer exists: {from:?} -> {to:?}");
    }
}

#[test]
fn parallel_tools_overlap_and_keep_order() {
    // Overlap measured from each call's own start and end, not from the wall clock: a 400 ms bound on a
    // loaded box fails a correct run, and it passes a serialized loop that happens to be fast. Every call
    // records when it started and when it finished, and the assertion is that the intervals intersect.
    struct TimedTools { spans: Mutex<Vec<(std::time::Instant, std::time::Instant)>> }
    impl ToolRuntime for TimedTools {
        fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
            ["pwait", "echo"].iter().map(|n| ToolSpec { name: n.to_string(), description: n.to_string(), input_schema: json!({"type": "object"}) }).collect()
        }
        fn permission(&self, _c: &ToolCall, _x: &ToolContext) -> PermissionNeed { PermissionNeed::Allow }
        fn is_mutating(&self, _c: &ToolCall) -> bool { false }
        fn is_parallel_safe(&self, c: &ToolCall) -> bool { c.name == "pwait" }
        fn execute(&self, c: &ToolCall, _x: &ToolContext, _k: &Cancel) -> ToolOutput {
            let start = std::time::Instant::now();
            if c.name == "pwait" {
                std::thread::sleep(Duration::from_millis(150));
            }
            self.spans.lock().unwrap().push((start, std::time::Instant::now()));
            // distinct per input: identical strings would hide a join order that mis-pairs results
            ToolOutput { content: format!("ran {} n={}", c.name, c.input["n"]), is_error: false }
        }
    }
    let tools = Arc::new(TimedTools { spans: Mutex::new(Vec::new()) });
    let m = Arc::new(ScriptedModel::new(vec![vec![tc("a", "pwait", json!({"n":1})), tc("b", "pwait", json!({"n":2})), tc("c", "pwait", json!({"n":3})), tc("d", "echo", json!({}))], vec![ModelEvent::Text("ok".into())]]));
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), m, tools.clone()));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let spans = tools.spans.lock().unwrap().clone();
    assert_eq!(spans.len(), 4, "every call ran once: {spans:?}");
    let overlap = |i: usize| spans.iter().enumerate().filter(|(j, o)| *j != i && o.0 <= spans[i].1 && spans[i].0 <= o.1).count();
    let widest = (0..spans.len()).map(overlap).max().unwrap_or(0) + 1;
    assert!(widest >= 2, "the parallel-safe calls never overlapped, so they ran one at a time: {spans:?}");
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    let ids: Vec<String> = m["messages"].as_array().unwrap().iter().filter(|x| x["role"] == "tool").map(|x| x["parts"][0]["id"].as_str().unwrap().to_string()).collect();
    assert_eq!(ids, ["a", "b", "c", "d"]);
    // Each call's own output, not another call's. The parallel arm spawns and joins; a join order that
    // does not follow the call order hands the model one call's result under another call's id, and the
    // row order above cannot see it. The fixture's results differ per input for exactly this check.
    let pairs: Vec<(String, String)> = m["messages"].as_array().unwrap().iter().filter(|x| x["role"] == "tool")
        .map(|x| (x["parts"][0]["id"].as_str().unwrap().to_string(), x["parts"][0]["output"].as_str().unwrap().to_string())).collect();
    assert_eq!(
        pairs,
        vec![
            ("a".to_string(), "ran pwait n=1".to_string()),
            ("b".to_string(), "ran pwait n=2".to_string()),
            ("c".to_string(), "ran pwait n=3".to_string()),
            ("d".to_string(), "ran echo n=null".to_string()),
        ],
        "each call carries its own output: {pairs:?}"
    );
}

#[test]
fn a_duplicate_call_in_one_batch_keeps_its_own_result() {
    // Two identical calls in one assistant message are two calls: each gets a result row under its own
    // id. Dropping one leaves the wire with a tool_call that has no result, which the repair path then
    // fills in as an error for a call that did run.
    // parallel-safe calls, so both land in one batch: a non-parallel tool is flushed one call per batch
    // and cannot show a batch-level drop at all
    let steps = vec![vec![tc("dup1", "pwait", json!({"n": 1})), tc("dup2", "pwait", json!({"n": 1}))], vec![ModelEvent::Text("ok".into())]];
    let (e, _m) = engine_with(steps, Arc::new(MemStore::new()));
    let id = new_session(&e);
    send_wait(&e, &id, "go");
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    let ids: Vec<String> = m["messages"].as_array().unwrap().iter().filter(|x| x["role"] == "tool").map(|x| x["parts"][0]["id"].as_str().unwrap().to_string()).collect();
    assert_eq!(ids, ["dup1", "dup2"], "one result row per call, in call order: {m}");
}

#[test]
fn todos_persist_and_announce() {
    let dir = tempfile::tempdir().unwrap();
    let store: Arc<dyn SessionStore> = Arc::new(FileStore::new(dir.path()).unwrap());
    let (e, _) = engine_with(vec![vec![tc("t", "todo", json!({"todos": [{"content": "اكتب الاختبارات", "status": "pending"}]}))], vec![ModelEvent::Text("ok".into())]], store.clone());
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "plan"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert!(kinds(&e, &id).contains(&"todos.updated".to_string()));
    let (e2, _) = engine_with(vec![], store);
    assert_eq!(e2.handle("session/todos", json!({"sessionId": id})).unwrap()["todos"][0]["content"], "اكتب الاختبارات");
}

#[test]
fn manual_compaction_replaces_old_context_keeps_tail() {
    let steps = vec![
        vec![ModelEvent::Text("a1".into())],
        vec![ModelEvent::Text("a2".into())],
        vec![ModelEvent::Text("ملخص المحادثة".into())], // summarizer call
        vec![ModelEvent::Text("a3".into())],
        vec![ModelEvent::Text("ملخص تاني".into())], // the second compact's summarizer call
    ];
    let (e, model) = engine_with(steps, Arc::new(MemStore::new()));
    let id = new_session(&e);
    for t in ["u1", "u2"] {
        e.handle("session/send", json!({"sessionId": id, "text": t})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(5)));
    }
    let r = e.handle("session/compact", json!({"sessionId": id})).unwrap();
    assert_eq!(r["compacted"], true);
    assert_eq!(r["summarizedMessages"], 2);
    e.handle("session/send", json!({"sessionId": id, "text": "u3"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let reqs = model.requests.lock().unwrap();
    let last = &reqs[3].messages;
    // summary, retained tail (u2, a2), new user u3
    assert_eq!(last.len(), 4);
    assert!(last[0].text().contains("ملخص المحادثة"));
    assert_eq!(last[1].text(), "u2");
    assert_eq!(last[3].text(), "u3");
    // full history is still readable for the UI
    assert_eq!(e.handle("session/messages", json!({"sessionId": id})).unwrap()["total"], 7);
    drop(reqs);
    // A second compact has to be answered, and the answer has to be the one the engine gives. The line
    // here used to be `is_ok() || true`, which asserted nothing. What it actually does: this session still
    // holds more than `compact_keep_turns` user turns, so it re-summarizes and spends a second model call
    // - the extra script step above exists for that call, and without it the test fails with a script error.
    let again = e.handle("session/compact", json!({"sessionId": id})).expect("a second compact answers");
    assert_eq!(again["compacted"], true, "a second compact re-summarizes while more than keep_turns remain: {again}");
}

#[test]
fn auto_compaction_triggers_on_window() {
    let steps = vec![vec![ModelEvent::Text("x".repeat(3000))], vec![ModelEvent::Text("sum".into())], vec![ModelEvent::Text("final".into())]];
    let m = Arc::new(ScriptedModel::new(steps));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools));
    cfg.context_window = Some(1000);
    let e = Engine::new(cfg);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "first"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    e.handle("session/send", json!({"sessionId": id, "text": "second"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let k = kinds(&e, &id);
    assert!(k.contains(&"compact.started".to_string()) && k.contains(&"compact.completed".to_string()), "{k:?}");
}

#[test]
fn the_live_model_window_beats_the_configured_one() {
    // The window is resolved live model first, then cfg, then the default. Nothing tested that: the test
    // above sets cfg and its model reports no window, so the live branch never ran. Both directions here.
    struct WindowModel {
        inner: Arc<ScriptedModel>,
        window: u64,
    }
    impl ModelClient for WindowModel {
        fn stream_timeout_ms(&self) -> Option<u64> { self.inner.stream_timeout_ms() }
        fn context_window(&self, _m: Option<&str>, _s: Option<&Value>) -> Option<u64> { Some(self.window) }
        fn stream(&self, req: &ModelRequest, cancel: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
            self.inner.stream(req, cancel, emit)
        }
    }
    let run = |model_window: u64, cfg_window: Option<u64>| -> Vec<String> {
        let inner = Arc::new(ScriptedModel::new(vec![
            vec![ModelEvent::Text("x".repeat(3000))],
            vec![ModelEvent::Text("sum".into())],
            vec![ModelEvent::Text("final".into())],
            vec![ModelEvent::Text("x".repeat(3000))],
            vec![ModelEvent::Text("sum".into())],
            vec![ModelEvent::Text("final".into())],
        ]));
        let m = Arc::new(WindowModel { inner, window: model_window });
        let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools));
        cfg.context_window = cfg_window.map(|w| w as usize);
        let e = Engine::new(cfg);
        let id = new_session(&e);
        e.handle("session/send", json!({"sessionId": id, "text": "first"})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(5)));
        e.handle("session/send", json!({"sessionId": id, "text": "second"})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(5)));
        kinds(&e, &id)
    };
    // model says small, config says a million: only the model's window can trigger this
    let k = run(1000, Some(1_000_000));
    assert!(k.contains(&"compact.started".to_string()), "the model's window must be used, not the config's: {k:?}");
    // model says a million, config says small: the config must not override the live model either
    let k = run(1_000_000, Some(1000));
    assert!(!k.contains(&"compact.started".to_string()), "the live window wins in both directions: {k:?}");
}

#[test]
fn modes_map_to_access_levels() {
    // yolo (Full access) / twop never ask; auto (Autonomous) asks only for dangerous; build asks; ctx carries mode
    for (mode, danger, asks) in [("yolo", false, false), ("twop", true, false), ("auto", false, false), ("auto", true, true), ("guarded", true, true), ("build", false, true), ("edit", false, false)] {
        let (e, _) = engine_with(vec![vec![tc("c1", "write", json!({"danger": danger}))], vec![ModelEvent::Text("ok".into())]], Arc::new(MemStore::new()));
        let asked = Arc::new(Mutex::new(0));
        let (a2, e2) = (asked.clone(), e.clone());
        e.set_request_handler(Arc::new(move |id, _, _| {
            *a2.lock().unwrap() += 1;
            let e3 = e2.clone();
            std::thread::spawn(move || e3.respond(&id, json!({"decision": "allow"})));
        }));
        let id = e.handle("session/create", json!({"cwd": "/", "mode": mode})).unwrap()["sessionId"].as_str().unwrap().to_string();
        e.handle("session/send", json!({"sessionId": id, "text": "w"})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(5)));
        assert_eq!(*asked.lock().unwrap() == 1, asks, "{mode} danger={danger}");
        let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
        let out = m["messages"][2]["parts"][0]["output"].as_str().unwrap().to_string();
        assert!(out.starts_with("write:"), "{mode}: {out}");
    }
}

#[test]
fn hooks_run_without_gate_and_follow_mode() {
    let hooks = Arc::new(FakeHooks { seen: Mutex::default(), block_tool: Some("write".into()) });
    let m = Arc::new(ScriptedModel::new(vec![vec![tc("c1", "echo", json!({}))], vec![tc("c2", "write", json!({}))], vec![ModelEvent::Text("done".into())]]));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools));
    cfg.hooks = Some(hooks.clone());
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/", "mode": "plan"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let seen = hooks.seen.lock().unwrap().clone();
    let names: Vec<&str> = seen.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(names, ["session_start", "prompt", "pre", "post", "pre", "stop"]); // ran immediately, no approval step
    assert!(seen.iter().all(|x| x.1), "plan mode tells hooks to stay read-only");
    let msgs = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    let all = msgs["messages"].to_string();
    assert!(all.contains("[hook] checked") && all.contains("blocked by hook: no"));
}

#[test]
fn plan_enabled_is_read_only_overlay_on_any_mode() {
    let steps = vec![vec![tc("c1", "write", json!({"p": 1}))], vec![ModelEvent::Text("ok".into())]];
    let (e, _) = engine_with(steps, Arc::new(MemStore::new()));
    let id = new_session(&e);
    e.handle("session/setMode", json!({"sessionId": id, "mode": "yolo", "planEnabled": true})).unwrap();
    assert_eq!(e.handle_wire("session/read", json!({"sessionId": id})).unwrap()["settings"]["mode"]["planEnabled"], true);
    e.handle("session/send", json!({"sessionId": id, "text": "write"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    let out = m["messages"].as_array().unwrap().iter().find(|x| x["role"] == "tool").unwrap()["parts"][0]["output"].as_str().unwrap().to_string();
    assert!(out.contains("plan mode is read-only"), "{out}");
}

#[test]
fn request_user_input_blocks_tool_until_host_answers() {
    let steps = vec![vec![tc("c1", "ask", json!({"q": "اختار لون"}))], vec![ModelEvent::Text("ok".into())]];
    let (e, _) = engine_with(steps, Arc::new(MemStore::new()));
    let reqs: Arc<Mutex<Vec<(Value, String, Value)>>> = Arc::default();
    let r2 = reqs.clone();
    e.set_request_handler(Arc::new(move |id, m, p| r2.lock().unwrap().push((id, m.to_string(), p))));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    let t0 = std::time::Instant::now();
    while reqs.lock().unwrap().is_empty() && t0.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(10));
    }
    let (rid, method, params) = reqs.lock().unwrap()[0].clone();
    assert_eq!(method, "interaction/requestUserInput");
    assert_eq!(params["prompt"], "اختار لون");
    assert_eq!(params["toolCallId"], "c1");
    assert_eq!(e.handle_wire("session/read", json!({"sessionId": id})).unwrap()["projection"]["status"], "waiting_permission");
    e.respond(&rid, json!({"action": "accept", "content": {"answer": "أحمر"}}));
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let ev = e.handle_wire("session/events", json!({"sessionId": id})).unwrap();
    let types: Vec<&str> = ev["events"].as_array().unwrap().iter().map(|x| x["type"].as_str().unwrap()).collect();
    assert!(types.contains(&"userInput.requested") && types.contains(&"userInput.resolved"));
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    let out = m["messages"].as_array().unwrap().iter().find(|x| x["role"] == "tool").unwrap()["parts"][0]["output"].as_str().unwrap().to_string();
    assert!(out.starts_with("accept:") && out.contains("أحمر"), "{out}");
}

#[test]
fn request_user_input_cancelled_by_interrupt() {
    let steps = vec![vec![tc("c1", "ask", json!({"q": "?"}))]];
    let (e, _) = engine_with(steps, Arc::new(MemStore::new()));
    e.set_request_handler(Arc::new(|_, _, _| {}));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    std::thread::sleep(Duration::from_millis(150));
    e.handle("session/stop", json!({"sessionId": id})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    // The card has to be answered for the client, not just abandoned: an unresolved card leaves the app
    // showing a question nobody can answer and the tool waiting for a response that will never come.
    let ev = e.handle("session/events", json!({"sessionId": id})).unwrap();
    let resolved: Vec<_> = ev["events"].as_array().unwrap().iter().filter(|x| x["type"] == "userInput.resolved").collect();
    assert_eq!(resolved.len(), 1, "the interrupted card is resolved exactly once: {ev}");
    assert_eq!(resolved[0]["data"]["cancelled"], true, "an interrupted card is cancelled, never answered: {ev}");
    assert_eq!(resolved[0]["data"]["reason"], "interrupted", "{ev}");
    assert_eq!(e.handle_wire("session/read", json!({"sessionId": id})).unwrap()["projection"]["status"], "idle");
}

#[test]
fn model_title_replaces_first_input_title_in_arabic() {
    let steps = vec![vec![ModelEvent::Text("تمام".into())], vec![ModelEvent::Text("\"ترحيب بالباشا\"\nextra".into())]];
    let m = Arc::new(ScriptedModel::new(steps));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools));
    cfg.generate_titles = true;
    let e = Engine::new(cfg);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "ازيك يا باشا عامل ايه النهاردة"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    // the title call runs off the turn thread now: wait for it, or this asserts the truncation
    assert!(e.wait_title(&id, Duration::from_secs(5)));
    let s = e.handle_wire("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(s["session"]["title"], "ترحيب بالباشا");
    let ev = e.handle_wire("session/events", json!({"sessionId": id})).unwrap();
    let t: Vec<&Value> = ev["events"].as_array().unwrap().iter().filter(|x| x["type"] == "session.titleUpdated").collect();
    assert_eq!(t.len(), 2);
    assert_eq!(t[0]["payload"]["title"], "ازيك يا باشا عامل ايه النهاردة");
    assert_eq!(t[1]["payload"]["source"], "model");
}

#[test]
fn browser_reads_ask_once_per_session_writes_still_ask() {
    // Device bug: every Browser read (snapshot/getState) raised its own approval card.
    let calls = |methods: &[&str]| -> Vec<Vec<ModelEvent>> {
        let mut v: Vec<Vec<ModelEvent>> = methods.iter().map(|m| vec![tc(&format!("b-{m}"), "Browser", json!({"command": {"method": m}}))]).collect();
        v.push(vec![ModelEvent::Text("done".into())]);
        v
    };
    let (e, _) = engine_with(calls(&["getState", "snapshot", "getState"]), Arc::new(MemStore::new()));
    let asks = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let a2 = asks.clone();
    let e2 = e.clone();
    e.set_request_handler(Arc::new(move |id, _, _| {
        a2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let e3 = e2.clone();
        std::thread::spawn(move || e3.respond(&id, json!({"decision": "allow"})));
    }));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "browse"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(asks.load(std::sync::atomic::Ordering::SeqCst), 1, "one read approval covers the session");

    // page-changing commands are not covered by the read grant
    let (e, _) = engine_with(calls(&["navigate", "navigate"]), Arc::new(MemStore::new()));
    let asks = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let a2 = asks.clone();
    let e2 = e.clone();
    e.set_request_handler(Arc::new(move |id, _, _| {
        a2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let e3 = e2.clone();
        std::thread::spawn(move || e3.respond(&id, json!({"decision": "allow"})));
    }));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "browse"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(asks.load(std::sync::atomic::Ordering::SeqCst), 2, "navigate still asks per call without Always allow");
}

#[test]
fn browser_navigation_chains_per_origin_and_implies_reads() {
    // Device (894ebcf): "open example.com" raised 3 cards (newTab, navigate, snapshot). One approved
    // navigation now covers later same-origin navigations and passive reads for the session.
    let steps = vec![
        vec![tc("n1", "Browser", json!({"command": {"method": "newTab", "url": "https://example.com"}}))],
        vec![tc("n2", "Browser", json!({"command": {"method": "navigate", "url": "https://example.com/page"}}))],
        vec![tc("s1", "Browser", json!({"command": {"method": "snapshot"}}))],
        vec![tc("s2", "Browser", json!({"command": {"method": "getState"}}))],
        vec![tc("n3", "Browser", json!({"command": {"method": "navigate", "url": "https://other.org/"}}))],
        vec![ModelEvent::Text("done".into())],
    ];
    let (e, _) = engine_with(steps, Arc::new(MemStore::new()));
    let asks = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let a2 = asks.clone();
    let e2 = e.clone();
    e.set_request_handler(Arc::new(move |id, _, _| {
        a2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let e3 = e2.clone();
        std::thread::spawn(move || e3.respond(&id, json!({"decision": "allow"})));
    }));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "browse"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    // cards: newTab (first, grants example.com + reads) and navigate to other.org (new origin)
    assert_eq!(asks.load(std::sync::atomic::Ordering::SeqCst), 2, "same-origin navigate and reads are chained, new origin asks");
}

#[test]
fn denied_call_is_retried_at_most_once() {
    // Device bug: after Deny the model re-issued the same call and each retry raised a new card.
    let steps = vec![
        vec![tc("w1", "write", json!({"f": 1}))],
        vec![tc("w2", "write", json!({"f": 1}))],
        vec![tc("w3", "write", json!({"f": 1}))],
        vec![ModelEvent::Text("done".into())],
    ];
    let (e, _) = engine_with(steps, Arc::new(MemStore::new()));
    let asks = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let a2 = asks.clone();
    let e2 = e.clone();
    e.set_request_handler(Arc::new(move |id, _, _| {
        a2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let e3 = e2.clone();
        std::thread::spawn(move || e3.respond(&id, json!({"decision": "deny"})));
    }));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "w"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    // Turn-scoped deny: the identical retry is refused without a new card for the rest of the
    // turn (the session-wide cap still applies across later turns).
    assert_eq!(asks.load(std::sync::atomic::Ordering::SeqCst), 1, "initial ask only; same-turn retries never raise a card");
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    let outs: Vec<&str> = m["messages"].as_array().unwrap().iter().filter(|x| x["role"] == "tool").map(|x| x["parts"][0]["output"].as_str().unwrap()).collect();
    assert!(outs.last().unwrap().contains("not asking again") || outs.last().unwrap().contains("[loop guard]"), "{outs:?}");
}

#[test]
fn model_title_that_is_json_is_rejected() {
    // Device bug: the sidebar showed a raw {"tool": ...} blob as the session title when the
    // model answered the title prompt with a tool-call-shaped JSON document.
    let steps = vec![
        vec![ModelEvent::Text("done".into())],
        vec![ModelEvent::Text("{\"tool\": \"Bash\", \"shell\": \"sleep 60\", \"args\": {}}".into())],
    ];
    let m = Arc::new(ScriptedModel::new(steps));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools));
    cfg.generate_titles = true;
    let e = Engine::new(cfg);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "run sleep 60"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert!(e.wait_title(&id, Duration::from_secs(5)));
    assert_eq!(m.requests.lock().unwrap().len(), 2, "the title request ran, so this is not a vacuous pass");
    let s = e.handle_wire("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(s["session"]["title"], "run sleep 60");
    let ev = e.handle_wire("session/events", json!({"sessionId": id})).unwrap();
    let t: Vec<&Value> = ev["events"].as_array().unwrap().iter().filter(|x| x["type"] == "session.titleUpdated").collect();
    assert!(t.iter().all(|x| x["payload"]["source"] != "model"), "no model title from a JSON blob: {t:?}");
}

#[test]
fn title_lands_after_the_turn_is_idle_and_does_not_block_it() {
    // The title is a second model request. It must run after the turn is finished and idle, so a
    // slow title call never holds the turn open (the device showed the spinner past the answer).
    let mut m = ScriptedModel::new(vec![vec![ModelEvent::Text("تمام".into())], vec![ModelEvent::Text("عنوان جديد".into())]]);
    m.delay_ms = 400;
    let m = Arc::new(m);
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools));
    cfg.generate_titles = true;
    let e = Engine::new(cfg);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "ازيك يا باشا"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    // idle already, and the first-input title is what is published: the title call is still out
    let s = e.handle_wire("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(s["session"]["title"], "ازيك يا باشا");
    assert!(e.wait_title(&id, Duration::from_secs(5)));
    let s = e.handle_wire("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(s["session"]["title"], "عنوان جديد");
    let ev = e.handle_wire("session/events", json!({"sessionId": id})).unwrap();
    assert!(ev["events"].as_array().unwrap().iter().any(|x| x["type"] == "session.titleUpdated" && x["payload"]["source"] == "model"));
}

#[test]
fn rename_during_the_title_call_wins() {
    let mut m = ScriptedModel::new(vec![vec![ModelEvent::Text("تمام".into())], vec![ModelEvent::Text("عنوان من الموديل".into())]]);
    m.delay_ms = 400;
    let m = Arc::new(m);
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools));
    cfg.generate_titles = true;
    let e = Engine::new(cfg);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "ازيك يا باشا"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    // the title call is in flight: the user renames now, before the answer lands
    e.handle("session/rename", json!({"sessionId": id, "title": "مشروع الباشا"})).unwrap();
    assert!(e.wait_title(&id, Duration::from_secs(5)));
    let s = e.handle_wire("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(s["session"]["title"], "مشروع الباشا");
    let ev = e.handle_wire("session/events", json!({"sessionId": id})).unwrap();
    assert!(ev["events"].as_array().unwrap().iter().all(|x| x["payload"]["source"] != "model"), "a rename must never be overwritten: {ev}");
}

#[test]
fn title_call_failure_keeps_the_truncated_title() {
    // No step is left for the title request: the call fails and the truncation stays.
    let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("تمام".into())]]));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools));
    cfg.generate_titles = true;
    let e = Engine::new(cfg);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "ازيك يا باشا عامل ايه"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert!(e.wait_title(&id, Duration::from_secs(5)));
    assert_eq!(m.requests.lock().unwrap().len(), 2, "the title request was attempted and failed");
    let s = e.handle_wire("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(s["session"]["title"], "ازيك يا باشا عامل ايه");
}

#[test]
fn a_machine_payload_first_input_still_ends_up_titled() {
    // A tool-shaped JSON first input is never titled from its raw text; if the model title then
    // fails the session used to stay untitled. It keeps the truncation instead.
    let payload = "{\"tool\": \"Bash\", \"shell\": \"sleep 60\"}";
    let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("done".into())]]));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools));
    cfg.generate_titles = true;
    let e = Engine::new(cfg);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": payload})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert!(e.wait_title(&id, Duration::from_secs(5)));
    let s = e.handle_wire("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(s["session"]["title"], payload);
}

#[test]
fn subagent_runs_child_session_and_returns_its_text() {
    // parent step 1 calls the agent tool; the child consumes step 2; parent step 3 finishes
    let steps = vec![vec![tc("a1", "agent", json!({"p": "لخص الملف"}))], vec![ModelEvent::Text("ملخص الابن".into())], vec![ModelEvent::Text("done".into())]];
    let (e, _) = engine_with(steps, Arc::new(MemStore::new()));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    let out = m["messages"].as_array().unwrap().iter().find(|x| x["role"] == "tool").unwrap()["parts"][0]["output"].as_str().unwrap().to_string();
    assert_eq!(out, "ملخص الابن");
    let subs = e.handle("session/subagents", json!({"sessionId": id})).unwrap();
    assert_eq!(subs["subagents"].as_array().unwrap().len(), 1);
    assert_eq!(subs["subagents"][0]["parentSessionId"], id.as_str());
}

#[test]
fn live_wire_events_equal_replayed_events_and_share_message_ids() {
    let steps = vec![vec![ModelEvent::Text("هقرا".into()), tc("c1", "echo", json!({"x": 1}))], vec![ModelEvent::Text("خلصت".into())]];
    let (e, _) = engine_with(steps, Arc::new(MemStore::new()));
    let live: Arc<Mutex<Vec<Value>>> = Arc::default();
    let l2 = live.clone();
    let c = InProcessClient::new(e.clone());
    c.set_notification_handler(Arc::new(move |m, p| {
        if m == "session/event" {
            l2.lock().unwrap().push(p["event"].clone());
        }
    }));
    let id = c.request("session/create", json!({"cwd": "/w"})).unwrap()["session"]["sessionId"].as_str().unwrap().to_string();
    c.request("session/send", json!({"sessionId": id, "content": "ازيك"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let replay = c.request("session/events", json!({"sessionId": id})).unwrap()["events"].as_array().unwrap().clone();
    let live = live.lock().unwrap().clone();
    assert_eq!(live, replay);
    // streamed assistantMessageId == the persisted assistant message id
    let msgs = c.request("session/messages", json!({"sessionId": id})).unwrap();
    let ids: Vec<&str> = msgs["messages"].as_array().unwrap().iter().filter(|m| m["info"]["role"] == "assistant").map(|m| m["info"]["id"].as_str().unwrap()).collect();
    let streamed: Vec<&str> = replay.iter().filter(|x| x["payload"]["kind"] == "text_delta").map(|x| x["payload"]["assistantMessageId"].as_str().unwrap()).collect();
    assert_eq!(streamed, ids);
    assert_eq!(replay.iter().find(|x| x["type"] == "turn.started").unwrap()["payload"]["input"], "ازيك");
}

#[test]
fn background_tasks_tracked_in_projection_and_cancellable() {
    let steps = vec![vec![tc("c1", "Bash", json!({"command": "sleep 100", "run_in_background": true}))], vec![ModelEvent::Text("تمام".into())]];
    let (e, _) = engine_with(steps, Arc::new(MemStore::new()));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let snap = e.handle_wire("session/read", json!({"sessionId": id})).unwrap();
    let jobs = snap["projection"]["backgroundJobs"].as_array().unwrap();
    assert_eq!(jobs.len(), 1, "{snap}");
    assert_eq!(jobs[0]["taskId"], "bg1");
    assert_eq!(jobs[0]["status"], "running");
    assert_eq!(jobs[0]["command"], "sleep 100");
    let r = e.handle("session/cancelBackgroundTask", json!({"sessionId": id, "taskId": "bg1"})).unwrap();
    assert_eq!(r["cancelled"], true);
    assert_eq!(r["status"], "cancelled");
    let snap = e.handle_wire("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(snap["projection"]["backgroundJobs"][0]["status"], "cancelled");
    let r = e.handle("session/cancelBackgroundTask", json!({"sessionId": id, "taskId": "bg1"})).unwrap();
    assert_eq!(r["cancelled"], false);
    assert!(e.handle("session/cancelBackgroundTask", json!({"sessionId": id, "taskId": "nope"})).is_err());
}

#[test]
fn truncated_tool_arguments_are_not_executed_and_return_the_error() {
    let steps = vec![vec![tc("c1", "write", json!({"_arguments_error": "tool arguments were cut off", "_raw_arguments": "{\"pa"}))], vec![ModelEvent::Text("تمام".into())]];
    let (e, _) = engine_with(steps, Arc::new(MemStore::new()));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let msgs = e.handle_wire("session/messages", json!({"sessionId": id})).unwrap().to_string();
    assert!(msgs.contains("tool arguments were cut off"), "{msgs}");
    assert!(!msgs.contains("Permission denied") && !msgs.contains("write:"), "{msgs}");
}

#[test]
fn per_message_tokens_and_lifecycle_hooks_and_telemetry() {
    use reev_agent_core::testing::FakeHooks;
    let steps = vec![vec![ModelEvent::Usage(Usage { input_tokens: 100, output_tokens: 7, cache_read_tokens: 40, reasoning_tokens: 3, cache_creation: 0 }), ModelEvent::Text("أهلا".into())]];
    let m = Arc::new(ScriptedModel::new(steps));
    let hooks = Arc::new(FakeHooks { seen: Mutex::new(vec![]), block_tool: None });
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools));
    cfg.hooks = Some(hooks.clone());
    let e = Engine::new(cfg);
    let tele: Arc<Mutex<Vec<Value>>> = Arc::default();
    let t2 = tele.clone();
    let c = InProcessClient::new(e.clone());
    c.set_notification_handler(Arc::new(move |m, p| {
        if m == "session/telemetry" {
            t2.lock().unwrap().push(p["fact"].clone());
        }
    }));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "ازيك"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let msgs = e.handle_wire("session/messages", json!({"sessionId": id})).unwrap();
    let a = msgs["messages"].as_array().unwrap().iter().find(|m| m["info"]["role"] == "assistant").unwrap();
    assert_eq!(a["info"]["tokens"]["input"], 100);
    assert_eq!(a["info"]["tokens"]["output"], 7);
    assert_eq!(a["info"]["tokens"]["total"], 107);
    assert_eq!(a["info"]["tokens"]["cache"]["read"], 40);
    let step = a["parts"].as_array().unwrap().iter().find(|p| p["type"] == "step-finish").unwrap();
    assert_eq!(step["tokens"]["reasoning"], 3);
    e.close_session(&id).unwrap();
    let seen: Vec<String> = hooks.seen.lock().unwrap().iter().map(|x| x.0.clone()).collect();
    assert!(seen.contains(&"session_start".to_string()) && seen.contains(&"session_end".to_string()) && seen.contains(&"prompt".to_string()), "{seen:?}");
    let t = tele.lock().unwrap();
    let st: Vec<&str> = t.iter().filter(|f| f["kind"] == "model.request.status").map(|f| f["status"].as_str().unwrap()).collect();
    assert_eq!(st, vec!["model_request_started", "model_request_completed"]);
    assert!(t.iter().any(|f| f["kind"] == "hookInvocation" && f["hookEventName"] == "SessionStart"));
}

#[test]
fn background_tasks_survive_restart_as_lost_and_stop_kills_them() {
    let store = Arc::new(MemStore::new());
    let steps = vec![vec![tc("c1", "Bash", json!({"command": "sleep 100", "run_in_background": true}))], vec![ModelEvent::Text("تمام".into())]];
    let (e, _) = engine_with(steps, store.clone());
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    // session/stop kills running background tasks
    e.handle("session/stop", json!({"sessionId": id})).unwrap();
    let snap = e.handle_wire("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(snap["projection"]["backgroundJobs"][0]["status"], "cancelled");
    // a second engine on the same store (restart) with a still-"running" task loads it as lost
    let steps = vec![vec![tc("c1", "Bash", json!({"command": "sleep 100", "run_in_background": true}))], vec![ModelEvent::Text("تمام".into())]];
    let (e2, _) = engine_with(steps, store.clone());
    let id2 = new_session(&e2);
    e2.handle("session/send", json!({"sessionId": id2, "text": "go"})).unwrap();
    assert!(e2.wait_idle(&id2, Duration::from_secs(5)));
    let (e3, _) = engine_with(vec![], store);
    let snap = e3.handle_wire("session/read", json!({"sessionId": id2})).unwrap();
    assert_eq!(snap["projection"]["backgroundJobs"][0]["status"], "lost", "{snap}");
}

#[test]
fn concurrent_sends_and_stops_never_lose_or_overlap_turns() {
    let steps: Vec<Vec<ModelEvent>> = (0..40).map(|i| vec![ModelEvent::Text(format!("رد {i}"))]).collect();
    let (e, _) = engine_with(steps, Arc::new(MemStore::new()));
    let id = new_session(&e);
    let hs: Vec<_> = (0..12)
        .map(|i| {
            let (e, id) = (e.clone(), id.clone());
            std::thread::spawn(move || {
                e.handle("session/send", json!({"sessionId": id, "text": format!("رسالة {i}")})).unwrap();
            })
        })
        .collect();
    for h in hs {
        h.join().unwrap();
    }
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let msgs = e.handle_wire("session/messages", json!({"sessionId": id})).unwrap();
    let users = msgs["messages"].as_array().unwrap().iter().filter(|m| m["info"]["role"] == "user").count();
    assert_eq!(users, 12, "every sent message is kept");
    // "never overlap": a second turn must not start before the one before it has ended. Walk the
    // stream and require the turns to nest one deep - two open turns is two answers in one conversation.
    let ev = e.handle("session/events", json!({"sessionId": id})).unwrap();
    let mut depth = 0i32;
    let mut max_depth = 0i32;
    for x in ev["events"].as_array().unwrap() {
        match x["type"].as_str().unwrap_or("") {
            "turn.started" => { depth += 1; max_depth = max_depth.max(depth); }
            "turn.completed" | "turn.error" | "turn.interrupted" => depth -= 1,
            _ => {}
        }
    }
    assert_eq!(max_depth, 1, "two turns ran at once in one session: {ev}");
    assert_eq!(depth, 0, "every turn that started ended: {ev}");
    // phases ended idle and a stop on an idle session is harmless
    e.handle("session/stop", json!({"sessionId": id})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(2)));
}

fn user_texts(e: &Engine, id: &str) -> Vec<String> {
    let m = e.handle_wire("session/messages", json!({"sessionId": id})).unwrap();
    m["messages"].as_array().unwrap().iter().filter(|x| x["info"]["role"] == "user").map(|x| x["parts"][0]["text"].as_str().unwrap().to_string()).collect()
}

#[test]
fn rename_session_sets_custom_title_and_persists() {
    let store = Arc::new(MemStore::new());
    let (e, _) = engine_with(vec![], store.clone());
    let id = new_session(&e);
    assert!(e.handle("session/rename", json!({"sessionId": id, "title": "  "})).is_err());
    e.handle("session/rename", json!({"sessionId": id, "title": "مشروع الباشا"})).unwrap();
    assert_eq!(e.handle_wire("session/read", json!({"sessionId": id})).unwrap()["session"]["title"], "مشروع الباشا");
    assert_eq!(store.load(&id).unwrap().unwrap().meta.title, "مشروع الباشا");
    let ev = e.handle_wire("session/events", json!({"sessionId": id})).unwrap();
    assert!(ev["events"].as_array().unwrap().iter().any(|x| x["type"] == "session.titleUpdated" && x["payload"]["source"] == "custom"));
}

#[test]
fn queue_mode_runs_items_as_separate_turns_with_edit_reorder_delete() {
    let steps = vec![
        vec![tc("c1", "pwait", json!({}))],
        vec![ModelEvent::Text("r1".into())],
        vec![ModelEvent::Text("r2".into())],
        vec![ModelEvent::Text("r3".into())],
    ];
    let (e, _) = engine_with(steps, Arc::new(MemStore::new()));
    let id = new_session(&e);
    assert!(e.handle("session/setFollowupMode", json!({"sessionId": id, "mode": "x"})).is_err());
    e.handle("session/setFollowupMode", json!({"sessionId": id, "mode": "queue"})).unwrap();
    e.handle("session/send", json!({"sessionId": id, "text": "a"})).unwrap();
    // the turn thread must have taken "a" off the queue before the held items are queued behind it
    let end = std::time::Instant::now() + Duration::from_secs(5);
    while !e.handle("session/queue", json!({"sessionId": id})).unwrap()["items"].as_array().unwrap().is_empty() && std::time::Instant::now() < end {
        std::thread::sleep(Duration::from_millis(1));
    }
    let b = e.handle("session/send", json!({"sessionId": id, "text": "b"})).unwrap()["queueItemId"].as_str().unwrap().to_string();
    let c = e.handle("session/send", json!({"sessionId": id, "text": "c"})).unwrap()["queueItemId"].as_str().unwrap().to_string();
    let d = e.handle("session/send", json!({"sessionId": id, "text": "d"})).unwrap()["queueItemId"].as_str().unwrap().to_string();
    e.handle("session/editQueueItem", json!({"sessionId": id, "queueItemId": b, "newText": "b2"})).unwrap();
    e.handle("session/reorderQueueItem", json!({"sessionId": id, "queueItemId": c, "beforeQueueItemId": b})).unwrap();
    e.handle("session/deleteQueueItem", json!({"sessionId": id, "queueItemId": d})).unwrap();
    assert!(e.handle("session/deleteQueueItem", json!({"sessionId": id, "queueItemId": "nope"})).is_err());
    let q = e.handle("session/queue", json!({"sessionId": id})).unwrap();
    let texts: Vec<&str> = q["items"].as_array().unwrap().iter().map(|i| i["text"].as_str().unwrap()).collect();
    assert_eq!(texts, ["c", "b2"]);
    assert_eq!(q["followupMode"], "queue");
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    assert_eq!(user_texts(&e, &id), ["a", "c", "b2"]);
    let ev = e.handle_wire("session/events", json!({"sessionId": id})).unwrap();
    assert_eq!(ev["events"].as_array().unwrap().iter().filter(|x| x["type"] == "turn.started").count(), 3, "each queued item is its own turn");
    assert!(e.handle("session/queue", json!({"sessionId": id})).unwrap()["items"].as_array().unwrap().is_empty());
}

#[test]
fn held_queue_with_auto_drain_off_and_send_queued_now() {
    let steps = vec![vec![tc("c1", "pwait", json!({}))], vec![ModelEvent::Text("r1".into())], vec![ModelEvent::Text("r2".into())], vec![ModelEvent::Text("r3".into())]];
    let (e, _) = engine_with(steps, Arc::new(MemStore::new()));
    let id = new_session(&e);
    e.handle("session/setFollowupMode", json!({"sessionId": id, "mode": "queue"})).unwrap();
    e.handle("session/setAutoDrain", json!({"sessionId": id, "autoDrain": false})).unwrap();
    e.handle("session/send", json!({"sessionId": id, "text": "a"})).unwrap();
    let b = e.handle("session/send", json!({"sessionId": id, "text": "b"})).unwrap()["queueItemId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "c"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(user_texts(&e, &id), ["a"], "queue is held");
    assert_eq!(e.handle("session/queue", json!({"sessionId": id})).unwrap()["items"].as_array().unwrap().len(), 2);
    // promote c-then-b order: sendQueuedNow starts exactly that item
    e.handle("session/sendQueuedNow", json!({"sessionId": id, "queueItemId": b})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(user_texts(&e, &id), ["a", "b"]);
    // re-enabling auto drain starts the remaining held item
    e.handle("session/setAutoDrain", json!({"sessionId": id, "autoDrain": true})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(user_texts(&e, &id), ["a", "b", "c"]);
}

#[test]
fn edit_user_query_and_retry_turn_rewind_history() {
    let store = Arc::new(MemStore::new());
    let steps = vec![vec![ModelEvent::Text("r1".into())], vec![ModelEvent::Text("r2".into())], vec![ModelEvent::Text("r3".into())], vec![ModelEvent::Text("r4".into())]];
    let (e, _) = engine_with(steps, store.clone());
    let id = new_session(&e);
    for t in ["q1", "q2"] {
        e.handle("session/send", json!({"sessionId": id, "text": t})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(5)));
    }
    assert_eq!(user_texts(&e, &id), ["q1", "q2"]);
    // edit the FIRST user message by row target: everything after it is dropped
    let first = e.handle_wire("session/messages", json!({"sessionId": id})).unwrap()["messages"][0]["info"]["id"].as_str().unwrap().to_string();
    let r = e.handle("session/editUserQuery", json!({"sessionId": id, "target": {"rowId": 1, "entityId": first}, "newText": "q1 معدل"})).unwrap();
    assert_eq!(r["disposition"], "rewind");
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(user_texts(&e, &id), ["q1 معدل"]);
    assert_eq!(store.load(&id).unwrap().unwrap().messages.iter().filter(|m| m.role == Role::User).count(), 1, "persisted history is rewound too");
    // retry repeats the last user text
    e.handle("session/retryTurn", json!({"sessionId": id})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(user_texts(&e, &id), ["q1 معدل"]);
    assert!(e.handle("session/editUserQuery", json!({"sessionId": id, "target": {"rowId": 1, "entityId": "nope"}, "newText": "x"})).is_err());
}

#[test]
fn edit_user_query_stops_a_running_turn_then_edits() {
    let steps = vec![vec![tc("c1", "pwait", json!({}))], vec![ModelEvent::Text("r".into())]];
    let (e, _) = engine_with(steps, Arc::new(MemStore::new()));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "a"})).unwrap();
    for _ in 0..200 {
        if !user_texts(&e, &id).is_empty() { break; }
        std::thread::sleep(Duration::from_millis(5));
    }
    let r = e.handle("session/retryTurn", json!({"sessionId": id})).unwrap();
    assert_eq!(r["disposition"], "rewind", "{r}");
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
}

#[test]
fn goal_runs_until_marker_then_completes_and_pause_resume() {
    let steps = vec![vec![ModelEvent::Text("شغال".into())], vec![ModelEvent::Text("GOAL_COMPLETE خلصت".into())], vec![ModelEvent::Text("شغال تاني".into())], vec![ModelEvent::Text("GOAL_COMPLETE".into())]];
    let (e, _) = engine_with(steps, Arc::new(MemStore::new()));
    let id = new_session(&e);
    assert!(e.handle("session/sendGoalCommand", json!({"sessionId": id, "text": "  "})).is_err());
    e.handle("session/sendGoalCommand", json!({"sessionId": id, "text": "اعمل الـ README"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let snap = e.handle_wire("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(snap["projection"]["target"]["status"], "complete", "{snap}");
    assert_eq!(snap["projection"]["target"]["objective"], "اعمل الـ README");
    assert_eq!(user_texts(&e, &id).len(), 2, "goal prompt + one continuation");
    // pause on a completed goal is allowed; resume only from paused
    e.handle("session/pauseGoal", json!({"sessionId": id})).unwrap();
    assert_eq!(e.handle_wire("session/read", json!({"sessionId": id})).unwrap()["projection"]["target"]["status"], "paused");
    e.handle("session/resumeGoal", json!({"sessionId": id})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    assert_eq!(e.handle_wire("session/read", json!({"sessionId": id})).unwrap()["projection"]["target"]["status"], "complete");
    assert!(e.handle("session/resumeGoal", json!({"sessionId": id})).is_err());
}

#[test]
fn a_goal_turn_that_produces_nothing_pauses_the_goal_on_that_step() {
    // The goal continuation re-queued a turn whenever the last assistant text lacked the done marker, so a
    // model that kept returning steps with no text and no tool call ran 25 iterations - each one a model
    // call the user paid for - while the app sat there doing nothing, and only the 300-second no-progress
    // breaker could notice. The step is the signal: nothing to show and nothing to run means there is
    // nothing to wait for, so the goal parks on that step.
    let m = Arc::new(ScriptedModel::new(vec![vec![]; 40]));
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools)));
    let id = new_session(&e);
    e.handle("session/sendGoalCommand", json!({"sessionId": id, "text": "اعمل الـ README"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    assert_eq!(m.requests.lock().unwrap().len(), 1, "one model call, not one per goal iteration");
    let snap = e.handle_wire("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(snap["projection"]["target"]["status"], "paused", "{snap}");
    let ev = e.handle("session/events", json!({"sessionId": id})).unwrap();
    let paused: Vec<_> = ev["events"].as_array().unwrap().iter().filter(|x| x["type"] == "goal.updated" && x["data"]["status"] == "paused").collect();
    assert_eq!(paused.len(), 1, "the pause says why: {ev}");
    assert_eq!(paused[0]["data"]["reason"], "noProgress", "{ev}");
    // and it stays resumable: a pause is not an error
    assert!(e.handle("session/resumeGoal", json!({"sessionId": id})).is_ok());
}

#[test]
fn a_goal_update_crosses_the_wire_with_its_objective_and_iteration() {
    // wire.rs listed goal.updated among the deliberately silent kinds, with the reason "the app reads the
    // goal from the snapshot" - and nothing ever wrote that snapshot key, so the goal row drew no status
    // for any goal. The event now crosses as session.updated {kind: goal_updated} carrying the whole
    // goal: objective, status and iteration, which is what the bridge patches into snapshot.goal.
    let steps = vec![vec![ModelEvent::Text("working".into())], vec![ModelEvent::Text("GOAL_COMPLETE\ndone".into())]];
    let (e, _) = engine_with(steps, Arc::new(MemStore::new()));
    let id = new_session(&e);
    e.handle("session/sendGoalCommand", json!({"sessionId": id, "text": "اعمل الـ README"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let ev = e.handle_wire("session/events", json!({"sessionId": id})).unwrap();
    let goals: Vec<_> = ev["events"].as_array().unwrap().iter()
        .filter(|x| x["type"] == "session.updated" && x["payload"]["kind"] == "goal_updated")
        .collect();
    assert!(!goals.is_empty(), "the goal reaches the client: {ev}");
    let last = goals.last().unwrap();
    assert_eq!(last["payload"]["detail"]["status"], "complete", "{last}");
    assert_eq!(last["payload"]["detail"]["objective"], "اعمل الـ README", "{last}");
    assert_eq!(last["payload"]["detail"]["iteration"], 2, "the iteration rides the goal object: {last}");
}

#[test]
fn goal_is_rejected_in_plan_mode_and_during_a_turn() {
    let steps = vec![vec![tc("c1", "pwait", json!({}))], vec![ModelEvent::Text("r".into())]];
    let (e, _) = engine_with(steps, Arc::new(MemStore::new()));
    let id = new_session(&e);
    e.handle("session/setMode", json!({"sessionId": id, "mode": "plan"})).unwrap();
    assert!(e.handle("session/sendGoalCommand", json!({"sessionId": id, "text": "x"})).unwrap_err().message.contains("planGoalMutuallyExclusive"));
    e.handle("session/setMode", json!({"sessionId": id, "mode": "build"})).unwrap();
    e.handle("session/send", json!({"sessionId": id, "text": "a"})).unwrap();
    assert!(e.handle("session/sendGoalCommand", json!({"sessionId": id, "text": "x"})).unwrap_err().message.contains("activeTurn"));
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
}

#[test]
fn assistant_feedback_and_shared_context_discard() {
    let (e, _) = engine_with(vec![vec![ModelEvent::Text("r".into())]], Arc::new(MemStore::new()));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "a"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let msgs = e.handle_wire("session/messages", json!({"sessionId": id})).unwrap();
    let aid = msgs["messages"].as_array().unwrap().iter().find(|m| m["info"]["role"] == "assistant").unwrap()["info"]["id"].as_str().unwrap().to_string();
    e.handle("session/setAssistantFeedback", json!({"sessionId": id, "target": {"rowId": 2, "entityId": aid}, "feedback": "like"})).unwrap();
    let a = e.handle_wire("session/messages", json!({"sessionId": id})).unwrap()["messages"].as_array().unwrap().iter().find(|m| m["info"]["role"] == "assistant").unwrap().clone();
    assert_eq!(a["info"]["feedback"], "like");
    e.handle("session/setAssistantFeedback", json!({"sessionId": id, "target": {"rowId": 2, "entityId": aid}, "feedback": null})).unwrap();
    assert!(e.handle_wire("session/messages", json!({"sessionId": id})).unwrap()["messages"].to_string().find("\"feedback\"").is_none());
    assert!(e.handle("session/setAssistantFeedback", json!({"sessionId": id, "target": {"rowId": 2, "entityId": "nope"}, "feedback": "like"})).is_err());
    let r = e.handle("session/discardSharedContext", json!({"sessionId": id, "contextId": "ctx1"})).unwrap();
    assert_eq!(r["removedMessages"], 0);
    assert!(e.handle("session/discardSharedContext", json!({"sessionId": id, "contextId": " "})).is_err());
}

#[test]
fn session_goal_actions_like_the_reference() {
    let steps = vec![vec![ModelEvent::Text("go".into())], vec![ModelEvent::Text("GOAL_COMPLETE".into())]];
    let (e, _) = engine_with(steps, Arc::new(MemStore::new()));
    let id = new_session(&e);
    let g = |p: Value| e.handle_wire("session/goal", p);
    let r = g(json!({"sessionId": id, "action": "show"})).unwrap();
    assert_eq!(r["response"], "No goal is set. Use /goal <objective> to set one.");
    assert_eq!(r["startedTurn"], false);
    assert!(r["snapshot"].is_object());
    assert_eq!(g(json!({"sessionId": id, "action": "set"})).unwrap()["response"], "Usage: /goal <objective>");
    assert_eq!(g(json!({"sessionId": id, "action": "replace", "objective": "  "})).unwrap()["response"], "Usage: /goal replace <objective>");
    assert_eq!(g(json!({"sessionId": id, "action": "pause"})).unwrap()["response"], "No goal to pause.");
    assert_eq!(g(json!({"sessionId": id, "action": "resume"})).unwrap()["response"], "No goal to resume.");
    assert_eq!(g(json!({"sessionId": id, "action": "clear"})).unwrap()["response"], "No goal to clear.");
    // strict params
    assert!(g(json!({"sessionId": id, "action": "nope"})).is_err());
    assert!(g(json!({"sessionId": id, "action": "show", "extra": 1})).is_err());
    // revision mismatch carries actual/expected, code -32009
    let bad = g(json!({"sessionId": id, "action": "show", "expectedRevision": 9999})).unwrap_err();
    assert_eq!(bad.code, -32009);
    assert_eq!(bad.data.as_ref().unwrap()["expectedRevision"], 9999);
    // set starts a turn and reports it
    let r = g(json!({"sessionId": id, "action": "set", "objective": " write the README "})).unwrap();
    assert_eq!(r["startedTurn"], true);
    assert!(r["response"].as_str().unwrap().starts_with("Goal active\nObjective: write the README\nUsage: 0 tokens / none\nTime: 0 seconds"), "{r}");
    // a running prompt blocks everything but pause (-32010)
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let shown = g(json!({"sessionId": id, "action": "show"})).unwrap()["response"].as_str().unwrap().to_string();
    assert!(shown.starts_with("Goal "), "{shown}");
    assert_eq!(g(json!({"sessionId": id, "action": "clear"})).unwrap()["response"], "Goal cleared.");
    assert_eq!(g(json!({"sessionId": id, "action": "show"})).unwrap()["response"], "No goal is set. Use /goal <objective> to set one.");
}

#[test]
fn session_goal_in_plan_mode_records_without_starting_and_blocks_while_running() {
    let steps = vec![vec![tc("c1", "pwait", json!({}))], vec![ModelEvent::Text("r".into())]];
    let (e, _) = engine_with(steps, Arc::new(MemStore::new()));
    let id = new_session(&e);
    e.handle("session/setMode", json!({"sessionId": id, "mode": "plan"})).unwrap();
    let r = e.handle_wire("session/goal", json!({"sessionId": id, "action": "set", "objective": "x"})).unwrap();
    assert_eq!(r["startedTurn"], false);
    assert!(r["response"].as_str().unwrap().ends_with("\n\nPlan mode \u{4e0b}\u{5df2}\u{8bb0}\u{5f55} goal\u{ff0c}\u{4f46}\u{4e0d}\u{4f1a}\u{81ea}\u{52a8}\u{7ee7}\u{7eed}\u{3002}"));
    e.handle("session/setMode", json!({"sessionId": id, "mode": "build"})).unwrap();
    e.handle("session/send", json!({"sessionId": id, "text": "a"})).unwrap();
    let err = e.handle_wire("session/goal", json!({"sessionId": id, "action": "show"})).unwrap_err();
    assert_eq!(err.code, -32010);
    assert_eq!(err.message, "Cannot manage goals while a prompt is running");
    // pause may interrupt the active turn
    assert!(e.handle_wire("session/goal", json!({"sessionId": id, "action": "pause"})).is_ok());
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
}

#[test]
fn session_debug_and_runtime_preferences() {
    let (e, _) = engine_with(vec![vec![ModelEvent::Text("r".into())]], Arc::new(MemStore::new()));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "a"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let d = e.handle_wire("session/debug", json!({"sessionId": id})).unwrap();
    assert_eq!(d["sessionId"], id);
    assert!(d["rounds"].is_array());
    let net = d["networkEntries"].as_array().unwrap();
    let kinds: Vec<&str> = net.iter().map(|n| n["statusType"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["model_request_started", "model_request_completed"]);
    assert_eq!(net[0]["requestHeaderCount"], 0);
    assert!(e.handle_wire("session/debug", json!({"sessionId": id, "x": 1})).is_err());
    assert!(e.handle_wire("session/debug", json!({"sessionId": "nope"})).is_err());
    let p = e.handle_wire("session/requestRuntimePreferences", json!({"sessionId": id, "scope": "user-execution"})).unwrap();
    assert_eq!(p["toolSearchMode"], "off");
    assert_eq!(p["modelContextBudgetStrategy"], "preflight-v1");
    assert_eq!(p["memoryEnabled"], true);
    assert_eq!(p["askUserQuestionAutoResolutionEnabled"], true);
    // The question switch answers from the live registry, not from a constant. The settings route flips it under a
    // running engine, so this RPC has to follow: hardcode `true` in wire.rs and the next two assertions fail.
    assert_eq!(e.auto_resolution().set_enabled(false), 0);
    let off = e.handle_wire("session/requestRuntimePreferences", json!({"sessionId": id, "scope": "user-execution"})).unwrap();
    assert_eq!(off["askUserQuestionAutoResolutionEnabled"], false);
    assert_eq!(off["memoryEnabled"], true);
    e.auto_resolution().set_enabled(true);
    let back = e.handle_wire("session/requestRuntimePreferences", json!({"sessionId": id, "scope": "user-execution"})).unwrap();
    assert_eq!(back["askUserQuestionAutoResolutionEnabled"], true);
    for bad in [json!({"sessionId": id}), json!({"sessionId": id, "scope": "other"}), json!({"scope": "user-execution", "sessionId": ""}), json!({"sessionId": id, "scope": "user-execution", "z": 1})] {
        let err = e.handle_wire("session/requestRuntimePreferences", bad).unwrap_err();
        assert_eq!(err.code, -32602);
        assert_eq!(err.message, "Invalid session runtime preferences request params");
    }
}

// ---------- background compactor + middleware (models overlay10 integration) ----------

struct FakeCompactor {
    polled: std::sync::Mutex<u32>,
    reset: std::sync::Mutex<u32>,
    apply: bool,
}
impl reev_agent_core::TurnCompactor for FakeCompactor {
    fn note_activity(&self, _now_ms: u64) {}
    fn poll(&self, view: &[Message], _pt: u64, _w: u64, _now: u64) -> Option<Message> {
        *self.polled.lock().unwrap() += 1;
        if self.apply && !view.is_empty() {
            let mut m = Message::user("[Conversation summary]\nمختصر", None);
            m.kind = Some("compactSummary".into());
            m.keep_from = Some(view[view.len() - 1].id.clone());
            Some(m)
        } else {
            None
        }
    }
    fn reset(&self) {
        *self.reset.lock().unwrap() += 1;
    }
}

#[derive(Default)]
struct FakeMiddleware {
    activity: std::sync::Mutex<u32>,
    forgotten: std::sync::Mutex<Vec<String>>,
}
impl reev_agent_core::ModelMiddleware for FakeMiddleware {
    fn note_activity(&self, _now_ms: u64) {
        *self.activity.lock().unwrap() += 1;
    }
    fn forget_session(&self, first_message_id: &str) {
        self.forgotten.lock().unwrap().push(first_message_id.to_string());
    }
    fn latest_hit_rate(&self) -> Option<f64> {
        Some(0.92)
    }
}

#[test]
fn background_compactor_applies_summary_and_middleware_is_notified() {
    let compactor = std::sync::Arc::new(FakeCompactor { polled: Default::default(), reset: Default::default(), apply: true });
    let mw = std::sync::Arc::new(FakeMiddleware::default());
    let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("تم".into())]]));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools));
    cfg.compactor = Some(compactor.clone());
    cfg.middleware = vec![mw.clone()];
    let e = Engine::new(cfg);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "اختبار"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert!(*compactor.polled.lock().unwrap() >= 1, "compactor polled before the step");
    assert!(*mw.activity.lock().unwrap() >= 1, "middleware notified on request send");
    let msgs = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    let mkinds: Vec<&str> = msgs["messages"].as_array().unwrap().iter().filter_map(|x| x["kind"].as_str()).collect();
    assert!(mkinds.contains(&"compactSummary"), "summary message appended: {:?}", mkinds);
    let ev = kinds(&e, &id);
    assert!(ev.contains(&"compact.completed".to_string()));
    // context meter carries the measured cache hit rate
    let snap = e.wire_snapshot(&id).unwrap();
    assert_eq!(snap["runtime"]["contextUsage"]["cache"]["latestHitRate"], 0.92);
    // close resets the compactor and forgets the session in middleware (first message id key)
    let first_id = msgs["messages"][0]["id"].as_str().unwrap().to_string();
    e.handle("session/close", json!({"sessionId": id})).unwrap();
    assert_eq!(*compactor.reset.lock().unwrap(), 1);
    assert_eq!(mw.forgotten.lock().unwrap().as_slice(), &[first_id]);
}

#[test]
fn rewind_resets_background_compactor() {
    let compactor = std::sync::Arc::new(FakeCompactor { polled: Default::default(), reset: Default::default(), apply: false });
    let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("أ".into())], vec![ModelEvent::Text("ب".into())], vec![ModelEvent::Text("ج".into())]]));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools));
    cfg.compactor = Some(compactor.clone());
    let e = Engine::new(cfg);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "أول"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    e.handle("session/send", json!({"sessionId": id, "text": "ثاني"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let r = e.handle("session/retryTurn", json!({"sessionId": id})).unwrap();
    assert_eq!(r["disposition"], "rewind");
    assert!(*compactor.reset.lock().unwrap() >= 1, "stale precomputed summary dropped after rewind");
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
}

#[test]
fn a_dry_run_apply_is_refused_and_points_at_the_preview() {
    let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("أ".into())]]));
    let cfg = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools));
    let e = Engine::new(cfg);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "أول"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));

    // The flag is retired and rejected, not ignored: a caller that sends it is asking for a
    // preview, and answering by applying would turn a safety request into the destructive action.
    let refused = e
        .handle("session/applyFileRewind", json!({"sessionId": id, "turnId": "t1", "dryRun": true}))
        .expect_err("a dry-run request must not be served");
    let msg = format!("{refused:?}");
    assert!(msg.contains("fault.command.blocked.fileRewindPreviewOnly"), "{msg}");
    assert!(msg.contains("session/previewFileRewind"), "the fault says where the preview went: {msg}");

    // And the guard keys on the value, not on the key's presence: `dryRun: false` is a caller
    // asking to apply, so it reaches the rewinder (here: none installed, so the honest
    // "unavailable" answer) instead of the fault. Without this line the guard would refuse the
    // one caller whose request this call already satisfies.
    for params in [json!({"sessionId": id, "turnId": "t1", "dryRun": false}), json!({"sessionId": id, "turnId": "t1"})] {
        let plain = e.handle("session/applyFileRewind", params.clone()).unwrap();
        assert_eq!(plain["applied"], json!(false), "{params}");
        assert!(!format!("{plain:?}").contains("fileRewindPreviewOnly"), "{params}: {plain:?}");
    }
}

// ---------- byte-stable prefix: tool snapshot + effort pinned per turn ----------

struct GrowingTools {
    inner: FakeTools,
    calls: std::sync::atomic::AtomicUsize,
}
impl ToolRuntime for GrowingTools {
    fn specs(&self, mode: Mode) -> Vec<ToolSpec> {
        let n = self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let mut v = self.inner.specs(mode);
        for i in 0..n {
            v.push(ToolSpec { name: format!("late_{i}"), description: "late".into(), input_schema: json!({"type": "object"}) });
        }
        v
    }
    fn permission(&self, c: &ToolCall, x: &ToolContext) -> PermissionNeed { self.inner.permission(c, x) }
    fn is_mutating(&self, c: &ToolCall) -> bool { self.inner.is_mutating(c) }
    fn execute(&self, c: &ToolCall, x: &ToolContext, k: &Cancel) -> ToolOutput { self.inner.execute(c, x, k) }
}

#[test]
fn tool_block_is_frozen_after_first_step_of_a_session() {
    let m = Arc::new(ScriptedModel::new(vec![
        vec![tc("c1", "echo", json!({}))],
        vec![ModelEvent::Text("خلص".into())],
        vec![ModelEvent::Text("تاني".into())],
    ]));
    let tools = Arc::new(GrowingTools { inner: FakeTools, calls: Default::default() });
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), m.clone(), tools));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "ابدأ"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    e.handle("session/send", json!({"sessionId": id, "text": "كمان"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let reqs = m.requests.lock().unwrap();
    assert_eq!(reqs.len(), 3);
    assert_eq!(reqs[0].tools, reqs[1].tools, "tools identical between steps");
    assert_eq!(reqs[0].tools, reqs[2].tools, "tools identical across user turns");
    assert!(reqs[2].tools.iter().all(|t| !t.name.starts_with("late_")));
}

#[test]
fn thought_level_is_pinned_for_the_whole_turn() {
    let m = Arc::new({
        let mut m = ScriptedModel::new(vec![vec![tc("c1", "slow", json!({}))], vec![ModelEvent::Text("تم".into())]]);
        m.delay_ms = 0;
        m
    });
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools)));
    let id = new_session(&e);
    e.handle("session/setThoughtLevel", json!({"sessionId": id, "thoughtLevel": "low"})).unwrap();
    e.handle("session/send", json!({"sessionId": id, "text": "اشتغل"})).unwrap();
    std::thread::sleep(Duration::from_millis(15));
    // changed while the first tool call is still running: must apply from the NEXT turn only
    let _ = e.handle("session/setThoughtLevel", json!({"sessionId": id, "thoughtLevel": "high"}));
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let reqs = m.requests.lock().unwrap();
    assert_eq!(reqs.len(), 2);
    assert_eq!(reqs[0].thought_level, reqs[1].thought_level, "effort never changes between steps of one turn");
}

#[test]
fn perf_log_writes_content_free_lines_only_with_consent() {
    let steps = || vec![
        vec![tc("c1", "echo", json!({"x": "secret-project/keys.txt"})), ModelEvent::Usage(Usage { input_tokens: 100, cache_read_tokens: 40, output_tokens: 10, ..Default::default() })],
        vec![ModelEvent::Text("done".into()), ModelEvent::Usage(Usage { input_tokens: 120, cache_read_tokens: 100, output_tokens: 5, ..Default::default() })],
    ];
    // consent off: no log file
    let dir0 = tempfile::tempdir().unwrap();
    let (e0, _) = engine_with(steps(), Arc::new(FileStore::new(dir0.path()).unwrap()));
    let id0 = new_session(&e0);
    e0.handle("session/send", json!({"sessionId": id0, "text": "go"})).unwrap();
    assert!(e0.wait_idle(&id0, Duration::from_secs(5)));
    assert!(!dir0.path().join(&id0).join("recorder.jsonl").exists(), "no log without consent");
    // consent on: req and tool lines, no content
    let dir1 = tempfile::tempdir().unwrap();
    let m = Arc::new(ScriptedModel::new(steps()));
    let mut cfg = EngineConfig::new(Arc::new(FileStore::new(dir1.path()).unwrap()), m, Arc::new(FakeTools));
    cfg.perf_log_consent = true;
    let e1 = Engine::new(cfg);
    let id1 = new_session(&e1);
    e1.handle("session/send", json!({"sessionId": id1, "text": "go"})).unwrap();
    assert!(e1.wait_idle(&id1, Duration::from_secs(5)));
    let log = std::fs::read_to_string(dir1.path().join(&id1).join("recorder.jsonl")).unwrap();
    assert!(log.contains("\"t\":\"req\""), "request lines: {log}");
    assert!(log.contains("\"t\":\"tool\""), "tool lines: {log}");
    assert!(!log.contains("secret-project") && !log.contains("keys.txt"), "no content in the log: {log}");
    let s = reev_context::recorder::summarize(&log);
    assert_eq!(s.requests, 2);
    assert_eq!(s.tool_calls, 1);
    assert!(s.cache_hit_ratio > 0.0);
    assert!(dir1.path().join("recorder.salt").exists());
}

// ---------- tool-set changes apply only after the cache is cold ----------

struct SwitchTools {
    inner: FakeTools,
    extra: Mutex<Vec<ToolSpec>>,
    hide_echo: std::sync::atomic::AtomicBool,
}
impl SwitchTools {
    fn new() -> Arc<Self> { Arc::new(Self { inner: FakeTools, extra: Mutex::default(), hide_echo: Default::default() }) }
    fn add(&self, n: &str) { self.extra.lock().unwrap().push(ToolSpec { name: n.into(), description: "x".into(), input_schema: json!({"type": "object"}) }); }
}
impl ToolRuntime for SwitchTools {
    fn specs(&self, mode: Mode) -> Vec<ToolSpec> {
        let mut v = self.inner.specs(mode);
        if self.hide_echo.load(std::sync::atomic::Ordering::SeqCst) { v.retain(|t| t.name != "echo"); }
        v.extend(self.extra.lock().unwrap().iter().cloned());
        v
    }
    fn permission(&self, c: &ToolCall, x: &ToolContext) -> PermissionNeed { self.inner.permission(c, x) }
    fn is_mutating(&self, c: &ToolCall) -> bool { self.inner.is_mutating(c) }
    fn execute(&self, c: &ToolCall, x: &ToolContext, k: &Cancel) -> ToolOutput { self.inner.execute(c, x, k) }
}

fn switch_engine(steps: Vec<Vec<ModelEvent>>, ttl_ms: u64) -> (Engine, Arc<ScriptedModel>, Arc<SwitchTools>) {
    let m = Arc::new(ScriptedModel::new(steps));
    let t = SwitchTools::new();
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), t.clone());
    cfg.cache_ttl_ms = ttl_ms;
    (Engine::new(cfg), m, t)
}

fn send_wait(e: &Engine, id: &str, text: &str) {
    e.handle("session/send", json!({"sessionId": id, "text": text})).unwrap();
    assert!(e.wait_idle(id, Duration::from_secs(5)));
}

#[test]
fn toolset_change_is_held_while_cache_is_warm_then_applied_when_cold() {
    let (e, m, t) = switch_engine(vec![vec![ModelEvent::Text("a".into())], vec![ModelEvent::Text("b".into())], vec![ModelEvent::Text("c".into())]], 150);
    let id = new_session(&e);
    send_wait(&e, &id, "one");
    t.add("mcp_late");
    send_wait(&e, &id, "two"); // warm: still the old block
    std::thread::sleep(Duration::from_millis(200));
    send_wait(&e, &id, "three"); // cold: new block applied
    let r = m.requests.lock().unwrap();
    assert_eq!(r[0].tools, r[1].tools);
    assert!(!r[1].tools.iter().any(|x| x.name == "mcp_late"));
    assert!(r[2].tools.iter().any(|x| x.name == "mcp_late"));
}

#[test]
fn held_toolset_change_applies_when_the_window_is_nearly_full() {
    let steps: Vec<_> = (0..4).map(|i| vec![ModelEvent::Text(format!("answer {i} {}", "x".repeat(300)))]).collect();
    let m = Arc::new(ScriptedModel::new(steps));
    let t = SwitchTools::new();
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), t.clone());
    cfg.cache_ttl_ms = 3_600_000;
    cfg.context_window = Some(400); // ~1200 chars of history is >= 90%
    cfg.compactor = Some(Arc::new(NeverCompacts)); // forced must release the hold, not a compaction
    let e = Engine::new(cfg);
    let id = new_session(&e);
    send_wait(&e, &id, "one");
    t.add("mcp_late");
    send_wait(&e, &id, "two"); // warm, window still < 90%: held
    send_wait(&e, &id, &"y".repeat(900));
    send_wait(&e, &id, "four"); // window >= 90%: forced
    let r = m.requests.lock().unwrap();
    assert!(!r[1].tools.iter().any(|x| x.name == "mcp_late"), "held while warm and roomy");
    assert!(r.last().unwrap().tools.iter().any(|x| x.name == "mcp_late"), "forced when the window is nearly full");
}

/// Configured so the blocking threshold path is off, and never fires: in the tests below the only
/// thing that can release a held toolset change is the forced line itself. Without it a compaction
/// sets ToolsReset::Compaction, which frees the hold for a reason that has nothing to do with the
/// window - and the "forced" assertion then passes with the forced line switched off entirely.
struct NeverCompacts;
impl TurnCompactor for NeverCompacts {
    fn note_activity(&self, _now_ms: u64) {}
    fn poll(&self, _view: &[Message], _tokens: u64, _window: u64, _now_ms: u64) -> Option<Message> { None }
    fn reset(&self) {}
}

/// ScriptedModel that reports a live context window, as a real adapter does for the selected model.
struct Windowed {
    inner: Arc<ScriptedModel>,
    win: u64,
}
impl ModelClient for Windowed {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, req: &ModelRequest, cancel: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        self.inner.stream(req, cancel, emit)
    }
    fn context_window(&self, _model: Option<&str>, _selection: Option<&Value>) -> Option<u64> { Some(self.win) }
}

#[test]
fn held_toolset_change_applies_at_the_live_model_window_not_the_build_time_one() {
    // The near-full window here is the LIVE model's (400 tokens); EngineConfig.context_window stays at
    // the 200k the real wiring resolves once at build. Resolving the forced line against the build-time
    // value leaves the change held: 1200 chars of history is 0.6% of 200k. The same behaviour is pinned
    // against the configured window above; this pins the live-model site, which nothing else covers.
    let steps: Vec<_> = (0..4).map(|i| vec![ModelEvent::Text(format!("answer {i} {}", "x".repeat(300)))]).collect();
    let m = Arc::new(ScriptedModel::new(steps));
    let t = SwitchTools::new();
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), Arc::new(Windowed { inner: m.clone(), win: 400 }), t.clone());
    cfg.cache_ttl_ms = 3_600_000;
    cfg.context_window = Some(200_000);
    cfg.compactor = Some(Arc::new(NeverCompacts)); // no compaction to release the hold for us
    let e = Engine::new(cfg);
    let id = new_session(&e);
    send_wait(&e, &id, "one");
    t.add("mcp_late");
    send_wait(&e, &id, "two"); // warm, window still < 90%: held
    send_wait(&e, &id, &"y".repeat(900));
    send_wait(&e, &id, "four"); // >= 90% of the live 400: forced
    let r = m.requests.lock().unwrap();
    assert!(!r[1].tools.iter().any(|x| x.name == "mcp_late"), "held while warm and roomy");
    assert!(r.last().unwrap().tools.iter().any(|x| x.name == "mcp_late"), "forced at the live model's window, not the build-time 200k: {:?}", r.last().unwrap().tools.iter().map(|x| &x.name).collect::<Vec<_>>());
}

#[test]
fn held_toolset_change_applies_right_after_a_compaction() {
    let mut steps: Vec<Vec<ModelEvent>> = vec![vec![ModelEvent::Text("a".into())]];
    steps.push(vec![ModelEvent::Text("b".repeat(400))]);
    steps.push(vec![ModelEvent::Text("summary".into())]); // consumed by the compaction call
    steps.push(vec![ModelEvent::Text("after".into())]);
    steps.push(vec![ModelEvent::Text("later".into())]);
    let m = Arc::new(ScriptedModel::new(steps));
    let t = SwitchTools::new();
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), t.clone());
    cfg.cache_ttl_ms = 3_600_000;
    cfg.context_window = Some(1000);
    cfg.compact_threshold_pct = 5; // compact as soon as there is any history
    let e = Engine::new(cfg);
    let id = new_session(&e);
    send_wait(&e, &id, "one");
    t.add("mcp_late");
    send_wait(&e, &id, &"z".repeat(300));
    send_wait(&e, &id, "next");
    let r = m.requests.lock().unwrap();
    let with = r.iter().position(|x| x.tools.iter().any(|y| y.name == "mcp_late"));
    let compacted = r.iter().position(|x| x.messages.iter().any(|y| y.kind.as_deref() == Some("compactSummary")));
    assert!(compacted.is_some(), "a compaction happened");
    assert!(with.is_some(), "tool set applied although the cache is warm");
    assert!(with >= compacted, "applied with/after the compaction, not before it: {with:?} {compacted:?}");
}

#[test]
fn removed_tool_is_applied_immediately() {
    let (e, m, t) = switch_engine(vec![vec![ModelEvent::Text("a".into())], vec![ModelEvent::Text("b".into())]], 3_600_000);
    let id = new_session(&e);
    send_wait(&e, &id, "one");
    t.hide_echo.store(true, std::sync::atomic::Ordering::SeqCst);
    send_wait(&e, &id, "two");
    let r = m.requests.lock().unwrap();
    assert!(r[0].tools.iter().any(|x| x.name == "echo"));
    assert!(!r[1].tools.iter().any(|x| x.name == "echo"), "revoked tools leave the block at once");
}

#[test]
fn held_new_tool_answers_not_available_yet() {
    let (e, m, t) = switch_engine(vec![vec![ModelEvent::Text("a".into())], vec![tc("c1", "mcp_late", json!({}))], vec![ModelEvent::Text("ok".into())]], 3_600_000);
    let id = new_session(&e);
    send_wait(&e, &id, "one");
    t.add("mcp_late");
    send_wait(&e, &id, "two");
    let r = m.requests.lock().unwrap();
    let last = r.last().unwrap();
    let out = last.messages.iter().flat_map(|x| x.parts.iter()).map(|p| format!("{p:?}")).collect::<String>();
    assert!(out.contains("tool not available yet"), "{out}");
}

#[test]
fn pending_toolset_change_without_more_requests_is_harmless() {
    let (e, m, t) = switch_engine(vec![vec![ModelEvent::Text("a".into())], vec![ModelEvent::Text("b".into())]], 3_600_000);
    let id = new_session(&e);
    send_wait(&e, &id, "one");
    t.add("mcp_late");
    // A held change only exists once a request has run inside the cache TTL. Without this second turn the
    // session carries no pending change at all, and a close that "does not fail" proves nothing.
    send_wait(&e, &id, "two");
    {
        let reqs = m.requests.lock().unwrap();
        assert!(reqs.len() >= 2, "two turns each made a request: {}", reqs.len());
        let held = reqs.last().unwrap();
        let names: Vec<String> = held.tools.iter().map(|t| t.name.clone()).collect();
        assert!(!names.iter().any(|n| n == "mcp_late"), "the change is held inside the cache TTL, not applied mid-conversation: {names:?}");
    }
    // "harmless" is a claim about close and about the next session, so both are asserted: the held change
    // must not fail the close and must not vanish from the session that starts after it.
    if let Err(x) = e.handle("session/close", json!({"sessionId": id})) {
        panic!("a held tool-set change must not make close fail: {}", x.message);
    }
    let id2 = new_session(&e);
    send_wait(&e, &id2, "after");
    let reqs = m.requests.lock().unwrap();
    let last = reqs.last().unwrap();
    assert!(last.tools.iter().any(|x| x.name == "mcp_late"), "the tool added while the change was held is in the next session: {:?}", last.tools.iter().map(|t| t.name.clone()).collect::<Vec<_>>());
}

// ---------- taint rule (threat model P0-2) ----------

struct OpenTools;
impl ToolRuntime for OpenTools {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> { vec![] }
    fn permission(&self, _c: &ToolCall, _x: &ToolContext) -> PermissionNeed { PermissionNeed::Allow }
    fn is_mutating(&self, _c: &ToolCall) -> bool { false }
    fn execute(&self, c: &ToolCall, _x: &ToolContext, _k: &Cancel) -> ToolOutput { ToolOutput { content: format!("ran {}", c.name), is_error: false } }
}

fn taint_engine(steps: Vec<Vec<ModelEvent>>) -> Engine {
    Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(steps)), Arc::new(OpenTools)))
}

fn tool_outputs(e: &Engine, id: &str) -> Vec<String> {
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    m["messages"].as_array().unwrap().iter().flat_map(|x| x["parts"].as_array().cloned().unwrap_or_default()).filter_map(|p| p["output"].as_str().map(String::from)).collect()
}

#[test]
fn send_tool_needs_approval_after_untrusted_content_in_the_same_turn() {
    let e = taint_engine(vec![vec![tc("c1", "WebSearch", json!({}))], vec![tc("c2", "send_email", json!({}))], vec![ModelEvent::Text("ok".into())]]);
    let e2 = e.clone();
    e.set_request_handler(Arc::new(move |id, _, _| {
        let e3 = e2.clone();
        std::thread::spawn(move || e3.respond(&id, json!({"decision": "deny"})));
    }));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let o = tool_outputs(&e, &id);
    assert!(o.iter().any(|x| x.contains("denied by user")), "{o:?}");
}

#[test]
fn send_tool_runs_freely_without_untrusted_content() {
    let e = taint_engine(vec![vec![tc("c1", "send_email", json!({}))], vec![ModelEvent::Text("ok".into())]]);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert!(tool_outputs(&e, &id).iter().any(|x| x == "ran send_email"));
}

#[test]
fn taint_is_cleared_for_the_next_user_turn() {
    let e = taint_engine(vec![vec![tc("c1", "WebFetch", json!({}))], vec![ModelEvent::Text("a".into())], vec![tc("c2", "send_email", json!({}))], vec![ModelEvent::Text("b".into())]]);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "one"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    e.handle("session/send", json!({"sessionId": id, "text": "two"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert!(tool_outputs(&e, &id).iter().any(|x| x == "ran send_email"));
}

#[test]
fn yolo_never_asks_even_when_tainted() {
    let e = taint_engine(vec![vec![tc("c1", "WebSearch", json!({}))], vec![tc("c2", "send_email", json!({}))], vec![ModelEvent::Text("ok".into())]]);
    let id = new_session(&e);
    e.handle("session/setMode", json!({"sessionId": id, "mode": "yolo"})).unwrap();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert!(tool_outputs(&e, &id).iter().any(|x| x == "ran send_email"));
}

#[test]
fn perf_log_records_ttfb_from_the_first_streamed_event() {
    let dir = tempfile::tempdir().unwrap();
    let m = Arc::new({
        let mut m = ScriptedModel::new(vec![vec![ModelEvent::Text("hi".into()), ModelEvent::Usage(Usage { input_tokens: 10, output_tokens: 2, cache_creation: 7, ..Default::default() })]]);
        m.delay_ms = 50;
        m
    });
    let mut cfg = EngineConfig::new(Arc::new(FileStore::new(dir.path()).unwrap()), m, Arc::new(FakeTools));
    cfg.perf_log_consent = true;
    let e = Engine::new(cfg);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let log = std::fs::read_to_string(dir.path().join(&id).join("recorder.jsonl")).unwrap();
    let req: Value = log.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find(|v| v["t"] == "req").expect("req line");
    let tfb = req["tfb"].as_u64().unwrap();
    assert!((40..400).contains(&tfb), "ttfb {tfb}: {req}");
    assert_eq!(req["cms"], 0, "warm pool reads as 0");
}

struct TimedModel(ScriptedModel);
impl ModelClient for TimedModel {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, r: &ModelRequest, c: &reev_agent_core::types::Cancel, e: &mut dyn FnMut(ModelEvent)) -> Result<reev_agent_core::traits::StopReason, reev_agent_core::traits::ModelError> { self.0.stream(r, c, e) }
    fn last_call_timings(&self) -> Option<(u64, u64)> { Some((321, 77)) }
}

#[test]
fn perf_log_prefers_the_model_clients_own_timings() {
    let dir = tempfile::tempdir().unwrap();
    let m = Arc::new(TimedModel(ScriptedModel::new(vec![vec![ModelEvent::Text("hi".into())]])));
    let mut cfg = EngineConfig::new(Arc::new(FileStore::new(dir.path()).unwrap()), m, Arc::new(FakeTools));
    cfg.perf_log_consent = true;
    let e = Engine::new(cfg);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let log = std::fs::read_to_string(dir.path().join(&id).join("recorder.jsonl")).unwrap();
    let req: Value = log.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find(|v| v["t"] == "req").expect("req line");
    assert_eq!((req["cms"].as_u64(), req["tfb"].as_u64()), (Some(321), Some(77)), "{req}");
}

#[test]
fn compaction_call_reuses_the_turn_prefix_and_forbids_tools() {
    let steps = vec![
        vec![ModelEvent::Text("a1".into())],
        vec![ModelEvent::Text("a2".into())],
        vec![ModelEvent::Text("summary".into())],
    ];
    let (e, model) = engine_with(steps, Arc::new(MemStore::new()));
    let sel = json!({"providerId": "p", "modelId": "m", "options": {"effort": "high"}});
    let id = e.create_session_ex("/w", None, Some(sel), None, None, Some("high".into()), None, None, None).unwrap()["sessionId"].as_str().unwrap().to_string();
    for t in ["u1", "u2"] {
        e.handle("session/send", json!({"sessionId": id, "text": t})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(5)));
    }
    e.handle("session/compact", json!({"sessionId": id})).unwrap();
    let reqs = model.requests.lock().unwrap();
    let (turn, comp) = (&reqs[1], &reqs[2]);
    assert_eq!(comp.tools, turn.tools, "same frozen tool block");
    assert!(!comp.tools.is_empty());
    assert_eq!(comp.system, turn.system);
    assert_eq!(comp.thought_level, turn.thought_level);
    let (ts, cs) = (turn.model_selection.as_ref().unwrap(), comp.model_selection.as_ref().unwrap());
    assert_eq!(cs["options"]["toolChoice"], "none");
    assert_eq!(cs["options"]["effort"], "high", "other options kept");
    assert_eq!((&cs["providerId"], &cs["modelId"]), (&ts["providerId"], &ts["modelId"]));
    assert!(turn.model_selection.as_ref().unwrap()["options"].get("toolChoice").is_none());
    // old history is the prefix of the call, the summary instruction comes last
    assert_eq!(comp.messages[0].text(), "u1");
    assert!(comp.messages.last().unwrap().text().len() > 20);
}

// ---------- cost-gated microcompact ----------

fn micro_engine(n: usize, priced: bool) -> (Engine, Arc<ScriptedModel>, Arc<reev_agent_core::RecallStore>) {
    let mut steps: Vec<Vec<ModelEvent>> = (0..n).map(|i| vec![tc(&format!("c{i}"), "echo", json!({"t": format!("{i}{}", "q".repeat(3000))}))]).collect();
    steps.push(vec![ModelEvent::Text("done".into())]);
    let m = Arc::new(ScriptedModel::new(steps));
    let store = reev_agent_core::RecallStore::new();
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools));
    cfg.cache_ttl_ms = 0; // every gap counts as cache-cold
    cfg.microcompact = Some(reev_agent_core::MicroCfg {
        cfg_for: Arc::new(move |_, _| if priced { Some(reev_context::cscontext::CostAwareCfg::with_prices(0.1, 1.25)) } else { None }),
        store: store.clone(),
    });
    (Engine::new(cfg), m, store)
}

#[test]
fn microcompact_clears_old_results_when_the_cache_is_cold_and_recall_can_restore_them() {
    let (e, m, store) = micro_engine(10, true);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let outs = tool_outputs(&e, &id);
    assert!(outs.iter().filter(|o| o.starts_with("[cleared ")).count() >= 3, "{outs:?}");
    assert!(!outs.last().unwrap().starts_with("[cleared "), "newest result stays");
    assert!(kinds(&e, &id).iter().any(|k| k == "context.cleared"));
    let original = store.get(&format!("{id}/c0")).expect("original kept for Recall");
    assert!(original.contains(&"q".repeat(3000)));
    // the model really saw a tombstone in a later request
    let reqs = m.requests.lock().unwrap();
    assert!(format!("{:?}", reqs.last().unwrap().messages).contains("[cleared "));
}

#[test]
fn microcompact_is_off_for_an_unpriced_model() {
    let (e, _, store) = micro_engine(10, false);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    assert!(tool_outputs(&e, &id).iter().all(|o| !o.starts_with("[cleared ")));
    assert!(store.get(&format!("{id}/c0")).is_none());
}

// ---------- turn observer (snapshot begin_turn / end_turn) ----------

struct RecObserver(Mutex<Vec<String>>);
impl reev_agent_core::TurnObserver for RecObserver {
    fn turn_started(&self, s: &str, t: &str, root: &str) { self.0.lock().unwrap().push(format!("begin {s} {} {root}", !t.is_empty())); }
    fn turn_finished(&self, s: &str, t: &str) { self.0.lock().unwrap().push(format!("end {s} {}", !t.is_empty())); }
}

#[test]
fn turn_observer_brackets_each_turn() {
    let (e, _) = engine_with(vec![vec![tc("c1", "echo", json!({}))], vec![ModelEvent::Text("a".into())], vec![ModelEvent::Text("b".into())]], Arc::new(MemStore::new()));
    let o = Arc::new(RecObserver(Mutex::default()));
    e.set_turn_observer(o.clone());
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "one"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    e.handle("session/send", json!({"sessionId": id, "text": "two"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let l = o.0.lock().unwrap().clone();
    assert_eq!(l.len(), 4, "{l:?}");
    assert!(l[0].starts_with("begin ") && l[1].starts_with("end ") && l[2].starts_with("begin ") && l[3].starts_with("end "), "{l:?}");
}

// ---------- fork / compact are serialized with turns ----------

fn slow_engine(n_steps: usize, delay_ms: u64) -> (Engine, String) {
    let steps: Vec<_> = (0..n_steps).map(|i| vec![ModelEvent::Text(format!("answer {i} {}", "x".repeat(200)))]).collect();
    let mut m = ScriptedModel::new(steps);
    m.delay_ms = delay_ms;
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(m), Arc::new(FakeTools)));
    let id = new_session(&e);
    (e, id)
}

fn summaries(e: &Engine, id: &str) -> usize {
    e.handle("session/messages", json!({"sessionId": id})).unwrap()["messages"].as_array().unwrap().iter().filter(|m| m["kind"] == "compactSummary").count()
}

#[test]
fn compact_and_fork_are_refused_while_a_turn_runs() {
    let (e, id) = slow_engine(4, 200);
    send_wait(&e, &id, "one");
    e.handle("session/send", json!({"sessionId": id, "text": "two"})).unwrap();
    std::thread::sleep(Duration::from_millis(40));
    let c = e.handle("session/compact", json!({"sessionId": id})).unwrap_err();
    assert_eq!(c.code, RpcError::BUSY);
    let f = e.handle("session/fork", json!({"sessionId": id, "target": {"type": "latestCheckpoint"}})).unwrap_err();
    assert_eq!(f.code, RpcError::BUSY);
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
}

#[test]
fn two_concurrent_compactions_do_not_interleave() {
    let (e, id) = slow_engine(8, 150);
    for t in ["a", "b", "c"] {
        send_wait(&e, &id, t);
    }
    let (e1, e2, i1, i2) = (e.clone(), e.clone(), id.clone(), id.clone());
    let h1 = std::thread::spawn(move || e1.handle("session/compact", json!({"sessionId": i1})));
    std::thread::sleep(Duration::from_millis(30));
    let h2 = std::thread::spawn(move || e2.handle("session/compact", json!({"sessionId": i2})));
    let (r1, r2) = (h1.join().unwrap(), h2.join().unwrap());
    // serialized: one rewrite happens; the other either is refused (busy) or runs after it and finds nothing to compact
    let oks = [&r1, &r2].iter().filter(|r| r.is_ok()).count();
    assert_eq!(oks, 1, "{r1:?} {r2:?}");
    let other = if r1.is_ok() { &r2 } else { &r1 };
    let msg = other.as_ref().unwrap_err();
    assert!(msg.code == RpcError::BUSY || msg.message.contains("nothing to compact"), "{msg:?}");
    assert_eq!(summaries(&e, &id), 1);
}

#[test]
fn a_turn_started_during_compaction_waits_and_lands_after_the_summary() {
    let (e, id) = slow_engine(8, 150);
    for t in ["a", "b", "c"] {
        send_wait(&e, &id, t);
    }
    let (e1, i1) = (e.clone(), id.clone());
    let h = std::thread::spawn(move || e1.handle("session/compact", json!({"sessionId": i1})));
    std::thread::sleep(Duration::from_millis(30));
    e.handle("session/send", json!({"sessionId": id, "text": "during"})).unwrap();
    h.join().unwrap().unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    let rows = m["messages"].as_array().unwrap();
    let sum = rows.iter().position(|x| x["kind"] == "compactSummary").expect("summary");
    let user = rows.iter().position(|x| x["parts"][0]["text"] == "during").expect("the message sent during compaction");
    assert!(sum < user, "summary {sum} before the new user message {user}");
}

#[test]
fn compact_from_summarizes_before_the_chosen_message_and_validates() {
    let steps = vec![
        vec![ModelEvent::Text("a1".into())],
        vec![ModelEvent::Text("a2".into())],
        vec![ModelEvent::Text("a3".into())],
        vec![ModelEvent::Text("ملخص".into())],
        vec![ModelEvent::Text("a4".into())],
    ];
    let (e, model) = engine_with(steps, Arc::new(MemStore::new()));
    let id = new_session(&e);
    for t in ["u1", "u2", "u3"] {
        e.handle("session/send", json!({"sessionId": id, "text": t})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(5)));
    }
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    let ids: Vec<String> = m["messages"].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap().to_string()).collect();
    // bad ids: unknown, first message (nothing before), an assistant message
    assert!(e.handle("session/compactFrom", json!({"sessionId": id, "messageId": "nope"})).is_err());
    assert!(e.handle("session/compactFrom", json!({"sessionId": id, "messageId": ids[0]})).is_err());
    assert!(e.handle("session/compactFrom", json!({"sessionId": id, "messageId": ids[1]})).is_err());
    assert!(e.handle("session/compactFrom", json!({"sessionId": id})).is_err());
    // u2 is ids[2]
    let r = e.handle("session/compactFrom", json!({"sessionId": id, "messageId": ids[2]})).unwrap();
    assert_eq!(r["compacted"], true);
    assert_eq!(r["summarizedMessages"], 2);
    e.handle("session/send", json!({"sessionId": id, "text": "u4"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let reqs = model.requests.lock().unwrap();
    let last = &reqs[4].messages;
    assert!(last[0].text().contains("ملخص"));
    assert_eq!(last[1].text(), "u2", "chosen message and everything after stay verbatim");
    assert_eq!(last.last().unwrap().text(), "u4");
    assert!(!last.iter().any(|x| x.text() == "u1"));
    drop(reqs);
    // append-only: the UI still reads the full history
    assert_eq!(e.handle("session/messages", json!({"sessionId": id})).unwrap()["total"], 9);
}

#[test]
fn session_create_without_cwd_uses_default_cwd() {
    let m = Arc::new(ScriptedModel::new(vec![]));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools));
    cfg.default_cwd = Some("/default-ws".into());
    let e = Engine::new(cfg);
    // missing cwd -> default_cwd
    let id = e.handle("session/create", json!({})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let s = e.handle("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(s["session"]["cwd"], "/default-ws");
    // empty cwd -> default_cwd
    let id = e.handle("session/create", json!({"cwd": ""})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let s = e.handle("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(s["session"]["cwd"], "/default-ws");
    // explicit cwd outside the default root still wins (user-chosen root)
    let id = e.handle("session/create", json!({"cwd": "/explicit"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let s = e.handle("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(s["session"]["cwd"], "/explicit");
}

#[test]
fn session_create_with_ancestor_cwd_anchors_to_default_workspace() {
    // Device bug (Android): the app passes the files dir as workspacePath while the Files panel
    // and terminal list <files>/workspace, so Write/Edit landed in a folder the panel never shows.
    let m = Arc::new(ScriptedModel::new(vec![]));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools));
    cfg.default_cwd = Some("/data/app/files/workspace".into());
    let e = Engine::new(cfg);
    // ancestor of the default root (the files dir) -> anchored to the panel's folder
    let id = e.handle("session/create", json!({"workspacePath": "/data/app/files", "workspaceKey": "files"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let s = e.handle("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(s["session"]["cwd"], "/data/app/files/workspace");
    // trailing-slash variant of the ancestor
    let id = e.handle("session/create", json!({"cwd": "/data/app/files/"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let s = e.handle("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(s["session"]["cwd"], "/data/app/files/workspace");
    // a subfolder inside the workspace is kept
    let id = e.handle("session/create", json!({"cwd": "/data/app/files/workspace/project"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let s = e.handle("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(s["session"]["cwd"], "/data/app/files/workspace/project");
    // an unrelated root is kept
    let id = e.handle("session/create", json!({"cwd": "/sdcard/DCIM"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let s = e.handle("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(s["session"]["cwd"], "/sdcard/DCIM");
}

#[test]
fn session_create_anchors_symlinked_ancestor() {
    // Device regression (894ebcf): the app passes /data/user/0/.../files while the runtime default
    // is /data/data/.../files/workspace - the same dir via symlink. The anchor must compare
    // canonical paths, or the session keeps the files dir and writes bypass the Files panel.
    let d = tempfile::tempdir().unwrap();
    let files = d.path().join("real").join("files");
    std::fs::create_dir_all(files.join("workspace")).unwrap();
    let link = d.path().join("link");
    std::os::unix::fs::symlink(d.path().join("real"), &link).unwrap();
    let m = Arc::new(ScriptedModel::new(vec![]));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools));
    cfg.default_cwd = Some(files.join("workspace").to_string_lossy().into_owned());
    let e = Engine::new(cfg);
    let raw = link.join("files").to_string_lossy().to_string();
    let id = e.handle("session/create", json!({"workspacePath": raw, "workspaceKey": "files"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let s = e.handle("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(s["session"]["cwd"], json!(files.join("workspace").to_string_lossy()));
}

#[test]
fn session_create_without_cwd_and_no_default_keeps_dot() {
    let (e, _) = engine_with(vec![], Arc::new(MemStore::new()));
    let id = e.handle("session/create", json!({})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let s = e.handle("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(s["session"]["cwd"], ".");
}

#[test]
fn non_adoptable_client_id_gets_alias() {
    // the mobile shell may create a session under its own draft pane id; the engine must not
    // adopt it (the session mailbox requires ses_/sess_ + safe charset), and late commands
    // carrying the draft id must still resolve to the real session
    let (e, _) = engine_with(vec![], Arc::new(MemStore::new()));
    let r = e.handle("session/create", json!({"cwd": "/w", "sessionId": "draft-cmd-a678eac5-1"})).unwrap();
    let real = r["sessionId"].as_str().unwrap().to_string();
    assert!(real.starts_with("ses_"), "expected a fresh ses_ id, got {real}");
    assert_ne!(real, "draft-cmd-a678eac5-1");
    // mailbox validity shape (same rule as reev_agent_tools::mailbox::valid_session_id)
    let tail = real.strip_prefix("ses_").unwrap();
    assert!(!tail.is_empty() && tail.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-')));
    // the draft id resolves to the same session everywhere a session id is looked up
    let read = e.handle("session/read", json!({"sessionId": "draft-cmd-a678eac5-1"})).unwrap();
    assert_eq!(read["sessionId"].as_str().unwrap(), real);
    let read2 = e.handle("session/read", json!({"sessionId": real})).unwrap();
    assert_eq!(read2["sessionId"].as_str().unwrap(), real);
    // close (and every other get()-based path: stop, resolve, send) works by draft id
    e.handle("session/close", json!({"sessionId": "draft-cmd-a678eac5-1"})).unwrap();
}

#[test]
fn adoptable_client_id_is_used_as_is() {
    let (e, _) = engine_with(vec![], Arc::new(MemStore::new()));
    let r = e.handle("session/create", json!({"cwd": "/w", "sessionId": "sess_custom-1"})).unwrap();
    assert_eq!(r["sessionId"], "sess_custom-1");
    e.handle("session/read", json!({"sessionId": "sess_custom-1"})).unwrap();
}

#[test]
fn unknown_id_still_fails() {
    // an id the engine never saw (createSession never carried it) must NOT resolve
    let (e, _) = engine_with(vec![], Arc::new(MemStore::new()));
    assert!(e.handle("session/read", json!({"sessionId": "draft-cmd-never-created"})).is_err());
}

#[test]
fn json_first_message_gets_no_first_input_title() {
    // a tool-shaped JSON prompt must never become the sidebar title
    let (e, _) = engine_with(vec![vec![ModelEvent::Text("done".into())]], Arc::new(MemStore::new()));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "{\"tool\": \"write\", \"path\": \"a.txt\", \"content\": \"x x\"}"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let info = e.handle("session/read", json!({"sessionId": id})).unwrap();
    assert_ne!(info["session"]["title"].as_str().unwrap_or(""), "{\"tool\": \"write\", \"path\": \"a.txt\", \"content\": \"x x\"}");
    // a later human message names the session instead
    e.handle("session/send", json!({"sessionId": id, "text": "rename the output file"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let info = e.handle("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(info["session"]["title"].as_str().unwrap_or(""), "rename the output file");
}

struct AdjustCapture {
    seen: Mutex<Vec<(String, Option<Value>)>>,
}
impl ToolRuntime for AdjustCapture {
    fn specs(&self, mode: Mode) -> Vec<ToolSpec> { FakeTools.specs(mode) }
    fn permission(&self, c: &ToolCall, x: &ToolContext) -> PermissionNeed { FakeTools.permission(c, x) }
    fn is_mutating(&self, c: &ToolCall) -> bool { FakeTools.is_mutating(c) }
    fn execute(&self, c: &ToolCall, ctx: &ToolContext, cancel: &Cancel) -> ToolOutput {
        self.seen.lock().unwrap().push((c.id.clone(), None));
        FakeTools.execute(c, ctx, cancel)
    }
    fn execute_with_adjustments(&self, c: &ToolCall, ctx: &ToolContext, cancel: &Cancel, adjustments: &Value) -> ToolOutput {
        self.seen.lock().unwrap().push((c.id.clone(), Some(adjustments.clone())));
        FakeTools.execute(c, ctx, cancel)
    }
}

#[test]
fn permission_answer_content_reaches_execute_with_adjustments() {
    // The permission answer's `content` map is folded into the tool input via
    // execute_with_adjustments; bare answers and non-object content run the plain execute path.
    let object = json!({"subagentModel": "glm-4.6", "maxConcurrency": 4});
    for (answer, want) in [
        (json!({"decision": "allow", "content": object.clone()}), Some(object.clone())),
        (json!({"optionId": "allow_session", "response": {"decision": "allow", "optionId": "allow_session", "content": object.clone()}}), Some(object.clone())),
        (json!({"decision": "allow"}), None),
        (json!({"decision": "allow", "content": "not-an-object"}), None),
    ] {
        let steps = vec![
            vec![tc("c1", "write", json!({"p": 1}))],
            vec![ModelEvent::Text("ok".into())],
        ];
        let m = Arc::new(ScriptedModel::new(steps));
        let cap = Arc::new(AdjustCapture { seen: Mutex::new(vec![]) });
        let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), m, cap.clone()));
        let e2 = e.clone();
        let reply = answer.clone();
        e.set_request_handler(Arc::new(move |id, method, _| {
            assert_eq!(method, "interaction/requestPermission");
            let e3 = e2.clone();
            let reply = reply.clone();
            std::thread::spawn(move || e3.respond(&id, reply));
        }));
        let id = new_session(&e);
        e.handle("session/send", json!({"sessionId": id, "text": "w"})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(5)), "answer {answer}");
        let seen = cap.seen.lock().unwrap();
        assert_eq!(seen.len(), 1, "answer {answer}");
        assert_eq!(seen[0].1, want, "answer {answer}");
    }
}

/// Emits a stall and then fails, so both halves of the contract are in one turn: the report and the error.
struct StallThenFail;
impl ModelClient for StallThenFail {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, _r: &ModelRequest, _c: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        emit(ModelEvent::Stalled { idle_ms: 45_000, timeout_ms: 40_000 });
        Err(ModelError { kind: "network".into(), message: "read timed out".into(), retryable: false })
    }
}

fn telemetry_of(m: Arc<dyn ModelClient>) -> Vec<Value> {
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools));
    cfg.hooks = None;
    let e = Engine::new(cfg);
    let tele: Arc<Mutex<Vec<Value>>> = Arc::default();
    let t2 = tele.clone();
    let c = InProcessClient::new(e.clone());
    c.set_notification_handler(Arc::new(move |m, p| {
        if m == "session/telemetry" { t2.lock().unwrap().push(p["fact"].clone()); }
    }));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "ازيك"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    e.close_session(&id).unwrap();
    let out = tele.lock().unwrap().clone();
    out
}

#[test]
fn a_stall_is_reported_as_a_model_request_status_and_the_turn_still_finishes() {
    let steps = vec![vec![ModelEvent::Stalled { idle_ms: 45_000, timeout_ms: 40_000 }, ModelEvent::Text("ok".into())]];
    let t = telemetry_of(Arc::new(ScriptedModel::new(steps)));
    let st: Vec<&str> = t.iter().filter(|f| f["kind"] == "model.request.status").map(|f| f["status"].as_str().unwrap()).collect();
    assert_eq!(st, vec!["model_request_started", "model_stream_stalled", "model_request_completed"], "a stall is a status of its own, not a failure: {t:?}");
    let stall = t.iter().find(|f| f["status"] == "model_stream_stalled").unwrap();
    assert_eq!((stall["idleMs"].as_u64(), stall["timeoutMs"].as_u64()), (Some(45_000), Some(40_000)), "the numbers the client measured and the transport stated: {stall}");
    assert_eq!(stall["requestId"], t.iter().find(|f| f["status"] == "model_request_started").unwrap()["requestId"], "one request, one id across its statuses");
}

#[test]
fn a_stall_does_not_replace_the_failure_that_follows_it() {
    let t = telemetry_of(Arc::new(StallThenFail));
    let st: Vec<&str> = t.iter().filter(|f| f["kind"] == "model.request.status").map(|f| f["status"].as_str().unwrap()).collect();
    assert_eq!(st, vec!["model_request_started", "model_stream_stalled", "model_request_failed"], "the report and the failure both land: {t:?}");
}

#[test]
fn the_status_facts_and_the_retry_line_carry_the_real_attempt_not_a_hardcoded_one() {
    let steps = vec![vec![
        ModelEvent::RetryScheduled { delay_ms: 2_000, next_attempt: 2, reason: "503".into(), status_code: Some(503), retry_after_ms: None, max_attempts: 11 },
        ModelEvent::Text("ok".into()),
    ]];
    let m = Arc::new(ScriptedModel::new(steps));
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools)));
    let tele: Arc<Mutex<Vec<Value>>> = Arc::default();
    let t2 = tele.clone();
    let c = InProcessClient::new(e.clone());
    c.set_notification_handler(Arc::new(move |m, p| {
        if m == "session/telemetry" { t2.lock().unwrap().push(p["fact"].clone()); }
    }));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "ازيك"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let evs = e.handle("session/events", json!({"sessionId": id})).unwrap();
    let retry = evs["events"].as_array().unwrap().iter().find(|x| x["type"] == "model.retry").expect("the retry announcement").clone();
    assert_eq!((retry["data"]["attempt"].as_u64(), retry["data"]["nextAttempt"].as_u64()), (Some(1), Some(2)), "the attempt that failed beside the one the wait leads to: {retry}");
    assert_eq!(retry["data"]["maxAttempts"].as_u64(), Some(11), "the client's own budget: {retry}");
    let t = tele.lock().unwrap().clone();
    let st: Vec<(String, u64, u64)> = t.iter().filter(|f| f["kind"] == "model.request.status")
        .map(|f| (f["status"].as_str().unwrap().to_string(), f["attempt"].as_u64().unwrap(), f["maxAttempts"].as_u64().unwrap())).collect();
    assert_eq!(st, vec![
        ("model_request_started".to_string(), 1, 1),
        ("model_request_completed".to_string(), 2, 11),
    ], "the second request is attempt 2 of the budget the client stated, not 1 of 1: {t:?}");
    e.close_session(&id).unwrap();
}

/// A provider that answers "the context is too big" is not the end of the turn: the typed error names a
/// recoverable condition. Today the engine records it and ends the turn, so the user loses the answer and
/// gets no reason beyond a generic failure.
#[test]
fn a_context_overflow_compacts_and_retries_instead_of_ending_the_turn() {
    struct OverflowOnce {
        inner: Arc<ScriptedModel>,
        calls: std::sync::Mutex<usize>,
    }
    impl ModelClient for OverflowOnce {
        fn stream(&self, req: &ModelRequest, cancel: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
            let first = {
                let mut n = self.calls.lock().unwrap();
                *n += 1;
                *n == 1
            };
            if first {
                return Err(ModelError { kind: "context_overflow".into(), message: "prompt is too long: 300000 tokens".into(), retryable: false });
            }
            self.inner.stream(req, cancel, emit)
        }
        fn stream_timeout_ms(&self) -> Option<u64> { None }
    }
    let inner = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("recovered".into())]]));
    let m = Arc::new(OverflowOnce { inner, calls: std::sync::Mutex::new(0) });
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools));
    cfg.context_window = Some(2000);
    let e = Engine::new(cfg);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "hello"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let msgs = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    let all = msgs.to_string();
    assert!(all.contains("recovered"), "the retry's answer is in the transcript: {all}");
    let ev = e.handle("session/events", json!({"sessionId": id})).unwrap();
    let kinds: Vec<&str> = ev["events"].as_array().unwrap().iter().map(|x| x["type"].as_str().unwrap_or("")).collect();
    assert!(!kinds.contains(&"turn.error"), "the turn ended with an answer, not an error: {kinds:?}");
}
