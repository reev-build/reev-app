//! `FileRewinder` over the snapshot store: `applyFileRewind` and `editUserQuery workspaceMode=rewind`.
//! Edit tools record into the same store (`snapshot_before_edit` / `record_after_edit`) with the
//! engine session id and turn id; a rewind restores every turn from the target on, newest first.
use reev_agent_core::FileRewinder;
use reev_snapshots::{Filter, RestoreOpts, SnapshotStore};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::Mutex;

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

impl FileRewinder for SnapshotRewinder {
    fn rewind(&self, session_id: &str, from_turn_id: &str, dry_run: bool) -> Result<Value, String> {
        let store = crate::lock_recover(&self.store);
        let mut snaps = store.list(&Filter { session_id: Some(session_id), ..Default::default() }).map_err(|e| e.to_string())?;
        snaps.sort_by_key(|s| s.id.0);
        let from = snaps.iter().position(|s| s.turn_id == from_turn_id);
        // a turn that edited nothing has no snapshot: rewind from the next recorded turn on
        let Some(from) = from else {
            return Ok(empty("No files were recorded for this turn."));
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
        if !can_apply {
            return Ok(json!({"applied": false, "preview": preview, "response": "File rewind was not applied because at least one file is unsafe."}));
        }
        if dry_run {
            return Ok(json!({"applied": false, "preview": preview, "response": "File rewind preview."}));
        }
        for s in &chain {
            let r = store.restore(s.id, &RestoreOpts::default()).map_err(|e| e.to_string())?;
            if !r.complete() {
                return Ok(json!({"applied": false, "preview": preview, "response": "File rewind stopped because a file changed during the rewind."}));
            }
        }
        let n = preview["safeFiles"].as_array().map_or(0, Vec::len);
        Ok(json!({"applied": true, "preview": preview, "response": format!("Rewound {n} file{} from summary checkpoints.", if n == 1 { "" } else { "s" })}))
    }
}

fn empty(msg: &str) -> Value {
    json!({"applied": true, "preview": {"canApply": true, "ignoredFiles": [], "safeFiles": [], "unsafeFiles": []}, "response": msg})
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
