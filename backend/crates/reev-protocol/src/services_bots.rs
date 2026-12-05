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
//! - The task service is RoutedTaskService (resolveZCodeTaskServiceForContext):
//!   local contexts hit a null local service except group input admission, which
//!   goes through the hub's command admission path (LocalTasks); remote contexts
//!   get the admin-required "remote" error until a BotProjectRuntimePort exists
//!   (remote-projects lane). TS treats the getTopicDetails summaries and
//!   watchAutomationRun group pre-check as optional runtime methods, so the null
//!   local keeps them absent.

use crate::services::{svc_err, CommandSubmitter, EventSink, Service, ServiceRegistry, SvcResult};
use reev_services::bot_project_runtime::RoutedTaskService;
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
    "handleInboundMessage",
    "handleProviderCallback",
    "handleProviderCallbackResponse",
    "validateTopicResource",
    "readTopicResource",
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
        Ok(crate::lock_recover(&self.entries).get(key).cloned())
    }
    fn mutate(&self, key: &str, update: &dyn Fn(&Value) -> Value) -> Result<Option<Value>, String> {
        let mut entries = crate::lock_recover(&self.entries);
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
    fn cancel_bot_group_input(&self, _context: &Value, _request: &Value) -> Result<Value, String> {
        Err("task service unavailable".into())
    }
    fn bot_group_task_block_reason(&self, _context: &Value, _task_id: &str) -> Option<Result<Option<String>, String>> {
        None
    }
}

/// Build the `sendText` envelope a bot-group input admits through: one command
/// with the request's commandId (idempotency: a retry acks `duplicate`), the
/// text as `content` was given, attachments and quotes passed through, delivery
/// forced to startNow (the caller owns queueing policy), and the input source
/// carried verbatim for the `userInput` row.
fn bot_group_envelope(request: &Map<String, Value>) -> Result<Value, String> {
    let task_id = request
        .get("taskId")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "taskId is required".to_string())?;
    let command_id = request
        .get("commandId")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "commandId is required".to_string())?;
    let content = request
        .get("content")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let mut payload = Map::new();
    payload.insert("text".into(), Value::String(content));
    payload.insert(
        "attachments".into(),
        request.get("attachments").cloned().unwrap_or_else(|| json!([])),
    );
    if let Some(q) = request.get("conversationQuotes") {
        payload.insert("conversationQuotes".into(), q.clone());
    }
    payload.insert("requestedDelivery".into(), json!("startNow"));
    if let Some(s) = request.get("source") {
        payload.insert("source".into(), s.clone());
    }
    Ok(json!({
        "commandId": command_id,
        "clientId": "bots",
        "sessionId": task_id,
        "type": "sendText",
        "payload": Value::Object(payload),
        "issuedAt": now_ms(),
    }))
}

/// Local task service: bot-group input admission runs through the hub's real
/// command path (the same inbox + executor a WS `sendText` takes) via the
/// installed CommandSubmitter; the ack returns verbatim. Everything else stays
/// absent until the lease router wires the full runtime. The submitter slot is
/// shared, so hub install order relative to the first bots call does not matter.
struct LocalTasks {
    submit: Arc<Mutex<Option<CommandSubmitter>>>,
}
impl TaskServicePort for LocalTasks {
    fn list_tasks(&self, _context: &Value) -> Result<Vec<Value>, String> {
        Err("task service unavailable".into())
    }
    fn task_snapshot(&self, _context: &Value, _task_id: &str) -> Result<Value, String> {
        Err("task service unavailable".into())
    }
    fn task_config_options(&self, _context: &Value, _task_id: &str) -> Result<Vec<Value>, String> {
        Err("task service unavailable".into())
    }
    fn cancel_bot_group_input(&self, _context: &Value, _request: &Value) -> Result<Value, String> {
        Err("task service unavailable".into())
    }
    fn bot_group_task_block_reason(&self, _context: &Value, _task_id: &str) -> Option<Result<Option<String>, String>> {
        None
    }
    fn submit_bot_group_input(&self, _context: &Value, request: &Value) -> Option<Result<Value, String>> {
        let submit = crate::lock_recover(&self.submit).clone()?;
        if request.is_null() {
            // support probe: the runtime answers before the caller builds the real request
            return Some(Ok(Value::Null));
        }
        Some(
            request
                .as_object()
                .ok_or_else(|| "request must be an object".to_string())
                .and_then(bot_group_envelope)
                .and_then(|env| submit(env)),
        )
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
    tasks: RoutedTaskService,
    typing_manager: TypingManager,
    selections: PendingSelections,
    dedupe: InboundDeliveryDedupe,
    admin_attention: GroupAdminAttention,
    connectivity: LocalConnectivity,
    group_info: ResolverGroupInfo,
    fetch: UreqFetch,
    cache_root: String,
    credential_load: CredentialLoader,
    repo_typed: Arc<BotsRepo>,
}

fn build_bundle(
    data_dir: &Path,
    credentials: Arc<CredentialService>,
    sink: Arc<Mutex<Option<EventSink>>>,
    submitter: Arc<Mutex<Option<CommandSubmitter>>>,
) -> BotsBundle {
    let repo: Arc<BotsRepo> = Arc::new(BotsRepo::new(reev_services::paths::app_config_dir(data_dir)));
    let broadcast: Arc<SinkBroadcast> = Arc::new(SinkBroadcast(sink));
    let http = Arc::new(UreqClient::default());
    let loader: CredentialLoader = {
        let credentials = credentials.clone();
        Arc::new(move |key: &str| credentials.load(key).map_err(|e| e.to_string()))
    };
    let credential_load = loader.clone();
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
    let cache_root = reev_services::paths::app_config_dir(data_dir)
        .join("bot-attachment-cache")
        .to_string_lossy()
        .to_string();
    let repo_typed: Arc<BotsRepo> = Arc::new(BotsRepo::new(reev_services::paths::app_config_dir(data_dir)));
    BotsBundle {
        repo_typed,
        orch,
        outbound,
        typing_manager: TypingManager::new(resolve.clone()),
        group_info: ResolverGroupInfo(resolve.clone()),
        fetch: UreqFetch(http.clone()),
        resolve,
        http,
        ws: NullWorkspaceRuntime,
        tasks: RoutedTaskService::new(Arc::new(LocalTasks { submit: submitter }), None),
        selections: PendingSelections::new(),
        dedupe: InboundDeliveryDedupe::new(Arc::new(now_ms)),
        admin_attention: GroupAdminAttention::new(),
        connectivity: LocalConnectivity,
        cache_root,
        credential_load,
    }
}

/// The `bots` channel. One registration line in the hub bootstrap.
pub struct BotsChannel {
    data_dir: PathBuf,
    credentials: Arc<CredentialService>,
    sink: Arc<Mutex<Option<EventSink>>>,
    submitter: Arc<Mutex<Option<CommandSubmitter>>>,
    bundle: Mutex<Option<Arc<BotsBundle>>>,
}

pub fn register_bots(r: &mut ServiceRegistry, data_dir: &Path, credentials: Arc<CredentialService>) {
    r.register(Arc::new(BotsChannel {
        data_dir: data_dir.to_path_buf(),
        credentials,
        sink: Arc::new(Mutex::new(None)),
        submitter: Arc::new(Mutex::new(None)),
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
    fn set_command_submitter(&self, s: CommandSubmitter) {
        *self.submitter.lock().unwrap_or_else(|e| e.into_inner()) = Some(s);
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
                *slot = Some(Arc::new(build_bundle(
                    &self.data_dir,
                    self.credentials.clone(),
                    self.sink.clone(),
                    self.submitter.clone(),
                )));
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
            "handleInboundMessage" => {
                let message = args.first().ok_or_else(|| "message is required".to_string())?;
                handle_inbound(b, message).map(Value::Array)
            }
            "handleProviderCallback" => {
                let provider = args
                    .first()
                    .and_then(Value::as_str)
                    .ok_or_else(|| "provider is required".to_string())?;
                let payload = args.get(1).cloned().unwrap_or(Value::Null);
                handle_callback(b, provider, &payload)
                    .map(|r| r.get("replies").cloned().unwrap_or(Value::Array(vec![])))
            }
            "handleProviderCallbackResponse" => {
                let provider = args
                    .first()
                    .and_then(Value::as_str)
                    .ok_or_else(|| "provider is required".to_string())?;
                let payload = args.get(1).cloned().unwrap_or(Value::Null);
                handle_callback(b, provider, &payload)
            }
            "validateTopicResource" => {
                let params = args.first().ok_or_else(|| "params are required".to_string())?;
                let request = topic_resource_request(params)?;
                let deps = TopicDeps { repo: b.repo_typed.clone(), resolve: b.resolve.clone() };
                block_on_ready(authorize_topic_resource(&request, &deps))?;
                Ok(Value::Null)
            }
            "readTopicResource" => {
                let params = args.first().ok_or_else(|| "params are required".to_string())?;
                let request = topic_resource_request(params)?;
                let deps = TopicDeps { repo: b.repo_typed.clone(), resolve: b.resolve.clone() };
                let (attachment, data) =
                    block_on_ready(read_authorized_topic_resource(&request, &deps))?;
                if attachment.kind != "file" && attachment.kind != "image" {
                    return Err("Topic resource format unsupported".to_string());
                }
                use base64::Engine;
                Ok(json!({
                    "kind": attachment.kind,
                    "filename": attachment.filename,
                    "mimeType": if attachment.mime_type.is_empty() {
                        "application/octet-stream".to_string()
                    } else {
                        attachment.mime_type
                    },
                    "sizeBytes": data.len(),
                    "dataBase64": base64::engine::general_purpose::STANDARD.encode(data),
                }))
            }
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

// ── inbound pipeline wiring (slice g2) ──
//
// handleInboundMessage = pre_route_gate (every TS gating check) ->
// dispatch_command (processInbound). DispatchPorts assembly:
// - ws: NullWorkspaceRuntime (bind paths error; the workspace runtime is the
//   remote-projects lane, pending).
// - remote: LocalConnectivity — local workspaces are connected; remote ones
//   report disconnected until a BotProjectRuntimePort exists, which matches
//   TS's reconnect-hint behavior when the remote service is absent.
// - status_rt/reconnect: None until the model-selection runtime and the
//   remote reconnect surface land; the TS handlers degrade to their
//   "unavailable" replies on None.
// - topic_continuations: always false — the topic-continuation map is the
//   watch/stream layer's state and arrives with it.
// - The 18 selection/approval slash commands (workspace/model/mode/
//   thoughtLevel/task/reply set+list, stop, topic.leave, permission.respond,
//   elicitation.respond, approve/deny) error until their slices land; the
//   elicitation submit/cancel and structured-response paths are wired.

use reev_services::bots_service::callback::{CallbackPorts, TransientCard, TransientCardPort};
use reev_services::bots_service::commands::{
    AuthorizedContext, GroupAdminAttention, GroupInfoPort, RemoteConnectivityPort, TypingPort,
};
use reev_services::bots_service::dispatch::{DispatchPorts, RemainingCommandHandlers};
use reev_services::bots_service::inbound::{GroupTaskBlock, InboundDeliveryDedupe, PreRoute};
use reev_services::bots_service::prepare::AttachmentFetchPort;
use reev_services::bots_service::selections::PendingSelections;
use reev_services::bots_service::typing::TypingManager;
use reev_services::bots_topic::{
    authorize_topic_resource, read_authorized_topic_resource, BoxFuture, NativeTopicResourceMessage,
    TopicResourceDeps, TopicResourceRequest, TopicResourceTarget,
};
use reev_services::bots_types::{BotActor, BotConfig, BotsConfigFile, BotsStateFile};
use reev_services::bots_types::BotInboundAttachment;
use reev_services::oauth_providers::HttpRequest;

struct LocalConnectivity;
impl RemoteConnectivityPort for LocalConnectivity {
    fn is_remote_workspace_connected(&self, context: &Value) -> bool {
        context
            .get("workspaceIdentity")
            .and_then(Value::as_str)
            .is_none_or(|s| s.is_empty())
    }
}

/// Provider getGroupInfo (feishu/lark only) through the adapter resolver.
struct ResolverGroupInfo(AdapterResolver);
impl GroupInfoPort for ResolverGroupInfo {
    fn get_group_info(&self, bot: &Value, chat_id: &str) -> Option<Value> {
        let provider = bot.get("provider").and_then(Value::as_str)?;
        let adapter = (self.0)(provider)?;
        let cfg: BotConfig = serde_json::from_value(bot.clone()).ok()?;
        let info = adapter.get_group_info(&cfg, chat_id).ok()??;
        let mut out = Map::new();
        out.insert("chatMode".into(), json!(info.chat_mode));
        out.insert("name".into(), json!(info.name));
        Some(Value::Object(out))
    }
}

/// No transient interaction cards until the streaming-card layer lands.
struct NullCards;
impl TransientCardPort for NullCards {
    fn get(&self, _: &str) -> Option<TransientCard> {
        None
    }
    fn delete(&self, _: &str) {}
    fn upsert(&self, _: &Value, _: &Value, _: &str, _: &Value) -> Result<(), String> {
        Ok(())
    }
    fn finalize(&self, _: &Value, _: &Value) -> Result<(), String> {
        Ok(())
    }
}

/// Attachment material fetch (TS downloadAttachment) over the shared client.
struct UreqFetch(Arc<UreqClient>);
impl AttachmentFetchPort for UreqFetch {
    fn fetch(&self, url: &str, _filename: &str) -> Result<Vec<u8>, String> {
        let r = self.0.send_full(HttpRequest {
            method: "GET",
            url: url.to_string(),
            headers: vec![],
            body: None,
            timeout_ms: 30_000,
        })?;
        if !(200..300).contains(&r.status) {
            return Err(format!("attachment fetch failed: HTTP {}", r.status));
        }
        Ok(r.body)
    }
}

struct ChannelHandlers<'a> {
    orch: &'a BotsOrchestration,
    outbound: &'a OutboundService,
    resolve: &'a AdapterResolver,
    typing_manager: &'a TypingManager,
    fetch: &'a UreqFetch,
    cache_root: &'a str,
    ports: &'a DispatchPorts<'a>,
}

impl RemainingCommandHandlers for ChannelHandlers<'_> {
    fn message(&self, message: &Value) -> Result<Vec<Value>, String> {
        let provider = message
            .pointer("/actor/provider")
            .and_then(Value::as_str)
            .unwrap_or("");
        let adapter = (self.resolve)(provider);
        let cache_root = self.cache_root.to_string();
        self.orch.handle_message(
            message,
            None,
            self.ports,
            adapter.as_ref(),
            Some(self.outbound),
            self.fetch,
            &move || Ok(cache_root.clone()),
            &|| true,
        )
    }
    fn structured_elicitation(&self, message: &Value) -> Result<Vec<Value>, String> {
        self.orch.handle_structured_elicitation_response(
            message,
            self.ports.ws,
            self.ports.remote,
            self.ports.typing,
            self.ports.tasks,
            Some(self.typing_manager),
        )
    }
    fn workspace_list(&self, _: &Value) -> Result<Vec<Value>, String> {
        Err("command not wired (remaining-commands slice pending)".into())
    }
    fn workspace_set(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> {
        Err("command not wired (remaining-commands slice pending)".into())
    }
    fn model_list(&self, _: &Value) -> Result<Vec<Value>, String> {
        Err("command not wired (remaining-commands slice pending)".into())
    }
    fn model_provider_set(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> {
        Err("command not wired (remaining-commands slice pending)".into())
    }
    fn model_set(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> {
        Err("command not wired (remaining-commands slice pending)".into())
    }
    fn mode_list(&self, _: &Value) -> Result<Vec<Value>, String> {
        Err("command not wired (remaining-commands slice pending)".into())
    }
    fn thought_level_list(&self, _: &Value) -> Result<Vec<Value>, String> {
        Err("command not wired (remaining-commands slice pending)".into())
    }
    fn mode_set(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> {
        Err("command not wired (remaining-commands slice pending)".into())
    }
    fn thought_level_set(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> {
        Err("command not wired (remaining-commands slice pending)".into())
    }
    fn task_list(&self, _: &Value) -> Result<Vec<Value>, String> {
        Err("command not wired (remaining-commands slice pending)".into())
    }
    fn task_set(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> {
        Err("command not wired (remaining-commands slice pending)".into())
    }
    fn reply_list(&self, _: &Value) -> Result<Vec<Value>, String> {
        Err("command not wired (remaining-commands slice pending)".into())
    }
    fn reply_set(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> {
        Err("command not wired (remaining-commands slice pending)".into())
    }
    fn topic_leave(&self, _: &Value) -> Result<Vec<Value>, String> {
        Err("command not wired (remaining-commands slice pending)".into())
    }
    fn stop(&self, _: &Value) -> Result<Vec<Value>, String> {
        Err("command not wired (remaining-commands slice pending)".into())
    }
    fn permission_respond(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> {
        Err("command not wired (remaining-commands slice pending)".into())
    }
    fn elicitation_respond(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> {
        Err("command not wired (remaining-commands slice pending)".into())
    }
    fn elicitation_submit(&self, _: &Value) -> Result<Vec<Value>, String> {
        Err("command not wired (remaining-commands slice pending)".into())
    }
    fn approve(&self, _: &Value, _: &str, _: &str) -> Result<Vec<Value>, String> {
        Err("command not wired (remaining-commands slice pending)".into())
    }
    fn deny(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> {
        Err("command not wired (remaining-commands slice pending)".into())
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_inbound(b: &BotsBundle, message: &Value) -> Result<Vec<Value>, String> {
    let task_blocker = |context: &Value, task_id: &str| -> GroupTaskBlock {
        match b.tasks.bot_group_task_block_reason(context, task_id) {
            None => GroupTaskBlock::Unsupported,
            Some(Ok(None)) => GroupTaskBlock::Allowed,
            // A read failure must not route a message into a running task.
            Some(Ok(Some(_))) | Some(Err(_)) => GroupTaskBlock::Blocked,
        }
    };
    let resolve_topic = |bot: &Value, actor: &Value| -> Result<Map<String, Value>, String> {
        let provider = bot
            .get("provider")
            .and_then(Value::as_str)
            .ok_or_else(|| "bot provider missing".to_string())?;
        let adapter = (b.resolve)(provider)
            .ok_or_else(|| "Topic routing is unavailable".to_string())?;
        let cfg: BotConfig = serde_json::from_value(bot.clone()).map_err(|e| e.to_string())?;
        let act: BotActor = serde_json::from_value(actor.clone()).map_err(|e| e.to_string())?;
        let mut out = Map::new();
        if let Some(t) = adapter
            .resolve_topic(&cfg, &act)
            .map_err(|e| e.to_string())?
        {
            out.insert("threadId".into(), json!(t.thread_id));
            out.insert("rootMessageId".into(), json!(t.root_message_id));
            out.insert("topicTitle".into(), json!(t.topic_title));
            if let Some(u) = t.topic_url {
                out.insert("topicUrl".into(), json!(u));
            }
        }
        Ok(out)
    };
    let message = match b
        .orch
        .pre_route_gate(message, &|_| false, &task_blocker, &resolve_topic)?
    {
        PreRoute::Drop => return Ok(vec![]),
        PreRoute::Reply(replies) => return Ok(replies),
        PreRoute::Continue(message) => message,
    };
    // The elicitation submit/cancel port drops the actor from its signature;
    // TS closes over it, so the closure captures this message's actor.
    let actor = message["actor"].clone();
    let submit_elicitation =
        |auth: &AuthorizedContext, pending: &Value, action: &str| -> Result<Vec<Value>, String> {
            b.orch.submit_pending_elicitation(
                &auth.bot,
                &auth.context,
                &actor,
                pending,
                action,
                None,
                &b.tasks,
                Some(&b.typing_manager),
            )
        };
    let ports = DispatchPorts {
        ws: &b.ws,
        remote: &b.connectivity,
        typing: Some(&b.typing_manager as &dyn TypingPort),
        tasks: &b.tasks,
        status_rt: None,
        reconnect: None,
        group_info: Some(&b.group_info),
        selections: &b.selections,
        submit_elicitation: &submit_elicitation,
        typing_manager: Some(&b.typing_manager),
    };
    let handlers = ChannelHandlers {
        orch: &b.orch,
        outbound: &b.outbound,
        resolve: &b.resolve,
        typing_manager: &b.typing_manager,
        fetch: &b.fetch,
        cache_root: &b.cache_root,
        ports: &ports,
    };
    b.orch.dispatch_command(&message, &ports, &handlers)
}

/// TopicResourceDeps over the typed repo + provider adapters. Every future
/// is ready on first poll (repo reads and provider HTTP are blocking), so
/// the RPC surface can drive the crate's async topic-resource fns.
struct TopicDeps {
    repo: Arc<BotsRepo>,
    resolve: AdapterResolver,
}

impl TopicResourceDeps for TopicDeps {
    fn read_state(&self) -> BoxFuture<'_, Result<BotsStateFile, String>> {
        let r = self.repo.read_state().map_err(|e| e.to_string());
        Box::pin(async move { r })
    }
    fn read_config(&self) -> BoxFuture<'_, Result<BotsConfigFile, String>> {
        let r = self.repo.read_config().map_err(|e| e.to_string());
        Box::pin(async move { r })
    }
    fn read_message(
        &self,
        bot: &BotConfig,
        target: &TopicResourceTarget,
    ) -> BoxFuture<'_, Result<NativeTopicResourceMessage, String>> {
        let r = (|| {
            let adapter =
                (self.resolve)(&bot.provider).ok_or("Topic resource provider unavailable")?;
            adapter
                .read_topic_resource_message(bot, target)
                .map_err(|e| e.to_string())?
                .ok_or_else(|| "Topic resource provider unavailable".to_string())
        })();
        Box::pin(async move { r })
    }
    fn download(
        &self,
        bot: &BotConfig,
        attachment: &BotInboundAttachment,
        target: &TopicResourceTarget,
    ) -> BoxFuture<'_, Result<(BotInboundAttachment, Vec<u8>), String>> {
        let r = (|| {
            let adapter =
                (self.resolve)(&bot.provider).ok_or("Topic resource download unavailable")?;
            // TS actor literal: {botId, provider, chatType: "group", chatId,
            // threadId, providerUserId, providerMessageId}.
            let actor: BotActor = serde_json::from_value(json!({
                "botId": bot.id,
                "provider": bot.provider,
                "chatType": "group",
                "chatId": target.chat_id,
                "threadId": target.thread_id,
                "providerUserId": bot.provider_user_id,
                "providerMessageId": target.message_id,
            }))
            .map_err(|e| e.to_string())?;
            adapter
                .download_attachment(bot, attachment, Some(&actor))
                .map_err(|e| e.to_string())?
                .ok_or_else(|| "Topic resource download unavailable".to_string())
        })();
        Box::pin(async move { r })
    }
}

/// Drives the crate's async topic-resource fns synchronously (same pattern
/// as bots_feishu_adapter::block_on_ready): every TopicDeps future is ready
/// on first poll, so a noop waker completes them.
fn block_on_ready<F: std::future::Future>(future: F) -> F::Output {
    struct Noop;
    impl std::task::Wake for Noop {
        fn wake(self: Arc<Self>) {}
    }
    let waker = std::task::Waker::from(Arc::new(Noop));
    let mut context = std::task::Context::from_waker(&waker);
    let mut future = Box::pin(future);
    loop {
        if let std::task::Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }
    }
}

fn topic_resource_request(params: &Value) -> Result<TopicResourceRequest, String> {
    let required = |key: &str| -> Result<String, String> {
        params
            .get(key)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .ok_or_else(|| format!("{key} is required"))
    };
    Ok(TopicResourceRequest {
        task_id: required("taskId")?,
        input_id: required("inputId")?,
        message_id: required("messageId")?,
        authorization_id: required("authorizationId")?,
        workspace_path: required("workspacePath")?,
        workspace_identity: params
            .get("workspaceIdentity")
            .and_then(Value::as_str)
            .map(str::to_string),
        resource_index: params.get("resourceIndex").and_then(Value::as_i64),
    })
}

fn handle_callback(b: &BotsBundle, provider: &str, payload: &Value) -> Result<Value, String> {
    let adapter = (b.resolve)(provider);
    let cards = NullCards;
    let credential_load = b.credential_load.clone();
    let cb_ports = CallbackPorts {
        ws: &b.ws,
        remote: &b.connectivity,
        typing_manager: &b.typing_manager,
        outbound: &b.outbound,
        dedupe: &b.dedupe,
        admin_attention: &b.admin_attention,
        reconnect: None,
        transient_cards: &cards,
        credential_load: &move |key: &str| credential_load(key),
        read_locale: &|| None,
        handle_inbound: &|message: &Value| handle_inbound(b, message),
    };
    b.orch
        .process_provider_callback(provider, payload, adapter.as_ref(), &cb_ports)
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

    #[test]
    fn inbound_gate_drops_unmentioned_group_message() {
        let dir = std::env::temp_dir().join(format!("bots-channel-in-{}", uuid4()));
        std::fs::create_dir_all(&dir).unwrap();
        seed_bot(&dir);
        let r = registry(&dir);
        let replies = r
            .dispatch(
                "host/bots/handleInboundMessage",
                json!([{
                    "botId": "b1",
                    "actor": {
                        "botId": "b1", "provider": "telegram", "chatType": "group",
                        "chatId": "g1", "providerUserId": "someone",
                    },
                    "text": "hi",
                }]),
            )
            .unwrap()
            .unwrap();
        assert_eq!(replies, json!([]));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn inbound_help_command_replies() {
        let dir = std::env::temp_dir().join(format!("bots-channel-in-{}", uuid4()));
        std::fs::create_dir_all(&dir).unwrap();
        seed_bot(&dir);
        let r = registry(&dir);
        let replies = r
            .dispatch(
                "host/bots/handleInboundMessage",
                json!([{
                    "botId": "b1",
                    "actor": {
                        "botId": "b1", "provider": "telegram", "chatType": "private",
                        "chatId": "owner-1", "providerUserId": "owner-1",
                    },
                    "text": "/help",
                }]),
            )
            .unwrap()
            .unwrap();
        // The exact help body depends on the workspace runtime (null here);
        // the wiring contract is one non-empty reply.
        let arr = replies.as_array().unwrap();
        assert_eq!(arr.len(), 1, "{replies}");
        assert!(arr[0]["text"].as_str().is_some_and(|t| !t.is_empty()), "{replies}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn callback_unknown_provider_is_400() {
        let dir = std::env::temp_dir().join(format!("bots-channel-in-{}", uuid4()));
        std::fs::create_dir_all(&dir).unwrap();
        let r = registry(&dir);
        let result = r
            .dispatch("host/bots/handleProviderCallbackResponse", json!(["nope", {}]))
            .unwrap()
            .unwrap();
        assert_eq!(result["ok"], json!(false));
        assert_eq!(result["status"], json!(400));
        let replies = r
            .dispatch("host/bots/handleProviderCallback", json!(["nope", {}]))
            .unwrap()
            .unwrap();
        assert_eq!(replies, json!([]));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn topic_resource_validation_and_params_errors() {
        let dir = std::env::temp_dir().join(format!("bots-channel-tr-{}", uuid4()));
        std::fs::create_dir_all(&dir).unwrap();
        seed_bot(&dir);
        let r = registry(&dir);
        // Missing required param.
        let err = r
            .dispatch("host/bots/readTopicResource", json!([{"taskId": "t1"}]))
            .unwrap()
            .unwrap_err();
        assert!(err.1.contains("inputId"), "{err:?}");
        // Bogus authorization id fails the authorization gate.
        let params = json!([{
            "taskId": "t1", "inputId": "i1", "messageId": "m1",
            "authorizationId": "nope", "workspacePath": "/ws",
        }]);
        let err = r
            .dispatch("host/bots/validateTopicResource", params.clone())
            .unwrap()
            .unwrap_err();
        assert!(!err.1.is_empty(), "{err:?}");
        let err = r
            .dispatch("host/bots/readTopicResource", params)
            .unwrap()
            .unwrap_err();
        assert!(!err.1.is_empty(), "{err:?}");
        std::fs::remove_dir_all(&dir).ok();
    }

    fn bot_group_request() -> Value {
        json!({
            "taskId": "t1",
            "commandId": "cmd-1",
            "content": "hello from feishu",
            "attachments": [],
            "source": {
                "kind": "botGroup",
                "botId": "b1", "provider": "feishu", "chatId": "oc_1",
                "senderId": "ou_1", "senderName": "Ahmed", "messageId": "om_1",
            },
        })
    }

    #[test]
    fn local_tasks_unsupported_without_submitter() {
        let t = LocalTasks {
            submit: Arc::new(Mutex::new(None)),
        };
        // no installed submitter: the probe answers None (method absent on the runtime)
        assert!(t.submit_bot_group_input(&Value::Null, &Value::Null).is_none());
        assert!(t.submit_bot_group_input(&Value::Null, &bot_group_request()).is_none());
        // the rest of the port stays unavailable
        assert!(t.list_tasks(&Value::Null).is_err());
        assert!(t.task_snapshot(&Value::Null, "t1").is_err());
    }

    #[test]
    fn local_tasks_probe_and_envelope() {
        let seen: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(vec![]));
        let seen2 = seen.clone();
        let submit: CommandSubmitter = Arc::new(move |env: Value| {
            seen2.lock().unwrap().push(env);
            Ok(json!({"commandId": "cmd-1", "status": "accepted", "revisionAtDecision": 7,
                      "result": {"type": "inputAccepted", "delivery": "startNow", "inputId": "in-1"}}))
        });
        let t = LocalTasks {
            submit: Arc::new(Mutex::new(Some(submit))),
        };
        // support probe does not submit
        assert_eq!(
            t.submit_bot_group_input(&Value::Null, &Value::Null),
            Some(Ok(Value::Null))
        );
        assert!(seen.lock().unwrap().is_empty());
        // real request: exactly one sendText envelope out, ack returned verbatim
        let out = t
            .submit_bot_group_input(&Value::Null, &bot_group_request())
            .unwrap()
            .unwrap();
        assert_eq!(out["status"], json!("accepted"));
        assert_eq!(out["result"]["type"], json!("inputAccepted"));
        assert_eq!(out["revisionAtDecision"], json!(7));
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 1);
        let env = &seen[0];
        assert_eq!(env["type"], json!("sendText"));
        assert_eq!(env["sessionId"], json!("t1"));
        assert_eq!(env["commandId"], json!("cmd-1"));
        assert_eq!(env["clientId"], json!("bots"));
        assert!(env["issuedAt"].is_number());
        assert_eq!(env["payload"]["text"], json!("hello from feishu"));
        assert_eq!(env["payload"]["requestedDelivery"], json!("startNow"));
        assert_eq!(env["payload"]["attachments"], json!([]));
        assert_eq!(env["payload"]["source"], bot_group_request()["source"]);
        // the envelope passes the hub's admission validation, source included
        crate::command::parse_command_envelope(env).unwrap();
    }

    #[test]
    fn local_tasks_ack_and_error_passthrough() {
        let submit: CommandSubmitter = Arc::new(|_env| Err("fault.command.sessionNotFound: nope".to_string()));
        let t = LocalTasks {
            submit: Arc::new(Mutex::new(Some(submit))),
        };
        match t.submit_bot_group_input(&Value::Null, &bot_group_request()) {
            Some(Err(e)) => assert_eq!(e, "fault.command.sessionNotFound: nope"),
            other => panic!("expected Some(Err), got {other:?}"),
        }
    }

    #[test]
    fn local_tasks_rejects_bad_request_shape() {
        let submit: CommandSubmitter = Arc::new(|_env| Ok(Value::Null));
        let t = LocalTasks {
            submit: Arc::new(Mutex::new(Some(submit))),
        };
        // missing taskId: rejected, never submitted
        let mut bad = bot_group_request();
        bad.as_object_mut().unwrap().remove("taskId");
        assert!(matches!(
            t.submit_bot_group_input(&Value::Null, &bad),
            Some(Err(_))
        ));
        // missing commandId: rejected, never submitted
        let mut bad = bot_group_request();
        bad.as_object_mut().unwrap().remove("commandId");
        assert!(matches!(
            t.submit_bot_group_input(&Value::Null, &bad),
            Some(Err(_))
        ));
        // non-object request
        assert!(matches!(
            t.submit_bot_group_input(&Value::Null, &json!(42)),
            Some(Err(_))
        ));
    }
}
