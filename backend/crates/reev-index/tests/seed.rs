//! Cold-start seeding: CLI store -> stored summaries -> publisher (seed + merge_missing).
use reev_index::types::*;
use reev_index::publisher::SessionsIndexPublisher;
use rusqlite::params;

#[test]
fn store_summaries_seed_publisher_and_merge_missing_only_adds_new() {
    let d = tempfile::tempdir().unwrap();
    let mut c = reev_data::db::open(&d.path().join("s.sqlite"), 25).unwrap();
    reev_data::db::migrate_cli_store(&mut c, &d.path().join("bk")).unwrap();
    c.execute("INSERT INTO project(id,worktree,time_created,time_updated,sandboxes) VALUES('p','/w',1,1,'[]')", []).ok();
    let add = |id: &str, dir: &str, upd: i64, tt: &str, outcome: Option<&str>, ws: Option<&str>| {
        c.execute("INSERT INTO session(id,project_id,workspace_id,slug,directory,title,version,time_created,time_updated,task_type,last_outcome) VALUES(?,'p',?,?,?,?,'0.1',1,?,?,?)", params![id, ws, id, dir, id, upd, tt, outcome]).unwrap();
    };
    add("a", "/w", 10, "interactive", Some("error"), None);
    add("b", "/w", 20, "interactive", Some("interrupted"), None);
    add("c", "/w", 30, "subagent", None, None);
    add("d", "/other", 40, "interactive", None, None);
    add("r", "/w", 50, "interactive", None, Some("remote:server:s:/w"));
    let vals = reev_data::clistore::stored_session_summaries(&c, "/w").unwrap();
    let ids: Vec<&str> = vals.iter().map(|v| v["sessionId"].as_str().unwrap()).collect();
    assert_eq!(ids, ["r", "b", "a"]); // local filter is by path only, newest first; subagent and other dirs excluded
    let summaries: Vec<SessionSummary> = vals.into_iter().map(|v| serde_json::from_value(v).unwrap()).collect();
    assert_eq!(summaries[1].phase, SessionPhase::CompletedInterrupted);
    assert_eq!(summaries[2].phase, SessionPhase::Error);
    let mut p = SessionsIndexPublisher::new("/w", "e1", || 0);
    for s in summaries.clone() { p.seed(s); }
    assert!(!p.merge_missing_stored_summaries(summaries));
    add("e", "/w", 60, "fork", None, None);
    let again: Vec<SessionSummary> = reev_data::clistore::stored_session_summaries(&c, "/w").unwrap().into_iter().map(|v| serde_json::from_value(v).unwrap()).collect();
    assert!(p.merge_missing_stored_summaries(again));
    let remote = reev_data::clistore::stored_session_summaries(&c, "remote:server:s:/w").unwrap();
    assert_eq!(remote.len(), 1);
    assert_eq!(remote[0]["sessionId"], "r");
}
