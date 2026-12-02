use reev_agent_core::filechanges::*;

#[test]
fn merges_first_before_last_after_per_turn() {
    let mut t = FileChangeTracker::new();
    t.record("a", None, "1");
    t.record("a", Some("1"), "2");
    let c = t.changes_for_turn(0);
    assert_eq!(c.len(), 1);
    assert_eq!((c[0].before_content.clone(), c[0].after_content.as_str(), c[0].write_count), (None, "2", 2));
    assert_eq!(t.new_turn(), 1);
}

fn three_turns() -> FileChangeTracker {
    let mut t = FileChangeTracker::new();
    t.new_turn();
    t.record("a", Some("a0"), "a1");
    t.new_turn();
    t.record("a", Some("a1"), "a2");
    t.record("b", None, "b1");
    t.new_turn();
    t.record("b", Some("b1"), "b2");
    t
}

#[test]
fn rewind_uses_earliest_before_or_earlier_turn_after() {
    let t = three_turns();
    let ops = t.rewind_operations(0);
    // newest-first walk: b (turn2), then a/b (turn1)
    assert_eq!(ops, vec![("b".to_string(), None), ("a".to_string(), Some("a1".to_string()))]);
    let all = t.rewind_operations(-1);
    assert!(all.contains(&("a".to_string(), Some("a0".to_string()))));
    assert!(t.rewind_operations(2).is_empty());
}

#[test]
fn all_changed_files_and_after_turn() {
    let t = three_turns();
    let f = t.all_changed_files();
    assert_eq!((f[0].path.as_str(), f[0].original.as_deref(), f[0].finalc.as_str()), ("a", Some("a0"), "a2"));
    assert_eq!((f[1].original.clone(), f[1].finalc.as_str()), (None, "b2"));
    assert_eq!(t.changes_after_turn(0).len(), 3);
}

#[test]
fn file_state_serialize_truncate_restore_cursor() {
    let mut t = three_turns();
    assert_eq!(t.file_state_for_turn(9), FileState::Applied);
    t.set_file_state_for_turn(1, FileState::Reverted);
    let j = t.to_json();
    assert_eq!(j[1]["fileState"], "reverted");
    assert_eq!(j[0]["snapshots"][0]["beforeContent"], "a0");
    let mut r = FileChangeTracker::from_json(&j);
    assert_eq!(r.current_turn_index(), 2);
    assert_eq!(r.file_state_for_turn(1), FileState::Reverted);
    r.truncate_after_turn(0);
    assert_eq!((r.turn_count(), r.current_turn_index()), (1, 0));
    r.truncate_after_turn(-1);
    assert_eq!(r.current_turn_index(), -1);
    let mut e = FileChangeTracker::new();
    e.restore_current_turn_index(4);
    e.restore_current_turn_index(2);
    assert_eq!(e.new_turn(), 5, "imported history continues numbering");
    // fileState missing in old data defaults to applied
    let old = serde_json::json!([{"turnIndex": 0, "snapshots": []}]);
    assert_eq!(FileChangeTracker::from_json(&old).file_state_for_turn(0), FileState::Applied);
}

#[test]
fn line_stat_matches_original_rules() {
    assert_eq!(line_change_stat(None, "a\nb\n"), (2, 0));
    assert_eq!(line_change_stat(Some("a\nb\n"), ""), (0, 2));
    assert_eq!(line_change_stat(Some("a\nb\nc\n"), "a\nx\nc\n"), (1, 1));
    assert_eq!(line_change_stat(Some("a\nb\nc"), "a\nb\nc\n"), (0, 0), "trailing newline is not a change");
    assert_eq!(line_change_stat(Some("م\nب\n"), "م\nت\nب\n"), (1, 0));
    let big_a: String = (0..700).map(|i| format!("x{i}\n")).collect();
    let big_b: String = (0..700).map(|i| format!("y{i}\n")).collect();
    assert_eq!(line_change_stat(Some(&big_a), &big_b), (700, 700), "over 400k cells: conservative");
}

#[test]
fn task_summary_aggregates_across_turns_sorted() {
    let t = three_turns();
    let s = build_task_change_summary(&t.serialize()).unwrap();
    assert_eq!(s.file_count, 2);
    assert_eq!(s.files[0].path, "a");
    assert_eq!((s.files[0].write_count, s.files[0].last_turn_index), (2, 1));
    assert_eq!((s.files[1].added, s.files[1].removed), (1, 0), "b: new file, final b2 is one line");
    assert_eq!(s.added, 2);
    assert!(build_task_change_summary(&[]).is_none());
    assert!(build_task_change_summary(&FileChangeTracker::new().serialize()).is_none());
}

#[test]
fn relative_paths_and_labels() {
    assert_eq!(to_workspace_relative_path("C:\\w\\p\\", "C:\\w\\p\\src\\a.rs"), "src/a.rs");
    assert_eq!(to_workspace_relative_path("/w/p", "/W/P/x.rs"), "x.rs");
    assert_eq!(to_workspace_relative_path("/w/p", "/other/x.rs"), "/other/x.rs");
    assert_eq!(to_workspace_relative_path("/w/p", "/w/p"), "p");
    let f = ChangedFileSummary { path: "/w/p/مشروع/a.rs".into(), added: 3, removed: 0, write_count: 1, last_turn_index: 0 };
    assert_eq!(changed_file_label("/w/p", &f), "مشروع/a.rs +3");
}
