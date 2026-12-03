//! PlannerService (§48) — Rust port of packages/services/src/skills/plannerService.ts with the
//! shared types of packages/shared/src/planning.ts. Plan generation heuristics are copied
//! exactly; step execution sits behind the host-injected [`StepExecutor`] trait (the TS
//! placeholder delegated to the orchestrator the same way). Sync, no async runtime.
//!
//! Inspired by dsh-superagent: single writer, mandate revalidation, approval gates.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

// ─── state enums (planning.ts) ─────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanStatus {
    Draft,
    PendingApproval,
    Approved,
    Executing,
    Paused,
    Completed,
    Failed,
    Cancelled,
    Rejected,
}

impl PlanStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            PlanStatus::Draft => "draft",
            PlanStatus::PendingApproval => "pending_approval",
            PlanStatus::Approved => "approved",
            PlanStatus::Executing => "executing",
            PlanStatus::Paused => "paused",
            PlanStatus::Completed => "completed",
            PlanStatus::Failed => "failed",
            PlanStatus::Cancelled => "cancelled",
            PlanStatus::Rejected => "rejected",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Skipped,
    AwaitingApproval,
}

impl StepStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            StepStatus::Pending => "pending",
            StepStatus::Running => "running",
            StepStatus::Completed => "completed",
            StepStatus::Failed => "failed",
            StepStatus::Skipped => "skipped",
            StepStatus::AwaitingApproval => "awaiting_approval",
        }
    }
}

/// planning.ts `StepTool`; the `skill:${string}` template is the `Skill` variant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepTool {
    SpawnSubAgent,
    RunCommand,
    ApplyDiff,
    ReadFile,
    WriteFile,
    Search,
    Skill(String),
    GitOperation,
    WaitForEvent,
}

impl StepTool {
    pub fn as_str(&self) -> &str {
        match self {
            StepTool::SpawnSubAgent => "spawnSubAgent",
            StepTool::RunCommand => "runCommand",
            StepTool::ApplyDiff => "applyDiff",
            StepTool::ReadFile => "readFile",
            StepTool::WriteFile => "writeFile",
            StepTool::Search => "search",
            StepTool::Skill(id) => id.as_str(),
            StepTool::GitOperation => "gitOperation",
            StepTool::WaitForEvent => "waitForEvent",
        }
    }
    /// Renders exactly like the TS union (`skill:x` stays `skill:x`).
    pub fn to_contract(&self) -> String {
        match self {
            StepTool::Skill(id) => format!("skill:{id}"),
            t => t.as_str().to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
}

impl RiskLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            RiskLevel::Low => "low",
            RiskLevel::Medium => "medium",
            RiskLevel::High => "high",
            RiskLevel::Critical => "critical",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlanStep {
    pub id: String,
    pub description: String,
    pub tool: StepTool,
    pub args: Value,
    pub depends_on: Vec<String>,
    pub status: StepStatus,
    pub result: Option<Value>,
    pub error: Option<String>,
    pub requires_approval: bool,
    pub started_at: Option<i64>,
    pub completed_at: Option<i64>,
    pub attempt: u32,
    pub max_attempts: u32,
    pub timeout_ms: Option<u64>,
    /// uiMeta.expectedFiles / estimatedDurationSec / riskLevel
    pub expected_files: Option<Vec<String>>,
    pub estimated_duration_sec: Option<u64>,
    pub risk_level: Option<RiskLevel>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlanContext {
    pub files: Vec<String>,
    pub execution_profile: String,
    pub workspace_root: String,
    pub session_id: String,
    pub user_id: String,
    pub env: Option<HashMap<String, String>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub id: String,
    pub task: String,
    pub steps: Vec<PlanStep>,
    pub status: PlanStatus,
    pub context: PlanContext,
    pub created_at: i64,
    pub approved_at: Option<i64>,
    pub started_at: Option<i64>,
    pub completed_at: Option<i64>,
    pub error: Option<String>,
    /// uiMeta.title / tags / priority
    pub title: Option<String>,
    pub tags: Vec<String>,
    pub priority: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalDecision {
    Approve,
    Reject,
    RequestChanges,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateType {
    Plan,
    Step,
    DangerousCommand,
    SkillPermission,
    PolicyChange,
}

impl GateType {
    pub fn as_str(&self) -> &'static str {
        match self {
            GateType::Plan => "plan",
            GateType::Step => "step",
            GateType::DangerousCommand => "dangerous_command",
            GateType::SkillPermission => "skill_permission",
            GateType::PolicyChange => "policy_change",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ApprovalGate {
    pub id: String,
    pub plan_id: String,
    pub step_id: Option<String>,
    pub gate_type: GateType,
    pub description: String,
    pub details: Option<Value>,
    /// None = "pending"
    pub decision: Option<ApprovalDecision>,
    pub reason: Option<String>,
    pub requested_at: i64,
    pub decided_at: Option<i64>,
    pub decided_by: Option<String>,
    /// 0 = no timeout
    pub timeout_ms: Option<u64>,
    pub expired: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlanEvent {
    pub event_type: &'static str,
    pub plan_id: String,
    pub step_id: Option<String>,
    pub subagent_id: Option<String>,
    pub timestamp: i64,
    pub payload: Option<Value>,
}

// ─── id generation (planning.ts: `<prefix>_<Date.now()>_<7 base36 chars>`) ──

static ID_SEQ: AtomicU64 = AtomicU64::new(0);

fn base36(mut n: u64) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0".into();
    }
    let mut out = Vec::new();
    while n > 0 {
        out.push(DIGITS[(n % 36) as usize]);
        n /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap()
}

fn gen_id(prefix: &str, now: i64) -> String {
    // Same shape as the reference; the random tail is a time-mixed counter (uniqueness, not crypto).
    let seq = ID_SEQ.fetch_add(1, Ordering::SeqCst);
    let mixed = crate::hash64(&format!("{now}:{seq}:{prefix}")) % 36u64.pow(7);
    format!("{prefix}_{now}_{}", base36(mixed))
}

pub fn generate_plan_id(now: i64) -> String {
    gen_id("plan", now)
}
pub fn generate_step_id(now: i64) -> String {
    gen_id("step", now)
}
pub fn generate_gate_id(now: i64) -> String {
    gen_id("gate", now)
}

// ─── helpers (planning.ts) ─────────────────────────────────────────────────

pub fn get_ready_steps(plan: &Plan) -> Vec<&PlanStep> {
    plan.steps
        .iter()
        .filter(|s| {
            s.status == StepStatus::Pending
                && s.depends_on.iter().all(|dep| plan.steps.iter().any(|d| &d.id == dep && d.status == StepStatus::Completed))
        })
        .collect()
}

pub fn is_plan_complete(plan: &Plan) -> bool {
    plan.steps.iter().all(|s| s.status == StepStatus::Completed || s.status == StepStatus::Skipped)
}

pub fn has_critical_failure(plan: &Plan) -> bool {
    plan.steps.iter().any(|s| s.status == StepStatus::Failed && s.risk_level == Some(RiskLevel::Critical))
}

pub fn calculate_plan_progress(plan: &Plan) -> u32 {
    if plan.steps.is_empty() {
        return 100;
    }
    let done = plan.steps.iter().filter(|s| s.status == StepStatus::Completed || s.status == StepStatus::Skipped).count();
    ((done * 100) / plan.steps.len()) as u32
}

/// Host-injected step execution (the TS placeholder delegated to the orchestrator).
pub trait StepExecutor: Send + Sync {
    fn execute_step(&self, step: &PlanStep, context: &PlanContext) -> Result<Value, String>;
}

// ─── PlannerService ─────────────────────────────────────────────────────────

/// Clock injection (ms since epoch) so tests and the engine control time.
pub trait Clock: Send + Sync {
    fn now_ms(&self) -> i64;
}

pub struct GeneratePlanOptions {
    pub max_steps: Option<usize>,
    pub require_approval_for_risky: Option<bool>,
    pub suggested_skills: Option<Vec<String>>,
    pub model: Option<String>,
}

pub struct ExecutePlanOptions {
    /// default true
    pub parallel: bool,
    /// default true
    pub stop_on_failure: bool,
    pub total_timeout_ms: Option<u64>,
}

impl Default for ExecutePlanOptions {
    fn default() -> Self {
        Self { parallel: true, stop_on_failure: true, total_timeout_ms: None }
    }
}

pub struct PlannerService {
    plans: Mutex<HashMap<String, Plan>>,
    gates: Mutex<HashMap<String, ApprovalGate>>,
    listeners: Mutex<Vec<Arc<dyn Fn(&PlanEvent) + Send + Sync>>>,
    clock: Arc<dyn Clock>,
}

impl PlannerService {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self { plans: Mutex::new(HashMap::new()), gates: Mutex::new(HashMap::new()), listeners: Mutex::new(vec![]), clock }
    }

    pub fn on_event(&self, listener: Arc<dyn Fn(&PlanEvent) + Send + Sync>) {
        crate::lock_recover(&self.listeners).push(listener);
    }

    fn emit(&self, event: PlanEvent) {
        for l in crate::lock_recover(&self.listeners).iter() {
            l(&event);
        }
    }

    /// generatePlan: build the plan, create gates, store, emit. Skill/tool names come from the
    /// host's skill registry (passed in; the TS read them off ISkillRegistryService).
    pub fn generate_plan(&self, task: &str, context: PlanContext, options: &GeneratePlanOptions) -> (Plan, Vec<ApprovalGate>) {
        let now = self.clock.now_ms();
        let plan_id = generate_plan_id(now);
        let steps = self.generate_plan_steps(task, options, now);
        let mut plan = Plan {
            id: plan_id.clone(),
            task: task.to_string(),
            steps,
            status: PlanStatus::Draft,
            context,
            created_at: now,
            approved_at: None,
            started_at: None,
            completed_at: None,
            error: None,
            title: Some(extract_title(task)),
            tags: vec![],
            priority: "normal".to_string(),
        };
        let gates = self.create_approval_gates(&plan, options.require_approval_for_risky.unwrap_or(true), now);
        plan.status = if gates.is_empty() { PlanStatus::Approved } else { PlanStatus::PendingApproval };
        let steps_count = plan.steps.len();
        crate::lock_recover(&self.plans).insert(plan_id.clone(), plan.clone());
        for g in &gates {
            crate::lock_recover(&self.gates).insert(g.id.clone(), g.clone());
        }
        self.emit(PlanEvent { event_type: "plan_created", plan_id: plan_id.clone(), step_id: None, subagent_id: None, timestamp: now, payload: Some(json!({"task": task, "stepsCount": steps_count})) });
        if !gates.is_empty() {
            self.emit(PlanEvent { event_type: "plan_approval_requested", plan_id, step_id: None, subagent_id: None, timestamp: now, payload: None });
        }
        (plan, gates)
    }

    /// generatePlanSteps: the reference's keyword heuristics, branch for branch.
    fn generate_plan_steps(&self, task: &str, options: &GeneratePlanOptions, now: i64) -> Vec<PlanStep> {
        let max_steps = options.max_steps.unwrap_or(10);
        let t = task.to_lowercase();
        let mut steps: Vec<PlanStep> = vec![];
        let mut push = |description: &str, tool: StepTool, args: Value, depends_on: Vec<String>, risk: RiskLevel| {
            let id = generate_step_id(now);
            steps.push(create_step(id, description, tool, args, depends_on, risk));
            steps.last().unwrap().id.clone()
        };
        if t.contains("refactor") || t.contains("restructure") {
            let s0 = push("Analyze codebase structure", StepTool::Search, json!({"query": "project structure"}), vec![], RiskLevel::Low);
            let s1 = push("Identify refactoring targets", StepTool::Search, json!({"query": "refactor candidates"}), vec![s0.clone()], RiskLevel::Low);
            let s2 = push("Apply refactoring", StepTool::ApplyDiff, json!({"files": []}), vec![s0.clone(), s1.clone()], RiskLevel::Medium);
            push("Run tests to verify", StepTool::RunCommand, json!({"command": "npm test"}), vec![s0, s1, s2], RiskLevel::Low);
        } else if t.contains("test") || t.contains("spec") {
            let s0 = push("Discover test files", StepTool::Search, json!({"query": "test files"}), vec![], RiskLevel::Low);
            let s1 = push("Run test suite", StepTool::RunCommand, json!({"command": "npm test"}), vec![s0], RiskLevel::Low);
            push("Analyze failures", StepTool::Search, json!({"query": "test failures"}), vec![s1], RiskLevel::Low);
        } else if t.contains("deploy") || t.contains("release") {
            let s0 = push("Verify build passes", StepTool::RunCommand, json!({"command": "npm run build"}), vec![], RiskLevel::Medium);
            let s1 = push("Run tests", StepTool::RunCommand, json!({"command": "npm test"}), vec![s0.clone()], RiskLevel::Medium);
            push("Deploy to staging", StepTool::Skill("deploy-staging".into()), json!({"environment": "staging"}), vec![s0, s1], RiskLevel::High);
        } else if t.contains("review") || t.contains("pr") {
            let s0 = push("Fetch PR changes", StepTool::Skill("review-pr".into()), json!({"prNumber": 0}), vec![], RiskLevel::Low);
            let s1 = push("Analyze code changes", StepTool::Search, json!({"query": "changed files"}), vec![s0.clone()], RiskLevel::Low);
            push("Provide review feedback", StepTool::Skill("review-pr".into()), json!({"action": "comment"}), vec![s0, s1], RiskLevel::Low);
        } else if t.contains("issue") || t.contains("bug") {
            let s0 = push("Reproduce issue", StepTool::RunCommand, json!({"command": "npm run dev"}), vec![], RiskLevel::Medium);
            let s1 = push("Analyze root cause", StepTool::Search, json!({"query": "error stack trace"}), vec![s0.clone()], RiskLevel::Medium);
            let s2 = push("Implement fix", StepTool::ApplyDiff, json!({"files": []}), vec![s0.clone(), s1.clone()], RiskLevel::High);
            push("Verify fix with tests", StepTool::RunCommand, json!({"command": "npm test"}), vec![s0, s1, s2], RiskLevel::Low);
        } else if t.contains("doc") || t.contains("document") {
            let s0 = push("Analyze codebase for documentation", StepTool::Search, json!({"query": "undocumented functions"}), vec![], RiskLevel::Low);
            push("Generate documentation", StepTool::Skill("generate-docs".into()), json!({"outputDir": "docs"}), vec![s0], RiskLevel::Low);
        } else {
            let s0 = push("Analyze task requirements", StepTool::Search, json!({"query": task}), vec![], RiskLevel::Low);
            let s1 = push("Implement solution", StepTool::ApplyDiff, json!({"files": []}), vec![s0.clone()], RiskLevel::Medium);
            push("Verify implementation", StepTool::RunCommand, json!({"command": "npm test"}), vec![s0, s1], RiskLevel::Low);
        }
        steps.truncate(max_steps);
        steps
    }

    /// createApprovalGates: one step gate per approval-requiring step, plus a plan-level gate
    /// when any step is critical. 5-minute timeout, as in the reference.
    fn create_approval_gates(&self, plan: &Plan, require_approval_for_risky: bool, now: i64) -> Vec<ApprovalGate> {
        if !require_approval_for_risky {
            return vec![];
        }
        let mut gates = vec![];
        for step in &plan.steps {
            if step.requires_approval || step.risk_level == Some(RiskLevel::Critical) {
                gates.push(ApprovalGate {
                    id: generate_gate_id(now),
                    plan_id: plan.id.clone(),
                    step_id: Some(step.id.clone()),
                    gate_type: GateType::Step,
                    description: format!("Step requires approval: {}", step.description),
                    details: Some(json!({"tool": step.tool.to_contract(), "args": step.args, "riskLevel": step.risk_level.map(|r| r.as_str())})),
                    decision: None,
                    reason: None,
                    requested_at: now,
                    decided_at: None,
                    decided_by: None,
                    timeout_ms: Some(300_000),
                    expired: false,
                });
            }
        }
        if plan.steps.iter().any(|s| s.risk_level == Some(RiskLevel::Critical)) {
            let critical: Vec<&str> = plan.steps.iter().filter(|s| s.risk_level == Some(RiskLevel::Critical)).map(|s| s.id.as_str()).collect();
            gates.push(ApprovalGate {
                id: generate_gate_id(now),
                plan_id: plan.id.clone(),
                step_id: None,
                gate_type: GateType::Plan,
                description: "Plan contains critical operations requiring approval".to_string(),
                details: Some(json!({"criticalSteps": critical})),
                decision: None,
                reason: None,
                requested_at: now,
                decided_at: None,
                decided_by: None,
                timeout_ms: Some(300_000),
                expired: false,
            });
        }
        gates
    }

    pub fn get_plan(&self, plan_id: &str) -> Option<Plan> {
        crate::lock_recover(&self.plans).get(plan_id).cloned()
    }

    pub fn all_plans(&self) -> Vec<Plan> {
        crate::lock_recover(&self.plans).values().cloned().collect()
    }

    pub fn gates_for_plan(&self, plan_id: &str) -> Vec<ApprovalGate> {
        crate::lock_recover(&self.gates).values().filter(|g| g.plan_id == plan_id).cloned().collect()
    }

    pub fn plan_progress(&self, plan_id: &str) -> u32 {
        crate::lock_recover(&self.plans).get(plan_id).map(calculate_plan_progress).unwrap_or(0)
    }

    /// approvePlan: decide every pending gate of the plan and move the plan status.
    /// Returns false when the plan is unknown.
    pub fn approve_plan(&self, plan_id: &str, decision: ApprovalDecision, reason: Option<&str>, changes: Option<&Value>) -> Option<Plan> {
        let now = self.clock.now_ms();
        let mut plans = crate::lock_recover(&self.plans);
        let plan = plans.get_mut(plan_id)?;
        {
            let mut gates = crate::lock_recover(&self.gates);
            for gate in gates.values_mut().filter(|g| g.plan_id == plan_id && g.decision.is_none()) {
                gate.decision = Some(decision);
                gate.decided_at = Some(now);
                gate.decided_by = Some("user".to_string());
                match decision {
                    ApprovalDecision::Approve => {}
                    ApprovalDecision::Reject | ApprovalDecision::RequestChanges => gate.reason = reason.map(str::to_string),
                }
                if decision == ApprovalDecision::RequestChanges {
                    if let (Some(old), Some(new)) = (gate.details.take(), changes) {
                        let mut merged = old.as_object().cloned().unwrap_or_default();
                        if let Some(n) = new.as_object() {
                            for (k, v) in n {
                                merged.insert(k.clone(), v.clone());
                            }
                        }
                        gate.details = Some(Value::Object(merged));
                    }
                }
            }
        }
        match decision {
            ApprovalDecision::Approve => {
                plan.status = PlanStatus::Approved;
                plan.approved_at = Some(now);
                self.emit(PlanEvent { event_type: "plan_approved", plan_id: plan_id.to_string(), step_id: None, subagent_id: None, timestamp: now, payload: None });
            }
            ApprovalDecision::Reject => {
                plan.status = PlanStatus::Rejected;
                plan.error = reason.map(str::to_string);
                self.emit(PlanEvent { event_type: "plan_rejected", plan_id: plan_id.to_string(), step_id: None, subagent_id: None, timestamp: now, payload: Some(json!({"reason": reason})) });
            }
            ApprovalDecision::RequestChanges => {
                plan.status = PlanStatus::Draft;
                self.emit(PlanEvent { event_type: "plan_approval_requested", plan_id: plan_id.to_string(), step_id: None, subagent_id: None, timestamp: now, payload: Some(json!({"changes": changes})) });
            }
        }
        Some(plan.clone())
    }

    /// executePlan: run the approved plan's steps in dependency order. Execution itself goes
    /// through the host's [`StepExecutor`]; the loop (ready-set, sequential even in "parallel"
    /// mode, stopOnFailure break) is the reference's, statement for statement.
    pub fn execute_plan(&self, plan_id: &str, options: &ExecutePlanOptions, executor: &dyn StepExecutor) -> Option<(bool, Plan)> {
        let now = self.clock.now_ms();
        {
            let mut plans = crate::lock_recover(&self.plans);
            let plan = plans.get_mut(plan_id)?;
            if plan.status != PlanStatus::Approved {
                return Some((false, plan.clone()));
            }
            plan.status = PlanStatus::Executing;
            plan.started_at = Some(now);
        }
        self.emit(PlanEvent { event_type: "plan_started", plan_id: plan_id.to_string(), step_id: None, subagent_id: None, timestamp: now, payload: None });

        let mut completed_steps: Vec<String> = vec![];
        let mut has_failure = false;

        loop {
            let (ready, complete) = {
                let plans = crate::lock_recover(&self.plans);
                let plan = plans.get(plan_id).unwrap();
                (get_ready_steps(plan).into_iter().filter(|s| !completed_steps.contains(&s.id)).map(|s| s.id.clone()).collect::<Vec<_>>(), is_plan_complete(plan))
            };
            if complete || has_failure {
                break;
            }
            if ready.is_empty() {
                break; // circular dependency or all blocked
            }
            let to_run: Vec<String> = if options.parallel { ready } else { ready.into_iter().take(1).collect() };
            for step_id in to_run {
                let (step, ctx) = {
                    let mut plans = crate::lock_recover(&self.plans);
                    let plan = plans.get_mut(plan_id).unwrap();
                    let step = plan.steps.iter_mut().find(|s| s.id == step_id).unwrap();
                    step.status = StepStatus::Running;
                    step.started_at = Some(self.clock.now_ms());
                    (step.clone(), plan.context.clone())
                };
                self.emit(PlanEvent { event_type: "step_started", plan_id: plan_id.to_string(), step_id: Some(step_id.clone()), subagent_id: None, timestamp: self.clock.now_ms(), payload: None });
                match executor.execute_step(&step, &ctx) {
                    Ok(result) => {
                        let mut plans = crate::lock_recover(&self.plans);
                        let step = plans.get_mut(plan_id).unwrap().steps.iter_mut().find(|s| s.id == step_id).unwrap();
                        step.result = Some(result.clone());
                        step.status = StepStatus::Completed;
                        step.completed_at = Some(self.clock.now_ms());
                        drop(plans);
                        self.emit(PlanEvent { event_type: "step_completed", plan_id: plan_id.to_string(), step_id: Some(step_id.clone()), subagent_id: None, timestamp: self.clock.now_ms(), payload: Some(json!({"result": result})) });
                        completed_steps.push(step_id.clone());
                    }
                    Err(error) => {
                        {
                            let mut plans = crate::lock_recover(&self.plans);
                            let plan = plans.get_mut(plan_id).unwrap();
                            let step = plan.steps.iter_mut().find(|s| s.id == step_id).unwrap();
                            step.status = StepStatus::Failed;
                            step.error = Some(error.clone());
                            step.completed_at = Some(self.clock.now_ms());
                        }
                        self.emit(PlanEvent { event_type: "step_failed", plan_id: plan_id.to_string(), step_id: Some(step_id.clone()), subagent_id: None, timestamp: self.clock.now_ms(), payload: Some(json!({"error": error})) });
                        if options.stop_on_failure {
                            has_failure = true;
                            let mut plans = crate::lock_recover(&self.plans);
                            let plan = plans.get_mut(plan_id).unwrap();
                            plan.status = PlanStatus::Failed;
                            plan.error = Some(error);
                            break;
                        }
                    }
                }
            }
        }

        let plan = {
            let mut plans = crate::lock_recover(&self.plans);
            let plan = plans.get_mut(plan_id).unwrap();
            if !has_failure && is_plan_complete(plan) {
                plan.status = PlanStatus::Completed;
                plan.completed_at = Some(self.clock.now_ms());
                drop(plans);
                self.emit(PlanEvent { event_type: "plan_completed", plan_id: plan_id.to_string(), step_id: None, subagent_id: None, timestamp: self.clock.now_ms(), payload: None });
                crate::lock_recover(&self.plans).get(plan_id).unwrap().clone()
            } else {
                plan.clone()
            }
        };
        Some((!has_failure, plan))
    }
}

/// planning.ts `createStep`: maxAttempts 3, requiresApproval on high/critical, durations
/// 300/120/60 by risk.
fn create_step(id: String, description: &str, tool: StepTool, args: Value, depends_on: Vec<String>, risk: RiskLevel) -> PlanStep {
    PlanStep {
        id,
        description: description.to_string(),
        tool,
        args,
        depends_on,
        status: StepStatus::Pending,
        result: None,
        error: None,
        requires_approval: risk == RiskLevel::High || risk == RiskLevel::Critical,
        started_at: None,
        completed_at: None,
        attempt: 0,
        max_attempts: 3,
        timeout_ms: None,
        expected_files: None,
        estimated_duration_sec: Some(match risk {
            RiskLevel::Critical => 300,
            RiskLevel::High => 120,
            _ => 60,
        }),
        risk_level: Some(risk),
    }
}

/// planning.ts `extractTitle`: first line, capped at 77 chars + "..." when longer than 80
/// (UTF-16 units, so Arabic/astral text never splits a surrogate pair).
pub fn extract_title(task: &str) -> String {
    let first = task.split('\n').next().unwrap_or("").trim();
    if first.encode_utf16().count() > 80 {
        let mut cut: Vec<u16> = first.encode_utf16().take(77).collect();
        while cut.last().map(|u| (0xD800..0xDC00).contains(u)).unwrap_or(false) {
            cut.pop();
        }
        format!("{}...", String::from_utf16_lossy(&cut))
    } else {
        first.to_string()
    }
}
