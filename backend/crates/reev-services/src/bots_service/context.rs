//! Context reads + draft transitions (botsService.ts readContext 952-1062,
//! capturePrivateContextToken 1500-1521, writeDraftContext 1730-1752).
//! Workspace/draft helpers belong to the services lane's workspaceHelpers;
//! until that lands they are injected behind WorkspaceRuntimePort with the
//! exact TS semantics.

use std::sync::Arc;

use serde_json::{json, Map, Value};

use crate::bots_core::{
    find_authorized_bot, first_allowed_workspace, normalize_configured_allowed_workspaces,
};

use super::{
    get_bot_conversation_key, get_bot_state_key, obj, obj_mut, weixin_context_key,
    BotsOrchestration,
};

/// Workspace/draft/runtime helpers readContext and the /new, /workspace,
/// group-enable handlers need. The pure parts (workspaceHelpers.ts) are the
/// services lane's pending delivery; implementors can delegate.
pub trait WorkspaceRuntimePort: Send + Sync {
    /// TS ensureBotStorageMigrated (storageMigration, services lane pending).
    fn ensure_storage_migrated(&self) -> Result<(), String>;
    /// TS normalizeWorkspaceRef: resolve a legacy SSH alias through the
    /// trusted host before matching projects.
    fn normalize_workspace_ref(&self, workspace_ref: &Value) -> Result<Value, String>;
    /// TS upgradeLegacyContext + readProjectCatalog.
    fn upgrade_legacy_context(&self, context: &Value) -> Result<Value, String>;
    /// TS listWorkspaceRefs.
    fn list_workspace_refs(&self) -> Result<Vec<Value>, String>;
    /// TS bindProject: returns the execution fields (workspacePath,
    /// workspaceIdentity, workspaceId, projectId, hostId, ...).
    fn bind_project(&self, workspace: &Value) -> Result<Value, String>;
    /// TS buildInitializedDraftOptions.
    fn build_initialized_draft_options(&self, execution: &Value) -> Result<Value, String>;
    /// TS buildActiveTaskDraftOptions.
    fn build_active_task_draft_options(&self, context: &Value) -> Result<Value, String>;
    /// Provider adapter resolveTopic: title/url/rootMessageId patch.
    fn resolve_topic(&self, bot: &Value, actor: &Value) -> Result<Map<String, Value>, String>;
    /// TS normalizeBotWorkspaceConfig: returns {config, bot, user} with the
    /// current workspace ref synced in (workspaceHelpers, services lane).
    fn normalize_bot_workspace_config(
        &self,
        config: &Value,
        bot: &Value,
        current_ref: &Value,
    ) -> Result<Value, String>;
}

impl BotsOrchestration {
    /// TS readContext.
    pub fn read_context(
        &self,
        actor: &Value,
        bot: &Value,
        ws: &dyn WorkspaceRuntimePort,
    ) -> Result<Option<Value>, String> {
        ws.ensure_storage_migrated()?;
        let key = get_bot_conversation_key(actor)?;
        let state = self.repo.read_state()?;
        let existing = obj(state.get("bots").unwrap_or(&Value::Null)).get(&key).cloned();
        if let Some(existing) = existing {
            if existing.get("hostId").is_some() {
                return Ok(Some(existing));
            }
            // Legacy SSH aliases must resolve through the trusted host first.
            let resolved = ws.normalize_workspace_ref(&json!({
                "workspacePath": existing.get("workspacePath").cloned().unwrap_or(Value::Null),
                "workspaceIdentity": existing.get("workspaceIdentity").cloned().unwrap_or(Value::Null),
            }))?;
            let mut merged = obj(&existing).clone();
            merged.insert(
                "workspacePath".into(),
                resolved.get("workspacePath").cloned().unwrap_or(Value::Null),
            );
            merged.insert(
                "workspaceIdentity".into(),
                resolved.get("workspaceIdentity").cloned().unwrap_or(Value::Null),
            );
            let next = ws.upgrade_legacy_context(&Value::Object(merged))?;
            let updated = self.repo.update_context(&key, &|current| {
                if let Some(c) = current {
                    if c.get("hostId").is_some() {
                        return Some(c.clone());
                    }
                }
                // TS {...current, ...next}: current may be undefined.
                let mut m = current.map(|c| obj(c).clone()).unwrap_or_default();
                for (k, v) in obj(&next) {
                    m.insert(k.clone(), v.clone());
                }
                Some(Value::Object(m))
            })?;
            return Ok(updated);
        }

        if actor.get("chatType").and_then(Value::as_str) == Some("group") {
            if actor.get("threadId").is_none_or(Value::is_null) {
                return Ok(None);
            }
            let mut parent_actor = obj(actor).clone();
            parent_actor.remove("threadId");
            parent_actor.remove("conversationThreadId");
            let parent_key = get_bot_conversation_key(&Value::Object(parent_actor))?;
            let parent = obj(state.get("bots").unwrap_or(&Value::Null)).get(&parent_key).cloned();
            let Some(parent) = parent else { return Ok(None) };
            let parent_group = parent.get("group").cloned().unwrap_or(Value::Null);
            if parent_group.get("enabled").and_then(Value::as_bool) != Some(true)
                || parent_group.get("ownerId").and_then(Value::as_str)
                    != bot.get("providerUserId").and_then(Value::as_str)
            {
                return Ok(None);
            }
            let mut topic_title = actor.get("topicTitle").cloned().unwrap_or(Value::Null);
            let mut topic_url = actor.get("topicUrl").cloned().unwrap_or(Value::Null);
            let mut root_message_id = actor.get("rootMessageId").cloned().unwrap_or(Value::Null);
            if topic_title.is_null()
                && actor.get("providerMessageId").and_then(Value::as_str).is_some()
            {
                match ws.resolve_topic(bot, actor) {
                    Ok(patch) => {
                        if let Some(v) = patch.get("topicTitle") {
                            topic_title = v.clone();
                        }
                        if let Some(v) = patch.get("topicUrl") {
                            topic_url = v.clone();
                        }
                        if let Some(v) = patch.get("rootMessageId") {
                            if !v.is_null() {
                                root_message_id = v.clone();
                            }
                        }
                    }
                    Err(_) => {
                        // Missing read permission only costs the title.
                        topic_title = actor.get("threadId").cloned().unwrap_or(Value::Null);
                    }
                }
            }
            // A topic inherits the config snapshot only: never the default
            // task's inputs, elicitations or approval grants.
            let mut draft = ws.build_active_task_draft_options(&parent)?;
            obj_mut(&mut draft).insert("mode".into(), json!("default"));
            let mut current_options =
                obj(parent_group.get("currentOptions").unwrap_or(&Value::Null)).clone();
            current_options.insert("mode".into(), json!("default"));
            let topic = json!({
                "botId": bot.get("id").cloned().unwrap_or(Value::Null),
                "workspacePath": parent.get("workspacePath").cloned().unwrap_or(Value::Null),
                "workspaceIdentity": parent.get("workspaceIdentity").cloned().unwrap_or(Value::Null),
                "workspaceId": parent.get("workspaceId").cloned().unwrap_or(Value::Null),
                "projectId": parent.get("projectId").cloned().unwrap_or(Value::Null),
                "hostId": parent.get("hostId").cloned().unwrap_or(Value::Null),
                "additionalDirectories": parent.get("additionalDirectories").cloned().unwrap_or(Value::Null),
                "mode": "draft",
                "activeTaskId": Value::Null,
                "updatedAt": (self.now)(),
                "draftOptions": draft,
                "group": {
                    "chatId": parent_group.get("chatId").cloned().unwrap_or(Value::Null),
                    "threadId": actor.get("threadId").cloned().unwrap_or(Value::Null),
                    "rootMessageId": root_message_id,
                    "topicTitle": topic_title,
                    "topicUrl": topic_url,
                    "name": parent_group.get("name").cloned().unwrap_or(Value::Null),
                    "ownerId": parent_group.get("ownerId").cloned().unwrap_or(Value::Null),
                    "enabled": true,
                    "authorizationId": parent_group.get("authorizationId").cloned().unwrap_or(Value::Null),
                    "taskIds": [],
                    "currentOptions": Value::Object(current_options),
                },
            });
            let topic_key = get_bot_state_key(&topic)?;
            let parent_state_key = get_bot_state_key(&parent)?;
            {
                let _g = crate::lock_recover(&self.state_write_lock);
                let mut latest = self.repo.read_state()?;
                let bots = obj_mut(latest.get_mut("bots").unwrap());
                let current_parent = bots.get(&parent_state_key).cloned();
                let authorized = current_parent
                    .as_ref()
                    .and_then(|p| p.pointer("/group/authorizationId"))
                    .and_then(Value::as_str)
                    == topic.pointer("/group/authorizationId").and_then(Value::as_str)
                    && current_parent
                        .as_ref()
                        .and_then(|p| p.pointer("/group/enabled"))
                        .and_then(Value::as_bool)
                        == Some(true);
                if !bots.contains_key(&topic_key) && authorized {
                    bots.insert(topic_key.clone(), topic);
                    self.repo.write_state(latest)?;
                }
            }
            let state = self.repo.read_state()?;
            return Ok(obj(state.get("bots").unwrap_or(&Value::Null)).get(&topic_key).cloned());
        }

        // Private: first allowed workspace + bind.
        let workspaces = ws.list_workspace_refs()?;
        let allowed = normalize_configured_allowed_workspaces(
            &bot.get("allowedWorkspaces")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect::<Vec<_>>())
                .unwrap_or_default(),
            &workspaces,
        );
        let mut bot_with_allowed = obj(bot).clone();
        bot_with_allowed.insert("allowedWorkspaces".into(), json!(allowed));
        let workspace =
            first_allowed_workspace(&workspaces, &Value::Object(bot_with_allowed));
        let Some(workspace) = workspace else { return Ok(None) };
        let execution = ws.bind_project(&workspace)?;
        let draft = ws.build_initialized_draft_options(&execution)?;
        let mut context = json!({
            "botId": bot.get("id").cloned().unwrap_or(Value::Null),
            "mode": "draft",
            "activeTaskId": Value::Null,
            "draftOptions": draft,
            "updatedAt": (self.now)(),
        });
        for (k, v) in obj(&execution) {
            obj_mut(&mut context).insert(k.clone(), v.clone());
        }
        let bot_id = bot.get("id").and_then(Value::as_str).unwrap_or("");
        let updated = self.repo.update_context(bot_id, &|current| {
            if let Some(c) = current {
                if c.get("hostId").is_some() {
                    return Some(c.clone());
                }
            }
            let mut m = current.map(|c| obj(c).clone()).unwrap_or_default();
            for (k, v) in obj(&context) {
                m.insert(k.clone(), v.clone());
            }
            Some(Value::Object(m))
        })?;
        Ok(updated)
    }

    /// TS capturePrivateContextToken: iLink's config.providerUserId is the
    /// bot identity, never the outbound recipient.
    pub fn capture_private_context_token(&self, message: &Value) -> Result<(), String> {
        let actor = message.get("actor").cloned().unwrap_or(Value::Null);
        if actor.get("provider").and_then(Value::as_str) != Some("weixin")
            || actor.get("chatType").and_then(Value::as_str) != Some("private")
        {
            return Ok(());
        }
        let config = self.repo.read_config()?;
        let Some(bot) = find_authorized_bot(&config, &actor) else { return Ok(()) };
        if bot.get("id").and_then(Value::as_str)
            != message.get("botId").and_then(Value::as_str)
        {
            return Ok(());
        }
        let bot_id = bot.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        let recipient = actor.get("providerUserId").and_then(Value::as_str).unwrap_or("");
        {
            let _g = crate::lock_recover(&self.state_write_lock);
            let mut state = self.repo.read_state()?;
            let bots = obj_mut(state.get_mut("bots").unwrap());
            if let Some(latest) = bots.get(&bot_id).cloned() {
                if latest.get("privateRecipientId").and_then(Value::as_str) != Some(recipient) {
                    let mut next = obj(&latest).clone();
                    next.insert("privateRecipientId".into(), json!(recipient));
                    next.insert("privateBindingId".into(), json!((self.new_uuid)()));
                    bots.insert(bot_id.clone(), Value::Object(next));
                    self.repo.write_state(state)?;
                }
            }
        }
        if let (Some(token), Some(save)) = (
            actor.get("providerContextToken").and_then(Value::as_str),
            &self.credential_save,
        ) {
            save(&weixin_context_key(&bot, recipient), token);
        }
        if let Some(hook) = &self.reconcile_private {
            hook(&bot_id);
        }
        Ok(())
    }

    /// TS writeDraftContext: all server-side "enter new task draft" state
    /// changes funnel through one helper so stale task/permission state never
    /// leaks across workspaces.
    pub fn write_draft_context(
        &self,
        context: &Value,
        draft_options: Option<Value>,
        selections: &super::selections::PendingSelections,
    ) -> Result<Value, String> {
        let mut draft = obj(context).clone();
        draft.insert("mode".into(), json!("draft"));
        draft.insert("activeTaskId".into(), Value::Null);
        match draft_options {
            Some(o) => {
                draft.insert("draftOptions".into(), o);
            }
            None => {
                draft.remove("draftOptions");
            }
        }
        draft.remove("pendingPermissionOptions");
        draft.remove("pendingElicitation");
        let draft = Value::Object(draft);
        let bot_id = context.get("botId").and_then(Value::as_str).unwrap_or("");
        if let Some(group) = context.get("group") {
            let chat_id = group.get("chatId").and_then(Value::as_str).unwrap_or("");
            selections.clear_group_for_bot(bot_id, chat_id);
        } else {
            selections.clear_private_for_bot(bot_id);
        }
        let written = self.write_context(&draft, false, None)?;
        if let (Some(group), Some(active)) = (
            context.get("group"),
            context.get("activeTaskId").and_then(Value::as_str),
        ) {
            if !group.is_null() && !active.is_empty() {
                if let Some(hook) = &self.stop_group_sync {
                    hook(&json!({
                        "workspaceKey": crate::bots_core::workspace_key(
                            context.get("workspacePath").and_then(Value::as_str).unwrap_or(""),
                            context.get("workspaceIdentity").and_then(Value::as_str),
                        ),
                        "activeTaskId": active,
                        "stateKey": get_bot_state_key(context)?,
                    }));
                }
            }
        }
        Ok(written)
    }
}

/// Shared Arc wrapper so handlers can clone the port cheaply.
pub type SharedWorkspaceRuntime = Arc<dyn WorkspaceRuntimePort>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots_service::selections::PendingSelections;
    use crate::bots_service::tests_support::*;
    use std::sync::Mutex;

    struct FakeWs {
        refs: Vec<Value>,
        draft: Value,
    }

    impl WorkspaceRuntimePort for FakeWs {
        fn ensure_storage_migrated(&self) -> Result<(), String> {
            Ok(())
        }
        fn normalize_workspace_ref(&self, r: &Value) -> Result<Value, String> {
            Ok(r.clone())
        }
        fn upgrade_legacy_context(&self, c: &Value) -> Result<Value, String> {
            let mut m = c.as_object().unwrap().clone();
            m.insert("hostId".into(), json!("local"));
            Ok(Value::Object(m))
        }
        fn list_workspace_refs(&self) -> Result<Vec<Value>, String> {
            Ok(self.refs.clone())
        }
        fn bind_project(&self, w: &Value) -> Result<Value, String> {
            Ok(json!({
                "workspacePath": w["path"], "workspaceIdentity": Value::Null,
                "workspaceId": w["id"],
            }))
        }
        fn build_initialized_draft_options(&self, _: &Value) -> Result<Value, String> {
            Ok(self.draft.clone())
        }
        fn build_active_task_draft_options(&self, _: &Value) -> Result<Value, String> {
            Ok(self.draft.clone())
        }
        fn resolve_topic(&self, _: &Value, _: &Value) -> Result<Map<String, Value>, String> {
            Ok(Map::new())
        }
        fn normalize_bot_workspace_config(
            &self,
            config: &Value,
            bot: &Value,
            _: &Value,
        ) -> Result<Value, String> {
            Ok(json!({"config": config, "bot": bot, "user": bot}))
        }
    }

    fn ws_port() -> FakeWs {
        FakeWs {
            refs: vec![json!({"id": "ws-a", "path": "/w"})],
            draft: json!({"modelSelection": {"model": "m1"}}),
        }
    }

    fn bot() -> Value {
        json!({"id": "b1", "providerUserId": "u1"})
    }

    #[test]
    fn read_context_existing_with_host_id_returns_as_is() {
        let state = json!({"bots": {"b1": {"botId": "b1", "hostId": "local"}}});
        let (o, _, _) = orchestration(json!({}), state);
        let actor = json!({"botId": "b1", "chatType": "private"});
        let got = o.read_context(&actor, &bot(), &ws_port()).unwrap().unwrap();
        assert_eq!(got["hostId"], "local");
    }

    #[test]
    fn read_context_private_binds_first_allowed_workspace() {
        let (o, _, _) = orchestration(json!({}), json!({"bots": {}}));
        let actor = json!({"botId": "b1", "chatType": "private"});
        let got = o.read_context(&actor, &bot(), &ws_port()).unwrap().unwrap();
        assert_eq!(got["workspacePath"], "/w");
        assert_eq!(got["workspaceId"], "ws-a");
        assert_eq!(got["mode"], "draft");
        assert_eq!(got["draftOptions"]["modelSelection"]["model"], "m1");
    }

    #[test]
    fn read_context_group_without_thread_is_none() {
        let (o, _, _) = orchestration(json!({}), json!({"bots": {}}));
        let actor = json!({"botId": "b1", "chatType": "group", "chatId": "c1"});
        assert!(o.read_context(&actor, &bot(), &ws_port()).unwrap().is_none());
    }

    #[test]
    fn read_context_topic_inherits_parent_snapshot_only() {
        let parent_key = "[\"b1\",\"c1\"]";
        let state = json!({"bots": {parent_key: {
            "botId": "b1", "workspacePath": "/w", "workspaceId": "ws-a",
            "projectId": "p1", "hostId": "local",
            "group": {
                "chatId": "c1", "enabled": true, "ownerId": "u1",
                "authorizationId": "A", "name": "Chat",
                "currentOptions": {"modelSelection": {"model": "m9"}, "mode": "plan"},
                "inputs": {"i1": {"x": 1}},
            },
        }}});
        let (o, repo, _) = orchestration(json!({}), state);
        let actor = json!({
            "botId": "b1", "chatType": "group", "chatId": "c1", "threadId": "t9",
        });
        let got = o.read_context(&actor, &bot(), &ws_port()).unwrap().unwrap();
        assert_eq!(got["group"]["threadId"], "t9");
        assert_eq!(got["group"]["authorizationId"], "A");
        assert_eq!(got["group"]["currentOptions"]["mode"], "default");
        assert_eq!(got["group"]["currentOptions"]["modelSelection"]["model"], "m9");
        assert!(got["group"].get("inputs").is_none());
        assert_eq!(got["projectId"], "p1");
        assert_eq!(got["mode"], "draft");
        // Persisted under the topic key.
        assert!(repo.state()["bots"].as_object().unwrap().contains_key("[\"b1\",\"c1\",\"t9\"]"));
    }

    #[test]
    fn capture_token_rebinds_recipient_and_saves_credential() {
        let state = json!({"bots": {"b1": {"botId": "b1", "privateRecipientId": "old-user"}}});
        let config = json!({"bots": [{
            "id": "b1", "provider": "weixin", "providerUserId": "bot-self",
            "enabled": true,
            "boundUsers": [{"providerUserId": "u-new"}],
        }]});
        let (mut o, repo, _) = orchestration(config, state);
        let saved = Arc::new(Mutex::new(vec![]));
        let s = saved.clone();
        o.credential_save = Some(Arc::new(move |k: &str, v: &str| {
            s.lock().unwrap().push((k.to_string(), v.to_string()));
        }));
        let reconciled = Arc::new(Mutex::new(vec![]));
        let r = reconciled.clone();
        o.reconcile_private = Some(Arc::new(move |id: &str| {
            r.lock().unwrap().push(id.to_string());
        }));
        let message = json!({
            "botId": "b1",
            "actor": {
                "botId": "b1", "provider": "weixin", "chatType": "private",
                "providerUserId": "u-new", "providerContextToken": "tok-1",
            },
        });
        o.capture_private_context_token(&message).unwrap();
        let ctx = &repo.state()["bots"]["b1"];
        assert_eq!(ctx["privateRecipientId"], "u-new");
        assert!(ctx["privateBindingId"].as_str().unwrap().starts_with("uuid-"));
        let saved = saved.lock().unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].1, "tok-1");
        assert!(saved[0].0.starts_with("bot-weixin-context-"));
        assert_eq!(reconciled.lock().unwrap().as_slice(), &["b1".to_string()]);
    }

    #[test]
    fn write_draft_context_resets_and_clears_selections() {
        let state = json!({"bots": {"b1": {
            "botId": "b1", "activeTaskId": "t1", "privateBindingId": "B",
            "workspacePath": "/w", "workspaceIdentity": Value::Null,
            "pendingPermissionOptions": {"x": 1}, "pendingElicitation": {"y": 2},
        }}});
        let (o, _, _) = orchestration(json!({}), state);
        let selections = PendingSelections::new();
        let actor = json!({"botId": "b1", "provider": "telegram", "chatType": "private",
            "providerUserId": "u1", "chatId": Value::Null});
        selections.set(&actor, json!({"action": "task.set", "options": []}));
        let context = repo_state_context(&o);
        let written = o
            .write_draft_context(&context, Some(json!({"mode": "default"})), &selections)
            .unwrap();
        assert_eq!(written["mode"], "draft");
        assert!(written["activeTaskId"].is_null());
        assert!(written.get("pendingPermissionOptions").is_none());
        assert!(written.get("pendingElicitation").is_none());
        assert!(selections.resolve_option(&actor, "task.set", "1").is_none());
    }

    fn repo_state_context(o: &BotsOrchestration) -> Value {
        o.repo.read_state().unwrap()["bots"]["b1"].clone()
    }
}

/// WorkspaceRuntimePort backed by the services lane's bots_workspace.rs for
/// the pure helpers, with runtime seams (catalog, project binding, provider
/// topic resolution) injected as closures.
pub struct ClosureWorkspaceRuntime {
    /// Trusted-host SSH alias resolution (normalizeWorkspaceRef's resolve).
    pub resolve_alias: Arc<dyn Fn(&str, &str) -> Option<(String, String)> + Send + Sync>,
    /// TS ensureBotStorageMigrated: with BotsRepo, migration runs on first
    /// read; a hook may still pin it explicitly.
    pub ensure_migrated: Option<Arc<dyn Fn() -> Result<(), String> + Send + Sync>>,
    /// TS upgradeLegacyContext + readProjectCatalog.
    pub upgrade_legacy: Arc<dyn Fn(&Value) -> Result<Value, String> + Send + Sync>,
    /// TS listWorkspaceRefs.
    pub list_refs: Arc<dyn Fn() -> Result<Vec<Value>, String> + Send + Sync>,
    /// TS bindProject.
    pub bind: Arc<dyn Fn(&Value) -> Result<Value, String> + Send + Sync>,
    /// TS buildInitializedDraftOptions.
    pub draft_initialized: Arc<dyn Fn(&Value) -> Result<Value, String> + Send + Sync>,
    /// TS buildActiveTaskDraftOptions.
    pub draft_active: Arc<dyn Fn(&Value) -> Result<Value, String> + Send + Sync>,
    /// Provider adapter resolveTopic.
    pub topic: Arc<dyn Fn(&Value, &Value) -> Result<Map<String, Value>, String> + Send + Sync>,
    /// TS normalizeBotWorkspaceConfig (returns {config, bot, user}).
    pub normalize_config:
        Arc<dyn Fn(&Value, &Value, &Value) -> Result<Value, String> + Send + Sync>,
}

impl WorkspaceRuntimePort for ClosureWorkspaceRuntime {
    fn ensure_storage_migrated(&self) -> Result<(), String> {
        match &self.ensure_migrated {
            Some(f) => f(),
            None => Ok(()),
        }
    }

    fn normalize_workspace_ref(&self, workspace_ref: &Value) -> Result<Value, String> {
        let typed: crate::bots_workspace::BotWorkspaceRef =
            serde_json::from_value(workspace_ref.clone()).map_err(|e| e.to_string())?;
        let resolve = &self.resolve_alias;
        let out = crate::bots_workspace::normalize_workspace_ref(&typed, |path, identity| {
            resolve(path, identity)
        });
        serde_json::to_value(out).map_err(|e| e.to_string())
    }

    fn upgrade_legacy_context(&self, context: &Value) -> Result<Value, String> {
        (self.upgrade_legacy)(context)
    }

    fn list_workspace_refs(&self) -> Result<Vec<Value>, String> {
        (self.list_refs)()
    }

    fn bind_project(&self, workspace: &Value) -> Result<Value, String> {
        (self.bind)(workspace)
    }

    fn build_initialized_draft_options(&self, execution: &Value) -> Result<Value, String> {
        (self.draft_initialized)(execution)
    }

    fn build_active_task_draft_options(&self, context: &Value) -> Result<Value, String> {
        (self.draft_active)(context)
    }

    fn resolve_topic(&self, bot: &Value, actor: &Value) -> Result<Map<String, Value>, String> {
        (self.topic)(bot, actor)
    }

    fn normalize_bot_workspace_config(
        &self,
        config: &Value,
        bot: &Value,
        current_ref: &Value,
    ) -> Result<Value, String> {
        (self.normalize_config)(config, bot, current_ref)
    }
}

#[cfg(test)]
mod adapter_tests {
    use super::*;
    use serde_json::json;
    use std::sync::Arc;

    fn runtime() -> ClosureWorkspaceRuntime {
        ClosureWorkspaceRuntime {
            resolve_alias: Arc::new(|path, _| {
                if path == "old-alias" {
                    Some(("host-1".into(), "/real/path".into()))
                } else {
                    None
                }
            }),
            ensure_migrated: None,
            upgrade_legacy: Arc::new(|c| Ok(c.clone())),
            list_refs: Arc::new(|| Ok(vec![])),
            bind: Arc::new(|w| Ok(w.clone())),
            draft_initialized: Arc::new(|_| Ok(json!({}))),
            draft_active: Arc::new(|_| Ok(json!({}))),
            topic: Arc::new(|_, _| Ok(Map::new())),
            normalize_config: Arc::new(|c, b, _| Ok(json!({"config": c, "bot": b, "user": b}))),
        }
    }

    #[test]
    fn normalize_workspace_ref_delegates_to_services_helper() {
        let rt = runtime();
        let out = rt
            .normalize_workspace_ref(&json!({
                "id": "x", "label": "x", "workspacePath": "/p",
            }))
            .unwrap();
        assert_eq!(out["workspacePath"], "/p");
    }
}
