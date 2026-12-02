//! `conversation-share` WS channel registration.
//!
//! Composes the reev-services share pipeline (HTTP client + artifact source +
//! hub rows bridge) and exposes it as a `Service`. The Hub is created after
//! the registry in the host (reev-android), so the rows bridge is late-bound:
//! `bind_hub` is called once right after `Hub::new`; commands arriving before
//! binding fail with `fault.connection.closed`, which the service layer maps
//! to `connection_unavailable` like the TS host maps
//! CONNECTION_UNAVAILABLE_ERRORS.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use reev_protocol::hub::Hub;
use reev_protocol::services::{EventSink, SvcResult, Service, ServiceRegistry};
use reev_services::conversation_share::bridge::{
    AttachmentReadParams, AttachmentReadResult, AttachmentStatParams, AttachmentStatResult,
    ConversationRowsBridge, FileChangesParams, FileChangesResult, RowsRangeParams, RowsRangeResult,
    WorkflowRunArtifactDataParams, WorkflowRunArtifactDataResult, WorkflowRunArtifactReadParams,
    WorkflowRunArtifactReadResult, WorkflowRunArtifactsParams, WorkflowRunArtifactsResult,
    WorkflowRunEventsParams, WorkflowRunEventsResult, WorkflowRunsParams, WorkflowRunsResult,
};
use reev_services::conversation_share::client::{
    ConversationShareHttpClient, UreqTransport,
};
use reev_services::conversation_share::formatter::ShareError;
use reev_services::conversation_share::import::UreqArtifactDownloader;
use reev_services::conversation_share::service::{
    ConversationShareService, ShareServiceConfig, DEFAULT_CONFIRM_POLL_INTERVAL_MS,
};
use reev_services::conversation_share::discovery::LocalArtifactSource;
use reev_services::oauth_providers::zcode_origin;
use serde_json::Value;

use crate::rows_bridge::HubRowsBridge;

const CHANNEL: &str = "conversation-share";
const COMMANDS: &[&str] = &[
    "getCapabilities",
    "preflight",
    "publish",
    "importShare",
    "getImportedConversation",
    "getPreview",
    "getContinuation",
];

/// 120s, TS DEFAULT_CONFIRM_POLL_TIMEOUT_MS / download timeout.
const CONFIRM_AND_DOWNLOAD_TIMEOUT_MS: u64 = 120_000;

static HUB: OnceLock<Hub> = OnceLock::new();

/// Late-bind the hub into the share rows bridge. Called once by the host right
/// after `Hub::new`. A second call is a no-op (the first hub wins).
pub fn bind_hub(hub: &Hub) {
    let _ = HUB.set(hub.clone());
}

struct LateBoundBridge;

impl ConversationRowsBridge for LateBoundBridge {
    fn rows_range(&self, p: &RowsRangeParams) -> Result<RowsRangeResult, ShareError> {
        self.inner()?.rows_range(p)
    }
    fn file_changes(&self, p: &FileChangesParams) -> Result<FileChangesResult, ShareError> {
        self.inner()?.file_changes(p)
    }
    fn attachment_read(
        &self,
        p: &AttachmentReadParams,
    ) -> Result<AttachmentReadResult, ShareError> {
        self.inner()?.attachment_read(p)
    }
    fn attachment_stat(
        &self,
        p: &AttachmentStatParams,
    ) -> Result<AttachmentStatResult, ShareError> {
        self.inner()?.attachment_stat(p)
    }
    fn workflow_runs(&self, p: &WorkflowRunsParams) -> Result<WorkflowRunsResult, ShareError> {
        self.inner()?.workflow_runs(p)
    }
    fn workflow_run_events(
        &self,
        p: &WorkflowRunEventsParams,
    ) -> Result<WorkflowRunEventsResult, ShareError> {
        self.inner()?.workflow_run_events(p)
    }
    fn workflow_run_artifacts(
        &self,
        p: &WorkflowRunArtifactsParams,
    ) -> Result<WorkflowRunArtifactsResult, ShareError> {
        self.inner()?.workflow_run_artifacts(p)
    }
    fn workflow_run_artifact_data(
        &self,
        p: &WorkflowRunArtifactDataParams,
    ) -> Result<WorkflowRunArtifactDataResult, ShareError> {
        self.inner()?.workflow_run_artifact_data(p)
    }
    fn workflow_run_artifact_read(
        &self,
        p: &WorkflowRunArtifactReadParams,
    ) -> Result<WorkflowRunArtifactReadResult, ShareError> {
        self.inner()?.workflow_run_artifact_read(p)
    }
}

impl LateBoundBridge {
    fn inner(&self) -> Result<HubRowsBridge, ShareError> {
        HUB.get()
            .map(|h| HubRowsBridge::new(h.clone()))
            .ok_or_else(|| ShareError::new("fault.connection.closed", "hub not bound"))
    }
}

struct ConversationShareChannel {
    service: Arc<ConversationShareService<UreqTransport>>,
    sink: Arc<Mutex<Option<EventSink>>>,
}

impl Service for ConversationShareChannel {
    fn channel(&self) -> &'static str {
        CHANNEL
    }
    fn commands(&self) -> &'static [&'static str] {
        COMMANDS
    }
    fn set_event_sink(&self, sink: EventSink) {
        *self.sink.lock().unwrap() = Some(sink);
    }
    fn call(&self, command: &str, params: Value) -> SvcResult {
        let args: Vec<Value> = match params {
            Value::Null => Vec::new(),
            Value::Array(a) => a,
            Value::Object(o) => o
                .get("args")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        self.service
            .call_wire(command, &args)
            .map_err(|e| (e.code, e.message))
    }
}

/// Register the `conversation-share` channel. The sessions port is `None`
/// until the sessions lane lands, so `importShare` returns feature_disabled;
/// everything else is fully wired.
pub fn register_conversation_share(
    r: &mut ServiceRegistry,
    services: &Arc<reev_services::rpc::Services>,
    env: &HashMap<String, String>,
    data_dir: &Path,
) {
    let origin = zcode_origin(env).unwrap_or_else(|_| "https://zcode.z.ai".to_string());
    let base_url = format!("{origin}/api/v1");
    let share_web_url = env
        .get("ZCODE_CONVERSATION_SHARE_WEB_URL")
        .cloned()
        .unwrap_or_else(|| format!("{origin}/cn/share"))
        .trim_end_matches('/')
        .to_string();
    // TS getConversationWorkspaceDir(): {dataRoot}/workspace/default where
    // dataRoot is the .zcode dir (data_dir's parent: data_dir is {base}/.zcode/v2).
    let workspace_root = data_dir
        .parent()
        .unwrap_or(data_dir)
        .join("workspace")
        .join("default")
        .to_string_lossy()
        .into_owned();

    let services = services.clone();
    let token_provider = Box::new(move || -> Result<Option<String>, String> {
        let oauth = &services.oauth;
        let provider = match oauth.get_active_provider() {
            Ok(Some(p)) => p,
            Ok(None) => return Ok(None),
            Err(e) => return Err(e.to_string()),
        };
        match oauth.load_token_set(&provider) {
            Ok(Some(ts)) => Ok(ts.zcode_jwt_token.clone().or_else(|| Some(ts.access_token.clone()))),
            Ok(None) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    });

    let sink: Arc<Mutex<Option<EventSink>>> = Arc::new(Mutex::new(None));
    let emit = |sink: &Arc<Mutex<Option<EventSink>>>, event: &str, payload: Value| {
        if let Some(s) = sink.lock().unwrap().as_ref() {
            s(CHANNEL, event, payload);
        }
    };
    let pub_sink = sink.clone();
    let publish_progress = Box::new(
        move |p: &reev_services::conversation_share::service::ConversationSharePublishProgress| {
            let v = serde_json::to_value(p).unwrap_or(Value::Null);
            emit(&pub_sink, "publishProgress", v);
        },
    );
    let imp_sink = sink.clone();
    let import_progress = Box::new(
        move |p: &reev_services::conversation_share::service::ConversationShareImportProgress| {
            let v = serde_json::to_value(p).unwrap_or(Value::Null);
            emit(&imp_sink, "importProgress", v);
        },
    );

    let client = ConversationShareHttpClient::new(UreqTransport::new(), base_url, token_provider);
    let service = ConversationShareService::new(
        client,
        Arc::new(LocalArtifactSource),
        Arc::new(LateBoundBridge),
        ShareServiceConfig {
            confirm_poll_interval_ms: DEFAULT_CONFIRM_POLL_INTERVAL_MS,
            confirm_poll_timeout_ms: CONFIRM_AND_DOWNLOAD_TIMEOUT_MS,
            download_timeout_ms: CONFIRM_AND_DOWNLOAD_TIMEOUT_MS,
            share_web_url,
            conversation_workspace_root: workspace_root,
        },
        Some(publish_progress),
    )
    .with_import_support(None, Arc::new(UreqArtifactDownloader::new()), Some(import_progress));

    r.register(Arc::new(ConversationShareChannel {
        service: Arc::new(service),
        sink,
    }));
}
