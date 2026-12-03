//! `terminal` channel: port of the original `terminal/terminalService.ts` on
//! `portable-pty` (replacing node-pty), extended with the terminal-gaps items:
//!
//! - Item 1 (offset ring buffer): every byte of PTY output gets a monotonic
//!   byte offset (`terminal_ring::Ring`). Live frames `{id, offset, data(base64)}`
//!   push from the start (the hub only delivers them to connections subscribed
//!   to the `terminal` channel); `unsubscribe` stops pushing without losing
//!   buffered output. `subscribe {id, fromOffset}` re-enables pushing and
//!   replays retained output from `fromOffset`, so clients resume after a
//!   disconnect without gaps or duplicates. `read {id, fromOffset}` is a
//!   non-destructive poll over the same buffer.
//! - Item 2 (process registry): `list`/`attach`/`kill`. Terminals survive
//!   client disconnects (the hub owns the PTY); exited processes keep their
//!   exit code and a 512 KiB output tail for 24h. The same commands back the
//!   agent's background-job tool (ids via `list`, tail via `read`/`attach`,
//!   kill via `kill`).
//! - Item 6 (Android): W^X means no exec from app data, so `resolve_shell`
//!   tries `/system/bin/sh` first on Android (busybox/toybox ship via jniLibs;
//!   product position: the remote hub is the primary terminal, the on-device
//!   terminal is basic). See `terminal_ring::shell_candidates`.
use super::terminal_ring::{shell_candidates, Ring};
use super::{req_str, svc_err, Service, SvcResult};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Live-output ring capacity (terminal-gaps item 1: bounded scrollback hub-side).
const LIVE_CAP: usize = 1_048_576; // 1 MiB
/// Tail kept after exit (contract: 256 KB - 1 MiB).
const EXIT_TAIL: usize = 512 * 1024;
/// Exited processes stay in the registry for 24h.
const EXIT_RETAIN_MS: u64 = 24 * 60 * 60 * 1000;
/// Replay frames are chunked so a full tail replay is not one huge push.
const REPLAY_CHUNK: usize = 64 * 1024;

/// R8 limits.
const MAX_LIVE_TERMINALS: usize = 8;
/// Output cap per PTY, bytes per second (reads pause past this, so the child blocks on a full pty buffer).
const OUTPUT_RATE_CAP: usize = 1_048_576;
/// An owned terminal whose connection dropped is killed after this unless a connection re-attaches.
const ORPHAN_KILL_MS: u64 = 30_000;

/// Who may drive a terminal. `None` owner = created without a connection (agent tools): open to every caller.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Owner {
    Open,
    Conn(u64),
    /// Owner disconnected; `gen` guards the pending kill so a re-attach cancels it.
    Orphan(u64),
}

fn terr(msg: String) -> (String, String) {
    svc_err("fault.terminal.failed", &msg)
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Search path used when the process env carries no PATH (an Android app
/// process usually has none): the system shell must still be found.
pub(crate) fn default_path() -> &'static str {
    if cfg!(target_os = "android") { "/system/bin:/system/xbin" } else { "/usr/bin:/bin" }
}

fn is_executable(command: &str) -> bool {
    if command.contains('/') || command.contains('\\') {
        return Path::new(command).exists();
    }
    let path_env = std::env::var_os("PATH").unwrap_or_else(|| std::ffi::OsString::from(default_path()));
    std::env::split_paths(&path_env).any(|dir| {
        let p = dir.join(command);
        p.exists() && p.is_file()
    })
}

/// Original `resolveTerminalShell`: $SHELL when executable, then zsh/bash/sh.
/// On Android the system shell leads (W^X; see `shell_candidates`).
fn resolve_shell() -> Result<String, String> {
    let shell_env = std::env::var("SHELL").ok();
    for candidate in shell_candidates(cfg!(target_os = "android"), shell_env.as_deref()) {
        if is_executable(&candidate) {
            return Ok(candidate);
        }
    }
    Err("No usable shell found for terminal startup".into())
}

fn is_missing_or_c_locale(value: Option<&str>) -> bool {
    let n = value.unwrap_or("").trim().to_uppercase();
    n.is_empty() || n == "C" || n == "POSIX"
}

/// Exact variable names a terminal child may inherit (R8: allow-list, never the hub's whole environment, so
/// tokens, provider keys and the credential secret cannot leak into a shell).
const ENV_ALLOW: &[&str] = &["HOME", "PATH", "TERM", "COLORTERM", "SHELL", "USER", "LOGNAME", "TMPDIR", "TZ", "LANG", "LANGUAGE", "ANDROID_ROOT", "ANDROID_DATA"];

fn env_allowed(k: &str) -> bool {
    ENV_ALLOW.contains(&k) || k.starts_with("LC_") || k.starts_with("PROOT_")
}

/// Original `resolveTerminalEnv` (unix branch) over the allow-listed subset of `vars`.
fn terminal_env(vars: impl Iterator<Item = (String, String)>) -> HashMap<String, String> {
    let mut term_env: HashMap<String, String> = vars.filter(|(k, _)| env_allowed(k)).collect();
    term_env.insert("TERM".into(), "xterm-256color".into());
    let color = term_env.get("COLORTERM").cloned().unwrap_or_default();
    term_env.insert(
        "COLORTERM".into(),
        if color.trim().is_empty() { "truecolor".into() } else { color },
    );
    let fallback = ["LC_ALL", "LC_CTYPE", "LANG"]
        .iter()
        .filter_map(|k| term_env.get(*k))
        .find(|v| v.to_lowercase().replace('-', "").contains("utf8"))
        .cloned()
        .unwrap_or_else(|| "C.UTF-8".into());
    for key in ["LANG", "LC_CTYPE"] {
        if is_missing_or_c_locale(term_env.get(key).map(String::as_str)) {
            term_env.insert(key.into(), fallback.clone());
        }
    }
    if let Some(v) = term_env.get("LC_ALL").cloned() {
        if is_missing_or_c_locale(Some(&v)) {
            term_env.insert("LC_ALL".into(), fallback.clone());
        }
    }
    // A shell without a search path cannot run even `echo` builtins that
    // exec helpers; fall back to the platform default when PATH is absent.
    let path_ok = term_env.get("PATH").map(|p| !p.trim().is_empty()).unwrap_or(false);
    if !path_ok {
        term_env.insert("PATH".into(), default_path().into());
    }
    term_env
}

fn resolve_terminal_env(cmd: &mut CommandBuilder) {
    cmd.env_clear();
    for (k, v) in terminal_env(std::env::vars()) {
        cmd.env(k, v);
    }
}

#[derive(Clone, Copy)]
struct ExitRec {
    code: i32,
    at_ms: u64,
}

enum ChildKind {
    Pty(Box<dyn Child + Send + Sync>),
    /// Fallback for environments where a pty cannot be opened or spawned (seen on
    /// some Android targets): a plain piped `sh -i`. No pty, no resize, no process
    /// group of its own.
    Pipe(std::process::Child),
}

impl ChildKind {
    /// Ok(None) = still running; Ok(Some(code)) = exited; Err = waitpid failed.
    /// A wait error must not condemn a live terminal: on some Android targets
    /// portable-pty's try_wait errors transiently (or persistently, ECHILD) on a
    /// healthy child, and treating that as an exit kills the terminal the user is
    /// looking at. Callers tolerate a bounded streak of errors before believing them.
    fn try_wait_code(&mut self) -> Result<Option<i32>, ()> {
        match self {
            ChildKind::Pty(c) => match c.try_wait() {
                Ok(Some(s)) => Ok(Some(s.exit_code() as i32)),
                Ok(None) => Ok(None),
                Err(_) => Err(()),
            },
            ChildKind::Pipe(c) => match c.try_wait() {
                Ok(Some(s)) => Ok(Some(s.code().unwrap_or(-1))),
                Ok(None) => Ok(None),
                Err(_) => Err(()),
            },
        }
    }
    fn kill(&mut self) {
        match self {
            ChildKind::Pty(c) => {
                let _ = c.kill();
            }
            ChildKind::Pipe(c) => {
                let _ = c.kill();
            }
        }
    }
    fn pid(&self) -> Option<u32> {
        match self {
            ChildKind::Pty(c) => c.process_id(),
            ChildKind::Pipe(c) => Some(c.id()),
        }
    }
    fn is_pty(&self) -> bool {
        matches!(self, ChildKind::Pty(_))
    }
}

struct Term {
    writer: Mutex<Box<dyn Write + Send>>,
    child: Mutex<ChildKind>,
    /// None in pipe mode (no pty to resize).
    master: Mutex<Option<Box<dyn MasterPty + Send>>>,
    /// Retained raw output with monotonic offsets.
    ring: Mutex<Ring>,
    /// Serializes live pushes against subscribe/attach replays so frames
    /// arrive in offset order. Lock order: `push` before `ring`.
    push: Mutex<()>,
    subscribed: AtomicBool,
    exited: Mutex<Option<ExitRec>>,
    owner: Mutex<Owner>,
    shell: String,
    cwd: String,
    cols: u16,
    rows: u16,
    created_ms: u64,
}

impl Term {
    fn state(&self) -> (bool, Option<i32>) {
        let e = crate::lock_recover(&self.exited);
        (e.is_some(), e.as_ref().map(|x| x.code))
    }
}

pub struct TerminalService {
    orphan_kill_ms: u64,
    gen: Mutex<u64>,
    sink: Arc<Mutex<Option<super::EventSink>>>,
    next: Mutex<u64>,
    terms: Mutex<HashMap<String, Arc<Term>>>,
}

impl Default for TerminalService {
    fn default() -> Self {
        Self::new()
    }
}

impl TerminalService {
    pub fn new() -> Self {
        Self {
            orphan_kill_ms: ORPHAN_KILL_MS,
            gen: Mutex::new(0),
            sink: Arc::new(Mutex::new(None)),
            next: Mutex::new(0),
            terms: Mutex::new(HashMap::new()),
        }
    }

    fn get(&self, id: &str) -> Result<Arc<Term>, String> {
        self.get_for(id, false)
    }

    /// Look up a terminal for the calling connection (R8 ownership). No caller (agent tools, tests) is
    /// unrestricted. `claim` (attach/subscribe) lets a connection take over an orphaned terminal.
    fn get_for(&self, id: &str, claim: bool) -> Result<Arc<Term>, String> {
        let t = self
            .terms
            .lock()
            .unwrap()
            .get(id)
            .cloned()
            .ok_or_else(|| format!("Terminal not found: {id}"))?;
        let Some(caller) = super::current_conn() else { return Ok(t) };
        let mut o = crate::lock_recover(&t.owner);
        match *o {
            Owner::Open => Ok(t.clone()),
            Owner::Conn(c) if c == caller => Ok(t.clone()),
            Owner::Orphan(_) if claim => {
                *o = Owner::Conn(caller);
                Ok(t.clone())
            }
            _ => Err(format!("Terminal not found: {id}")), // do not reveal other connections' ids
        }
    }

    /// Kill the shell and, on a pty, its whole process group (it leads its own session there).
    /// Pipe-mode children share our process group, so only the child itself is signalled.
    fn kill_tree(t: &Term) {
        let mut c = crate::lock_recover(&t.child);
        // the crate forbids unsafe, so signal the group through kill(1): `kill -KILL -- -<pgid>`
        #[cfg(unix)]
        if c.is_pty() {
            if let Some(pid) = c.pid() {
                if pid > 1 {
                    let _ = std::process::Command::new("kill").args(["-KILL", "--", &format!("-{pid}")]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
                }
            }
        }
        c.kill();
    }

    /// Drop registry entries whose process exited more than 24h ago.
    fn prune(&self) {
        let cutoff = now_ms().saturating_sub(EXIT_RETAIN_MS);
        self.terms
            .lock()
            .unwrap()
            .retain(|_, t| crate::lock_recover(&t.exited).as_ref().map_or(true, |e| e.at_ms >= cutoff));
    }

    #[cfg(test)]
    fn dispose_force(&self, id: &str) {
        self.dispose(id);
    }

    fn dispose(&self, id: &str) {
        if let Some(t) = crate::lock_recover(&self.terms).remove(id) {
            Self::kill_tree(&t);
        }
    }

    fn push_event(&self, event: &str, data: Value) {
        if let Some(f) = crate::lock_recover(&self.sink).as_ref() {
            f("terminal", event, data);
        } else {
            log::debug!(target: "REEV", "terminal: no event sink; dropped {event} frame");
        }
    }

    /// Synchronously mark terminals whose child already exited, so the live cap is not
    /// charged for shells the 25ms exit-watcher has not noticed yet.
    fn reap_exited(&self) {
        for (id, t) in crate::lock_recover(&self.terms).iter() {
            if crate::lock_recover(&t.exited).is_some() {
                continue;
            }
            let code = match crate::lock_recover(&t.child).try_wait_code() {
                Ok(c) => c,
                // a wait error is not an exit; leave the terminal alone
                Err(_) => continue,
            };
            if let Some(code) = code {
                crate::lock_recover(&t.ring).set_cap(EXIT_TAIL);
                *crate::lock_recover(&t.exited) = Some(ExitRec { code, at_ms: now_ms() });
                log::info!(target: "REEV", "terminal: id={id} reaped at create (code={code})");
                self.push_event("exit", json!({"id": id, "exitCode": code}));
            }
        }
    }

    fn create(&self, p: &Value) -> Result<Value, String> {
        self.prune();
        self.reap_exited();
        if crate::lock_recover(&self.terms).values().filter(|t| !t.state().0).count() >= MAX_LIVE_TERMINALS {
            return Err(format!("Too many terminals (max {MAX_LIVE_TERMINALS})"));
        }
        let o = p.as_object().ok_or("params")?;
        let cols = o.get("cols").and_then(Value::as_u64).ok_or("cols")?.max(2) as u16;
        let rows = o.get("rows").and_then(Value::as_u64).ok_or("rows")?.max(2) as u16;
        let cwd_param = o.get("cwd").and_then(Value::as_str);
        let fallback = || {
            let home = std::env::var("HOME").unwrap_or_default();
            if Path::new(&home).is_dir() {
                home
            } else {
                // No usable HOME (common in an Android app process):
                // start at the filesystem root rather than failing to
                // open a terminal at all.
                "/".to_string()
            }
        };
        let cwd = match cwd_param {
            Some(c) if !c.is_empty() => {
                if Path::new(c).is_dir() {
                    c.to_string()
                } else {
                    // A workspace path that does not exist (yet) must not break terminal
                    // startup (the default Android workspace root is created lazily).
                    log::warn!(target: "REEV", "terminal: cwd '{c}' is not a directory; falling back");
                    fallback()
                }
            }
            _ => fallback(),
        };
        let shell = resolve_shell()?;
        self.spawn_terminal(cols, rows, cwd, shell)
    }

    /// Spawn `shell` for a terminal in `cwd`. Preferred backend is a pty (portable-pty); when the pty
    /// cannot be opened or the child dies at startup (seen on some Android targets), fall back to a
    /// plain piped `sh -i` that still streams output through the same ring and event path.
    /// Split from `create` so tests can drive an explicit shell.
    fn spawn_terminal(&self, cols: u16, rows: u16, cwd: String, shell: String) -> Result<Value, String> {
        log::info!(target: "REEV", "terminal: create shell='{shell}' cwd='{cwd}' cols={cols} rows={rows}");
        match self.spawn_pty(cols, rows, &cwd, &shell) {
            Ok(v) => Ok(v),
            Err(e) => {
                log::warn!(target: "REEV", "terminal: pty spawn of '{shell}' failed: {e}; trying piped fallback");
                self.spawn_pipe(cols, rows, &cwd, &shell)
                    .map_err(|e2| format!("pty: {e}; pipe fallback: {e2}"))
            }
        }
    }

    fn spawn_pty(&self, cols: u16, rows: u16, cwd: &str, shell: &str) -> Result<Value, String> {
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| {
                log::warn!(target: "REEV", "terminal: openpty failed: {e}");
                e.to_string()
            })?;
        let mut cmd = CommandBuilder::new(shell);
        cmd.cwd(cwd);
        resolve_terminal_env(&mut cmd);
        // Without HOME a shell cannot expand ~ or find startup files; fall
        // back to the terminal's cwd (Android app processes often lack HOME).
        let home_ok = std::env::var("HOME").map(|h| Path::new(&h).is_dir()).unwrap_or(false);
        if !home_ok {
            cmd.env("HOME", cwd);
        }
        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| format!("Failed to start terminal with shell '{shell}' in '{cwd}': {e}"))?;
        drop(pair.slave);
        let master: Box<dyn MasterPty + Send> = pair.master;
        let reader = master.try_clone_reader().map_err(|e| e.to_string())?;
        let writer = master.take_writer().map_err(|e| e.to_string())?;
        self.wire_terminal(cols, rows, cwd, shell, writer, ChildKind::Pty(child), Some(master), vec![reader])
    }

    /// No-pty backend: `shell -i` with piped stdin/stdout/stderr. Output from both streams is merged
    /// into the same offset ring; resize is a no-op in this mode.
    fn spawn_pipe(&self, cols: u16, rows: u16, cwd: &str, shell: &str) -> Result<Value, String> {
        let mut cmd = std::process::Command::new(shell);
        cmd.arg("-i")
            .current_dir(cwd)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        cmd.env_clear();
        for (k, v) in terminal_env(std::env::vars()) {
            cmd.env(k, v);
        }
        let home_ok = std::env::var("HOME").map(|h| Path::new(&h).is_dir()).unwrap_or(false);
        if !home_ok {
            cmd.env("HOME", cwd);
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to start piped shell '{shell}' in '{cwd}': {e}"))?;
        let stdin = child.stdin.take().ok_or("piped shell has no stdin")?;
        let stdout = child.stdout.take().ok_or("piped shell has no stdout")?;
        let stderr = child.stderr.take().ok_or("piped shell has no stderr")?;
        self.wire_terminal(
            cols,
            rows,
            cwd,
            shell,
            Box::new(stdin),
            ChildKind::Pipe(child),
            None,
            vec![Box::new(stdout), Box::new(stderr)],
        )
    }

    /// Register the terminal, start the reader and exit-watcher threads, and fail fast when the shell
    /// dies at startup (bad env, missing libs, W^X violations): report the exit code and whatever it
    /// printed instead of leaving a silent dead terminal behind.
    #[allow(clippy::too_many_arguments)]
    fn wire_terminal(
        &self,
        cols: u16,
        rows: u16,
        cwd: &str,
        shell: &str,
        writer: Box<dyn Write + Send>,
        child: ChildKind,
        master: Option<Box<dyn MasterPty + Send>>,
        readers: Vec<Box<dyn Read + Send>>,
    ) -> Result<Value, String> {
        let mode = if child.is_pty() { "pty" } else { "pipe" };
        let id = {
            let mut n = crate::lock_recover(&self.next);
            let id = n.to_string();
            *n += 1;
            id
        };
        let term = Arc::new(Term {
            writer: Mutex::new(writer),
            child: Mutex::new(child),
            master: Mutex::new(master),
            ring: Mutex::new(Ring::new(LIVE_CAP)),
            push: Mutex::new(()),
            // Live frames push by default: the hub's sink already delivers only to connections
            // subscribed to the `terminal` channel (the shell subscribes at the channel level and
            // never calls terminal/subscribe). `unsubscribe` opts back out.
            subscribed: AtomicBool::new(true),
            exited: Mutex::new(None),
            owner: Mutex::new(super::current_conn().map_or(Owner::Open, Owner::Conn)),
            shell: shell.to_string(),
            cwd: cwd.to_string(),
            cols,
            rows,
            created_ms: now_ms(),
        });
        crate::lock_recover(&self.terms).insert(id.clone(), term.clone());

        // Reader threads: raw bytes into the offset ring; live frames push only
        // while subscribed (the ring always keeps the bounded buffer).
        for reader in readers {
            self.spawn_reader(reader, term.clone(), id.clone());
        }
        // Exit watcher thread: records the exit, shrinks the ring to the tail.
        let exit_term = term.clone();
        let sink_e = self.sink.clone();
        let id_e = id.clone();
        std::thread::spawn(move || {
            // try_wait loop so dispose()/kill can take the child lock.
            let mut err_streak = 0u32;
            let code = loop {
                {
                    let mut child = crate::lock_recover(&exit_term.child);
                    match child.try_wait_code() {
                        Ok(Some(code)) => break code,
                        Ok(None) => {
                            err_streak = 0;
                        }
                        Err(_) => {
                            // tolerate a wait-error streak (~5s at 25ms ticks) before
                            // believing the child is gone; a transient error must not
                            // condemn a live terminal
                            err_streak += 1;
                            if err_streak >= 200 {
                                break -1;
                            }
                        }
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            };
            // lock order is push -> ring -> exited everywhere (reap_exited matches)
            let _g = crate::lock_recover(&exit_term.push);
            crate::lock_recover(&exit_term.ring).set_cap(EXIT_TAIL);
            {
                let mut exited = crate::lock_recover(&exit_term.exited);
                if exited.is_some() {
                    // reap_exited() (create-time cap accounting) already recorded and announced it
                    return;
                }
                *exited = Some(ExitRec {
                    code,
                    at_ms: now_ms(),
                });
            }
            log::info!(target: "REEV", "terminal: id={id_e} exited code={code}");
            if let Some(f) = crate::lock_recover(&sink_e).as_ref() {
                f("terminal", "exit", json!({"id": id_e, "exitCode": code}));
            }
        });

        std::thread::sleep(std::time::Duration::from_millis(200));
        // copy the record out first so the exited lock is never held while the ring lock is taken
        let early_exit = *crate::lock_recover(&term.exited);
        if let Some(rec) = early_exit {
            let tail = String::from_utf8_lossy(&crate::lock_recover(&term.ring).tail(512)).trim().to_string();
            crate::lock_recover(&self.terms).remove(&id);
            let err = if tail.is_empty() {
                format!("Terminal shell '{shell}' exited immediately (code {})", rec.code)
            } else {
                format!("Terminal shell '{shell}' exited immediately (code {}): {tail}", rec.code)
            };
            log::warn!(target: "REEV", "terminal: {err}");
            return Err(err);
        }

        log::info!(target: "REEV", "terminal: created id={id} mode={mode} shell='{shell}' cwd='{cwd}'");
        Ok(json!({
            "id": id,
            "shell": term.shell,
            "mode": mode,
            "fontFamily": "monospace",
            "fontFamilySource": "fallback",
        }))
    }

    fn spawn_reader(&self, mut reader: Box<dyn Read + Send>, term: Arc<Term>, id: String) {
        let sink_r = self.sink.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 8192];
            let (mut win_start, mut win_bytes) = (std::time::Instant::now(), 0usize);
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        win_bytes += n;
                        if win_bytes >= OUTPUT_RATE_CAP {
                            let el = win_start.elapsed();
                            if el < std::time::Duration::from_secs(1) {
                                std::thread::sleep(std::time::Duration::from_secs(1) - el);
                            }
                            win_start = std::time::Instant::now();
                            win_bytes = 0;
                        } else if win_start.elapsed() >= std::time::Duration::from_secs(1) {
                            win_start = std::time::Instant::now();
                            win_bytes = n;
                        }
                        let chunk = &buf[..n];
                        // Lock order push -> ring, matching subscribe/attach.
                        let _g = crate::lock_recover(&term.push);
                        let offset = crate::lock_recover(&term.ring).append(chunk);
                        if term.subscribed.load(Ordering::SeqCst) {
                            if let Some(f) = crate::lock_recover(&sink_r).as_ref() {
                                log::debug!(target: "REEV", "terminal: push data id={id} offset={offset} bytes={n}");
                                f(
                                    "terminal",
                                    "data",
                                    json!({"id": id, "offset": offset, "data": B64.encode(chunk)}),
                                );
                            } else {
                                log::debug!(target: "REEV", "terminal: no event sink; buffered id={id} offset={offset} bytes={n}");
                            }
                        }
                    }
                }
            }
        });
    }

    /// Non-destructive poll: `read {id, fromOffset?}` ->
    /// `{offset, data(base64), nextOffset, exited, exitCode}`. Default
    /// `fromOffset` is the oldest retained byte (the full tail).
    fn read(&self, p: &Value) -> Result<Value, String> {
        let o = p.as_object().ok_or("params")?;
        let id = req_str(o, "id").map_err(|e| e.1)?;
        let from = o.get("fromOffset").and_then(Value::as_u64);
        let t = self.get(&id)?;
        let ring = crate::lock_recover(&t.ring);
        let (start, bytes) = ring.read_from(from.unwrap_or_else(|| ring.base()));
        let next = ring.next_offset();
        drop(ring);
        let (exited, exit_code) = t.state();
        log::debug!(target: "REEV", "terminal: read id={id} from={from:?} bytes={} next={next}", bytes.len());
        Ok(json!({
            "offset": start,
            "data": B64.encode(bytes),
            "nextOffset": next,
            "exited": exited,
            "exitCode": exit_code,
        }))
    }

    /// `subscribe {id, fromOffset?}`: replay retained output from `fromOffset`
    /// (default: oldest retained) as `{offset, data}` frames, then push live
    /// frames. `attach` is the same operation (registry/reattach wording).
    /// New terminals already live-push (channel-level `host/_subscribe` is the
    /// shell's only subscription), and a live-pushing terminal skips the
    /// replay: those bytes already went out as live frames, so replaying them
    /// would duplicate output and break offset order.
    fn subscribe(&self, p: &Value) -> Result<Value, String> {
        self.prune();
        let o = p.as_object().ok_or("params")?;
        let id = req_str(o, "id").map_err(|e| e.1)?;
        let from = o.get("fromOffset").and_then(Value::as_u64);
        let t = self.get_for(&id, true)?;
        // push -> ring lock order; subscribing under the push lock keeps the
        // replay strictly older than any live frame.
        let _g = crate::lock_recover(&t.push);
        let (base, next, replay) = {
            let ring = crate::lock_recover(&t.ring);
            let (start, bytes) = ring.read_from(from.unwrap_or_else(|| ring.base()));
            (ring.base(), ring.next_offset(), (start, bytes))
        };
        let was = t.subscribed.swap(true, Ordering::SeqCst);
        log::debug!(target: "REEV", "terminal: subscribe id={id} already_live={was} from={from:?}");
        if !was {
            let (start, bytes) = replay;
            for (i, chunk) in bytes.chunks(REPLAY_CHUNK).enumerate() {
                self.push_event(
                    "data",
                    json!({
                        "id": id,
                        "offset": start + (i * REPLAY_CHUNK) as u64,
                        "data": B64.encode(chunk),
                    }),
                );
            }
        }
        let (exited, exit_code) = t.state();
        Ok(json!({
            "id": id,
            "baseOffset": base,
            "nextOffset": next,
            "exited": exited,
            "exitCode": exit_code,
        }))
    }

    /// Registry listing (terminal-gaps item 2), including exited processes
    /// retained for 24h. Shared with the agent's background-job tool.
    fn list(&self) -> Value {
        self.prune();
        let terms = crate::lock_recover(&self.terms);
        let mut out: Vec<Value> = terms
            .iter()
            .filter(|(_, t)| match (super::current_conn(), *crate::lock_recover(&t.owner)) {
                (Some(c), Owner::Conn(o)) => c == o,
                _ => true,
            })
            .map(|(id, t)| {
                let e = crate::lock_recover(&t.exited);
                let (base, next) = {
                    let ring = crate::lock_recover(&t.ring);
                    (ring.base(), ring.next_offset())
                };
                json!({
                    "id": id,
                    "shell": t.shell,
                    "cwd": t.cwd,
                    "cols": t.cols,
                    "rows": t.rows,
                    "createdAt": t.created_ms,
                    "exited": e.is_some(),
                    "exitCode": e.as_ref().map(|x| x.code),
                    "exitedAt": e.as_ref().map(|x| x.at_ms),
                    "baseOffset": base,
                    "nextOffset": next,
                })
            })
            .collect();
        out.sort_by_key(|t| t["id"].as_str().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0));
        json!({ "terminals": out })
    }
}

impl Service for TerminalService {
    fn channel(&self) -> &'static str {
        "terminal"
    }

    fn set_event_sink(&self, sink: super::EventSink) {
        *crate::lock_recover(&self.sink) = Some(sink);
    }

    fn connection_closed(&self, conn: u64) {
        let owned: Vec<Arc<Term>> = self
            .terms
            .lock()
            .unwrap()
            .values()
            .filter(|t| *crate::lock_recover(&t.owner) == Owner::Conn(conn))
            .cloned()
            .collect();
        for t in owned {
            let g = {
                let mut n = crate::lock_recover(&self.gen);
                *n += 1;
                *n
            };
            *crate::lock_recover(&t.owner) = Owner::Orphan(g);
            t.subscribed.store(false, Ordering::SeqCst);
            let ms = self.orphan_kill_ms;
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(ms));
                // still orphaned by the same disconnect (no connection re-attached) and alive: kill
                if *crate::lock_recover(&t.owner) == Owner::Orphan(g) && !t.state().0 {
                    TerminalService::kill_tree(&t);
                }
            });
        }
    }

    fn commands(&self) -> &'static [&'static str] {
        &[
            "create",
            "write",
            "resize",
            "dispose",
            "read",
            "subscribe",
            "unsubscribe",
            "list",
            "attach",
            "kill",
        ]
    }

    fn call(&self, cmd: &str, p: Value) -> SvcResult {
        match self.call_inner(cmd, p) {
            Ok(v) => Ok(v),
            Err(e) => Err(terr(e)),
        }
    }
}

impl TerminalService {
    fn call_inner(&self, cmd: &str, p: Value) -> Result<Value, String> {
        match cmd {
            "create" => self.create(&p),
            "write" => {
                let o = p.as_object().ok_or("params")?;
                let id = req_str(o, "id").map_err(|e| e.1)?;
                let data = req_str(o, "data").map_err(|e| e.1)?;
                let t = self.get(&id)?;
                let mut w = crate::lock_recover(&t.writer);
                w.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
                w.flush().map_err(|e| e.to_string())?;
                log::debug!(target: "REEV", "terminal: write id={id} bytes={}", data.len());
                Ok(Value::Null)
            }
            "resize" => {
                let o = p.as_object().ok_or("params")?;
                let id = req_str(o, "id").map_err(|e| e.1)?;
                let cols = o.get("cols").and_then(Value::as_u64).ok_or("cols")? as u16;
                let rows = o.get("rows").and_then(Value::as_u64).ok_or("rows")? as u16;
                let t = self.get(&id)?;
                if let Some(m) = crate::lock_recover(&t.master).as_mut() {
                    m.resize(PtySize {
                        rows,
                        cols,
                        pixel_width: 0,
                        pixel_height: 0,
                    })
                    .map_err(|e| e.to_string())?;
                } else {
                    // pipe mode: no pty to resize
                    log::debug!(target: "REEV", "terminal: resize ignored in pipe mode id={id}");
                }
                Ok(Value::Null)
            }
            "read" => self.read(&p),
            "subscribe" | "attach" => self.subscribe(&p),
            "unsubscribe" => {
                let o = p.as_object().ok_or("params")?;
                let id = req_str(o, "id").map_err(|e| e.1)?;
                let t = self.get(&id)?;
                t.subscribed.store(false, Ordering::SeqCst);
                Ok(Value::Null)
            }
            "list" => Ok(self.list()),
            // Kill the process but keep the registry entry, exit code and tail.
            "kill" => {
                let o = p.as_object().ok_or("params")?;
                let id = req_str(o, "id").map_err(|e| e.1)?;
                let t = self.get(&id)?;
                // Already exited: nothing to kill (a reaped child errors ESRCH).
                if t.state().0 {
                    return Ok(Value::Null);
                }
                Self::kill_tree(&t);
                Ok(Value::Null)
            }
            // Remove the registry entry entirely (killing the process if alive).
            "dispose" => {
                let o = p.as_object().ok_or("params")?;
                let id = req_str(o, "id").map_err(|e| e.1)?;
                self.get(&id)?;
                self.dispose(&id);
                Ok(Value::Null)
            }
            _ => Err(format!("unknown command {cmd}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex as StdMutex;

    fn wait_for(mut f: impl FnMut() -> bool) -> bool {
        for _ in 0..400 {
            if f() {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        false
    }

    fn decode(v: &Value) -> Vec<u8> {
        B64.decode(v["data"].as_str().unwrap()).unwrap()
    }

    #[test]
    fn offsets_read_subscribe_exit_registry() {
        let svc = TerminalService::new();
        let frames: Arc<StdMutex<Vec<Value>>> = Arc::new(StdMutex::new(vec![]));
        let frames_c = frames.clone();
        svc.set_event_sink(Arc::new(move |ch, ev, data| {
            frames_c
                .lock()
                .unwrap()
                .push(json!({"channel": ch, "event": ev, "data": data}));
        }));

        let r = svc
            .call("create", json!({"cols": 80, "rows": 24}))
            .expect("create");
        let id = r["id"].as_str().unwrap().to_string();

        let marker = "reev-term-marker-1";
        svc.call("write", json!({"id": id, "data": format!("printf '{marker}\\n'\n")}))
            .unwrap();

        // Poll read until the marker shows up; read is non-destructive.
        assert!(wait_for(|| {
            svc.call("read", json!({"id": id}))
                .map(|v| String::from_utf8_lossy(&decode(&v)).contains(marker))
                .unwrap_or(false)
        }));
        let first = svc.call("read", json!({"id": id, "fromOffset": 0})).unwrap();
        let second = svc.call("read", json!({"id": id, "fromOffset": 0})).unwrap();
        assert_eq!(first["data"], second["data"], "read must be non-destructive");
        assert_eq!(first["nextOffset"], second["nextOffset"]);

        // Subscribe replays retained bytes with offsets, then live frames push.
        let sub = svc.call("subscribe", json!({"id": id, "fromOffset": 0})).unwrap();
        assert_eq!(sub["baseOffset"], 0);
        assert!(wait_for(|| {
            frames
                .lock()
                .unwrap()
                .iter()
                .filter(|f| f["event"] == "data")
                .any(|f| String::from_utf8_lossy(&decode(&f["data"])).contains(marker))
        }));
        // Live frames push after subscribe.
        let marker2 = "reev-term-marker-2";
        svc.call("write", json!({"id": id, "data": format!("printf '{marker2}\\n'\n")}))
            .unwrap();
        assert!(wait_for(|| {
            frames.lock().unwrap().iter().any(|f| {
                f["event"] == "data" && String::from_utf8_lossy(&decode(&f["data"])).contains(marker2)
            })
        }));
        // Frame offsets are monotonic.
        let offsets: Vec<u64> = frames
            .lock()
            .unwrap()
            .iter()
            .filter(|f| f["event"] == "data")
            .map(|f| f["data"]["offset"].as_u64().unwrap())
            .collect();
        assert!(offsets.windows(2).all(|w| w[0] <= w[1]));

        // Exit: registry keeps exit code and tail.
        svc.call("write", json!({"id": id, "data": "exit 7\n"})).unwrap();
        assert!(wait_for(|| {
            svc.call("list", Value::Null)
                .map(|v| {
                    v["terminals"].as_array().unwrap().iter().any(|t| {
                        t["id"] == id && t["exited"] == true && t["exitCode"] == 7
                    })
                })
                .unwrap_or(false)
        }));
        let att = svc.call("attach", json!({"id": id})).unwrap();
        assert_eq!(att["exited"], true);
        assert_eq!(att["exitCode"], 7);
        assert!(wait_for(|| {
            frames.lock().unwrap().iter().any(|f| {
                f["event"] == "exit" && f["data"]["id"] == id && f["data"]["exitCode"] == 7
            })
        }));

        // kill on an exited process is a no-op; dispose removes the entry.
        svc.call("kill", json!({"id": id})).unwrap();
        svc.call("dispose", json!({"id": id})).unwrap();
        let list = svc.call("list", Value::Null).unwrap();
        assert!(list["terminals"].as_array().unwrap().is_empty());
        assert!(svc.call("read", json!({"id": id})).is_err());
    }

    #[test]
    fn unsubscribe_stops_push_but_keeps_buffering() {
        let svc = TerminalService::new();
        let frames: Arc<StdMutex<Vec<Value>>> = Arc::new(StdMutex::new(vec![]));
        let frames_c = frames.clone();
        svc.set_event_sink(Arc::new(move |ch, ev, data| {
            frames_c
                .lock()
                .unwrap()
                .push(json!({"channel": ch, "event": ev, "data": data}));
        }));
        let r = svc.call("create", json!({"cols": 80, "rows": 24})).unwrap();
        let id = r["id"].as_str().unwrap().to_string();
        svc.call("subscribe", json!({"id": id})).unwrap();
        svc.call("unsubscribe", json!({"id": id})).unwrap();

        let marker = "reev-term-marker-3";
        svc.call("write", json!({"id": id, "data": format!("printf '{marker}\\n'\n")}))
            .unwrap();
        // Buffered despite no subscription...
        assert!(wait_for(|| {
            svc.call("read", json!({"id": id}))
                .map(|v| String::from_utf8_lossy(&decode(&v)).contains(marker))
                .unwrap_or(false)
        }));
        // ...and never pushed.
        assert!(!frames.lock().unwrap().iter().any(|f| {
            f["event"] == "data" && String::from_utf8_lossy(&decode(&f["data"])).contains(marker)
        }));

        // Resubscribing from offset 0 replays what was buffered meanwhile.
        svc.call("subscribe", json!({"id": id, "fromOffset": 0})).unwrap();
        assert!(wait_for(|| {
            frames.lock().unwrap().iter().any(|f| {
                f["event"] == "data" && String::from_utf8_lossy(&decode(&f["data"])).contains(marker)
            })
        }));
        svc.call("dispose", json!({"id": id})).unwrap();
    }

    #[test]
    fn pipe_backend_streams_output_and_exit_without_pty() {
        let svc = TerminalService::new();
        let frames: Arc<StdMutex<Vec<Value>>> = Arc::new(StdMutex::new(vec![]));
        let frames_c = frames.clone();
        svc.set_event_sink(Arc::new(move |ch, ev, data| {
            frames_c
                .lock()
                .unwrap()
                .push(json!({"channel": ch, "event": ev, "data": data}));
        }));
        let cwd = std::env::temp_dir().to_string_lossy().into_owned();
        let r = svc.spawn_pipe(80, 24, &cwd, "/bin/sh").expect("pipe spawn");
        assert_eq!(r["mode"], "pipe");
        let id = r["id"].as_str().unwrap().to_string();

        let marker = "reev-pipe-marker-1";
        svc.call("write", json!({"id": id, "data": format!("printf '{marker}\\n'\n")}))
            .unwrap();
        // buffered for read...
        assert!(wait_for(|| {
            svc.call("read", json!({"id": id}))
                .map(|v| String::from_utf8_lossy(&decode(&v)).contains(marker))
                .unwrap_or(false)
        }));
        // ...and pushed live without any terminal/subscribe call
        assert!(wait_for(|| {
            frames.lock().unwrap().iter().any(|f| {
                f["event"] == "data" && String::from_utf8_lossy(&decode(&f["data"])).contains(marker)
            })
        }));
        // stderr is merged into the same stream
        svc.call("write", json!({"id": id, "data": "echo reev-pipe-err-1 >&2\n"}))
            .unwrap();
        assert!(wait_for(|| {
            svc.call("read", json!({"id": id}))
                .map(|v| String::from_utf8_lossy(&decode(&v)).contains("reev-pipe-err-1"))
                .unwrap_or(false)
        }));
        // resize is a no-op in pipe mode, not an error
        svc.call("resize", json!({"id": id, "cols": 100, "rows": 40})).unwrap();
        // exit code and event still flow
        svc.call("write", json!({"id": id, "data": "exit 5\n"})).unwrap();
        assert!(wait_for(|| {
            frames.lock().unwrap().iter().any(|f| {
                f["event"] == "exit" && f["data"]["id"] == id && f["data"]["exitCode"] == 5
            })
        }));
        let att = svc.call("attach", json!({"id": id})).unwrap();
        assert_eq!(att["exitCode"], 5);
        svc.call("dispose", json!({"id": id})).unwrap();
    }

    #[test]
    fn spawn_terminal_falls_back_to_pipe_and_reports_both_errors() {
        let svc = TerminalService::new();
        let err = svc
            .spawn_terminal(80, 24, "/tmp".into(), "/reev-no-such-shell".into())
            .unwrap_err();
        assert!(err.contains("pty:"), "{err}");
        assert!(err.contains("pipe fallback"), "{err}");
    }

    #[test]
    fn create_live_pushes_without_terminal_subscribe() {
        // The Dart shell's flow: channel-level host/_subscribe only, no per-terminal subscribe.
        let svc = TerminalService::new();
        let frames: Arc<StdMutex<Vec<Value>>> = Arc::new(StdMutex::new(vec![]));
        let frames_c = frames.clone();
        svc.set_event_sink(Arc::new(move |ch, ev, data| {
            frames_c
                .lock()
                .unwrap()
                .push(json!({"channel": ch, "event": ev, "data": data}));
        }));
        let r = svc.call("create", json!({"cols": 80, "rows": 24})).expect("create");
        let id = r["id"].as_str().unwrap().to_string();
        let marker = "reev-live-marker-1";
        svc.call("write", json!({"id": id, "data": format!("printf '{marker}\\n'\n")}))
            .unwrap();
        assert!(wait_for(|| {
            frames.lock().unwrap().iter().any(|f| {
                f["event"] == "data" && f["data"]["id"] == id && String::from_utf8_lossy(&decode(&f["data"])).contains(marker)
            })
        }), "live frames must flow without host/terminal/subscribe");
        svc.call("dispose", json!({"id": id})).unwrap();
    }

    #[test]
    fn unknown_terminal_errors() {
        let svc = TerminalService::new();
        let (code, _) = svc.call("read", json!({"id": "nope"})).unwrap_err();
        assert_eq!(code, "fault.terminal.failed");
        assert!(svc.call("kill", json!({"id": "nope"})).is_err());
        assert!(svc.call("subscribe", json!({"id": "nope"})).is_err());
    }

    #[test]
    fn terminal_env_fills_missing_path() {
        let vars = [("HOME", "/h")];
        let e = terminal_env(vars.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        assert_eq!(e["PATH"], default_path());
        let vars = [("PATH", "/custom/bin")];
        let e = terminal_env(vars.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        assert_eq!(e["PATH"], "/custom/bin");
    }

    #[test]
    fn early_shell_exit_is_an_error_with_output() {
        let dir = std::env::temp_dir().join(format!("reev-term-die-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("die.sh");
        std::fs::write(&script, "#!/bin/sh\necho reev-boom-msg\nexit 3\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let svc = TerminalService::new();
        let err = svc
            .spawn_terminal(80, 24, dir.to_string_lossy().into_owned(), script.to_string_lossy().into_owned())
            .unwrap_err();
        assert!(err.contains("exited immediately"), "{err}");
        assert!(err.contains("code 3"), "{err}");
        assert!(err.contains("reev-boom-msg"), "{err}");
    }

    #[test]
    fn terminal_env_is_an_allow_list() {
        let vars = [("HOME", "/h"), ("PATH", "/bin"), ("LC_TIME", "en"), ("PROOT_TMP_DIR", "/t"), ("REEV_TOKEN", "x"), ("OPENAI_API_KEY", "k"), ("REEV_SSH_PASSWORD", "p"), ("AWS_SECRET_ACCESS_KEY", "s")];
        let e = terminal_env(vars.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        for k in ["HOME", "PATH", "LC_TIME", "PROOT_TMP_DIR", "TERM", "COLORTERM"] {
            assert!(e.contains_key(k), "{k} kept");
        }
        for k in ["REEV_TOKEN", "OPENAI_API_KEY", "REEV_SSH_PASSWORD", "AWS_SECRET_ACCESS_KEY"] {
            assert!(!e.contains_key(k), "{k} must not leak");
        }
        assert_eq!(e["LANG"], "C.UTF-8");
    }

    #[test]
    fn child_environment_has_no_hub_secrets() {
        std::env::set_var("REEV_TEST_CANARY_TOKEN", "canary-123");
        let svc = TerminalService::new();
        let id = svc.call("create", json!({"cols": 80, "rows": 24})).unwrap()["id"].as_str().unwrap().to_string();
        svc.call("write", json!({"id": id, "data": "echo CANARY=[$REEV_TEST_CANARY_TOKEN]\n"})).unwrap();
        assert!(wait_for(|| svc.call("read", json!({"id": id})).map(|v| String::from_utf8_lossy(&decode(&v)).contains("CANARY=[]")).unwrap_or(false)));
        let all = String::from_utf8_lossy(&decode(&svc.call("read", json!({"id": id})).unwrap())).to_string();
        assert!(!all.contains("canary-123"), "{all}");
        svc.call("dispose", json!({"id": id})).unwrap();
    }

    #[test]
    fn caps_ownership_and_orphan_kill() {
        let mut svc = TerminalService::new();
        svc.orphan_kill_ms = 200;
        // connection 1 creates 8, the 9th is refused
        let mut ids = vec![];
        for _ in 0..MAX_LIVE_TERMINALS {
            ids.push(crate::services::with_conn(1, || svc.call("create", json!({"cols": 80, "rows": 24}))).unwrap()["id"].as_str().unwrap().to_string());
        }
        assert!(crate::services::with_conn(1, || svc.call("create", json!({"cols": 80, "rows": 24}))).is_err());
        // another connection cannot see or drive them; the owner can
        assert!(crate::services::with_conn(2, || svc.call("write", json!({"id": ids[0], "data": "x"}))).is_err());
        assert!(crate::services::with_conn(2, || svc.call("kill", json!({"id": ids[0]}))).is_err());
        assert_eq!(crate::services::with_conn(2, || svc.call("list", Value::Null)).unwrap()["terminals"].as_array().unwrap().len(), 0);
        assert!(crate::services::with_conn(1, || svc.call("write", json!({"id": ids[0], "data": "\n"}))).is_ok());
        // disconnect: everyone not re-attached dies; conn 2 re-attaches ids[1] in time
        svc.connection_closed(1);
        assert!(crate::services::with_conn(2, || svc.call("write", json!({"id": ids[1], "data": "\n"}))).is_err(), "orphan needs an explicit attach");
        assert!(crate::services::with_conn(2, || svc.call("attach", json!({"id": ids[1]}))).is_ok());
        assert!(wait_for(|| ids.iter().skip(2).all(|id| svc.get(id).map(|t| t.state().0).unwrap_or(false))), "orphans are killed");
        assert!(!svc.get(&ids[1]).unwrap().state().0, "re-attached terminal survives");
        for id in &ids {
            svc.dispose_force(id);
        }
    }

    #[test]
    fn bad_cwd_falls_back_and_exited_terminals_are_reaped() {
        // Device bug: host/terminal/create {cwd: workspacePath} failed outright when the
        // workspace path did not exist; it must fall back instead of erroring.
        let svc = TerminalService::new();
        let r = svc
            .call("create", json!({"cols": 80, "rows": 24, "cwd": "/definitely/not/a/dir-reev"}))
            .expect("create with a missing cwd must fall back, not fail");
        let id = r["id"].as_str().unwrap().to_string();
        let marker = "reev-term-fallback";
        svc.call("write", json!({"id": id, "data": format!("printf '{marker}\\n'\n")})).unwrap();
        assert!(wait_for(|| svc.call("read", json!({"id": id})).map(|v| String::from_utf8_lossy(&decode(&v)).contains(marker)).unwrap_or(false)));

        // an exited shell is reaped synchronously at the next create, so it cannot
        // charge the live cap before the exit watcher notices
        svc.call("write", json!({"id": id, "data": "exit 0\n"})).unwrap();
        assert!(wait_for(|| {
            svc.reap_exited();
            svc.get(&id).map(|t| t.state().0).unwrap_or(false)
        }), "exited shell is reaped");
        let r2 = svc.call("create", json!({"cols": 80, "rows": 24})).expect("create after reap");
        svc.call("dispose", json!({"id": r2["id"].as_str().unwrap()})).unwrap();
        svc.call("dispose", json!({"id": id})).unwrap();
    }

    #[test]
    fn create_and_existing_survive_agent_bash_group_kill() {
        // Device bug: the Terminal tab broke ("Unable to start terminal") after the agent ran
        // Bash. The agent's Bash children run piped in their own process group and get a
        // group SIGKILL on cancel; a live terminal and later creates must be unaffected.
        let svc = TerminalService::new();
        let id = svc.call("create", json!({"cols": 80, "rows": 24})).unwrap()["id"].as_str().unwrap().to_string();

        for _ in 0..3 {
            let mut c = std::process::Command::new("/bin/sh");
            c.arg("-c")
                .arg("sleep 90")
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null());
            #[cfg(unix)]
            {
                use std::os::unix::process::CommandExt;
                c.process_group(0);
            }
            let mut child = c.spawn().unwrap();
            let pid = child.id();
            // group SIGKILL via the shell builtin (the crate forbids unsafe)
            let st = std::process::Command::new("/bin/sh").arg("-c").arg(format!("kill -KILL -{pid}")).status().unwrap();
            assert!(st.success(), "group kill of the agent-style child failed");
            let _ = child.wait();
        }

        let marker = "reev-term-after-kill";
        svc.call("write", json!({"id": id, "data": format!("printf '{marker}\\n'\n")})).unwrap();
        assert!(wait_for(|| svc.call("read", json!({"id": id})).map(|v| String::from_utf8_lossy(&decode(&v)).contains(marker)).unwrap_or(false)), "pre-existing terminal must survive the kill storm");

        let id2 = svc.call("create", json!({"cols": 80, "rows": 24})).unwrap()["id"].as_str().unwrap().to_string();
        svc.call("write", json!({"id": id2, "data": format!("printf '{marker}2\\n'\n")})).unwrap();
        assert!(wait_for(|| svc.call("read", json!({"id": id2})).map(|v| String::from_utf8_lossy(&decode(&v)).contains(&format!("{marker}2"))).unwrap_or(false)), "fresh terminal after the kill storm");

        svc.call("dispose", json!({"id": id})).unwrap();
        svc.call("dispose", json!({"id": id2})).unwrap();
    }
}

#[cfg(test)]
mod device_e2e {
    use super::*;

    fn wait_for2(mut f: impl FnMut() -> bool) -> bool {
        for _ in 0..200 {
            if f() {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        false
    }

    fn decode2(v: &Value) -> Vec<u8> {
        B64.decode(v["data"].as_str().unwrap()).unwrap()
    }

    /// Device sweep item L: create -> write "ls\n" -> read returns the listing.
    #[test]
    fn create_write_ls_read_output() {
        let svc = TerminalService::new();
        let r = svc.call("create", json!({"cols": 80, "rows": 24})).expect("create");
        let id = r["id"].as_str().unwrap().to_string();
        svc.call("write", json!({"id": id, "data": "touch reev-e2e-sentinel\nls\n"})).unwrap();
        assert!(
            wait_for2(|| {
                svc.call("read", json!({"id": id}))
                    .map(|v| String::from_utf8_lossy(&decode2(&v)).contains("reev-e2e-sentinel"))
                    .unwrap_or(false)
            }),
            "terminal read must return ls output after write"
        );
        // a second live terminal must not reap the first one (create-time reap_exited)
        let r2 = svc.call("create", json!({"cols": 80, "rows": 24})).expect("create 2");
        let id2 = r2["id"].as_str().unwrap().to_string();
        let st = svc.call("read", json!({"id": id})).unwrap();
        assert_eq!(st["exited"], false, "healthy terminal reaped by a later create");
        svc.call("kill", json!({"id": id})).ok();
        svc.call("kill", json!({"id": id2})).ok();
    }
}
