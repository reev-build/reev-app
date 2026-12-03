//! `conversation-share` channel: hub exposure of the share service
//! (`reev_services::conversation_share`). Wire contract (delta-41):
//!
//! - `getCapabilities {}` -> Capabilities (`{enums, limits, allowedArtifacts, ...}`).
//! - `preflight {input}` -> ConversationSharePreflightResult. input:
//!   `{workspacePath, workspaceIdentity?, remoteSessionId?, sessionId, selection}` where
//!   selection is `{kind:"all"}` | `{kind:"productTurns", productTurnIds:[..]}` |
//!   `{kind:"rowAnchors", rowIds:[..]}`.
//! - `publish {input, operationId?}` -> ShareRecord `{shareId, shareCode, shareUrl, ...}`.
//!   input adds `{title, accessMode, clientRequestId: "share-<uuid>", disclosureAcceptedAt, locale?}`
//!   to the preflight input shape. Idempotency: the client generates clientRequestId once per
//!   user intent and reuses it across retries; the server retires it with 3211 (not_found) /
//!   3212 (expired), after which the client must re-preflight and re-publish with a NEW id.
//!   `payload_sha256` binds the confirm to the prepared projection (computed host-side).
//!   Progress events push on the `conversation-share` channel event `publishProgress`
//!   `{operationId, phase, ...}`.
//! - `getPreview {shareCode}` -> Preview (bottom-sheet content before import).
//! - `getContinuation {shareCode, input}` -> Continuation (import payload + integrity).
//! - `importShare {input, operationId?}` -> ImportConversationShareResult
//!   `{workspacePath, sessionId, contextId, shareUrl, title, reused}`. input:
//!   `{shareCode, clientRequestId "share-<uuid>", targetWorkspacePath?,
//!   targetWorkspaceIdentity?, targetWorkspaceKind?, locale?}`. Idempotency:
//!   `clientRequestId` + workspace-keyed dedupe (`importDedupeKey(shareCode, workspaceKey)`);
//!   a retry with the same key returns `{... same result ..., reused: true}`.
//!   Progress pushes on channel event `importProgress`.
//! - `getImportedConversation {workspacePath, contextId}` -> ImportedConversationShare | null.
//!
//! Error codes pass through from the share layer (`proto.invalidPayload`,
//! `fault.service.*`, `not_found`/`expired`/`safety_check_pending`, ...).
use reev_protocol::services::{svc_err, Service, SvcResult};
use reev_services::conversation_share as cs;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, OnceLock};

type TokenProvider = Arc<dyn Fn() -> Result<Option<String>, String> + Send + Sync>;

/// `zcodeSessionService` port for the share import path, over the hub registry.
struct HubSessionCreator {
    dispatch: reev_protocol::services::DispatchFn,
}

impl cs::service::ShareSessionCreator for HubSessionCreator {
    fn list_sessions(&self, workspace_path: &str, limit: u64) -> Result<Vec<Value>, cs::formatter::ShareError> {
        let v = (self.dispatch)("zcode-session", "listSessions", json!({"workspacePath": workspace_path, "limit": limit}))
            .ok_or_else(|| cs::formatter::ShareError::new("fault.service.unavailable", "zcode-session channel unavailable"))?
            .map_err(|(c, m)| cs::formatter::ShareError::new(&c, m))?;
        Ok(v.get("sessions").and_then(Value::as_array).cloned().unwrap_or_default())
    }
    fn create_session(&self, params: Value) -> Result<Value, cs::formatter::ShareError> {
        (self.dispatch)("zcode-session", "createSession", params)
            .ok_or_else(|| cs::formatter::ShareError::new("fault.service.unavailable", "zcode-session channel unavailable"))?
            .map_err(|(c, m)| cs::formatter::ShareError::new(&c, m))
    }
}

pub struct ShareSvc {
    base_url: String,
    token_provider: TokenProvider,
    bridge: OnceLock<Arc<dyn cs::bridge::ConversationRowsBridge>>,
    progress_sink: Arc<Mutex<Option<reev_protocol::services::EventSink>>>,
    import_progress_sink: Arc<Mutex<Option<reev_protocol::services::EventSink>>>,
    dispatch: Mutex<Option<reev_protocol::services::DispatchFn>>,
    config: cs::service::ShareServiceConfig,
}

fn map_err(e: cs::formatter::ShareError) -> (String, String) {
    (e.code, e.message)
}

impl ShareSvc {
    fn client(&self) -> cs::client::ConversationShareHttpClient<cs::client::UreqTransport> {
        let tp = self.token_provider.clone();
        cs::client::ConversationShareHttpClient::new(
            cs::client::UreqTransport::new(),
            self.base_url.clone(),
            Box::new(move || tp()),
        )
    }
    fn make_service(&self) -> Result<cs::service::ConversationShareService<cs::client::UreqTransport>, (String, String)> {
        let bridge = self
            .bridge
            .get()
            .cloned()
            .ok_or_else(|| svc_err("fault.service.unavailable", "share bridge not bound to a hub yet"))?;
        let sink = self.progress_sink.clone();
        let progress = Box::new(move |p: &cs::service::ConversationSharePublishProgress| {
            if let Some(s) = crate::lock_recover(&sink).as_ref() {
                if let Ok(v) = serde_json::to_value(p) {
                    s("conversation-share", "publishProgress", v);
                }
            }
        }) as Box<dyn Fn(&cs::service::ConversationSharePublishProgress) + Send + Sync>;
        let mut svc = cs::service::ConversationShareService::new(
            self.client(),
            Arc::new(cs::discovery::LocalArtifactSource),
            bridge,
            cs::service::ShareServiceConfig {
                confirm_poll_interval_ms: self.config.confirm_poll_interval_ms,
                confirm_poll_timeout_ms: self.config.confirm_poll_timeout_ms,
                download_timeout_ms: self.config.download_timeout_ms,
                share_web_url: self.config.share_web_url.clone(),
                conversation_workspace_root: self.config.conversation_workspace_root.clone(),
            },
            Some(progress),
        );
        if let Some(d) = crate::lock_recover(&self.dispatch).clone() {
            svc = svc.with_session_creator(Arc::new(HubSessionCreator { dispatch: d }));
        }
        let isink = self.import_progress_sink.clone();
        svc.set_import_progress(Some(Box::new(move |p: &cs::service::ConversationShareImportProgress| {
            if let Some(s) = crate::lock_recover(&isink).as_ref() {
                if let Ok(v) = serde_json::to_value(p) {
                    s("conversation-share", "importProgress", v);
                }
            }
        })));
        Ok(svc)
    }
}

impl Service for ShareSvc {
    fn channel(&self) -> &'static str {
        cs::CHANNEL
    }
    fn commands(&self) -> &'static [&'static str] {
        cs::COMMANDS
    }
    fn set_event_sink(&self, sink: reev_protocol::services::EventSink) {
        *crate::lock_recover(&self.progress_sink) = Some(sink.clone());
        *crate::lock_recover(&self.import_progress_sink) = Some(sink);
    }
    fn set_dispatch(&self, d: reev_protocol::services::DispatchFn) {
        *crate::lock_recover(&self.dispatch) = Some(d);
    }
    fn call(&self, command: &str, params: Value) -> SvcResult {
        match command {
            "getCapabilities" => {
                let (caps, _, _) = self.client().get_capabilities().map_err(|e| map_err(cs::service::api_err(e)))?;
                serde_json::to_value(caps).map_err(|e| svc_err("fault.service.share", &e.to_string()))
            }
            "preflight" => {
                let input: cs::service::ConversationSharePreflightInput =
                    serde_json::from_value(params.get("input").cloned().unwrap_or(params))
                        .map_err(|e| svc_err("proto.invalidPayload", &format!("input: {e}")))?;
                let svc = self.make_service()?;
                serde_json::to_value(svc.preflight(&input).map_err(map_err)?)
                    .map_err(|e| svc_err("fault.service.share", &e.to_string()))
            }
            "publish" => {
                let input: cs::service::PublishTextConversationInput =
                    serde_json::from_value(params.get("input").cloned().unwrap_or(params.clone()))
                        .map_err(|e| svc_err("proto.invalidPayload", &format!("input: {e}")))?;
                let op = params
                    .get("operationId")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| input.client_request_id.clone());
                let svc = self.make_service()?;
                serde_json::to_value(svc.publish(&input, &op).map_err(map_err)?)
                    .map_err(|e| svc_err("fault.service.share", &e.to_string()))
            }
            "getPreview" => {
                let code = params
                    .get("shareCode")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| svc_err("proto.invalidPayload", "shareCode"))?;
                let p = self.client().get_preview(code).map_err(|e| map_err(cs::service::api_err(e)))?;
                let mut v = serde_json::to_value(&p.wire).map_err(|e| svc_err("fault.service.share", &e.to_string()))?;
                v["unsupported_row_count"] = json!(p.unsupported_row_count);
                v["unsupported_kinds"] = json!(p.unsupported_kinds);
                Ok(v)
            }
            "getContinuation" => {
                let code = params
                    .get("shareCode")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| svc_err("proto.invalidPayload", "shareCode"))?;
                let input = params.get("input").cloned().unwrap_or_else(|| json!({}));
                let c = self.client().get_continuation(code, &input).map_err(|e| map_err(cs::service::api_err(e)))?;
                serde_json::to_value(&c.wire).map_err(|e| svc_err("fault.service.share", &e.to_string()))
            }
            "importShare" => {
                let input: cs::service::ImportConversationShareInput =
                    serde_json::from_value(params.get("input").cloned().unwrap_or(params.clone()))
                        .map_err(|e| svc_err("proto.invalidPayload", &format!("input: {e}")))?;
                let op = params
                    .get("operationId")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| input.client_request_id.clone());
                let svc = self.make_service()?;
                serde_json::to_value(svc.import_share(&input, &op).map_err(map_err)?)
                    .map_err(|e| svc_err("fault.service.share", &e.to_string()))
            }
            "getImportedConversation" => {
                let ws = params
                    .get("workspacePath")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| svc_err("proto.invalidPayload", "workspacePath"))?;
                let ctx = params
                    .get("contextId")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| svc_err("proto.invalidPayload", "contextId"))?;
                let svc = self.make_service()?;
                serde_json::to_value(svc.get_imported_conversation(ws, ctx).map_err(map_err)?)
                    .map_err(|e| svc_err("fault.service.share", &e.to_string()))
            }
            _ => Err(svc_err("proto.invalidPayload", "unknown command")),
        }
    }
}

/// Register the share channel. The hub bridge is bound later via [`bind_hub`] once the hub
/// exists (the registry is built before `Hub::new`).
pub fn register(
    r: &mut reev_protocol::services::ServiceRegistry,
    conversation_workspace_root: std::path::PathBuf,
    credentials: Arc<reev_services::credential::CredentialService>,
    env: std::collections::HashMap<String, String>,
) {
    let origin = reev_services::oauth_providers::zcode_origin(&env)
        .unwrap_or_else(|_| "https://zcode.z.ai".into());
    let share_web_url = std::env::var("ZCODE_CONVERSATION_SHARE_WEB_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{origin}/cn/share"));
    let token_provider: TokenProvider = Arc::new(move || {
        for key in ["zcodejwttoken", "oauth:zai:access_token", "oauth:bigmodel:access_token"] {
            if let Ok(Some(t)) = credentials.load(key) {
                let t = t.trim().to_string();
                if !t.is_empty() {
                    return Ok(Some(t));
                }
            }
        }
        Ok(None)
    });
    let svc = Arc::new(ShareSvc {
        base_url: format!("{origin}/api/v1"),
        token_provider,
        bridge: OnceLock::new(),
        progress_sink: Arc::new(Mutex::new(None)),
        import_progress_sink: Arc::new(Mutex::new(None)),
        dispatch: Mutex::new(None),
        config: cs::service::ShareServiceConfig {
            confirm_poll_interval_ms: cs::service::DEFAULT_CONFIRM_POLL_INTERVAL_MS,
            confirm_poll_timeout_ms: cs::service::DEFAULT_CONFIRM_POLL_TIMEOUT_MS,
            download_timeout_ms: cs::service::DOWNLOAD_TIMEOUT_MS,
            share_web_url,
            conversation_workspace_root: conversation_workspace_root.to_string_lossy().into(),
        },
    });
    crate::lock_recover(&SHARE_FOR_BIND).replace(Arc::downgrade(&svc));
    r.register(svc);
}

static SHARE_FOR_BIND: Mutex<Option<std::sync::Weak<ShareSvc>>> = Mutex::new(None);

/// Bind the hub-backed rows bridge to the registered share service. Called once by the
/// runtime after `Hub::new` (the registry is built before the hub exists).
pub fn bind_hub(hub: &reev_protocol::hub::Hub) {
    let bridge: Arc<dyn cs::bridge::ConversationRowsBridge> = Arc::new(crate::rows_bridge::HubRowsBridge::new(hub.clone()));
    if let Some(svc) = crate::lock_recover(&SHARE_FOR_BIND).as_ref().and_then(std::sync::Weak::upgrade) {
        let _ = svc.bridge.set(bridge);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry() -> reev_protocol::services::ServiceRegistry {
        let d = tempfile::tempdir().unwrap();
        let cs = std::sync::Arc::new(reev_services::credential::CredentialService::new(
            d.path().join("c.json"),
            reev_services::cipher::Cipher::from_secret("k"),
        ));
        let mut r = reev_protocol::services::ServiceRegistry::new();
        register(&mut r, d.path().to_path_buf(), cs, std::collections::HashMap::new());
        r
    }

    #[test]
    fn channel_and_commands_registered() {
        let r = registry();
        let svc = r.get("conversation-share").expect("registered");
        assert!(svc.commands().contains(&"publish"));
        assert!(svc.commands().contains(&"importShare"));
        assert!(svc.commands().contains(&"getImportedConversation"));
    }

    #[test]
    fn import_commands_validate_input_shape() {
        let r = registry();
        let svc = r.get("conversation-share").unwrap();
        let e = svc.call("importShare", serde_json::json!({"bogus": 1})).unwrap_err();
        assert_eq!(e.0, "proto.invalidPayload", "{e:?}");
        let e = svc.call("getImportedConversation", serde_json::json!({"workspacePath": "/tmp"})).unwrap_err();
        assert_eq!(e.0, "proto.invalidPayload", "{e:?}");
    }

    #[test]
    fn preflight_validates_input_shape() {
        let r = registry();
        let svc = r.get("conversation-share").unwrap();
        let e = svc.call("preflight", serde_json::json!({"bogus": 1})).unwrap_err();
        assert_eq!(e.0, "proto.invalidPayload", "{e:?}");
    }
}
