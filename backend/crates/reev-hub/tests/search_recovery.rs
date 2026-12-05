//! A torn FTS index must not take the search channel down, and an index that had to be recreated must be
//! refilled before it answers. Both were false before the boot open recovered: the plain open failed, the
//! channel printed one "search disabled" line and was gone for the life of the process, while the recovering
//! open that could have fixed it lived on another handle.
use reev_hub::search::{SearchPaths, SearchWorker};
use serde_json::json;
use std::path::{Path, PathBuf};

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

fn paths(fts: PathBuf, store: PathBuf) -> SearchPaths {
    SearchPaths { fts_db: fts, cli_db: None, export_dir: store.join("export"), backup_dir: store.join("backup"), engine_sessions: Some(store) }
}

/// A torn write: corrupt pages past the header so `quick_check` fails while the file is still a database.
fn damage(path: &Path) {
    let mut b = std::fs::read(path).unwrap();
    assert!(b.len() > 5000, "index too small to damage meaningfully: {} bytes", b.len());
    for x in b.iter_mut().skip(4096).take(400) {
        *x ^= 0xFF;
    }
    std::fs::write(path, &b).unwrap();
}

#[test]
fn a_recreated_index_is_refilled_before_the_channel_answers() {
    let d = tempfile::tempdir().unwrap();
    let store = d.path().join("sessions");
    write_session(&store, "s1", "إصلاح الدفع", &[("m1", "user", "the payment sheet hangs"), ("m2", "assistant", "fixed the retry")]);
    let fts = d.path().join("search").join("fts.db");
    std::fs::create_dir_all(fts.parent().unwrap()).unwrap();

    // First process: the index is built from the store, then the file is left torn behind it.
    {
        let w = SearchWorker::start(paths(fts.clone(), store.clone()).into_config()).expect("first start");
        let hits = w.call("search.messages", json!({"query": "payment"})).unwrap();
        assert_eq!(hits["hits"].as_array().map(|a| a.len()), Some(1), "sanity: the store is indexed: {hits}");
    }
    // Fold the WAL into the main file, as the app does when it goes to background, so the damage lands in the
    // file the next process opens rather than in a WAL it would discard anyway.
    {
        let mut ix = reev_fts::FtsIndex::open(&fts).unwrap();
        ix.maintenance().unwrap();
    }
    damage(&fts);

    // Second process, worst order: the search worker is the first thing to open the torn file.
    let w = SearchWorker::start(paths(fts.clone(), store.clone()).into_config()).expect("boot open must not fail on a torn index");
    // Observed before any query: the read path also feeds from the store, so a count read only after a search
    // would pass even with the boot refill removed. This is the assertion that fails if the refill is skipped.
    let early = reev_fts::FtsIndex::open(&fts).expect("read the index the worker just opened");
    assert!(
        early.message_count().unwrap() >= 2,
        "the recreated index must be refilled before the channel answers anything, not on the first query"
    );
    drop(early);
    let hits = w.call("search.messages", json!({"query": "payment"})).unwrap();
    assert_eq!(
        hits["hits"].as_array().map(|a| a.len()),
        Some(1),
        "the index was recreated, so the channel must answer from the session store, not from an empty index: {hits}"
    );
    let status = w.call("search.status", json!({})).unwrap();
    assert!(status["sessions"].as_u64().unwrap_or(0) >= 1, "status reports the refilled index: {status}");

    // A second owner of the same file (the history-context provider) reads what the worker refilled.
    let (ix, rec) = reev_fts::FtsIndex::open_recovering(&fts).expect("second open");
    assert!(!rec.needs_resync(), "the refilled index is healthy: {rec:?}");
    assert!(ix.message_count().unwrap() >= 2, "the second handle sees the refilled index, not an empty one");
}

#[test]
fn a_healthy_index_answers_without_a_refill() {
    let d = tempfile::tempdir().unwrap();
    let store = d.path().join("sessions");
    write_session(&store, "s1", "Parser work", &[("m1", "user", "refactor the parser")]);
    let fts = d.path().join("search").join("fts.db");
    std::fs::create_dir_all(fts.parent().unwrap()).unwrap();
    let _ = SearchWorker::start(paths(fts.clone(), store.clone()).into_config()).unwrap();
    let w = SearchWorker::start(paths(fts, store).into_config()).unwrap();
    let hits = w.call("search.messages", json!({"query": "parser"})).unwrap();
    assert_eq!(hits["hits"].as_array().map(|a| a.len()), Some(1), "{hits}");
}
