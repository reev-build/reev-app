use reev_data::clistore::*;
use reev_data::db;
use rusqlite::{params, Connection};
use serde_json::json;

const DAY: i64 = 86_400_000;
struct Fx {
    _d: tempfile::TempDir,
    w: Connection,
    ro: Connection,
}
fn fixture() -> Fx {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("db.sqlite");
    let mut w = db::open(&p, 25).unwrap();
    db::migrate_cli_store(&mut w, &d.path().join("bk")).unwrap();
    let ro = db::open_cli_store_read_only(&p).unwrap();
    Fx { _d: d, w, ro }
}
fn session(c: &Connection, id: &str, project: &str, extra: &str) {
    c.execute(&format!("INSERT INTO session(id,project_id,slug,directory,title,version,time_created,time_updated{}) VALUES(?,?,?,?,?,?,?,?{})", if extra.is_empty() { "" } else { "," }, ""), params![id, project, id, "/d", id, "0.1.0", 1, 2]).unwrap();
    let _ = extra;
}
#[allow(clippy::too_many_arguments)]
fn model(c: &Connection, id: &str, sid: &str, src: &str, mid: &str, status: &str, at: i64, inp: i64, out: i64, reason: i64, cr: i64, cc: i64, total: i64, ttft: Option<i64>) {
    c.execute("INSERT INTO model_usage(id,logical_request_id,session_id,query_source,provider_id,model_id,status,started_at,input_tokens,output_tokens,reasoning_tokens,cache_read_input_tokens,cache_creation_input_tokens,computed_total_tokens,time_to_first_token_ms) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)", params![id, id, sid, src, "p", mid, status, at, inp, out, reason, cr, cc, total, ttft]).unwrap();
}

#[test]
fn read_only_connection_cannot_write() {
    let f = fixture();
    assert!(f.ro.execute("INSERT INTO todo(session_id,content,status,priority,position,time_created,time_updated) VALUES('x','a','pending','low',0,1,1)", []).is_err());
}

#[test]
fn todos_in_position_order() {
    let f = fixture();
    session(&f.w, "s", "p", "");
    for (pos, c) in [(1, "second"), (0, "first")] {
        f.w.execute("INSERT INTO todo(session_id,content,status,priority,position,time_created,time_updated) VALUES('s',?,?,?,?,1,1)", params![c, "pending", "high", pos]).unwrap();
    }
    let t = read_todos(&f.ro, "s").unwrap();
    assert_eq!(t.iter().map(|x| x.content.as_str()).collect::<Vec<_>>(), ["first", "second"]);
    assert_eq!(t[0], TodoItem { content: "first".into(), status: "pending".into(), priority: "high".into() });
    assert!(read_todos(&f.ro, "none").unwrap().is_empty());
}

#[test]
fn permission_ruleset_and_mode() {
    let f = fixture();
    assert_eq!(get_project_permission(&f.ro, "p").unwrap(), None);
    assert_eq!(get_project_permission_mode(&f.ro, "p").unwrap(), None);
    // legacy table row is the fallback
    f.w.execute("INSERT INTO permission(project_id,time_created,time_updated,data) VALUES('p',1,1,?)", [r#"{"legacy":true}"#]).unwrap();
    assert_eq!(get_project_permission(&f.ro, "p").unwrap(), Some(json!({"legacy": true})));
    // local_setting wins
    f.w.execute("INSERT INTO local_setting(scope,scope_id,namespace,key,value,schema_version,time_created,time_updated) VALUES('project','p','permission','ruleset',?,1,1,1)", [r#"{"rules":["a"]}"#]).unwrap();
    assert_eq!(get_project_permission(&f.ro, "p").unwrap(), Some(json!({"rules": ["a"]})));
    for (mode, want) in [("yolo", Some("yolo")), ("edit", Some("edit")), ("bogus", None)] {
        f.w.execute("INSERT INTO local_setting(scope,scope_id,namespace,key,value,schema_version,time_created,time_updated) VALUES('project','m','permission','mode',?,1,1,1) ON CONFLICT(scope,scope_id,namespace,key) DO UPDATE SET value=excluded.value", [format!("{{\"mode\":\"{mode}\"}}")]).unwrap();
        assert_eq!(get_project_permission_mode(&f.ro, "m").unwrap().as_deref(), want);
    }
}

#[test]
fn input_history_recall_and_attachment_normalisation() {
    let f = fixture();
    let ins = |id: &str, project: &str, text: &str, att: Option<&str>, at: i64| {
        f.w.execute("INSERT INTO input_history(id,project_id,session_id,text,attachments,kind,time_created) VALUES(?,?,NULL,?,?,'prompt',?)", params![id, project, text, att, at]).unwrap();
    };
    ins("a", "p", "first prompt", None, 1);
    ins("b", "p", "first prompt", Some(r#"[{"type":"image","path":" [image #1] ","content":"data:image/png;base64,aW1hZ2U="},{"type":"weird","path":"x"},{"type":"file"}]"#), 3);
    ins("c", "other", "other", None, 5);
    ins("d", "p", "tie", None, 3);
    let top = recall_previous_input_history(&f.ro, "p", 0).unwrap().unwrap();
    assert_eq!(top.id, "d"); // time_created tie broken by id desc
    let second = recall_previous_input_history(&f.ro, "p", 1).unwrap().unwrap();
    assert_eq!(second.id, "b");
    assert_eq!(second.attachments, Some(vec![InputHistoryAttachment { kind: "image".into(), path: Some("[image #1]".into()), content: None }]));
    let third = recall_previous_input_history(&f.ro, "p", 2).unwrap().unwrap();
    assert_eq!((third.text.as_str(), third.attachments.clone(), third.session_id.clone()), ("first prompt", None, None));
    assert_eq!(serde_json::to_value(&second).unwrap()["time"]["created"], 3);
    assert!(recall_previous_input_history(&f.ro, "p", 3).unwrap().is_none());
    assert_eq!(recall_previous_input_history(&f.ro, "other", 0).unwrap().unwrap().text, "other");
}

#[test]
fn sessions_get_and_list_filters() {
    let f = fixture();
    let ins = |id: &str, proj: &str, ws: Option<&str>, parent: Option<&str>, dir: &str, path: Option<&str>, tt: &str, upd: i64, deleted: Option<i64>| {
        f.w.execute("INSERT INTO session(id,project_id,workspace_id,parent_id,slug,directory,path,title,version,time_created,time_updated,task_type,time_deleted) VALUES(?,?,?,?,?,?,?,?,?,1,?,?,?)", params![id, proj, ws, parent, id, dir, path, id, "0.1", upd, tt, deleted]).unwrap();
    };
    ins("a", "p", None, None, "/d", Some("src"), "interactive", 10, None);
    ins("b", "p", Some("w1"), None, "/d", Some("src/x"), "workflow_child", 20, None);
    ins("c", "q", None, Some("a"), "/e", None, "interactive", 20, None);
    ins("gone", "p", None, None, "/d", None, "interactive", 99, Some(5));
    let ids = |i: &ListSessionsInput| list_sessions(&f.ro, i).unwrap().iter().map(|s| s["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(ids(&ListSessionsInput::default()), ["c", "b", "a"]); // updated desc, id desc, deleted hidden
    assert_eq!(ids(&ListSessionsInput { project_id: Some("p".into()), ..Default::default() }), ["b", "a"]);
    assert_eq!(ids(&ListSessionsInput { workspace_id: Some(None), ..Default::default() }), ["c", "a"]);
    assert_eq!(ids(&ListSessionsInput { workspace_id: Some(Some("w1".into())), ..Default::default() }), ["b"]);
    assert_eq!(ids(&ListSessionsInput { directory: Some("/e".into()), ..Default::default() }), ["c"]);
    assert_eq!(ids(&ListSessionsInput { path: Some("src".into()), ..Default::default() }), ["b", "a"]);
    assert_eq!(ids(&ListSessionsInput { path: Some("".into()), ..Default::default() }), ["c"]);
    assert_eq!(ids(&ListSessionsInput { roots: true, ..Default::default() }), ["b", "a"]);
    assert_eq!(ids(&ListSessionsInput { task_types: vec!["workflow_child".into(), "nope".into()], ..Default::default() }), ["b"]);
    assert_eq!(ids(&ListSessionsInput { limit: Some(2), ..Default::default() }), ["c", "b"]);
    assert_eq!(ids(&ListSessionsInput { limit: Some(0), ..Default::default() }).len(), 3);
    let a = get_session(&f.ro, "a").unwrap().unwrap();
    assert_eq!(a["taskType"], "interactive");
    assert_eq!(a["titleSource"], "first_input");
    assert_eq!(a["path"], "src");
    assert_eq!(a["time"], json!({"created": 1, "updated": 10}));
    assert!(a.get("workspaceID").is_none() && a.get("lastOutcome").is_none());
    assert_eq!(get_session(&f.ro, "gone").unwrap().unwrap()["time"]["deleted"], 5);
    assert!(get_session(&f.ro, "missing").unwrap().is_none());
}

#[test]
fn app_usage_aggregates() {
    let f = fixture();
    let now = 1_900_000_000_000i64;
    session(&f.w, "uq", "uq", "");
    model(&f.w, "m1", "uq", "main_turn", "model-a", "completed", now - DAY, 95, 5, 0, 80, 5, 100, Some(100));
    model(&f.w, "m2", "uq", "main_turn", "model-a", "error", now - 2 * DAY, 4, 0, 0, 0, 0, 4, None);
    f.w.execute("INSERT INTO turn_usage(session_id,turn_id,status,started_at,duration_ms,computed_total_tokens) VALUES('uq','t','completed',?,2000,100)", [now - DAY]).unwrap();
    for (id, st, d) in [("t1", "completed", 50), ("t2", "error", 150)] {
        f.w.execute("INSERT INTO tool_usage(id,session_id,turn_id,tool_call_id,tool_name,status,started_at,duration_ms) VALUES(?,'uq','t',?,'Read',?,?,?)", params![id, id, st, now - DAY, d]).unwrap();
    }
    let r = query_app_usage(&f.ro, now - 30 * DAY, now, 0).unwrap();
    assert_eq!(r.totals["totalTokens"], 104);
    assert_eq!(r.totals["inputTokens"], 99);
    assert_eq!(r.totals["cacheReadTokens"], 80);
    assert_eq!(r.totals["modelRequestCount"], 2);
    assert_eq!(r.totals["modelErrorCount"], 1);
    assert_eq!(r.totals["avgTimeToFirstTokenMs"], 100);
    assert_eq!(r.turn_totals["totalSessions"], 1);
    assert_eq!(r.turn_totals["totalTurns"], 1);
    assert_eq!(r.turn_totals["longestSessionMs"], 2000);
    assert_eq!(r.turn_totals["avgTurnDurationMs"], 2000);
    assert_eq!(r.tool_totals, json!({"toolCallCount": 2, "toolErrorCount": 1}));
    assert_eq!(r.tools[0], json!({"toolName": "Read", "callCount": 2, "errorCount": 1, "avgDurationMs": 100}));
    assert_eq!(r.models[0], json!({"modelId": "model-a", "totalTokens": 104, "inputTokens": 99, "outputTokens": 5, "requestCount": 2}));
    assert_eq!(r.days.len(), 2);
    let d = r.days.iter().find(|d| d["turnCount"] == 1).unwrap();
    assert_eq!((d["totalTokens"].clone(), d["toolCallCount"].clone()), (json!(100), json!(2)));
    assert!(r.days[0]["dayIndex"].as_i64() < r.days[1]["dayIndex"].as_i64());
    assert!(r.day_models.iter().any(|d| d["modelId"] == "model-a" && d["totalTokens"] == 100));
    // empty range: zeros and nulls
    let e = query_app_usage(&f.ro, 0, 1, 0).unwrap();
    assert_eq!(e.totals["totalTokens"], 0);
    assert!(e.totals["avgTimeToFirstTokenMs"].is_null());
    assert!(e.turn_totals["avgTurnDurationMs"].is_null());
}

#[test]
fn app_usage_all_time_and_tz_buckets() {
    let f = fixture();
    let now = 1_900_000_000_000i64;
    session(&f.w, "s", "p", "");
    model(&f.w, "old", "s", "main_turn", "model-old", "completed", now - 45 * DAY, 100, 20, 0, 0, 0, 120, None);
    model(&f.w, "new", "s", "main_turn", "model-new", "completed", now - DAY, 30, 10, 0, 0, 0, 40, None);
    for (t, at, d) in [("o", now - 45 * DAY, 3000), ("n", now - DAY, 4000)] {
        f.w.execute("INSERT INTO turn_usage(session_id,turn_id,status,started_at,duration_ms,computed_total_tokens) VALUES('s',?,'completed',?,?,0)", params![t, at, d]).unwrap();
    }
    let r = query_app_usage(&f.ro, 0, now, 0).unwrap();
    assert_eq!(r.totals["totalTokens"], 160);
    assert_eq!(r.turn_totals["totalTurns"], 2);
    assert_eq!(r.turn_totals["longestSessionMs"], 7000);
    assert_eq!(r.models.iter().map(|m| m["modelId"].as_str().unwrap()).collect::<Vec<_>>(), ["model-old", "model-new"]);
    // a fixed offset moves a row across the day boundary
    let midnight = (now / DAY) * DAY;
    f.w.execute("DELETE FROM model_usage", []).unwrap();
    model(&f.w, "edge", "s", "main_turn", "m", "completed", midnight - 1, 1, 1, 0, 0, 0, 2, None);
    let a = query_app_usage(&f.ro, 0, now, 0).unwrap();
    let b = query_app_usage(&f.ro, 0, now, 2 * 3_600_000).unwrap();
    assert_eq!(b.days.iter().find(|d| d["totalTokens"] == 2).unwrap()["dayIndex"].as_i64().unwrap(), a.days.iter().find(|d| d["totalTokens"] == 2).unwrap()["dayIndex"].as_i64().unwrap() + 1);
}

#[test]
fn task_usage_by_session() {
    let f = fixture();
    let now = 1_800_000_000_000i64;
    session(&f.w, "s", "p1", "");
    session(&f.w, "o", "p2", "");
    model(&f.w, "task-model-1", "s", "main_turn", "a", "completed", now, 35, 10, 5, 3, 2, 45, None);
    model(&f.w, "task-model-2", "s", "subagent", "b", "error", now + 1, 8, 0, 0, 0, 0, 8, None);
    model(&f.w, "other", "o", "main_turn", "a", "completed", now + 2, 100, 100, 0, 0, 0, 200, None);
    let r = query_task_usage(&f.ro, "s").unwrap();
    assert_eq!(r, json!({"sessionID": "s", "totalTokens": 53, "inputTokens": 43, "outputTokens": 10, "reasoningTokens": 5, "cacheCreationTokens": 0, "cacheReadTokens": 0, "modelRequestCount": 2, "modelErrorCount": 1, "inputBaselineBySource": {"main_turn": 35, "subagent": 8}}));
    let none = query_task_usage(&f.ro, "ghost").unwrap();
    assert_eq!(none["modelRequestCount"], 0);
}

#[test]
fn task_usage_incremental_and_compaction() {
    let f = fixture();
    let now = 1_800_000_000_000i64;
    session(&f.w, "s", "p", "");
    model(&f.w, "main-1", "s", "main_turn", "a", "completed", now, 100, 10, 0, 0, 0, 110, None);
    model(&f.w, "main-2", "s", "main_turn", "a", "completed", now + 1, 130, 20, 0, 0, 0, 150, None);
    model(&f.w, "compact-1", "s", "compact", "a", "completed", now + 2, 200, 30, 0, 0, 0, 230, None);
    model(&f.w, "after-1", "s", "main_turn", "a", "completed", now + 3, 80, 5, 0, 0, 0, 85, None);
    model(&f.w, "after-2", "s", "main_turn", "a", "completed", now + 4, 95, 7, 0, 0, 0, 102, None);
    let r = query_task_usage(&f.ro, "s").unwrap();
    assert_eq!(r["totalTokens"], 417);
    assert_eq!(r["inputTokens"], 345);
    assert_eq!(r["outputTokens"], 72);
    assert_eq!(r["modelRequestCount"], 5);
    assert_eq!(r["inputBaselineBySource"], json!({"main_turn": 95}));
}

#[test]
fn input_side_cache_heuristic() {
    // AI SDK v6 style: input already includes cache -> cache not added; legacy style: total shows input excludes cache -> added.
    let f = fixture();
    session(&f.w, "s", "p", "");
    model(&f.w, "v6", "s", "subagent", "a", "completed", 1, 100, 10, 0, 40, 10, 110, None);
    let r = query_task_usage(&f.ro, "s").unwrap();
    assert_eq!((r["inputTokens"].clone(), r["totalTokens"].clone()), (json!(100), json!(110)));
    f.w.execute("DELETE FROM model_usage", []).unwrap();
    model(&f.w, "legacy", "s", "subagent", "a", "completed", 1, 100, 10, 0, 40, 10, 160, None);
    let r = query_task_usage(&f.ro, "s").unwrap();
    assert_eq!((r["inputTokens"].clone(), r["totalTokens"].clone()), (json!(150), json!(160)));
}
