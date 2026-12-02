//! Reference pattern for tools/engine: one agent turn that edits a file twice, creates a new file, then the user
//! rewinds, including the conflict case. Run: cargo run -p reev-snapshots --example rewind_flow
use reev_snapshots::*;
use std::fs;
use std::path::PathBuf;

pub fn main() {
    let dir = std::env::temp_dir().join(format!("rewind-flow-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let root = dir.join("workspace");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("lib.rs"), "fn a() {}\n").unwrap();

    // One store per app; the engine owns it. Defaults: 30 days, 512 MB, 8 MB per file.
    let mut store = SnapshotStore::open(&dir.join("snapshots"), Config::default()).unwrap();
    let (session, turn) = ("sess-1", "turn-7");

    // --- tool "edit_file" #1: snapshot BEFORE writing, then write, then record AFTER.
    let lib = [PathBuf::from("lib.rs")];
    store.snapshot_before_edit(&SnapshotRequest { session_id: session, turn_id: turn, workspace_root: &root, paths: &lib, label: Some("add b()") }).unwrap();
    fs::write(root.join("lib.rs"), "fn a() {}\nfn b() {}\n").unwrap();
    store.record_after_edit(session, turn, &root, &lib).unwrap();

    // --- tool "edit_file" #2 in the same turn: same turn_id merges, first bytes win (the original stays in the snapshot).
    store.snapshot_before_edit(&SnapshotRequest { session_id: session, turn_id: turn, workspace_root: &root, paths: &lib, label: None }).unwrap();
    fs::write(root.join("lib.rs"), "fn a() {}\nfn b() {}\nfn c() {}\n").unwrap();
    store.record_after_edit(session, turn, &root, &lib).unwrap(); // last call wins: the dirty check sees edit #2's bytes

    // --- tool "write_file" creating a new file: snapshot first (tombstone = absent before), then create.
    let new = [PathBuf::from("src/new.rs")];
    store.snapshot_before_edit(&SnapshotRequest { session_id: session, turn_id: turn, workspace_root: &root, paths: &new, label: None }).unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/new.rs"), "// new\n").unwrap();

    store.record_after_edit(session, turn, &root, &new).unwrap();

    // --- end of turn: review summary from the snapshot.
    let id = store.find(session, turn).unwrap().unwrap();
    let summary = store.snapshot_summary(id).unwrap();
    assert_eq!(summary.changed_files, 2);
    assert_eq!((summary.added, summary.removed), (3, 0)); // +2 lib.rs, +1 new.rs

    // Secret scan of the turn's diff before any commit/push.
    let (diff, _) = store.turn_diff(id, 1 << 20).unwrap();
    assert!(scan_diff(&diff).is_empty());

    // --- rewind, case 1: user did not touch anything after the agent: dry run, then apply. 
    let (turn2, f2) = ("turn-8", [PathBuf::from("notes.txt"), PathBuf::from("made.txt")]);
    fs::write(root.join("notes.txt"), "orig\n").unwrap();
    let id2 = store.snapshot_before_edit(&SnapshotRequest { session_id: session, turn_id: turn2, workspace_root: &root, paths: &f2, label: None }).unwrap().id;
    fs::write(root.join("notes.txt"), "agent\n").unwrap();
    fs::write(root.join("made.txt"), "agent made\n").unwrap();
    store.record_after_edit(session, turn2, &root, &f2).unwrap(); // after every edit; last call wins
    let dry = store.restore(id2, &RestoreOpts { dry_run: true, ..Default::default() }).unwrap();
    assert_eq!((dry.would_restore.len(), dry.would_delete.len(), dry.conflicts.len()), (1, 1, 0));
    let done = store.restore(id2, &RestoreOpts::default()).unwrap();
    assert!(done.complete());
    assert_eq!(fs::read_to_string(root.join("notes.txt")).unwrap(), "orig\n");
    assert!(!root.join("made.txt").exists());

    // --- rewind, case 2: the user edited a file after the agent: conflict listed, nothing overwritten until force.
    let (turn3, f3) = ("turn-9", [PathBuf::from("notes.txt")]);
    let id3 = store.snapshot_before_edit(&SnapshotRequest { session_id: session, turn_id: turn3, workspace_root: &root, paths: &f3, label: None }).unwrap().id;
    fs::write(root.join("notes.txt"), "agent again\n").unwrap();
    store.record_after_edit(session, turn3, &root, &f3).unwrap();
    fs::write(root.join("notes.txt"), "agent again + my own typing\n").unwrap(); // user edit
    let rep = store.restore(id3, &RestoreOpts::default()).unwrap();
    assert!(!rep.complete());
    assert_eq!(rep.conflicts[0].path, "notes.txt");
    assert_eq!(fs::read_to_string(root.join("notes.txt")).unwrap(), "agent again + my own typing\n"); // untouched
    // UI asks the user; on "overwrite anyway":
    let forced = store.restore(id3, &RestoreOpts { force: true, ..Default::default() }).unwrap();
    assert!(forced.complete());
    assert_eq!(fs::read_to_string(root.join("notes.txt")).unwrap(), "orig\n");

    // --- housekeeping: call on app start and daily.
    let pruned = store.prune().unwrap();
    println!("rewind flow OK; prune freed {} bytes", pruned.bytes_freed);
    let _ = fs::remove_dir_all(&dir);
}
