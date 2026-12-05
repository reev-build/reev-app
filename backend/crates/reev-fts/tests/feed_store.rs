//! The engine-store feeder: the index a phone gets with no CLI db. Sessions are the `reev-agent-core`
//! `FileStore` layout (`<root>/<session_id>/meta.json` + `messages.jsonl`).
use reev_fts::hub::{Hub, HubConfig};
use reev_fts::{FeedOptions, FtsIndex, SearchOptions};
use serde_json::json;
use std::path::Path;

fn write_session(root: &Path, id: &str, title: &str, msgs: &[(&str, &str, &str)]) {
    let d = root.join(id);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("meta.json"), json!({"sessionId": id, "title": title, "updatedAt": 1_700_000_000_000u64}).to_string()).unwrap();
    let mut body = String::new();
    for (mid, role, text) in msgs {
        body.push_str(&json!({"id": mid, "role": role, "parts": [{"type": "text", "text": text}], "ts": 1}).to_string());
        body.push('\n');
    }
    std::fs::write(d.join("messages.jsonl"), body).unwrap();
}

fn seeded() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    write_session(d.path(), "s1", "إصلاح الدفع", &[("m1", "user", "the payment sheet hangs"), ("m2", "assistant", "fixed the retry")]);
    write_session(d.path(), "s2", "Parser work", &[("m3", "user", "refactor the parser")]);
    d
}

#[test]
fn first_pass_indexes_sessions_and_text_parts() {
    let d = seeded();
    // a message with no text part (a tool call only) is not indexed
    let p = d.path().join("s1").join("messages.jsonl");
    let mut body = std::fs::read_to_string(&p).unwrap();
    body.push_str(&json!({"id": "m9", "role": "tool", "parts": [{"type": "toolCall", "id": "t1", "name": "bash", "input": {}}], "ts": 2}).to_string());
    body.push('\n');
    std::fs::write(&p, body).unwrap();

    let mut ix = FtsIndex::open_in_memory().unwrap();
    let r = ix.feed_from_store(d.path(), &FeedOptions::default(), true).unwrap();
    assert_eq!((r.sessions_seen, r.sessions_indexed, r.messages_indexed), (2, 2, 3));
    assert!(!r.behind());
    assert_eq!((ix.session_count().unwrap(), ix.message_count().unwrap()), (2, 3));
    let o = SearchOptions::default();
    assert_eq!(ix.search("payment", &o).unwrap()[0].session_id, "s1");
    assert_eq!(ix.search_sessions("الدفع", 5).unwrap()[0].session_id, "s1", "the Arabic title is searchable");
    assert_eq!(ix.get_session("s2").unwrap().unwrap().title, "Parser work");
    let st = ix.feed_state().unwrap();
    assert!(!st.behind);
    assert!(st.last_error.is_none());
    assert!(st.last_at.is_some());
}

#[test]
fn unchanged_sessions_are_not_reread() {
    let d = seeded();
    let mut ix = FtsIndex::open_in_memory().unwrap();
    ix.feed_from_store(d.path(), &FeedOptions::default(), true).unwrap();
    let r = ix.feed_from_store(d.path(), &FeedOptions::default(), true).unwrap();
    assert_eq!((r.sessions_seen, r.sessions_indexed, r.sessions_unchanged, r.messages_indexed), (2, 0, 2, 0));
}

#[test]
fn an_appended_message_is_indexed_and_a_rewind_drops_the_removed_one() {
    let d = seeded();
    let mut ix = FtsIndex::open_in_memory().unwrap();
    ix.feed_from_store(d.path(), &FeedOptions::default(), true).unwrap();
    // append: only the touched session is re-read
    let p = d.path().join("s1").join("messages.jsonl");
    let mut body = std::fs::read_to_string(&p).unwrap();
    body.push_str(&json!({"id": "m4", "role": "user", "parts": [{"type": "text", "text": "now it also exports"}], "ts": 3}).to_string());
    body.push('\n');
    std::fs::write(&p, body).unwrap();
    let r = ix.feed_from_store(d.path(), &FeedOptions::default(), true).unwrap();
    assert_eq!((r.sessions_indexed, r.sessions_unchanged, r.messages_indexed), (1, 1, 3));
    let o = SearchOptions::default();
    assert_eq!(ix.search("exports", &o).unwrap().len(), 1);
    // rewind: the file keeps only the first message, so the dropped ones must not stay searchable
    write_session(d.path(), "s1", "إصلاح الدفع", &[("m1", "user", "the payment sheet hangs")]);
    let r = ix.feed_from_store(d.path(), &FeedOptions::default(), true).unwrap();
    assert_eq!((r.sessions_indexed, r.messages_indexed), (1, 1));
    assert!(ix.search("exports", &o).unwrap().is_empty(), "a rewound message leaves no stale hit");
    assert!(ix.search("retry", &o).unwrap().is_empty());
    assert_eq!(ix.message_count().unwrap(), 2, "s1 keeps one message, s2 one");
}

#[test]
fn a_deleted_session_is_pruned() {
    let d = seeded();
    let mut ix = FtsIndex::open_in_memory().unwrap();
    ix.feed_from_store(d.path(), &FeedOptions::default(), true).unwrap();
    std::fs::remove_dir_all(d.path().join("s2")).unwrap();
    let r = ix.feed_from_store(d.path(), &FeedOptions::default(), true).unwrap();
    assert_eq!((r.sessions_seen, r.sessions_pruned), (1, 1));
    assert!(ix.get_session("s2").unwrap().is_none());
    assert!(ix.search("parser", &SearchOptions::default()).unwrap().is_empty());
    // a store that is not there at all is an empty store, not a wipe
    let r = ix.feed_from_store(&d.path().join("missing"), &FeedOptions::default(), true).unwrap();
    assert_eq!(r, reev_fts::FeedReport::default());
    assert_eq!(ix.session_count().unwrap(), 1);
}

#[test]
fn a_torn_last_line_is_skipped_not_fatal() {
    let d = seeded();
    let p = d.path().join("s2").join("messages.jsonl");
    let mut body = std::fs::read_to_string(&p).unwrap();
    body.push_str("{\"id\":\"m9\",\"parts\":[");
    std::fs::write(&p, body).unwrap();
    let mut ix = FtsIndex::open_in_memory().unwrap();
    let r = ix.feed_from_store(d.path(), &FeedOptions::default(), true).unwrap();
    assert_eq!((r.messages_indexed, r.messages_skipped_bad_json), (3, 1));
    assert!(!r.behind(), "a crash-torn tail is normal, not a reason to call search incomplete");
}

#[test]
fn one_unreadable_session_does_not_hide_the_rest() {
    let d = seeded();
    let bad = d.path().join("s3");
    std::fs::create_dir_all(&bad).unwrap();
    std::fs::write(bad.join("meta.json"), "{not json").unwrap();
    let mut ix = FtsIndex::open_in_memory().unwrap();
    let r = ix.feed_from_store(d.path(), &FeedOptions::default(), true).unwrap();
    assert_eq!((r.sessions_seen, r.sessions_indexed, r.sessions_skipped), (3, 2, 1));
    assert_eq!(ix.session_count().unwrap(), 2);
    // the pass completed: one bad session is a skip, not a failed feed
    let st = ix.feed_state().unwrap();
    assert!(st.last_error.is_none(), "a corrupt session must not fail the pass: {:?}", st.last_error);
    assert!(!st.behind);
}

#[test]
fn a_bound_cuts_the_pass_and_the_next_one_converges() {
    let d = seeded();
    let mut ix = FtsIndex::open_in_memory().unwrap();
    let one = FeedOptions { max_sessions: 1, ..Default::default() };
    let r = ix.feed_from_store(d.path(), &one, true).unwrap();
    assert!(r.truncated);
    assert!(r.behind());
    assert_eq!(r.sessions_indexed, 1);
    assert!(ix.feed_state().unwrap().behind, "status says the index is behind, not that search is complete");
    let r = ix.feed_from_store(d.path(), &FeedOptions::default(), true).unwrap();
    assert!(!r.truncated);
    assert_eq!((r.sessions_indexed, r.sessions_unchanged), (1, 1));
    assert!(!ix.feed_state().unwrap().behind);
    assert_eq!(ix.session_count().unwrap(), 2);
}

#[test]
fn a_session_larger_than_the_per_session_bound_keeps_its_newest_messages() {
    let d = tempfile::tempdir().unwrap();
    let mut msgs: Vec<(String, String, String)> = vec![];
    for i in 0..40 {
        msgs.push((format!("m{i}"), "user".into(), format!("filler line number {i} with some words in it")));
    }
    msgs.push(("last".into(), "user".into(), "the needle at the end".into()));
    let refs: Vec<(&str, &str, &str)> = msgs.iter().map(|(a, b, c)| (a.as_str(), b.as_str(), c.as_str())).collect();
    write_session(d.path(), "big", "big", &refs);
    let mut ix = FtsIndex::open_in_memory().unwrap();
    let small = FeedOptions { max_session_bytes: 512, ..Default::default() };
    let r = ix.feed_from_store(d.path(), &small, true).unwrap();
    assert_eq!(r.sessions_truncated, 1);
    assert!(r.behind());
    let o = SearchOptions::default();
    assert_eq!(ix.search("needle", &o).unwrap().len(), 1, "the tail of an append-only history is what a user searches");
}

fn hub_cfg(dir: &Path, engine: Option<std::path::PathBuf>) -> HubConfig {
    HubConfig {
        fts_db: dir.join("fts.db"),
        cli_db: None,
        export_dir: dir.join("exp"),
        backup_dir: dir.join("bak"),
        engine_sessions: engine,
        feed: FeedOptions::default(),
    }
}

#[test]
fn search_sync_feeds_from_the_engine_store_when_there_is_no_cli_db() {
    let d = seeded();
    let data = tempfile::tempdir().unwrap();
    let mut hub = Hub::open(hub_cfg(data.path(), Some(d.path().to_path_buf()))).unwrap();
    let r = hub.call("search.sync", &json!({})).unwrap();
    assert_eq!(r["source"], "engine");
    assert_eq!((r["sessionsReindexed"].as_u64(), r["messagesIndexed"].as_u64()), (Some(2), Some(3)));
    let st = hub.call("search.status", &json!({})).unwrap();
    assert_eq!((st["sessions"].as_i64(), st["messages"].as_i64()), (Some(2), Some(3)));
    assert_eq!(st["engineStoreConfigured"], json!(true));
    assert_eq!(st["cliStoreConfigured"], json!(false));
    assert_eq!(st["feedBehind"], json!(false));
    assert_eq!(hub.call("search.messages", &json!({"query": "parser"})).unwrap()["hits"][0]["sessionId"], json!("s2"));
    // no CLI db and no engine store: still refused, as before
    let mut bare = Hub::open(hub_cfg(data.path(), None)).unwrap();
    assert_eq!(bare.call("search.sync", &json!({})).unwrap_err().code, "no_cli_store");
}

/// The measured defect this replaces: one 10 MB Bash result in a 32-message session used to consume the whole
/// per-session budget, so the cut landed inside that message and the index kept 1 message of 32
/// (`sessions_truncated: 1, messages_indexed: 1`). The session's other messages must survive a huge result.
#[test]
fn one_huge_tool_result_does_not_evict_the_rest_of_the_session() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let dir = root.join("s1");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("meta.json"), json!({"sessionId": "s1", "title": "long build", "updatedAt": 1u64}).to_string()).unwrap();
    let mut body = String::new();
    for i in 0..31 {
        body.push_str(&json!({"id": format!("m{i}"), "role": "user", "parts": [{"type": "text", "text": format!("question number {i} about the deploy")}], "ts": i}).to_string());
        body.push('\n');
    }
    // The one capped Bash result, as the engine stores it: a single text part of 10 MB.
    let huge = "build output line\n".repeat(10 * 1024 * 1024 / 18 + 1);
    body.push_str(&json!({"id": "mbig", "role": "tool", "parts": [{"type": "text", "text": huge}], "ts": 99}).to_string());
    body.push('\n');
    std::fs::write(dir.join("messages.jsonl"), body).unwrap();

    let db = d.path().join("fts.db");
    let mut ix = FtsIndex::open(&db).unwrap();
    let r = ix.feed_from_store(root, &FeedOptions::default(), true).unwrap();
    assert_eq!(r.sessions_truncated, 0, "the newest messages fit the session budget once the huge one is cut");
    assert_eq!(r.messages_truncated, 1, "the huge result is indexed up to the per-message bound, and reported");
    assert_eq!(r.messages_indexed, 32, "every message of the session is in the index, not just the last one");
    assert!(r.behind(), "a truncated message is coverage the index does not have, and it says so");
    // The oldest question is searchable, and so is the huge result's beginning.
    assert_eq!(ix.search("deploy", &SearchOptions { limit: 50, ..Default::default() }).unwrap().len(), 31);
    assert_eq!(ix.search("build output", &SearchOptions::default()).unwrap()[0].message_id, "mbig");
    // The disk half of the same fix: the index does not carry the 10 MB result, it carries its bound.
    ix.maintenance().unwrap();
    let size = std::fs::metadata(&db).unwrap().len();
    assert!(size < 2 * 1024 * 1024, "index stays small for a session with one 10 MB result, got {size} bytes");
}
