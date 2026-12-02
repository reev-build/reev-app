//! `terminal` channel: port of the original `terminal/terminalService.ts` on
//! `portable-pty` (replacing node-pty). Same shell resolution, env normalization
//! and unsubscribed-output buffering (1 MiB cap, drop-oldest, replay on first read).
//!
//! The original streams output through `onDynamicData`/`onDynamicExit` push events;
//! the hub's event push lands in a later phase (WS RPC contract note), so this port
//! exposes `read {id}` as a documented stopgap that drains the same buffer:
//! `{data, exited, exitCode}`. Buffering and replay order match the original.
use super::{req_str, svc_err, Service, SvcResult};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

const TERMINAL_UNSUBSCRIBED_OUTPUT_MAX: usize = 1_048_576;

fn terr(msg: String) -> (String, String) {
    svc_err("fault.terminal.failed", &msg)
}

fn is_executable(command: &str) -> bool {
    if command.contains('/') || command.contains('\\') {
        return Path::new(command).exists();
    }
    let Some(path_env) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path_env).any(|dir| {
        let p = dir.join(command);
        p.exists() && p.is_file()
    })
}

use std::path::Path;

/// Original `resolveTerminalShell`: $SHELL when executable, then zsh/bash/sh.
fn resolve_shell() -> Result<String, String> {
    let shell_env = std::env::var("SHELL").ok();
    for candidate in [shell_env.as_deref(), Some("/bin/zsh"), Some("/bin/bash"), Some("/bin/sh")]
        .into_iter()
        .flatten()
    {
        if !candidate.is_empty() && is_executable(candidate) {
            return Ok(candidate.to_string());
        }
    }
    Err("No usable shell found for terminal startup".into())
}

fn is_missing_or_c_locale(value: Option<&str>) -> bool {
    let n = value.unwrap_or("").trim().to_uppercase();
    n.is_empty() || n == "C" || n == "POSIX"
}

/// Original `resolveTerminalEnv` (unix branch).
fn resolve_terminal_env(cmd: &mut CommandBuilder) {
    let mut term_env: HashMap<String, String> = std::env::vars().collect();
    term_env.insert("TERM".into(), "xterm-256color".into());
    let color = term_env.get("COLORTERM").cloned().unwrap_or_default();
    term_env.insert(
        "COLORTERM".into(),
        if color.trim().is_empty() { "truecolor".into() } else { color },
    );
    if term_env.get("CI").map(String::as_str) == Some("1")
        && std::env::var("TERM").map(|t| t == "dumb").unwrap_or(false)
    {
        term_env.remove("CI");
    }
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
    for (k, v) in term_env {
        cmd.env(k, v);
    }
}

struct Term {
    writer: Mutex<Box<dyn Write + Send>>,
    child: Mutex<Box<dyn Child + Send + Sync>>,
    master: Mutex<Box<dyn MasterPty + Send>>,
    out: Mutex<Out>,
}

struct Out {
    chunks: VecDeque<String>,
    bytes: usize,
    exited: Option<i32>,
}

pub struct TerminalService {
    sink: Arc<Mutex<Option<super::EventSink>>>,
    next: Mutex<u64>,
    terms: Mutex<HashMap<String, Arc<Term>>>,
}

impl TerminalService {
    pub fn new() -> Self {
        Self {
            sink: Arc::new(Mutex::new(None)),
            next: Mutex::new(0),
            terms: Mutex::new(HashMap::new()),
        }
    }

    fn get(&self, id: &str) -> Result<Arc<Term>, String> {
        self.terms
            .lock()
            .unwrap()
            .get(id)
            .cloned()
            .ok_or_else(|| format!("Terminal not found: {id}"))
    }

    fn dispose(&self, id: &str) {
        if let Some(t) = self.terms.lock().unwrap().remove(id) {
            let _ = t.child.lock().unwrap().kill();
        }
    }

    fn create(&self, p: &Value) -> Result<Value, String> {
        let o = p.as_object().ok_or("params")?;
        let cols = o.get("cols").and_then(Value::as_u64).ok_or("cols")?.max(2) as u16;
        let rows = o.get("rows").and_then(Value::as_u64).ok_or("rows")?.max(2) as u16;
        let cwd_param = o.get("cwd").and_then(Value::as_str);
        let cwd = match cwd_param {
            Some(c) if !c.is_empty() => {
                if !Path::new(c).is_dir() {
                    return Err(format!("Terminal workspace directory is unavailable: {c}"));
                }
                c.to_string()
            }
            _ => {
                let home = std::env::var("HOME").unwrap_or_default();
                if Path::new(&home).is_dir() {
                    home
                } else {
                    return Err(format!("Terminal home directory is unavailable: {home}"));
                }
            }
        };
        let shell = resolve_shell()?;
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| e.to_string())?;
        let mut cmd = CommandBuilder::new(&shell);
        cmd.cwd(&cwd);
        resolve_terminal_env(&mut cmd);
        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| format!("Failed to start terminal with shell '{shell}' in '{cwd}': {e}"))?;
        drop(pair.slave);
        let master: Box<dyn MasterPty + Send> = pair.master;
        let mut reader = master.try_clone_reader().map_err(|e| e.to_string())?;
        let writer = master.take_writer().map_err(|e| e.to_string())?;

        let id = {
            let mut n = self.next.lock().unwrap();
            let id = n.to_string();
            *n += 1;
            id
        };
        let term = Arc::new(Term {
            writer: Mutex::new(writer),
            child: Mutex::new(child),
            master: Mutex::new(master),
            out: Mutex::new(Out {
                chunks: VecDeque::new(),
                bytes: 0,
                exited: None,
            }),
        });
        self.terms.lock().unwrap().insert(id.clone(), term.clone());

        // Reader thread: UTF-8 incremental decode into the bounded buffer.
        let reader_term = term.clone();
        let sink_r = self.sink.clone();
        let id_r = id.clone();
        std::thread::spawn(move || {
            let mut leftover: Vec<u8> = vec![];
            let mut buf = [0u8; 8192];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        leftover.extend_from_slice(&buf[..n]);
                        let valid = match std::str::from_utf8(&leftover) {
                            Ok(_) => leftover.len(),
                            Err(e) => e.valid_up_to(),
                        };
                        if valid > 0 {
                            let text = String::from_utf8_lossy(&leftover[..valid]).into_owned();
                            leftover.drain(..valid);
                            let pushed = match sink_r.lock().unwrap().as_ref() {
                                Some(f) => {
                                    f("terminal", "data", json!({"id": id_r, "data": text}));
                                    true
                                }
                                None => false,
                            };
                            if pushed {
                                continue;
                            }
                            let mut out = reader_term.out.lock().unwrap();
                            out.bytes += text.len();
                            out.chunks.push_back(text);
                            while out.bytes > TERMINAL_UNSUBSCRIBED_OUTPUT_MAX && out.chunks.len() > 1 {
                                if let Some(oldest) = out.chunks.pop_front() {
                                    out.bytes = out.bytes.saturating_sub(oldest.len());
                                }
                            }
                        }
                    }
                }
            }
        });
        // Exit watcher thread.
        let exit_term = term.clone();
        let sink_e = self.sink.clone();
        let id_e = id.clone();
        std::thread::spawn(move || {
            // try_wait loop so dispose() can take the child lock to kill().
            let code = loop {
                {
                    let mut child = exit_term.child.lock().unwrap();
                    match child.try_wait() {
                        Ok(Some(status)) => break status.exit_code() as i32,
                        Ok(None) => {}
                        Err(_) => break -1,
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            };
            exit_term.out.lock().unwrap().exited = Some(code);
            if let Some(f) = sink_e.lock().unwrap().as_ref() {
                f("terminal", "exit", json!({"id": id_e, "exitCode": code}));
            }
        });

        Ok(json!({
            "id": id,
            "shell": shell,
            "fontFamily": "monospace",
            "fontFamilySource": "fallback",
        }))
    }
}

impl Service for TerminalService {
    fn channel(&self) -> &'static str {
        "terminal"
    }

    fn set_event_sink(&self, sink: super::EventSink) {
        *self.sink.lock().unwrap() = Some(sink);
    }

    fn commands(&self) -> &'static [&'static str] {
        &["create", "write", "resize", "dispose", "read"]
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
                let mut w = t.writer.lock().unwrap();
                w.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
                w.flush().map_err(|e| e.to_string())?;
                Ok(Value::Null)
            }
            "resize" => {
                let o = p.as_object().ok_or("params")?;
                let id = req_str(o, "id").map_err(|e| e.1)?;
                let cols = o.get("cols").and_then(Value::as_u64).ok_or("cols")? as u16;
                let rows = o.get("rows").and_then(Value::as_u64).ok_or("rows")? as u16;
                let t = self.get(&id)?;
                t.master
                    .lock()
                    .unwrap()
                    .resize(PtySize {
                        rows,
                        cols,
                        pixel_width: 0,
                        pixel_height: 0,
                    })
                    .map_err(|e| e.to_string())?;
                Ok(Value::Null)
            }
            "dispose" => {
                let o = p.as_object().ok_or("params")?;
                let id = req_str(o, "id").map_err(|e| e.1)?;
                self.dispose(&id);
                Ok(Value::Null)
            }
            // Stopgap for the events phase: drains buffered output, reports exit.
            "read" => {
                let o = p.as_object().ok_or("params")?;
                let id = req_str(o, "id").map_err(|e| e.1)?;
                let t = self.get(&id)?;
                let mut out = t.out.lock().unwrap();
                let data = out.chunks.drain(..).collect::<Vec<_>>().join("");
                out.bytes = 0;
                Ok(json!({
                    "data": data,
                    "exited": out.exited.is_some(),
                    "exitCode": out.exited,
                }))
            }
            _ => Err(format!("unknown command {cmd}")),
        }
    }
}
