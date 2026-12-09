//! Per-session change recorder: the production listener for [`FileHistoryPort`].
//!
//! Every Write/Edit/MultiEdit/ApplyPatch calls `history_before`/`history_after` (`fs_tools.rs:670`/`:672`,
//! `patch.rs:244`/`:292`/`:298`). Until this module nothing installed a port - `AgentTools::with_file_history`
//! had no caller - so both hooks were no-ops and no session carried a change summary. The recorder reads each
//! path at both ends, feeds [`FileChangeTracker`], and rewrites `<sessions_root>/<session_id>/changes.json`
//! after every edit.
//!
//! Persist per edit rather than at a turn boundary: a turn can be cancelled at any moment, and a boundary flush
//! turns every cancellation into a missing diff.
//!
//! Bounds: a file larger than [`EDIT_MAX_FILE_SIZE_BYTES`] is never read. It is counted and named in the
//! summary's `overCap` list, so a surface can say why a file has no diff instead of drawing an empty one.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use reev_agent_core::filechanges::{line_change_stat, FileChangeTracker, FileState, OverCapFile, SessionChanges};

use crate::fs_tools::EDIT_MAX_FILE_SIZE_BYTES;
use crate::ports::FileHistoryPort;

/// What the recorder knows about one session.
struct Session {
    tracker: FileChangeTracker,
    /// Port turn id -> tracker turn index. A turn id seen for the first time opens a tracker turn; an absent turn
    /// id reuses the turn already open (and opens one only when none is), so an edit without an id neither opens a
    /// phantom turn per call nor drops the record.
    turns: HashMap<String, i64>,
    /// Path -> content before the edit. `None` = the file did not exist, so the edit created it.
    before: HashMap<String, Option<String>>,
    /// Path -> size, for files too large to diff: counted, never read.
    over: HashMap<String, u64>,
}

impl Session {
    fn new() -> Self {
        Self { tracker: FileChangeTracker::new(), turns: HashMap::new(), before: HashMap::new(), over: HashMap::new() }
    }

    /// The tracker turn this call belongs to.
    fn turn_for(&mut self, turn_id: &str) -> i64 {
        let id = turn_id.trim();
        if id.is_empty() {
            let open = self.tracker.current_turn_index();
            return if open < 0 { self.tracker.new_turn() } else { open };
        }
        if let Some(i) = self.turns.get(id) {
            return *i;
        }
        let i = self.tracker.new_turn();
        self.turns.insert(id.to_string(), i);
        i
    }
}

/// Records per-session file changes and persists the summary next to the session's transcript.
pub struct ChangeRecorder {
    root: PathBuf,
    sessions: Mutex<HashMap<String, Session>>,
}

impl ChangeRecorder {
    /// `root` is the sessions root (`files_dir/agent/sessions` on device), the same directory the `FileStore`
    /// writes `<session_id>/messages.jsonl` under. Nothing is ever written to the app's cache directory.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into(), sessions: Mutex::new(HashMap::new()) }
    }

    /// The session id becomes a path component, so it is validated the way `FileStore::safe_id` does: a summary
    /// must never be able to land outside the sessions root.
    fn session_dir(&self, session_id: &str) -> Result<PathBuf, String> {
        let ok = !session_id.is_empty()
            && session_id.len() < 128
            && session_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        if !ok {
            return Err(format!("change recorder: unusable session id {session_id:?}"));
        }
        Ok(self.root.join(session_id))
    }

    /// Path as the summary names it: relative to the workspace root when it is under it, absolute otherwise.
    fn key_of(workspace_root: &Path, path: &Path) -> String {
        match path.strip_prefix(workspace_root) {
            Ok(rel) => rel.to_string_lossy().into_owned(),
            Err(_) => path.to_string_lossy().into_owned(),
        }
    }

    fn persist(root: &Path, session_id: &str, s: &Session) -> Result<(), String> {
        let over: Vec<OverCapFile> =
            s.over.iter().map(|(p, sz)| OverCapFile { path: p.clone(), size: *sz }).collect();
        let Some(changes) = SessionChanges::from_turns(&s.tracker.serialize(), over) else {
            return Ok(());
        };
        changes.write(&root.join(session_id)).map_err(|e| format!("change recorder: {e}"))
    }

    /// Read the path for the diff, or note why it cannot be read. Returns `None` for a file that does not exist.
    fn read_side(path: &Path) -> Result<Option<String>, u64> {
        match std::fs::metadata(path) {
            Ok(m) if m.len() > EDIT_MAX_FILE_SIZE_BYTES => Err(m.len()),
            Ok(_) => match std::fs::read_to_string(path) {
                Ok(t) => Ok(Some(t)),
                // Not UTF-8 (or unreadable): no text diff is possible, but the file still changed.
                Err(_) => Err(std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)),
            },
            Err(_) => Ok(None),
        }
    }
}

/// One file's contribution to a turn.
#[derive(Debug, Clone, PartialEq)]
pub struct TurnFile {
    pub path: String,
    pub added: usize,
    pub removed: usize,
    pub write_count: u32,
}

/// What one turn changed, counted with the same line counter the session summary uses, so a turn's
/// numbers can never disagree with the session's numbers for the same file.
#[derive(Debug, Clone, PartialEq)]
pub struct TurnSummary {
    pub turn_id: String,
    pub files: Vec<TurnFile>,
    pub file_count: usize,
    pub added: usize,
    pub removed: usize,
    pub state: FileState,
}

/// The answer to "what did this turn change", as two facts that must not be merged.
#[derive(Debug, Clone, PartialEq)]
pub enum TurnLookup {
    /// The recorder observed this turn. An empty `files` here is a real answer: the turn ran and its
    /// snapshots are gone (a rewind drops them) or its edits produced no textual change.
    Known(TurnSummary),
    /// The recorder never observed this turn: a different process recorded it, or this process
    /// restarted since. Deliberately NOT an empty summary - "I did not observe it" and "it changed
    /// nothing" are different claims, and only one of them is true here.
    NotObserved,
}

impl ChangeRecorder {
    /// One turn's changes, read from the tracker that already holds them.
    ///
    /// A read rather than per-turn entries in `changes.json`: that file is rewritten on every edit by
    /// design (a cancelled turn must not lose its diff), so per-turn sections there would re-serialize
    /// every turn of the session on each edit - the hottest path in a session. The tracker keeps the
    /// per-turn snapshots already and `Session::turns` maps port turn ids to them, so this reads what
    /// exists instead of writing it twice. The cost, stated: per-turn data does not survive a process
    /// restart, which is exactly why [`TurnLookup::NotObserved`] exists.
    pub fn turn_summary(&self, session_id: &str, turn_id: &str) -> TurnLookup {
        let turn = turn_id.trim();
        let g = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        let Some(s) = g.get(session_id) else { return TurnLookup::NotObserved };
        let Some(&idx) = s.turns.get(turn) else { return TurnLookup::NotObserved };
        let mut files = Vec::new();
        let (mut added, mut removed) = (0usize, 0usize);
        for sn in s.tracker.changes_for_turn(idx) {
            let (a, r) = line_change_stat(sn.before_content.as_deref(), &sn.after_content);
            added += a;
            removed += r;
            files.push(TurnFile { path: sn.path.clone(), added: a, removed: r, write_count: sn.write_count });
        }
        files.sort_by(|x, y| x.path.cmp(&y.path));
        TurnLookup::Known(TurnSummary {
            turn_id: turn.to_string(),
            file_count: files.len(),
            added,
            removed,
            state: s.tracker.file_state_for_turn(idx),
            files,
        })
    }
}

impl FileHistoryPort for ChangeRecorder {
    fn before_edit(&self, session_id: &str, turn_id: &str, workspace_root: &Path, paths: &[PathBuf]) -> Result<(), String> {
        let dir = self.session_dir(session_id)?;
        let _ = dir;
        let mut g = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        let s = g.entry(session_id.to_string()).or_insert_with(Session::new);
        s.turn_for(turn_id);
        for p in paths {
            let key = Self::key_of(workspace_root, p);
            match Self::read_side(p) {
                Ok(before) => {
                    s.over.remove(&key);
                    s.before.insert(key, before);
                }
                Err(size) => {
                    s.before.remove(&key);
                    s.over.insert(key, size);
                }
            }
        }
        Ok(())
    }

    fn after_edit(&self, session_id: &str, turn_id: &str, workspace_root: &Path, paths: &[PathBuf]) -> Result<(), String> {
        let dir = self.session_dir(session_id)?;
        let _ = dir;
        let mut g = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        let s = g.entry(session_id.to_string()).or_insert_with(Session::new);
        s.turn_for(turn_id);
        for p in paths {
            let key = Self::key_of(workspace_root, p);
            match Self::read_side(p) {
                Ok(Some(after)) => {
                    let before = s.before.remove(&key).flatten();
                    s.over.remove(&key);
                    s.tracker.record(&key, before.as_deref(), &after);
                }
                // Gone after the edit: the write was undone. Nothing to diff; do not keep a stale over-cap entry.
                Ok(None) => {
                    s.before.remove(&key);
                    s.over.remove(&key);
                }
                Err(size) => {
                    s.before.remove(&key);
                    s.over.insert(key, size);
                }
            }
        }
        Self::persist(&self.root, session_id, s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let d = std::env::temp_dir().join(format!("chg-{tag}-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_turn_reports_its_own_changes_and_an_unseen_turn_is_not_an_empty_one() {
        // What this breaks to fail: merging the two answers. If a turn nobody recorded came back as an
        // empty summary, a surface would draw "this turn changed nothing" over a turn it never saw.
        let root = tmp("turnlookup");
        let ws = root.join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        let f = ws.join("a.txt");
        std::fs::write(&f, "one\ntwo\n").unwrap();
        let rec = ChangeRecorder::new(root.join("sessions"));

        rec.before_edit("s1", "t1", &ws, &[f.clone()]).unwrap();
        std::fs::write(&f, "one\ntwo\nthree\n").unwrap();
        rec.after_edit("s1", "t1", &ws, &[f.clone()]).unwrap();

        match rec.turn_summary("s1", "t1") {
            TurnLookup::Known(s) => {
                assert_eq!(s.turn_id, "t1");
                assert_eq!(s.file_count, 1, "{s:?}");
                assert_eq!(s.files[0].path, "a.txt");
                assert_eq!((s.files[0].added, s.files[0].removed), (1, 0), "{s:?}");
                assert_eq!(s.state, FileState::Applied);
            }
            other => panic!("t1 was recorded, so it is Known: {other:?}"),
        }

        assert_eq!(rec.turn_summary("s1", "t9"), TurnLookup::NotObserved, "a turn nobody recorded is not an empty one");
        assert_eq!(rec.turn_summary("s9", "t1"), TurnLookup::NotObserved, "nor is a turn of a session nobody recorded");
    }

    #[test]
    fn a_known_turn_whose_edit_changed_no_lines_is_known_and_empty() {
        let root = tmp("turnnochange");
        let ws = root.join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        let f = ws.join("a.txt");
        std::fs::write(&f, "same\n").unwrap();
        let rec = ChangeRecorder::new(root.join("sessions"));
        rec.before_edit("s1", "t1", &ws, &[f.clone()]).unwrap();
        rec.after_edit("s1", "t1", &ws, &[f.clone()]).unwrap();

        match rec.turn_summary("s1", "t1") {
            TurnLookup::Known(s) => {
                assert_eq!(s.file_count, 1);
                assert_eq!((s.added, s.removed), (0, 0));
            }
            other => panic!("the turn was observed: {other:?}"),
        }
    }

    #[test]
    fn a_summary_survives_a_reopened_store() {
        let root = tmp("reopen");
        let ws = root.join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        let f = ws.join("a.txt");
        std::fs::write(&f, "one\ntwo\n").unwrap();

        let rec = ChangeRecorder::new(root.join("sessions"));
        rec.before_edit("s1", "t1", &ws, &[f.clone()]).unwrap();
        std::fs::write(&f, "one\ntwo\nthree\n").unwrap();
        rec.after_edit("s1", "t1", &ws, &[f.clone()]).unwrap();

        rec.before_edit("s1", "t2", &ws, &[f.clone()]).unwrap();
        std::fs::write(&f, "one\nthree\n").unwrap();
        rec.after_edit("s1", "t2", &ws, &[f.clone()]).unwrap();

        // A different reader, as a restarted app would: nothing from the recorder's memory is involved.
        let on_disk = SessionChanges::read(&root.join("sessions").join("s1")).expect("summary persisted next to the session");
        assert_eq!(on_disk.file_count, 1);
        assert_eq!(on_disk.files.len(), 1);
        assert_eq!(on_disk.files[0].path, "a.txt");
        // first before ("one\ntwo") against last after ("one\nthree"): one line out, one line in
        assert_eq!(on_disk.added, 1);
        assert_eq!(on_disk.removed, 1);
    }

    #[test]
    fn an_over_cap_file_is_counted_and_named_rather_than_dropped() {
        let root = tmp("overcap");
        let ws = root.join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        let big = ws.join("big.bin");
        std::fs::write(&big, vec![b'x'; (EDIT_MAX_FILE_SIZE_BYTES + 1) as usize]).unwrap();

        let rec = ChangeRecorder::new(root.join("sessions"));
        rec.before_edit("s2", "t1", &ws, &[big.clone()]).unwrap();
        std::fs::write(&big, vec![b'y'; (EDIT_MAX_FILE_SIZE_BYTES + 1) as usize]).unwrap();
        rec.after_edit("s2", "t1", &ws, &[big.clone()]).unwrap();

        let on_disk = SessionChanges::read(&root.join("sessions").join("s2")).expect("summary persisted");
        assert_eq!(on_disk.file_count, 1, "an over-cap file is a changed file");
        assert!(on_disk.files.is_empty(), "and it is not diffed");
        assert_eq!(on_disk.over_cap.len(), 1);
        assert_eq!(on_disk.over_cap[0].path, "big.bin");
        assert_eq!(on_disk.over_cap[0].size, EDIT_MAX_FILE_SIZE_BYTES + 1);
    }

    #[test]
    fn an_unusable_session_id_is_refused_instead_of_written_outside_the_root() {
        let root = tmp("badid");
        let ws = root.join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        let f = ws.join("a.txt");
        std::fs::write(&f, "x\n").unwrap();
        let rec = ChangeRecorder::new(root.join("sessions"));
        let e = rec.before_edit("../escape", "t1", &ws, &[f]).unwrap_err();
        assert!(e.contains("unusable session id"), "{e}");
        assert!(!root.join("escape").exists());
    }
}

impl ChangeRecorder {
    /// The `turnChanges` payload. One place the recorder's numbers become JSON, so the wire answer and
    /// the row a surface draws cannot drift apart: both call this.
    pub fn turn_changes_payload(&self, session_id: &str, turn: Option<&str>) -> Result<serde_json::Value, String> {
        use serde_json::json;
        let Some(t) = turn else {
            // No turn asked: the session's totals, which may legitimately be zero.
            let c = SessionChanges::read(&self.root.join(session_id)).unwrap_or_default();
            return serde_json::to_value(json!({"scope": "session", "summary": c})).map_err(|e| e.to_string());
        };
        Ok(match self.turn_summary(session_id, t) {
            TurnLookup::Known(s) => json!({
                "scope": "turn", "turnId": s.turn_id, "known": true,
                "fileCount": s.file_count, "added": s.added, "removed": s.removed, "state": s.state,
                "files": s.files.iter().map(|f| json!({
                    "path": f.path, "added": f.added, "removed": f.removed, "writeCount": f.write_count,
                })).collect::<Vec<_>>(),
            }),
            // Not observed is not zero: the marker carries no counts at all.
            TurnLookup::NotObserved => json!({"scope": "turn", "turnId": t, "known": false}),
        })
    }

    /// The recorder for one sessions root, shared by everything that reads it.
    ///
    /// A host installs this instance as the engine's [`FileHistoryPort`] and also answers `turnChanges`
    /// from it. Two recorders over the same root would each hold only the turns they themselves saw, so
    /// the reader would answer [`TurnLookup::NotObserved`] for turns the writer did record - an absent
    /// answer rendered as a definite one, which is the failure this whole line of work exists to stop.
    pub fn shared(root: &Path) -> std::sync::Arc<ChangeRecorder> {
        static SHARED: Mutex<Option<HashMap<PathBuf, std::sync::Arc<ChangeRecorder>>>> = Mutex::new(None);
        let mut g = SHARED.lock().unwrap_or_else(|e| e.into_inner());
        let m = g.get_or_insert_with(HashMap::new);
        m.entry(root.to_path_buf()).or_insert_with(|| std::sync::Arc::new(ChangeRecorder::new(root.to_path_buf()))).clone()
    }
}

#[cfg(test)]
mod shared_recorder_tests {
    use super::*;

    fn tmp2(tag: &str) -> PathBuf {
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let d = std::env::temp_dir().join(format!("chg2-{tag}-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn one_recorder_per_sessions_root_so_a_reader_sees_the_writers_turns() {
        // What this breaks to fail: a host that installs one recorder as the write listener and builds a
        // second to answer reads. The reader would hold no turns and answer NotObserved for every turn
        // the writer recorded - a definite "I never saw it" over work that happened.
        let root = tmp2("shared");
        let ws = root.join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        let f = ws.join("a.txt");
        std::fs::write(&f, "one\n").unwrap();

        let writer = ChangeRecorder::shared(&root.join("sessions"));
        let reader = ChangeRecorder::shared(&root.join("sessions"));
        assert!(std::sync::Arc::ptr_eq(&writer, &reader), "same root, same recorder");

        writer.before_edit("s1", "t1", &ws, &[f.clone()]).unwrap();
        std::fs::write(&f, "one\ntwo\n").unwrap();
        writer.after_edit("s1", "t1", &ws, &[f.clone()]).unwrap();

        match reader.turn_summary("s1", "t1") {
            TurnLookup::Known(s) => assert_eq!((s.file_count, s.added), (1, 1), "{s:?}"),
            other => panic!("the reader shares the writer's turns: {other:?}"),
        }
        let other = ChangeRecorder::shared(&root.join("elsewhere"));
        assert!(!std::sync::Arc::ptr_eq(&writer, &other));
    }

}
