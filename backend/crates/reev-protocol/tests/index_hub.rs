#![cfg(feature = "ws")]
//! End-to-end tests of the REAL hub handlers over a loopback WebSocket, strict TS shapes.
use futures_util::{SinkExt, StreamExt};
use reev_protocol::assembler::{reassemble_topic_wire_frames, Reassembled};
use reev_protocol::binary::base64_encode;
use reev_protocol::handshake::HelloMessage;
use reev_protocol::hub::{Hub, HubConfig, IngestOpts};
use reev_protocol::ws::{bind_loopback, ServerConfig};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::Duration;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message as Ws;

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
type Conn =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

struct T {
    hub: Hub,
    ws: Conn,
    addr: std::net::SocketAddr,
    id: u64,
    events: Vec<Value>,
}



async fn start_cfg(f: impl FnOnce(&mut HubConfig)) -> T {
    let (l, addr) = bind_loopback().await.unwrap();
    let server = ServerConfig {
        token: Arc::new(TOKEN.into()),
        allowed_origins: vec![],
        allow_missing_origin: true,
        allowed_hosts: vec![format!("127.0.0.1:{}", addr.port())],
        host_caps: HelloMessage::mobile_default_capabilities(),
    };
    let mut cfg = HubConfig::new(server);
    f(&mut cfg);
    let hub = Hub::new(cfg);
    let h2 = hub.clone();
    tokio::spawn(async move { h2.serve(l).await });
    let ws = connect(addr).await;
    let mut t = T {
        hub,
        ws,
        addr,
        id: 0,
        events: vec![],
    };
    t.handshake().await;
    t
}

async fn connect(addr: std::net::SocketAddr) -> Conn {
    let mut req = format!("ws://{addr}/ws").into_client_request().unwrap();
    req.headers_mut()
        .insert("authorization", format!("Bearer {TOKEN}").parse().unwrap());
    tokio_tungstenite::connect_async(req).await.unwrap().0
}

impl T {
    /// Send a request; events arriving before the response are queued (never before the ACK, tested separately).
    async fn call(&mut self, m: &str, params: Value) -> Result<Value, (String, String)> {
        self.id += 1;
        let id = self.id;
        self.ws
            .send(Ws::text(
                json!({"id": id, "method": m, "params": params}).to_string(),
            ))
            .await
            .unwrap();
        loop {
            let v = self.next_json().await.expect("closed");
            if v.get("event").is_some() {
                self.events.push(v);
                continue;
            }
            assert_eq!(v["id"], id);
            return match v.get("error") {
                Some(e) => Err((
                    e["code"].as_str().unwrap().into(),
                    e["message"].as_str().unwrap().into(),
                )),
                None => Ok(v["result"].clone()),
            };
        }
    }
    async fn next_json(&mut self) -> Option<Value> {
        loop {
            match tokio::time::timeout(Duration::from_secs(5), self.ws.next())
                .await
                .ok()??
                .ok()?
            {
                Ws::Text(t) => return Some(serde_json::from_str(&t).unwrap()),
                Ws::Ping(_) | Ws::Pong(_) => {}
                _ => return None,
            }
        }
    }
    async fn handshake(&mut self) {
        self.call("v4/hello", json!({})).await.unwrap();
        self.call("v4/initialize", json!({"kind": "clientHello", "protocolVersion": 3, "clientId": "c1", "appVersion": "4"})).await.unwrap();
    }
    /// Wait until `n` logical frames are available (events already queued count), reassembling fragments.
    async fn frames(&mut self, n: usize) -> Vec<Value> {
        loop {
            let f = self.assemble();
            if f.len() >= n {
                return f;
            }
            let v = self
                .next_json()
                .await
                .expect("timed out waiting for frames");
            assert_eq!(v["event"], "v4/conversation/frame");
            self.events.push(v);
        }
    }
    fn assemble(&self) -> Vec<Value> {
        let mut out = vec![];
        let mut pending: Vec<Value> = vec![];
        for e in &self.events {
            let p = e["payload"].clone();
            if p["kind"] == "complete" || p.get("frame").is_some() && p["kind"] != "fragment" {
                pending = vec![p];
            } else {
                pending.push(p);
            }
            match reassemble_topic_wire_frames(&pending, &|_v| true, None)
            {
                Reassembled::Complete { frame, .. } => {
                    out.push(frame);
                    pending.clear();
                }
                _ => {}
            }
        }
        out
    }
    async fn quiet(&mut self, ms: u64) -> usize {
        let before = self.events.len();
        while let Ok(Some(Ok(m))) =
            tokio::time::timeout(Duration::from_millis(ms), self.ws.next()).await
        {
            if let Ws::Text(t) = m {
                self.events.push(serde_json::from_str(&t).unwrap());
            }
        }
        self.events.len() - before
    }
}


use reev_index::{SessionPhase, SessionSummary, TitleSource};

fn summary(id: &str, title: &str) -> SessionSummary {
    SessionSummary {
        session_id: id.into(),
        workspace_id: "w1".into(),
        parent_session_id: None,
        title: title.into(),
        title_source: Some(TitleSource::Default),
        last_outcome: None,
        phase: SessionPhase::CompletedSuccess,
        session_ended: false,
        has_background_work: false,
        workflow_activity: None,
        pending_interaction: None,
        pending_interaction_summary: None,
        goal_status: None,
        last_activity_at: 10i64.into(),
        last_assistant_preview: None,
        created_at: 1i64.into(),
    }
}
fn kind(f: &Value) -> String {
    f["payload"]["kind"].as_str().unwrap_or("?").to_string()
}

async fn start_idx() -> T {
    start_cfg(|cfg| {
        cfg.index_provider = Some(Arc::new(|w: &str| (w == "w1").then(|| vec![summary("a", "Alpha")])));
    })
    .await
}

#[tokio::test]
async fn index_snapshot_then_delta_then_resync_and_unsubscribe() {
    let mut t = start_idx().await;
    let r = t.call("v4/conversation/subscribe", json!({"topic": "sessions-index/w1"})).await.unwrap();
    let ack = r["ack"].clone();
    assert_eq!(ack["mode"], "snapshot");
    let f = t.frames(1).await;
    assert_eq!(f[0]["topic"], "sessions-index/w1");
    assert_eq!(kind(&f[0]), "snapshot");
    assert_eq!(f[0]["payload"]["snapshot"]["sessions"][0]["sessionId"], "a");
    assert_eq!(f[0]["payload"]["snapshot"]["workspaceId"], "w1");

    // live delta: a new session is upserted, then session a is removed
    t.hub.publish_index("w1", |p| p.merge_missing_stored_summaries(vec![summary("b", "Beta")])).unwrap();
    let f = t.frames(2).await;
    assert_eq!(kind(&f[1]), "deltas");
    assert_eq!(f[1]["payload"]["deltas"][0]["op"], "session.upserted");
    assert_eq!(f[1]["payload"]["deltas"][0]["session"]["sessionId"], "b");
    t.hub.publish_index("w1", |p| p.remove_session("a")).unwrap();
    let f = t.frames(3).await;
    assert_eq!(f[2]["payload"]["deltas"][0], json!({"op": "session.removed", "sessionId": "a"}));

    // resync with base=null forces a snapshot (a is gone, b stays)
    let r = t.call("v4/conversation/resync", json!({"subscriptionId": ack["subscriptionId"], "base": null})).await.unwrap();
    assert_eq!(r["ack"]["mode"], "snapshot");
    let f = t.frames(4).await;
    assert_eq!(kind(&f[3]), "snapshot");
    let ids: Vec<&str> = f[3]["payload"]["snapshot"]["sessions"].as_array().unwrap().iter().map(|s| s["sessionId"].as_str().unwrap()).collect();
    assert_eq!(ids, ["b"]);

    // resync from the current base resumes with an empty recovery frame
    let seq = t.hub.with_index("w1", |p| p.seq()).unwrap();
    let epoch = t.hub.with_index("w1", |p| p.log_epoch.clone()).unwrap();
    let r = t.call("v4/conversation/resync", json!({"subscriptionId": ack["subscriptionId"], "base": {"logEpoch": epoch, "seq": seq}})).await.unwrap();
    assert_eq!(r["ack"]["mode"], "resume");
    let f = t.frames(5).await;
    assert_eq!(f[4]["payload"]["deltas"], json!([]));

    // unsubscribe: no more frames
    t.call("v4/conversation/unsubscribe", json!({"topic": "sessions-index/w1", "subscriptionId": ack["subscriptionId"]})).await.unwrap();
    t.hub.publish_index("w1", |p| p.merge_missing_stored_summaries(vec![summary("c", "Gamma")])).unwrap();
    assert_eq!(t.quiet(300).await, 0);
    // unknown subscription is refused
    let e = t.call("v4/conversation/resync", json!({"subscriptionId": ack["subscriptionId"], "base": null})).await.unwrap_err();
    assert_eq!(e.0, "fault.subscription.notOwned");
}

#[tokio::test]
async fn index_resume_with_base_and_unknown_workspace() {
    let mut t = start_idx().await;
    let r = t.call("v4/conversation/subscribe", json!({"topic": "sessions-index/w1"})).await.unwrap();
    t.frames(1).await;
    let epoch = r["ack"]["logEpoch"].clone();
    t.hub.publish_index("w1", |p| p.merge_missing_stored_summaries(vec![summary("b", "Beta")])).unwrap();
    t.frames(2).await;
    // a second subscribe on the same connection with base seq 0 resumes with the missing delta
    let r2 = t.call("v4/conversation/subscribe", json!({"topic": "sessions-index/w1", "base": {"logEpoch": epoch, "seq": 0}})).await.unwrap();
    assert_eq!(r2["ack"]["mode"], "resume");
    let f = t.frames(3).await;
    assert_eq!(kind(&f[2]), "deltas");
    assert_eq!(f[2]["payload"]["deltas"][0]["session"]["sessionId"], "b");
    // unknown workspace
    let e = t.call("v4/conversation/subscribe", json!({"topic": "sessions-index/nope"})).await.unwrap_err();
    assert_eq!(e.0, "fault.subscribe.resumeFailed");
    // conversation topics still work next to it
    let r = t.call("v4/conversation/subscribe", json!({"topic": "conversation/zz"})).await.unwrap();
    assert!(r["ack"]["subscriptionId"].is_string());
}
