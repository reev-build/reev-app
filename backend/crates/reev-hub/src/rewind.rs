//! `FileRewinder` over the snapshot store: `applyFileRewind` and `editUserQuery workspaceMode=rewind`.
//! Edit tools record into the same store (`snapshot_before_edit` / `record_after_edit`) with the
//! engine session id and turn id; a rewind restores every turn from the target on, newest first.
use reev_agent_core::FileRewinder;
use reev_snapshots::{Filter, RestoreOpts, SnapshotStore};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

pub struct SnapshotRewinder {
    pub store: Mutex<SnapshotStore>,
}

/// What opening the snapshot store had to do to it, flattened so callers outside this crate (the
/// Android boot path) can report it without depending on `reev-snapshots` themselves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewindRecovery {
    /// "none" | "restoredBackup" | "recreated".
    pub action: &'static str,
    /// File entries whose object was missing and that were marked lost.
    pub entries_lost: usize,
    /// Why the index was judged damaged, for the one line the app shows and for logcat.
    pub reason: Option<String>,
}

impl RewindRecovery {
    pub fn from_store_recovery(rec: &reev_snapshots::durability::StoreRecovery) -> Self {
        use reev_snapshots::durability::StoreRecoveryAction as A;
        Self {
            action: match rec.action {
                A::None => "none",
                A::RestoredBackup(_) => "restoredBackup",
                A::Recreated => "recreated",
            },
            entries_lost: rec.entries_marked_lost,
            reason: rec.reason.clone(),
        }
    }
    /// True when rewind history was repaired or lost, i.e. when the user should be told once.
    pub fn is_notable(&self) -> bool {
        self.action != "none" || self.entries_lost > 0
    }
}

impl SnapshotRewinder {
    pub fn new(store: SnapshotStore) -> Self {
        Self { store: Mutex::new(store) }
    }
}

/// Whether this process opened the snapshot store, i.e. whether a rewind is possible at all. Set once
/// at boot by whoever opens the store, and read when a turn header decides `actions.canRewindFiles`.
static REWINDER_AVAILABLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_rewinder_available(ok: bool) {
    REWINDER_AVAILABLE.store(ok, std::sync::atomic::Ordering::Relaxed);
}

pub fn rewinder_available() -> bool {
    REWINDER_AVAILABLE.load(std::sync::atomic::Ordering::Relaxed)
}

/// `v4/conversation/fileRewindPreview` over the engine's read-only preview.
///
/// The row already names its turn: the v4 bridge stamps `turnId` on every row it builds (the row
/// base in `v4_bridge.rs`, `"turnId": tid`), and the apply path reads that same field, so this needs
/// no row-to-message alignment and no conversation publisher. What goes to the engine is the row's
/// own turn and nothing else, and what comes back is the preview half of the split: the restore loop
/// in `rewind()` is not reachable from `session/previewFileRewind`.
///
/// A row with no turn is refused rather than answered. `turnId` absent, empty, or the bridge's `t0`
/// placeholder (a row outside any turn) would otherwise produce an empty preview, which reads as
/// "nothing to rewind" when the truth is "this row has no turn".
pub fn preview_callback(services: reev_protocol::services::ServiceRegistry) -> reev_protocol::hub::FileRewindPreviewFn {
    Arc::new(move |sid: &str, row: &reev_protocol::frame::Row| {
        let turn = row
            .rest
            .get("turnId")
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty() && *t != "t0")
            .ok_or_else(|| {
                ("fault.fileRewindPreview.unresolved".to_string(), "the target row names no turn".to_string())
            })?;
        let unserved = || {
            ("fault.fileRewindPreview.unsupported".to_string(), "previewFileRewind is not served".to_string())
        };
        match services.dispatch("host/zcode-session/previewFileRewind", json!({"sessionId": sid, "turnId": turn})) {
            Some(Ok(v)) => Ok(v),
            // A registry that does not serve the command answers with the internal channel name. That
            // is a hub wiring fact, not something the app can act on, so it becomes the preview's own
            // fault. Every other error is the engine's and passes through: a running turn is refused
            // there ("Cannot preview a file rewind while a prompt is running"), and the app needs it.
            Some(Err((c, _))) if c.starts_with("fault.service.unknown") => Err(unserved()),
            Some(Err(e)) => Err(e),
            None => Err(unserved()),
        }
    })
}

/// What a rewind would do, computed without touching a single file.
///
/// `preview` is the object the wire has always returned; `snapshots` is the chain a rewind would
/// restore, newest first. An empty chain means the turn recorded nothing, which is not an obstacle.
struct RewindPlan {
    preview: Value,
    snapshots: Vec<reev_snapshots::SnapshotId>,
}

impl RewindPlan {
    fn can_apply(&self) -> bool {
        self.preview["canApply"].as_bool().unwrap_or(false)
    }
}

/// The plan, computed against a store the caller already holds the lock on. Read-only: the store is
/// asked what it *would* restore, and nothing here writes a file or a snapshot. `rewind` keeps the
/// same lock from the plan through the apply, so a snapshot recorded in between cannot move the
/// target out from under it.
fn plan_rewind(store: &SnapshotStore, session_id: &str, from_turn_id: &str) -> Result<RewindPlan, String> {
    let mut snaps = store.list(&Filter { session_id: Some(session_id), ..Default::default() }).map_err(|e| e.to_string())?;
    snaps.sort_by_key(|s| s.id.0);
    let from = snaps.iter().position(|s| s.turn_id == from_turn_id);
    // a turn that edited nothing has no snapshot: rewind from the next recorded turn on
    let Some(from) = from else {
        return Ok(RewindPlan { preview: json!({"canApply": true, "ignoredFiles": [], "safeFiles": [], "unsafeFiles": []}), snapshots: vec![] });
    };
    let chain: Vec<_> = snaps[from..].iter().rev().collect();
    let (mut safe, mut unsafe_files): (Vec<Value>, Vec<Value>) = (vec![], vec![]);
    let mut touched: HashSet<String> = HashSet::new();
    for s in &chain {
        let r = store.restore(s.id, &RestoreOpts { dry_run: true, ..Default::default() }).map_err(|e| e.to_string())?;
        for p in &r.would_restore {
            safe.push(json!({"action": "restore", "operationCount": 1, "path": p, "toolNames": []}));
        }
        for p in &r.would_delete {
            safe.push(json!({"action": "delete", "operationCount": 1, "path": p, "toolNames": []}));
        }
        for c in &r.conflicts {
            // the older turn's expected state is only reached after the newer rewind: not an external edit
            if !touched.contains(&c.path) {
                unsafe_files.push(json!({"operationCount": 1, "path": c.path, "reason": "external_modified", "message": c.reason, "toolNames": []}));
            }
        }
        for k in &r.skipped {
            unsafe_files.push(json!({"operationCount": 1, "path": k.path, "reason": "checkpoint_missing", "message": k.reason, "toolNames": []}));
        }
        for p in r.would_restore.iter().chain(&r.would_delete).chain(&r.unchanged) {
            touched.insert(p.clone());
        }
        for c in &r.conflicts {
            touched.insert(c.path.clone());
        }
    }
    let can_apply = unsafe_files.is_empty();
    let preview = json!({"canApply": can_apply, "ignoredFiles": [], "safeFiles": safe, "unsafeFiles": unsafe_files});
    Ok(RewindPlan { preview, snapshots: chain.iter().map(|s| s.id).collect() })
}

fn nothing_recorded() -> Value {
    json!({"applied": true, "preview": {"canApply": true, "ignoredFiles": [], "safeFiles": [], "unsafeFiles": []}, "response": "No files were recorded for this turn."})
}

impl FileRewinder for SnapshotRewinder {
    fn rewind(&self, session_id: &str, from_turn_id: &str, dry_run: bool) -> Result<Value, String> {
        let store = crate::lock_recover(&self.store);
        let plan = plan_rewind(&store, session_id, from_turn_id)?;
        if plan.snapshots.is_empty() {
            return Ok(nothing_recorded());
        }
        if !plan.can_apply() {
            return Ok(json!({"applied": false, "preview": plan.preview, "response": "File rewind was not applied because at least one file is unsafe."}));
        }
        if dry_run {
            return Ok(json!({"applied": false, "preview": plan.preview, "response": "File rewind preview."}));
        }
        for id in &plan.snapshots {
            let r = store.restore(*id, &RestoreOpts::default()).map_err(|e| e.to_string())?;
            if !r.complete() {
                return Ok(json!({"applied": false, "preview": plan.preview, "response": "File rewind stopped because a file changed during the rewind."}));
            }
        }
        let n = plan.preview["safeFiles"].as_array().map_or(0, Vec::len);
        Ok(json!({"applied": true, "preview": plan.preview, "response": format!("Rewound {n} file{} from summary checkpoints.", if n == 1 { "" } else { "s" })}))
    }

    /// The preview path. It cannot write: the restore loop lives only in `rewind`.
    fn preview(&self, session_id: &str, from_turn_id: &str) -> Result<Value, String> {
        let store = crate::lock_recover(&self.store);
        let plan = plan_rewind(&store, session_id, from_turn_id)?;
        if plan.snapshots.is_empty() {
            return Ok(nothing_recorded());
        }
        Ok(json!({"applied": false, "preview": plan.preview, "response": "File rewind preview."}))
    }
}

impl reev_agent_core::TurnObserver for SnapshotRewinder {
    /// Opens the turn's review window (bash-change detection); errors never fail the turn.
    fn turn_started(&self, session_id: &str, turn_id: &str, workspace_root: &str) {
        if let Ok(mut s) = self.store.lock() {
            let _ = s.begin_turn(session_id, turn_id, std::path::Path::new(workspace_root));
        }
    }
    fn turn_finished(&self, session_id: &str, turn_id: &str) {
        if let Ok(mut s) = self.store.lock() {
            let _ = s.end_turn(session_id, turn_id);
        }
    }
}

impl SnapshotRewinder {
    /// Opens (creating) the snapshot store under `dir` with the default retention caps.
    pub fn open_default(dir: &std::path::Path) -> Result<Self, String> {
        Self::open_default_recovering(dir).map(|(r, _)| r)
    }

    /// Same, but on the corruption-recovering path: a torn `index.sqlite` - a kill mid-write, which is
    /// ordinary on a phone - is restored from the newest verified backup (or recreated) instead of
    /// disabling rewind and the review windows for the life of the install. The caller gets the action
    /// so the app can say once that history was repaired or lost; silence is what makes a feature the
    /// user used yesterday look like it never existed.
    pub fn open_default_recovering(dir: &std::path::Path) -> Result<(Self, RewindRecovery), String> {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let (store, rec) = SnapshotStore::open_recovering(dir, reev_snapshots::Config::default()).map_err(|e| e.to_string())?;
        Ok((Self::new(store), RewindRecovery::from_store_recovery(&rec)))
    }
}

#[cfg(test)]
mod wire_tests {
    use super::*;
    use reev_protocol::frame::{Row, RowKind};
    use reev_protocol::services::{Service, ServiceRegistry, SvcResult};

    struct Stub {
        seen: Mutex<Vec<Value>>,
    }

    impl Service for Stub {
        fn channel(&self) -> &'static str {
            "zcode-session"
        }
        fn commands(&self) -> &'static [&'static str] {
            &["previewFileRewind"]
        }
        fn call(&self, _cmd: &str, p: Value) -> SvcResult {
            self.seen.lock().unwrap().push(p);
            Ok(json!({"applied": false, "preview": {"canApply": true, "safeFiles": [{"path": "a.txt"}], "unsafeFiles": [], "ignoredFiles": []}}))
        }
    }

    fn row(turn: Option<&str>) -> Row {
        let mut rest = serde_json::Map::new();
        rest.insert("origin".into(), json!("realUser"));
        if let Some(t) = turn {
            rest.insert("turnId".into(), json!(t));
        }
        Row { row_id: 1, entity_id: Some("e1".into()), kind: RowKind::UserInput, rest }
    }

    fn registry() -> (ServiceRegistry, Arc<Stub>) {
        let stub = Arc::new(Stub { seen: Mutex::new(vec![]) });
        let mut r = ServiceRegistry::new();
        r.register(stub.clone());
        (r, stub)
    }

    /// The query sends the row's own turn and nothing else. That is the whole of what the engine needs,
    /// and it is the same field the apply path reads, so there is no second alignment to disagree with.
    #[test]
    fn the_query_forwards_the_rows_own_turn_and_nothing_else() {
        let (r, stub) = registry();
        let f = preview_callback(r);
        let out = f("s1", &row(Some("t7"))).expect("the preview answers");
        assert_eq!(out["preview"]["canApply"], true, "{out}");
        assert_eq!(*stub.seen.lock().unwrap(), vec![json!({"sessionId": "s1", "turnId": "t7"})]);
    }

    /// No turn on the row: refused, not answered. An empty preview would read as "nothing to rewind"
    /// when the truth is that the row names no turn, and `t0` is the bridge's placeholder for a row
    /// outside any turn.
    #[test]
    fn a_row_without_a_turn_is_refused_rather_than_answered() {
        let (r, stub) = registry();
        let f = preview_callback(r);
        for absent in [None, Some(""), Some("t0")] {
            let e = f("s1", &row(absent)).expect_err("no turn is not an answer");
            assert_eq!(e.0, "fault.fileRewindPreview.unresolved", "turnId={absent:?}");
        }
        assert!(stub.seen.lock().unwrap().is_empty(), "nothing reached the engine: {:?}", stub.seen.lock().unwrap());
    }

    /// A registry that does not serve the command says so instead of returning a preview-shaped object.
    #[test]
    fn an_unserved_command_faults_instead_of_inventing_a_preview() {
        let f = preview_callback(ServiceRegistry::new());
        let e = f("s1", &row(Some("t7"))).expect_err("unserved is not an answer");
        assert_eq!(e.0, "fault.fileRewindPreview.unsupported");
    }
}
