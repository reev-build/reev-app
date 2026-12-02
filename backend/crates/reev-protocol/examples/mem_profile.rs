//! Memory + size profile of a long session through the rows bridge (delta M, PERF_BUDGET.md).
//!
//! Builds a 10,000-row conversation through the real ConversationPublisher ingest path,
//! then measures what the bridge holds and ships: resident rows, full snapshot bytes,
//! tail-window snapshot bytes, and a rows_range page. RSS is read from /proc/self/status
//! (Linux; on Android the same file exists). Numbers are host x86_64 measurements, an
//! honest proxy for on-device ordering, not on-device data.
//!
//! Run: cargo run --release -p reev-protocol --example mem_profile
use reev_protocol::frame::{Delta, Row, RowKind};
use reev_protocol::publisher::{ConversationPublisher, PublisherOptions, SessionSeed};
use serde_json::{json, Map};
use std::time::Instant;

fn rss_kb() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    s.lines()
        .find(|l| l.starts_with("VmRSS:"))
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

fn row(id: u64, i: u64) -> Row {
    let mut rest = Map::new();
    if i.is_multiple_of(3) {
        // tool call row: name + input + a 2 KB output (typical file read)
        rest.insert("toolName".into(), json!("Read"));
        rest.insert("input".into(), json!({"file_path": format!("crates/reev-protocol/src/f{}.rs", i % 97)}));
        rest.insert("output".into(), json!("x".repeat(2048)));
        rest.insert("status".into(), json!("completed"));
        Row { row_id: id, entity_id: Some(format!("e{i}")), kind: RowKind::ToolCall, rest }
    } else {
        // assistant text row: ~500 chars
        rest.insert("text".into(), json!("y".repeat(500)));
        Row { row_id: id, entity_id: Some(format!("e{i}")), kind: RowKind::AssistantText, rest }
    }
}

fn main() {
    let n: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(10_000);
    let rss0 = rss_kb();
    let t0 = Instant::now();
    let mut pub_ = ConversationPublisher::new(SessionSeed::empty("memprof"), "e1".into(), PublisherOptions::default());
    let t1 = Instant::now();
    let mut id = 1u64;
    for i in 0..n {
        let d = Delta::RowAppended { row: row(id, i) };
        pub_.ingest(vec![d], false, Instant::now()).unwrap();
        id += 1;
    }
    let t2 = Instant::now();
    let rss1 = rss_kb();
    let rows_json = serde_json::to_string(pub_.rows()).unwrap();
    let snap_json = serde_json::to_string(pub_.snapshot()).unwrap();
    let t3 = Instant::now();
    let rss2 = rss_kb();
    let tail = pub_.rows_range(None, 200);
    let tail_json = serde_json::to_string(&tail).unwrap();
    let page = pub_.rows_range(Some(id - 500), 200);
    let page_json = serde_json::to_string(&page).unwrap();
    let t4 = Instant::now();

    println!("rows ingested:            {n}");
    println!("ingest wall time:         {:?} ({:.1} us/row)", t2 - t1, (t2 - t1).as_micros() as f64 / n as f64);
    println!("RSS at start:             {rss0} kB");
    println!("RSS after ingest:         {rss1} kB  (+{} kB, {:.1} bytes/row)", rss1.saturating_sub(rss0), (rss1.saturating_sub(rss0) * 1024) as f64 / n as f64);
    println!("resident rows:            {}", pub_.rows().len());
    println!("rows JSON bytes:          {} ({:.0} bytes/row)", rows_json.len(), rows_json.len() as f64 / n as f64);
    println!("full snapshot JSON bytes: {}", snap_json.len());
    println!("serialize rows+snap:      {:?}", t3 - t2);
    println!("RSS after serialize:      {rss2} kB  (+{} kB vs after ingest)", rss2.saturating_sub(rss1));
    println!("tail window (200) bytes:  {}", tail_json.len());
    println!("mid-session page bytes:   {}", page_json.len());
    println!("rows_range x2 time:       {:?}", t4 - t3);
    // seed build time is reported for the cold-start budget
    println!("publisher new:            {:?}", t1 - t0);
}
