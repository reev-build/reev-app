//! Resident-row cap + disk spill in ConversationPublisher.
//!
//! Covers: cap enforcement trims resident rows into a JSONL spill, total_count /
//! first_row_id still describe the whole conversation, rows_range pages across the
//! resident/spill boundary both ways, the spill survives a publisher rebuild (reload
//! from disk), rehydrate resets the spill on epoch change, and the cap stays inert
//! without a spill_dir (no silent history loss).

use reev_protocol::frame::{Delta, Row};
use reev_protocol::publisher::{
    ConversationPublisher, PublisherOptions, SessionSeed, RESIDENT_ROW_CAP,
};
use serde_json::json;
use std::time::Instant;

fn row(id: u64) -> Row {
    serde_json::from_value(json!({
        "rowId": id,
        "entityId": format!("e{id}"),
        "kind": "assistantText",
        "text": format!("row {id}"),
    }))
    .unwrap()
}

fn opts(dir: &std::path::Path, cap: usize) -> PublisherOptions {
    PublisherOptions {
        resident_row_cap: cap,
        spill_dir: Some(dir.to_path_buf()),
        ..Default::default()
    }
}

fn ingest_rows(p: &mut ConversationPublisher, from: u64, to: u64) {
    for id in from..=to {
        p.ingest(vec![Delta::RowAppended { row: row(id) }], false, Instant::now())
            .unwrap();
    }
}

fn range_ids(v: &serde_json::Value) -> Vec<u64> {
    v["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["rowId"].as_u64().unwrap())
        .collect()
}

#[test]
fn cap_spills_oldest_rows_and_keeps_totals() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = ConversationPublisher::new(
        SessionSeed::empty("s-cap"),
        "ep1".into(),
        opts(dir.path(), 10),
    );
    ingest_rows(&mut p, 1, 25);
    let snap = p.wire_snapshot(None);
    assert_eq!(snap.rows.window.len(), 10, "resident window capped");
    assert_eq!(snap.rows.window[0].row_id, 16, "oldest resident row");
    assert_eq!(snap.rows.total_count, 25, "total_count includes spilled rows");
    assert_eq!(snap.rows.first_row_id, Some(1));
    assert_eq!(p.spilled_rows(), 15);
    assert!(!p.spill_broken());
}

#[test]
fn rows_range_pages_across_spill_boundary() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = ConversationPublisher::new(
        SessionSeed::empty("s-page"),
        "ep1".into(),
        opts(dir.path(), 10),
    );
    ingest_rows(&mut p, 1, 25); // resident 16..=25, spilled 1..=15

    // Page fully inside the resident window: hasMore must notice the spill below.
    let v = p.rows_range(None, 5);
    assert_eq!(range_ids(&v), vec![21, 22, 23, 24, 25]);
    assert_eq!(v["hasMore"], true);

    // Page straddling the boundary: 2 resident + 3 spilled.
    let v = p.rows_range(Some(18), 5);
    assert_eq!(range_ids(&v), vec![13, 14, 15, 16, 17]);
    assert_eq!(v["hasMore"], true);

    // Page fully inside the spill.
    let v = p.rows_range(Some(14), 4);
    assert_eq!(range_ids(&v), vec![10, 11, 12, 13]);
    assert_eq!(v["hasMore"], true);

    // Bottom of history: fewer rows than requested, hasMore false.
    let v = p.rows_range(Some(4), 10);
    assert_eq!(range_ids(&v), vec![1, 2, 3]);
    assert_eq!(v["hasMore"], false);
}

#[test]
fn spill_survives_publisher_rebuild() {
    let dir = tempfile::tempdir().unwrap();
    {
        let mut p = ConversationPublisher::new(
            SessionSeed::empty("s-reload"),
            "ep1".into(),
            opts(dir.path(), 5),
        );
        ingest_rows(&mut p, 1, 12);
        assert_eq!(p.spilled_rows(), 7);
    }
    // A fresh publisher over the same directory reattaches the spill before any trim.
    let mut p = ConversationPublisher::new(
        SessionSeed::empty("s-reload"),
        "ep2".into(),
        opts(dir.path(), 5),
    );
    assert_eq!(p.spilled_rows(), 7, "spill reloaded from disk");
    let v = p.rows_range(Some(6), 10);
    assert_eq!(range_ids(&v), vec![1, 2, 3, 4, 5]);
    assert_eq!(v["hasMore"], false);
    // New rows continue the file.
    ingest_rows(&mut p, 13, 20);
    assert_eq!(p.spilled_rows(), 7 + 3, "8 fresh rows over cap 5 trim 3 more");
    let v = p.rows_range(Some(3), 2);
    assert_eq!(range_ids(&v), vec![1, 2]);
}

#[test]
fn rehydrate_resets_spill_on_epoch_change() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = ConversationPublisher::new(
        SessionSeed::empty("s-rehydrate"),
        "ep1".into(),
        opts(dir.path(), 5),
    );
    ingest_rows(&mut p, 1, 12);
    assert_eq!(p.spilled_rows(), 7);
    let mut seed = SessionSeed::empty("s-rehydrate");
    seed.rows = (100..=103).map(row).collect();
    p.rehydrate(seed, "ep2".into(), Instant::now());
    assert_eq!(p.spilled_rows(), 0, "old-epoch spill discarded");
    let v = p.rows_range(None, 50);
    assert_eq!(range_ids(&v), vec![100, 101, 102, 103]);
    assert_eq!(v["hasMore"], false);
}

#[test]
fn cap_inert_without_spill_dir() {
    let mut p = ConversationPublisher::new(
        SessionSeed::empty("s-nospill"),
        "ep1".into(),
        PublisherOptions {
            resident_row_cap: 5,
            spill_dir: None,
            ..Default::default()
        },
    );
    ingest_rows(&mut p, 1, 12);
    let snap = p.wire_snapshot(Some(500));
    assert_eq!(snap.rows.window.len(), 12, "no cap without a spill target");
    assert!(!p.spill_broken());
}

#[test]
fn default_cap_is_2000_and_unlimited_when_zero() {
    assert_eq!(RESIDENT_ROW_CAP, 2000);
    let dir = tempfile::tempdir().unwrap();
    let mut p = ConversationPublisher::new(
        SessionSeed::empty("s-unlimited"),
        "ep1".into(),
        opts(dir.path(), 0),
    );
    ingest_rows(&mut p, 1, 50);
    assert_eq!(p.wire_snapshot(Some(500)).rows.window.len(), 50);
    assert_eq!(p.spilled_rows(), 0);
}

/// The question the bound answers: can a session that still exists ever release its rows? It could not - the
/// spill was pruned only when the session was gone, so a live session kept every row it had ever evicted. Now
/// the spill rolls at its bound and the floor moves with it, so paging stops at the new floor instead of paging
/// into rows the file no longer holds.
#[test]
fn a_live_session_releases_its_oldest_rows_when_the_spill_passes_its_bound() {
    let dir = tempfile::tempdir().unwrap();
    let mut o = opts(dir.path(), 4);
    o.spill_max_bytes = 8 * 1024; // small enough to roll inside the test
    let mut p = ConversationPublisher::new(SessionSeed::empty("s-roll"), "ep1".into(), o);
    ingest_rows(&mut p, 1, 400);
    assert!(p.spilled_rows() > 0, "rows past the resident cap must be on disk");
    let spill = dir.path().join(reev_protocol::publisher::spill_dir_name("s-roll")).join("rows-spill.jsonl");
    let size = std::fs::metadata(&spill).unwrap().len();
    assert!(size <= 8 * 1024, "the spill must stay under its bound, got {size} bytes");
    // The oldest rows are gone from the file, and the publisher says so: paging walks down and stops at the
    // new floor instead of paging into rows the file no longer holds.
    let mut before: Option<u64> = None;
    let mut floor = vec![];
    for _ in 0..200 {
        let page = p.rows_range(before, 10);
        let ids = range_ids(&page);
        if ids.is_empty() {
            break;
        }
        floor = ids.clone();
        if page["hasMore"] == serde_json::json!(false) {
            break;
        }
        before = Some(ids[0]);
    }
    assert!(!floor.is_empty());
    assert!(floor[0] > 1, "rows 1.. were released by a live session; paging stopped at {}", floor[0]);
}
