use reev_data::db;
use reev_data::tasklist::*;
use rusqlite::{params, Connection};
use serde_json::json;

fn fixture() -> (tempfile::TempDir, Connection) {
    let d = tempfile::tempdir().unwrap();
    let mut c = db::open(&d.path().join("t.sqlite"), 25).unwrap();
    db::migrate_tasks_index(&mut c, &d.path().join("bk"), false).unwrap();
    (d, c)
}

#[allow(clippy::too_many_arguments)]
fn insert(c: &Connection, wk: &str, id: &str, cli: Option<(&str, i64, i64)>, pinned: i64, archived: i64, deleted: i64, text: &str, meta: &str) {
    c.execute(
        "INSERT INTO tasks(workspace_key,workspace_path,workspace_identity,task_id,title,provider,mode,created_at,updated_at,pinned,archived,deleted,title_overridden,meta_json,searchable_text,cli_title,cli_created_at,cli_updated_at,cli_last_outcome,cli_title_source) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,0,?,?,?,?,?,?,?)",
        params![
            wk, if wk.starts_with("remote:") { "/repo" } else { wk }, if wk.starts_with("remote:") { Some(wk) } else { None }, id, "stale-title", "claude", "build", 1, 2, pinned, archived, deleted, meta, text,
            cli.map(|c| c.0), cli.map(|c| c.1), cli.map(|c| c.2), Option::<String>::None, Option::<String>::None
        ],
    )
    .unwrap();
}
fn scope(p: &str) -> WorkspaceScope {
    WorkspaceScope { workspace_path: p.into(), workspace_identity: None, workspace_purpose: None }
}
fn q(kind: ListKind, scopes: Vec<WorkspaceScope>) -> TaskListQuery {
    TaskListQuery { kind, workspace_scopes: scopes, sort_by: SortBy::Updated, search: None, limit: None, provider: None }
}
fn ids(r: &TaskListResult) -> Vec<String> {
    r.items.iter().map(|i| i["taskId"].as_str().unwrap().to_string()).collect()
}
const GOOD_META: &str = r#"{"taskId":"zzz","traceId":"tr","title":"meta","workspacePath":"/other","createdAt":5,"updatedAt":6,"mode":"plan","provider":"codex","model":"m","unknownKey":1,"status":"error","cronAutomationId":"c1"}"#;

#[test]
fn kinds_filter_and_order() {
    let (_d, c) = fixture();
    insert(&c, "/w", "a", Some(("A", 10, 30)), 0, 0, 0, "", "{}");
    insert(&c, "/w", "b", Some(("B", 20, 20)), 0, 0, 0, "", "{}");
    insert(&c, "/w", "p", Some(("P", 1, 99)), 1, 0, 0, "", "{}");
    insert(&c, "/w", "arc", Some(("Arc", 2, 98)), 0, 1, 0, "", "{}");
    insert(&c, "/w", "pa", Some(("PA", 3, 97)), 1, 1, 0, "", "{}"); // pinned+archived: only in archived
    insert(&c, "/w", "del", Some(("D", 4, 96)), 0, 0, 1, "", "{}");
    insert(&c, "/w", "nofact", None, 0, 0, 0, "", "{}"); // no CLI facts yet: not listed
    insert(&c, "/x", "other-ws", Some(("O", 9, 95)), 0, 0, 0, "", "{}");
    let ws = vec![scope("/w")];
    assert_eq!(ids(&query_task_list(&c, &q(ListKind::Active, ws.clone())).unwrap()), ["a", "b"]);
    assert_eq!(ids(&query_task_list(&c, &q(ListKind::Timeline, ws.clone())).unwrap()), ["a", "b"]);
    assert_eq!(ids(&query_task_list(&c, &q(ListKind::Pinned, ws.clone())).unwrap()), ["p"]);
    assert_eq!(ids(&query_task_list(&c, &q(ListKind::Archived, ws.clone())).unwrap()), ["arc", "pa"]);
    let mut by_created = q(ListKind::Active, ws.clone());
    by_created.sort_by = SortBy::Created;
    assert_eq!(ids(&query_task_list(&c, &by_created).unwrap()), ["b", "a"]);
    // cli_deleted tombstone hides the row
    c.execute("UPDATE tasks SET cli_deleted=1 WHERE task_id='b'", []).unwrap();
    assert_eq!(ids(&query_task_list(&c, &q(ListKind::Active, ws)).unwrap()), ["a"]);
}

#[test]
fn limit_total_has_more_and_empty_scopes() {
    let (_d, c) = fixture();
    for i in 0..5 {
        insert(&c, "/w", &format!("t{i}"), Some(("T", i, i)), 0, 0, 0, "", "{}");
    }
    let mut query = q(ListKind::Active, vec![scope("/w")]);
    query.limit = Some(2.9);
    let r = query_task_list(&c, &query).unwrap();
    assert_eq!((r.items.len(), r.total, r.has_more), (2, 5, true));
    assert_eq!(ids(&r), ["t4", "t3"]);
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        query.limit = Some(bad);
        let r = query_task_list(&c, &query).unwrap();
        assert_eq!((r.items.len(), r.has_more), (5, false), "limit {bad} means unlimited");
    }
    let r = query_task_list(&c, &q(ListKind::Active, vec![])).unwrap();
    assert_eq!((r.items.len(), r.total, r.has_more), (0, 0, false));
    let blank = WorkspaceScope { workspace_path: "  ".into(), workspace_identity: None, workspace_purpose: None };
    assert_eq!(query_task_list(&c, &q(ListKind::Active, vec![blank])).unwrap().total, 0);
}

#[test]
fn provider_filter_and_workspace_purpose() {
    let (_d, c) = fixture();
    insert(&c, "/w", "a", Some(("A", 1, 1)), 0, 0, 0, "", "{}");
    c.execute("UPDATE tasks SET provider='glm' WHERE task_id='a'", []).unwrap();
    insert(&c, "/w", "b", Some(("B", 1, 2)), 0, 0, 0, "", "{}"); // provider 'claude'
    let mut query = q(ListKind::Active, vec![WorkspaceScope { workspace_purpose: Some("project".into()), ..scope("/w") }]);
    query.provider = Some("glm".into());
    let r = query_task_list(&c, &query).unwrap();
    assert_eq!(ids(&r), ["a"]);
    assert_eq!(r.items[0]["workspacePurpose"], "project");
}

#[test]
fn remote_scope_uses_identity_as_key() {
    let (_d, c) = fixture();
    let rk = "remote:server:srv:/repo";
    insert(&c, rk, "r1", Some(("R", 1, 1)), 0, 0, 0, "", "{}");
    insert(&c, "/repo", "l1", Some(("L", 1, 2)), 0, 0, 0, "", "{}");
    let remote = WorkspaceScope { workspace_path: "/repo".into(), workspace_identity: Some(rk.into()), workspace_purpose: None };
    let r = query_task_list(&c, &q(ListKind::Active, vec![remote])).unwrap();
    assert_eq!(ids(&r), ["r1"]);
    assert_eq!(r.items[0]["workspaceIdentity"], rk);
    let local = query_task_list(&c, &q(ListKind::Active, vec![scope("/repo")])).unwrap();
    assert_eq!(ids(&local), ["l1"]);
    assert!(local.items[0].get("workspaceIdentity").is_none());
}

#[test]
fn row_to_meta_merges_meta_json_with_columns_and_strips_unknown_keys() {
    let (_d, c) = fixture();
    insert(&c, "/w", "real", Some(("CLI title", 10, 20)), 0, 0, 0, "", GOOD_META);
    let item = &query_task_list(&c, &q(ListKind::Active, vec![scope("/w")])).unwrap().items[0];
    assert_eq!(item["taskId"], "real", "row key wins over meta_json taskId");
    assert_eq!(item["workspacePath"], "/w");
    assert_eq!(item["title"], "CLI title");
    assert_eq!((item["createdAt"].as_i64(), item["updatedAt"].as_i64()), (Some(10), Some(20)));
    assert_eq!(item["provider"], "glm", "legacy provider values normalise to glm");
    assert_eq!(item["mode"], "plan");
    assert_eq!(item["cronAutomationId"], "c1");
    assert!(item.get("unknownKey").is_none(), "zod strips unknown keys");
    assert!(item.get("status").is_none(), "status comes only from cli_last_outcome (null here)");
    assert_eq!(item["titleOverridden"], false);
}

#[test]
fn outcome_mapping_title_override_and_custom_source() {
    let (_d, c) = fixture();
    insert(&c, "/w", "i", Some(("t", 1, 1)), 0, 0, 0, "", "{}");
    c.execute("UPDATE tasks SET cli_last_outcome='interrupted' WHERE task_id='i'", []).unwrap();
    insert(&c, "/w", "e", Some(("t", 1, 2)), 0, 0, 0, "", "{}");
    c.execute("UPDATE tasks SET cli_last_outcome='error', title_overridden=1, title='User title' WHERE task_id='e'", []).unwrap();
    insert(&c, "/w", "c", Some(("custom", 1, 3)), 0, 0, 0, "", "{}");
    c.execute("UPDATE tasks SET cli_title_source='custom' WHERE task_id='c'", []).unwrap();
    let r = query_task_list(&c, &q(ListKind::Active, vec![scope("/w")])).unwrap();
    let by = |id: &str| r.items.iter().find(|i| i["taskId"] == id).unwrap().clone();
    assert_eq!(by("i")["status"], "completed");
    assert_eq!((by("e")["status"].as_str(), by("e")["title"].as_str(), by("e")["titleOverridden"].as_bool()), (Some("error"), Some("User title"), Some(true)));
    assert_eq!(by("c")["titleOverridden"], true);
}

#[test]
fn invalid_or_placeholder_meta_falls_back_to_columns() {
    let (_d, c) = fixture();
    insert(&c, "/w", "ph", Some(("T", 1, 1)), 0, 0, 0, "", "{}"); // placeholder row
    insert(&c, "/w", "bad", Some(("T", 1, 2)), 0, 0, 0, "", r#"{"taskId":"bad","traceId":"x","title":"t","workspacePath":"/w","createdAt":-1,"updatedAt":1,"mode":"plan"}"#);
    insert(&c, "/w", "nul", Some(("T", 1, 3)), 0, 0, 0, "", r#"{"taskId":"nul","traceId":"x","title":"t","workspacePath":"/w","createdAt":1,"updatedAt":1,"mode":"plan","model":null}"#);
    insert(&c, "/w", "junk", Some(("T", 1, 4)), 0, 0, 0, "", "not json");
    c.execute("UPDATE tasks SET cron_automation_id='col-cron', unread_at=77, model='col-model' WHERE task_id IN ('ph','bad')", []).unwrap();
    let r = query_task_list(&c, &q(ListKind::Active, vec![scope("/w")])).unwrap();
    assert_eq!(r.items.len(), 4);
    for it in &r.items {
        assert_eq!(it["mode"], "build", "fallback uses the mode column, not meta_json: {it:?}");
        assert_eq!(it["traceId"], format!("zcode-{}", it["taskId"].as_str().unwrap()));
    }
    let ph = r.items.iter().find(|i| i["taskId"] == "ph").unwrap();
    assert_eq!((ph["cronAutomationId"].as_str(), ph["unreadAt"].as_i64(), ph["model"].as_str(), ph["provider"].as_str()), (Some("col-cron"), Some(77), Some("col-model"), Some("glm")));
}

#[test]
fn unread_at_column_overrides_meta_and_cron_column_is_fallback_only() {
    let (_d, c) = fixture();
    let meta = r#"{"taskId":"u","traceId":"x","title":"t","workspacePath":"/w","createdAt":1,"updatedAt":1,"mode":"build","unreadAt":5,"cronAutomationId":"from-meta"}"#;
    insert(&c, "/w", "u", Some(("T", 1, 1)), 0, 0, 0, "", meta);
    c.execute("UPDATE tasks SET cron_automation_id='from-col', off_peak_task_id='op-col' WHERE task_id='u'", []).unwrap();
    let it = query_task_list(&c, &q(ListKind::Active, vec![scope("/w")])).unwrap().items.remove(0);
    assert!(it.get("unreadAt").is_none(), "NULL unread_at column removes meta unreadAt");
    assert_eq!(it["cronAutomationId"], "from-meta");
    assert_eq!(it["offPeakTaskId"], "op-col");
}

#[test]
fn search_title_or_body_with_snippets() {
    let (_d, c) = fixture();
    let body = format!("{}needle in the middle{}", "x".repeat(60), "y".repeat(200));
    insert(&c, "/w", "body", Some(("Other", 1, 1)), 0, 0, 0, &body, "{}");
    insert(&c, "/w", "title", Some(("The NEEDLE title", 1, 2)), 0, 0, 0, "short text", "{}");
    insert(&c, "/w", "none", Some(("zzz", 1, 3)), 0, 0, 0, "nothing", "{}");
    let mut query = q(ListKind::Active, vec![scope("/w")]);
    query.search = Some("  Needle ".into());
    let r = query_task_list(&c, &query).unwrap();
    assert_eq!(ids(&r), ["title", "body"]);
    assert_eq!(r.total, 2);
    let title = &r.items[0];
    assert_eq!(title["searchSnippet"], "short text", "title hit falls back to the whole text");
    let b = &r.items[1];
    let snip = b["searchSnippet"].as_str().unwrap();
    assert!(snip.starts_with("...") && snip.contains("needle in the middle") && snip.ends_with("..."), "{snip}");
    assert!(snip.encode_utf16().count() <= 140);
    assert_eq!(b["searchSnippets"], json!([snip]));
    // blank search == no search
    query.search = Some("   ".into());
    assert_eq!(query_task_list(&c, &query).unwrap().items.len(), 3);
    assert!(query_task_list(&c, &query).unwrap().items[0].get("searchSnippet").is_none());
}

#[test]
fn snippet_builder_rules() {
    assert!(build_search_snippets("text", None).is_empty());
    assert!(build_search_snippets("   ", Some("a")).is_empty());
    // up to 4, overlapping windows are merged
    let spaced = ["hit", &"-".repeat(150)].concat().repeat(6);
    let s = build_search_snippets(&spaced, Some("hit"));
    assert_eq!(s.len(), 4);
    let close = build_search_snippets("hit hit hit tail", Some("hit"));
    assert_eq!(close.len(), 1, "near-duplicate windows collapse");
    // whitespace collapses
    assert_eq!(build_search_snippets("a\n\n  needle \t b", Some("needle")), ["a needle b"]);
    // UTF-16 unit windows: astral chars count two units; no panic, valid output
    let emoji = format!("{}needle{}", "😀".repeat(30), "😀".repeat(80));
    let s = build_search_snippets(&emoji, Some("needle"));
    assert_eq!(s.len(), 1);
    assert!(s[0].encode_utf16().count() <= 140);
    // multibyte search term (Arabic)
    assert_eq!(build_search_snippets("مرحبا بالعالم", Some("بالعالم")), ["مرحبا بالعالم"]);
}

#[test]
fn list_metas_deleted_ids_and_single_get() {
    let (_d, c) = fixture();
    insert(&c, "/w", "a", Some(("A", 1, 1)), 1, 0, 0, "", "{}");
    insert(&c, "/w", "b", Some(("B", 1, 2)), 0, 1, 0, "", "{}");
    insert(&c, "/w", "d", Some(("D", 1, 3)), 0, 0, 1, "", "{}");
    insert(&c, "/y", "o", Some(("O", 1, 4)), 0, 0, 0, "", "{}");
    let all = list_task_metas(&c, &ListMetasParams::default()).unwrap();
    assert_eq!(all.iter().map(|m| m["taskId"].as_str().unwrap()).collect::<Vec<_>>(), ["o", "b", "a"]);
    let with_deleted = list_task_metas(&c, &ListMetasParams { include_deleted: true, ..Default::default() }).unwrap();
    assert_eq!(with_deleted.len(), 4);
    let ws = list_task_metas(&c, &ListMetasParams { workspace_path: Some("/w".into()), pinned: Some(true), ..Default::default() }).unwrap();
    assert_eq!(ws.len(), 1);
    assert_eq!(list_deleted_task_ids(&c, "/w", None, None).unwrap(), ["d"]);
    assert!(get_task_meta(&c, "/w", None, "d").unwrap().is_none());
    assert_eq!(get_task_meta(&c, "/w", None, "a").unwrap().unwrap()["title"], "A");
    assert!(get_task_meta(&c, "/w", None, "zzz").unwrap().is_none());
}

#[test]
fn query_never_writes() {
    let (_d, c) = fixture();
    insert(&c, "/w", "a", Some(("A", 1, 1)), 0, 0, 0, "", "{}");
    let n = |c: &Connection| c.query_row("SELECT total_changes()", [], |r| r.get::<_, i64>(0)).unwrap();
    let before = n(&c);
    query_task_list(&c, &q(ListKind::Active, vec![scope("/w")])).unwrap();
    assert_eq!(n(&c), before);
}
