//! Host adapters behind the agent-tools ports: `AutomationPort` over the extensions scheduler
//! (CronCreate/List/Update/Delete) and `OffPeakPort` over `OffPeakService` (OffPeakCreate/List).
//! Writes use the scheduler's "user" source. NOT verified here that the tool layer gates CronCreate (ToolKind::Admin) behind a permission prompt: in yolo mode it does not prompt; the only block is the unattended-run guard (assert_not_automation_turn).
use reev_agent_tools::ports::{AutomationPort, OffPeakCreateOutcome, OffPeakPort};
use reev_extensions::scheduler::Scheduler;
use reev_services::automation_schedule as sched;
use reev_services::off_peak::{CreateParams, CreateResult, OffPeakService};
use serde_json::{json, Map, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// Mandatory scheduler budget caps for agent-created automations (the tool contract has none).
pub const DEFAULT_BUDGET: (f64, f64, f64) = (50.0, 2_000_000.0, 5.0);
const DEFAULT_PROFILE: &str = "restricted";

pub struct SchedulerAutomationPort {
    pub dir: std::path::PathBuf,
    pub workspace: String,
    /// Epoch ms.
    pub now: Arc<dyn Fn() -> i64 + Send + Sync>,
    /// Local UTC offset in minutes (Rust has no tz database; the host supplies it). Returns Err
    /// when the offset is unknown (device tz file missing/unparseable): scheduling is refused,
    /// never silently computed on UTC (app-shell contract, reev_extensions::tz_offset).
    pub tz_offset_min: Arc<dyn Fn() -> Result<i64, String> + Send + Sync>,
    seq: AtomicU64,
}

impl SchedulerAutomationPort {
    pub fn new(dir: std::path::PathBuf, workspace: String, now: Arc<dyn Fn() -> i64 + Send + Sync>, tz_offset_min: Arc<dyn Fn() -> Result<i64, String> + Send + Sync>) -> Self {
        Self { dir, workspace, now, tz_offset_min, seq: AtomicU64::new(0) }
    }
    fn sch(&self) -> Scheduler { Scheduler::new(&self.dir) }
    fn new_id(&self) -> String { format!("cron-{:x}-{:x}", (self.now)(), self.seq.fetch_add(1, Ordering::SeqCst)) }

    /// CronCreate/CronUpdate schedule fields -> the scheduler `schedule` object.
    /// One-shots become `runAt`; `maxRuns > 1` is not representable and is refused.
    fn schedule_from(&self, input: &Value, existing: Option<&Value>) -> Result<Option<(Value, bool)>, String> {
        let now = (self.now)();
        let tz = (self.tz_offset_min)()?;
        let off_s = tz * 60;
        let cron = input["cron"].as_str().filter(|c| !c.trim().is_empty());
        let delay = input["delayMinutes"].as_i64().filter(|d| *d > 0);
        let unit: Option<sched::Unit> = input.get("intervalUnit").and_then(|u| serde_json::from_value(u.clone()).ok());
        let interval = input["interval"].as_i64();
        let prev_recurring = existing.map(|a| a["schedule"].get("runAt").is_none());
        let recurring = input["recurring"].as_bool().or(prev_recurring).unwrap_or(true);
        if let Some(m) = input["maxRuns"].as_i64() { if m > 1 && !recurring { return Err("maxRuns greater than 1 is not supported by the host scheduler".into()) } }
        if cron.is_none() && delay.is_none() && unit.is_none() {
            return Ok(None); // schedule untouched, only the recurrence flag may differ
        }
        if let Some(d) = delay {
            return Ok(Some((json!({"runAt": now + d * 60_000}), false)));
        }
        if let (Some(u), Some(n)) = (unit, interval) {
            let c = cron.unwrap_or("* * * * *");
            let rule = sched::build_interval_schedule_rule(u, n, c, now, off_s);
            sched::assert_valid_schedule_rule(&rule).map_err(|e| format!("bad schedule: {e:?}"))?;
            return Ok(Some((json!({"rule": rule, "tzOffsetMin": tz}), true)));
        }
        let c = cron.ok_or("cron or delayMinutes is required")?;
        if !sched::is_valid_cron_expr(c) { return Err(format!("invalid cron expression: {c}")) }
        if recurring {
            Ok(Some((json!({"cron": c, "tzOffsetMin": tz}), true)))
        } else {
            let at = sched::compute_initial_next_run_at(c, false, None, now, off_s).map_err(|e| format!("{e:?}"))?.ok_or("cron never fires")?;
            Ok(Some((json!({"runAt": at}), false)))
        }
    }

    fn project(&self, a: &Value, runs: &[Value]) -> Value {
        let sch = &a["schedule"];
        let one_shot = sch.get("runAt").is_some();
        let mine: Vec<&Value> = runs.iter().filter(|r| r["automationId"] == a["id"]).collect();
        let enabled = a["enabled"].as_bool().unwrap_or(true);
        let done = one_shot && mine.iter().any(|r| r["status"] != "running");
        let status = if done { "completed" } else if enabled { "active" } else { "paused" };
        let cron_expr = sch["cron"].as_str().map(String::from)
            .or_else(|| serde_json::from_value::<sched::ScheduleRule>(sch["rule"].clone()).ok().map(|r| sched::schedule_rule_definition(&r)))
            .or_else(|| sch["runAt"].as_i64().map(|t| t.to_string()))
            .unwrap_or_else(|| "* * * * *".into());
        let mut o = Map::new();
        o.insert("automationId".into(), a["id"].clone());
        o.insert("title".into(), a["name"].clone());
        o.insert("cronExpr".into(), json!(cron_expr));
        o.insert("prompt".into(), a["prompt"].clone());
        o.insert("enabled".into(), json!(enabled));
        o.insert("lifecycleStatus".into(), json!(status));
        o.insert("runCount".into(), json!(mine.len()));
        o.insert("recurring".into(), json!(!one_shot));
        if let Some(n) = a["nextRunMs"].as_i64() { o.insert("nextRunAt".into(), json!(n)); }
        if let Some(n) = a["lastRunMs"].as_i64() { o.insert("lastRunAt".into(), json!(n)); }
        if one_shot { o.insert("maxRuns".into(), json!(1)); }
        if sch["rule"].is_object() { o.insert("scheduleRule".into(), sch["rule"].clone()); }
        Value::Object(o)
    }
    fn find(&self, id: &str) -> Option<Value> {
        self.sch().list((self.now)()).into_iter().find(|a| a["id"] == id && a["workspace"] == self.workspace.as_str())
    }
}

impl AutomationPort for SchedulerAutomationPort {
    fn create(&self, input: Value, _session_id: &str, model: Option<String>) -> Result<Value, String> {
        let (schedule, _) = self.schedule_from(&input, None)?.ok_or("cron or delayMinutes is required")?;
        let mut a = json!({
            "id": self.new_id(), "name": input["title"].as_str().filter(|t| !t.trim().is_empty()).unwrap_or("Automation"),
            "prompt": input["prompt"], "workspace": self.workspace, "schedule": schedule,
            "budget": {"maxTurns": DEFAULT_BUDGET.0, "maxTokens": DEFAULT_BUDGET.1, "maxUsd": DEFAULT_BUDGET.2},
            "permissionProfile": DEFAULT_PROFILE, "enabled": true,
        });
        if let Some(m) = model.filter(|m| !m.is_empty()) { a["model"] = json!(m); }
        let saved = self.sch().save(&a, "user")?;
        let id = saved["id"].as_str().unwrap_or_default().to_string();
        Ok(self.find(&id).map(|f| self.project(&f, &[])).unwrap_or_else(|| self.project(&saved, &[])))
    }
    fn list(&self) -> Result<Vec<Value>, String> {
        let s = self.sch();
        let runs = s.runs(None, 10_000);
        Ok(s.list((self.now)()).iter().filter(|a| a["workspace"] == self.workspace.as_str()).map(|a| self.project(a, &runs)).collect())
    }
    fn update(&self, input: Value) -> Result<Value, String> {
        let id = input["id"].as_str().ok_or("id is required")?;
        let old = self.find(id).ok_or_else(|| format!("automation {id} not found"))?;
        let mut a = old.clone();
        for k in ["nextRunMs", "lastRun", "lastRunMs", "createdMs", "lastPushMs"] { if let Some(m) = a.as_object_mut() { m.remove(k); } }
        if let Some(t) = input["title"].as_str() { a["name"] = json!(t); }
        if let Some(p) = input["prompt"].as_str() { a["prompt"] = json!(p); }
        let sch_new = self.schedule_from(&input, Some(&old))?;
        match sch_new {
            Some((s, _)) => a["schedule"] = s,
            None => {
                if input["recurring"].as_bool() == Some(false) && a["schedule"].get("runAt").is_none() { return Err("cannot make an existing recurring schedule one-shot without a new cron or delayMinutes".into()) }
            }
        }
        let saved = self.sch().save(&a, "user")?;
        let runs = self.sch().runs(Some(id), 10_000);
        Ok(self.find(id).map(|f| self.project(&f, &runs)).unwrap_or_else(|| self.project(&saved, &runs)))
    }
    fn delete(&self, id: &str) -> Result<bool, String> {
        if self.find(id).is_none() { return Ok(false) }
        self.sch().delete(id, "user")
    }
}

/// `OffPeakCreate`/`OffPeakList` host side. `allowed_models` is the idle-time allow list, oldest to newest;
/// `enabled` is the gray-release switch.
pub struct ServiceOffPeakPort {
    pub service: Arc<OffPeakService>,
    pub workspace: String,
    pub enabled: Arc<dyn Fn() -> bool + Send + Sync>,
    pub allowed_models: Arc<dyn Fn() -> Vec<String> + Send + Sync>,
}

impl ServiceOffPeakPort {
    /// Value for the scheduler tick's `offPeak` flag: true while an idle-time task is running.
    pub fn off_peak_active(&self) -> bool {
        self.service.repo().list_non_terminal().map(|v| v.iter().any(|t| t.status == "running")).unwrap_or(false)
    }
}

impl OffPeakPort for ServiceOffPeakPort {
    fn create(&self, input: Value, session_id: &str) -> Result<OffPeakCreateOutcome, String> {
        let cv = |code: &str| OffPeakCreateOutcome::Err { failure_stage: "client_validation".into(), error_category: "client_validation".into(), error_code: code.into() };
        if !(self.enabled)() { return Ok(cv("offpeak_disabled")) }
        let allowed = (self.allowed_models)();
        let model = match input["model"].as_str().map(str::trim).filter(|m| !m.is_empty()) {
            None => allowed.last().cloned().ok_or("no idle-time model is available")?,
            Some(m) => match allowed.iter().find(|a| a.eq_ignore_ascii_case(m)) { Some(a) => a.clone(), None => return Ok(cv("model_not_allowed")) },
        };
        let mut sel = json!({"modelId": model});
        if let Some(l) = input["thoughtLevel"].as_str().filter(|l| !l.is_empty()) { sel["options"] = json!({"reasoningLevel": l}); }
        let params = CreateParams {
            title: input["title"].as_str().unwrap_or_default().to_string(),
            prompt: input["prompt"].as_str().unwrap_or_default().to_string(),
            permission_mode: input["permissionMode"].as_str().unwrap_or("yolo").to_string(),
            model_selection: sel,
            workspace_path: self.workspace.clone(),
            bound_session_id: Some(session_id.to_string()),
            ..Default::default()
        };
        Ok(match self.service.create_task(params) {
            CreateResult::Ok { task, .. } => OffPeakCreateOutcome::Ok { task: serde_json::to_value(&task).map_err(|e| e.to_string())? },
            CreateResult::Err { failure_stage, error_category, error_code, .. } => OffPeakCreateOutcome::Err { failure_stage, error_category, error_code },
        })
    }
    fn list(&self) -> Result<Vec<Value>, String> {
        let tasks = self.service.list().map_err(|e| format!("{e:?}"))?;
        Ok(tasks.iter().filter_map(|t| serde_json::to_value(t).ok()).collect())
    }
}
