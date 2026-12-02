//! Snapshot dedupe ratio on a realistic edit trace (host-only).
//! Ignored by default:
//!   cargo test -p reev-snapshots --release --test dedupe_bench -- --ignored --nocapture
use reev_snapshots::{Config, SnapshotRequest, SnapshotStore};
use std::path::PathBuf;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

const FILES: usize = 200;
const TURNS: usize = 500;

fn dir_bytes(p: &std::path::Path) -> u64 {
    std::fs::read_dir(p).map(|rd| rd.flatten().map(|e| if e.file_type().map(|t| t.is_dir()).unwrap_or(false) { dir_bytes(&e.path()) } else { e.metadata().map(|m| m.len()).unwrap_or(0) }).sum()).unwrap_or(0)
}

#[test]
#[ignore]
fn dedupe_on_edit_trace() {
    let d = tempfile::tempdir().unwrap();
    let ws = d.path().join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    let mut rng = Rng(42);
    // 200 source files of ~2 KiB
    for i in 0..FILES {
        let body = format!("// file {i}\n{}", "x".repeat(2000));
        std::fs::write(ws.join(format!("f{i:03}.rs")), body).unwrap();
    }
    let store_dir = d.path().join("store");
    let mut st = SnapshotStore::open(&store_dir, Config::default()).unwrap();

    let mut logical_capture_bytes = 0u64; // bytes of every before-capture, as stored without dedupe
    for t in 0..TURNS {
        let n_touched = 1 + (rng.next() as usize) % 5;
        let mut touched = vec![];
        for _ in 0..n_touched {
            let i = (rng.next() as usize) % FILES;
            touched.push(PathBuf::from(format!("f{i:03}.rs")));
        }
        touched.sort();
        touched.dedup();
        for p in &touched {
            logical_capture_bytes += std::fs::metadata(ws.join(p)).unwrap().len();
        }
        let out = st
            .snapshot_before_edit(&SnapshotRequest { session_id: "s1", turn_id: &format!("t{t}"), workspace_root: &ws, paths: &touched, label: None })
            .unwrap();
        assert!(!out.recorded.is_empty());
        // the edit: append a line (90%) or rewrite the file (10%)
        for p in &touched {
            let f = ws.join(p);
            if rng.next().is_multiple_of(10) {
                std::fs::write(&f, format!("// rewritten at turn {t}\n{}", "y".repeat(2000))).unwrap();
            } else {
                let mut b = std::fs::read(&f).unwrap();
                b.extend_from_slice(format!("\n// turn {t}").as_bytes());
                std::fs::write(&f, b).unwrap();
            }
        }
        st.record_after_edit("s1", &format!("t{t}"), &ws, &touched).unwrap();
    }
    drop(st);

    let objects = dir_bytes(&store_dir.join("objects"));
    let index = std::fs::metadata(store_dir.join("index.sqlite")).unwrap().len();
    let physical = objects + index;
    let ws_bytes = dir_bytes(&ws);
    let naive_full = TURNS as u64 * ws_bytes; // every snapshot keeps a full workspace copy

    eprintln!("turns={TURNS} files={FILES} ws_final={} KiB", ws_bytes / 1024);
    eprintln!("physical store: objects={} KiB index={} KiB total={} KiB", objects / 1024, index / 1024, physical / 1024);
    eprintln!(
        "logical captured: {} KiB -> dedupe ratio {:.1}x ; naive full-copy baseline {} MiB -> {:.0}x",
        logical_capture_bytes / 1024,
        logical_capture_bytes as f64 / physical as f64,
        naive_full / 1048576,
        naive_full as f64 / physical as f64
    );
}
