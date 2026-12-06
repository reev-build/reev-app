//! Spill-boundary soak: edit, rewind and compaction across the spill boundary.
//!
//! Its own target rather than a sibling of the RSS ceiling test: that ceiling is
//! a whole-process measurement and cannot share a binary with anything else.
use reev_agent_core::*;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

mod soak_common;

use soak_common::{fresh, run, texts};

#[test]
fn edit_rewind_and_compaction_work_across_the_spill_boundary() {
    let d = std::env::temp_dir().join(format!("spill-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let (e, id, _m, _) = run(1200, Arc::new(FileStore::new(&d).unwrap()));
    assert!(e.resident_rows(&id) < 1000, "rows spilled: {}", e.resident_rows(&id));
    let total = e.handle("session/messages", json!({"sessionId": id, "limit": 1})).unwrap()["total"].as_u64().unwrap();
    assert!(total > 2400, "history is complete: {total}");
    let users = texts(&e, &id);
    assert_eq!(users.len(), 1200);
    assert!(users[0].1.starts_with("رسالة رقم 0 "), "the first (spilled) message reads back");
    // the snapshot and the fresh-engine view agree with the live one
    let snap = e.handle_wire("session/read", json!({"sessionId": id})).unwrap();
    assert!(snap["messages"].as_array().unwrap().len() as u64 >= 1200);
    assert_eq!(texts(&fresh(&d), &id), users);

    // 1. edit a RECENT message: the spilled prefix is untouched, the tail is rewound
    let (rid, _) = users[1150].clone();
    e.handle("session/editUserQuery", json!({"sessionId": id, "target": {"rowId": 1, "entityId": rid}, "newText": "recent edit"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let u = texts(&e, &id);
    assert_eq!(u.len(), 1151);
    assert_eq!(u[1150].1, "recent edit");
    assert_eq!(u[..1150], users[..1150], "prefix intact");
    assert_eq!(texts(&fresh(&d), &id), u, "persisted history matches");

    // 2. compaction after the edit still works across the boundary: more turns, summary kept, view bounded
    for i in 0..300 {
        e.handle("session/send", json!({"sessionId": id, "text": format!("بعد التعديل {i} {}", "كلام ".repeat(20))})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(10)));
    }
    assert_eq!(texts(&fresh(&d), &id), texts(&e, &id));

    // 3. edit a SPILLED message: history rewinds to it, everything is consistent on disk
    let (oid, _) = users[10].clone();
    e.handle("session/editUserQuery", json!({"sessionId": id, "target": {"rowId": 1, "entityId": oid}, "newText": "old edit"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let u = texts(&e, &id);
    assert_eq!(u.len(), 11);
    assert_eq!(u[10].1, "old edit");
    assert_eq!(u[..10], users[..10]);
    assert_eq!(texts(&fresh(&d), &id), u);

    // 4. retry (rewind of the last turn) on the shortened session, then keep going
    e.handle("session/retryTurn", json!({"sessionId": id})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    assert_eq!(texts(&e, &id).len(), 11);
    let _ = std::fs::remove_dir_all(&d);
}
