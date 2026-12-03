//! MultiAgentOrchestrator (§48) — Rust port of
//! packages/services/src/skills/multiAgentOrchestrator.ts. Worker-slot isolation, ticket
//! isolation, concurrency cap; the actual sub-agent session and direct tool execution sit
//! behind host-injected traits (the TS file shipped placeholders for both). Sync, no async.

use crate::planner::{Clock, PlanContext, PlanStep, StepTool};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, PartialEq)]
pub struct SubAgentConfig {
    pub id: String,
    pub plan_id: String,
    pub step_id: String,
    pub task: String,
    /// Isolated workspace (copy or subdirectory).
    pub workspace_root: String,
    pub execution_profile: String,
    pub allowed_tools: Vec<StepTool>,
    pub timeout_ms: u64,
    pub context: Value,
    /// Parent session id for tracing.
    pub parent_session_id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubAgentResult {
    pub sub_agent_id: String,
    pub step_id: String,
    pub success: bool,
    pub result: Option<Value>,
    pub error: Option<String>,
    /// Files modified by this sub-agent.
    pub modified_files: Option<Vec<String>>,
    pub duration_ms: i64,
    pub logs: Vec<String>,
}

/// The reference's `runSubAgentSession` seam: spawn the sub-agent session and report.
pub trait SubAgentRunner: Send + Sync {
    fn run(&self, config: &SubAgentConfig, logs: &mut Vec<String>) -> Result<SubAgentRun, String>;
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubAgentRun {
    pub success: bool,
    pub result: Option<Value>,
    pub error: Option<String>,
    pub modified_files: Option<Vec<String>>,
}

/// The reference's `executeTool` seam for non-subagent steps.
pub trait DirectToolExecutor: Send + Sync {
    fn execute_tool(&self, tool: &StepTool, args: &Value, context: &PlanContext) -> Result<Value, String>;
}

static ORCH_SEQ: AtomicU64 = AtomicU64::new(0);

fn orch_id(prefix: &str, now: i64) -> String {
    let seq = ORCH_SEQ.fetch_add(1, Ordering::SeqCst);
    format!("{prefix}_{now}_{:x}", crate::hash64(&format!("{now}:{seq}")) % 36u64.pow(7))
}

pub struct MultiAgentOrchestrator {
    active: Mutex<HashMap<String, SubAgentConfig>>,
    results: Mutex<HashMap<String, SubAgentResult>>,
    pub max_concurrency: usize,
    pub default_timeout_ms: u64,
    clock: Arc<dyn Clock>,
}

impl MultiAgentOrchestrator {
    /// Defaults from the reference: maxConcurrency 3, defaultTimeoutMs 300_000.
    pub fn new(max_concurrency: Option<usize>, default_timeout_ms: Option<u64>, clock: Arc<dyn Clock>) -> Self {
        Self {
            active: Mutex::new(HashMap::new()),
            results: Mutex::new(HashMap::new()),
            max_concurrency: max_concurrency.unwrap_or(3),
            default_timeout_ms: default_timeout_ms.unwrap_or(300_000),
            clock,
        }
    }

    /// executeStep: spawnSubAgent steps go through the sub-agent path, everything else runs
    /// directly through the host's tool executor.
    pub fn execute_step(&self, step: &PlanStep, plan_id: &str, context: &PlanContext, runner: &dyn SubAgentRunner, direct: &dyn DirectToolExecutor) -> Result<SubAgentResult, String> {
        if step.tool == StepTool::SpawnSubAgent {
            self.execute_sub_agent_step(step, plan_id, context, runner)
        } else {
            Ok(self.execute_direct_step(step, context, direct))
        }
    }

    fn execute_sub_agent_step(&self, step: &PlanStep, plan_id: &str, context: &PlanContext, runner: &dyn SubAgentRunner) -> Result<SubAgentResult, String> {
        let now = self.clock.now_ms();
        let sub_agent_id = orch_id("subagent", now);
        let task = step.args.get("task").and_then(Value::as_str).unwrap_or(&step.description).to_string();
        let workspace_root = format!("{}/.subagents/{}", context.workspace_root, sub_agent_id);
        let config = SubAgentConfig {
            id: sub_agent_id,
            plan_id: plan_id.to_string(),
            step_id: step.id.clone(),
            task,
            workspace_root,
            execution_profile: context.execution_profile.clone(),
            allowed_tools: parse_allowed_tools(step.args.get("allowedTools")),
            timeout_ms: step.timeout_ms.unwrap_or(self.default_timeout_ms),
            context: step.args.get("context").cloned().unwrap_or_else(|| json!({})),
            parent_session_id: context.session_id.clone(),
        };
        self.spawn_sub_agent(config, runner)
    }

    fn execute_direct_step(&self, step: &PlanStep, context: &PlanContext, direct: &dyn DirectToolExecutor) -> SubAgentResult {
        let start = self.clock.now_ms();
        let sub_agent_id = orch_id("direct", start);
        match direct.execute_tool(&step.tool, &step.args, context) {
            Ok(result) => SubAgentResult {
                sub_agent_id,
                step_id: step.id.clone(),
                success: true,
                result: Some(result),
                error: None,
                modified_files: None,
                duration_ms: self.clock.now_ms() - start,
                logs: vec![format!("Executed {} directly", step.tool.to_contract())],
            },
            Err(error) => SubAgentResult {
                sub_agent_id,
                step_id: step.id.clone(),
                success: false,
                result: None,
                error: Some(error.clone()),
                modified_files: None,
                duration_ms: self.clock.now_ms() - start,
                logs: vec![format!("Failed to execute {}: {}", step.tool.to_contract(), error)],
            },
        }
    }

    /// spawnSubAgent: concurrency cap first, then register, run, record, unregister.
    pub fn spawn_sub_agent(&self, config: SubAgentConfig, runner: &dyn SubAgentRunner) -> Result<SubAgentResult, String> {
        let start = self.clock.now_ms();
        let mut logs = vec![];
        {
            // One lock across check+insert: two concurrent spawns must not both pass the cap.
            let mut active = crate::lock_recover(&self.active);
            if active.len() >= self.max_concurrency {
                return Err(format!("Max concurrency ({}) reached", self.max_concurrency));
            }
            active.insert(config.id.clone(), config.clone());
        }
        logs.push(format!("Spawning sub-agent {} for task: {}", config.id, config.task));
        let run = runner.run(&config, &mut logs);
        let result = match run {
            Ok(r) => SubAgentResult {
                sub_agent_id: config.id.clone(),
                step_id: config.step_id.clone(),
                success: r.success,
                result: r.result,
                error: r.error,
                modified_files: r.modified_files,
                duration_ms: self.clock.now_ms() - start,
                logs,
            },
            Err(e) => SubAgentResult {
                sub_agent_id: config.id.clone(),
                step_id: config.step_id.clone(),
                success: false,
                result: None,
                error: Some(e),
                modified_files: None,
                duration_ms: self.clock.now_ms() - start,
                logs,
            },
        };
        crate::lock_recover(&self.results).insert(config.id.clone(), result.clone());
        crate::lock_recover(&self.active).remove(&config.id);
        Ok(result)
    }

    pub fn active_sub_agents(&self) -> Vec<SubAgentConfig> {
        crate::lock_recover(&self.active).values().cloned().collect()
    }

    pub fn cancel_sub_agent(&self, sub_agent_id: &str) {
        crate::lock_recover(&self.active).remove(sub_agent_id);
    }

    pub fn cancel_plan_sub_agents(&self, plan_id: &str) {
        let ids: Vec<String> = crate::lock_recover(&self.active).values().filter(|c| c.plan_id == plan_id).map(|c| c.id.clone()).collect();
        for id in ids {
            self.cancel_sub_agent(&id);
        }
    }
}

use serde_json::json;

/// parseAllowedTools: an explicit array wins; otherwise the reference's default set of
/// non-dangerous tools.
fn parse_allowed_tools(tools: Option<&Value>) -> Vec<StepTool> {
    if let Some(Value::Array(a)) = tools {
        return a.iter().filter_map(|t| t.as_str()).map(parse_step_tool).collect();
    }
    vec![StepTool::ReadFile, StepTool::WriteFile, StepTool::Search, StepTool::RunCommand, StepTool::ApplyDiff, StepTool::GitOperation]
}

fn parse_step_tool(s: &str) -> StepTool {
    match s {
        "spawnSubAgent" => StepTool::SpawnSubAgent,
        "runCommand" => StepTool::RunCommand,
        "applyDiff" => StepTool::ApplyDiff,
        "readFile" => StepTool::ReadFile,
        "writeFile" => StepTool::WriteFile,
        "search" => StepTool::Search,
        "gitOperation" => StepTool::GitOperation,
        "waitForEvent" => StepTool::WaitForEvent,
        other => {
            if let Some(id) = other.strip_prefix("skill:") {
                StepTool::Skill(id.to_string())
            } else {
                StepTool::Skill(other.to_string())
            }
        }
    }
}
