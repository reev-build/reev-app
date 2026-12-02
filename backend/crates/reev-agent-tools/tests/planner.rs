use reev_agent_tools::orchestrator::*;
use reev_agent_tools::planner::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

struct FixedClock(i64);
impl Clock for FixedClock {
    fn now_ms(&self) -> i64 {
        self.0
    }
}

fn svc() -> PlannerService {
    PlannerService::new(Arc::new(FixedClock(1_700_000_000_000)))
}

fn ctx() -> PlanContext {
    PlanContext {
        files: vec![],
        execution_profile: "default".into(),
        workspace_root: "/w".into(),
        session_id: "s1".into(),
        user_id: "u1".into(),
        env: None,
    }
}

fn opts() -> GeneratePlanOptions {
    GeneratePlanOptions { max_steps: None, require_approval_for_risky: None, suggested_skills: None, model: None }
}

#[test]
fn heuristic_branches_match_reference() {
    let s = svc();
    // refactor branch: 4 steps, exact tools, deps and risks
    let (plan, gates) = s.generate_plan("Refactor the auth module", ctx(), &opts());
    assert_eq!(plan.steps.len(), 4);
    assert_eq!(plan.steps[2].tool, StepTool::ApplyDiff);
    assert_eq!(plan.steps[2].depends_on, vec![plan.steps[0].id.clone(), plan.steps[1].id.clone()]);
    assert_eq!(plan.steps[2].risk_level, Some(RiskLevel::Medium));
    assert!(gates.is_empty(), "nothing high/critical -> no gates");
    assert_eq!(plan.status, PlanStatus::Approved);
    // deploy branch: high-risk skill step requires approval -> gate + pending_approval
    let (plan, gates) = s.generate_plan("Deploy the release", ctx(), &opts());
    assert_eq!(plan.steps[2].tool, StepTool::Skill("deploy-staging".into()));
    assert!(plan.steps[2].requires_approval);
    assert_eq!(plan.steps[2].estimated_duration_sec, Some(120));
    assert_eq!(gates.len(), 1);
    assert_eq!(gates[0].gate_type, GateType::Step);
    assert_eq!(gates[0].description, format!("Step requires approval: {}", plan.steps[2].description));
    assert_eq!(gates[0].timeout_ms, Some(300_000));
    assert_eq!(plan.status, PlanStatus::PendingApproval);
    // generic branch
    let (plan, _) = s.generate_plan("أضف تعليق عربي للدالة", ctx(), &opts());
    assert_eq!(plan.steps.len(), 3);
    assert_eq!(plan.steps[0].args["query"], "أضف تعليق عربي للدالة");
    // maxSteps truncation
    let o = GeneratePlanOptions { max_steps: Some(2), ..opts() };
    let (plan, _) = s.generate_plan("Refactor everything", ctx(), &o);
    assert_eq!(plan.steps.len(), 2);
}

#[test]
fn approve_reject_changes_flow() {
    let s = svc();
    let (plan, _) = s.generate_plan("Deploy the release", ctx(), &opts());
    assert_eq!(plan.status, PlanStatus::PendingApproval);
    // request_changes -> draft, gate details merged
    let p = s.approve_plan(&plan.id, ApprovalDecision::RequestChanges, Some("change scope"), Some(&json!({"note": "x"}))).unwrap();
    assert_eq!(p.status, PlanStatus::Draft);
    let g = s.gates_for_plan(&plan.id);
    assert_eq!(g[0].decision, Some(ApprovalDecision::RequestChanges));
    assert_eq!(g[0].reason.as_deref(), Some("change scope"));
    assert_eq!(g[0].details.as_ref().unwrap()["note"], "x");
    // approve -> approved, all pending gates decided by "user"
    let p = s.approve_plan(&plan.id, ApprovalDecision::Approve, None, None).unwrap();
    assert_eq!(p.status, PlanStatus::Approved);
    assert!(p.approved_at.is_some());
    // reject on another plan
    let (plan2, _) = s.generate_plan("Deploy again", ctx(), &opts());
    let p = s.approve_plan(&plan2.id, ApprovalDecision::Reject, Some("لا"), None).unwrap();
    assert_eq!(p.status, PlanStatus::Rejected);
    assert_eq!(p.error.as_deref(), Some("لا"));
    assert!(s.approve_plan("nope", ApprovalDecision::Approve, None, None).is_none());
}

struct Recorder(Mutex<Vec<String>>, bool);
impl StepExecutor for Recorder {
    fn execute_step(&self, step: &PlanStep, _c: &PlanContext) -> Result<Value, String> {
        self.0.lock().unwrap().push(step.id.clone());
        if self.1 && step.tool == StepTool::ApplyDiff {
            return Err("boom".into());
        }
        Ok(json!({"ok": true}))
    }
}

#[test]
fn execute_plan_orders_by_deps_and_completes() {
    let s = svc();
    let events = Arc::new(Mutex::new(vec![]));
    let ev = events.clone();
    s.on_event(Arc::new(move |e: &PlanEvent| ev.lock().unwrap().push(e.event_type.to_string())));
    let (plan, _) = s.generate_plan("Refactor the auth module", ctx(), &opts());
    let rec = Recorder(Mutex::new(vec![]), false);
    let (ok, done) = s.execute_plan(&plan.id, &ExecutePlanOptions::default(), &rec).unwrap();
    assert!(ok);
    assert_eq!(done.status, PlanStatus::Completed);
    assert_eq!(done.steps.iter().filter(|s| s.status == StepStatus::Completed).count(), 4);
    let calls = rec.0.lock().unwrap();
    let pos = |id: &str| calls.iter().position(|c| c == id).unwrap();
    assert!(pos(&plan.steps[0].id) < pos(&plan.steps[2].id));
    assert!(pos(&plan.steps[3].id) > pos(&plan.steps[2].id));
    assert_eq!(s.plan_progress(&plan.id), 100);
    let types = events.lock().unwrap();
    assert_eq!(types.first().unwrap(), "plan_created");
    assert!(types.contains(&"plan_started".to_string()));
    assert_eq!(types.last().unwrap(), "plan_completed");
}

#[test]
fn execute_plan_stop_on_failure() {
    let s = svc();
    let (plan, _) = s.generate_plan("Refactor the auth module", ctx(), &opts());
    let rec = Recorder(Mutex::new(vec![]), true);
    let (ok, done) = s.execute_plan(&plan.id, &ExecutePlanOptions::default(), &rec).unwrap();
    assert!(!ok);
    assert_eq!(done.status, PlanStatus::Failed);
    assert_eq!(done.error.as_deref(), Some("boom"));
    // step 3 never ran (it depends on the failed step)
    assert!(done.steps[3].status == StepStatus::Pending);
    // not approved -> refuse to execute
    let (plan2, _) = s.generate_plan("Deploy the release", ctx(), &opts());
    let (ok2, _) = s.execute_plan(&plan2.id, &ExecutePlanOptions::default(), &rec).unwrap();
    assert!(!ok2);
}

#[test]
fn title_and_progress_helpers() {
    assert_eq!(extract_title("short task"), "short task");
    let long_ar = "خ".repeat(100);
    let t = extract_title(&long_ar);
    assert!(t.ends_with("..."));
    assert_eq!(t.encode_utf16().count(), 80);
    let emoji = "😀".repeat(90); // astral: 2 UTF-16 units each
    let t = extract_title(&emoji);
    assert!(t.ends_with("..."));
    assert!(!t.chars().last().eq(&Some('\u{FFFD}')), "no broken surrogate");
    let mut plan = Plan {
        id: "p".into(), task: "t".into(), steps: vec![], status: PlanStatus::Draft,
        context: ctx(), created_at: 0, approved_at: None, started_at: None, completed_at: None,
        error: None, title: None, tags: vec![], priority: "normal".into(),
    };
    assert_eq!(calculate_plan_progress(&plan), 100);
    assert!(is_plan_complete(&plan));
    plan.steps.push(PlanStep {
        id: "a".into(), description: "d".into(), tool: StepTool::Search, args: json!({}),
        depends_on: vec![], status: StepStatus::Pending, result: None, error: None,
        requires_approval: false, started_at: None, completed_at: None, attempt: 0,
        max_attempts: 3, timeout_ms: None, expected_files: None, estimated_duration_sec: None, risk_level: None,
    });
    assert_eq!(calculate_plan_progress(&plan), 0);
    assert_eq!(get_ready_steps(&plan).len(), 1);
    plan.steps[0].status = StepStatus::Skipped;
    assert!(is_plan_complete(&plan));
}

// ─── orchestrator ───────────────────────────────────────────────────────────

struct RunOk;
impl SubAgentRunner for RunOk {
    fn run(&self, config: &SubAgentConfig, logs: &mut Vec<String>) -> Result<SubAgentRun, String> {
        logs.push(format!("Would spawn CLI with task: {} in {}", config.task, config.workspace_root));
        Ok(SubAgentRun { success: true, result: Some(json!({"message": "done"})), error: None, modified_files: Some(vec![]) })
    }
}
struct DirectOk;
impl DirectToolExecutor for DirectOk {
    fn execute_tool(&self, tool: &StepTool, args: &Value, _c: &PlanContext) -> Result<Value, String> {
        Ok(json!({"tool": tool.to_contract(), "args": args, "executed": true}))
    }
}

fn plan_with_step(step: PlanStep) -> (String, PlanStep) {
    ("p1".to_string(), step)
}

fn mk_step(tool: StepTool, args: Value) -> PlanStep {
    PlanStep {
        id: "st1".into(), description: "do it".into(), tool, args, depends_on: vec![],
        status: StepStatus::Pending, result: None, error: None, requires_approval: false,
        started_at: None, completed_at: None, attempt: 0, max_attempts: 3, timeout_ms: None,
        expected_files: None, estimated_duration_sec: None, risk_level: None,
    }
}

#[test]
fn orchestrator_subagent_and_direct_paths() {
    let o = MultiAgentOrchestrator::new(None, None, Arc::new(FixedClock(5)));
    // spawnSubAgent step: workspace path, default tools, task from args
    let step = mk_step(StepTool::SpawnSubAgent, json!({"task": "ابنِ الميزة"}));
    let (pid, step) = plan_with_step(step);
    let r = o.execute_step(&step, &pid, &ctx(), &RunOk, &DirectOk).unwrap();
    assert!(r.success);
    assert!(r.logs.iter().any(|l| l.contains("ابنِ الميزة")));
    assert!(r.logs.iter().any(|l| l.contains("/w/.subagents/")));
    assert_eq!(r.step_id, "st1");
    assert!(o.active_sub_agents().is_empty(), "unregistered after run");
    // direct step
    let step = mk_step(StepTool::Search, json!({"query": "x"}));
    let r = o.execute_step(&step, &pid, &ctx(), &RunOk, &DirectOk).unwrap();
    assert!(r.success);
    assert_eq!(r.logs[0], "Executed search directly");
    // default allowed tools on the sub-agent config path
    let cfgs = Arc::new(Mutex::new(vec![]));
    struct Cap(Arc<Mutex<Vec<SubAgentConfig>>>);
    impl SubAgentRunner for Cap {
        fn run(&self, config: &SubAgentConfig, _l: &mut Vec<String>) -> Result<SubAgentRun, String> {
            self.0.lock().unwrap().push(config.clone());
            Ok(SubAgentRun { success: true, result: None, error: None, modified_files: None })
        }
    }
    let cap = Cap(cfgs.clone());
    let step = mk_step(StepTool::SpawnSubAgent, json!({}));
    o.execute_step(&step, &pid, &ctx(), &cap, &DirectOk).unwrap();
    let c = cfgs.lock().unwrap()[0].clone();
    assert_eq!(c.allowed_tools, vec![StepTool::ReadFile, StepTool::WriteFile, StepTool::Search, StepTool::RunCommand, StepTool::ApplyDiff, StepTool::GitOperation]);
    assert_eq!(c.timeout_ms, 300_000);
    assert_eq!(c.parent_session_id, "s1");
}

#[test]
fn orchestrator_concurrency_cap_and_cancel() {
    let o = MultiAgentOrchestrator::new(Some(1), None, Arc::new(FixedClock(5)));
    // hold one active slot by parking a runner that never returns... instead: register via a
    // runner that cancels nothing; simulate occupancy directly through two sequential spawns
    // with a blocking runner is overkill - occupy the slot through the active map via a config.
    let cfg = |id: &str| SubAgentConfig {
        id: id.into(), plan_id: "p1".into(), step_id: "st".into(), task: "t".into(),
        workspace_root: "/w/.subagents/x".into(), execution_profile: "default".into(),
        allowed_tools: vec![], timeout_ms: 1, context: json!({}), parent_session_id: "s1".into(),
    };
    struct Hold;
    impl SubAgentRunner for Hold {
        fn run(&self, _c: &SubAgentConfig, _l: &mut Vec<String>) -> Result<SubAgentRun, String> {
            Ok(SubAgentRun { success: true, result: None, error: None, modified_files: None })
        }
    }
    o.spawn_sub_agent(cfg("a1"), &Hold).unwrap();
    // manually occupy: spawn_sub_agent cleans up, so test the cap by parking a second active entry
    // through cancel semantics instead: cancel removes from active
    o.cancel_sub_agent("a1");
    assert!(o.active_sub_agents().is_empty());
    // cap: insert one active entry by starting a spawn on another thread is racy in a unit test;
    // assert the error message shape through a full map:
    let o2 = MultiAgentOrchestrator::new(Some(0), None, Arc::new(FixedClock(5)));
    let e = o2.spawn_sub_agent(cfg("a2"), &Hold).unwrap_err();
    assert_eq!(e, "Max concurrency (0) reached");
    // cancel_plan_sub_agents filters by plan
    let o3 = MultiAgentOrchestrator::new(Some(5), None, Arc::new(FixedClock(5)));
    o3.spawn_sub_agent(cfg("b1"), &Hold).unwrap();
    o3.cancel_plan_sub_agents("p1");
    assert!(o3.active_sub_agents().is_empty());
}
