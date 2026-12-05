//! Command hooks (`HookRunner`). Hooks are the flat list produced by `reev-extensions::hooks::from_legacy`
//! (`{event, matcher?, command, timeout?, async?, enabled?}`), so this crate needs no extra dependency.
//! Per the user ruling hooks run in every mode with NO approval gate; in plan mode they only learn
//! `read_only` (stdin JSON field `read_only` and env `REEV_HOOK_READ_ONLY=1`).
//!
//! Protocol (same as the CLI hooks): the hook gets a JSON object on stdin. Exit 0: stdout is parsed as
//! JSON (`decision:"block"`+`reason`, `continue:false`+`stopReason`, `hookSpecificOutput.additionalContext`),
//! otherwise plain stdout becomes context for UserPromptSubmit. Exit 2: block, stderr is the reason.
//! Any other exit code / spawn failure / timeout: non-blocking.
use crate::traits::{HookEvent, HookOutcome, HookRunner, PermissionHookDecision};
use crate::types::Mode;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

/// How long the output readers get to drain after the child has exited. A hook's output lands
/// before the child exits; a pipe still open after this grace is held by a DESCENDANT the child
/// left behind (a backgrounded shell job, a daemon it spawned). Killing the child does not close
/// pipes its descendants inherited - on some platforms it never closes them at all - so this
/// deadline IS the mechanism that keeps a turn from hanging, not a fallback for the normal case.
/// When the OS does close the pipes, both readers finish long before it and the deadline costs
/// nothing.
///
/// The cost of the grace, stated where the number is: a descendant that legitimately writes to the
/// pipe AFTER the child exits loses that output. Accepted - the hook contract's output is what the
/// child itself printed; anything a daemon writes later was never addressed to this turn.
const PIPE_DRAIN_GRACE: Duration = Duration::from_secs(2);

/// Stalled commands already warned about, keyed `session:command`: a hook whose descendant holds
/// the pipe stalls on EVERY turn that runs it, and a warning that fires every turn is one people
/// learn to ignore. One warning per command per session, no count.
fn warn_stall_once(sid: &str, cmd: &str, pid: u32) {
    use std::sync::OnceLock;
    static SEEN: OnceLock<Mutex<std::collections::HashSet<String>>> = OnceLock::new();
    let key = format!("{sid}:{cmd}");
    let mut seen = SEEN.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    if seen.insert(key) {
        log::warn!(
            "REEV_HOOK `{cmd}` (pid {pid}) exited but its output pipe stayed open past {PIPE_DRAIN_GRACE:?}: a descendant process is holding it. Returning the output read so far; the hook's own exit code still decides the outcome. Further stalls of this hook in this session are not logged."
        );
    }
}

type WorkspaceHooks = Arc<dyn Fn(&str) -> Vec<Value> + Send + Sync>;
pub struct CommandHookRunner {
    hooks: RwLock<Vec<Value>>,
    workspace: RwLock<Option<WorkspaceHooks>>,
}

impl CommandHookRunner {
    pub fn new(hooks: Vec<Value>) -> Arc<Self> {
        Arc::new(Self { hooks: RwLock::new(hooks), workspace: RwLock::new(None) })
    }
    /// Replace the hook list (settings changed).
    pub fn set_hooks(&self, hooks: Vec<Value>) {
        *self.hooks.write().unwrap_or_else(|e| e.into_inner()) = hooks;
    }
}

fn event_name(ev: &HookEvent) -> &'static str {
    match ev {
        HookEvent::UserPromptSubmit { .. } => "UserPromptSubmit",
        HookEvent::PreToolUse { .. } => "PreToolUse",
        HookEvent::PostToolUse { .. } => "PostToolUse",
        HookEvent::PostToolUseFailure { .. } => "PostToolUseFailure",
        HookEvent::PermissionRequest { .. } => "PermissionRequest",
        HookEvent::Stop => "Stop",
        HookEvent::SessionStart { .. } => "SessionStart",
        HookEvent::SessionEnd { .. } => "SessionEnd",
        HookEvent::PreCompact { .. } => "PreCompact",
        HookEvent::Notification { .. } => "Notification",
        HookEvent::SubagentStop { .. } => "SubagentStop",
    }
}

/// Matcher on the tool name: empty / `*` match all, `a|b` alternatives, `*` globs inside a part.
pub fn matcher_matches(matcher: &str, name: &str) -> bool {
    let m = matcher.trim();
    if m.is_empty() || m == "*" {
        return true;
    }
    m.split('|').any(|p| glob(p.trim(), name))
}

fn glob(p: &str, s: &str) -> bool {
    let p: Vec<char> = p.chars().collect();
    let s: Vec<char> = s.chars().collect();
    let (mut i, mut j, mut star, mut mark) = (0, 0, None, 0);
    while j < s.len() {
        if i < p.len() && (p[i] == s[j]) {
            i += 1;
            j += 1;
        } else if i < p.len() && p[i] == '*' {
            star = Some(i);
            mark = j;
            i += 1;
        } else if let Some(st) = star {
            i = st + 1;
            mark += 1;
            j = mark;
        } else {
            return false;
        }
    }
    while i < p.len() && p[i] == '*' {
        i += 1;
    }
    i == p.len()
}

fn payload(ev: &HookEvent, session_id: &str, cwd: &str, read_only: bool, mode: Mode) -> Value {
    let mut v = json!({"session_id": session_id, "cwd": cwd, "hook_event_name": event_name(ev), "read_only": read_only, "mode": format!("{mode:?}").to_lowercase()});
    match ev {
        HookEvent::UserPromptSubmit { prompt } => v["prompt"] = json!(prompt),
        HookEvent::PreToolUse { call } => {
            v["tool_name"] = json!(call.name);
            v["tool_input"] = call.input.clone();
            v["tool_use_id"] = json!(call.id);
        }
        HookEvent::PostToolUse { call, output, is_error } => {
            v["tool_name"] = json!(call.name);
            v["tool_input"] = call.input.clone();
            v["tool_use_id"] = json!(call.id);
            v["tool_response"] = json!({"output": output, "is_error": is_error});
        }
        HookEvent::PostToolUseFailure { call, error, is_interrupt } => {
            v["tool_name"] = json!(call.name);
            v["tool_input"] = call.input.clone();
            v["tool_use_id"] = json!(call.id);
            v["error"] = json!(error);
            v["is_interrupt"] = json!(is_interrupt);
        }
        HookEvent::PermissionRequest { call, reason } => {
            v["tool_name"] = json!(call.name);
            v["tool_input"] = call.input.clone();
            v["tool_use_id"] = json!(call.id);
            v["reason"] = json!(reason);
        }
        HookEvent::Stop => v["stop_hook_active"] = json!(false),
        HookEvent::SessionStart { source } => v["source"] = json!(source),
        HookEvent::SessionEnd { reason } => v["reason"] = json!(reason),
        HookEvent::PreCompact { trigger } => v["trigger"] = json!(trigger),
        HookEvent::Notification { message } => v["message"] = json!(message),
        HookEvent::SubagentStop { description } => v["description"] = json!(description),
    }
    v
}

struct Run {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

fn run_command(cmd: &str, args: Option<&Vec<Value>>, cwd: &str, input: &str, timeout: Duration, read_only: bool, sid: &str) -> Option<Run> {
    let mut c = if let Some(a) = args {
        let mut c = Command::new(cmd);
        for x in a {
            if let Some(s) = x.as_str() {
                c.arg(s);
            }
        }
        c
    } else {
        let mut c = Command::new(crate::hooks::shell());
        c.arg("-c").arg(cmd);
        c
    };
    if !cwd.is_empty() && std::path::Path::new(cwd).is_dir() {
        c.current_dir(cwd);
    }
    c.env("REEV_SESSION_ID", sid).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if read_only {
        c.env("REEV_HOOK_READ_ONLY", "1");
    }
    let mut child = c.spawn().ok()?;
    if let Some(mut si) = child.stdin.take() {
        let data = input.as_bytes().to_vec();
        std::thread::spawn(move || {
            let _ = si.write_all(&data);
        });
    }
    let mut so = child.stdout.take()?;
    let mut se = child.stderr.take()?;
    // Readers append as bytes arrive (not on EOF only), so a pipe a descendant never closes still
    // yields everything the hook actually printed before the deadline. `done` fires once per closed
    // pipe; a send that never comes is what the deadline below exists for.
    let (done, drained) = mpsc::channel::<u8>();
    let out_buf: Arc<Mutex<String>> = Arc::default();
    let err_buf: Arc<Mutex<String>> = Arc::default();
    let pump = |mut pipe: std::process::ChildStdout, buf: Arc<Mutex<String>>, done: mpsc::Sender<u8>| {
        std::thread::spawn(move || {
            let mut chunk = [0u8; 8192];
            loop {
                match pipe.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => buf.lock().unwrap_or_else(|e| e.into_inner()).push_str(&String::from_utf8_lossy(&chunk[..n])),
                    Err(_) => break,
                }
            }
            let _ = done.send(0);
        })
    };
    pump(so, out_buf.clone(), done.clone());
    let se_done = done.clone();
    let err_buf2 = err_buf.clone();
    std::thread::spawn(move || {
        let mut chunk = [0u8; 8192];
        loop {
            match se.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => err_buf2.lock().unwrap_or_else(|e| e.into_inner()).push_str(&String::from_utf8_lossy(&chunk[..n])),
                Err(_) => break,
            }
        }
        let _ = se_done.send(0);
    });
    let end = Instant::now() + timeout;
    let code = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st.code(),
            Ok(None) => {
                if Instant::now() >= end {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(_) => return None,
        }
    };
    // Bounded drain: the child is gone, so its own output is already in the pipes. Wait for both
    // readers, but never past the grace - a descendant can hold them open forever.
    let drain_end = Instant::now() + PIPE_DRAIN_GRACE;
    let mut closed = 0u8;
    let mut stalled = false;
    while closed < 2 {
        let left = drain_end.saturating_duration_since(Instant::now());
        if left.is_zero() || drained.recv_timeout(left).is_err() {
            stalled = true;
            break;
        }
        closed += 1;
    }
    let take = |b: &Arc<Mutex<String>>| b.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if stalled {
        warn_stall_once(sid, cmd, child.id());
    }
    Some(Run { code, stdout: take(&out_buf), stderr: take(&err_buf) })
}

pub(crate) fn shell() -> &'static str {
    for p in ["/bin/sh", "/system/bin/sh", "/usr/bin/sh"] {
        if std::path::Path::new(p).exists() {
            return p;
        }
    }
    "sh"
}

impl HookRunner for CommandHookRunner {
    fn run(&self, ev: &HookEvent, mode: Mode, read_only: bool, session_id: &str, cwd: &str) -> HookOutcome {
        let name = event_name(ev);
        let tool = match ev {
            HookEvent::PreToolUse { call } | HookEvent::PostToolUse { call, .. } | HookEvent::PostToolUseFailure { call, .. } | HookEvent::PermissionRequest { call, .. } => Some(call.name.as_str()),
            _ => None,
        };
        let input = payload(ev, session_id, cwd, read_only, mode).to_string();
        let mut hooks = self.hooks.read().unwrap_or_else(|e| e.into_inner()).clone();
        let provider = self.workspace.read().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(p) = provider {
            hooks.extend(p(cwd)); // only what the provider's trust check let through
        }
        let mut out = HookOutcome::default();
        let mut ctx: Vec<String> = vec![];
        for h in hooks {
            if h["event"].as_str() != Some(name) || h["enabled"].as_bool() == Some(false) {
                continue;
            }
            if let (Some(t), Some(m)) = (tool, h["matcher"].as_str()) {
                if !matcher_matches(m, t) {
                    continue;
                }
            }
            let Some(cmd) = h["command"].as_str() else { continue };
            let timeout = Duration::from_secs_f64(h["timeout"].as_f64().filter(|t| *t > 0.0).unwrap_or(60.0));
            if h["async"].as_bool() == Some(true) {
                let (cmd, cwd, input, sid) = (cmd.to_string(), cwd.to_string(), input.clone(), session_id.to_string());
                let args = h["args"].as_array().cloned();
                std::thread::spawn(move || {
                    let _ = run_command(&cmd, args.as_ref(), &cwd, &input, timeout, read_only, &sid);
                });
                continue;
            }
            let args = h["args"].as_array().cloned();
            let Some(r) = run_command(cmd, args.as_ref(), cwd, &input, timeout, read_only, session_id) else { continue };
            match r.code {
                Some(2) => {
                    let reason = if r.stderr.trim().is_empty() { r.stdout.trim().to_string() } else { r.stderr.trim().to_string() };
                    let reason = if reason.is_empty() { format!("Blocked by {name} hook") } else { reason };
                    if matches!(ev, HookEvent::PermissionRequest { .. }) {
                        out.permission = Some(PermissionHookDecision::Deny(reason));
                    } else {
                        out.block = Some(reason);
                    }
                    break;
                }
                Some(0) => {
                    let so = r.stdout.trim();
                    if so.is_empty() {
                        continue;
                    }
                    if let Ok(j) = serde_json::from_str::<Value>(so) {
                        if matches!(ev, HookEvent::PermissionRequest { .. }) {
                            let d = &j["hookSpecificOutput"]["decision"];
                            if j["continue"] == false {
                                out.permission = Some(PermissionHookDecision::Deny(j["stopReason"].as_str().unwrap_or("Denied by PermissionRequest hook").to_string()));
                                break;
                            }
                            match d["behavior"].as_str() {
                                Some("deny") => {
                                    out.permission = Some(PermissionHookDecision::Deny(d["message"].as_str().unwrap_or("Denied by PermissionRequest hook").to_string()));
                                    break;
                                }
                                // first allow wins unless a later hook denies; keep scanning so a deny is never skipped
                                Some("allow") if out.permission.is_none() => {
                                    out.permission = Some(PermissionHookDecision::Allow { updated_input: d.get("updatedInput").filter(|u| !u.is_null()).cloned() });
                                }
                                _ => {}
                            }
                            continue;
                        }
                        if j["decision"] == "block" || j["continue"] == false {
                            let reason = j["reason"].as_str().or(j["stopReason"].as_str()).unwrap_or("Blocked by hook");
                            out.block = Some(reason.to_string());
                            break;
                        }
                        if let Some(c) = j["hookSpecificOutput"]["additionalContext"].as_str().or(j["additionalContext"].as_str()) {
                            ctx.push(c.to_string());
                        }
                    } else if matches!(ev, HookEvent::UserPromptSubmit { .. } | HookEvent::SessionStart { .. }) {
                        ctx.push(so.to_string());
                    }
                }
                _ => {}
            }
        }
        if !ctx.is_empty() {
            out.context = Some(ctx.join("\n\n"));
        }
        out
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::types::ToolCall;

    fn call(n: &str) -> ToolCall {
        ToolCall { id: "c1".into(), name: n.into(), input: json!({"command": "ls"}) }
    }
    fn r(h: Vec<Value>) -> Arc<CommandHookRunner> {
        CommandHookRunner::new(h)
    }

    #[test]
    fn poisoned_locks_still_work() {
        // a panic while a hook lock is held must not wedge hook evaluation for the rest of
        // the process (panic audit finding #1: poison cascades on Android kill the app session)
        let runner = r(vec![]);
        let r2 = runner.clone();
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let _g = r2.hooks.write().unwrap_or_else(|e| e.into_inner());
            panic!("poison the hooks lock");
        }));
        runner.set_hooks(vec![json!({"event": "SessionStart", "command": "echo hi"})]);
        let out = runner.run(&HookEvent::SessionStart { source: "startup".into() }, Mode::Build, true, "s1", "/tmp");
        assert_eq!(out.context.as_deref(), Some("hi"), "{out:?}");
    }

    #[test]
    fn a_hook_whose_descendant_holds_the_pipe_does_not_hang() {
        // The child exits at once but leaves `sleep 30` holding the stdout/stderr pipes it inherited.
        // Killing the child never closes them, so only the drain deadline can bound the wait - this is
        // the Android-style park: the process is gone, the pipe is not.
        let h = r(vec![json!({"event": "UserPromptSubmit", "command": "echo started; sleep 30 &"})]);
        let t0 = Instant::now();
        let o = h.run(&HookEvent::UserPromptSubmit { prompt: "hi".into() }, Mode::Build, false, "s", "/tmp");
        let took = t0.elapsed();
        assert!(took < Duration::from_secs(10), "the drain deadline must bound the wait, took {took:?}");
        assert_eq!(o.context.as_deref(), Some("started"), "output printed before the stall is kept: {o:?}");
    }

    #[test]
    fn a_large_hook_output_survives_the_stall_path() {
        // 20 KiB, well past one 8 KiB read: a per-chunk append that lost a boundary byte would show
        // up here as a short tail. The descendant then holds the pipe so the stall path is the one
        // under test, not the normal drain.
        let h = r(vec![json!({"event": "UserPromptSubmit", "command": "head -c 20000 /dev/zero | tr '\\0' 'a'; sleep 30 &"})]);
        let o = h.run(&HookEvent::UserPromptSubmit { prompt: "hi".into() }, Mode::Build, false, "big", "/tmp");
        let c = o.context.expect("stdout becomes context");
        assert_eq!(c.len(), 20000, "every byte before the stall is kept, got {}", c.len());
        assert!(c.ends_with('a'), "the tail survives the chunk boundaries");
    }

    #[test]
    fn matcher_rules() {
        assert!(matcher_matches("", "Bash") && matcher_matches("*", "Bash") && matcher_matches("Bash|Edit", "Edit"));
        assert!(matcher_matches("mcp__*", "mcp__x__y") && !matcher_matches("Bash", "Bashful"));
    }

    #[test]
    fn exit2_blocks_pretool_with_stderr_and_matcher_filters() {
        let h = r(vec![json!({"event": "PreToolUse", "matcher": "Bash", "command": "echo 'ممنوع' >&2; exit 2"})]);
        let o = h.run(&HookEvent::PreToolUse { call: call("Bash") }, Mode::Build, false, "s", "/tmp");
        assert_eq!(o.block.as_deref(), Some("ممنوع"));
        let o = h.run(&HookEvent::PreToolUse { call: call("Read") }, Mode::Build, false, "s", "/tmp");
        assert!(o.block.is_none());
    }

    #[test]
    fn stdin_json_and_prompt_context_arabic() {
        let h = r(vec![json!({"event": "UserPromptSubmit", "command": "cat | python3 -c \"import sys,json; d=json.load(sys.stdin); print('سياق: '+d['prompt']+' '+str(d['read_only']))\" 2>/dev/null || (cat >/dev/null; echo fallback)"})]);
        let o = h.run(&HookEvent::UserPromptSubmit { prompt: "ازيك".into() }, Mode::Plan, true, "s", "/tmp");
        let c = o.context.unwrap();
        assert!(c.contains("ازيك") || c.contains("fallback"), "{c}");
    }

    #[test]
    fn json_output_block_and_context_timeout_nonblocking() {
        let h = r(vec![json!({"event": "Stop", "command": "echo '{\"decision\":\"block\",\"reason\":\"كمل\"}'"})]);
        assert_eq!(h.run(&HookEvent::Stop, Mode::Build, false, "s", "/tmp").block.as_deref(), Some("كمل"));
        let h = r(vec![
            json!({"event": "PostToolUse", "command": "echo '{\"hookSpecificOutput\":{\"additionalContext\":\"note\"}}'"}),
            json!({"event": "PostToolUse", "command": "sleep 5", "timeout": 0.2}),
            json!({"event": "PostToolUse", "command": "exit 1"}),
            json!({"event": "PostToolUse", "command": "exit 2", "enabled": false}),
        ]);
        let t = Instant::now();
        let o = h.run(&HookEvent::PostToolUse { call: call("Bash"), output: "x".into(), is_error: false }, Mode::Yolo, false, "s", "/tmp");
        assert!(o.block.is_none() && o.context.as_deref() == Some("note"));
        assert!(t.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn read_only_env_is_set_in_plan() {
        let h = r(vec![json!({"event": "Stop", "command": "[ \"$REEV_HOOK_READ_ONLY\" = 1 ] && echo '{\"decision\":\"block\",\"reason\":\"ro\"}'"})]);
        assert_eq!(h.run(&HookEvent::Stop, Mode::Plan, true, "s", "/tmp").block.as_deref(), Some("ro"));
        assert!(h.run(&HookEvent::Stop, Mode::Build, false, "s", "/tmp").block.is_none());
    }
}

impl CommandHookRunner {
    /// Add workspace-scoped hooks resolved per call from the session cwd (`cwd -> hooks`). The provider is where the
    /// trust check lives: it must return only hooks the user trusted (`reev_extensions::hook_trust::runnable`). Fails
    /// closed: no provider means no workspace hooks.
    pub fn with_workspace_hooks(self: Arc<Self>, provider: Arc<dyn Fn(&str) -> Vec<Value> + Send + Sync>) -> Arc<Self> {
        *self.workspace.write().unwrap_or_else(|e| e.into_inner()) = Some(provider);
        self
    }
}
