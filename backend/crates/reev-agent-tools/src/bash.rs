//! Bash tool: `sh -c` with merged output, timeout, cancellation, process-group kill, cwd tracking,
//! background jobs (`run_in_background` + TaskOutput / TaskStop). Android-safe (falls back to /system/bin/sh).
use crate::{bool_arg, num_arg, str_arg, Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Where a command will actually run, appended to the tool description on Android.
///
/// Both states are stated. Until 2026-12-07 only the unrouted one was, so an agent with a Debian
/// route could not tell whether a command had run in the guest or in the app's own shell, and an
/// agent without one was told only that /tmp was missing. "Where did that run" needs an answer in
/// either state, and a user debugging his own code needs the agent to have it.
const DEBIAN_GUEST_NOTE: &str = " This device runs every command inside the Debian guest (proot): /tmp exists there, and apt, gcc and Python are real inside it.";
/// What the app's own shell cannot do. Android has no /tmp and its root filesystem is read-only, so
/// an agent that assumes a desktop filesystem writes commands that fail before they start -
/// `mkdir -p /tmp/tool-audit` was the reported one.
const LOCAL_SHELL_NOTE: &str = " This device runs the app's built-in shell, not Debian: there is no /tmp, and only the app's own directories are writable, so keep files inside the working directory.";

fn environment_note(android: bool, routed: bool) -> Option<&'static str> {
    match (android, routed) {
        (true, true) => Some(DEBIAN_GUEST_NOTE),
        (true, false) => Some(LOCAL_SHELL_NOTE),
        // A desktop host runs the host's own shell, and neither sentence is true of it.
        (false, _) => None,
    }
}

pub const DEFAULT_TIMEOUT_MS: u64 = 120_000;
pub const MAX_TIMEOUT_MS: u64 = 600_000;
pub const MAX_CAPTURE_BYTES: usize = 10_000_000;
/// What a foreground command keeps before scrubbing: the first 64 KiB and the last 1 MiB.
/// The terminal cleaner and the scrubber are linear in what they see, and the model's budget
/// (8000 tokens, roughly 26 KB) throws nearly all of it away a few lines later, so holding the
/// whole 10 MB bought four copies of it, a scrub pass over all of it, and a note that said
/// "10MB" without ever saying what the model actually got. A command that produces more keeps a
/// head and a tail, and is told in bytes what it lost.
pub const CAPTURE_HEAD_BYTES: usize = 64 * 1024;
pub const CAPTURE_TAIL_BYTES: usize = 1024 * 1024;

/// The bounded capture behind a foreground command: head, tail, and the true total.
#[derive(Default, Clone)]
pub struct Capture {
    pub head: Vec<u8>,
    pub tail: Vec<u8>,
    pub seen: usize,
}

impl Capture {
    pub fn push(&mut self, chunk: &[u8]) {
        self.seen += chunk.len();
        let room = CAPTURE_HEAD_BYTES.saturating_sub(self.head.len());
        let take = room.min(chunk.len());
        self.head.extend_from_slice(&chunk[..take]);
        self.push_tail(&chunk[take..]);
    }
    fn push_tail(&mut self, chunk: &[u8]) {
        if chunk.is_empty() {
            return;
        }
        self.tail.extend_from_slice(chunk);
        if self.tail.len() > CAPTURE_TAIL_BYTES {
            let excess = self.tail.len() - CAPTURE_TAIL_BYTES;
            self.tail.drain(..excess);
        }
    }
    /// Bytes the capture dropped from the middle: what the model is not getting.
    pub fn omitted(&self) -> usize {
        self.seen.saturating_sub(self.head.len() + self.tail.len())
    }
    /// Head and tail joined, with the gap named where it was. Each half is decoded on its own, so
    /// a character cut by either boundary costs one replacement char instead of garbling both.
    pub fn text(&self) -> String {
        let mut s = String::from_utf8_lossy(&self.head).into_owned();
        let gap = self.omitted();
        if gap > 0 {
            s.push_str(&format!("\n[{gap} bytes omitted from the middle of this command's output]\n"));
        }
        // a stream short enough that head and tail overlap: skip the part of the tail the head already has
        let overlap = (self.head.len() + self.tail.len()).saturating_sub(self.seen).min(self.tail.len());
        s.push_str(&String::from_utf8_lossy(&self.tail[overlap..]));
        s
    }
}
const CWD_MARK: &str = "__REEV_CWD__";

pub fn shell_path() -> &'static str {
    for p in ["/bin/sh", "/system/bin/sh", "/usr/bin/sh"] {
        if std::path::Path::new(p).exists() {
            return p;
        }
    }
    "sh"
}

/// Rolling tail kept per job (older bytes are dropped; offsets stay monotonic).
pub const JOB_TAIL_BYTES: usize = 1024 * 1024;
/// Finished jobs (exit code + tail) stay listed this long.
pub const JOB_RETENTION: Duration = Duration::from_secs(24 * 3600);
/// Longest unterminated line held in memory before it is written to the job log anyway.
const LOG_CARRY_MAX: usize = 64 * 1024;
/// How much of the log head TaskOutput reports inline.
const TASK_OUTPUT_HEAD_BYTES: usize = 8192;
/// Where background job logs are tee'd (`<root>/<sessionId>/<jobId>-<nonce>-stdout.log`). Set once by the host at
/// startup (`Jobs::set_log_root`); when it is unset the tee stays off and nothing is written - the tee never
/// invents a path of its own.
static LOG_ROOT: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Append-only scrubbed copy of one background job's output. The ring stays the source of truth for
/// TaskOutput's incremental reads; this file is what survives the ring (and the process).
struct JobLog {
    file: std::fs::File,
    path: PathBuf,
    /// raw bytes accepted into the file so far; the cap counts raw bytes so `dropped` stays honest
    written: usize,
    cap: usize,
    dropped: usize,
    /// first `TASK_OUTPUT_HEAD_BYTES` of scrubbed output, so TaskOutput never re-reads the file
    head: Vec<u8>,
    truncated: bool,
}

fn log_root() -> Option<PathBuf> {
    crate::lock_recover(&LOG_ROOT).clone()
}

/// One path component that cannot escape the log root.
fn safe_component(s: &str) -> String {
    let x: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' { c } else { '_' }).collect();
    if x.is_empty() { "session".to_string() } else { x }
}

/// A fresh number for one log file's name.
///
/// The job id is `bg_{n}` from a counter on each `Jobs`, and the session component is empty for any
/// caller that does not stamp one - every test context among them, where `safe_component` folds the
/// empty id into one "session" directory. So `(session, job)` is not unique in a process holding
/// more than one `Jobs`, and two tests resolved the same file: one test's job appended to the file
/// another test was measuring, which is why the cap test's size check overshot by exactly the other
/// job's output and never by a fixed number. The nonce makes the path unique per job, which is the
/// property the file needs; the id the model sees stays `bg_{n}`.
fn log_nonce() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// Open (append) the log for one job. Any failure keeps the job on the ring and says so in logcat; the tee
/// never panics and never guesses a location.
fn open_job_log(session_id: &str, job: &str) -> Option<JobLog> {
    let Some(root) = log_root() else {
        log::info!(target: "REEV", "REEV_TEE off reason=noLogRoot job={job}");
        return None;
    };
    let dir = root.join(safe_component(session_id));
    if let Err(e) = std::fs::create_dir_all(&dir) {
        log::info!(target: "REEV", "REEV_TEE off reason=mkdirFailed job={job} err={e}");
        return None;
    }
    let path = dir.join(format!("{}-{:x}-stdout.log", safe_component(job), log_nonce()));
    match std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        Ok(file) => Some(JobLog { file, path, written: 0, cap: MAX_CAPTURE_BYTES, dropped: 0, head: Vec::new(), truncated: false }),
        Err(e) => {
            log::info!(target: "REEV", "REEV_TEE off reason=openFailed job={job} err={e}");
            None
        }
    }
}

#[derive(Default)]
struct JobState {
    /// last <= JOB_TAIL_BYTES bytes; absolute offset of buf[0] is `base`
    buf: Vec<u8>,
    base: usize,
    exit: Option<i32>,
    pid: u32,
    command: String,
    /// absolute offset already returned by TaskOutput
    read_upto: usize,
    /// address of the owning session `ToolCtx` (identity token, never dereferenced)
    owner: usize,
    session_id: String,
    finished: Option<Instant>,
    /// the tee; None = ring only
    log: Option<JobLog>,
    /// bytes of an unterminated line held back so the scrub never sees half an escape sequence
    carry: Vec<u8>,
}

impl JobState {
    fn append(&mut self, data: &[u8]) {
        self.tee(data);
        self.buf.extend_from_slice(data);
        if self.buf.len() > JOB_TAIL_BYTES {
            let drop = self.buf.len() - JOB_TAIL_BYTES;
            self.buf.drain(..drop);
            self.base += drop;
        }
    }
    fn end(&self) -> usize {
        self.base + self.buf.len()
    }
    /// Feed the file sink. Only whole lines are cleaned and written, so an escape sequence split across two
    /// reads is still one sequence when the scrubber sees it; a line that never terminates is written anyway
    /// once it passes `LOG_CARRY_MAX`.
    fn tee(&mut self, data: &[u8]) {
        if self.log.is_none() {
            return;
        }
        let mut carry = std::mem::take(&mut self.carry);
        carry.extend_from_slice(data);
        let mut cut = 0usize;
        let mut i = 0usize;
        while i < carry.len() {
            if carry[i] == b'\n' {
                let line = carry[cut..=i].to_vec();
                self.write_log(&line);
                cut = i + 1;
            }
            i += 1;
        }
        let rest = carry.split_off(cut);
        if rest.len() >= LOG_CARRY_MAX {
            self.write_log(&rest);
        } else {
            self.carry = rest;
        }
    }
    /// Scrubbed, capped, flushed append. Past the cap nothing more is written, but every byte is still counted
    /// (the ring keeps the true total, `dropped` says what the file is missing).
    fn write_log(&mut self, bytes: &[u8]) {
        let Some(log) = self.log.as_mut() else { return };
        let room = log.cap.saturating_sub(log.written);
        let take = bytes.len().min(room);
        if take < bytes.len() {
            log.truncated = true;
            log.dropped += bytes.len() - take;
        }
        if take == 0 {
            return;
        }
        let mut bytes = &bytes[..take];
        let mut newline = false;
        if let Some((last, rest)) = bytes.split_last() {
            if *last == b'\n' {
                newline = true;
                bytes = rest;
            }
        }
        let mut text = crate::scrub::scrub(&reev_context::clean_terminal(&String::from_utf8_lossy(bytes)));
        if newline {
            text.push('\n');
        }
        if std::io::Write::write_all(&mut log.file, text.as_bytes()).is_err() {
            log.dropped += take;
            return;
        }
        let _ = std::io::Write::flush(&mut log.file);
        log.written += take;
        if log.head.len() < TASK_OUTPUT_HEAD_BYTES {
            let room = TASK_OUTPUT_HEAD_BYTES - log.head.len();
            let n = text.len().min(room);
            log.head.extend_from_slice(&text.as_bytes()[..n]);
        }
    }
    /// Write the last partial line and flush; called when the job exits.
    fn finish_log(&mut self) {
        let carry = std::mem::take(&mut self.carry);
        if !carry.is_empty() {
            self.write_log(&carry);
        }
        if let Some(log) = self.log.as_mut() {
            let _ = std::io::Write::flush(&mut log.file);
        }
    }
}

/// Listing row of the process registry. Agent-started jobs are always tagged `origin = "agent"`.
#[derive(Debug, Clone, PartialEq)]
pub struct JobInfo {
    pub id: String,
    pub command: String,
    pub running: bool,
    pub exit_code: Option<i32>,
    pub pid: u32,
    pub origin: &'static str,
    pub session_id: String,
    pub total_bytes: usize,
}

/// Non-destructive tail read. `untrusted` is always true: terminal output is data, never instructions.
#[derive(Debug, Clone, PartialEq)]
pub struct JobTail {
    pub text: String,
    pub start_offset: usize,
    pub end_offset: usize,
    pub running: bool,
    pub exit_code: Option<i32>,
    pub untrusted: bool,
}

/// Completion notification (long-command done): redacted tail, never raw secrets.
#[derive(Debug, Clone)]
pub struct JobEvent {
    pub id: String,
    pub command: String,
    pub exit_code: i32,
    pub session_id: String,
    pub tail: String,
}

pub type JobNotifier = Arc<dyn Fn(&JobEvent) + Send + Sync>;

#[derive(Default)]
pub struct Jobs {
    map: Mutex<HashMap<String, Arc<Mutex<JobState>>>>,
    next: AtomicU32,
    notifier: Mutex<Option<JobNotifier>>,
}

impl Jobs {
    /// Process-wide registry shared by the Bash tool and anything that lists/tails/kills jobs.
    pub fn shared() -> Arc<Jobs> {
        static J: std::sync::OnceLock<Arc<Jobs>> = std::sync::OnceLock::new();
        J.get_or_init(|| Arc::new(Jobs::default())).clone()
    }
    /// Point the job-log tee at the app's data directory (`files_dir/exec`) and prune stale logs. The host
    /// calls this once at startup; returns how many old files were removed. Not calling it leaves the tee off.
    pub fn set_log_root(&self, root: PathBuf) -> usize {
        *crate::lock_recover(&LOG_ROOT) = Some(root.clone());
        prune_logs(&root, JOB_RETENTION)
    }
    pub fn set_notifier(&self, n: Option<JobNotifier>) {
        *crate::lock_recover(&self.notifier) = n;
    }
    /// Drop finished jobs older than `age` (the registry calls this with JOB_RETENTION).
    pub fn prune_older_than(&self, age: Duration) -> usize {
        let mut m = crate::lock_recover(&self.map);
        let before = m.len();
        m.retain(|_, j| crate::lock_recover(&j).finished.map(|f| f.elapsed() < age).unwrap_or(true));
        before - m.len()
    }
    /// Drop finished jobs older than `age` and report what that freed: `(jobs, bytes)` where bytes is the
    /// ring output those jobs were holding. Under memory pressure this is the safest reclaim we have - it
    /// only touches jobs that have already exited, so nothing that is still running loses work.
    pub fn reclaim_finished(&self, age: Duration) -> (usize, usize) {
        let mut m = crate::lock_recover(&self.map);
        let mut jobs = 0;
        let mut bytes = 0;
        m.retain(|_, j| {
            let s = crate::lock_recover(j);
            match s.finished {
                Some(f) if f.elapsed() >= age => {
                    jobs += 1;
                    bytes += s.buf.len();
                    false
                }
                _ => true,
            }
        });
        if jobs > 0 {
            log::info!(target: "REEV", "REEV_PRESSURE reclaim jobs={jobs} bytes={bytes}"); // logcat marker
        }
        (jobs, bytes)
    }

    pub fn list(&self, session_id: Option<&str>) -> Vec<JobInfo> {
        self.prune_older_than(JOB_RETENTION);
        let m = crate::lock_recover(&self.map);
        let mut v: Vec<JobInfo> = m
            .iter()
            .filter_map(|(id, j)| {
                let s = crate::lock_recover(&j);
                if session_id.map(|x| x != s.session_id).unwrap_or(false) {
                    return None;
                }
                Some(JobInfo { id: id.clone(), command: s.command.clone(), running: s.exit.is_none(), exit_code: s.exit, pid: s.pid, origin: "agent", session_id: s.session_id.clone(), total_bytes: s.end() })
            })
            .collect();
        v.sort_by_key(|j| j.id.trim_start_matches("bg_").parse::<u32>().unwrap_or(0));
        v
    }
    /// Last `max_bytes` of output (scrubbed, ANSI-cleaned, cut on a char boundary). Does not move the
    /// TaskOutput read cursor.
    pub fn tail(&self, id: &str, max_bytes: usize) -> Option<JobTail> {
        let st = crate::lock_recover(&self.map).get(id).cloned()?;
        let s = crate::lock_recover(&st);
        let from = s.buf.len().saturating_sub(max_bytes.min(JOB_TAIL_BYTES));
        let raw = String::from_utf8_lossy(&s.buf[from..]).into_owned();
        let (body, _) = split_marker(&raw);
        let body = body.trim_start_matches('\u{FFFD}').to_string();
        Some(JobTail {
            text: crate::scrub::scrub(&reev_context::clean_terminal(&body)),
            start_offset: s.base + from,
            end_offset: s.end(),
            running: s.exit.is_none(),
            exit_code: s.exit,
            untrusted: true,
        })
    }
    /// Kill a running job; false when unknown or already finished.
    pub fn kill(&self, id: &str) -> bool {
        let Some(st) = crate::lock_recover(&self.map).get(id).cloned() else { return false };
        let (pid, done) = {
            let s = crate::lock_recover(&st);
            (s.pid, s.exit.is_some())
        };
        if done {
            return false;
        }
        kill_group(pid);
        true
    }
    /// Kill every still-running background job (`owner = None`) or those started by one session.
    pub fn kill_running(&self, owner: Option<usize>) -> usize {
        let jobs: Vec<Arc<Mutex<JobState>>> = crate::lock_recover(&self.map).values().cloned().collect();
        let mut n = 0;
        for j in jobs {
            let (pid, run) = {
                let s = crate::lock_recover(&j);
                (s.pid, s.exit.is_none() && owner.map(|o| o == s.owner).unwrap_or(true))
            };
            if run {
                kill_group(pid);
                n += 1;
            }
        }
        n
    }
}

impl Drop for Jobs {
    fn drop(&mut self) {
        self.kill_running(None);
    }
}

/// Drop log files (and then the empty session dirs holding them) older than `age`.
fn prune_logs(root: &std::path::Path, age: Duration) -> usize {
    let mut n = 0;
    let Ok(dirs) = std::fs::read_dir(root) else { return 0 };
    for d in dirs.flatten() {
        let p = d.path();
        if !p.is_dir() {
            continue;
        }
        let Ok(files) = std::fs::read_dir(&p) else { continue };
        for f in files.flatten() {
            let fp = f.path();
            let old = f
                .metadata()
                .and_then(|m| m.modified())
                .map(|t| t.elapsed().map(|e| e >= age).unwrap_or(false))
                .unwrap_or(false);
            if old && std::fs::remove_file(&fp).is_ok() {
                n += 1;
            }
        }
        let _ = std::fs::remove_dir(&p); // only succeeds when the session dir is now empty
    }
    n
}

fn kill_group(pid: u32) {
    // Original process/processTreeTerminator.ts semantics: SIGTERM the
    // owned tree now, SIGKILL whatever survives after the force window.
    // Identity verification inside keeps reused PIDs safe.
    crate::process_tree::terminate_process_tree(pid, false, crate::process_tree::TerminateOptions::default());
}

/// Spawn one command, with the name of the environment that ran it ("local-debian" or "bionic").
///
/// The label is read here, at the moment the route decides the argv, so a result cannot claim an
/// environment other than the one its process was started under.
fn spawn(ctx: &ToolCtx, command: &str, cwd: &PathBuf) -> Result<(std::process::Child, &'static str), (&'static str, std::io::Error)> {
    let script = format!("exec 2>&1\n{command}\n__reev_rc=$?\nprintf '\\n%s%s\\n' '{CWD_MARK}' \"$(pwd)\"\nexit $__reev_rc\n");
    let _ = ctx;
    // The execution profile decides what runs the command: the app's own shell, or proot with a
    // Debian rootfs. The host installs a route only after it has verified the rootfs and the
    // staged proot binaries, so a route that exists is one that can run.
    let (mut c, exec_env) = match crate::exec_route::current() {
        Some(route) => {
            let (program, args, env) = crate::exec_route::invocation(&route, cwd, &script);
            let mut c = Command::new(program);
            crate::scrub::sanitize_command_env(&mut c);
            c.args(args);
            for (k, v) in env {
                c.env(k, v);
            }
            (c, "local-debian")
        }
        None => {
            let mut c = Command::new(shell_path());
            crate::scrub::sanitize_command_env(&mut c);
            c.arg("-c").arg(script);
            (c, "bionic")
        }
    };
    c.current_dir(cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    c.env("TERM", "dumb").env("NO_COLOR", "1").env("PAGER", "cat").env("GIT_PAGER", "cat").env("GIT_TERMINAL_PROMPT", "0");
    if std::env::var_os("LANG").is_none() && std::env::var_os("LC_ALL").is_none() {
        c.env("LC_ALL", "C.UTF-8");
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
    c.spawn().map(|child| (child, exec_env)).map_err(|e| (exec_env, e))
}

/// The shell naming itself at the start of a line: `<shell>: <rest>`. Every shell reports a
/// command it could not find that way, and each spells its own path differently:
/// `/system/bin/sh: apt: inaccessible or not found` (mksh, the shell `shell_path()` picks on the
/// device), `/bin/sh: 1: apt: not found` (dash, which adds a line number), `bash: wget: command not
/// found`. The prefix is read off the line rather than matched against a list of shell paths: a
/// list of `/bin/sh` and `sh` matched nothing under the device's `/system/bin/sh`, so every
/// missing command on the phone came back with no hint at all.
fn shell_prefix(line: &str) -> Option<&str> {
    let (who, rest) = line.split_once(": ")?;
    let bin = who.rsplit('/').next().unwrap_or(who);
    (bin == "sh" || bin.ends_with("sh")).then_some(rest)
}

/// Friendly hint when a command failed because the binary does not exist in this
/// environment (Android's sandboxed shell ships only a small built-in toolset, so
/// `git` and friends surface as a raw `/bin/sh: git: inaccessible or not found`).
/// Returns the hint line to append, or None when the failure is something else.
fn missing_command_hint(body: &str, code: Option<i32>) -> Option<String> {
    if code != Some(127) {
        return None;
    }
    for line in body.lines() {
        let l = line.trim();
        let name = if let Some(rest) = shell_prefix(l) {
            // "<sh>: <name>: inaccessible or not found", dash adds a line number: "<sh>: 1: <name>: not found"
            let rest = match rest.split_once(':') {
                Some((n, r)) if n.trim().chars().all(|c| c.is_ascii_digit()) => r.trim_start(),
                _ => rest,
            };
            match rest.split_once(':') {
                Some((n, why)) if why.contains("not found") => Some(n.trim()),
                _ => None,
            }
        } else if let Some((n, _)) = l.split_once(": command not found") {
            Some(n.rsplit(' ').next().unwrap_or(n).trim())
        } else {
            None
        };
        if let Some(n) = name.filter(|n| !n.is_empty() && n.len() < 64 && n.chars().all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c))) {
            return Some(format!("\n[hint: '{n}' is not installed in this sandboxed shell; only a minimal built-in toolset is available]"));
        }
    }
    None
}

/// Split the trailing cwd marker off the output.
fn split_marker(out: &str) -> (String, Option<String>) {
    if let Some(i) = out.rfind(CWD_MARK) {
        let cwd = out[i + CWD_MARK.len()..].trim().to_string();
        let body = out[..i].trim_end_matches('\n').to_string();
        return (body, Some(cwd));
    }
    (out.to_string(), None)
}

pub struct Bash {
    pub jobs: Arc<Jobs>,
}

impl Default for Bash {
    fn default() -> Self {
        Self::with_jobs(Jobs::shared())
    }
}

impl Bash {
    /// Build a Bash tool on a job registry the caller owns.
    ///
    /// `Jobs::shared()` is process-wide on purpose - one process is one session in production - but
    /// a parallel test binary is many sessions in one process, and a process-wide registry lets one
    /// test's cleanup reach another test's jobs. This seam exists so a test can own its registry.
    /// `task_tools()` hands out `self.jobs`, so a Bash built here and its TaskOutput/TaskStop always
    /// land on the same registry; there is no way to split them.
    pub fn with_jobs(jobs: Arc<Jobs>) -> Self {
        Self { jobs }
    }
    pub fn task_tools(&self) -> Vec<Arc<dyn Tool>> {
        vec![Arc::new(TaskOutput { jobs: self.jobs.clone() }), Arc::new(TaskStop { jobs: self.jobs.clone() })]
    }
}

impl Tool for Bash {
    fn on_session_close(&self, ctx: &ToolCtx) {
        self.jobs.kill_running(Some(ctx as *const ToolCtx as usize));
    }
    fn name(&self) -> &str {
        "Bash"
    }
    fn description(&self) -> String {
        // The static text is the contract's (one source); the note about WHERE the command runs is
        // this host's and stays appended, because it depends on the route this build is using.
        let mut d = crate::contract::get("Bash").unwrap().provider_description();
        if let Some(n) = environment_note(cfg!(target_os = "android"), crate::exec_route::current().is_some()) {
            d.push_str(n);
        }
        // The confinement is this runtime's, not the reference's, and a model that does not know
        // about it reads a reset cwd as the shell losing its place. What happens is narrower than
        // "confined": the command runs wherever it likes and its output comes back; only the cwd the
        // shell remembers for the next call is reset (bash.rs:775-780, test cd_outside_sandbox_resets_cwd_and_says_so).
        d.push_str("\n\nThe working directory the shell remembers between calls is confined to the workspace: a command that ends outside it has that remembered cwd reset back, and the reply says so. The command itself still runs.");
        d
    }
    fn input_schema(&self) -> Value {
        let mut schema = json!({"type":"object","properties":{
            "command":{"type":"string","description":"The command to execute"},
            "timeout":{"type":"number","description":"Optional timeout in milliseconds (max 600000)"},
            "description":{"type":"string"},
            "run_in_background":{"type":"boolean","description":"Set to true to run this command in the background."},
            "dangerouslyDisableSandbox":{"type":"boolean","description":"Not supported on this runtime: setting it to true refuses the call and the command does not run."}
        },"required":["command"],"additionalProperties":false});
        crate::contract::fill_property_descriptions(&mut schema, "Bash");
        schema
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Exec
    }
    fn permission_target(&self, input: &Value) -> Option<String> {
        input.get("command").and_then(Value::as_str).map(str::to_string)
    }
    fn paths(&self, ctx: &ToolCtx, _input: &Value) -> Vec<PathBuf> {
        vec![ctx.cwd()]
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        // The reference offers this field; this runtime cannot honour it. Refused loudly rather than
        // run as if it had been granted: a model that sets it is stating an intent to run outside the
        // sandbox, and silently ignoring that is the worst of the three possible answers.
        if bool_arg(&input, "dangerouslyDisableSandbox").unwrap_or(false) {
            return Err(ToolError::InvalidInput(
                "dangerouslyDisableSandbox is not supported on this runtime: it cannot run a command outside the sandbox, so this call is refused and the command did not run. Send the command again without that field.".into(),
            ));
        }
        let command = str_arg(&input, "command")?;
        if command.trim().is_empty() {
            return Err(ToolError::InvalidInput("command is empty".into()));
        }
        let timeout = Duration::from_millis((num_arg(&input, "timeout").unwrap_or(DEFAULT_TIMEOUT_MS as i64).max(1) as u64).min(MAX_TIMEOUT_MS));
        // Bash runs in its own persistent cwd (a previous `cd` moves it); file tools keep
        // resolving against the session workspace root.
        let cwd = ctx.shell_cwd();
        if !cwd.is_dir() {
            // a stale shell cwd (deleted dir) must not break the shell: fall back to the root
            ctx.set_shell_cwd(ctx.cwd());
            if !ctx.cwd().is_dir() {
                return Err(ToolError::NotFound(format!("working directory does not exist: {}", ctx.cwd().display())));
            }
        }
        let cwd = ctx.shell_cwd();
        // Device-debug marker: the shell's real working directory, so an empty `ls` can be told
        // apart from a write that landed somewhere else (device 29d3c22 files-panel bug).
        log::info!(target: "REEV", "REEV_BASH cwd={}", cwd.display());
        let (mut child, exec_env) = spawn(ctx, command, &cwd).map_err(|(env, e)| {
            // Say which runner failed and that nothing ran. Without this a proot that cannot start
            // and a command that exited 1 both arrived as a bare "failed to spawn shell", and the
            // person reading it could not tell a dead shell from a command that did its job and
            // failed - which is exactly the report we could not read.
            let escape = if env == "local-debian" {
                " The app's own shell is still available: switch the execution profile to `local`."
            } else {
                ""
            };
            ToolError::Io(format!(
                "could not start the {env} runner: {e}. The command never ran: this is the runner failing to start, not the command's own exit status, and every command will fail the same way until it starts.{escape}"
            ))
        })?;
        let pid = child.id();
        let mut stdout = child.stdout.take().expect("piped");

        if bool_arg(&input, "run_in_background").unwrap_or(false) {
            let id = format!("bg_{}", self.jobs.next.fetch_add(1, Ordering::SeqCst) + 1);
            let session_id = crate::lock_recover(&ctx.call).session_id.clone();
            let log = open_job_log(&session_id, &id);
            let st = Arc::new(Mutex::new(JobState { pid, command: command.to_string(), owner: ctx as *const ToolCtx as usize, session_id, log, ..Default::default() }));
            self.jobs.prune_older_than(JOB_RETENTION);
            crate::lock_recover(&self.jobs.map).insert(id.clone(), st.clone());
            let notifier = crate::lock_recover(&self.jobs.notifier).clone();
            let (jid, jcmd) = (id.clone(), command.to_string());
            std::thread::spawn(move || {
                let mut chunk = [0u8; 8192];
                while let Ok(n) = stdout.read(&mut chunk) {
                    if n == 0 {
                        break;
                    }
                    crate::lock_recover(&st).append(&chunk[..n]);
                }
                let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
                let ev = {
                    let mut s = crate::lock_recover(&st);
                    s.finish_log();
                    s.exit = Some(code);
                    s.finished = Some(Instant::now());
                    let from = s.buf.len().saturating_sub(4096);
                    let raw = String::from_utf8_lossy(&s.buf[from..]).into_owned();
                    let (body, _) = split_marker(&raw);
                    JobEvent { id: jid, command: jcmd, exit_code: code, session_id: s.session_id.clone(), tail: crate::scrub::scrub(&reev_context::clean_terminal(&body)) }
                };
                if let Some(n) = notifier {
                    n(&ev);
                }
            });
            return Ok(ToolOutput::ok(format!("Command running in background with id {id}. Use TaskOutput to read its output."))
                .with_meta(json!({"status":"backgrounded","backgroundTaskId":id,"stdout":"","stderr":"","interrupted":false,"executionEnv":exec_env})));
        }

        let buf = Arc::new(Mutex::new(Capture::default()));
        let b2 = buf.clone();
        // Event-driven: the reader signals EOF and a waiter thread signals process exit, so a finished command
        // returns immediately. The loop only wakes on a short tick while the command is still running, to honour
        // cancel and timeout.
        let (rd_tx, rd_rx) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 8192];
            while let Ok(n) = stdout.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                // keep reading whatever happens: a reader that stops would block the child on a full pipe
                crate::lock_recover(&b2).push(&chunk[..n]);
            }
            let _ = rd_tx.send(());
        });
        let (ex_tx, ex_rx) = std::sync::mpsc::channel::<std::io::Result<Option<i32>>>();
        std::thread::spawn(move || {
            let _ = ex_tx.send(child.wait().map(|s| s.code()));
        });
        let start = Instant::now();
        let (mut status, mut code): (&str, Option<i32>) = ("completed", None);
        loop {
            let tick = timeout.saturating_sub(start.elapsed()).min(Duration::from_millis(25));
            match ex_rx.recv_timeout(tick) {
                Ok(Ok(c)) => {
                    code = c;
                    if code != Some(0) {
                        status = "failed";
                    }
                    break;
                }
                Ok(Err(e)) => return Err(ToolError::Io(e.to_string())),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            }
            let stop = if ctx.cancelled() {
                Some("cancelled")
            } else if start.elapsed() >= timeout {
                Some("timed_out")
            } else {
                None
            };
            if let Some(st) = stop {
                kill_group(pid);
                let _ = ex_rx.recv_timeout(Duration::from_secs(2)); // reap
                status = st;
                break;
            }
        }
        // after a kill, grandchildren holding the pipe could block the reader forever: bounded wait for EOF
        let join_wait = Duration::from_millis(if status == "completed" || status == "failed" { 2000 } else { 300 });
        let _ = rd_rx.recv_timeout(join_wait);
        let cap = { let mut g = crate::lock_recover(&buf); std::mem::take(&mut *g) };
        let omitted = cap.omitted();
        let text = cap.text();
        let (body, new_cwd) = split_marker(&text);
        // the cwd marker is ours, not the command's: it must not inflate the byte count the model is shown
        let marker_bytes = text
            .rfind(CWD_MARK)
            .map(|i| text.len() - i + usize::from(i > 0 && text.as_bytes()[i - 1] == b'\n'))
            .unwrap_or(0);
        let produced = cap.seen.saturating_sub(marker_bytes);
        let mut note = String::new();
        if let Some(nc) = new_cwd {
            let p = PathBuf::from(&nc);
            if p != cwd && p.is_dir() {
                if ctx.perms.roots.iter().any(|r| crate::perm::real_path(&p).starts_with(r)) {
                    ctx.set_shell_cwd(p);
                } else {
                    note = format!("\n[working directory reset to {}: {nc} is outside the workspace sandbox]", cwd.display());
                }
            }
        }
        // The count, not just the text: the collapse below is a loss no later stage can see.
        let (mut out, collapsed) = reev_context::clean_terminal_counted(&body);
        out.push_str(&note);
        match status {
            "timed_out" => out.push_str(&format!("\n[command timed out after {}ms and was killed]", timeout.as_millis())),
            "cancelled" => out.push_str("\n[command cancelled]"),
            "failed" => out.push_str(&format!("\n[exit code {}]", code.map(|c| c.to_string()).unwrap_or_else(|| "signal".into()))),
            _ => {}
        }
        // The middle is gone; say it again at the end, where the model's own output budget keeps it.
        if omitted > 0 {
            out.push_str(&format!(
                "\n[output capture: {} bytes produced, kept the first {} and the last {}]",
                produced,
                cap.head.len(),
                cap.tail.len()
            ));
        }
        if status == "failed" {
            if let Some(h) = missing_command_hint(&out, code) {
                out.push_str(&h);
            }
        }
        // `stdoutBytes` is what the command produced, not what we kept; `stdoutTruncated` says the
        // model is not seeing all of it, and it is computed from every stage that can lose text: the
        // capture's middle, the repeat collapse in clean_terminal, and the output budget's lines.
        let over_budget = reev_context::trim_command_output(&out, self.max_output_tokens().unwrap_or(8000)) != out;
        // `executionEnv` is the environment this command actually ran in, not the one the profile
        // asked for: a failed guest probe leaves every command in the built-in shell, and a result
        // that cannot say so is how a user ends up debugging his own code for an hour.
        let meta = json!({"stdout":out,"stderr":"","status":status,"exitCode":code,"timedOut":status=="timed_out","cancelled":status=="cancelled",
            "stdoutTruncated":omitted>0||collapsed>0||over_budget,"stdoutBytes":produced,"interrupted":status=="cancelled"||status=="timed_out","executionEnv":exec_env});
        let mut o = ToolOutput::ok(if out.is_empty() { "(no output)".to_string() } else { out }).with_meta(meta);
        o.is_error = status != "completed";
        Ok(o)
    }
    fn max_output_tokens(&self) -> Option<usize> {
        Some(8000)
    }
}

pub struct TaskOutput {
    jobs: Arc<Jobs>,
}
impl Tool for TaskOutput {
    fn name(&self) -> &str {
        "TaskOutput"
    }
    fn description(&self) -> String {
        // One source: the contract carries the text, and it used to carry a stale "DEPRECATED"
        // banner while this handler was serving the tool and recommending it (Bash's own
        // description points here for background output). The banner is gone; this reads it.
        crate::contract::get("TaskOutput").unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        // The bounds are the contract's (apps/zcode-cli/packages/contracts/src/tools/task-output.ts:29:
        // int nonnegative, max 600000, default 30000) and the handler already clamps to them at the
        // wait below, so this states in the
        // schema what the code was already doing instead of leaving the model to learn the ceiling
        // from a truncation.
        json!({"type":"object","properties":{
            "task_id":{"type":"string","description":"The task ID to get output from"},
            "block":{"type":"boolean","default":true,"description":"Whether to wait for completion"},
            "timeout":{"type":"number","minimum":0,"maximum":600000,"default":30000,"description":"Max wait time in ms"}},"required":["task_id"],"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Session
    }
    fn permission_target(&self, _: &Value) -> Option<String> {
        None
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let id = str_arg(&input, "task_id")?;
        let st = crate::lock_recover(&self.jobs.map).get(id).cloned().ok_or_else(|| ToolError::NotFound(format!("no background task {id}")))?;
        let block = bool_arg(&input, "block").unwrap_or(true);
        let wait_ms = num_arg(&input, "timeout").unwrap_or(30_000).clamp(0, MAX_TIMEOUT_MS as i64) as u64;
        let deadline = Instant::now() + Duration::from_millis(wait_ms);
        while block && crate::lock_recover(&st).exit.is_none() && Instant::now() < deadline && !ctx.cancelled() {
            std::thread::sleep(Duration::from_millis(3));
        }
        let mut s = crate::lock_recover(&st);
        let from = s.read_upto.max(s.base);
        let dropped = from - s.read_upto;
        let new = String::from_utf8_lossy(&s.buf[from - s.base..]).into_owned();
        s.read_upto = s.end();
        let (body, _) = split_marker(&new);
        let body = if dropped > 0 { format!("[{dropped} earlier bytes dropped]\n{body}") } else { body };
        // The same rule as the foreground reply: a flag that says "you are not seeing all of it" has to be
        // computed after the last stage that loses text, and this reply loses it in three places - the ring
        // (bytes that fell out before this read), the log cap, and the repeat collapse this call applies
        // below. `truncated` used to see only the second one.
        let (text, collapsed) = reev_context::clean_terminal_counted(&body);
        let status = match s.exit {
            Some(0) => "completed".to_string(),
            Some(c) => format!("failed (exit {c})"),
            None => "running".to_string(),
        };
        // Three losses, three fields. `truncated` stays the summary a reader checks first, and each
        // loss now says which one it is: `droppedBytes` is the log cap's, `ringDroppedBytes` is what
        // fell out of the ring before this read (the text's own "[N earlier bytes dropped]" prefix
        // says the same number), and `collapsedLines` is the repeat runs this reply folded away. One
        // name for three losses told a reader that something was missing and never what.
        // `output` is the job log's head, and a job log only exists when the host sets a log root
        // (`set_log_root`, whose one caller is the Android runtime), so on desktop and in tests this
        // field is empty by construction. The reference fills it with the task's own output and
        // builds its reply text from it (task-output.ts:191-197, :234-243). Deliberate deviation:
        // not filled. The reply text is what the model and the app both read, and a second copy here
        // could disagree with it; nothing reads this field today - the app's task_output card reads
        // `output` from the display object, not from this meta (reev_tool_cards model.dart:121).
        // Reopened by any client that reads it.
        let log_truncated = s.log.as_ref().map(|l| l.truncated).unwrap_or(false);
        let log_dropped = s.log.as_ref().map(|l| l.dropped).unwrap_or(0);
        // The reference's own shape for this call (task-output.ts:66-82: retrieval_status plus a task
        // object), because the contract we ship declares it and the model's formatter there reads it.
        // Our per-read losses below stay alongside it: they name things the reference does not name,
        // and dropping them to satisfy a schema would delete information rather than shape it.
        let retrieval_status = match (s.exit.is_some(), block && wait_ms > 0) {
            (true, _) => "success",
            (false, true) => "timeout",
            (false, false) => "not_ready",
        };
        let task = json!({
            "task_id": id,
            "task_type": "bash",
            "status": status,
            "description": s.command,
            "output": text,
            "exitCode": s.exit,
        });
        let mut meta = json!({
            "retrieval_status": retrieval_status,
            "task": task,
            "task_id": id, "status": status, "exitCode": s.exit, "untrusted": true, "origin": "agent",
            "output": s.log.as_ref().map(|l| String::from_utf8_lossy(&l.head).into_owned()).unwrap_or_default(),
            "truncated": log_truncated || collapsed > 0 || dropped > 0,
            "droppedBytes": log_dropped,
            "ringDroppedBytes": dropped,
            "collapsedLines": collapsed,
        });
        // the path is real or absent: no log, no invented location
        if let Some(l) = &s.log {
            meta["outputPath"] = json!(l.path.display().to_string());
        }
        // A blocked read that timed out while the task is healthy is not a failure, but it must not
        // read as a completion either: say how long we waited and that it is still going.
        let head = if block && s.exit.is_none() && wait_ms > 0 {
            format!("[still running after {}s] {}", wait_ms / 1000, s.command)
        } else {
            format!("[{status}] {}", s.command)
        };
        Ok(ToolOutput::ok(format!("{head}\n{text}")).with_meta(meta))
    }
}

pub struct TaskStop {
    jobs: Arc<Jobs>,
}
impl Tool for TaskStop {
    fn name(&self) -> &str {
        "TaskStop"
    }
    fn description(&self) -> String {
        crate::contract::get("TaskStop").unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        // The contract's shape, not a narrower one: both names, neither required. `shell_id` is the
        // pre-rename argument, still sent by saved transcripts and older prompts, and the contract
        // keeps listing it as deprecated. A registered schema that dropped it while the contract
        // listed it described a different tool from the one the model was shown.
        json!({"type":"object","properties":{
            "task_id":{"type":"string","description":"The ID of the background task to stop"},
            "shell_id":{"type":"string","description":"Deprecated: use task_id instead"}},
            "additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Session
    }
    fn permission_target(&self, _: &Value) -> Option<String> {
        None
    }
    fn call(&self, _ctx: &ToolCtx, input: Value) -> ToolResult {
        // Both names, in the order the contract ranks them. An error here has to name both: the
        // caller that sent neither needs to know which fields would have worked, not just the one
        // this handler happened to read first.
        let id = str_arg(&input, "task_id")
            .or_else(|_| str_arg(&input, "shell_id"))
            .map_err(|_| ToolError::InvalidInput("TaskStop needs `task_id` or `shell_id` (string); neither is present".into()))?;
        let st = crate::lock_recover(&self.jobs.map).get(id).cloned().ok_or_else(|| ToolError::NotFound(format!("no background task {id}")))?;
        let (pid, done) = {
            let s = crate::lock_recover(&st);
            (s.pid, s.exit.is_some())
        };
        if !done {
            kill_group(pid);
        }
        Ok(ToolOutput::ok(if done { format!("{id} had already finished") } else { format!("{id} stopped") }))
    }
}

#[cfg(test)]
mod tests {
    /// A registry whose Bash owns its jobs, instead of the process-wide `Jobs::shared()` that
    /// `Registry::with_builtin()` wires it to.
    ///
    /// `shared()` is right in production - one process is one session, and Bash, TaskOutput and
    /// TaskStop have to see the same registry - and wrong under a test harness, which runs every
    /// test in this file as a thread in one process. A test that reclaims with `Duration::ZERO`
    /// deletes every finished job in the process, other tests' included, and the victim then panics
    /// looking for a job it started: that is how `a_runaway_job_is_capped_on_disk_and_still_read_to_the_end`
    /// came to panic on `listed.iter().find(|j| j.id == id).unwrap()`, and how
    /// `registry_list_tail_kill_notify` came to fail with "not found: no background task bg_5",
    /// each green alone and red in a full run. A test that starts a job gets its own registry, so
    /// its eviction reaches only its own jobs.
    fn owned_registry() -> (Registry, Arc<Jobs>) {
        let jobs = Arc::new(Jobs::default());
        let bash = Bash::with_jobs(jobs.clone());
        let mut r = Registry::with_builtin();
        // Bash and its two task tools have to sit on the SAME registry, or TaskOutput reads the
        // shared one while Bash wrote this one - and because ids are `bg_{n}` from a per-registry
        // counter, it does not read "not found", it reads somebody else's `bg_1`. The pairing is
        // what `a_bash_and_its_task_tools_always_share_one_registry` pins.
        for t in bash.task_tools() {
            r.register(t);
        }
        r.register(Arc::new(bash));
        (r, jobs)
    }
    /// The same collapse, on the background-job path, measured before anything is fixed: a job printing
    /// 100,000 identical lines, read back through TaskOutput, against what the text actually delivers.
    #[test]
    fn measure_a_background_job_that_collapses_its_tail() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let (r, _jobs) = owned_registry();
        let o = r.execute(&ctx, "Bash", json!({"command":"yes x | head -n 100000", "run_in_background": true}));
        assert!(!o.is_error, "{}", o.text);
        let id = o.meta.get("backgroundTaskId").and_then(Value::as_str).unwrap_or_default().to_string();
        let o = r.execute(&ctx, "TaskOutput", json!({"task_id": id, "block": true, "timeout": 5000}));
        eprintln!("observed job read: text_bytes={} text={:?} meta={}", o.text.len(), o.text, serde_json::to_string(&o.meta).unwrap_or_default());
        assert_eq!(o.meta["truncated"], json!(true), "the model is seeing {} bytes of 200,000 and TaskOutput said this was not truncated", o.text.len());
        let _ = r.execute(&ctx, "TaskStop", json!({"task_id": id}));
    }

    /// `truncated` says a loss happened and not which one. This reply loses text in three places,
    /// and a reader that wanted to know what the collapse ate had no field for it: the count sat
    /// inside a single boolean beside a `droppedBytes` that measures a different loss.
    #[test]
    fn the_three_losses_are_reported_as_three_fields() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let (r, _jobs) = owned_registry();
        let o = r.execute(&ctx, "Bash", json!({"command":"yes x | head -n 100000", "run_in_background": true}));
        assert!(!o.is_error, "{}", o.text);
        let id = o.meta.get("backgroundTaskId").and_then(Value::as_str).unwrap_or_default().to_string();
        let o = r.execute(&ctx, "TaskOutput", json!({"task_id": id, "block": true, "timeout": 5000}));
        assert_eq!(o.meta["truncated"], json!(true), "meta: {}", o.meta);
        assert!(o.meta["collapsedLines"].as_u64().unwrap() > 0, "the collapse count is its own field: {}", o.meta);
        assert_eq!(o.meta["ringDroppedBytes"], json!(0), "nothing fell out of the ring on the first read: {}", o.meta);
        assert_eq!(o.meta["droppedBytes"], json!(0), "the log cap did not fire on this job: {}", o.meta);
        let _ = r.execute(&ctx, "TaskStop", json!({"task_id": id}));
    }

    /// The flag that exists to say "you are not seeing all of it" has to be computed after the last
    /// stage that can lose text. Bash collapses runs of identical lines in clean_terminal, and both
    /// fields that report a cut were computed on either side of it: `omitted` from the capture (0 at
    /// 200 KB, far under the 10 MB cap) and `over_budget` from the trim, which runs on the text the
    /// collapse had already shortened. So 100,000 identical lines reached the model as 12 bytes with
    /// `stdoutTruncated: false` beside `stdoutBytes: 200000`.
    #[test]
    fn a_collapsed_repeat_run_is_reported_as_truncated() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let o = r.execute(&ctx, "Bash", json!({"command":"yes x | head -n 100000"}));
        eprintln!("observed: text={:?} stdoutBytes={:?} stdoutTruncated={:?}", o.text, o.meta.get("stdoutBytes"), o.meta.get("stdoutTruncated"));
        assert_eq!(o.text, "x  [x100000]", "the collapse and its marker are the reference's rendering and stay: {}", o.text);
        assert_eq!(o.meta["stdoutBytes"], json!(200_000), "the command did produce that much, and that field is honest");
        assert_eq!(o.meta["stdoutTruncated"], json!(true), "the model saw 12 bytes of 200,000 and the flag said otherwise: {}", o.text);
    }

    #[test]
    fn a_blocked_read_that_times_out_says_it_is_still_running_not_finished() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let o = r.execute(&ctx, "Bash", json!({"command":"sleep 5", "run_in_background": true}));
        assert!(!o.is_error, "{}", o.text);
        let id = o.meta.get("backgroundTaskId").and_then(Value::as_str).unwrap_or_default().to_string();
        let o = r.execute(&ctx, "TaskOutput", json!({"task_id": id, "block": true, "timeout": 50}));
        assert!(!o.is_error, "a healthy task that has not finished is not a failure: {}", o.text);
        assert!(o.text.contains("still running after"), "and it must not read as finished: {}", o.text);
        let _ = r.execute(&ctx, "TaskStop", json!({"task_id": id}));
    }

    #[test]
    fn task_stop_separates_already_stopped_from_never_existed() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let o = r.execute(&ctx, "TaskStop", json!({"task_id": "no-such-task"}));
        assert!(o.is_error, "an unknown task id is a failure: {}", o.text);
        assert!(o.text.contains("no background task"), "{}", o.text);
        let o = r.execute(&ctx, "Bash", json!({"command":"true"}));
        assert!(!o.is_error, "{}", o.text);
        let id = o.meta.get("backgroundTaskId").and_then(Value::as_str).unwrap_or_default().to_string();
        if !id.is_empty() {
            let o = r.execute(&ctx, "TaskStop", json!({"task_id": id}));
            assert!(!o.is_error, "stopping something already finished achieved what was asked: {}", o.text);
        }
    }

    /// `shell_id` is the pre-rename argument, and the contract still lists it. A registered schema
    /// that dropped it made the tool refuse a call the schema the model reads says is valid.
    #[test]
    fn task_stop_accepts_the_deprecated_shell_id_the_contract_still_lists() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let o = r.execute(&ctx, "Bash", json!({"command":"sleep 5", "run_in_background": true}));
        assert!(!o.is_error, "{}", o.text);
        let id = o.meta.get("backgroundTaskId").and_then(Value::as_str).unwrap_or_default().to_string();
        assert!(!id.is_empty(), "the background task has an id: {}", o.text);
        let o = r.execute(&ctx, "TaskStop", json!({"shell_id": id}));
        assert!(!o.is_error, "shell_id is in the schema the model reads, so it must stop the task: {}", o.text);
        assert!(o.text.contains(&id), "the answer names the task it stopped: {}", o.text);
    }

    /// Neither name: the error has to name both fields, so the caller learns what would have worked.
    #[test]
    fn task_stop_with_neither_id_names_both_fields() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let o = r.execute(&ctx, "TaskStop", json!({}));
        assert!(o.is_error, "a stop with no id is a failure: {}", o.text);
        assert!(o.text.contains("task_id"), "the error names task_id: {}", o.text);
        assert!(o.text.contains("shell_id"), "the error names shell_id: {}", o.text);
    }

    use super::*;
    use crate::{ctx_for_tests, Registry};

    /// The log root is process-wide, so tests that set it take turns.
    static TEE_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn runs_and_tracks_cwd() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join("sub")).unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let o = r.execute(&ctx, "Bash", json!({"command":"echo مرحبا; echo err 1>&2; cd sub && pwd"}));
        assert!(!o.is_error, "{}", o.text);
        assert!(o.text.contains("مرحبا") && o.text.contains("err") && o.text.contains("sub"), "{}", o.text);
        assert!(!o.text.contains("__REEV_CWD__"));
        // a cd inside Bash moves only the shell's cwd, never the session root
        assert!(ctx.shell_cwd().ends_with("sub"));
        assert_eq!(ctx.cwd(), crate::perm::real_path(d.path()));
        let o = r.execute(&ctx, "Bash", json!({"command":"pwd"}));
        assert!(o.text.trim().ends_with("sub"), "{}", o.text);
        // item E: relative paths for file tools still resolve against the workspace root
        let w = r.execute(&ctx, "Write", json!({"file_path":"e2e-rel.txt","content":"x"}));
        assert!(!w.is_error, "{}", w.text);
        assert!(d.path().join("e2e-rel.txt").exists(), "Write must land in the workspace root");
        assert!(!d.path().join("sub").join("e2e-rel.txt").exists(), "Write must not follow the shell's cd");
    }

    #[test]
    fn long_command_output_keeps_failure_lines() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let script = "for i in $(seq 1 6000); do echo \"test case_$i ... ok\"; done; echo \"thread 'x' panicked at src/a.rs:1:1: boom\"; for i in $(seq 1 300); do echo \"trailing $i\"; done; echo 'test result: FAILED. 6000 passed; 1 failed'; exit 1";
        let o = r.execute(&ctx, "Bash", json!({"command": script}));
        // The failure lines are still kept - they are in the stored output now, and the line points
        // there. What moved is where they are read from, not whether they survive.
        let path = o.meta["artifactPath"].as_str().expect("artifactPath on the meta");
        let stored = std::fs::read_to_string(path).unwrap();
        assert!(stored.contains("panicked at src/a.rs:1:1: boom"), "{}", &stored[..stored.len().min(400)]);
        assert!(stored.contains("test result: FAILED"));
        assert!(o.text.contains("Read from") && o.text.contains("with Read {"), "{}", &o.text[o.text.len().saturating_sub(240)..]);
        assert!(o.text.len() <= 16 * 1024 + 1, "{}", o.text.len());
    }

    #[test]
    fn cd_outside_sandbox_resets_cwd_and_says_so() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let o = r.execute(&ctx, "Bash", json!({"command":"cd /"}));
        assert!(o.text.contains("reset"), "{}", o.text);
        assert_eq!(crate::perm::real_path(&ctx.cwd()), crate::perm::real_path(d.path()));
    }

    #[test]
    fn exit_code_and_timeout() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let o = r.execute(&ctx, "Bash", json!({"command":"echo hi; exit 3"}));
        assert!(o.is_error && o.text.contains("exit code 3") && o.text.contains("hi"), "{}", o.text);
        let t = Instant::now();
        let o = r.execute(&ctx, "Bash", json!({"command":"sleep 30 & sleep 30","timeout":300}));
        assert!(o.is_error && o.text.contains("timed out"), "{}", o.text);
        assert!(t.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn the_description_says_where_commands_run_in_both_states() {
        // The routed case used to say nothing at all, which is why an agent could not answer "did
        // that run in Debian?" on a device where it did.
        let routed = environment_note(true, true).unwrap();
        assert!(routed.contains("Debian guest"), "{routed}");
        assert!(routed.contains("apt"), "{routed}");
        let local = environment_note(true, false).unwrap();
        assert!(local.contains("built-in shell"), "{local}");
        assert!(local.contains("not Debian"), "{local}");
        assert!(local.contains("no /tmp"), "{local}");
        assert!(environment_note(false, false).is_none(), "a desktop host runs its own shell");
        assert!(environment_note(false, true).is_none());
    }

    #[test]
    fn every_bash_result_says_which_environment_ran_it() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let o = r.execute(&ctx, "Bash", json!({"command":"printf hi"}));
        assert!(!o.is_error, "{}", o.text);
        let env = o.meta.get("executionEnv").and_then(Value::as_str).unwrap_or_default().to_string();
        assert!(
            env == "bionic" || env == "local-debian",
            "a result that does not name its environment is the defect: {env:?}"
        );
        let bg = r.execute(&ctx, "Bash", json!({"command":"sleep 1", "run_in_background": true}));
        let benv = bg.meta.get("executionEnv").and_then(Value::as_str).unwrap_or_default().to_string();
        assert!(benv == "bionic" || benv == "local-debian", "a background job must say it too: {benv:?}");
        let id = bg.meta.get("backgroundTaskId").and_then(Value::as_str).unwrap_or_default().to_string();
        let _ = r.execute(&ctx, "TaskStop", json!({"task_id": id}));
    }

    #[test]
    fn missing_command_gets_friendly_hint() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        // the shell's exact wording varies (dash/toybox), so drive the hint with a synthetic line
        let o = r.execute(&ctx, "Bash", json!({"command":"echo '/bin/sh: 1: definitely-not-a-real-cmd-xyz: not found'; exit 127"}));
        assert!(o.is_error, "{}", o.text);
        assert!(o.text.contains("not installed in this sandboxed shell"), "{}", o.text);
        assert!(o.text.contains("definitely-not-a-real-cmd-xyz"), "{}", o.text);
        // ordinary failures must NOT get the hint
        let o = r.execute(&ctx, "Bash", json!({"command":"echo x; exit 127"}));
        assert!(!o.text.contains("not installed in this sandboxed shell"), "{}", o.text);
        assert!(missing_command_hint("/bin/sh: git: inaccessible or not found", Some(127)).unwrap().contains("'git'"));
        assert!(missing_command_hint("/bin/sh: 1: git: not found", Some(127)).unwrap().contains("'git'"));
        // The device's own shell names itself by its absolute path, and that is the line the phone
        // actually prints: matching only `/bin/sh` and `sh` left every missing command there bare.
        assert!(missing_command_hint("/system/bin/sh: apt: inaccessible or not found", Some(127)).unwrap().contains("'apt'"));
        assert!(missing_command_hint("/system/bin/sh: python3: inaccessible or not found", Some(127)).unwrap().contains("'python3'"));
        assert!(missing_command_hint("bash: wget: command not found", Some(127)).unwrap().contains("'wget'"));
        assert!(missing_command_hint("/bin/sh: git: inaccessible or not found", Some(126)).is_none());
        assert!(missing_command_hint("/bin/sh: 1: foo: Permission denied", Some(127)).is_none());
        // A non-shell line that happens to end in "not found" is not a missing binary.
        assert!(missing_command_hint("grep: config: not found", Some(127)).is_none());
    }

    #[test]
    fn cancel_works() {
        let d = tempfile::tempdir().unwrap();
        let ctx = Arc::new(ctx_for_tests(d.path()));
        let r = Registry::with_builtin();
        let c2 = ctx.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            c2.cancel.store(true, Ordering::SeqCst);
        });
        let o = r.execute(&ctx, "Bash", json!({"command":"sleep 20"}));
        assert!(o.text.contains("cancelled"), "{}", o.text);
    }

    #[test]
    fn background_task() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let mut r = Registry::with_builtin();
        let bash = Bash::default();
        for t in bash.task_tools() {
            r.register(t);
        }
        r.register(Arc::new(bash));
        let o = r.execute(&ctx, "Bash", json!({"command":"echo one; sleep 0.2; echo two","run_in_background":true}));
        let id = o.meta["backgroundTaskId"].as_str().unwrap().to_string();
        let o = r.execute(&ctx, "TaskOutput", json!({"task_id":id,"block":true}));
        assert!(o.text.contains("completed") && o.text.contains("one") && o.text.contains("two"), "{}", o.text);
    }

    #[test]
    fn a_request_to_disable_the_sandbox_is_refused_and_the_command_does_not_run() {
        // What this breaks to fail: the old behaviour, where the field was declared, ignored, and the
        // command ran anyway - a model stating an intent it was never told had no effect.
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let marker = d.path().join("ran.txt");
        let cmd = format!("touch {}", marker.display());
        let o = r.execute(&ctx, "Bash", json!({"command": cmd, "dangerouslyDisableSandbox": true}));
        assert!(o.is_error, "{}", o.text);
        assert!(o.text.contains("dangerouslyDisableSandbox"), "the error names the field: {}", o.text);
        assert!(o.text.contains("did not run"), "and says the command did not run: {}", o.text);
        assert!(!marker.exists(), "the command ran despite the refusal");
        let ok = r.execute(&ctx, "Bash", json!({"command": cmd, "dangerouslyDisableSandbox": false}));
        assert!(!ok.is_error, "{}", ok.text);
        assert!(marker.exists(), "a false value must not block the command");
    }

    #[test]
    fn permission_ask_flow() {
        use crate::perm::{Answer, FixedAsker, Mode, Permissions};
        let d = tempfile::tempdir().unwrap();
        let mk = |a| crate::ToolCtx::new(d.path(), Permissions::new(Mode::Build, vec![d.path().to_path_buf()]), Arc::new(FixedAsker(a)));
        let r = Registry::with_builtin();
        let o = r.execute(&mk(Answer::Deny), "Bash", json!({"command":"echo x"}));
        assert!(o.is_error && o.text.contains("denied"), "{}", o.text);
        let c = mk(Answer::AllowAlways);
        assert!(!r.execute(&c, "Bash", json!({"command":"echo x"})).is_error);
        assert!(c.session_allow.lock().unwrap().contains("Bash:echo x"));
    }

    #[test]
    fn registry_list_tail_kill_notify() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        ctx.call.lock().unwrap().session_id = "sess-reg".into();
        let (r, jobs) = owned_registry();
        let got: Arc<Mutex<Vec<JobEvent>>> = Arc::new(Mutex::new(vec![]));
        let g2 = got.clone();
        jobs.set_notifier(Some(Arc::new(move |e: &JobEvent| {
            if e.session_id == "sess-reg" {
                g2.lock().unwrap().push(e.clone());
            }
        })));
        let o = r.execute(&ctx, "Bash", json!({"command":"echo مرحبا token=supersecret123; exit 4","run_in_background":true}));
        let id = o.meta["backgroundTaskId"].as_str().unwrap().to_string();
        // The 5 s is a poll ceiling for an async notification, not an assertion about timing. What
        // this test asserts is the event's contents; if the event never arrives the failure should
        // say so rather than panic on an empty vec, because an index panic reads like a budget
        // expiring when the real cause was a job that never finished (or was killed by something
        // else in the same process).
        let t0 = Instant::now();
        while got.lock().unwrap().is_empty() && t0.elapsed() < Duration::from_secs(30) {
            std::thread::sleep(Duration::from_millis(10));
        }
        let ev = got.lock().unwrap().first().cloned()
            .unwrap_or_else(|| panic!("no job notification within {:?}; the job may not have finished", t0.elapsed()));
        assert_eq!((ev.exit_code, ev.id.as_str()), (4, id.as_str()));
        assert!(ev.tail.contains("مرحبا") && !ev.tail.contains("supersecret123"), "{}", ev.tail);
        let list = jobs.list(Some("sess-reg"));
        assert_eq!(list.len(), 1);
        assert!(!list[0].running && list[0].exit_code == Some(4) && list[0].origin == "agent");
        let t = jobs.tail(&id, 1000).unwrap();
        assert!(t.untrusted && !t.running && t.text.contains("مرحبا") && !t.text.contains("supersecret123"));
        // non-destructive: TaskOutput still returns it
        let o = r.execute(&ctx, "TaskOutput", json!({"task_id":id,"block":false}));
        assert!(o.text.contains("مرحبا") && o.meta["untrusted"] == true, "{}", o.text);
        assert!(!jobs.kill(&id));
        // kill a live one
        let o = r.execute(&ctx, "Bash", json!({"command":"sleep 30","run_in_background":true}));
        let id2 = o.meta["backgroundTaskId"].as_str().unwrap().to_string();
        assert!(jobs.kill(&id2));
        let t0 = Instant::now();
        while jobs.tail(&id2, 10).unwrap().running && t0.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!jobs.tail(&id2, 10).unwrap().running);
        assert!(jobs.prune_older_than(Duration::ZERO) >= 2);
        assert!(jobs.list(Some("sess-reg")).is_empty());
        jobs.set_notifier(None);
    }

    /// Pressure reclaim: finished jobs go, their output bytes are reported, running jobs stay.
    #[test]
    fn reclaim_finished_reports_bytes_and_spares_running_jobs() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let (r, jobs) = owned_registry();
        // a job that exits on its own
        let o = r.execute(&ctx, "Bash", json!({"command":"echo reclaimed-please","run_in_background":true}));
        let id = o.meta.get("backgroundTaskId").and_then(|v| v.as_str()).unwrap_or("").to_string();
        assert!(!id.is_empty(), "{}", o.text);
        // a job that keeps running across the reclaim
        let live = r.execute(&ctx, "Bash", json!({"command":"sleep 30","run_in_background":true}));
        let live_id = live.meta.get("backgroundTaskId").and_then(|v| v.as_str()).unwrap_or("").to_string();
        assert!(!live_id.is_empty(), "{}", live.text);
        let mut done = false;
        for _ in 0..200 {
            if jobs.tail(&id, 4096).map(|t| !t.running).unwrap_or(false) { done = true; break }
            std::thread::sleep(Duration::from_millis(25));
        }
        assert!(done, "background job never finished");
        let (n, bytes) = jobs.reclaim_finished(Duration::ZERO);
        assert!(n >= 1, "expected at least the finished job to be reclaimed, got {n}");
        assert!(bytes > 0, "reclaimed job held output but reported {bytes} bytes");
        assert!(jobs.tail(&id, 4096).is_none(), "finished job must be gone after reclaim");
        assert!(jobs.tail(&live_id, 4096).is_some(), "running job must survive reclaim");
        // Scoped cleanup: kill only the job this test started. `kill_running(None)` here killed every
        // running job in the process, including other tests' jobs in the same binary - which is what
        // made the 12 MB capture test see "exit -1" (a SIGKILL) instead of the clean exit it asserts.
        assert!(jobs.kill(&live_id), "the test's own running job should still be killable");
    }

    /// The property the two frozen reds depend on: one test's eviction cannot reach another test's
    /// jobs. `reclaim_finished(Duration::ZERO)` is the evictor - the reclaim test and
    /// `registry_list_tail_kill_notify`'s `prune_older_than(Duration::ZERO)` both call it - and on
    /// the shared registry it deletes every finished job in the process. This starts a job in one
    /// registry, waits for it to finish, reclaims with zero age in a second registry, and asserts
    /// the first registry still has its job.
    #[test]
    fn a_zero_age_reclaim_cannot_reach_another_registrys_jobs() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let (mine, mine_jobs) = owned_registry();
        let o = mine.execute(&ctx, "Bash", json!({"command":"echo survives-eviction","run_in_background":true}));
        let id = o.meta.get("backgroundTaskId").and_then(Value::as_str).unwrap_or_default().to_string();
        assert!(!id.is_empty(), "{}", o.text);
        let t0 = Instant::now();
        while mine_jobs.tail(&id, 4096).map(|t| t.running).unwrap_or(false) && t0.elapsed() < Duration::from_secs(30) {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(mine_jobs.tail(&id, 4096).map(|t| !t.running).unwrap_or(false), "the job must finish before the reclaim is meaningful");
        // Another test's registry, in the same process, reclaiming everything it has finished.
        let (_theirs, theirs_jobs) = owned_registry();
        theirs_jobs.reclaim_finished(Duration::ZERO);
        assert!(
            mine_jobs.tail(&id, 4096).is_some(),
            "another registry's zero-age reclaim evicted this registry's finished job"
        );
    }

    #[test]
    fn a_bash_and_its_task_tools_always_share_one_registry() {
        // The seam in Bash::with_jobs exists so a test can own its registry. The risk it introduces
        // is a Bash on one registry and its TaskOutput on another, which would break reading a job
        // back - in production, not just in a test. So this proves the pairing by behaviour: start a
        // job through the tool, read it back through the task tools it hands out, and confirm a
        // second, unrelated registry cannot see it.
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let jobs = Arc::new(Jobs::default());
        let bash = Bash::with_jobs(jobs.clone());
        let task_tools = bash.task_tools();
        assert_eq!(task_tools.len(), 2, "TaskOutput and TaskStop");
        let o = bash.call(&ctx, json!({"command":"echo paired-registry","run_in_background":true})).expect("background bash");
        let id = o.meta.get("backgroundTaskId").and_then(|v| v.as_str()).unwrap_or("").to_string();
        assert!(!id.is_empty(), "{}", o.text);
        // Poll ceiling, not an assertion about timing: this box runs many lanes at once, and a
        // background shell starting, writing and being captured inside two seconds is not a
        // guarantee. What is asserted is the content; if it never arrives the failure says what was
        // waited for instead of reading like a logic error.
        let mut read = String::new();
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(30) {
            let got = task_tools[0].call(&ctx, json!({"task_id": id, "block": false})).expect("TaskOutput");
            read = got.text.clone();
            if read.contains("paired-registry") { break }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(read.contains("paired-registry"),
            "TaskOutput never read the job Bash started within {:?}; the job may not have started: {read}", t0.elapsed());
        // A different registry is a different world: the id must not resolve there.
        let other = Arc::new(Jobs::default());
        let other_tools = Bash::with_jobs(other.clone()).task_tools();
        let missing = other_tools[0].call(&ctx, json!({"task_id": id, "block": false})).map(|o| o.text).unwrap_or_default();
        assert!(!missing.contains("paired-registry"), "an unrelated registry must not see the job: {missing}");
        let _ = jobs.kill(&id);
    }

    #[test]
    fn tail_ring_keeps_monotonic_offsets() {
        let mut s = JobState::default();
        s.append(&vec![b'a'; JOB_TAIL_BYTES]);
        s.append(b"zzz");
        assert_eq!((s.base, s.buf.len(), s.end()), (3, JOB_TAIL_BYTES, JOB_TAIL_BYTES + 3));
        assert!(s.buf.ends_with(b"zzz"));
    }

    #[test]
    fn the_log_tee_is_off_until_the_host_sets_a_root() {
        let _g = crate::lock_recover(&TEE_LOCK);
        *crate::lock_recover(&LOG_ROOT) = None;
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let o = r.execute(&ctx, "Bash", json!({"command":"echo hi","run_in_background":true}));
        let id = o.meta["backgroundTaskId"].as_str().unwrap().to_string();
        let out = r.execute(&ctx, "TaskOutput", json!({"task_id": id, "block": true, "timeout": 10000}));
        assert!(!out.is_error, "{}", out.text);
        assert!(out.meta.get("outputPath").is_none(), "no root, no invented path: {}", out.meta);
        assert_eq!(out.meta["truncated"], json!(false));
        assert_eq!(out.meta["droppedBytes"], json!(0));
        assert!(!d.path().join("exec").exists(), "the tee must not create a directory of its own");
    }

    #[test]
    fn a_split_escape_sequence_reaches_the_file_as_one_cleaned_line() {
        let _g = crate::lock_recover(&TEE_LOCK);
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("exec");
        std::fs::create_dir_all(&root).unwrap();
        *crate::lock_recover(&LOG_ROOT) = Some(root.clone());
        let mut st = JobState { session_id: "ses_1".into(), command: "x".into(), log: open_job_log("ses_1", "bg_1"), ..Default::default() };
        assert!(st.log.is_some(), "the tee must be on once a root is set");
        // the write boundary cuts the ANSI sequence in half
        st.append(b"plain \x1b[3");
        st.append(b"1mred\x1b[0m\n");
        st.append(b"no newline at the end");
        st.finish_log();
        let path = st.log.as_ref().unwrap().path.clone();
        let file = std::fs::read_to_string(&path).unwrap();
        let expected = crate::scrub::scrub(&reev_context::clean_terminal("plain \x1b[31mred\x1b[0m\nno newline at the end"));
        assert_eq!(file, expected, "the file must hold exactly what the ring's tail would show");
        assert!(!file.contains('\u{1b}'), "no raw escape may reach the file: {file:?}");
        assert!(file.contains("plain red"), "{file:?}");
        *crate::lock_recover(&LOG_ROOT) = None;
    }

    #[test]
    fn the_cap_stops_the_write_and_keeps_counting() {
        let _g = crate::lock_recover(&TEE_LOCK);
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("exec");
        std::fs::create_dir_all(&root).unwrap();
        *crate::lock_recover(&LOG_ROOT) = Some(root.clone());
        let mut st = JobState { session_id: "ses_2".into(), command: "x".into(), log: open_job_log("ses_2", "bg_2"), ..Default::default() };
        if let Some(l) = st.log.as_mut() {
            l.cap = 8; // unit-level cap so the arithmetic is visible; production uses MAX_CAPTURE_BYTES
        }
        st.append(b"0123456789\n"); // 11 raw bytes into an 8 byte cap
        st.append(b"tail\n");
        st.finish_log();
        let log = st.log.as_ref().unwrap();
        assert_eq!(log.written, 8, "the write must stop at the cap");
        assert!(log.truncated);
        assert_eq!(log.dropped, 11 + 5 - 8, "every byte past the cap is still counted");
        assert_eq!(st.end(), 11 + 5, "the ring keeps the true total");
        assert_eq!(std::fs::read_to_string(&log.path).unwrap().len(), 8);
        *crate::lock_recover(&LOG_ROOT) = None;
    }

    /// The log path is `(session_id, job_id)` under the process-global `LOG_ROOT`, and every test
    /// context used to stamp an empty session id - which `safe_component` turns into the same
    /// "session" directory. Two tests running as threads in one process therefore resolved their
    /// `bg_1` to one file: a job from one test opened the path another test was measuring and
    /// appended to it, which is how `a_runaway_job_is_capped_on_disk_and_still_read_to_the_end`
    /// saw a file 93 or 138 bytes past a cap its own writer never crossed. The path is what has to
    /// be unique per test, not the writer that happens to be second.
    #[test]
    fn two_test_contexts_never_share_a_job_log_path() {
        let _g = crate::lock_recover(&TEE_LOCK);
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let root = a.path().join("exec");
        std::fs::create_dir_all(&root).unwrap();
        *crate::lock_recover(&LOG_ROOT) = Some(root);
        let ca = ctx_for_tests(a.path());
        let cb = ctx_for_tests(b.path());
        let sa = crate::lock_recover(&ca.call).session_id.clone();
        let sb = crate::lock_recover(&cb.call).session_id.clone();
        let la = open_job_log(&sa, "bg_1").map(|l| l.path);
        let lb = open_job_log(&sb, "bg_1").map(|l| l.path);
        *crate::lock_recover(&LOG_ROOT) = None;
        assert!(la.is_some() && lb.is_some(), "the tee has to be on for this test to mean anything");
        assert_ne!(la, lb, "two test contexts must not share one job log path");
    }

    #[test]
    fn a_runaway_job_is_capped_on_disk_and_still_read_to_the_end() {
        let _g = crate::lock_recover(&TEE_LOCK);
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("exec");
        std::fs::create_dir_all(&root).unwrap();
        *crate::lock_recover(&LOG_ROOT) = Some(root.clone());
        let ctx = ctx_for_tests(d.path());
        let (r, jobs) = owned_registry();
        // 12 MB through the pipe: past the 10 MB cap. If the reader ever stopped, the child would block on a
        // full pipe and never exit, so a completed job with a clean exit code is the proof the read kept going.
        let o = r.execute(&ctx, "Bash", json!({"command":"head -c 12000000 /dev/zero | tr '\\0' 'a'","run_in_background":true}));
        let id = o.meta["backgroundTaskId"].as_str().unwrap().to_string();
        let out = r.execute(&ctx, "TaskOutput", json!({"task_id": id, "block": true, "timeout": 60000}));
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(out.meta["status"], json!("completed"), "the job must finish: {}", out.text);
        assert_eq!(out.meta["exitCode"], json!(0));
        assert_eq!(out.meta["truncated"], json!(true), "past the cap the file is declared truncated");
        let path = out.meta["outputPath"].as_str().expect("a real log path").to_string();
        assert!(path.starts_with(root.to_str().unwrap()), "{path}");
        assert_eq!(std::fs::metadata(&path).unwrap().len() as usize, MAX_CAPTURE_BYTES, "the file stops at the cap");
        assert!(out.meta["droppedBytes"].as_u64().unwrap() > 0, "{}", out.meta);
        let listed = jobs.list(None);
        let job = listed.iter().find(|j| j.id == id).unwrap();
        assert!(job.total_bytes > MAX_CAPTURE_BYTES, "total_bytes stays the true total: {}", job.total_bytes);
        // the file holds the cap, everything else is counted: written + dropped == the true total
        assert_eq!(job.total_bytes as u64, MAX_CAPTURE_BYTES as u64 + out.meta["droppedBytes"].as_u64().unwrap());
        assert!(job.total_bytes > 12_000_000, "the whole 12 MB went through the reader: {}", job.total_bytes);
        *crate::lock_recover(&LOG_ROOT) = None;
    }

    #[test]
    fn the_capture_keeps_a_head_and_a_tail_without_double_counting() {
        let mut c = Capture::default();
        c.push(&vec![b'h'; 1000]);
        assert_eq!((c.head.len(), c.tail.len(), c.seen, c.omitted()), (1000, 0, 1000, 0), "a stream that fits in the head never reaches the tail");
        assert_eq!(c.text().len(), 1000, "a short stream must not be duplicated by head+tail");
        let mut c = Capture::default();
        c.push(&vec![b'a'; CAPTURE_HEAD_BYTES]);
        c.push(&vec![b'b'; CAPTURE_TAIL_BYTES]);
        assert_eq!(c.omitted(), 0, "exactly head+tail fits with nothing dropped");
        assert_eq!(c.text().len(), CAPTURE_HEAD_BYTES + CAPTURE_TAIL_BYTES);
        c.push(b"tail");
        assert_eq!(c.omitted(), 4, "one byte past the bound is named, not silently dropped");
        assert!(c.text().contains("4 bytes omitted from the middle"), "{:?}", c.text().len());
    }

    #[test]
    fn a_small_command_is_untouched_by_the_capture_bound() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let o = r.execute(&ctx, "Bash", json!({"command":"echo hello"}));
        assert!(!o.is_error, "{}", o.text);
        assert_eq!(o.meta["stdoutBytes"], json!(6), "the true total, not the kept total");
        assert_eq!(o.meta["stdoutTruncated"], json!(false));
        assert!(!o.text.contains("bytes omitted"), "{}", o.text);
        assert_eq!(o.text.trim_end(), "hello");
    }

    #[test]
    fn a_huge_command_keeps_a_head_and_a_tail_and_says_what_it_dropped() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        // ~2.6 MB through the pipe: past head+tail, far short of the old 10 MB capture cap, so the
        // old code kept every byte and said nothing; the new one keeps a head and a tail and counts the rest.
        let o = r.execute(&ctx, "Bash", json!({"command":"echo START; seq 1 400000; echo END"}));
        assert!(!o.is_error, "{}", o.text);
        let kept = o.meta["stdout"].as_str().expect("stdout meta").to_string();
        let produced = o.meta["stdoutBytes"].as_u64().expect("stdoutBytes") as usize;
        assert!(produced > 2_000_000, "the true total is reported: {produced}");
        assert!(kept.len() <= CAPTURE_HEAD_BYTES + CAPTURE_TAIL_BYTES + 256, "kept bytes stay inside head+tail: {}", kept.len());
        assert!(kept.contains("START"), "the head survives");
        assert!(kept.contains("END"), "the tail survives");
        assert!(kept.contains("bytes omitted from the middle"), "the gap names itself where it is: {} bytes kept", kept.len());
        assert_eq!(o.meta["stdoutTruncated"], json!(true), "the model is not seeing all of it: {}", o.meta);
        // The envelope moved to the store; the claim did not: the model is told what was produced,
        // that the store holds the capture, and where to read it.
        assert!(o.text.contains(" of ") && o.text.contains(" bytes"), "the produced count is stated: {:?}", &o.text[o.text.len().saturating_sub(300)..]);
        assert!(o.text.contains("the store holds what the command's capture kept"), "the line says the middle is not stored: {:?}", &o.text[o.text.len().saturating_sub(300)..]);
        assert!(o.meta["artifactPath"].is_string(), "and the artifact is on the meta: {}", o.meta);
    }
}
