//! CronCreate/CronList/CronUpdate/CronDelete + OffPeakCreate/OffPeakList, ported from
//! `cron.ts` and `off-peak.ts`. The ports own persistence and dispatch; these handlers own
//! validation, the turn gates, the output projection and the model wording.

use crate::contract;
use crate::messaging::{budget_tokens, call_info, parse_input};
use crate::ports::{AutomationPort, OffPeakCreateOutcome, OffPeakPort};
use crate::{Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Value};
use std::sync::Arc;

/// TS `toModelAutomation`: the projection the tools return (scheduleRule included — the reference
/// once dropped it here and the UI showed wrong intervals).
fn to_model_automation(a: &Value) -> Value {
    let mut out = json!({});
    for key in [
        "automationId",
        "title",
        "cronExpr",
        "prompt",
        "enabled",
        "lifecycleStatus",
        "nextRunAt",
        "lastRunAt",
        "runCount",
        "recurring",
        "maxRuns",
        "scheduleRule",
    ] {
        if let Some(v) = a.get(key) {
            out[key] = v.clone();
        }
    }
    out
}

/// Second layer of defense after the provider denylist: a cron write inside an automation turn is
/// refused on the executor's own fact, without touching the port (TS `assertNotAutomationTurn`).
fn assert_not_automation_turn(ctx: &ToolCtx, tool: &str) -> Result<(), ToolError> {
    if !call_info(ctx).automation_turn {
        return Ok(());
    }
    Err(ToolError::PermissionDenied(format!(
        "{tool} is not allowed while running a scheduled automation."
    )))
}

/// TS `assertNotOffPeakTurn` (the hint/recoverable options are only used by the workflow family).
fn assert_not_off_peak_turn(ctx: &ToolCtx, tool: &str) -> Result<(), ToolError> {
    if !call_info(ctx).off_peak_turn {
        return Ok(());
    }
    Err(ToolError::PermissionDenied(format!(
        "{tool} is not allowed while running an idle-time task."
    )))
}

/// The cron descriptions come from the contract, including CronCreate's promise that a schedule
/// "survives app restarts". That promise is held by a test on the store, not by anything here:
/// `reev_extensions::scheduler::restart_tests::a_schedule_survives_a_new_scheduler_over_the_same_directory`
/// writes an automation, drops the Scheduler, and reads it back through a second one over the same
/// directory. If that test ever fails, the sentence is wrong and the user loses schedules they
/// believe are set - so fix the sentence or the store, not the test.
macro_rules! cron_tool {
    ($struct:ident, $name:literal, $kind:expr, $body:expr) => {
        pub struct $struct {
            pub port: Arc<dyn AutomationPort>,
        }
        impl Tool for $struct {
            fn name(&self) -> &str {
                $name
            }
            fn description(&self) -> String {
                contract::get($name).unwrap().provider_description()
            }
            fn input_schema(&self) -> Value {
                contract::get($name).unwrap().input_schema.clone()
            }
            fn kind(&self) -> ToolKind {
                $kind
            }
            /// CONTRACT DEVIATION (owner decision): reference cron tools set needsApproval without
            /// alwaysAsk, so yolo bypasses the prompt; here a scheduled background automation is a
            /// prompt-injection amplifier, so writes prompt in every mode.
            fn always_ask(&self) -> bool {
                $kind == ToolKind::Admin
            }
            fn max_output_tokens(&self) -> Option<usize> {
                budget_tokens(contract::get($name).unwrap())
            }
            fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
                let c = contract::get($name).unwrap();
                let body: fn(&Self, &ToolCtx, Value) -> ToolResult = $body;
                let _ = c;
                body(self, ctx, input)
            }
        }
    };
}

fn pretty(output: &Value) -> String {
    // No formatModelContent in the reference for cron/off-peak: the executor's default object
    // rendering is JSON.stringify(output, null, 2).
    serde_json::to_string_pretty(output).unwrap_or_default()
}

cron_tool!(CronCreateTool, "CronCreate", ToolKind::Admin, |this: &CronCreateTool, ctx: &ToolCtx, input: Value| {
    assert_not_automation_turn(ctx, "CronCreate")?;
    let c = contract::get("CronCreate").unwrap();
    parse_input(c, &input)?;
    // A recurring automation has no run cap in this tree: ports_glue's schedule_from refuses
    // maxRuns > 1 for a one-shot and never stores the field otherwise, so {recurring: true,
    // maxRuns: 5} was accepted and dropped - the model set a limit that nothing enforced.
    if input.get("maxRuns").map(|v| !v.is_null()).unwrap_or(false)
        && input.get("recurring").and_then(Value::as_bool).unwrap_or(true)
    {
        return Err(ToolError::InvalidInput(
            "`maxRuns` only applies to a finite automation: pass `recurring: false` to make one that stops, or drop `maxRuns` - a recurring automation repeats until it is paused or deleted, and there is no run cap to set here.".into(),
        ));
    }
    let info = call_info(ctx);
    let automation = this.port.create(input, &info.session_id, info.model.clone()).map_err(ToolError::Failed)?;
    let id = automation["automationId"].as_str().unwrap_or_default().to_string();
    let output = json!({"automation": to_model_automation(&automation), "message": format!("Created automation {id}.")});
    Ok(ToolOutput::ok(pretty(&output)).with_meta(output))
});

cron_tool!(CronListTool, "CronList", ToolKind::Read, |this: &CronListTool, _ctx: &ToolCtx, input: Value| {
    let c = contract::get("CronList").unwrap();
    parse_input(c, &input)?;
    let automations: Vec<Value> = this.port.list().map_err(ToolError::Failed)?.iter().map(to_model_automation).collect();
    let output = json!({"automations": automations});
    Ok(ToolOutput::ok(pretty(&output)).with_meta(output))
});

cron_tool!(CronUpdateTool, "CronUpdate", ToolKind::Admin, |this: &CronUpdateTool, ctx: &ToolCtx, input: Value| {
    assert_not_automation_turn(ctx, "CronUpdate")?;
    let c = contract::get("CronUpdate").unwrap();
    parse_input(c, &input)?;
    let automation = this.port.update(input).map_err(ToolError::Failed)?;
    let id = automation["automationId"].as_str().unwrap_or_default().to_string();
    let output = json!({"automation": to_model_automation(&automation), "message": format!("Updated automation {id}.")});
    Ok(ToolOutput::ok(pretty(&output)).with_meta(output))
});

cron_tool!(CronDeleteTool, "CronDelete", ToolKind::Admin, |this: &CronDeleteTool, ctx: &ToolCtx, input: Value| {
    assert_not_automation_turn(ctx, "CronDelete")?;
    let c = contract::get("CronDelete").unwrap();
    parse_input(c, &input)?;
    let id = input["id"].as_str().unwrap_or_default().to_string();
    let deleted = this.port.delete(&id).map_err(ToolError::Failed)?;
    let message = if deleted {
        format!("Deleted automation {id}.")
    } else {
        format!("Automation {id} was not found in the current workspace.")
    };
    let output = json!({"deleted": deleted, "id": id, "message": message});
    Ok(ToolOutput::ok(pretty(&output)).with_meta(output))
});

// ---------------------------------------------------------------------------
// Off-peak
// ---------------------------------------------------------------------------

/// TS `throwOffPeakCreateFailure`: business failures become ToolExecutionFailed with wording the
/// model can relay; classification drives the text, never the message.
fn off_peak_create_failure(outcome: &(String, String, String)) -> ToolError {
    let (failure_stage, error_category, error_code) = outcome;
    let detail = match error_category.as_str() {
        "quota_3103" => "The idle-time task quota is used up for now. Tell the user the free quota is exhausted and they can retry later or review tasks in Automations.".to_string(),
        "eligibility_3101" => "The current account has no eligible Coding Plan connection for idle-time tasks. Tell the user to select a ZAI/BigModel Coding Plan connection first.".to_string(),
        "client_validation" => match error_code.as_str() {
            "model_not_allowed" => "The requested model is not in the idle-time allowed model list. Omit the model field to use the default allowed model.".to_string(),
            "session_bound" => "This session already has a pending idle-time task. Tell the user to wait for it to finish or cancel it in Automations before creating another one here.".to_string(),
            "offpeak_disabled" => "Idle-time tasks are not enabled for this account right now. Tell the user the feature is unavailable; do not retry with different parameters.".to_string(),
            _ => "The idle-time task input was rejected by validation.".to_string(),
        },
        "network" => "The idle-time ticket service is unreachable. Tell the user to retry later.".to_string(),
        _ => "Creating the idle-time task failed. Tell the user to retry from the Automations page.".to_string(),
    };
    let _ = failure_stage; // context field in the reference's CoreError, not part of the message
    ToolError::Failed(detail)
}

pub struct OffPeakCreateTool {
    pub port: Arc<dyn OffPeakPort>,
}

impl Tool for OffPeakCreateTool {
    fn name(&self) -> &str {
        "OffPeakCreate"
    }
    fn description(&self) -> String {
        contract::get("OffPeakCreate").unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        contract::get("OffPeakCreate").unwrap().input_schema.clone()
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Admin
    }
    /// CONTRACT DEVIATION (owner decision): same hardening as the cron writes - queueing an
    /// unattended idle-time task prompts in every mode, yolo included.
    fn always_ask(&self) -> bool {
        true
    }
    fn max_output_tokens(&self) -> Option<usize> {
        budget_tokens(contract::get("OffPeakCreate").unwrap())
    }

    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        assert_not_off_peak_turn(ctx, "OffPeakCreate")?;
        let c = contract::get("OffPeakCreate").unwrap();
        parse_input(c, &input)?;
        let info = call_info(ctx);
        match self.port.create(input, &info.session_id).map_err(ToolError::Failed)? {
            OffPeakCreateOutcome::Ok { task } => {
                let id = task["offPeakTaskId"].as_str().unwrap_or_default();
                let message = match task["queuePosition"].as_i64() {
                    Some(n) => format!("Created idle-time task {id} (#{n} in queue)."),
                    None => format!("Created idle-time task {id}."),
                };
                let output = json!({"task": task, "message": message});
                Ok(ToolOutput::ok(pretty(&output)).with_meta(output))
            }
            OffPeakCreateOutcome::Err { failure_stage, error_category, error_code } => {
                Err(off_peak_create_failure(&(failure_stage, error_category, error_code)))
            }
        }
    }
}

pub struct OffPeakListTool {
    pub port: Arc<dyn OffPeakPort>,
}

impl Tool for OffPeakListTool {
    fn name(&self) -> &str {
        "OffPeakList"
    }
    fn description(&self) -> String {
        contract::get("OffPeakList").unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        contract::get("OffPeakList").unwrap().input_schema.clone()
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn max_output_tokens(&self) -> Option<usize> {
        budget_tokens(contract::get("OffPeakList").unwrap())
    }

    fn call(&self, _ctx: &ToolCtx, input: Value) -> ToolResult {
        let c = contract::get("OffPeakList").unwrap();
        parse_input(c, &input)?;
        let tasks = self.port.list().map_err(ToolError::Failed)?;
        let output = json!({"tasks": tasks});
        Ok(ToolOutput::ok(pretty(&output)).with_meta(output))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perm::{DenyAsker, Permissions};
    use crate::ports::fakes::*;
    use serde_json::json;
    use std::sync::Mutex;

    fn tctx() -> ToolCtx {
        ToolCtx::new("/tmp", Permissions::new(crate::perm::Mode::Yolo, vec![]), Arc::new(DenyAsker))
    }

    #[test]
    fn cron_admin_tools_pass_the_registry_permission_gate() {
        use crate::perm::{FixedAsker, Answer, Mode};
        use crate::Registry;
        let input = json!({"title": "t", "prompt": "p", "cron": "*/20 * * * *", "recurring": true});
        let run = |mode: Mode, asker: Arc<dyn crate::perm::Asker>| {
            let port = Arc::new(FakeAutomation::default());
            let mut reg = Registry::new();
            reg.register(Arc::new(CronCreateTool { port: port.clone() }));
            let ctx = ToolCtx::new("/tmp", Permissions::new(mode, vec![]), asker);
            let out = reg.execute(&ctx, "CronCreate", input.clone());
            let created = port.created_with.lock().unwrap().len();
            (out.is_error, created)
        };
        // plan: denied; build with a refusing asker: denied; nothing reaches the port
        assert_eq!(run(Mode::Plan, Arc::new(DenyAsker)), (true, 0));
        assert_eq!(run(Mode::Build, Arc::new(DenyAsker)), (true, 0));
        assert_eq!(run(Mode::Edit, Arc::new(DenyAsker)), (true, 0));
        // build with an approving asker: created (the prompt happened)
        assert_eq!(run(Mode::Build, Arc::new(FixedAsker(Answer::Allow))), (false, 1));
        // alwaysAsk hardening: yolo no longer skips the prompt - a refusing asker denies,
        // an approving one creates (the engine registers the receipt via allow_for_session)
        assert_eq!(run(Mode::Yolo, Arc::new(DenyAsker)), (true, 0));
        assert_eq!(run(Mode::Yolo, Arc::new(FixedAsker(Answer::Allow))), (false, 1));
    }

    #[test]
    fn cron_create_list_update_delete() {
        let port = Arc::new(FakeAutomation::default());
        let ctx = tctx();
        ctx.call.lock().unwrap().session_id = "s1".into();
        ctx.call.lock().unwrap().model = Some("zai/glm-5".into());

        let create = CronCreateTool { port: port.clone() };
        let out = create
            .call(&ctx, json!({"title": "every 20 minutes", "prompt": "check mail", "cron": "*/20 * * * *", "recurring": true}))
            .unwrap();
        assert!(out.meta["message"].as_str().unwrap().starts_with("Created automation auto_1."));
        let (req, sid, model) = &port.created_with.lock().unwrap()[0];
        assert_eq!(req["title"], "every 20 minutes");
        assert_eq!(sid, "s1");
        assert_eq!(model.as_deref(), Some("zai/glm-5"));

        let list = CronListTool { port: port.clone() };
        let out = list.call(&ctx, json!({})).unwrap();
        assert_eq!(out.meta["automations"].as_array().unwrap().len(), 1);

        let update = CronUpdateTool { port: port.clone() };
        let out = update.call(&ctx, json!({"id": "auto_1", "title": "every 6 minutes"})).unwrap();
        assert!(out.meta["message"].as_str().unwrap().contains("Updated automation auto_1."));

        let delete = CronDeleteTool { port: port.clone() };
        let out = delete.call(&ctx, json!({"id": "auto_1"})).unwrap();
        assert_eq!(out.meta["deleted"], json!(true));
        assert_eq!(out.meta["message"], json!("Deleted automation auto_1."));
        let out = delete.call(&ctx, json!({"id": "auto_1"})).unwrap();
        assert_eq!(out.meta["deleted"], json!(false));
        assert_eq!(out.meta["message"], json!("Automation auto_1 was not found in the current workspace."));
    }

    #[test]
    fn always_ask_flags() {
        let port = Arc::new(FakeAutomation::default());
        assert!(CronCreateTool { port: port.clone() }.always_ask());
        assert!(CronUpdateTool { port: port.clone() }.always_ask());
        assert!(CronDeleteTool { port: port.clone() }.always_ask());
        assert!(!CronListTool { port: port.clone() }.always_ask());
        let off = || Arc::new(crate::ports::fakes::FakeOffPeak { outcome: Mutex::new(crate::ports::OffPeakCreateOutcome::Ok { task: json!({}) }) });
        assert!(OffPeakCreateTool { port: off() }.always_ask());
        assert!(!OffPeakListTool { port: off() }.always_ask());
    }

    #[test]
    fn cron_write_prompts_even_in_yolo_until_approved() {
        // CONTRACT DEVIATION: in yolo a cron write does not fire on the model's say-so. The
        // registry downgrades the yolo Allow to Ask; with no approval registered the call is
        // refused, and after the engine registers the user's approval it passes.
        let port = Arc::new(FakeAutomation::default());
        let mut reg = crate::Registry::new();
        reg.register(Arc::new(CronCreateTool { port: port.clone() }));
        let ctx = tctx();
        ctx.call.lock().unwrap().session_id = "s1".into();
        let input = json!({"title": "t", "prompt": "p", "cron": "0 9 * * *", "recurring": true});
        let out = reg.execute(&ctx, "CronCreate", input.clone());
        assert!(out.is_error, "{}", out.text);
        assert!(port.created_with.lock().unwrap().is_empty(), "nothing scheduled before approval");
        // the engine's approval receipt lets the retried call through
        ctx.allow_for_session("CronCreate", None);
        let out = reg.execute(&ctx, "CronCreate", input);
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(port.created_with.lock().unwrap().len(), 1);
    }

    #[test]
    fn cron_write_still_asks_in_build_mode() {
        let port = Arc::new(FakeAutomation::default());
        let mut reg = crate::Registry::new();
        reg.register(Arc::new(CronCreateTool { port }));
        let ctx = ToolCtx::new("/tmp", Permissions::new(crate::perm::Mode::Build, vec![]), Arc::new(DenyAsker));
        let out = reg.execute(&ctx, "CronCreate", json!({"title": "t", "prompt": "p", "cron": "0 9 * * *"}));
        assert!(out.is_error, "{}", out.text);
    }

    #[test]
    fn cron_writes_denied_inside_automation_turn() {
        let port = Arc::new(FakeAutomation::default());
        let ctx = tctx();
        ctx.call.lock().unwrap().automation_turn = true;
        let create = CronCreateTool { port: port.clone() };
        let e = create
            .call(&ctx, json!({"title": "t", "prompt": "p", "cron": "0 9 * * *", "recurring": true}))
            .unwrap_err();
        assert_eq!(e.to_string(), "permission denied: CronCreate is not allowed while running a scheduled automation.");
        assert!(port.created_with.lock().unwrap().is_empty()); // port never touched
        // reads stay allowed
        let list = CronListTool { port: port.clone() };
        assert!(list.call(&ctx, json!({})).is_ok());
    }

    #[test]
    fn off_peak_create_outcomes() {
        let port = Arc::new(FakeOffPeak {
            outcome: Mutex::new(OffPeakCreateOutcome::Ok { task: json!({"offPeakTaskId": "op_1", "queuePosition": 3}) }),
        });
        let ctx = tctx();
        let create = OffPeakCreateTool { port: port.clone() };
        let out = create.call(&ctx, json!({"title": "t", "prompt": "p"})).unwrap();
        assert_eq!(out.meta["message"], json!("Created idle-time task op_1 (#3 in queue)."));

        *port.outcome.lock().unwrap() = OffPeakCreateOutcome::Ok { task: json!({"offPeakTaskId": "op_2"}) };
        let out = create.call(&ctx, json!({"title": "t", "prompt": "p"})).unwrap();
        assert_eq!(out.meta["message"], json!("Created idle-time task op_2."));

        for (cat, code, expect) in [
            ("quota_3103", "", "quota is used up"),
            ("eligibility_3101", "", "no eligible Coding Plan connection"),
            ("client_validation", "model_not_allowed", "not in the idle-time allowed model list"),
            ("client_validation", "session_bound", "already has a pending idle-time task"),
            ("client_validation", "offpeak_disabled", "not enabled for this account"),
            ("client_validation", "other", "rejected by validation"),
            ("network", "", "unreachable"),
            ("surprise", "", "failed. Tell the user to retry from the Automations page."),
        ] {
            *port.outcome.lock().unwrap() = OffPeakCreateOutcome::Err {
                failure_stage: "create".into(),
                error_category: cat.into(),
                error_code: code.into(),
            };
            let e = create.call(&ctx, json!({"title": "t", "prompt": "p"})).unwrap_err();
            assert!(e.to_string().contains(expect), "{cat}/{code}: {e}");
        }

        // off-peak turn gate
        ctx.call.lock().unwrap().off_peak_turn = true;
        *port.outcome.lock().unwrap() = OffPeakCreateOutcome::Ok { task: json!({"offPeakTaskId": "op_9"}) };
        let e = create.call(&ctx, json!({"title": "t", "prompt": "p"})).unwrap_err();
        assert_eq!(e.to_string(), "permission denied: OffPeakCreate is not allowed while running an idle-time task.");
    }

    /// The bounds CronCreate/CronUpdate publish are enforced, and until now nothing said so.
    /// `parse_input` validates the input against the contract before the port is touched
    /// (automation.rs:101 and :120), and `contract::validate` implements exclusiveMinimum and
    /// maximum, so an out-of-range schedule is refused by name and never reaches persistence.
    ///
    /// This test exists because a published bound with no test behind it is indistinguishable from
    /// a bound nobody enforces - ListWorkflowRuns carried exactly that shape until the clamp order
    /// was fixed. Delete the `parse_input` line and this test goes red; that is the whole point.
    #[test]
    fn cron_bounds_are_refused_by_name_and_never_reach_the_port() {
        let port = Arc::new(FakeAutomation::default());
        let t = CronCreateTool { port: port.clone() };
        let refused = |input: Value| {
            let e = t.call(&tctx(), input).unwrap_err().to_string();
            assert!(port.created_with.lock().unwrap().is_empty(), "a refused schedule must not reach the port: {e}");
            e
        };
        // delayMinutes: .positive().max(525_600)
        assert!(refused(json!({"title":"t","prompt":"p","delayMinutes":0,"recurring":false})).contains("delayMinutes"));
        assert!(refused(json!({"title":"t","prompt":"p","delayMinutes":525_601,"recurring":false})).contains("delayMinutes"));
        // maxRuns: .positive()
        assert!(refused(json!({"title":"t","prompt":"p","cron":"*/20 * * * *","recurring":true,"maxRuns":0})).contains("maxRuns"));
        // interval: .min(1).max(200)
        assert!(refused(json!({"title":"t","prompt":"p","cron":"*/20 * * * *","recurring":true,"interval":201})).contains("interval"));
        // the edge of each bound is accepted, so the test pins a range and not a blanket refusal
        assert!(t.call(&tctx(), json!({"title":"t","prompt":"p","delayMinutes":525_600,"recurring":false})).is_ok());
        assert!(t.call(&tctx(), json!({"title":"t","prompt":"p","cron":"*/20 * * * *","recurring":true,"interval":200})).is_ok());

        // `maxRuns` on a recurring automation is not a cap this host can keep: ports_glue's
        // schedule_from refuses maxRuns > 1 for one-shots and never stores the field otherwise, so
        // {recurring: true, maxRuns: 5} used to be accepted and dropped. A number nothing enforces is
        // the silent-drop shape; it is refused by name now.
        let t = CronCreateTool { port: port.clone() };
        let e = t.call(&tctx(), json!({"title":"t","prompt":"p","cron":"0 9 * * *","recurring":true,"maxRuns":5})).unwrap_err().to_string();
        assert!(e.contains("maxRuns"), "the refusal names the field: {e}");
        assert!(e.contains("recurring"), "and the way out: {e}");
        // a finite automation still takes its cap
        assert!(t.call(&tctx(), json!({"title":"t","prompt":"p","cron":"0 9 * * *","recurring":false,"maxRuns":1})).is_ok());

        // CronUpdate reads the same bounds through the same call
        let t = CronUpdateTool { port: port.clone() };
        let e = t.call(&tctx(), json!({"id":"auto_1","interval":0})).unwrap_err().to_string();
        assert!(e.contains("interval"), "{e}");
    }
}
