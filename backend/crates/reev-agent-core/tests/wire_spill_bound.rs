//! The wire spill is bounded where it is written, not only where it is swept.
//!
//! Before this, `wire-spill.jsonl` was capped only by the compaction-time roll, so a session that never compacted
//! grew it without limit: it is appended to whenever no client is listening, which is exactly the background case.
//! The cap now fires in `append_wire`, and this test never calls the compaction path, so it can only pass if the
//! write path enforces the bound itself.
use reev_agent_core::store::{FileStore, SessionStore, WIRE_SPILL_MAX_BYTES};
use serde_json::json;

fn store() -> (tempfile::TempDir, FileStore) {
    let d = tempfile::tempdir().unwrap();
    let s = FileStore::new(d.path()).unwrap();
    (d, s)
}

#[test]
fn the_spill_stays_under_its_cap_without_any_compaction() {
    let (d, s) = store();
    let frame = json!({"seq": 0, "payload": "x".repeat(64 * 1024)});
    let mut last_seq = 0u64;
    for i in 0..220u64 {
        let mut f = frame.clone();
        f["seq"] = json!(i);
        last_seq = i;
        s.append_wire("s1", &[f]).unwrap();
    }
    let path = d.path().join("s1").join("wire-spill.jsonl");
    let size = std::fs::metadata(&path).unwrap().len();
    assert!(size <= WIRE_SPILL_MAX_BYTES, "wire spill must stay bounded: {size} > {WIRE_SPILL_MAX_BYTES}");

    // The tail survives the roll: the newest frame is still readable, which is what makes the bound a rotation
    // rather than a truncation.
    let tail = s.read_wire("s1", last_seq - 1, 10).expect("spill readable");
    assert!(tail.iter().any(|v| v["seq"] == json!(last_seq)), "the newest frame must survive the roll");
}

#[test]
fn the_bound_is_per_session() {
    let (d, s) = store();
    let frame = |seq: u64| json!({"seq": seq, "payload": "y".repeat(64 * 1024)});
    for i in 0..80u64 {
        s.append_wire("a", &[frame(i)]).unwrap();
        s.append_wire("b", &[frame(i)]).unwrap();
    }
    let a = std::fs::metadata(d.path().join("a").join("wire-spill.jsonl")).unwrap().len();
    let b = std::fs::metadata(d.path().join("b").join("wire-spill.jsonl")).unwrap().len();
    assert!(a > 0 && b > 0);
    assert_eq!(a, b, "one session's spill must not roll because of the other's traffic");
}
