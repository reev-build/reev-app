//! Share preflight over rows that came through the real engine -> v4_bridge -> hub path.
//!
//! The v4 row emission writes rowId/turnId/entityId/createdAt/createdAtSeq and nothing
//! else on the base (`v4_bridge.rs:220`, `:499`), so `productTurnId` never reaches the
//! wire. Selection resolves only through that field (`service.rs:693-795`), so every
//! kind - `all` included - selects nothing, and preflight answers with a
//! conversation-scope `invalid_selection` blocking issue instead of a turn list.

use reev_agent_core::testing::{FakeTools, ScriptedModel};
use reev_agent_core::*;
use reev_hub::rows_bridge::HubRowsBridge;
use reev_hub::{build_registry_with_agent, Bootstrap};
use reev_protocol::hub::{Hub, HubConfig};
use reev_protocol::ws::ServerConfig;
use reev_services::conversation_share::bridge::{ConversationRowsBridge, RowsRangeParams};
use reev_services::conversation_share::client::{
    ConversationShareHttpClient, ShareHttpRequest, ShareHttpResponse, ShareHttpTransport,
};
use reev_services::conversation_share::discovery::{ArtifactSource, ArtifactStat, MaterializedArtifact};
use reev_services::conversation_share::formatter::ShareError;
use reev_services::conversation_share::service::{
    ConversationSharePreflightInput, ConversationShareService, ShareSelection, ShareServiceConfig,
};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn boot(steps: Vec<Vec<ModelEvent>>) -> (Hub, Engine, tempfile::TempDir) {
    let t = tempfile::tempdir().unwrap();
    let model = Arc::new(ScriptedModel::new(steps));
    let store = Arc::new(FileStore::new(t.path().join("sessions")).unwrap());
    let engine = Engine::new(EngineConfig::new(store, model, Arc::new(FakeTools)));
    let reg = build_registry_with_agent(
        Bootstrap {
            home: t.path().join("home"),
            data_dir: t.path().join("data"),
            cipher: reev_services::cipher::Cipher::from_secret("s"),
            oauth_adapters: vec![],
            runtime: None,
            agent: None,
            search: None,
        },
        Arc::new(InProcessClient::new(engine.clone())),
    );
    let server = ServerConfig {
        token: Arc::new("t".into()),
        allowed_origins: vec![],
        allow_missing_origin: true,
        allowed_hosts: vec![],
        host_caps: reev_protocol::handshake::HelloMessage::mobile_default_capabilities(),
        auth_rate: None,
    };
    let mut cfg = HubConfig::new(server);
    cfg.services = reg;
    let cfg = cfg.with_engine_executor();
    (Hub::new(cfg), engine, t)
}

fn call(h: &Hub, m: &str, p: Value) -> Value {
    h.config().services.dispatch(&format!("host/zcode-session/{m}"), p).unwrap().unwrap()
}

fn until(f: impl Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// Capabilities only; preflight asks for nothing else before it selects rows.
struct CapsOnly;

impl ShareHttpTransport for CapsOnly {
    fn request(&self, req: &ShareHttpRequest) -> Result<ShareHttpResponse, String> {
        if req.url.ends_with("/shares/capabilities") {
            return Ok(ShareHttpResponse {
                status: 200,
                headers: vec![],
                redirected: false,
                body: json!({
                  "code": 0,
                  "msg": "ok",
                  "data": {
                    "schema_version": 1,
                    "access_modes": ["private", "public_readonly"],
                    "allowed_artifacts": [],
                    "ttl_ms": 86_400_000u64,
                    "max_rows": 400u64,
                    "max_payload_bytes": 1_000_000u64,
                    "max_artifact_count": 20u64,
                    "max_artifact_bytes": 10_000_000u64,
                    "max_total_artifact_bytes": 100_000_000u64
                  }
                })
                .to_string(),
            });
        }
        Err(format!("unexpected request {} {}", req.method, req.url))
    }
}

struct NoArtifacts;

impl ArtifactSource for NoArtifacts {
    fn stat(&self, _workspace_path: &str, ref_: &str) -> Result<ArtifactStat, ShareError> {
        Err(ShareError::new("not_found", ref_))
    }
    fn read(
        &self,
        _workspace_path: &str,
        ref_: &str,
        _max_bytes: u64,
    ) -> Result<MaterializedArtifact, ShareError> {
        Err(ShareError::new("not_found", ref_))
    }
}

#[test]
fn preflight_selects_a_turn_from_the_real_v4_row_stream() {
    let (h, engine, _t) = boot(vec![vec![ModelEvent::Text("done".into())]]);
    let c = call(&h, "createSession", json!({"workspacePath": "/w", "mode": "build"}));
    let id = c["projection"]["sessionId"]
        .as_str()
        .or_else(|| c["session"]["sessionId"].as_str())
        .unwrap()
        .to_string();
    call(&h, "sendMessage", json!({"sessionId": id, "text": "hello"}));
    assert!(engine.wait_idle(&id, Duration::from_secs(5)));
    assert!(until(|| h
        .with_session(&id, |p| p.snapshot().state["control"]["phase"] == "completedSuccess")
        .unwrap_or(false)));

    // The rows the share pipeline reads, taken from the same bridge production uses.
    let bridge = HubRowsBridge::new(h.clone());
    let rows = bridge
        .rows_range(&RowsRangeParams { session_id: id.clone(), before_row_id: None, limit: 200 })
        .expect("rows")
        .rows;
    let headers: Vec<_> = rows
        .iter()
        .filter(|r| matches!(r, reev_services::conversation_share::rows::ConversationRow::TurnHeader(_)))
        .collect();
    assert!(!headers.is_empty(), "conversation has no turn header: {rows:#?}");
    // The condition under test: a turn header names its turn on the wire.
    let pt = headers[0]
        .base()
        .product_turn_id
        .clone()
        .expect("turn header carries no productTurnId, so no selection can name a turn");
    assert_eq!(Some(pt.as_str()), Some(headers[0].base().turn_id.as_str()), "productTurnId must be the header's own turn");

    let client = ConversationShareHttpClient::new(
        CapsOnly,
        "http://127.0.0.1:9/api/v1",
        Box::new(|| Ok(Some("t".into()))),
    );
    let svc = ConversationShareService::new(
        client,
        Arc::new(NoArtifacts),
        Arc::new(bridge),
        ShareServiceConfig {
            confirm_poll_interval_ms: 250,
            confirm_poll_timeout_ms: 1_000,
            download_timeout_ms: 1_000,
            share_web_url: "http://127.0.0.1:9".into(),
            conversation_workspace_root: "/tmp".into(),
        },
        None,
    );

    let input = ConversationSharePreflightInput {
        workspace_path: "/w".into(),
        workspace_identity: None,
        remote_session_id: None,
        session_id: id.clone(),
        selection: ShareSelection::All,
    };
    let r = svc.preflight(&input).expect("preflight answered");
    assert!(r.blocking_issues.is_empty(), "kind=all must select the turn: {r:#?}");
    assert_eq!(r.turn_results.len(), 1, "{r:#?}");
    assert_eq!(r.turn_results[0].product_turn_id, pt);
    assert_eq!(r.turn_results[0].row_budget.as_ref().unwrap().count, rows.len() as u64, "the whole turn is in budget");

    // Both partial kinds name the same turn.
    for sel in [
        ShareSelection::ProductTurns { product_turn_ids: vec![pt.clone()] },
        ShareSelection::RowAnchors { row_ids: vec![headers[0].base().row_id] },
    ] {
        let e = svc
            .preflight(&ConversationSharePreflightInput { selection: sel, ..input.clone() })
            .expect("preflight answered");
        assert!(e.blocking_issues.is_empty(), "{e:#?}");
        assert_eq!(e.turn_results.len(), 1, "{e:#?}");
        assert_eq!(e.turn_results[0].product_turn_id, pt);
    }
}
