//! Task index state over the session store (functional core of `taskIndexRepo.ts`).
//!
//! The session store owns the facts (title, times, message count). This index owns the user-facing
//! state: pinned / archived (+ `archived_at`) / unread marker (+ monotonic watermark) / deleted tombstone /
//! presentation fields / searchable text. State persists as one JSON sidecar (atomic rename) or in memory.
//! Dropped from the original: CLI orphan marking, reconciliation, applyCliFacts, sqlite handoff flags.
use crate::store::SessionStore;
use crate::types::SessionMeta;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskState {
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub archived_at: Option<u64>,
    #[serde(default)]
    pub unread_at: Option<u64>,
    /// highest unread marker ever issued; survives clearing so a stale client cannot clear a newer one
    #[serde(default)]
    pub last_unread_at: u64,
    #[serde(default)]
    pub deleted: bool,
    #[serde(default)]
    pub searchable_text: String,
    /// mode / model / thoughtLevel / lastError / target / migrationSource / cronAutomationId / offPeakTaskId
    #[serde(default)]
    pub presentation: Map<String, Value>,
}

/// `unread_at`: `Some(None)` clears the marker (watermark stays), `Some(Some(t))` sets it, `None` leaves it.
#[derive(Debug, Clone, Default)]
pub struct StatePatch {
    pub pinned: Option<bool>,
    pub archived: Option<bool>,
    pub unread_at: Option<Option<u64>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListKind {
    Pinned,
    Archived,
    /// not pinned and not archived
    Recent,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortBy {
    Updated,
    Created,
}
#[derive(Debug, Clone)]
pub struct TaskQuery {
    pub kind: ListKind,
    pub search: Option<String>,
    pub sort_by: SortBy,
    pub limit: Option<usize>,
    /// only these workspaces (cwd); empty = none, like the original with no scopes
    pub workspaces: Vec<String>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct TaskItem {
    pub meta: SessionMeta,
    pub state: TaskState,
}
#[derive(Debug, Clone, PartialEq)]
pub struct TaskList {
    pub items: Vec<TaskItem>,
    pub total: usize,
    pub has_more: bool,
}

pub struct TaskIndex {
    store: Arc<dyn SessionStore>,
    path: Option<PathBuf>,
    st: Mutex<BTreeMap<String, TaskState>>,
    clock: Box<dyn Fn() -> u64 + Send + Sync>,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

impl TaskIndex {
    pub fn new(store: Arc<dyn SessionStore>, path: Option<PathBuf>) -> Self {
        let st = path.as_ref().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { store, path, st: Mutex::new(st), clock: Box::new(now_ms) }
    }
    pub fn with_clock(mut self, c: impl Fn() -> u64 + Send + Sync + 'static) -> Self {
        self.clock = Box::new(c);
        self
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, TaskState>> {
        self.st.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn persist(&self, m: &BTreeMap<String, TaskState>) {
        let Some(p) = &self.path else { return };
        let tmp = p.with_extension("tmp");
        if let Ok(b) = serde_json::to_vec(m) {
            if std::fs::write(&tmp, b).is_ok() {
                let _ = std::fs::rename(&tmp, p);
            }
        }
    }
    fn meta(&self, id: &str) -> Option<SessionMeta> {
        self.store.list().ok()?.into_iter().find(|m| m.session_id == id)
    }
    fn exists(&self, id: &str) -> bool {
        self.meta(id).is_some()
    }

    pub fn state(&self, id: &str) -> TaskState {
        self.lock().get(id).cloned().unwrap_or_default()
    }

    pub fn update_task_state(&self, id: &str, patch: &StatePatch) -> Result<TaskState, String> {
        if !self.exists(id) {
            return Err(format!("task index has no task: {id}"));
        }
        let now = (self.clock)();
        let mut m = self.lock();
        let s = m.entry(id.to_string()).or_default();
        if s.deleted {
            return Err(format!("task index has no task: {id}"));
        }
        if let Some(p) = patch.pinned {
            s.pinned = p;
        }
        if let Some(a) = patch.archived {
            // stamp only on 0->1; re-archiving keeps the original stamp; 1->0 clears it
            if a && !s.archived {
                s.archived_at = Some(now);
            } else if !a && s.archived {
                s.archived_at = None;
            }
            s.archived = a;
        }
        match patch.unread_at {
            Some(Some(t)) => {
                let v = t.max(s.last_unread_at + 1).max(s.unread_at.unwrap_or(0) + 1);
                s.unread_at = Some(v);
                s.last_unread_at = s.last_unread_at.max(v);
            }
            Some(None) => s.unread_at = None,
            None => {}
        }
        let r = s.clone();
        self.persist(&m);
        Ok(r)
    }

    /// Clear the unread marker only if it still equals `expected`; absorbs it into the watermark first.
    pub fn clear_unread_if_matches(&self, id: &str, expected: u64) -> Result<(TaskState, bool), String> {
        if !self.exists(id) {
            return Err(format!("task index has no task: {id}"));
        }
        let mut m = self.lock();
        let s = m.entry(id.to_string()).or_default();
        if s.deleted {
            return Err(format!("task index has no task: {id}"));
        }
        let cleared = s.unread_at == Some(expected);
        if cleared {
            s.last_unread_at = s.last_unread_at.max(expected);
            s.unread_at = None;
        }
        let r = s.clone();
        if cleared {
            self.persist(&m);
        }
        Ok((r, cleared))
    }

    /// Presentation cache: only the allowed keys are taken (never title/time/status/deleted).
    pub fn update_task_presentation(&self, id: &str, presentation: &Value, searchable_text: Option<&str>) -> Option<TaskState> {
        const ALLOWED: [&str; 8] = ["mode", "model", "thoughtLevel", "lastError", "target", "migrationSource", "cronAutomationId", "offPeakTaskId"];
        if !self.exists(id) {
            return None;
        }
        let mut m = self.lock();
        let s = m.entry(id.to_string()).or_default();
        if let Some(o) = presentation.as_object() {
            for (k, v) in o {
                if ALLOWED.contains(&k.as_str()) {
                    if v.is_null() {
                        s.presentation.remove(k);
                    } else {
                        s.presentation.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        if let Some(t) = searchable_text {
            s.searchable_text = t.to_string();
        }
        let r = s.clone();
        self.persist(&m);
        Some(r)
    }

    /// Delete an archived task: tombstone only when it is archived and not yet deleted, so a restore
    /// from another device while a confirm dialog was open wins. Removes the session from the store.
    pub fn delete_archived_task(&self, id: &str) -> Option<SessionMeta> {
        let meta = self.meta(id)?;
        {
            let mut m = self.lock();
            let s = m.get_mut(id)?;
            if s.deleted || !s.archived {
                return None;
            }
            s.deleted = true;
            self.persist(&m);
        }
        let _ = self.store.delete(id);
        Some(meta)
    }

    /// Delete archived tasks whose archive stamp (or last update when unstamped) is older than `ttl_ms`.
    pub fn delete_expired_archived(&self, ttl_ms: u64) -> Vec<String> {
        let now = (self.clock)();
        let metas = self.store.list().unwrap_or_default();
        let due: Vec<String> = {
            let m = self.lock();
            metas
                .iter()
                .filter_map(|mt| {
                    let s = m.get(&mt.session_id)?;
                    let at = s.archived_at.unwrap_or(mt.updated_at);
                    (s.archived && !s.deleted && !s.pinned && now.saturating_sub(at) >= ttl_ms).then(|| mt.session_id.clone())
                })
                .collect()
        };
        due.into_iter().filter(|id| self.delete_archived_task(id).is_some()).collect()
    }

    pub fn list_deleted_task_ids(&self) -> Vec<String> {
        self.lock().iter().filter(|(_, s)| s.deleted).map(|(k, _)| k.clone()).collect()
    }

    /// Non-deleted tasks, optional pinned/archived/workspace filters, newest update first.
    pub fn list_task_metas(&self, workspace: Option<&str>, pinned: Option<bool>, archived: Option<bool>, include_deleted: bool) -> Vec<TaskItem> {
        let m = self.lock().clone();
        let mut v: Vec<TaskItem> = self
            .store
            .list()
            .unwrap_or_default()
            .into_iter()
            .map(|meta| {
                let state = m.get(&meta.session_id).cloned().unwrap_or_default();
                TaskItem { meta, state }
            })
            .filter(|t| {
                (include_deleted || !t.state.deleted)
                    && workspace.map(|w| t.meta.cwd == w).unwrap_or(true)
                    && pinned.map(|p| t.state.pinned == p).unwrap_or(true)
                    && archived.map(|a| t.state.archived == a).unwrap_or(true)
            })
            .collect();
        v.sort_by(|a, b| (b.meta.updated_at, b.meta.created_at, &b.meta.session_id).cmp(&(a.meta.updated_at, a.meta.created_at, &a.meta.session_id)));
        v
    }

    pub fn query_task_list(&self, q: &TaskQuery) -> TaskList {
        if q.workspaces.is_empty() {
            return TaskList { items: vec![], total: 0, has_more: false };
        }
        let needle = q.search.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_lowercase);
        let mut v: Vec<TaskItem> = self
            .list_task_metas(None, None, None, false)
            .into_iter()
            .filter(|t| q.workspaces.iter().any(|w| *w == t.meta.cwd))
            .filter(|t| match q.kind {
                ListKind::Pinned => t.state.pinned && !t.state.archived,
                ListKind::Archived => t.state.archived,
                ListKind::Recent => !t.state.pinned && !t.state.archived,
            })
            .filter(|t| match &needle {
                Some(n) => t.meta.title.to_lowercase().contains(n) || t.state.searchable_text.to_lowercase().contains(n),
                None => true,
            })
            .collect();
        if q.sort_by == SortBy::Created {
            v.sort_by(|a, b| (b.meta.created_at, b.meta.updated_at, &b.meta.session_id).cmp(&(a.meta.created_at, a.meta.updated_at, &a.meta.session_id)));
        }
        let total = v.len();
        if let Some(l) = q.limit {
            v.truncate(l);
        }
        let has_more = total > v.len();
        TaskList { items: v, total, has_more }
    }
}

impl TaskItem {
    pub fn to_json(&self) -> Value {
        let mut o = json!({
            "taskId": self.meta.session_id, "title": self.meta.title, "workspacePath": self.meta.cwd,
            "createdAt": self.meta.created_at, "updatedAt": self.meta.updated_at,
            "pinned": self.state.pinned, "archived": self.state.archived,
        });
        if let Some(u) = self.state.unread_at {
            o["unreadAt"] = json!(u);
        }
        if let Some(a) = self.state.archived_at {
            o["archivedAt"] = json!(a);
        }
        for (k, v) in &self.state.presentation {
            o[k] = v.clone();
        }
        o
    }
}
