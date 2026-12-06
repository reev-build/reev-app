//! DeleteSession purges the session directory; session/close is close-without-delete.
//! A delete issued mid-turn defers the purge to the turn thread's exit so the tail's
//! writes land before the directory goes, never after.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// The store root is unique per call, not per millisecond. Three tests in this binary are
/// threads of one process, so `pid + now_ms()` alone hands two of them the same directory when
/// they start inside the same millisecond, and then one test's session shows up in another's
/// `session/list` (delete_purges_the_directory_and_the_listing read 1 where it expected 0).
static ROOT_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn file_engine(steps: Vec<Vec<ModelEvent>>, delay_ms: u64) -> (Engine, PathBuf) {
    let root = std::env::temp_dir().join(format!(
        "reev-del-{}-{}-{}",
        std::process::id(),
        now_ms(),
        ROOT_SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    let store = FileStore::new(&root).unwrap();
    let m = ScriptedModel::new(steps);
    let mut m = m;
    m.delay_ms = delay_ms;
    let e = Engine::new(EngineConfig::new(Arc::new(store), Arc::new(m), Arc::new(FakeTools)));
    (e, root)
}

fn create(e: &Engine) -> String {
    e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string()
}

/// Any on-disk path belonging to the session (layout-agnostic: walk the store root).
fn session_files(root: &Path, id: &str) -> Vec<PathBuf> {
    let mut out = vec![];
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        if let Ok(rd) = std::fs::read_dir(&d) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.to_string_lossy().contains(id) {
                    out.push(p);
                }
            }
        }
    }
    out
}

#[test]
fn delete_purges_the_directory_and_the_listing() {
    let (e, root) = file_engine(vec![vec![ModelEvent::Text("a".repeat(300))]], 0);
    let id = create(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "hello there"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert!(!session_files(&root, &id).is_empty(), "session wrote files before delete");
    let r = e.handle("session/delete", json!({"sessionId": id})).unwrap();
    assert_eq!(r["status"], json!("deleted"));
    assert!(session_files(&root, &id).is_empty(), "delete must not leave bytes: {:?}", session_files(&root, &id));
    let listed = e.handle("session/list", json!({})).unwrap();
    assert_eq!(listed["sessions"].as_array().unwrap().len(), 0, "deleted session must not reappear in the list");
}

#[test]
fn close_is_close_without_delete() {
    let (e, root) = file_engine(vec![vec![ModelEvent::Text("a".repeat(300))]], 0);
    let id = create(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "hello there"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    e.handle("session/close", json!({"sessionId": id})).unwrap();
    assert!(!session_files(&root, &id).is_empty(), "close keeps the bytes on disk");
}

#[test]
fn delete_mid_turn_purges_after_the_turn_exits() {
    // a slow step keeps the turn alive across the delete; the purge must wait for the tail
    let (e, root) = file_engine(vec![vec![ModelEvent::Text("a".repeat(300))]], 300);
    let id = create(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "hello there"})).unwrap();
    let r = e.handle("session/delete", json!({"sessionId": id})).unwrap();
    assert_eq!(r["status"], json!("deleted"), "delete is accepted while the turn unwinds");
    // the turn thread purges at exit; give it the delay plus the tail
    for _ in 0..40 {
        if session_files(&root, &id).is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(session_files(&root, &id).is_empty(), "deferred purge must still remove every byte: {:?}", session_files(&root, &id));
}

/// Two engines never share a store root: a collision is what turned the delete test red on CI,
/// with the session it expected to have deleted replaced in the listing by another test's.
#[test]
fn every_engine_gets_its_own_root() {
    use std::sync::{Arc, Barrier};
    let n = 8;
    let barrier = Arc::new(Barrier::new(n));
    let handles: Vec<_> = (0..n)
        .map(|_| {
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                barrier.wait();
                let (_e, root) = file_engine(vec![], 0);
                root
            })
        })
        .collect();
    let roots: Vec<PathBuf> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    let distinct: std::collections::HashSet<&PathBuf> = roots.iter().collect();
    assert_eq!(distinct.len(), n, "{} engines produced {} distinct roots: {:?}", n, distinct.len(), roots);
}
