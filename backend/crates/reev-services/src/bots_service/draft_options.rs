//! TS applyDraftConfigOptions (botsService.ts 2673-2705): apply the draft
//! mode to a freshly created task. This is the only choke point where mode
//! enters the agent session, so every bot task gets interaction-free
//! permissions (forced yolo for private chats).

use serde_json::{json, Value};

use super::commands::TaskServicePort;
use super::BotsOrchestration;

impl BotsOrchestration {
    /// TS applyDraftConfigOptions. `traceId` is debug-log only upstream.
    pub fn apply_draft_config_options(
        &self,
        tasks: &dyn TaskServicePort,
        context: &Value,
        task_id: &str,
    ) -> Result<(), String> {
        let draft = context.get("draftOptions").filter(|d| d.is_object());
        let Some(draft) = draft else { return Ok(()) };
        // Workspace configOptions describe the pre-switch workspace model;
        // they cannot validate the NEW task's config, so read the task's own.
        let config_options = tasks.task_config_options(context, task_id)?;
        let mode_option = config_options.iter().find(|o| {
            o.get("category").and_then(Value::as_str) == Some("mode")
                && o.get("type").and_then(Value::as_str) == Some("select")
        });
        let has_group = context.get("group").is_some_and(Value::is_object);
        // Bot hard-locks yolo: whatever the draft/inherited mode is, task
        // creation always gets yolo (private). Groups start from default.
        let mode = if has_group {
            draft.get("mode").and_then(Value::as_str).or(Some("default"))
        } else {
            Some(crate::bots_workspace::BOT_FORCED_MODE)
        };
        let forced_draft_mode = crate::bots_draft::resolve_supported_draft_mode(
            &config_options,
            mode,
            draft.get("provider").and_then(Value::as_str).unwrap_or(""),
        );
        let mode_option_id = mode_option
            .and_then(|o| o.get("id"))
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty());
        if (mode_option_id.is_some() && forced_draft_mode.is_some()) || has_group {
            // Group tasks always setMode even when the draft mode is
            // unsupported: the runtime keeps its own default.
            tasks.set_mode(
                context,
                &json!({
                    "taskId": task_id,
                    "mode": forced_draft_mode.as_deref().unwrap_or("default"),
                }),
            )?;
        }
        // else if mode_option_id.is_some(): provider does not support yolo
        // (non ZCode Agent) — keep its default mode (upstream debug log).
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots_service::tests_support::*;
    use std::sync::Mutex;

    struct ModeTasks {
        options: Vec<Value>,
        set: Mutex<Vec<Value>>,
    }

    impl TaskServicePort for ModeTasks {
        fn list_tasks(&self, _: &Value) -> Result<Vec<Value>, String> {
            unimplemented!()
        }
        fn task_snapshot(&self, _: &Value, _: &str) -> Result<Value, String> {
            unimplemented!()
        }
        fn task_config_options(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> {
            Ok(self.options.clone())
        }
        fn cancel_bot_group_input(&self, _: &Value, _: &Value) -> Result<Value, String> {
            unimplemented!()
        }
        fn bot_group_task_block_reason(&self, _: &Value, _: &str) -> Option<Result<Option<String>, String>> {
            None
        }
        fn set_mode(&self, _: &Value, request: &Value) -> Result<(), String> {
            self.set.lock().unwrap().push(request.clone());
            Ok(())
        }
    }

    fn mode_options() -> Vec<Value> {
        vec![json!({
            "id": "mode", "category": "mode", "type": "select",
            "options": [{"value": "default"}, {"value": "yolo"}, {"value": "plan"}],
        })]
    }

    fn orch() -> BotsOrchestration {
        orchestration_for_inbound(json!({"bots": []}), json!({"bots": {}}))
    }

    #[test]
    fn no_draft_options_is_a_noop() {
        let t = ModeTasks { options: mode_options(), set: Mutex::new(vec![]) };
        orch().apply_draft_config_options(&t, &json!({"botId": "b1"}), "t1").unwrap();
        assert!(t.set.lock().unwrap().is_empty());
    }

    #[test]
    fn private_task_forces_yolo() {
        let t = ModeTasks { options: mode_options(), set: Mutex::new(vec![]) };
        let context = json!({"botId": "b1", "draftOptions": {"mode": "plan", "provider": "zcode"}});
        orch().apply_draft_config_options(&t, &context, "t1").unwrap();
        assert_eq!(t.set.lock().unwrap()[0]["mode"], "yolo");
    }

    #[test]
    fn group_task_uses_draft_mode_and_sets_even_when_unsupported() {
        let options = vec![json!({
            "id": "mode", "category": "mode", "type": "select",
            "options": [{"value": "default"}],
        })];
        let t = ModeTasks { options, set: Mutex::new(vec![]) };
        let context = json!({
            "botId": "b1",
            "group": {"chatId": "c1"},
            "draftOptions": {"mode": "yolo", "provider": "zcode"},
        });
        // yolo unsupported by the provider: group still calls setMode,
        // falling back to default.
        orch().apply_draft_config_options(&t, &context, "t1").unwrap();
        assert_eq!(t.set.lock().unwrap()[0]["mode"], "default");
    }

    #[test]
    fn private_task_without_mode_option_skips() {
        let t = ModeTasks { options: vec![], set: Mutex::new(vec![]) };
        let context = json!({"botId": "b1", "draftOptions": {"provider": "zcode"}});
        orch().apply_draft_config_options(&t, &context, "t1").unwrap();
        assert!(t.set.lock().unwrap().is_empty());
    }
}
