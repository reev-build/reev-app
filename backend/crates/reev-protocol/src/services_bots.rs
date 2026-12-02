//! `bots` channel: the IBotsService RPC surface (botsService.ts service
//! object) over `reev_services::bots_service`. Command names are 1:1 with
//! the TS interface. Inbound/callback entry points and the workspace-bound
//! methods (listWorkspaceRefs, validate/readTopicResource,
//! retryTopicPreparation, syncAppRuntimePreferences) land with the
//! bot-project-runtime lease router (slice g2).
//!
//! Wiring notes:
//! - TS has one global serializeStateWrite; the hub keeps two (orchestration
//!   + outbound) until the runtime layer merges them.
//! - The queue-card store is in-memory with a no-op render until the inbound
//!   pipeline wires the repo-backed card store; none of the commands below
//!   exercise card rendering.
//! - getTopicDetails summaries and watchAutomationRun's group pre-check use a
//!   null task service (TS treats both as optional runtime methods); the
//!   lease router supplies the real one.

use crate::services::{svc_err, EventSink, Service, ServiceRegistry, SvcResult};
use reev_services::bots_feishu as feishu_reg;
use reev_services::bots_providers::{
    BotProviderAdapter, CredentialLoader, TelegramBotProvider, WebhookBotProvider,
};
use reev_services::bots_repo::BotsRepo;
use reev_services::bots_service::commands::TaskServicePort;
use reev_services::bots_service::context::WorkspaceRuntimePort;
use reev_services::bots_service::delivery::{
    GroupDeliveryThrottle, GroupQueueCardStore, GroupQueueCardSync,
};
use reev_services::bots_service::outbound::OutboundService;
use reev_services::bots_service::typing::AdapterResolver;
use reev_services::bots_service::{BotsOrchestration, BroadcastPort};
use reev_services::bots_weixin as weixin_reg;
use reev_services::credential::CredentialService;
use reev_services::http_ureq::UreqClient;
use reev_services::oauth_providers::HttpClient;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

const COMMANDS: &[&str] = &[
    "getStatus",
    "getConfig",
    "saveConfig",
    "listBots",
    "saveBot",
    "removeBotSecret",
    "deleteBot",
    "testBot",
    "createBindCode",
    "getBotStates",
    "resetBotState",
    "getGroupMemberNames",
    "setGroupEnabled",
    "reconcileGroupResult",
    "resendGroupResult",
    "retryPrivateDelivery",
    "watchAutomationRun",
    "getTopicDetails",
    "getUserConfigOptions",
    "replyToChannel",
    "beginFeishuRegistration",
    "pollFeishuRegistration",
    "beginWeixinRegistration",
    "pollWeixinRegistration",
];

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn uuid4() -> String {
    use sha2::{Digest, Sha256};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let digest = Sha256::digest(format!("{}:{}", nanos, SEQ.fetch_add(1, Ordering::Relaxed)).as_bytes());
    let h = format!("{digest:x}");
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

/// BroadcastPort over the registry event sink (same frame shape as the
/// remote-projects state broadcasts).
struct SinkBroadcast(Arc<Mutex<Option<EventSink>>>);
impl BroadcastPort for SinkBroadcast {
    fn send(&self, channel: &str, payload: Value) {
        if let Some(sink) = self.0.lock().unwrap_or_else(|e| e.into_inner()).clone() {
            sink("broadcast", "onMessage", json!({"channel": channel, "payload": payload}));
        }
    }
}

/// Interim card store: queue-card rendering arrives with the inbound
/// pipeline; nothing on this surface renders cards.
struct MemoryQueueCards {
    entries: Mutex<std::collections::HashMap<String, Value>>,
}
impl GroupQueueCardStore for MemoryQueueCards {
    fn read(&self, key: &str) -> Result<Option<Value>, String> {
        Ok(self.entries.lock().unwrap().get(key).cloned())
    }
    fn mutate(&self, key: &str, update: &dyn Fn(&Value) -> Value) -> Result<Option<Value>, String> {
        let mut entries = self.entries.lock().unwrap();
        let current = entries.get(key).cloned().unwrap_or_else(|| json!({"status": "waiting"}));
        let next = update(&current);
        entries.insert(key.to_string(), next.clone());
        Ok(Some(next))
    }
    fn render(&self, _key: &str, _message_id: &str, _status: &str) -> Result<(), String> {
        Ok(())
    }
}

/// TS optional task-service methods stay absent until the lease router
/// (slice g2) resolves the per-workspace task service.
struct NullTasks;
impl TaskServicePort for NullTasks {
    fn list_tasks(&self, _context: &Value) -> Result<Vec<Value>, String> {
        Err("task service unavailable".into())
    }
    fn task_snapshot(&self, _context: &Value, _task_id: &str) -> Result<Value, String> {
        Err("task service unavailable".into())
    }
    fn task_config_options(&self, _context: &Value, _task_id: &str) -> Result<Vec<Value>, String> {
        Err("task service unavailable".into())
    }
    fn cancel_bot_group_input(&self, _request: &Value) -> Result<Value, String> {
        Err("task service unavailable".into())
    }
    fn bot_group_task_block_reason(&self, _context: &Value, _task_id: &str) -> Option<Result<Option<String>, String>> {
        None
    }
}

/// Group enable/disable runs through the tested owner-activation flow; the
/// workspace-bind paths error until the lease router wires the real runtime.
struct NullWorkspaceRuntime;
impl WorkspaceRuntimePort for NullWorkspaceRuntime {
    fn ensure_storage_migrated(&self) -> Result<(), String> {
        Ok(())
    }
    fn normalize_workspace_ref(&self, workspace_ref: &Value) -> Result<Value, String> {
        Ok(workspace_ref.clone())
    }
    fn upgrade_legacy_context(&self, context: &Value) -> Result<Value, String> {
        Ok(context.clone())
    }
    fn list_workspace_refs(&self) -> Result<Vec<Value>, String> {
        Ok(vec![])
    }
    fn bind_project(&self, _workspace: &Value) -> Result<Value, String> {
        Err("workspace runtime unavailable".into())
    }
    fn build_initialized_draft_options(&self, _execution: &Value) -> Result<Value, String> {
        Err("workspace runtime unavailable".into())
    }
    fn build_active_task_draft_options(&self, _context: &Value) -> Result<Value, String> {
        Err("workspace runtime unavailable".into())
    }
    fn resolve_topic(&self, _bot: &Value, _actor: &Value) -> Result<Map<String, Value>, String> {
        Ok(Map::new())
    }
    fn normalize_bot_workspace_config(&self, _bot: &Value, _context: &Value, _user: &Value) -> Result<Value, String> {
        Err("workspace runtime unavailable".into())
    }
}

struct BotsBundle {
    orch: BotsOrchestration,
    outbound: OutboundService,
    resolve: AdapterResolver,
    http: Arc<UreqClient>,
    ws: NullWorkspaceRuntime,
    tasks: NullTasks,
}

fn build_bundle(data_dir: &Path, credentials: Arc<CredentialService>, sink: Arc<Mutex<Option<EventSink>>>) -> BotsBundle {
    let repo: Arc<BotsRepo> = Arc::new(BotsRepo::new(reev_services::paths::app_config_dir(data_dir)));
    let broadcast: Arc<SinkBroadcast> = Arc::new(SinkBroadcast(sink));
    let http = Arc::new(UreqClient::default());
    let loader: CredentialLoader = {
        let credentials = credentials.clone();
        Arc::new(move |key: &str| credentials.load(key).map_err(|e| e.to_string()))
    };
    let resolve: AdapterResolver = {
        let http = http.clone();
        Arc::new(move |provider: &str| {
            let loader = loader.clone();
            let adapter: Arc<dyn BotProviderAdapter + Send + Sync> = match provider {
                "telegram" => Arc::new(TelegramBotProvider::new(http.clone(), loader)),
                "webhook" => Arc::new(WebhookBotProvider::new(http.clone(), loader)),
                "weixin" => Arc::new(reev_services::bots_weixin::WeixinBotProvider::new(http.clone(), loader)),
                "feishu" | "lark" => Arc::new(reev_services::bots_feishu_adapter::FeishuBotProvider::new(
                    http.clone(),
                    loader,
                    None,
                )),
                _ => return None,
            };
            Some(adapter)
        })
    };
    let mut orch = BotsOrchestration::new(
        repo.clone(),
        Some(broadcast.clone()),
        Arc::new(now_ms),
        Arc::new(uuid4),
    );
    {
        let credentials = credentials.clone();
        orch.credential_save = Some(Arc::new(move |key: &str, value: &str| {
            let _ = credentials.save(key, value);
        }));
    }
    {
        let credentials = credentials.clone();
        orch.credential_delete = Some(Arc::new(move |key: &str| {
            let _ = credentials.delete(key);
        }));
    }
    let outbound = OutboundService::new(
        repo,
        resolve.clone(),
        Arc::new(GroupDeliveryThrottle::new(Arc::new(|| now_ms() as u64))),
        Arc::new(GroupQueueCardSync::new(Arc::new(MemoryQueueCards {
            entries: Mutex::new(std::collections::HashMap::new()),
        }))),
        Some(broadcast),
        Arc::new(Mutex::new(())),
        Arc::new(|| now_ms() as u64),
        Arc::new(|| None),
    );
    BotsBundle {
        orch,
        outbound,
        resolve,
        http,
        ws: NullWorkspaceRuntime,
        tasks: NullTasks,
    }
}

/// The `bots` channel. One registration line in the hub bootstrap.
pub struct BotsChannel {
    data_dir: PathBuf,
    credentials: Arc<CredentialService>,
    sink: Arc<Mutex<Option<EventSink>>>,
    bundle: Mutex<Option<Arc<BotsBundle>>>,
}

pub fn register_bots(r: &mut ServiceRegistry, data_dir: &Path, credentials: Arc<CredentialService>) {
    r.register(Arc::new(BotsChannel {
        data_dir: data_dir.to_path_buf(),
        credentials,
        sink: Arc::new(Mutex::new(None)),
        bundle: Mutex::new(None),
    }));
}

fn args(p: Value) -> Result<Vec<Value>, (String, String)> {
    match p {
        Value::Null => Ok(vec![]),
        Value::Array(a) => Ok(a),
        Value::Object(mut o) => match o.remove("args") {
            Some(Value::Array(a)) => Ok(a),
            None if o.is_empty() => Ok(vec![]),
            _ => Err(svc_err("proto.invalidPayload", "params must be an argument array")),
        },
        _ => Err(svc_err("proto.invalidPayload", "params must be an argument array")),
    }
}

fn fail(command: &str, e: String) -> (String, String) {
    svc_err(&format!("fault.bots.{command}"), &e)
}

fn insert_opt(out: &mut Map<String, Value>, key: &str, value: Option<impl Into<Value>>) {
    if let Some(v) = value {
        out.insert(key.into(), v.into());
    }
}

impl Service for BotsChannel {
    fn set_event_sink(&self, sink: EventSink) {
        *self.sink.lock().unwrap_or_else(|e| e.into_inner()) = Some(sink);
    }
    fn channel(&self) -> &'static str {
        "bots"
    }
    fn commands(&self) -> &'static [&'static str] {
        COMMANDS
    }
    fn call(&self, command: &str, params: Value) -> SvcResult {
        let args = args(params)?;
        let bundle = {
            let mut slot = self.bundle.lock().unwrap_or_else(|e| e.into_inner());
            if slot.is_none() {
                *slot = Some(Arc::new(build_bundle(&self.data_dir, self.credentials.clone(), self.sink.clone())));
            }
            slot.clone().unwrap()
        };
        let b = &bundle;
        if !COMMANDS.contains(&command) {
            return Err(svc_err("fault.service.unknownCommand", command));
        }
        let result: Result<Value, String> = (|| match command {
            "getStatus" => b.orch.get_status(),
            "getConfig" => b.orch.repo.read_config(),
            "saveConfig" => b.orch.save_config(args.first().ok_or_else(|| "config is required".to_string())?),
            "listBots" => Ok(b
                .orch
                .repo
                .read_config()?
                .get("bots")
                .cloned()
                .unwrap_or_else(|| json!([]))),
            "saveBot" => b.orch.save_bot(args.first().ok_or_else(|| "params are required".to_string())?, &b.resolve),
            "removeBotSecret" => b.orch.remove_bot_secret(
                args.first().and_then(Value::as_str).ok_or_else(|| "botId is required".to_string())?,
            ),
            "deleteBot" => b
                .orch
                .delete_bot(args.first().and_then(Value::as_str).ok_or_else(|| "botId is required".to_string())?)
                .map(|_| Value::Null),
            "testBot" => b.orch.test_bot(
                args.first().and_then(Value::as_str).ok_or_else(|| "botId is required".to_string())?,
                &b.resolve,
            ),
            "createBindCode" => {
                let params = args.first().cloned().unwrap_or(Value::Null);
                let bot_id = params.get("botId").and_then(Value::as_str);
                let allowed = params.get("allowedWorkspaces").and_then(Value::as_array).map(|arr| {
                    arr.iter().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>()
                });
                let ttl = params.get("ttlMs").and_then(Value::as_i64);
                b.orch.create_bind_code(bot_id, allowed, ttl)
            }
            "getBotStates" => b.orch.get_bot_states(Some(&b.outbound)),
            "resetBotState" => b
                .orch
                .reset_bot_state(args.first().and_then(Value::as_str).ok_or_else(|| "contextKey is required".to_string())?)
                .map(|_| Value::Null),
            "getGroupMemberNames" => b
                .orch
                .get_group_member_names(args.first().ok_or_else(|| "params are required".to_string())?, &b.resolve),
            "setGroupEnabled" => b
                .orch
                .set_group_enabled(args.first().ok_or_else(|| "params are required".to_string())?, &b.ws, None)
                .map(|_| Value::Null),
            "reconcileGroupResult" => b
                .orch
                .reconcile_group_result(args.first().ok_or_else(|| "params are required".to_string())?, &b.outbound),
            "resendGroupResult" => b
                .orch
                .resend_group_result(args.first().ok_or_else(|| "params are required".to_string())?, &b.outbound),
            "retryPrivateDelivery" => b
                .orch
                .retry_private_delivery(args.first().ok_or_else(|| "params are required".to_string())?, &b.outbound)
                .map(|_| Value::Null),
            "watchAutomationRun" => b
                .orch
                .watch_automation_run(args.first().ok_or_else(|| "params are required".to_string())?, &b.tasks)
                .map(|_| Value::Null),
            "getTopicDetails" => b
                .orch
                .get_topic_details(args.first().ok_or_else(|| "params are required".to_string())?, &b.tasks),
            "getUserConfigOptions" => Ok(json!([])),
            "replyToChannel" => b.outbound.reply_to_bot_channel(args.first().ok_or_else(|| "params are required".to_string())?),
            "beginFeishuRegistration" => {
                let domain = args
                    .first()
                    .and_then(|p| p.get("domain"))
                    .and_then(Value::as_str)
                    .unwrap_or("feishu");
                let r = feishu_reg::begin_feishu_app_registration(b.http.as_ref() as &dyn HttpClient, domain)?;
                let mut out = json!({
                    "deviceCode": r.device_code,
                    "qrUrl": r.qr_url,
                    "userCode": r.user_code,
                    "interval": r.interval,
                    "expiresAt": r.expires_at,
                    "domain": r.domain,
                });
                insert_opt(out.as_object_mut().unwrap(), "pollDomain", r.poll_domain.map(Value::from));
                Ok(out)
            }
            "pollFeishuRegistration" => {
                let params = args.first().ok_or_else(|| "params are required".to_string())?;
                let r = feishu_reg::poll_feishu_app_registration(
                    b.http.as_ref() as &dyn HttpClient,
                    params.get("deviceCode").and_then(Value::as_str).ok_or_else(|| "deviceCode is required".to_string())?,
                    params.get("domain").and_then(Value::as_str),
                    params.get("pollDomain").and_then(Value::as_str),
                )?;
                let mut out = json!({"status": r.status, "domain": r.domain});
                {
                    let out = out.as_object_mut().unwrap();
                    insert_opt(out, "interval", r.interval.map(|v| json!(v)));
                    insert_opt(out, "pollDomain", r.poll_domain.map(Value::from));
                    insert_opt(out, "appId", r.app_id.map(Value::from));
                    insert_opt(out, "appSecret", r.app_secret.map(Value::from));
                    insert_opt(out, "appName", r.app_name.map(Value::from));
                    insert_opt(out, "openId", r.open_id.map(Value::from));
                    insert_opt(out, "message", r.message.map(Value::from));
                }
                Ok(out)
            }
            "beginWeixinRegistration" => {
                let r = weixin_reg::begin_weixin_registration(b.http.as_ref() as &dyn HttpClient)?;
                Ok(json!({
                    "qrCode": r.qr_code,
                    "qrUrl": r.qr_url,
                    "interval": r.interval,
                    "expiresAt": r.expires_at,
                }))
            }
            "pollWeixinRegistration" => {
                let params = args.first().ok_or_else(|| "params are required".to_string())?;
                let r = weixin_reg::poll_weixin_registration(
                    b.http.as_ref() as &dyn HttpClient,
                    params.get("qrCode").and_then(Value::as_str).ok_or_else(|| "qrCode is required".to_string())?,
                )?;
                use reev_services::bots_weixin::WeixinRegistrationPoll as P;
                Ok(match r {
                    P::Pending { interval } => json!({"status": "pending", "interval": interval}),
                    P::Scanned { interval } => json!({"status": "scanned", "interval": interval}),
                    P::Success { bot_token, bot_id } => {
                        let mut out = json!({"status": "success", "botToken": bot_token});
                        insert_opt(out.as_object_mut().unwrap(), "botId", bot_id.map(Value::from));
                        out
                    }
                    P::Expired { message } => {
                        let mut out = json!({"status": "expired"});
                        insert_opt(out.as_object_mut().unwrap(), "message", message.map(Value::from));
                        out
                    }
                    P::Error { message } => {
                        let mut out = json!({"status": "error"});
                        insert_opt(out.as_object_mut().unwrap(), "message", message.map(Value::from));
                        out
                    }
                })
            }
            _ => unreachable!(),
        })();
        result.map_err(|e| fail(command, e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reev_services::cipher::Cipher;

    fn registry(dir: &Path) -> ServiceRegistry {
        let mut r = ServiceRegistry::new();
        register_bots(
            &mut r,
            dir,
            Arc::new(CredentialService::new(dir.join("c.json"), Cipher::from_secret("test"))),
        );
        r
    }

    fn seed_bot(dir: &Path) {
        let repo = BotsRepo::new(reev_services::paths::app_config_dir(dir));
        let bot = reev_services::bots_core::normalize_bot_config(&json!({
            "id": "b1", "provider": "telegram", "name": "Bot", "enabled": true,
            "providerUserId": "owner-1", "credentialRef": "bot:b1:credential",
            "allowedWorkspaces": ["*"],
        }));
        repo.write_config(&serde_json::from_value(json!({ "version": 3, "bots": [bot] })).unwrap())
            .unwrap();
    }

    #[test]
    fn config_crud_and_status_flow() {
        let dir = std::env::temp_dir().join(format!("bots-channel-{}", uuid4()));
        std::fs::create_dir_all(&dir).unwrap();
        let r = registry(&dir);
        let status = r.dispatch("host/bots/getStatus", json!([])).unwrap().unwrap();
        assert_eq!(status["botsCount"], json!(0));
        // saveBot through the channel (credential save goes to the store).
        let saved = r
            .dispatch(
                "host/bots/saveBot",
                json!([{"bot": {"id": "b1", "provider": "webhook", "name": " Hook ", "enabled": true}}]),
            )
            .unwrap()
            .unwrap();
        assert_eq!(saved["id"], json!("b1"));
        assert_eq!(saved["name"], json!("Hook"));
        let bots = r.dispatch("host/bots/listBots", json!([])).unwrap().unwrap();
        assert_eq!(bots.as_array().unwrap().len(), 1);
        let status = r.dispatch("host/bots/getStatus", json!([])).unwrap().unwrap();
        assert_eq!(status["enabledBotsCount"], json!(1));
        assert_eq!(status["botRuntime"][0]["status"], json!("idle"));
        r.dispatch("host/bots/deleteBot", json!(["b1"])).unwrap();
        let bots = r.dispatch("host/bots/listBots", json!([])).unwrap().unwrap();
        assert!(bots.as_array().unwrap().is_empty());
    }

    #[test]
    fn bind_code_and_unknown_command_and_payload_shape() {
        let dir = std::env::temp_dir().join(format!("bots-channel-{}", uuid4()));
        std::fs::create_dir_all(&dir).unwrap();
        seed_bot(&dir);
        let r = registry(&dir);
        let code = r
            .dispatch("host/bots/createBindCode", json!([{"botId": "b1"}]))
            .unwrap()
            .unwrap();
        assert!(code["code"].as_str().unwrap().len() == 6);
        let unknown = r.dispatch("host/bots/nope", json!([])).unwrap().unwrap_err();
        assert_eq!(unknown.0, "fault.service.unknownCommand");
        let err = r.dispatch("host/bots/removeBotSecret", json!([42])).unwrap().unwrap_err();
        assert_eq!(err.0, "fault.bots.removeBotSecret");
    }

    #[test]
    fn test_bot_without_adapter_and_states() {
        let dir = std::env::temp_dir().join(format!("bots-channel-{}", uuid4()));
        std::fs::create_dir_all(&dir).unwrap();
        seed_bot(&dir);
        let r = registry(&dir);
        // Every valid provider resolves an adapter in the hub bundle, so the
        // reserved-provider branch is only reachable at the orch layer; here
        // the unknown-bot short-circuit comes back without a provider call.
        let tested = r.dispatch("host/bots/testBot", json!(["nope"])).unwrap().unwrap();
        assert_eq!(tested["ok"], json!(false));
        assert_eq!(tested["message"], json!("Bot not found."));
        let states = r.dispatch("host/bots/getBotStates", json!([])).unwrap().unwrap();
        assert_eq!(states, json!([]));
        // getUserConfigOptions mirrors the original's empty list.
        let options = r.dispatch("host/bots/getUserConfigOptions", json!([{}])).unwrap().unwrap();
        assert_eq!(options, json!([]));
        std::fs::remove_dir_all(&dir).ok();
    }
}
