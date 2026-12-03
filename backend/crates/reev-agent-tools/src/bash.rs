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

pub const DEFAULT_TIMEOUT_MS: u64 = 120_000;
pub const MAX_TIMEOUT_MS: u64 = 600_000;
pub const MAX_CAPTURE_BYTES: usize = 10_000_000;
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
}

impl JobState {
    fn append(&mut self, data: &[u8]) {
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

fn kill_group(pid: u32) {
    // Original process/processTreeTerminator.ts semantics: SIGTERM the
    // owned tree now, SIGKILL whatever survives after the force window.
    // Identity verification inside keeps reused PIDs safe.
    crate::process_tree::terminate_process_tree(pid, false, crate::process_tree::TerminateOptions::default());
}

fn spawn(ctx: &ToolCtx, command: &str, cwd: &PathBuf) -> std::io::Result<std::process::Child> {
    let script = format!("exec 2>&1\n{command}\n__reev_rc=$?\nprintf '\\n%s%s\\n' '{CWD_MARK}' \"$(pwd)\"\nexit $__reev_rc\n");
    let _ = ctx;
    let mut c = Command::new(shell_path());
    crate::scrub::sanitize_command_env(&mut c);
    c.arg("-c").arg(script).current_dir(cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    c.env("TERM", "dumb").env("NO_COLOR", "1").env("PAGER", "cat").env("GIT_PAGER", "cat").env("GIT_TERMINAL_PROMPT", "0");
    if std::env::var_os("LANG").is_none() && std::env::var_os("LC_ALL").is_none() {
        c.env("LC_ALL", "C.UTF-8");
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
    c.spawn()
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
        let name = if let Some(rest) = l.strip_prefix("/bin/sh: ").or_else(|| l.strip_prefix("sh: ")) {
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
        Self { jobs: Jobs::shared() }
    }
}

impl Bash {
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
        "Executes a shell command (sh) in the session working directory and returns combined stdout/stderr. The working directory persists between calls. Optional timeout in ms (default 120000, max 600000). Use run_in_background for long-running commands and read them with TaskOutput. Prefer Read/Grep/Glob/Edit over cat/grep/find/sed.".into()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{
            "command":{"type":"string","description":"The command to execute"},
            "timeout":{"type":"number","description":"Optional timeout in milliseconds (max 600000)"},
            "description":{"type":"string","description":"Clear, concise description of what this command does in active voice."},
            "run_in_background":{"type":"boolean","description":"Set to true to run this command in the background."},
            "dangerouslyDisableSandbox":{"type":"boolean","description":"Not supported on this runtime; ignored."}
        },"required":["command"],"additionalProperties":false})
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
        let mut child = spawn(ctx, command, &cwd).map_err(|e| ToolError::Io(format!("failed to spawn shell: {e}")))?;
        let pid = child.id();
        let mut stdout = child.stdout.take().expect("piped");

        if bool_arg(&input, "run_in_background").unwrap_or(false) {
            let id = format!("bg_{}", self.jobs.next.fetch_add(1, Ordering::SeqCst) + 1);
            let st = Arc::new(Mutex::new(JobState { pid, command: command.to_string(), owner: ctx as *const ToolCtx as usize, session_id: crate::lock_recover(&ctx.call).session_id.clone(), ..Default::default() }));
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
                .with_meta(json!({"status":"backgrounded","backgroundTaskId":id,"stdout":"","stderr":"","interrupted":false})));
        }

        let buf = Arc::new(Mutex::new(Vec::<u8>::new()));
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
                let mut b = crate::lock_recover(&b2);
                if b.len() < MAX_CAPTURE_BYTES {
                    b.extend_from_slice(&chunk[..n]);
                }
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
        let raw = crate::lock_recover(&buf).clone();
        let truncated = raw.len() >= MAX_CAPTURE_BYTES;
        let text = String::from_utf8_lossy(&raw).into_owned();
        let (body, new_cwd) = split_marker(&text);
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
        let mut out = reev_context::clean_terminal(&body);
        out.push_str(&note);
        match status {
            "timed_out" => out.push_str(&format!("\n[command timed out after {}ms and was killed]", timeout.as_millis())),
            "cancelled" => out.push_str("\n[command cancelled]"),
            "failed" => out.push_str(&format!("\n[exit code {}]", code.map(|c| c.to_string()).unwrap_or_else(|| "signal".into()))),
            _ => {}
        }
        if truncated {
            out.push_str("\n[output capture truncated at 10MB]");
        }
        if status == "failed" {
            if let Some(h) = missing_command_hint(&out, code) {
                out.push_str(&h);
            }
        }
        let meta = json!({"stdout":out,"stderr":"","status":status,"exitCode":code,"timedOut":status=="timed_out","cancelled":status=="cancelled",
            "stdoutTruncated":truncated,"stdoutBytes":raw.len(),"interrupted":status=="cancelled"||status=="timed_out"});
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
        "Returns new output (since the last call) and status of a background Bash task. Set block=true to wait (up to timeout ms) for it to finish.".into()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{"task_id":{"type":"string"},"block":{"type":"boolean","default":true},"timeout":{"type":"number","default":30000}},"required":["task_id"],"additionalProperties":false})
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
        let deadline = Instant::now() + Duration::from_millis(num_arg(&input, "timeout").unwrap_or(30_000).clamp(0, MAX_TIMEOUT_MS as i64) as u64);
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
        let status = match s.exit {
            Some(0) => "completed".to_string(),
            Some(c) => format!("failed (exit {c})"),
            None => "running".to_string(),
        };
        Ok(ToolOutput::ok(format!("[{status}] {}\n{}", s.command, reev_context::clean_terminal(&body)))
            .with_meta(json!({"task_id":id,"status":status,"exitCode":s.exit,"untrusted":true,"origin":"agent"})))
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
        "Stops a running background Bash task.".into()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{"task_id":{"type":"string"}},"required":["task_id"],"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Session
    }
    fn permission_target(&self, _: &Value) -> Option<String> {
        None
    }
    fn call(&self, _ctx: &ToolCtx, input: Value) -> ToolResult {
        let id = str_arg(&input, "task_id")?;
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
    use super::*;
    use crate::{ctx_for_tests, Registry};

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
        assert!(o.text.contains("panicked at src/a.rs:1:1: boom"), "{}", &o.text[..o.text.len().min(400)]);
        assert!(o.text.contains("test result: FAILED"));
        assert!(o.text.contains("lines omitted"));
        assert!(o.text.len() < 40_000, "{}", o.text.len());
    }

    #[test]
    fn cannot_cd_out_of_sandbox() {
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
        assert!(missing_command_hint("bash: wget: command not found", Some(127)).unwrap().contains("'wget'"));
        assert!(missing_command_hint("/bin/sh: git: inaccessible or not found", Some(126)).is_none());
        assert!(missing_command_hint("/bin/sh: 1: foo: Permission denied", Some(127)).is_none());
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
        let r = Registry::with_builtin();
        let jobs = Jobs::shared();
        let got: Arc<Mutex<Vec<JobEvent>>> = Arc::new(Mutex::new(vec![]));
        let g2 = got.clone();
        jobs.set_notifier(Some(Arc::new(move |e: &JobEvent| {
            if e.session_id == "sess-reg" {
                g2.lock().unwrap().push(e.clone());
            }
        })));
        let o = r.execute(&ctx, "Bash", json!({"command":"echo مرحبا token=supersecret123; exit 4","run_in_background":true}));
        let id = o.meta["backgroundTaskId"].as_str().unwrap().to_string();
        let t0 = Instant::now();
        while got.lock().unwrap().is_empty() && t0.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        let ev = got.lock().unwrap()[0].clone();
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

    #[test]
    fn tail_ring_keeps_monotonic_offsets() {
        let mut s = JobState::default();
        s.append(&vec![b'a'; JOB_TAIL_BYTES]);
        s.append(b"zzz");
        assert_eq!((s.base, s.buf.len(), s.end()), (3, JOB_TAIL_BYTES, JOB_TAIL_BYTES + 3));
        assert!(s.buf.ends_with(b"zzz"));
    }
}
