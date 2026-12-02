use reev_services::auto_archive::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

struct FakeRepo {
    archived: Vec<ProjectTaskRef>,
    deleted: Vec<ProjectTaskRef>,
    archive_calls: AtomicUsize,
    delete_calls: AtomicUsize,
}
impl AutoArchiveRepository for FakeRepo {
    fn archive_inactive(&self, _input: &AutoArchiveInput) -> Vec<ProjectTaskRef> {
        self.archive_calls.fetch_add(1, Ordering::SeqCst);
        self.archived.clone()
    }
    fn delete_expired_archived(&self, _input: &AutoArchiveInput) -> Vec<ProjectTaskRef> {
        self.delete_calls.fetch_add(1, Ordering::SeqCst);
        self.deleted.clone()
    }
}

fn task(id: &str) -> ProjectTaskRef {
    ProjectTaskRef { workspace_path: "/w".into(), workspace_identity: None, task_id: id.into() }
}

fn harness(
    policy: Option<AutoArchiveInput>,
    archived: Vec<ProjectTaskRef>,
    deleted: Vec<ProjectTaskRef>,
) -> (TaskAutoArchiveScheduler, Arc<FakeRepo>, Arc<AtomicUsize>) {
    let repo = Arc::new(FakeRepo {
        archived,
        deleted,
        archive_calls: AtomicUsize::new(0),
        delete_calls: AtomicUsize::new(0),
    });
    let after_change = Arc::new(AtomicUsize::new(0));
    let repo_cb = repo.clone();
    let ac = after_change.clone();
    let scheduler = TaskAutoArchiveScheduler::new(
        AutoArchiveCallbacks {
            read_policy: Box::new(move || Ok(policy.clone())),
            repository: Box::new(move || repo_cb.clone()),
            after_change: Box::new(move || {
                ac.fetch_add(1, Ordering::SeqCst);
            }),
        },
        None,
    );
    (scheduler, repo, after_change)
}

#[test]
fn rescan_keys_match_the_four_settings() {
    assert!(should_rescan_task_auto_archive(&["taskAutoArchiveEnabled"]));
    assert!(should_rescan_task_auto_archive(&["x", "taskAutoDeleteAfterDays"]));
    assert!(should_rescan_task_auto_archive(&["taskAutoDeleteEnabled", "taskAutoArchiveOlderThanDays"]));
    assert!(!should_rescan_task_auto_archive(&["taskAutoDeleteAfterDayss"]));
    assert!(!should_rescan_task_auto_archive(&["theme"]));
}

#[test]
fn no_policy_scans_nothing_and_never_broadcasts() {
    let (s, repo, ac) = harness(None, vec![task("a")], vec![]);
    let out = s.scan().unwrap();
    assert!(out.is_empty());
    assert_eq!(repo.archive_calls.load(Ordering::SeqCst), 0);
    assert_eq!(ac.load(Ordering::SeqCst), 0);
}

#[test]
fn archives_and_broadcasts_only_on_change() {
    let policy = Some(AutoArchiveInput { cutoff: 1, active_tasks: vec![], delete_cutoff: None });
    let (s, repo, ac) = harness(policy, vec![task("a"), task("b")], vec![]);
    let out = s.scan().unwrap();
    assert_eq!(out.len(), 2);
    assert_eq!(ac.load(Ordering::SeqCst), 1);
    // No deleteCutoff ("never"): no delete call even though archiving ran.
    assert_eq!(repo.delete_calls.load(Ordering::SeqCst), 0);
}

#[test]
fn delete_cutoff_calls_delete_and_broadcasts_on_delete_only() {
    let policy = Some(AutoArchiveInput { cutoff: 1, active_tasks: vec![], delete_cutoff: Some(2) });
    // Delete-only change still broadcasts (deleted tasks vanish from readTree too).
    let (s, _, ac) = harness(policy.clone(), vec![], vec![task("old")]);
    let out = s.scan().unwrap();
    assert!(out.is_empty()); // scan returns the archived list, not deleted
    assert_eq!(ac.load(Ordering::SeqCst), 1);

    // No changes at all -> no broadcast.
    let (s2, repo2, ac2) = harness(policy, vec![], vec![]);
    s2.scan().unwrap();
    assert_eq!(repo2.delete_calls.load(Ordering::SeqCst), 1);
    assert_eq!(ac2.load(Ordering::SeqCst), 0);
}

#[test]
fn concurrent_scans_coalesce_into_one_followup() {
    let policy = Some(AutoArchiveInput { cutoff: 1, active_tasks: vec![], delete_cutoff: None });
    let gate = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
    let gate2 = gate.clone();
    let scans = Arc::new(AtomicUsize::new(0));
    let scans2 = scans.clone();
    let scheduler = TaskAutoArchiveScheduler::new(
        AutoArchiveCallbacks {
            read_policy: Box::new(move || {
                scans2.fetch_add(1, Ordering::SeqCst);
                // Block every scan until the gate opens.
                let (lock, cond) = &*gate2;
                let mut open = lock.lock().unwrap();
                while !*open {
                    open = cond.wait(open).unwrap();
                }
                Ok(policy.clone())
            }),
            repository: Box::new(|| {
                Arc::new(FakeRepo { archived: vec![], deleted: vec![], archive_calls: AtomicUsize::new(0), delete_calls: AtomicUsize::new(0) })
            }),
            after_change: Box::new(|| {}),
        },
        None,
    );
    let s1 = scheduler.clone();
    let t1 = std::thread::spawn(move || s1.scan().unwrap());
    // Let the first scan start and block inside readPolicy.
    std::thread::sleep(std::time::Duration::from_millis(50));
    let s2 = scheduler.clone();
    let s3 = scheduler.clone();
    let t2 = std::thread::spawn(move || s2.scan().unwrap());
    let s3t = std::thread::spawn(move || s3.scan().unwrap());
    std::thread::sleep(std::time::Duration::from_millis(50));
    // Open the gate: scan 1 finishes; the two queued callers share one follow-up scan.
    *gate.0.lock().unwrap() = true;
    gate.1.notify_all();
    t1.join().unwrap();
    t2.join().unwrap();
    s3t.join().unwrap();
    assert_eq!(scans.load(Ordering::SeqCst), 2, "one running scan + one coalesced follow-up");
}

#[test]
fn dispose_stops_scans() {
    let (s, repo, _) = harness(None, vec![task("a")], vec![]);
    s.dispose();
    assert!(s.scan().unwrap().is_empty());
    assert_eq!(repo.archive_calls.load(Ordering::SeqCst), 0);
    assert!(s.is_disposed());
}
