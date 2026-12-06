//! Coverage, not bounds. A session larger than the per-session cap must either be indexed whole or the
//! index must say it is not: a user who searches a session the feeder cut gets a short list, no error,
//! and concludes the search is bad.
//!
//! The measured defect was a cap (8 MB, `FeedOptions::default`) smaller than one allowed tool result
//! (10 MB), so the cut landed inside a single JSON line: `sessions_truncated 1, messages_indexed 1 of
//! 32`, and the index file was 90 KB, so it never looked like a size problem from outside.
//!
//! These tests are written as invariants rather than against one cap strategy: they hold whether the
//! feeder reads a session whole, spills the oversized part, or still truncates and reports it.
use reev_fts::hub::{Hub, HubConfig};
use reev_fts::{FeedOptions, FtsIndex, SearchOptions};
use serde_json::json;
use std::path::Path;

/// `<root>/<session_id>/meta.json` + `messages.jsonl`, the `reev-agent-core` `FileStore` layout.
/// Small messages, then one message far bigger than the cap (no newline inside it, so a byte cut lands
/// mid-line), then more small messages: the newest end is what a bounded reader keeps.
fn write_session_with_a_huge_message(root: &Path, id: &str, small: usize, huge_bytes: usize) {
    let d = root.join(id);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(
        d.join("meta.json"),
        json!({"sessionId": id, "title": "big session", "updatedAt": 1_700_000_000_000u64}).to_string(),
    )
    .unwrap();
    let mut body = String::new();
    let mut push = |mid: String, text: String| {
        body.push_str(&json!({"id": mid, "role": "user", "parts": [{"type": "text", "text": text}], "ts": 1}).to_string());
        body.push('\n');
    };
    for i in 0..small {
        push(format!("before-{i}"), format!("small message {i}"));
    }
    push("huge".into(), "h".repeat(huge_bytes));
    for i in 0..small {
        push(format!("after-{i}"), format!("after message {i}"));
    }
    std::fs::write(d.join("messages.jsonl"), body).unwrap();
}

/// Messages the index cannot answer for. A hit is one row, so an empty result means the text is not in
/// the index at all.
fn missing_messages(ix: &FtsIndex, small: usize) -> Vec<String> {
    let o = SearchOptions::default();
    let mut missing = Vec::new();
    for i in 0..small {
        let q = format!("small message {i}");
        if ix.search(&q, &o).unwrap().is_empty() {
            missing.push(q);
        }
    }
    missing
}

#[test]
fn a_message_bigger_than_the_cap_is_indexed_whole_or_the_index_says_it_is_behind() {
    let d = tempfile::tempdir().unwrap();
    write_session_with_a_huge_message(d.path(), "s", 8, 4096);
    let mut ix = FtsIndex::open_in_memory().unwrap();
    let cap = FeedOptions { max_session_bytes: 1024, ..Default::default() };
    let r = ix.feed_from_store(d.path(), &cap, true).unwrap();

    let missing = missing_messages(&ix, 8);
    let behind = ix.feed_state().unwrap().behind;
    assert!(
        missing.is_empty() || behind,
        "{} of 8 messages are not in the index and the index does not say it is behind \
         (sessions_truncated {}, messages_indexed {}): silent partial coverage",
        missing.len(),
        r.sessions_truncated,
        r.messages_indexed
    );
    if !missing.is_empty() {
        // Whatever a bounded reader keeps is the newest end of an append-only file, and a line cut in
        // half is skipped once rather than parsed into a wrong message.
        let o = SearchOptions::default();
        assert_eq!(ix.search("after message 7", &o).unwrap().len(), 1, "the newest message survives a cut");
        assert!(r.messages_skipped_bad_json <= 1, "a cut line is one skipped line, not coverage");
    }
}

#[test]
fn a_cut_session_does_not_become_complete_on_the_next_pass() {
    let d = tempfile::tempdir().unwrap();
    write_session_with_a_huge_message(d.path(), "s", 8, 4096);
    let mut ix = FtsIndex::open_in_memory().unwrap();
    let cap = FeedOptions { max_session_bytes: 1024, ..Default::default() };

    let first = ix.feed_from_store(d.path(), &cap, true).unwrap();
    // Nothing on disk changed, so this pass re-reads nothing: it is exactly the pass a phone runs a
    // second later, when the user types their next query.
    let second = ix.feed_from_store(d.path(), &cap, true).unwrap();

    let missing = missing_messages(&ix, 8);
    let behind = ix.feed_state().unwrap().behind;
    assert!(
        missing.is_empty() || behind,
        "{} of 8 messages are missing and the index now reports itself complete: the first pass was \
         behind ({} sessions cut) and the second pass cleared the flag without reading anything \
         ({} sessions cut). search.status then tells the app the index is complete.",
        missing.len(),
        first.sessions_truncated,
        second.sessions_truncated
    );
}

#[test]
fn search_status_tells_the_app_when_a_session_was_cut() {
    let d = tempfile::tempdir().unwrap();
    write_session_with_a_huge_message(d.path(), "s", 8, 4096);
    let data = tempfile::tempdir().unwrap();
    let mut hub = Hub::open(HubConfig {
        fts_db: data.path().join("fts.db"),
        cli_db: None,
        export_dir: data.path().join("exp"),
        backup_dir: data.path().join("bak"),
        engine_sessions: Some(d.path().to_path_buf()),
        feed: FeedOptions { max_session_bytes: 1024, ..Default::default() },
    })
    .unwrap();

    let sync = hub.call("search.sync", &json!({})).unwrap();
    let status = hub.call("search.status", &json!({})).unwrap();
    let hits = hub.call("search.messages", &json!({"query": "small message 0"})).unwrap();
    let found = !hits["hits"].as_array().unwrap().is_empty();
    let cut = sync["sessionsTruncated"].as_u64().unwrap_or(0) > 0;
    if found {
        // The session was read whole, so there is nothing to warn about.
        assert_eq!(status["feedBehind"], json!(false), "a complete index does not warn");
    } else {
        // The app has to be able to tell "no matches" from "not indexed yet".
        assert!(cut, "the oldest message is missing and the sync did not report a cut");
        assert_eq!(status["feedBehind"], json!(true), "a cut session is visible to the app, not swallowed");
    }
}

#[test]
fn a_cut_session_stops_being_behind_once_it_is_read_whole() {
    let d = tempfile::tempdir().unwrap();
    write_session_with_a_huge_message(d.path(), "s", 8, 4096);
    let mut ix = FtsIndex::open_in_memory().unwrap();
    let small = FeedOptions { max_session_bytes: 1024, ..Default::default() };
    let cut = ix.feed_from_store(d.path(), &small, true).unwrap();
    if cut.sessions_truncated == 0 {
        // A feeder that reads every session whole never sets the flag, and this test has nothing to say.
        return;
    }
    assert!(ix.feed_state().unwrap().behind);

    // A rewind rewrites the file, so the fingerprint changes and the next pass reads it whole: the
    // session stops being one the index is missing part of. A flag that can only ever be set is a
    // warning that never expires, which is its own kind of false statement.
    write_session_with_a_huge_message(d.path(), "s", 3, 16);
    let whole = ix.feed_from_store(d.path(), &small, true).unwrap();
    assert_eq!(whole.sessions_truncated, 0);
    assert!(missing_messages(&ix, 3).is_empty(), "the rewritten session is indexed whole");
    assert!(!ix.feed_state().unwrap().behind, "so the index stops claiming to be behind");
}

#[test]
fn a_pruned_cut_session_does_not_keep_the_index_behind() {
    let d = tempfile::tempdir().unwrap();
    write_session_with_a_huge_message(d.path(), "s", 8, 4096);
    let mut ix = FtsIndex::open_in_memory().unwrap();
    let small = FeedOptions { max_session_bytes: 1024, ..Default::default() };
    let cut = ix.feed_from_store(d.path(), &small, true).unwrap();
    if cut.sessions_truncated == 0 {
        return;
    }
    assert!(ix.feed_state().unwrap().behind);

    // The session is deleted. A session that no longer exists cannot be missing messages, so leaving
    // it in the cut set would leave the index warning about a session nobody can open.
    std::fs::remove_dir_all(d.path().join("s")).unwrap();
    let r = ix.feed_from_store(d.path(), &small, true).unwrap();
    assert_eq!(r.sessions_pruned, 1);
    assert!(!ix.feed_state().unwrap().behind, "the flag follows the sessions that exist");
}
