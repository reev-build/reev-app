//! Task auto-archive scheduler. Ports project/autoArchiveScheduler.ts.
//!
//! Auto-archive has exactly one trigger: the host's timed scan (startup pass + fixed
//! interval + rescan after auto-archive settings change). No UI read or click may
//! archive — the 2026-09-14 bug was archiveInactive hanging off readTree, so opening an
//! old unread task archived it mid-click.
//!
//! Sync port: policy/repository/afterChange are injected callbacks. `scan()` coalesces
//! concurrent callers like the original: at most one scan runs; callers arriving during
//! a scan share exactly one follow-up scan (the in-flight scan read the old policy).
//! `start()` spawns a detached thread (the original's `timer.unref()`).

use crate::ServiceResult;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Condvar, Mutex};

/// One settings read + one small index query per scan; 5 minutes lets a newly overdue
/// or newly unprotected task leave the list quickly without vanishing mid-click.
pub const TASK_AUTO_ARCHIVE_SCAN_INTERVAL_MS: u64 = 5 * 60 * 1000;

/// Settings keys whose change triggers an immediate rescan.
pub const TASK_AUTO_ARCHIVE_SETTING_KEYS: [&str; 4] = [
    "taskAutoArchiveEnabled",
    "taskAutoArchiveOlderThanDays",
    // Changing either auto-delete key rescans immediately instead of waiting for the
    // next 5-minute cycle.
    "taskAutoDeleteEnabled",
    "taskAutoDeleteAfterDays",
];

pub fn should_rescan_task_auto_archive(keys: &[&str]) -> bool {
    keys.iter().any(|key| TASK_AUTO_ARCHIVE_SETTING_KEYS.contains(key))
}

/// `AutoArchiveInput`. `delete_cutoff: None` means "never" — no delete call at all,
/// even when archiving ran in the same cycle.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoArchiveInput {
    pub cutoff: i64,
    #[serde(default)]
    pub active_tasks: Vec<ProjectTaskRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delete_cutoff: Option<i64>,
}

/// `ProjectTaskRef`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectTaskRef {
    pub workspace_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_identity: Option<String>,
    pub task_id: String,
}

/// The repository slice the scheduler needs (`ProjectRepositoryContract`'s
/// archiveInactive/deleteExpiredArchived). Both are single-transaction, CLI-free writes.
pub trait AutoArchiveRepository: Send + Sync {
    fn archive_inactive(&self, input: &AutoArchiveInput) -> Vec<ProjectTaskRef>;
    fn delete_expired_archived(&self, input: &AutoArchiveInput) -> Vec<ProjectTaskRef>;
}

/// `TaskAutoArchiveSchedulerOptions`.
pub struct AutoArchiveCallbacks {
    /// Reads the current policy; None means auto-archive is off.
    pub read_policy: Box<dyn Fn() -> ServiceResult<Option<AutoArchiveInput>> + Send + Sync>,
    pub repository: Box<dyn Fn() -> Arc<dyn AutoArchiveRepository> + Send + Sync>,
    /// Broadcasts the project change; called only when at least one task changed.
    pub after_change: Box<dyn Fn() + Send + Sync>,
}

#[derive(Default)]
struct ScanState {
    running: bool,
    started: bool,
    /// Increments when a scan STARTS; a caller takes the latest result only when a
    /// scan that started after its arrival has completed.
    epoch: u64,
    last_result: Vec<ProjectTaskRef>,
    disposed: bool,
}

struct SchedulerInner {
    callbacks: AutoArchiveCallbacks,
    interval_ms: u64,
    state: Mutex<ScanState>,
    cond: Condvar,
}

impl SchedulerInner {
    fn run_once(&self) -> ServiceResult<Vec<ProjectTaskRef>> {
        let Some(policy) = (self.callbacks.read_policy)()? else {
            return Ok(vec![]);
        };
        if self.state.lock().unwrap_or_else(|p| p.into_inner()).disposed {
            return Ok(vec![]);
        }
        let repository = (self.callbacks.repository)();
        let archived = repository.archive_inactive(&policy);
        // After archiveInactive in every cycle: when readPolicy passed deleteCutoff
        // (both keys enabled, duration a number > 0), the older archived tasks are
        // deleted in the same repository. Without deleteCutoff ("never") there is no
        // delete call at all, even if archiving ran this cycle.
        let mut deleted: Vec<ProjectTaskRef> = vec![];
        if policy.delete_cutoff.is_some() {
            deleted = repository.delete_expired_archived(&policy);
        }
        if archived.is_empty() && deleted.is_empty() {
            return Ok(archived);
        }
        // Deleted tasks vanish from readTree too — the broadcast is required on either change.
        (self.callbacks.after_change)();
        Ok(archived)
    }
}

/// `TaskAutoArchiveScheduler`. Cloning shares the same scheduler state.
#[derive(Clone)]
pub struct TaskAutoArchiveScheduler {
    inner: Arc<SchedulerInner>,
}

impl TaskAutoArchiveScheduler {
    pub fn new(callbacks: AutoArchiveCallbacks, interval_ms: Option<u64>) -> Self {
        Self {
            inner: Arc::new(SchedulerInner {
                callbacks,
                interval_ms: interval_ms.unwrap_or(TASK_AUTO_ARCHIVE_SCAN_INTERVAL_MS),
                state: Mutex::new(ScanState::default()),
                cond: Condvar::new(),
            }),
        }
    }

    /// Serial scan; calls made while a scan runs merge into one follow-up scan.
    pub fn scan(&self) -> ServiceResult<Vec<ProjectTaskRef>> {
        let mut guard = self.inner.state.lock().unwrap_or_else(|p| p.into_inner());
        let arrival_epoch = guard.epoch;
        loop {
            if guard.disposed {
                return Ok(vec![]);
            }
            if !guard.running {
                if guard.epoch > arrival_epoch {
                    // The queued follow-up scan already ran; share its result.
                    return Ok(guard.last_result.clone());
                }
                guard.running = true;
                guard.epoch += 1;
                break;
            }
            guard = self.inner.cond.wait(guard).unwrap_or_else(|p| p.into_inner());
        }
        drop(guard);
        let result = self.inner.run_once();
        let mut guard = self.inner.state.lock().unwrap_or_else(|p| p.into_inner());
        guard.running = false;
        if let Ok(tasks) = &result {
            guard.last_result = tasks.clone();
        }
        self.inner.cond.notify_all();
        result
    }

    /// Immediate scan plus fixed-interval repeats; repeat calls are no-ops.
    /// Uses a detached thread (original: `timer.unref?.()`).
    pub fn start(&self) {
        let inner = self.inner.clone();
        {
            let mut guard = self.inner.state.lock().unwrap_or_else(|p| p.into_inner());
            if guard.started || guard.disposed {
                return;
            }
            guard.started = true;
        }
        let this = TaskAutoArchiveScheduler { inner };
        // First pass immediately, then on the interval; failures wait for the next round.
        std::thread::spawn(move || {
            let _ = this.scan();
            loop {
                std::thread::sleep(std::time::Duration::from_millis(this.inner.interval_ms));
                if this.inner.state.lock().unwrap_or_else(|p| p.into_inner()).disposed {
                    return;
                }
                if let Err(error) = this.scan() {
                    eprintln!("task-auto-archive: 自动归档扫描失败，等待下一轮: {error}");
                }
            }
        });
    }

    pub fn dispose(&self) {
        let mut guard = self.inner.state.lock().unwrap_or_else(|p| p.into_inner());
        guard.disposed = true;
        drop(guard);
        self.inner.cond.notify_all();
    }

    pub fn is_disposed(&self) -> bool {
        self.inner.state.lock().unwrap_or_else(|p| p.into_inner()).disposed
    }
}
