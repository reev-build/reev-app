//! Snapshot restore and cold-open measurements for the paper (host-only).
//! Ignored by default:
//!   cargo test -p reev-snapshots --release --test restore_bench -- --ignored --nocapture
//! Knobs: REEV_COLD_DIR (durable dir; build once), REEV_SNAP_FILES (default 2000),
//! REEV_SNAP_TURNS (default 300).
use reev_snapshots::{Config, Filter, RestoreOpts, SnapshotRequest, SnapshotStore};
use std::path::PathBuf;
use std::time::Instant;

fn peak_rss() -> u64 {
    let Ok(s) = std::fs::read_to_string("/proc/self/status") else { return 0 };
    s.lines().find(|l| l.starts_with("VmHWM")).and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0) * 1024
}
fn mb(b: u64) -> String {
    format!("{:.1}", b as f64 / 1048576.0)
}
fn files() -> usize {
    std::env::var("REEV_SNAP_FILES").ok().and_then(|v| v.parse().ok()).unwrap_or(2000)
}
fn turns() -> usize {
    std::env::var("REEV_SNAP_TURNS").ok().and_then(|v| v.parse().ok()).unwrap_or(300)
}

struct Built {
    dir: PathBuf,      // store dir
    ws: PathBuf,       // workspace
    first_id: i64,     // first turn snapshot
    full_id: i64,      // full-workspace snapshot (restore target)
    file_bytes: u64,
}

/// Build (once): a workspace of N small files and T turn snapshots over it.
fn build() -> Built {
    let root = std::env::var("REEV_COLD_DIR").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir().join("reev-cold-bench"));
    let base = root.join(format!("snap2-{}-{}", files(), turns()));
    let store_dir = base.join("store");
    let ws = base.join("ws");
    let marker = base.join("built");
    let mut first_id = 0;
    let mut file_bytes = 0u64;
    if !marker.exists() {
        std::fs::create_dir_all(&ws).unwrap();
        for i in 0..files() {
            let p = ws.join(format!("dir{:03}/f{:04}.txt", i % 40, i));
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            let body = format!("// file {i}\nfn f{i}() {{ /* {} */ }}\n", "x".repeat(200));
            file_bytes += body.len() as u64;
            std::fs::write(p, body).unwrap();
        }
        let mut st = SnapshotStore::open(&store_dir, Config::default()).unwrap();
        for t in 0..turns() {
            let touched = [PathBuf::from(format!("dir{:03}/f{:04}.txt", t % 40, t))];
            let out = st
                .snapshot_before_edit(&SnapshotRequest { session_id: "s1", turn_id: &format!("t{t}"), workspace_root: &ws, paths: &touched, label: None })
                .unwrap();
            if t == 0 {
                first_id = out.id.0;
            }
            st.record_after_edit("s1", &format!("t{t}"), &ws, &touched).unwrap();
        }
        // one full-workspace snapshot: the restore-time measurement target
        let all: Vec<PathBuf> = (0..files()).map(|i| PathBuf::from(format!("dir{:03}/f{:04}.txt", i % 40, i))).collect();
        let full = st
            .snapshot_before_edit(&SnapshotRequest { session_id: "s1", turn_id: "full", workspace_root: &ws, paths: &all, label: None })
            .unwrap();
        st.record_after_edit("s1", "full", &ws, &all).unwrap();
        drop(st);
        std::fs::write(&marker, format!("{first_id} {}", full.id.0)).unwrap();
    }
    let ids: Vec<i64> = std::fs::read_to_string(marker).unwrap().split_whitespace().map(|x| x.parse().unwrap()).collect();
    let (first_id, full_id) = (ids[0], ids[1]);
    if file_bytes == 0 {
        file_bytes = (files() * 240) as u64; // close enough for the report line
    }
    Built { dir: store_dir, ws, first_id, full_id, file_bytes }
}

#[test]
#[ignore]
fn snapshot_restore_and_cold_open() {
    let b = build();
    let n_snaps = turns();

    // cold open (clean close, WAL checkpointed)
    let t = Instant::now();
    let st = SnapshotStore::open(&b.dir, Config::default()).unwrap();
    let open_t = t.elapsed();
    let t = Instant::now();
    let listed = st.list(&Filter::default()).unwrap().len();
    let list_t = t.elapsed();
    assert_eq!(listed, n_snaps + 1);
    drop(st);

    // realistic start path
    let t = Instant::now();
    let (st, rec) = SnapshotStore::open_recovering(&b.dir, Config::default()).unwrap();
    let open_rec_t = t.elapsed();
    assert!(matches!(rec.action, reev_snapshots::durability::StoreRecoveryAction::None));

    // restore the FULL-workspace snapshot over a modified workspace
    for i in 0..files() {
        std::fs::write(b.ws.join(format!("dir{:03}/f{:04}.txt", i % 40, i)), "// clobbered\n").unwrap();
    }
    let t = Instant::now();
    let rep = st.restore(reev_snapshots::SnapshotId(b.full_id), &RestoreOpts { force: true, ..Default::default() }).unwrap();
    let restore_t = t.elapsed();
    assert_eq!(rep.restored.len(), files());
    let _ = b.first_id;

    // maintenance (prune + reconcile + truncate + backup): time and peak RSS
    let rss_before = peak_rss();
    let t = Instant::now();
    let mut st2 = st;
    let m = st2.maintenance(true).unwrap();
    let maint_t = t.elapsed();
    let rss_after = peak_rss();

    eprintln!(
        "SNAPS turns={n_snaps} files={} payload={}MiB open={:.0}ms open_recovering={:.0}ms list={:.1}ms restore_full={:.0}ms ({} files) maintenance(backup=true)={:.0}ms peak-rss {}MiB->{}MiB pruned={}",
        files(), b.file_bytes / 1048576,
        open_t.as_secs_f64() * 1e3, open_rec_t.as_secs_f64() * 1e3, list_t.as_secs_f64() * 1e3,
        restore_t.as_secs_f64() * 1e3, rep.restored.len(),
        maint_t.as_secs_f64() * 1e3, mb(rss_before), mb(rss_after), m.prune.objects_removed
    );
}
