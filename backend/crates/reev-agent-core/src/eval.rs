//! Eval harness: run the same tasks through the real engine under different arms and compare success and cost.
//! Built for the reasoning-effort A/B spec (fixed-low, fixed-high, routed per step, routed once per user turn), but
//! the arm is just "how a request's effort is chosen", so any model-side policy fits the same shape.
//!
//! * `RoutedModel` wraps any `ModelClient` (a `ScriptedModel` for offline replay, a real client for live runs). It
//!   types each step from the previous message, picks the arm's effort, forwards the request and records the usage.
//! * `Harness::run` drives one task through an `Engine`, asks the task's checker for success and returns a `RunResult`.
//! * `Report::build` aggregates runs per arm: success rate with a Wilson interval, cost per solved task, cost ratio
//!   against a baseline arm, step-type fractions, reasoning tokens per effort level, cache-creation tokens per step.
//! * `adopt` is the spec's rule: success not lower by more than 3 points AND lower cost per solved task, on >= 30 tasks.
//! Cost counts `reasoning_tokens` as part of `output_tokens` (providers bill them as output), never twice.
use crate::engine::{Engine, EngineConfig};
use crate::traits::{ModelClient, ModelError, ModelEvent, ModelRequest, StopReason};
use crate::types::{Cancel, Part, Role, Usage};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StepType {
    Plan,
    Debug,
    Edit,
    Verify,
    Explore,
}

impl StepType {
    pub fn as_str(self) -> &'static str {
        match self {
            StepType::Plan => "plan",
            StepType::Debug => "debug",
            StepType::Edit => "edit",
            StepType::Verify => "verify",
            StepType::Explore => "explore",
        }
    }
}

/// Step type from the previous tool result (same typing as the spec): first step = plan; an error result = debug;
/// write/edit tools = edit; command tools = verify; everything else (read, grep, glob, ...) = explore.
pub fn classify_step(prev: Option<(&str, bool)>) -> StepType {
    match prev {
        None => StepType::Plan,
        Some((_, true)) => StepType::Debug,
        Some((name, false)) => {
            let n = name.to_ascii_lowercase();
            if n.contains("write") || n.contains("edit") || n.contains("patch") {
                StepType::Edit
            } else if n.contains("bash") || n.contains("shell") || n.contains("exec") || n.contains("test") {
                StepType::Verify
            } else {
                StepType::Explore
            }
        }
    }
}

/// How an arm picks the effort level for a request.
#[derive(Clone)]
pub enum EffortPolicy {
    Fixed(String),
    /// Per step type; a type without an entry leaves the request's own level.
    PerStep(BTreeMap<StepType, String>),
    /// Chosen at the first step of each user turn from the user's text, then held for the whole turn (cache-friendly).
    OncePerTurn(Arc<dyn Fn(&str) -> String + Send + Sync>),
}

#[derive(Clone)]
pub struct Arm {
    pub name: String,
    pub policy: EffortPolicy,
}

impl Arm {
    pub fn fixed(name: &str, level: &str) -> Self {
        Self { name: name.into(), policy: EffortPolicy::Fixed(level.into()) }
    }
    /// The spec's routed arm: plan and debug high, edit medium, explore and verify low.
    pub fn routed(name: &str) -> Self {
        let m = [(StepType::Plan, "high"), (StepType::Debug, "high"), (StepType::Edit, "medium"), (StepType::Explore, "low"), (StepType::Verify, "low")];
        Self { name: name.into(), policy: EffortPolicy::PerStep(m.iter().map(|(k, v)| (*k, v.to_string())).collect()) }
    }
}

#[derive(Debug, Clone, Default)]
pub struct StepRecord {
    pub step_type: Option<StepType>,
    pub effort: Option<String>,
    pub usage: Usage,
    pub ms: u64,
    pub ok: bool,
}

pub struct RoutedModel {
    inner: Arc<dyn ModelClient>,
    arm: Arm,
    steps: Mutex<Vec<StepRecord>>,
    held: Mutex<Option<String>>,
}

impl RoutedModel {
    pub fn new(inner: Arc<dyn ModelClient>, arm: Arm) -> Arc<Self> {
        Arc::new(Self { inner, arm, steps: Mutex::default(), held: Mutex::default() })
    }
    pub fn take_steps(&self) -> Vec<StepRecord> {
        std::mem::take(&mut *self.steps.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

fn last_user_text(req: &ModelRequest) -> String {
    req.messages.iter().rev().find(|m| m.role == Role::User && m.kind.is_none()).map(|m| m.text()).unwrap_or_default()
}

impl ModelClient for RoutedModel {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, req: &ModelRequest, cancel: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        let last = req.messages.last();
        let prev = last.filter(|m| m.role == Role::Tool).and_then(|m| {
            m.parts.iter().find_map(|p| match p {
                Part::ToolResult { name, is_error, .. } => Some((name.clone(), *is_error)),
                _ => None,
            })
        });
        let new_turn = last.map_or(true, |m| m.role == Role::User);
        let st = classify_step(prev.as_ref().map(|(n, e)| (n.as_str(), *e)));
        let effort = match &self.arm.policy {
            EffortPolicy::Fixed(l) => Some(l.clone()),
            EffortPolicy::PerStep(m) => m.get(&st).cloned(),
            EffortPolicy::OncePerTurn(f) => {
                let mut h = self.held.lock().unwrap_or_else(|e| e.into_inner());
                if new_turn || h.is_none() {
                    *h = Some(f(&last_user_text(req)));
                }
                h.clone()
            }
        };
        let mut r = req.clone();
        if effort.is_some() {
            r.thought_level = effort.clone();
        }
        let mut usage = Usage::default();
        let t0 = Instant::now();
        let res = self.inner.stream(&r, cancel, &mut |ev| {
            if let ModelEvent::Usage(u) = &ev {
                usage.add(u);
            }
            emit(ev);
        });
        self.steps.lock().unwrap_or_else(|e| e.into_inner()).push(StepRecord { step_type: Some(st), effort, usage, ms: t0.elapsed().as_millis() as u64, ok: res.is_ok() });
        res
    }
}

/// Price per million tokens.
#[derive(Debug, Clone, Copy)]
pub struct Prices {
    pub input: f64,
    pub cache_read: f64,
    pub cache_write: f64,
    pub output: f64,
}

impl Prices {
    pub fn cost(&self, u: &Usage) -> f64 {
        (u.input_tokens as f64 * self.input + u.cache_read_tokens as f64 * self.cache_read + u.cache_creation as f64 * self.cache_write + u.output_tokens as f64 * self.output) / 1e6
    }
}

pub struct EvalTask {
    pub id: String,
    /// User turns, sent one after another.
    pub prompts: Vec<String>,
    /// Success check run after the last turn (for example "the tests pass"); gets the session id.
    pub check: Arc<dyn Fn(&Engine, &str) -> bool + Send + Sync>,
}

#[derive(Debug, Clone)]
pub struct RunResult {
    pub task: String,
    pub arm: String,
    pub run: u32,
    pub success: bool,
    pub steps: Vec<StepRecord>,
    pub wall_ms: u64,
}

pub struct Harness {
    pub prices: Prices,
    pub turn_timeout: Duration,
    /// Session mode for runs (default `yolo`: nobody answers permission prompts in an eval).
    pub mode: String,
}

impl Harness {
    pub fn new(prices: Prices) -> Self {
        Self { prices, turn_timeout: Duration::from_secs(600), mode: "yolo".into() }
    }

    /// `build` gets the arm's routed model and returns an engine using it (so the caller owns tools, store, window).
    pub fn run(&self, arm: &Arm, base: Arc<dyn ModelClient>, task: &EvalTask, run: u32, build: &dyn Fn(Arc<RoutedModel>) -> EngineConfig) -> RunResult {
        let model = RoutedModel::new(base, arm.clone());
        let e = Engine::new(build(model.clone()));
        let t0 = Instant::now();
        let id = e.handle("session/create", json!({"cwd": "/w"})).ok().and_then(|v| v["sessionId"].as_str().map(String::from)).unwrap_or_default();
        let mut ok = !id.is_empty() && e.handle("session/setMode", json!({"sessionId": id, "mode": self.mode})).is_ok();
        for p in &task.prompts {
            if !ok {
                break;
            }
            ok = e.handle("session/send", json!({"sessionId": id, "text": p})).is_ok() && e.wait_idle(&id, self.turn_timeout);
        }
        let success = ok && (task.check)(&e, &id);
        RunResult { task: task.id.clone(), arm: arm.name.clone(), run, success, steps: model.take_steps(), wall_ms: t0.elapsed().as_millis() as u64 }
    }
}

/// 95% Wilson score interval for `k` successes in `n`.
pub fn wilson(k: u64, n: u64) -> (f64, f64) {
    if n == 0 {
        return (0.0, 1.0);
    }
    let (n, p, z) = (n as f64, k as f64 / n as f64, 1.96f64);
    let d = 1.0 + z * z / n;
    let c = p + z * z / (2.0 * n);
    let m = z * ((p * (1.0 - p) + z * z / (4.0 * n)) / n).sqrt();
    (((c - m) / d).max(0.0), ((c + m) / d).min(1.0))
}

#[derive(Debug, Clone)]
pub struct ArmStats {
    pub arm: String,
    pub runs: u64,
    pub tasks: u64,
    pub solved: u64,
    pub success_rate: f64,
    pub ci: (f64, f64),
    pub total_cost: f64,
    pub cost_per_solved: Option<f64>,
    pub steps: u64,
    pub turns_per_run: f64,
    pub wall_ms_per_run: f64,
    pub input: u64,
    pub cache_read: u64,
    pub cache_creation: u64,
    pub output: u64,
    pub reasoning: u64,
    pub cache_creation_per_step: f64,
    pub step_fractions: BTreeMap<String, f64>,
    /// effort level -> (steps, reasoning tokens per step)
    pub reasoning_per_effort: BTreeMap<String, (u64, f64)>,
}

pub struct Report {
    pub arms: Vec<ArmStats>,
}

impl Report {
    pub fn build(runs: &[RunResult], prices: &Prices) -> Self {
        let mut names: Vec<String> = vec![];
        for r in runs {
            if !names.contains(&r.arm) {
                names.push(r.arm.clone());
            }
        }
        let arms = names
            .iter()
            .map(|a| {
                let rs: Vec<&RunResult> = runs.iter().filter(|r| &r.arm == a).collect();
                let n = rs.len() as u64;
                let solved = rs.iter().filter(|r| r.success).count() as u64;
                let mut tasks: Vec<&str> = rs.iter().map(|r| r.task.as_str()).collect();
                tasks.sort();
                tasks.dedup();
                let mut tot = Usage::default();
                let mut cost = 0.0;
                let (mut steps, mut ms) = (0u64, 0u64);
                let mut by_type: BTreeMap<String, u64> = BTreeMap::new();
                let mut by_eff: BTreeMap<String, (u64, u64)> = BTreeMap::new();
                for r in &rs {
                    ms += r.wall_ms;
                    for s in &r.steps {
                        steps += 1;
                        tot.add(&s.usage);
                        cost += prices.cost(&s.usage);
                        if let Some(t) = s.step_type {
                            *by_type.entry(t.as_str().into()).or_default() += 1;
                        }
                        let e = by_eff.entry(s.effort.clone().unwrap_or_else(|| "default".into())).or_default();
                        e.0 += 1;
                        e.1 += s.usage.reasoning_tokens;
                    }
                }
                let f = |x: u64, d: u64| if d == 0 { 0.0 } else { x as f64 / d as f64 };
                ArmStats {
                    arm: a.clone(),
                    runs: n,
                    tasks: tasks.len() as u64,
                    solved,
                    success_rate: f(solved, n),
                    ci: wilson(solved, n),
                    total_cost: cost,
                    cost_per_solved: if solved > 0 { Some(cost / solved as f64) } else { None },
                    steps,
                    turns_per_run: f(steps, n),
                    wall_ms_per_run: f(ms, n),
                    input: tot.input_tokens,
                    cache_read: tot.cache_read_tokens,
                    cache_creation: tot.cache_creation,
                    output: tot.output_tokens,
                    reasoning: tot.reasoning_tokens,
                    cache_creation_per_step: f(tot.cache_creation, steps),
                    step_fractions: by_type.into_iter().map(|(k, v)| (k, f(v, steps))).collect(),
                    reasoning_per_effort: by_eff.into_iter().map(|(k, (s, r))| (k, (s, f(r, s)))).collect(),
                }
            })
            .collect();
        Report { arms }
    }

    pub fn arm(&self, name: &str) -> Option<&ArmStats> {
        self.arms.iter().find(|a| a.arm == name)
    }

    /// Spec rule: the candidate is adopted only if its success rate is not lower than the baseline's by more than
    /// 3 points AND its cost per solved task is lower, on at least `min_tasks` distinct tasks.
    pub fn adopt(&self, candidate: &str, baseline: &str, min_tasks: u64) -> Result<bool, String> {
        let (c, b) = (self.arm(candidate).ok_or("unknown candidate arm")?, self.arm(baseline).ok_or("unknown baseline arm")?);
        if c.tasks < min_tasks || b.tasks < min_tasks {
            return Err(format!("not enough tasks: {} and {} (need {min_tasks})", c.tasks, b.tasks));
        }
        let (Some(cc), Some(bc)) = (c.cost_per_solved, b.cost_per_solved) else { return Ok(false) };
        Ok(c.success_rate >= b.success_rate - 0.03 && cc < bc)
    }

    pub fn to_json(&self, baseline: Option<&str>) -> Value {
        let base = baseline.and_then(|b| self.arm(b)).and_then(|b| b.cost_per_solved);
        json!(self.arms.iter().map(|a| json!({
            "arm": a.arm, "runs": a.runs, "tasks": a.tasks, "solved": a.solved, "successRate": a.success_rate, "ci95": [a.ci.0, a.ci.1],
            "totalCostUsd": a.total_cost, "costPerSolvedUsd": a.cost_per_solved,
            "costVsBaseline": a.cost_per_solved.zip(base).map(|(c, b)| c / b),
            "modelTurnsPerRun": a.turns_per_run, "wallMsPerRun": a.wall_ms_per_run,
            "tokens": {"input": a.input, "cacheRead": a.cache_read, "cacheCreation": a.cache_creation, "output": a.output, "reasoning": a.reasoning},
            "cacheCreationPerStep": a.cache_creation_per_step, "stepFractions": a.step_fractions,
            "reasoningPerStepByEffort": a.reasoning_per_effort.iter().map(|(k, (s, r))| (k.clone(), json!({"steps": s, "reasoningTokensPerStep": r}))).collect::<serde_json::Map<_, _>>(),
        })).collect::<Vec<_>>())
    }

    pub fn to_markdown(&self, baseline: Option<&str>) -> String {
        let base = baseline.and_then(|b| self.arm(b)).and_then(|b| b.cost_per_solved);
        let mut s = String::from("| arm | runs | success | 95% CI | cost/solved | vs baseline | turns/run | cache-create/step |\n|---|---|---|---|---|---|---|---|\n");
        for a in &self.arms {
            let cps = a.cost_per_solved.map(|c| format!("${c:.4}")).unwrap_or_else(|| "-".into());
            let vs = a.cost_per_solved.zip(base).map(|(c, b)| format!("{:.2}x", c / b)).unwrap_or_else(|| "-".into());
            s.push_str(&format!("| {} | {} | {:.0}% | {:.0}-{:.0}% | {} | {} | {:.1} | {:.0} |\n", a.arm, a.runs, a.success_rate * 100.0, a.ci.0 * 100.0, a.ci.1 * 100.0, cps, vs, a.turns_per_run, a.cache_creation_per_step));
        }
        s
    }
}
