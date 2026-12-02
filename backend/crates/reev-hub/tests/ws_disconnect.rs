//! A dropped phone connection must not cancel the run on the hub (resilience spec gap 7).
use futures_util::{SinkExt, StreamExt};
use reev_agent_core::testing::{FakeTools, ScriptedModel};
use reev_agent_core::*;
use reev_hub::{build_registry_with_agent, Bootstrap};
use reev_protocol::hub::{Hub, HubConfig};
use reev_services::cipher::Cipher;
use reev_protocol::ws::{bind_loopback, ServerConfig};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message as Ws;

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

#[tokio::test(flavor = "multi_thread")]
async fn disconnect_mid_stream_does_not_cancel_the_run() {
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
    let c = hub.config().services.dispatch("host/zcode-session/createSession", json!({"workspacePath": "/w"})).unwrap().unwrap();
    let sid = c["projection"]["sessionId"].as_str().or_else(|| c["session"]["sessionId"].as_str()).unwrap().to_string();

    let mut req = format!("ws://{addr}/ws").into_client_request().unwrap();
    req.headers_mut().insert("authorization", format!("Bearer {TOKEN}").parse().unwrap());
    let (mut ws, _) = tokio_tungstenite::connect_async(req).await.unwrap();
    async fn rpc(ws: &mut (impl SinkExt<Ws> + StreamExt<Item = Result<Ws, tokio_tungstenite::tungstenite::Error>> + Unpin), id: u64, m: &str, p: Value) -> Value {
        let _ = ws.send(Ws::text(json!({"id": id, "method": m, "params": p}).to_string())).await;
        loop {
            let Some(Ok(Ws::Text(t))) = ws.next().await else { panic!("closed") };
            let v: Value = serde_json::from_str(&t).unwrap();
            if v["id"] == id {
                return v;
            }
        }
    }
    rpc(&mut ws, 1, "v4/hello", json!({})).await;
    rpc(&mut ws, 2, "v4/initialize", json!({"kind": "clientHello", "protocolVersion": 3, "clientId": "c1", "appVersion": "4"})).await;
    let a = rpc(&mut ws, 3, "v4/command", json!({"commandId": "cmd-1", "clientId": "c1", "sessionId": sid, "type": "sendText", "payload": {"text": "go"}, "issuedAt": 1})).await;
    assert_eq!(a["result"]["status"], "accepted", "{a}");
    // the model is mid-stream (slow tool running): drop the socket without a close frame
    drop(ws);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(engine.wait_idle(&sid, Duration::from_secs(10)), "run continued and finished without the client");
    let phase = hub.with_session(&sid, |p| p.snapshot().state["control"]["phase"].clone()).unwrap();
    assert_ne!(phase, json!("completedInterrupted"), "disconnect must not interrupt the run");
}
