//! v4 `stop` over a real WebSocket while a tool is mid-run: the ack must come back
//! immediately and the run must end. Regression for the device bug where the stop
//! request timed out after 15 s with no ACK while a Bash tool slept.
use futures_util::{SinkExt, StreamExt};
use reev_agent_core::testing::{FakeTools, ScriptedModel};
use reev_agent_core::*;
use reev_hub::{build_registry_with_agent, Bootstrap};
use reev_protocol::hub::{Hub, HubConfig};
use reev_protocol::ws::{bind_loopback, ServerConfig};
use reev_services::cipher::Cipher;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message as Ws;

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

async fn rpc(
    ws: &mut (impl SinkExt<Ws> + StreamExt<Item = Result<Ws, tokio_tungstenite::tungstenite::Error>> + Unpin),
    id: u64,
    m: &str,
    p: Value,
) -> Value {
    let _ = ws.send(Ws::text(json!({"id": id, "method": m, "params": p}).to_string())).await;
    loop {
        let v = tokio::time::timeout(Duration::from_secs(5), ws.next())
            .await
            .expect("hub answered within 5 s")
            .expect("stream open")
            .expect("frame ok");
        let Ws::Text(t) = v else { continue };
        let v: Value = serde_json::from_str(&t).unwrap();
        if v["id"] == id {
            return v;
        }
    }
}

async fn boot() -> (Hub, Engine, tempfile::TempDir, tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>) {
    let t = tempfile::tempdir().unwrap();
    let model = Arc::new(ScriptedModel::new(vec![
        vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "slow".into(), input: json!({}) })],
        vec![ModelEvent::Text("finished".into())],
    ]));
    let store = Arc::new(FileStore::new(t.path().join("sessions")).unwrap());
    let engine = Engine::new(EngineConfig::new(store, model, Arc::new(FakeTools)));
    let reg = build_registry_with_agent(
        Bootstrap { home: t.path().join("home"), data_dir: t.path().join("data"), cipher: Cipher::from_secret("s"), oauth_adapters: vec![], runtime: None, agent: None, search: None },
        Arc::new(InProcessClient::new(engine.clone())),
    );
    let (l, addr) = bind_loopback().await.unwrap();
    let server = ServerConfig {
        token: Arc::new(TOKEN.into()),
        allowed_origins: vec![],
        allow_missing_origin: true,
        allowed_hosts: vec![format!("127.0.0.1:{}", addr.port())],
        host_caps: reev_protocol::handshake::HelloMessage::mobile_default_capabilities(),
        auth_rate: None,
    };
    let mut cfg = HubConfig::new(server);
    cfg.services = reg;
    let hub = Hub::new(cfg.with_engine_executor());
    let h2 = hub.clone();
    tokio::spawn(async move { h2.serve(l).await });
    let mut req = format!("ws://{addr}/ws").into_client_request().unwrap();
    req.headers_mut().insert("authorization", format!("Bearer {TOKEN}").parse().unwrap());
    let (mut ws, _) = tokio_tungstenite::connect_async(req).await.unwrap();
    rpc(&mut ws, 1, "v4/hello", json!({})).await;
    rpc(&mut ws, 2, "v4/initialize", json!({"kind": "clientHello", "protocolVersion": 3, "clientId": "c1", "appVersion": "4"})).await;
    (hub, engine, t, ws)
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_over_ws_while_tool_runs_acks_fast_and_ends_the_run() {
    let (hub, engine, _t, mut ws) = boot().await;
    let c = hub.config().services.dispatch("host/zcode-session/createSession", json!({"workspacePath": "/w"})).unwrap().unwrap();
    let sid = c["projection"]["sessionId"].as_str().or_else(|| c["session"]["sessionId"].as_str()).unwrap().to_string();
    let a = rpc(&mut ws, 3, "v4/command", json!({"commandId": "cmd-1", "clientId": "c1", "sessionId": sid, "type": "sendText", "payload": {"text": "go"}, "issuedAt": 1})).await;
    assert_eq!(a["result"]["status"], "accepted", "{a}");
    // the turn is running (slow tool mid-await)
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if hub.with_session(&sid, |p| p.snapshot().state["control"]["phase"] == "running").unwrap_or(false) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(hub.with_session(&sid, |p| p.snapshot().state["control"]["phase"].clone()), Some(json!("running")));
    // stop: the ack must be immediate, not after the tool finishes
    let t0 = Instant::now();
    let a = rpc(&mut ws, 4, "v4/command", json!({"commandId": "cmd-2", "clientId": "c1", "sessionId": sid, "type": "stop", "payload": {}, "issuedAt": 2})).await;
    let dt = t0.elapsed();
    assert_eq!(a["result"]["status"], "accepted", "{a}");
    assert_eq!(a["result"]["result"]["stopped"], json!(true), "{a}");
    assert!(dt < Duration::from_secs(2), "stop ack took {dt:?}");
    assert!(engine.wait_idle(&sid, Duration::from_secs(5)), "run ended");
    let end = Instant::now() + Duration::from_secs(5);
    let mut phase = json!(null);
    while Instant::now() < end {
        phase = hub.with_session(&sid, |p| p.snapshot().state["control"]["phase"].clone()).unwrap_or(json!(null));
        if phase == "completedInterrupted" || phase == "completedSuccess" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(phase, json!("completedInterrupted"), "turn ended as interrupted");
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_while_idle_answers_stopped_false() {
    let (hub, _engine, _t, mut ws) = boot().await;
    let c = hub.config().services.dispatch("host/zcode-session/createSession", json!({"workspacePath": "/w"})).unwrap().unwrap();
    let sid = c["projection"]["sessionId"].as_str().or_else(|| c["session"]["sessionId"].as_str()).unwrap().to_string();
    let t0 = Instant::now();
    let a = rpc(&mut ws, 3, "v4/command", json!({"commandId": "cmd-1", "clientId": "c1", "sessionId": sid, "type": "stop", "payload": {}, "issuedAt": 1})).await;
    assert!(t0.elapsed() < Duration::from_secs(2));
    assert_eq!(a["result"]["status"], "accepted", "{a}");
    assert_eq!(a["result"]["result"]["stopped"], json!(false), "{a}");
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_with_mismatched_expected_foreground_execution_is_a_noop() {
    let (hub, _engine, _t, mut ws) = boot().await;
    let c = hub.config().services.dispatch("host/zcode-session/createSession", json!({"workspacePath": "/w"})).unwrap().unwrap();
    let sid = c["projection"]["sessionId"].as_str().or_else(|| c["session"]["sessionId"].as_str()).unwrap().to_string();
    let a = rpc(&mut ws, 3, "v4/command", json!({"commandId": "cmd-1", "clientId": "c1", "sessionId": sid, "type": "sendText", "payload": {"text": "go"}, "issuedAt": 1})).await;
    assert_eq!(a["result"]["status"], "accepted", "{a}");
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if hub.with_session(&sid, |p| p.snapshot().state["control"]["phase"] == "running").unwrap_or(false) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let a = rpc(&mut ws, 4, "v4/command", json!({"commandId": "cmd-2", "clientId": "c1", "sessionId": sid, "type": "stop", "payload": {"expectedForegroundExecutionId": "stale"}, "issuedAt": 2})).await;
    assert_eq!(a["result"]["status"], "noop", "{a}");
    assert_eq!(a["result"]["result"]["stopped"], json!(false), "{a}");
    assert_eq!(a["result"]["result"]["reason"], json!("foregroundExecutionMismatch"), "{a}");
}
