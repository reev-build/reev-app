use crate::config::SupervisorConfig;
use crate::policy::{RestartDecision, RestartPolicy};
use crate::tail::Tail;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Stopped,
    Starting(String),
    Ready,
    Crashed { phase: String, detail: String },
}

struct Inner {
    generation: u64,
    state: State,
    child: Option<Child>,
    stopping: bool,
    recovery_scheduled: bool,
    policy: RestartPolicy,
    tail: Tail,
    on_restart: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
}

#[derive(Clone)]
pub struct Supervisor {
    cfg: Arc<SupervisorConfig>,
    inner: Arc<Mutex<Inner>>,
    ready_timeout: Duration,
    /// Scales restart backoff (tests use a small factor).
    backoff_scale: f64,
    spawn_timeout: Duration,
    probe_path: Arc<String>,
}

impl Supervisor {
    pub fn new(cfg: SupervisorConfig) -> Self {
        Self {
            cfg: Arc::new(cfg),
            inner: Arc::new(Mutex::new(Inner {
                generation: 0,
                state: State::Stopped,
                child: None,
                stopping: false,
                recovery_scheduled: false,
                policy: RestartPolicy::default(),
                on_restart: None,
                tail: Tail::default(),
            })),
            ready_timeout: Duration::from_millis(crate::config::READY_TIMEOUT_MS),
            backoff_scale: 1.0,
            spawn_timeout: Duration::from_secs(30),
            probe_path: Arc::new("/api/server-info".into()),
        }
    }
    pub fn with_ready_timeout(mut self, d: Duration) -> Self {
        self.ready_timeout = d;
        self
    }
    pub fn with_spawn_timeout(mut self, d: Duration) -> Self {
        self.spawn_timeout = d;
        self
    }

    pub fn with_backoff_scale(mut self, f: f64) -> Self {
        self.backoff_scale = f;
        self
    }
    pub fn state(&self) -> State {
        self.inner.lock().unwrap().state.clone()
    }
    pub fn tail(&self) -> Vec<String> {
        self.inner.lock().unwrap().tail.snapshot()
    }
    pub fn tail_since(&self, seq: u64) -> (Vec<String>, u64) {
        self.inner.lock().unwrap().tail.since(seq)
    }
    /// Called on every (re)start of the supervised process (initial start and crash recovery alike).
    pub fn set_on_restart(&self, cb: std::sync::Arc<dyn Fn() + Send + Sync>) {
        self.inner.lock().unwrap().on_restart = Some(cb);
    }

    pub fn restart_count(&self) -> u32 {
        self.inner.lock().unwrap().policy.count()
    }
    pub fn pid(&self) -> Option<u32> {
        self.inner.lock().unwrap().child.as_ref().map(|c| c.id())
    }

    fn append(&self, line: &str) {
        self.inner.lock().unwrap().tail.push(line);
    }
    fn is_current(&self, g: u64) -> bool {
        self.inner.lock().unwrap().generation == g
    }
    fn set_phase(&self, g: u64, p: &str) {
        let mut i = self.inner.lock().unwrap();
        if i.generation == g {
            i.state = State::Starting(p.into());
        }
    }
    fn fail(&self, g: u64, reason: String) {
        let mut i = self.inner.lock().unwrap();
        if i.generation == g {
            i.tail.push(&format!("start failed: {reason}"));
            i.state = State::Crashed {
                phase: String::new(),
                detail: reason,
            };
        }
    }

    /// Async start: bumps the generation, so any older start/watch thread becomes inert.
    pub fn start(&self) {
        let (g, cb) = {
            let mut i = self.inner.lock().unwrap();
            i.generation += 1;
            i.stopping = false;
            i.state = State::Starting("spawning".into());
            (i.generation, i.on_restart.clone())
        };
        if let Some(cb) = cb { cb(); }
        let me = self.clone();
        thread::Builder::new()
            .name("reev-node-start".into())
            .spawn(move || me.start_blocking(g))
            .expect("spawn start thread");
    }

    fn start_blocking(&self, g: u64) {
        let missing = self.cfg.paths.missing();
        if !missing.is_empty() {
            self.fail(g, format!("missing runtime file: {}", missing[0].display()));
            return;
        }
        // the Flutter UI replaces the bundled web build; the server only needs the static root to exist
        let _ = std::fs::create_dir_all(self.cfg.paths.web_root());
        if let Err(e) = std::fs::create_dir_all(&self.cfg.paths.workspace) {
            self.fail(g, format!("cannot create workspace: {e}"));
            return;
        }
        // A previous generation's child (never ready, or still running when Start is pressed again)
        // would keep port and data dir. Reap it before spawning.
        let previous = {
            let mut i = self.inner.lock().unwrap();
            if i.generation == g { i.child.take() } else { None }
        };
        if let Some(old) = previous {
            self.terminate_child(old, "replaced by new start");
        }
        {
            let pidfile = crate::orphan::pidfile_path(&self.cfg.paths.files_dir);
            let mut lines: Vec<String> = Vec::new();
            let r = crate::orphan::reap_stale(
                &pidfile,
                &self.cfg.paths.node_binary(),
                self.cfg.port,
                &|pid| {
                    reev_agent_tools::process_tree::terminate_process_tree_and_wait(
                        pid,
                        false,
                        reev_agent_tools::process_tree::TerminateOptions { force_after_ms: 1500, wait_after_force_ms: 1500 },
                    )
                    .len()
                },
                &mut |l| lines.push(l),
            );
            for l in lines {
                self.append(&l);
            }
            if let Err(e) = r {
                self.fail(g, e);
                return;
            }
        }
        // The child's TMPDIR is created here, before the spawn: a TMPDIR that
        // does not exist is a temp write that fails, and the CLI has no way to
        // tell that apart from a full disk.
        let tmp = self.cfg.tmp_dir();
        if let Err(e) = std::fs::create_dir_all(&tmp) {
            self.append(&format!("cli temp dir unavailable ({}): {}", tmp.display(), e));
        }
        let argv = self.cfg.argv();
        let mut cmd = Command::new(&argv[0]);
        cmd.args(&argv[1..])
            .current_dir(&self.cfg.paths.workspace)
            .env_clear()
            .envs(self.cfg.build_env())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let exec_desc = format!("exec={} argc={}", argv[0], argv.len());
        self.append(&format!("spawning: {exec_desc} cwd={}", self.cfg.paths.workspace.display()));
        let timeout = self.spawn_timeout;
        let (tx, rx) = std::sync::mpsc::channel();
        let gen_alive = self.clone();
        thread::Builder::new()
            .name("reev-node-exec".into())
            .spawn(move || {
                let r = cmd.spawn();
                if let Err(std::sync::mpsc::SendError(Ok(mut late))) = tx.send(r) {
                    // receiver gave up (timeout): do not leave an orphan
                    let _ = late.kill();
                    let _ = late.wait();
                    gen_alive.append("late spawn result after timeout; child killed");
                }
            })
            .expect("spawn exec thread");
        let mut child = match rx.recv_timeout(timeout) {
            Ok(Ok(c)) => {
                self.append(&format!("spawned pid={}", c.id()));
                c
            }
            Ok(Err(e)) => {
                self.append(&format!("start failed: {e} ({exec_desc})"));
                self.fail(g, format!("cannot start node: {e} ({exec_desc})"));
                return;
            }
            Err(_) => {
                self.append(&format!("spawn timed out after {}s ({exec_desc})", timeout.as_secs()));
                self.fail(
                    g,
                    format!("spawn timed out after {}s ({exec_desc})", timeout.as_secs()),
                );
                return;
            }
        };
        let out = child.stdout.take();
        let err = child.stderr.take();
        {
            let mut i = self.inner.lock().unwrap();
            if i.generation != g {
                let _ = child.kill();
                let _ = child.wait();
                return;
            }
            let pid = child.id();
            i.child = Some(child);
            if let Err(e) = crate::orphan::write_pidfile(&crate::orphan::pidfile_path(&self.cfg.paths.files_dir), pid) {
                i.tail.push(&format!("pidfile not written: {e}"));
            }
        }
        self.append("spawned node process");
        if let Some(o) = out {
            self.pump(o);
        }
        if let Some(e) = err {
            self.pump(e);
        }
        self.watch_exit(g);
        self.set_phase(g, "waiting");
        self.await_ready(g);
    }

    fn pump<R: Read + Send + 'static>(&self, r: R) {
        let me = self.clone();
        thread::spawn(move || {
            for line in BufReader::new(r).lines().map_while(Result::ok) {
                me.append(&line);
            }
        });
    }

    fn watch_exit(&self, g: u64) {
        let me = self.clone();
        thread::Builder::new()
            .name("reev-node-exit".into())
            .spawn(move || loop {
                thread::sleep(Duration::from_millis(50));
                let mut i = me.inner.lock().unwrap();
                if i.generation != g {
                    return;
                }
                let status = match i.child.as_mut() {
                    Some(c) => match c.try_wait() {
                        Ok(Some(s)) => s,
                        Ok(None) => continue,
                        Err(_) => return,
                    },
                    None => return,
                };
                i.child = None;
                crate::orphan::clear_pidfile(&crate::orphan::pidfile_path(&me.cfg.paths.files_dir));
                if i.stopping {
                    i.state = State::Stopped;
                    drop(i);
                    me.trim_temp();
                    return;
                }
                let code = status.code().unwrap_or(-1);
                {
                    use std::os::unix::process::ExitStatusExt;
                    let sig = status.signal();
                    i.tail.push(&format!("node exited with code {code} signal={sig:?}"));
                }
                drop(i);
                me.trim_temp();
                me.schedule_restart(g, code);
                return;
            })
            .expect("spawn exit watcher");
    }

    /// Clear the CLI's own temp directory. Only ever called once the process
    /// tree that writes there is gone, so a file cannot vanish under a writer.
    fn trim_temp(&self) {
        let dir = self.cfg.tmp_dir();
        let (entries, bytes) = crate::config::trim_cli_tmp(&dir);
        if entries > 0 {
            self.append(&format!(
                "cli temp trimmed: {entries} entr{} / {bytes} bytes ({})",
                if entries == 1 { "y" } else { "ies" },
                dir.display()
            ));
        }
    }

    fn schedule_restart(&self, g: u64, code: i32) {
        let decision = {
            let mut i = self.inner.lock().unwrap();
            if i.generation != g || i.stopping || i.recovery_scheduled {
                return;
            }
            let d = i.policy.on_unexpected_exit();
            match d {
                RestartDecision::GiveUp { attempts } => {
                    i.state = State::Crashed {
                        phase: String::new(),
                        detail: format!(
                            "node stopped after {attempts} recovery attempts (exit={code})"
                        ),
                    };
                }
                RestartDecision::Restart { attempt, delay } => {
                    i.recovery_scheduled = true;
                    i.state = State::Crashed {
                        phase: "recovering".into(),
                        detail: "node exited unexpectedly; restart scheduled".into(),
                    };
                    i.tail.push(&format!(
                        "node recovery scheduled (attempt={attempt}, delayMs={})",
                        delay.as_millis()
                    ));
                }
            }
            d
        };
        if let RestartDecision::Restart { delay, .. } = decision {
            let me = self.clone();
            let d = delay.mul_f64(self.backoff_scale);
            thread::spawn(move || {
                thread::sleep(d);
                {
                    let mut i = me.inner.lock().unwrap();
                    i.recovery_scheduled = false;
                    if i.generation != g || i.stopping {
                        return;
                    }
                }
                // keep the policy counter across the restart: only a ready resets it
                me.start_keep_policy();
            });
        }
    }

    fn start_keep_policy(&self) {
        self.start();
    }

    fn await_ready(&self, g: u64) {
        let deadline = Instant::now() + self.ready_timeout;
        let addr: SocketAddr = ([127, 0, 0, 1], self.cfg.port).into();
        while Instant::now() < deadline && self.is_current(g) {
            {
                let i = self.inner.lock().unwrap();
                if i.child.is_none() {
                    return; // exit watcher owns the failure path
                }
                if i.generation != g {
                    return;
                }
            }
            if probe(addr, &self.probe_path) {
                let mut i = self.inner.lock().unwrap();
                if i.generation != g {
                    return;
                }
                i.state = State::Ready;
                i.policy.on_ready();
                i.tail.push(&format!(
                    "server ready on http://127.0.0.1:{}",
                    self.cfg.port
                ));
                return;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let stopping = self.inner.lock().unwrap().stopping;
        if self.is_current(g) && !stopping && self.state() != State::Ready {
            // Never leave a live, untracked process holding the port: take it, then mark Crashed.
            let orphan = {
                let mut i = self.inner.lock().unwrap();
                if i.generation == g { i.child.take() } else { None }
            };
            self.fail(g, "timed out waiting for local server".into());
            if let Some(c) = orphan {
                self.terminate_child(c, "ready timeout");
            }
        }
    }

    /// Terminate a child we no longer track (replaced generation or ready timeout) so it cannot
    /// keep the port or data dir. Same escalation as `stop`: SIGTERM, 1.5 s grace, SIGKILL.
    fn terminate_child(&self, mut c: Child, why: &str) {
        let pid = c.id();
        let reaper = thread::spawn(move || {
            let end = Instant::now() + Duration::from_secs(5);
            loop {
                match c.try_wait() {
                    Ok(Some(_)) | Err(_) => return,
                    _ if Instant::now() >= end => {
                        let _ = c.kill();
                        let _ = c.wait();
                        return;
                    }
                    _ => thread::sleep(Duration::from_millis(20)),
                }
            }
        });
        let left = reev_agent_tools::process_tree::terminate_process_tree_and_wait(
            pid,
            false,
            reev_agent_tools::process_tree::TerminateOptions { force_after_ms: 1500, wait_after_force_ms: 1500 },
        );
        let _ = reaper.join();
        let pf = crate::orphan::pidfile_path(&self.cfg.paths.files_dir);
        if crate::orphan::read_pidfile(&pf).map_or(false, |(p, _)| p == pid) {
            crate::orphan::clear_pidfile(&pf);
        }
        self.append(&format!("terminated node pid={pid} ({why})"));
        // The tree is verified gone above, so its scratch files are safe to drop.
        self.trim_temp();
        if !left.is_empty() {
            self.append(&format!("node terminate: {} process(es) survived SIGKILL", left.len()));
        }
    }

    /// Orderly stop of the whole process tree: SIGTERM, 1.5s grace, then SIGKILL.
    pub fn stop(&self) {
        let child = {
            let mut i = self.inner.lock().unwrap();
            i.generation += 1;
            i.stopping = true;
            i.recovery_scheduled = false;
            i.state = State::Stopped;
            i.child.take()
        };
        if let Some(mut c) = child {
            // Whole tree (node spawns children): SIGTERM, SIGKILL after the grace, verified by process identity.
            // A reaper thread collects the root's exit status meanwhile so it never lingers as a zombie that the
            // waiter would still count as running.
            let pid = c.id();
            let reaper = thread::spawn(move || {
                let end = Instant::now() + Duration::from_secs(5);
                loop {
                    match c.try_wait() {
                        Ok(Some(_)) | Err(_) => return,
                        _ if Instant::now() >= end => {
                            let _ = c.kill();
                            let _ = c.wait();
                            return;
                        }
                        _ => thread::sleep(Duration::from_millis(20)),
                    }
                }
            });
            let left = reev_agent_tools::process_tree::terminate_process_tree_and_wait(
                pid,
                false,
                reev_agent_tools::process_tree::TerminateOptions { force_after_ms: 1500, wait_after_force_ms: 1500 },
            );
            let _ = reaper.join();
            if !left.is_empty() {
                self.append(&format!("node stop: {} process(es) survived SIGKILL", left.len()));
            }
        }
        self.append("node stopped");
    }
}

/// HTTP/1.0 GET; ready iff status 200.
pub fn probe(addr: SocketAddr, path: &str) -> bool {
    let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_millis(1000)) else {
        return false;
    };
    let _ = s.set_read_timeout(Some(Duration::from_millis(1000)));
    let _ = s.set_write_timeout(Some(Duration::from_millis(1000)));
    if s.write_all(format!("GET {path} HTTP/1.0\r\nHost: 127.0.0.1\r\n\r\n").as_bytes())
        .is_err()
    {
        return false;
    }
    let mut head = [0u8; 16];
    let mut n = 0;
    while n < head.len() {
        match s.read(&mut head[n..]) {
            Ok(0) | Err(_) => break,
            Ok(k) => n += k,
        }
    }
    std::str::from_utf8(&head[..n])
        .map(|h| h.starts_with("HTTP/1.") && h[8..].trim_start().starts_with("200"))
        .unwrap_or(false)
}
