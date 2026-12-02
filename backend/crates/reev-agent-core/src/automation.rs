//! Unattended automation runs: the engine side of the scheduler contract (`scheduler/tick` planner lives in
//! reev-extensions; it only plans and records). The runner starts one tagged, budget-capped, unattended session per
//! directive, parks it when a permission would prompt, and reports the end of the run.
//!
//! Safety rules enforced here (never widened by the run itself):
//! * permission profile -> mode: `readonly`/`restricted` = plan (read-only) / build (asks), `acceptEdits` = edit,
//!   `bypassPermissions` = yolo (needs the automation's explicit `allowBypass`, checked by the store);
//! * the taint rule (external-send tools need approval after untrusted content) applies even in yolo;
//! * a tool call that would prompt parks the run (`needsApproval`) until it is approved/denied or the store cancels it;
//! * budgets (`maxTurns` = model steps, `maxTokens` = input+output+cache-creation tokens, `maxUsd`) stop the run.
use crate::engine::Engine;
use crate::types::{Mode, Part, Role, Usage};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Budget {
    pub max_turns: u64,
    pub max_tokens: u64,
    pub max_usd: f64,
}

/// Per-session state of an unattended run (in memory; a restart ends the run, `recover` marks it failed).
#[derive(Debug, Clone, Default)]
pub struct UnattendedRun {
    pub run_id: String,
    pub budget: Budget,
    pub steps: u64,
    pub outcome: Option<String>,
    pub error: Option<String>,
}

/// `(model_selection, model, usage) -> USD`, from the model's price table. `None` = unpriced.
pub type CostFn = Arc<dyn Fn(Option<&Value>, Option<&str>, &Usage) -> Option<f64> + Send + Sync>;
/// Called when an unattended session needs a permission: `(session_id, what)`.
pub type UnattendedPermFn = Arc<dyn Fn(&str, &str) + Send + Sync>;

pub fn mode_for_profile(profile: &str) -> Mode {
    match profile {
        "bypassPermissions" => Mode::Yolo,
        "acceptEdits" => Mode::Edit,
        "restricted" => Mode::Build,
        _ => Mode::Plan, // readonly and anything unknown: the most restrictive
    }
}

/// What the planner/store side offers the runner (implemented over `reev_extensions::scheduler::Scheduler`).
pub trait AutomationPort: Send + Sync {
    fn recover(&self, now_ms: i64) -> usize;
    fn tick(&self, now_ms: i64) -> Result<Vec<Value>, String>;
    fn run_started(&self, run_id: &str, session_id: &str);
    /// Returns the push notification (`{kind, automationId, runId, body}`) to deliver, if any.
    fn needs_approval(&self, run_id: &str, what: &str, now_ms: i64) -> Option<Value>;
    #[allow(clippy::too_many_arguments)]
    fn run_finished(&self, run_id: &str, status: &str, summary: &str, changed_files: &[String], cost_usd: f64, duration_ms: i64, now_ms: i64) -> Option<Value>;
    /// Current stored status of a run (`running`, `needs_approval`, `cancelled`, ...).
    fn run_status(&self, run_id: &str) -> Option<String>;
    /// Plan with the off-peak window state (`offPeakOnly` automations wait while it is closed).
    fn tick_with(&self, now_ms: i64, _off_peak: bool) -> Result<Vec<Value>, String> { self.tick(now_ms) }
    /// Scheduler-side budget check (`budgetCheck`): the exceeded cap name (`maxTurns`/`maxTokens`/`maxUsd`), if any.
    fn budget_check(&self, _run_id: &str, _turns: u64, _tokens: u64, _usd: f64) -> Option<String> { None }
}
pub type PushSink = Arc<dyn Fn(&Value) + Send + Sync>;

struct Active {
    session_id: String,
    started_ms: u64,
}

pub struct AutomationRunner {
    engine: Engine,
    port: Arc<dyn AutomationPort>,
    push: PushSink,
    active: Mutex<HashMap<String, Active>>, // run_id -> state
    stop: Arc<AtomicBool>,
    off_peak: Mutex<Option<Arc<dyn Fn() -> bool + Send + Sync>>>,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

const EDIT_TOOLS: &[&str] = &["Write", "Edit", "MultiEdit", "NotebookEdit", "write", "edit"];

impl AutomationRunner {
    /// Recovers interrupted runs once and wires the permission listener. Call `spawn(30)` for the timer.
    pub fn new(engine: Engine, port: Arc<dyn AutomationPort>, push: PushSink) -> Arc<Self> {
        let r = Arc::new(Self { engine: engine.clone(), port, push, active: Mutex::default(), stop: Arc::new(AtomicBool::new(false)), off_peak: Mutex::new(None) });
        r.port.recover(now_ms() as i64);
        let w: Weak<Self> = Arc::downgrade(&r);
        let p2 = r.port.clone();
        engine.set_budget_hook(Arc::new(move |run, turns, tokens, usd| p2.budget_check(run, turns, tokens, usd)));
        engine.set_unattended_listener(Arc::new(move |sid, what| {
            if let Some(r) = w.upgrade() {
                r.on_permission(sid, what);
            }
        }));
        r
    }

    /// Off-peak window probe for `tick {offPeak}`; without one the window counts as open.
    pub fn set_off_peak(&self, f: Arc<dyn Fn() -> bool + Send + Sync>) {
        *self.off_peak.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }

    /// Timer thread: `tick` every `every_secs`. Stops with `stop()` or when the runner is dropped.
    pub fn spawn(self: &Arc<Self>, every_secs: u64) {
        let w = Arc::downgrade(self);
        let stop = self.stop.clone();
        std::thread::spawn(move || loop {
            for _ in 0..every_secs.max(1) * 10 {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            match w.upgrade() {
                Some(r) => { r.tick(now_ms() as i64); }
                None => return,
            }
        });
    }
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// One pass: plan, start new runs, then settle the active ones. Returns the number of runs started.
    pub fn tick(&self, now: i64) -> usize {
        let mut started = 0;
        let op = self.off_peak.lock().unwrap_or_else(|e| e.into_inner()).clone().map_or(true, |f| f());
        match self.port.tick_with(now, op) {
            Ok(ds) => {
                for d in ds {
                    self.start_run(&d, now);
                    started += 1;
                }
            }
            Err(e) => eprintln!("reev: scheduler tick failed: {e}"),
        }
        self.settle(now);
        started
    }

    fn deliver(&self, push: Option<Value>) {
        if let Some(p) = push {
            (self.push)(&p);
        }
    }

    fn start_run(&self, d: &Value, now: i64) {
        let run_id = d["runId"].as_str().unwrap_or("").to_string();
        let fail = |why: String| {
            let p = self.port.run_finished(&run_id, "failed", &why, &[], 0.0, 0, now);
            self.deliver(p);
        };
        let ws = d["workspace"].as_str().unwrap_or("");
        let prompt = d["prompt"].as_str().unwrap_or("");
        if run_id.is_empty() || ws.is_empty() || prompt.trim().is_empty() {
            return fail("invalid directive".into());
        }
        let b = &d["budget"];
        let budget = Budget { max_turns: b["maxTurns"].as_f64().unwrap_or(0.0) as u64, max_tokens: b["maxTokens"].as_f64().unwrap_or(0.0) as u64, max_usd: b["maxUsd"].as_f64().unwrap_or(0.0) };
        if budget.max_turns == 0 || budget.max_tokens == 0 || budget.max_usd <= 0.0 {
            return fail("budget caps are mandatory".into()); // never run uncapped
        }
        let mode = mode_for_profile(d["permissionProfile"].as_str().unwrap_or("readonly"));
        let model = d["model"].as_str().map(String::from);
        let title = d["name"].as_str().map(|n| format!("⏱ {n}"));
        let created = self.engine.create_session_ex(ws, model, None, Some(json!({"workspacePath": ws, "workspaceKey": ws})), Some(mode), None, title, None, None);
        let sid = match created.as_ref().ok().and_then(|v| v["sessionId"].as_str()) {
            Some(s) => s.to_string(),
            None => return fail(format!("could not create session: {:?}", created.err().map(|e| e.message))),
        };
        self.engine.mark_unattended(&sid, UnattendedRun { run_id: run_id.clone(), budget, ..Default::default() });
        self.active.lock().unwrap_or_else(|e| e.into_inner()).insert(run_id.clone(), Active { session_id: sid.clone(), started_ms: now_ms() });
        self.port.run_started(&run_id, &sid);
        if let Err(e) = self.engine.send(&sid, prompt) {
            self.active.lock().unwrap_or_else(|e| e.into_inner()).remove(&run_id);
            fail(format!("could not start the run: {}", e.message));
        }
    }

    fn on_permission(&self, sid: &str, what: &str) {
        let run_id = self.active.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(_, a)| a.session_id == sid).map(|(k, _)| k.clone());
        if let Some(r) = run_id {
            let p = self.port.needs_approval(&r, what, now_ms() as i64);
            self.deliver(p);
        }
    }

    /// Approve or deny the permission a parked run waits on. Returns false when nothing was pending.
    pub fn resolve_approval(&self, run_id: &str, allow: bool) -> bool {
        let sid = self.active.lock().unwrap_or_else(|e| e.into_inner()).get(run_id).map(|a| a.session_id.clone());
        let Some(sid) = sid else { return false };
        let ids = self.engine.pending_permission_ids(&sid);
        for id in &ids {
            self.engine.respond(&Value::String(id.clone()), json!({"decision": if allow { "allow" } else { "deny" }}));
        }
        !ids.is_empty()
    }

    fn settle(&self, now: i64) {
        let runs: Vec<(String, String, u64)> = self.active.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|(k, a)| (k.clone(), a.session_id.clone(), a.started_ms)).collect();
        for (run_id, sid, started) in runs {
            let stored = self.port.run_status(&run_id);
            let cancelled = stored.as_deref() == Some("cancelled");
            let Some(snap) = self.engine.unattended_snapshot(&sid) else {
                self.active.lock().unwrap_or_else(|e| e.into_inner()).remove(&run_id);
                continue;
            };
            if cancelled && !snap.done {
                // user cancel or 24h approval timeout: deny what is pending and stop the turn
                for id in self.engine.pending_permission_ids(&sid) {
                    self.engine.respond(&Value::String(id), json!({"decision": "deny"}));
                }
                let _ = self.engine.stop(&sid, true);
                continue; // finishes on a later pass, once the turn thread is idle
            }
            if !snap.done {
                continue;
            }
            let status = if cancelled { "cancelled" } else if snap.outcome == "completed" { "ok" } else { "failed" };
            let summary = if snap.outcome == "completed" || snap.error.is_none() { snap.last_text.clone() } else { snap.error.clone().unwrap_or_default() };
            let dur = (now_ms().saturating_sub(started)) as i64;
            let p = self.port.run_finished(&run_id, status, &summary, &snap.changed_files, snap.cost_usd, dur, now);
            self.active.lock().unwrap_or_else(|e| e.into_inner()).remove(&run_id);
            self.deliver(p);
        }
    }

    pub fn active_runs(&self) -> Vec<String> {
        self.active.lock().unwrap_or_else(|e| e.into_inner()).keys().cloned().collect()
    }
}

/// End-of-run facts read from the session.
#[derive(Debug, Clone)]
pub struct RunSnapshot {
    pub done: bool,
    pub outcome: String,
    pub error: Option<String>,
    pub last_text: String,
    pub changed_files: Vec<String>,
    pub cost_usd: f64,
}

pub(crate) fn changed_files(msgs: &[crate::types::Message]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for m in msgs {
        if m.role != Role::Assistant {
            continue;
        }
        for p in &m.parts {
            if let Part::ToolCall { name, input, .. } = p {
                if EDIT_TOOLS.contains(&name.as_str()) {
                    if let Some(f) = input["file_path"].as_str().or_else(|| input["path"].as_str()) {
                        if !out.iter().any(|x| x == f) {
                            out.push(f.to_string());
                        }
                    }
                }
            }
        }
    }
    out
}
