//! POSIX/Linux port of the original process/{processTreeSnapshot,
//! processTreeOwnership,processTreeTerminator,processTreeWaiter}.ts:
//! identity-verified process-tree termination (SIGTERM, then SIGKILL after
//! force_after_ms) for detached agent command trees.
//!
//! Android adaptation: the process table is read from /proc directly
//! instead of `ps -eo` + /proc refinement. The original's Linux path
//! refines every ps row into `linux-ticks:<starttime>` identity via
//! /proc/<pid>/stat; reading /proc once yields the same identities with
//! no subprocess (toybox ps is not guaranteed on-device).
//!
//! Windows-only files (windowsProcessListAsync, windowsTaskkillRunner)
//! and the async snapshot variants (Windows-only divergences; POSIX
//! delegates to the sync path) are intentionally not ported.

use std::collections::{HashMap, HashSet};
use std::process::Command;
use std::time::Duration;

use crate::bash::shell_path;

/// Original DEFAULT_FORCE_AFTER_MS / DEFAULT_WAIT_AFTER_FORCE_MS.
pub const DEFAULT_FORCE_AFTER_MS: u64 = 2_000;
pub const DEFAULT_WAIT_AFTER_FORCE_MS: u64 = 250;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessIdentity {
    pub pid: u32,
    pub parent_pid: u32,
    pub process_group_id: Option<u32>,
    /// `linux-ticks:<starttime>` — /proc/<pid>/stat field 22.
    pub start_time: String,
}

#[derive(Debug, Clone)]
pub struct ProcessTreeSnapshot {
    pub root_pid: u32,
    pub descendant_pids: Vec<u32>,
    pub identities: Vec<ProcessIdentity>,
}

#[derive(Debug, Clone, Default)]
pub struct OwnershipResolution {
    pub child_still_owned: bool,
    pub current: Vec<ProcessIdentity>,
    pub known: Vec<ProcessIdentity>,
}

#[derive(Debug, Clone, Copy)]
pub struct TerminateOptions {
    pub force_after_ms: u64,
    pub wait_after_force_ms: u64,
}

impl Default for TerminateOptions {
    fn default() -> Self {
        Self {
            force_after_ms: DEFAULT_FORCE_AFTER_MS,
            wait_after_force_ms: DEFAULT_WAIT_AFTER_FORCE_MS,
        }
    }
}

/// /proc/<pid>/stat: comm is parenthesized and may contain spaces or
/// parens; split after the LAST ')'. Fields after it: state(3) ppid(4)
/// pgrp(5) ... starttime(22) -> indexes 0,1,2,...,19.
pub fn parse_proc_stat(content: &str) -> Option<(u32, u32, u32, u64)> {
    let open = content.find('(')?;
    let close = content.rfind(')')?;
    if close < open {
        return None;
    }
    let pid: u32 = content[..open].trim().parse().ok()?;
    let rest: Vec<&str> = content[close + 2..].split_whitespace().collect();
    let parent_pid: u32 = rest.get(1)?.parse().ok()?;
    let pgrp: u32 = rest.get(2)?.parse().ok()?;
    let start_ticks: u64 = rest.get(19)?.parse().ok()?;
    Some((pid, parent_pid, pgrp, start_ticks))
}

fn identity_for(pid: u32) -> Option<ProcessIdentity> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let (pid, parent_pid, pgrp, ticks) = parse_proc_stat(&stat)?;
    Some(ProcessIdentity {
        pid,
        parent_pid,
        process_group_id: Some(pgrp),
        start_time: format!("linux-ticks:{ticks}"),
    })
}

/// The full process table. Unreadable entries (races, other users) are
/// skipped, matching the original's filter-on-refine behavior.
pub fn read_process_table() -> Vec<ProcessIdentity> {
    let mut out = vec![];
    let Ok(entries) = std::fs::read_dir("/proc") else { return out };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if !name.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let Ok(pid) = name.parse::<u32>() else { continue };
        if let Some(identity) = identity_for(pid) {
            out.push(identity);
        }
    }
    out
}

/// process.kill(pid, 0) parity: a zombie still exists until reaped.
pub fn is_pid_alive(pid: u32) -> bool {
    std::path::Path::new(&format!("/proc/{pid}")).exists()
}

/// A zombie has already exited; its reaping is owned by its parent.
/// The wait loop observes exit, not reap — waitForProcessExit parity.
fn is_pid_running(pid: u32) -> bool {
    match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        Err(_) => false,
        Ok(stat) => !stat.rfind(')').is_some_and(|i| stat[i + 2..].starts_with("Z ")),
    }
}

pub fn collect_descendants(root_pid: u32, table: &[ProcessIdentity]) -> Vec<ProcessIdentity> {
    let mut children_of: HashMap<u32, Vec<&ProcessIdentity>> = HashMap::new();
    for identity in table {
        children_of.entry(identity.parent_pid).or_default().push(identity);
    }
    let mut out = vec![];
    let mut seen: HashSet<u32> = [root_pid].into_iter().collect();
    let mut stack = vec![root_pid];
    while let Some(pid) = stack.pop() {
        for child in children_of.get(&pid).cloned().unwrap_or_default() {
            if seen.insert(child.pid) {
                out.push(child.clone());
                stack.push(child.pid);
            }
        }
    }
    out
}

/// captureProcessTreeSnapshot: no verified root identity, no snapshot —
/// a bare pid must never anchor ownership after PID reuse.
pub fn capture_process_tree_snapshot(root_pid: u32) -> Option<ProcessTreeSnapshot> {
    let table = read_process_table();
    let root = table.iter().find(|i| i.pid == root_pid)?.clone();
    let mut by_pid: HashMap<u32, ProcessIdentity> = HashMap::new();
    by_pid.insert(root.pid, root.clone());
    for d in collect_descendants(root_pid, &table) {
        by_pid.insert(d.pid, d);
    }
    // A detached root (PGID == root pid) keeps its group after reparenting;
    // merge group members the PPID chain can no longer reach.
    if root.process_group_id == Some(root_pid) {
        for i in &table {
            if i.process_group_id == Some(root_pid) {
                by_pid.entry(i.pid).or_insert_with(|| i.clone());
            }
        }
    }
    let identities: Vec<ProcessIdentity> = by_pid.into_values().collect();
    let descendant_pids = identities
        .iter()
        .filter(|i| i.pid != root_pid)
        .map(|i| i.pid)
        .collect();
    Some(ProcessTreeSnapshot { root_pid, descendant_pids, identities })
}

/// captureProcessGroupSnapshot: cleanup-boundary lookup by owned PGID.
pub fn capture_process_group_snapshot(pgid: u32) -> Option<ProcessTreeSnapshot> {
    let identities: Vec<ProcessIdentity> = read_process_table()
        .into_iter()
        .filter(|i| i.process_group_id == Some(pgid))
        .collect();
    if identities.is_empty() {
        return None;
    }
    let descendant_pids = identities
        .iter()
        .filter(|i| i.pid != pgid)
        .map(|i| i.pid)
        .collect();
    Some(ProcessTreeSnapshot { root_pid: pgid, descendant_pids, identities })
}

/// filterCurrentProcessIdentities: only identities whose start ticks and
/// PGID still match survive — a reused PID is never signaled.
pub fn filter_current_identities(known: &[ProcessIdentity]) -> Vec<ProcessIdentity> {
    if known.is_empty() {
        return vec![];
    }
    let tracked: HashSet<u32> = known.iter().map(|i| i.pid).collect();
    let current: HashMap<u32, ProcessIdentity> = read_process_table()
        .into_iter()
        .filter(|i| tracked.contains(&i.pid))
        .map(|i| (i.pid, i))
        .collect();
    known
        .iter()
        .filter(|i| {
            current.get(&i.pid).is_some_and(|c| {
                c.start_time == i.start_time
                    && (i.process_group_id.is_none()
                        || c.process_group_id == i.process_group_id)
            })
        })
        .cloned()
        .collect()
}

/// resolveCurrentOwnedIdentities. `root_exited` stands in for the Node
/// ChildProcess exit observation; the caller passes its own liveness fact.
pub fn resolve_current_owned_identities(
    root_pid: u32,
    root_exited: bool,
    known: &[ProcessIdentity],
    allow_root_discovery: bool,
) -> OwnershipResolution {
    let known_root = known.iter().find(|i| i.pid == root_pid).cloned();
    if root_exited {
        return OwnershipResolution {
            child_still_owned: false,
            current: filter_current_identities(known),
            known: known.to_vec(),
        };
    }
    if let Some(root) = &known_root {
        if filter_current_identities(std::slice::from_ref(root)).len() != 1 {
            return OwnershipResolution {
                child_still_owned: false,
                current: filter_current_identities(known),
                known: known.to_vec(),
            };
        }
    }
    if known_root.is_none() && !allow_root_discovery {
        // Fail closed: a force pass must never re-anchor on a bare pid.
        return OwnershipResolution::default();
    }
    let fresh = capture_process_tree_snapshot(root_pid).map(|s| s.identities).unwrap_or_default();
    let fresh_root = fresh.iter().find(|i| i.pid == root_pid).cloned();
    if known_root.is_none() && fresh_root.is_none() {
        return OwnershipResolution::default();
    }
    if let (Some(k), Some(f)) = (&known_root, &fresh_root) {
        if k != f {
            return OwnershipResolution {
                child_still_owned: false,
                current: filter_current_identities(known),
                known: known.to_vec(),
            };
        }
    }
    let mut merged: HashMap<u32, ProcessIdentity> = known.iter().map(|i| (i.pid, i.clone())).collect();
    if fresh_root.is_some() {
        for i in fresh {
            merged.insert(i.pid, i);
        }
    }
    let known_merged: Vec<ProcessIdentity> = merged.into_values().collect();
    let current = filter_current_identities(&known_merged);
    OwnershipResolution {
        child_still_owned: current.iter().any(|i| i.pid == root_pid),
        current,
        known: known_merged,
    }
}

/// sh builtin kill (also on Android); -s keeps `-PGID` from being parsed
/// as an option under dash/mksh.
fn signal(target: &str, sig: &str) -> bool {
    Command::new(shell_path())
        .arg("-c")
        .arg(format!("kill -s {sig} -- {target} 2>/dev/null"))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn signal_pid(pid: u32, sig: &str) -> bool {
    signal(&pid.to_string(), sig)
}

fn signal_group(pgid: u32, sig: &str) -> bool {
    signal(&format!("-{pgid}"), sig)
}

fn terminate_with_ownership(root_pid: u32, ownership: &OwnershipResolution) {
    let can_signal_group = ownership.child_still_owned
        || ownership
            .current
            .iter()
            .any(|i| i.process_group_id == Some(root_pid));
    let signaled_group = can_signal_group && signal_group(root_pid, "TERM");
    // Detached descendants outside the root group are signaled by their
    // creation-verified identity only.
    for identity in &ownership.current {
        if identity.pid != root_pid {
            signal_pid(identity.pid, "TERM");
        }
    }
    if !signaled_group && ownership.child_still_owned {
        signal_pid(root_pid, "TERM");
    }
}

fn force_with_known(root_pid: u32, known: &[ProcessIdentity]) -> Vec<ProcessIdentity> {
    let ownership = resolve_current_owned_identities(root_pid, false, known, false);
    let can_signal_group = ownership.child_still_owned
        || ownership
            .current
            .iter()
            .any(|i| i.process_group_id == Some(root_pid));
    if can_signal_group {
        signal_group(root_pid, "KILL");
    }
    for identity in ownership.current.iter().rev() {
        if identity.pid != root_pid {
            signal_pid(identity.pid, "KILL");
        }
    }
    if !can_signal_group && ownership.current.iter().any(|i| i.pid == root_pid) {
        signal_pid(root_pid, "KILL");
    }
    ownership.current
}

/// terminateProcessTree (POSIX): SIGTERM now, SIGKILL after
/// `force_after_ms` on a detached escalation thread. The thread is a
/// plain spawn, not kept alive: same semantics as the original's unref'd
/// force timer.
pub fn terminate_process_tree(root_pid: u32, root_exited: bool, options: TerminateOptions) {
    let ownership = resolve_current_owned_identities(root_pid, root_exited, &[], true);
    terminate_with_ownership(root_pid, &ownership);
    let known = ownership.known;
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(options.force_after_ms));
        force_with_known(root_pid, &known);
    });
}

/// terminateProcessTreeAndWait (POSIX): escalate, then observe the
/// force-verified identities until they exit or the wait budget ends;
/// returns the pids still alive (the original's remainingPids).
pub fn terminate_process_tree_and_wait(
    root_pid: u32,
    root_exited: bool,
    options: TerminateOptions,
) -> Vec<u32> {
    let ownership = resolve_current_owned_identities(root_pid, root_exited, &[], true);
    terminate_with_ownership(root_pid, &ownership);
    let known = ownership.known;
    let force_after = Duration::from_millis(options.force_after_ms);
    std::thread::sleep(force_after);
    let tracked = force_with_known(root_pid, &known);
    let deadline = std::time::Instant::now() + Duration::from_millis(options.wait_after_force_ms);
    loop {
        let remaining: Vec<u32> = tracked
            .iter()
            .filter(|i| is_pid_running(i.pid))
            .map(|i| i.pid)
            .collect();
        if remaining.is_empty() || std::time::Instant::now() >= deadline {
            return remaining;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Stdio;

    #[test]
    fn proc_stat_parses_tricky_comm() {
        let (pid, ppid, pgrp, ticks) =
            parse_proc_stat("1234 (my (weird) proc) S 1000 1234 1234 0 -1 4194304 100 0 0 0 5 2 0 0 20 0 1 0 987654321 1000000 50").unwrap();
        assert_eq!((pid, ppid, pgrp, ticks), (1234, 1000, 1234, 987654321));
    }

    #[test]
    fn descendants_follow_the_ppid_chain() {
        let table = vec![
            ProcessIdentity { pid: 1, parent_pid: 0, process_group_id: Some(1), start_time: "a".into() },
            ProcessIdentity { pid: 2, parent_pid: 1, process_group_id: Some(1), start_time: "b".into() },
            ProcessIdentity { pid: 3, parent_pid: 2, process_group_id: Some(3), start_time: "c".into() },
            ProcessIdentity { pid: 4, parent_pid: 9, process_group_id: Some(9), start_time: "d".into() },
        ];
        let d = collect_descendants(1, &table);
        assert_eq!(d.iter().map(|i| i.pid).collect::<Vec<_>>(), vec![2, 3]);
    }

    #[test]
    fn stale_identities_are_filtered() {
        let me = std::process::id();
        let real = identity_for(me).unwrap();
        let mut stale = real.clone();
        stale.start_time = "linux-ticks:1".into();
        assert_eq!(filter_current_identities(&[stale]), vec![]);
        assert_eq!(filter_current_identities(&[real.clone()]), vec![real]);
    }

    fn spawn_detached(script: &str) -> (u32, std::process::Child) {
        let mut c = Command::new(shell_path());
        c.arg("-c").arg(script)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            c.process_group(0);
        }
        let child = c.spawn().unwrap();
        (child.id(), child)
    }

    /// Dead or reaped: absent from /proc, or a zombie whose reaping is
    /// owned by someone else (a reparented orphan's zombies are init's).
    fn gone(pid: u32) -> bool {
        match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
            Err(_) => true,
            Ok(stat) => stat.rfind(')').is_some_and(|i| stat[i + 2..].starts_with("Z ")),
        }
    }

    #[test]
    fn terminate_and_wait_kills_group_and_escapees() {
        // A detached tree with a setsid escapee outside the root's group.
        let (root, mut child) = spawn_detached("setsid sleep 30 & sleep 30");
        let snapshot = capture_process_tree_snapshot(root).expect("snapshot");
        let escapee = snapshot
            .identities
            .iter()
            .find(|i| i.pid != root && i.process_group_id != Some(root))
            .map(|i| i.pid);
        let tracked: Vec<u32> = snapshot.identities.iter().map(|i| i.pid).collect();
        terminate_process_tree_and_wait(
            root,
            false,
            TerminateOptions { force_after_ms: 100, wait_after_force_ms: 2_000 },
        );
        let _ = child.wait(); // reap the root; orphan zombies are init's
        for pid in tracked {
            assert!(gone(pid), "pid {pid} still running");
        }
        if let Some(escapee) = escapee {
            assert!(gone(escapee), "setsid escapee survived");
        }
    }

    #[test]
    fn terminate_and_wait_reaped_single_process_reports_empty() {
        let (root, mut child) = spawn_detached("sleep 30");
        let remaining = terminate_process_tree_and_wait(
            root,
            false,
            TerminateOptions { force_after_ms: 100, wait_after_force_ms: 500 },
        );
        let _ = child.wait();
        assert!(remaining.is_empty(), "remaining: {remaining:?}");
        assert!(!is_pid_alive(root));
    }

    #[test]
    fn dead_root_without_known_identities_is_a_noop() {
        let remaining = terminate_process_tree_and_wait(
            999_999,
            true,
            TerminateOptions { force_after_ms: 10, wait_after_force_ms: 10 },
        );
        assert!(remaining.is_empty(), "remaining: {remaining:?}");
    }
}
