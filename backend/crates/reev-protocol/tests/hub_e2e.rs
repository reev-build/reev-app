#![cfg(feature = "ws")]
//! End-to-end tests of the REAL hub handlers over a loopback WebSocket, strict TS shapes.
use futures_util::{SinkExt, StreamExt};
use reev_protocol::assembler::{reassemble_topic_wire_frames, Reassembled};
use reev_protocol::binary::base64_encode;
use reev_protocol::frame::{is_valid_conversation_frame, Delta, Row};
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

async fn start(roots: Vec<std::path::PathBuf>) -> T {
    start_cfg(|cfg| cfg.allowed_roots = roots).await
}

async fn start_cfg(f: impl FnOnce(&mut HubConfig)) -> T {
    start_cfg_with(f, true).await
}

/// Same, but `handshake: false` leaves the connection unready, so a test can ask what a query does
/// before v4/hello and v4/initialize have run.
async fn start_cfg_with(f: impl FnOnce(&mut HubConfig), handshake: bool) -> T {
    let (l, addr) = bind_loopback().await.unwrap();
    let server = ServerConfig {
        token: Arc::new(TOKEN.into()),
        allowed_origins: vec![],
        allow_missing_origin: true,
        allowed_hosts: vec![format!("127.0.0.1:{}", addr.port())],
        host_caps: HelloMessage::mobile_default_capabilities(),
        auth_rate: None,
    };
    let mut cfg = HubConfig::new(server);
    cfg.provider =
        Arc::new(|id: &str| (id == "s1").then(|| reev_protocol::publisher::SessionSeed::empty(id)));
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
    if handshake {
        t.handshake().await;
    }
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
            if let Reassembled::Complete { frame, .. } = reassemble_topic_wire_frames(&pending, &|v| is_valid_conversation_frame(v), None) {
                out.push(frame);
                pending.clear();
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

fn sub(topic: &str) -> Value {
    json!({"topic": topic})
}
fn row(id: u64, text: &str) -> Row {
    serde_json::from_value(
        json!({"rowId": id, "entityId": format!("e{id}"), "kind": "assistantText", "text": text}),
    )
    .unwrap()
}
fn kind(f: &Value) -> String {
    f["payload"]["kind"].as_str().unwrap_or("?").to_string()
}

#[tokio::test]
async fn subscribe_acks_before_snapshot_then_streams_online_deltas() {
    let mut t = start(vec![]).await;
    let r = t
        .call("v4/conversation/subscribe", sub("conversation/s1"))
        .await
        .unwrap();
    assert!(
        r["ack"]["subscriptionId"].is_string() && r["ack"]["logEpoch"].is_string(),
        "{r}"
    );
    assert!(
        r.get("subscriptionId").is_none(),
        "strict shape: nested ack only"
    );
    assert!(t.events.is_empty(), "no frame may precede the ACK");
    let f = t.frames(1).await;
    assert_eq!(kind(&f[0]), "snapshot", "{}", f[0]);
    t.hub
        .publish(
            "s1",
            vec![Delta::RowAppended {
                row: row(1, "hello"),
            }],
        )
        .unwrap();
    let f = t.frames(2).await;
    assert_eq!(kind(&f[1]), "deltas");
}

#[tokio::test]
async fn resync_resume_and_snapshot_and_unsubscribe() {
    let mut t = start(vec![]).await;
    let r = t
        .call("v4/conversation/subscribe", sub("conversation/s1"))
        .await
        .unwrap();
    let ack = r["ack"].clone();
    t.frames(1).await;
    // resume with current base: ACK + empty recovery frame
    let base = json!({"logEpoch": ack["logEpoch"], "seq": ack["seq"].as_u64().or(ack["resumeSeq"].as_u64()).unwrap_or(0)});
    let _ = base;
    let r = t
        .call(
            "v4/conversation/resync",
            json!({"subscriptionId": ack["subscriptionId"], "base": null}),
        )
        .await
        .unwrap();
    assert!(r["ack"].is_object());
    let f = t.frames(2).await;
    assert_eq!(kind(&f[1]), "snapshot", "base=null forces snapshot");
    // missing base is invalid in strict mode
    let e = t
        .call(
            "v4/conversation/resync",
            json!({"subscriptionId": ack["subscriptionId"]}),
        )
        .await
        .unwrap_err();
    assert_eq!(e.0, "proto.invalidPayload");
    // unknown keys rejected
    let e = t
        .call(
            "v4/conversation/subscribe",
            json!({"topic": "conversation/s1", "forceSnapshot": true}),
        )
        .await
        .unwrap_err();
    assert_eq!(e.0, "proto.invalidPayload");
    // unsubscribe stops frames
    let sid = r["ack"]["subscriptionId"].clone();
    assert_eq!(
        t.call(
            "v4/conversation/unsubscribe",
            json!({"topic": "conversation/s1", "subscriptionId": sid})
        )
        .await
        .unwrap(),
        json!({})
    );
    let n = t.events.len();
    t.hub
        .publish(
            "s1",
            vec![Delta::RowAppended {
                row: row(1, "late"),
            }],
        )
        .unwrap();
    assert_eq!(t.quiet(300).await, 0, "no frames after unsubscribe");
    assert_eq!(t.events.len(), n);
    // resync of a dead subscription is not owned
    let e = t
        .call(
            "v4/conversation/resync",
            json!({"subscriptionId": sid, "base": null}),
        )
        .await
        .unwrap_err();
    assert_eq!(e.0, "fault.subscription.notOwned");
}

#[tokio::test]
async fn rows_range_shape() {
    let mut t = start(vec![]).await;
    for i in 1..=5 {
        t.hub
            .publish("s1", vec![Delta::RowAppended { row: row(i, "r") }])
            .unwrap();
    }
    let r = t
        .call(
            "v4/conversation/rowsRange",
            json!({"sessionId": "s1", "beforeRowId": 4, "limit": 2}),
        )
        .await
        .unwrap();
    let ids: Vec<u64> = r["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["rowId"].as_u64().unwrap())
        .collect();
    assert_eq!(ids, [2, 3]);
    assert_eq!(r["hasMore"], true);
    for k in ["atSeq", "atRevision", "atLogEpoch"] {
        assert!(!r[k].is_null(), "{k}");
    }
}

fn envelope(id: &str, ty: &str, payload: Value, extra: Value) -> Value {
    let mut v = json!({"commandId": id, "clientId": "c1", "sessionId": "s1", "type": ty, "payload": payload, "issuedAt": 1});
    for (k, x) in extra.as_object().unwrap() {
        v[k] = x.clone();
    }
    v
}

#[tokio::test]
async fn command_accept_duplicate_stale_and_query() {
    let mut t = start(vec![]).await;
    t.call("v4/conversation/subscribe", sub("conversation/s1"))
        .await
        .unwrap();
    t.frames(1).await;
    let c = envelope("cmd-1", "sendText", json!({"text": "hi"}), json!({}));
    let a = t.call("v4/command", c.clone()).await.unwrap();
    assert_eq!(a["status"], "accepted", "{a}");
    let f = t.frames(2).await;
    assert_eq!(kind(&f[1]), "deltas", "accepted sendText appends rows");
    let a = t.call("v4/command", c).await.unwrap();
    assert_eq!(a["status"], "duplicate");
    let a = t
        .call(
            "v4/command",
            envelope(
                "cmd-2",
                "deleteQueueItem",
                json!({}),
                json!({"baseRevision": 999}),
            ),
        )
        .await
        .unwrap();
    assert_eq!(a["status"], "stale");
    assert_eq!(a["reasonCode"], "proto.staleRevision");
    let a = t
        .call(
            "v4/command",
            envelope(
                "cmd-3",
                "sendText",
                json!({"text": "x"}),
                json!({"sessionId": "nope"}),
            ),
        )
        .await
        .unwrap();
    assert_eq!(a["reasonCode"], "proto.sessionNotFound", "{a}");
    let q = t.call("v4/commands/query", json!({"commands": [{"sessionId": "s1", "commandId": "cmd-1"}, {"sessionId": "s1", "commandId": "zzz"}]})).await.unwrap();
    assert_eq!(q["results"][0]["result"]["status"], "accepted");
    assert_eq!(q["results"][1]["result"], "unknown");
    let e = t
        .call("v4/command", json!({"commandId": "c", "bogus": 1}))
        .await;
    assert!(e.is_err() || e.unwrap()["status"] == "rejected");
}

// createSession carries attachment refs under firstInput (v4 attachment-ref.ts). An unknown ref must
// reject the create: a session opened with a first input that silently lost its file is a wrong turn the
// user cannot see. sendText keeps the original's drop.
#[tokio::test]
async fn create_session_rejects_an_unknown_attachment_ref() {
    let mut t = start(vec![]).await;
    let e = t
        .call(
            "v4/command",
            envelope(
                "cmd-att",
                "createSession",
                json!({"workspaceId": "/w", "firstInput": {"text": "hi", "attachments": [
                    {"ref": "u-unknown", "fileName": "a.txt", "mime": "text/plain", "bytes": 1}]}}),
                json!({"sessionId": null}),
            ),
        )
        .await;
    let (code, msg) = e.expect_err("an unknown attachment ref must reject the create");
    assert_eq!(code, "proto.invalidPayload");
    assert!(msg.contains("attachment ref not found: u-unknown"), "{msg}");
}

#[tokio::test]
async fn ui_owned_slash_command_returns_client_action() {
    let mut t = start_cfg(|cfg| {
        cfg.executor = Arc::new(reev_protocol::engine_executor::EngineExecutor {
            services: cfg.services.clone(),
            bridge: std::sync::Mutex::new(None),
        });
    })
    .await;
    t.call("v4/conversation/subscribe", sub("conversation/s1"))
        .await
        .unwrap();
    t.frames(1).await;
    let c = envelope("cmd-r1", "sendText", json!({"text": "/review src/auth"}), json!({}));
    let a = t.call("v4/command", c).await.unwrap();
    assert_eq!(a["status"], "accepted", "{a}");
    assert_eq!(a["result"]["type"], "clientAction", "{a}");
    assert_eq!(
        a["result"]["action"],
        json!({"type": "openReview", "sessionId": "s1", "focus": "src/auth"})
    );
    // UI-owned commands never reach the engine: no turn, no deltas.
    let a = t
        .call("v4/command", envelope("cmd-r2", "sendText", json!({"text": "/model"}), json!({})))
        .await
        .unwrap();
    assert_eq!(a["result"]["action"], json!({"type": "openModelPicker", "sessionId": "s1"}));
    // plain text is NOT intercepted (engine unreachable in this harness -> failed, not clientAction)
    let a = t
        .call("v4/command", envelope("cmd-r3", "sendText", json!({"text": "hi"}), json!({})))
        .await
        .unwrap();
    assert_ne!(a["result"]["type"], "clientAction", "{a}");
}

#[tokio::test]
async fn large_frames_are_fragmented_and_reassemble() {
    let mut t = start(vec![]).await;
    t.call("v4/conversation/subscribe", sub("conversation/s1"))
        .await
        .unwrap();
    t.frames(1).await;
    t.hub
        .publish("s1", vec![Delta::RowAppended { row: row(1, "") }])
        .unwrap();
    t.frames(2).await;
    let big = "x".repeat(40_000);
    t.hub
        .ingest(
            "s1",
            vec![Delta::RowDelta {
                row_id: 1,
                path: reev_protocol::frame::StreamPath::Text,
                append: big.clone(),
            }],
            IngestOpts {
                max_physical_frame_bytes: Some(4096),
                ..Default::default()
            },
        )
        .unwrap();
    let f = t.frames(3).await;
    let wire_msgs = t.events.len();
    assert!(
        wire_msgs > 3,
        "expected multiple physical frames, got {wire_msgs}"
    );
    assert!(f[2].to_string().contains(&big[..1000]));
}

fn sha(b: &[u8]) -> String {
    let h: String = Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect();
    format!("sha256:{h}")
}

#[tokio::test]
async fn attachment_upload_roundtrip_resume_and_abort() {
    let mut t = start(vec![]).await;
    let data = b"hello attachment world".to_vec();
    let begin = json!({"connectionId": "c1", "uploadId": "up1", "sessionId": "s1", "fileName": "a.txt", "mime": "text/plain", "totalBytes": data.len(), "totalChunks": 2, "checksum": sha(&data)});
    assert_eq!(
        t.call("v4/attachment/begin", begin.clone()).await.unwrap(),
        json!({"uploadId": "up1", "state": "staging", "nextChunkIndex": 0})
    );
    let ch = |i: u64, d: &[u8]| json!({"connectionId": "c1", "uploadId": "up1", "sessionId": "s1", "chunkIndex": i, "dataBase64": base64_encode(d)});
    assert_eq!(
        t.call("v4/attachment/chunk", ch(0, &data[..10]))
            .await
            .unwrap()["nextChunkIndex"],
        1
    );
    assert_eq!(
        t.call("v4/attachment/begin", begin.clone()).await.unwrap()["nextChunkIndex"],
        1,
        "resume"
    );
    let e = t
        .call("v4/attachment/chunk", ch(5, b"x"))
        .await
        .unwrap_err();
    assert_eq!(e.0, "fault.attachment.chunkOutOfRange");
    t.call("v4/attachment/chunk", ch(1, &data[10..]))
        .await
        .unwrap();
    let c = json!({"connectionId": "c1", "uploadId": "up1", "sessionId": "s1"});
    let r = t.call("v4/attachment/commit", c.clone()).await.unwrap();
    assert!(r["ref"].as_str().unwrap().starts_with("att_"));
    assert_eq!(
        t.call("v4/attachment/commit", c.clone()).await.unwrap(),
        r,
        "idempotent commit"
    );
    // checksum mismatch
    let mut bad = begin.clone();
    bad["uploadId"] = json!("up2");
    bad["checksum"] = json!(sha(b"other"));
    bad["totalChunks"] = json!(1);
    bad["totalBytes"] = json!(10);
    t.call("v4/attachment/begin", bad).await.unwrap();
    let mut c2 = ch(0, &data[..10]);
    c2["uploadId"] = json!("up2");
    t.call("v4/attachment/chunk", c2).await.unwrap();
    let e = t
        .call(
            "v4/attachment/commit",
            json!({"connectionId": "c1", "uploadId": "up2", "sessionId": "s1"}),
        )
        .await
        .unwrap_err();
    assert_eq!(e.0, "fault.attachment.checksumMismatch");
    // abort frees it; unknown keys rejected
    let ab = json!({"connectionId": "c1", "uploadId": "up2", "sessionId": "s1"});
    assert_eq!(t.call("v4/attachment/abort", ab).await.unwrap(), json!({}));
    let e = t
        .call(
            "v4/attachment/commit",
            json!({"connectionId": "c1", "uploadId": "up2", "sessionId": "s1"}),
        )
        .await
        .unwrap_err();
    assert_eq!(e.0, "fault.attachment.uploadNotFound");
    let e = t
        .call(
            "v4/attachment/abort",
            json!({"connectionId": "c1", "uploadId": "up2", "sessionId": "s1", "x": 1}),
        )
        .await
        .unwrap_err();
    assert_eq!(e.0, "proto.invalidPayload");
}

#[tokio::test]
async fn attachment_uploads_are_per_connection_and_dropped_on_close() {
    let mut t = start(vec![]).await;
    let begin = json!({"connectionId": "c1", "uploadId": "up1", "sessionId": "s1", "fileName": "a", "mime": "a/b", "totalBytes": 3, "totalChunks": 1, "checksum": sha(b"abc")});
    t.call("v4/attachment/begin", begin.clone()).await.unwrap();
    let mut other = T {
        hub: t.hub.clone(),
        ws: connect(t.addr).await,
        addr: t.addr,
        id: 0,
        events: vec![],
    };
    other.handshake().await;
    let e = other.call("v4/attachment/chunk", json!({"connectionId": "c2", "uploadId": "up1", "sessionId": "s1", "chunkIndex": 0, "dataBase64": "YWJj"})).await.unwrap_err();
    assert_eq!(
        e.0, "fault.attachment.uploadNotFound",
        "another connection cannot touch it"
    );
    drop(t.ws);
    tokio::time::sleep(Duration::from_millis(300)).await;
    // staging on the closed connection is gone: a fresh begin on the other connection has no conflict and starts at 0
    assert_eq!(
        other.call("v4/attachment/begin", begin).await.unwrap()["nextChunkIndex"],
        0
    );
}

#[tokio::test]
async fn workspace_file_search() {
    let d = std::env::temp_dir().join(format!("reev-hub-fs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("src")).unwrap();
    std::fs::create_dir_all(d.join("node_modules/q")).unwrap();
    std::fs::write(d.join("src/main.rs"), "x").unwrap();
    std::fs::write(d.join("node_modules/q/main.js"), "x").unwrap();
    let mut t = start(vec![d.clone()]).await;
    let root = d.to_string_lossy().to_string();
    let r = t
        .call(
            "reev/workspace/searchFiles",
            json!({"rootPath": root, "query": "main"}),
        )
        .await
        .unwrap();
    let e = r["entries"].as_array().unwrap();
    assert_eq!(e.len(), 1, "{r}");
    assert_eq!(e[0]["name"], "main.rs");
    assert_eq!(e[0]["relativePath"], "src/main.rs");
    assert_eq!(e[0]["type"], "file");
    // TTL cache hides a new file until refresh
    std::fs::write(d.join("src/main2.rs"), "x").unwrap();
    let r = t
        .call(
            "reev/workspace/searchFiles",
            json!({"rootPath": root, "query": "main"}),
        )
        .await
        .unwrap();
    assert_eq!(r["entries"].as_array().unwrap().len(), 1);
    let r = t
        .call(
            "reev/workspace/searchFiles",
            json!({"rootPath": root, "query": "main", "refresh": true}),
        )
        .await
        .unwrap();
    assert_eq!(r["entries"].as_array().unwrap().len(), 2);
    let r = t
        .call(
            "reev/workspace/searchFiles",
            json!({"rootPath": root, "query": "main", "limit": 1}),
        )
        .await
        .unwrap();
    assert_eq!(r["entries"].as_array().unwrap().len(), 1);
    // root outside the allow-list, and strict params
    let e = t
        .call(
            "reev/workspace/searchFiles",
            json!({"rootPath": "/", "query": "main"}),
        )
        .await
        .unwrap_err();
    assert_eq!(e.0, "fault.fs.rootNotAllowed");
    let e = t
        .call(
            "reev/workspace/searchFiles",
            json!({"rootPath": root, "query": "m", "bogus": 1}),
        )
        .await
        .unwrap_err();
    assert_eq!(e.0, "proto.invalidPayload");
    let _ = std::fs::remove_dir_all(&d);
}

#[tokio::test]
async fn workspace_and_project_list() {
    use reev_protocol::hub::{ProjectInfo, ProjectRootInfo, WorkspaceInfo};
    let d = std::env::temp_dir().join(format!("reev-hub-wl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let root = d.to_string_lossy().to_string();
    let mut t = start_cfg(|cfg| {
        cfg.workspaces = vec![
            WorkspaceInfo {
                workspace_path: "/work/demo".into(),
                workspace_identity: None,
                label: Some("demo".into()),
            },
            WorkspaceInfo {
                workspace_path: "/work/plain".into(),
                workspace_identity: None,
                label: None,
            },
            WorkspaceInfo {
                workspace_path: "/work/id".into(),
                workspace_identity: Some("local:box:/work/id".into()),
                label: None,
            },
        ];
        cfg.projects = vec![ProjectInfo {
            id: "p1".into(),
            host_id: "local".into(),
            name: "Demo".into(),
            roots: vec![ProjectRootInfo {
                root_path: "/work/demo".into(),
                position: 0,
                is_primary: true,
            }],
            pinned: true,
        }];
        // matched by identity, not only by path
        cfg.active_workspace = Some("local:box:/work/id".into());
    })
    .await;

    let r = t.call("reev/workspace/list", json!({})).await.unwrap();
    let ws = r["workspaces"].as_array().unwrap();
    assert_eq!(ws.len(), 3, "{r}");
    assert_eq!(
        ws[0],
        json!({"workspacePath": "/work/demo", "label": "demo", "kind": "local", "connectionState": "online"})
    );
    // label falls back to the directory name; workspaceIdentity omitted when absent
    assert_eq!(ws[1]["label"], "plain");
    assert_eq!(ws[1].get("workspaceIdentity"), None);
    assert_eq!(ws[2]["workspaceIdentity"], "local:box:/work/id");
    // active key = identity.trim() || path, matched from the configured identity
    assert_eq!(r["activeWorkspaceKey"], "local:box:/work/id");

    let r = t.call("reev/project/list", json!({})).await.unwrap();
    assert_eq!(
        r["projects"],
        json!([{"id": "p1", "hostId": "local", "name": "Demo",
            "roots": [{"rootPath": "/work/demo", "position": 0, "isPrimary": true}], "pinned": true}])
    );

    // no configured workspaces: one default from the first allowed root, active by default
    let root2 = root.clone();
    let mut t2 =
        start_cfg(move |cfg| cfg.allowed_roots = vec![std::path::PathBuf::from(&root2)]).await;
    let r = t2.call("reev/workspace/list", json!({})).await.unwrap();
    let ws = r["workspaces"].as_array().unwrap();
    assert_eq!(ws.len(), 1, "{r}");
    assert_eq!(ws[0]["workspacePath"], root);
    assert_eq!(ws[0]["kind"], "local");
    assert_eq!(r["activeWorkspaceKey"], root);
    let r = t2.call("reev/project/list", json!({})).await.unwrap();
    assert_eq!(r["projects"].as_array().unwrap().len(), 0);

    // strict params: unknown keys and non-object params are rejected
    let e = t2
        .call("reev/workspace/list", json!({"bogus": 1}))
        .await
        .unwrap_err();
    assert_eq!(e.0, "proto.invalidPayload");
    let e = t2.call("reev/project/list", json!([])).await.unwrap_err();
    assert_eq!(e.0, "proto.invalidPayload");
    let _ = std::fs::remove_dir_all(&d);
}

#[tokio::test]
async fn resume_with_base_equal_to_current_sends_no_frame() {
    let mut t = start(vec![]).await;
    t.hub
        .publish("s1", vec![Delta::RowAppended { row: row(1, "a") }])
        .unwrap();
    let r = t
        .call("v4/conversation/subscribe", sub("conversation/s1"))
        .await
        .unwrap();
    let f = t.frames(1).await;
    assert_eq!(kind(&f[0]), "snapshot");
    let seq = f[0]["payload"]["snapshot"]["seq"]
        .as_u64()
        .or(f[0]["payload"]["seq"].as_u64())
        .unwrap_or_else(|| panic!("no seq in {}", f[0]));
    let n = t.events.len();
    let r2 = t.call("v4/conversation/subscribe", json!({"topic": "conversation/s1", "base": {"logEpoch": r["ack"]["logEpoch"], "seq": seq}})).await.unwrap();
    assert_eq!(r2["ack"]["mode"], "resume", "{r2}");
    assert_eq!(
        t.quiet(400).await,
        0,
        "resume at current seq sends no frame"
    );
    assert_eq!(t.events.len(), n);
    // and the resumed subscription still receives online deltas
    t.hub
        .publish("s1", vec![Delta::RowAppended { row: row(2, "b") }])
        .unwrap();
    let f = t.frames(2).await;
    assert_eq!(kind(&f[1]), "deltas");
}

#[tokio::test]
async fn host_service_session_roundtrip_over_ws() {
    let mut t = start(vec![]).await;
    let r = t
        .call(
            "host/zcode-session/createSession",
            json!({"workspacePath": "/w", "mode": "plan"}),
        )
        .await
        .unwrap();
    assert_eq!(r["session"]["mode"], "plan");
    let l = t
        .call(
            "host/zcode-session/listSessions",
            json!({"workspacePath": "/w"}),
        )
        .await
        .unwrap();
    assert_eq!(l.as_array().unwrap().len(), 1);
    let e = t
        .call(
            "host/zcode-session/readSession",
            json!({"workspacePath": "/w", "sessionId": "nope"}),
        )
        .await
        .unwrap_err();
    assert_eq!(e.0, "fault.session.notFound");
}

async fn wait_host_event(t: &mut T, channel: &str, event: &str, secs: u64) -> Option<Value> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(secs);
    loop {
        if let Some(i) = t.events.iter().position(|e| {
            e["event"] == "host/event"
                && e["payload"]["channel"] == channel
                && e["payload"]["event"] == event
        }) {
            return Some(t.events.remove(i)["payload"]["data"].clone());
        }
        if tokio::time::Instant::now() > deadline {
            return None;
        }
        // ping keeps the loop pumping events into t.events
        let _ = t.call("v4/ping", json!({})).await;
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn watcher_events_are_pushed_only_to_subscribers() {
    let dir = std::env::temp_dir().join(format!("reev-push-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut t = start(vec![]).await;
    let r = t
        .call("host/_subscribe", json!({"channels": ["file-watcher"]}))
        .await
        .unwrap();
    assert_eq!(r["channels"], json!(["file-watcher"]));
    let w = t
        .call("host/file-watcher/watch", json!({"path": dir.to_string_lossy()}))
        .await
        .unwrap();
    std::fs::write(dir.join("a.txt"), "x").unwrap();
    let d = wait_host_event(&mut t, "file-watcher", "events", 5)
        .await
        .expect("pushed events");
    assert_eq!(d["id"], w["id"]);
    assert!(d["events"].as_array().unwrap().iter().any(|e| e["path"].as_str().unwrap().ends_with("a.txt")));
    // after unsubscribe nothing more arrives
    t.call("host/_unsubscribe", json!({"channels": ["file-watcher"]}))
        .await
        .unwrap();
    std::fs::write(dir.join("b.txt"), "y").unwrap();
    assert!(wait_host_event(&mut t, "file-watcher", "events", 1).await.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn terminal_output_and_exit_are_pushed() {
    let mut t = start(vec![]).await;
    t.call("host/_subscribe", json!({"channels": ["terminal"]}))
        .await
        .unwrap();
    let c = t
        .call("host/terminal/create", json!({"cols": 80, "rows": 24}))
        .await
        .unwrap();
    let id = c["id"].clone();
    // Terminal-gaps contract: output pushes only after subscribe, as base64 frames.
    t.call("host/terminal/subscribe", json!({"id": id, "fromOffset": 0}))
        .await
        .unwrap();
    t.call("host/terminal/write", json!({"id": id, "data": "echo pushed-$((20+22)); exit 3\n"}))
        .await
        .unwrap();
    use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
    let mut seen = String::new();
    let mut exit = None;
    for _ in 0..100 {
        if let Some(d) = wait_host_event(&mut t, "terminal", "data", 1).await {
            seen.push_str(&String::from_utf8_lossy(
                &B64.decode(d["data"].as_str().unwrap()).unwrap(),
            ));
        }
        if let Some(e) = wait_host_event(&mut t, "terminal", "exit", 0).await {
            exit = Some(e);
        }
        if seen.contains("pushed-42") && exit.is_some() {
            break;
        }
    }
    assert!(seen.contains("pushed-42"), "got {seen:?}");
    assert_eq!(exit.unwrap()["exitCode"], 3);
}

#[tokio::test]
async fn terminal_streams_with_channel_subscribe_only_the_dart_flow() {
    // The Dart shell's exact call sequence: host/_subscribe {channels:['terminal']} BEFORE create,
    // then create/write/read — no host/terminal/subscribe at all. Regression: live data frames were
    // gated on a per-terminal subscribe the shell never sends, so the terminal stayed blank.
    let mut t = start(vec![]).await;
    t.call("host/_subscribe", json!({"channels": ["terminal"]}))
        .await
        .unwrap();
    let c = t
        .call("host/terminal/create", json!({"cols": 80, "rows": 24}))
        .await
        .unwrap();
    let id = c["id"].clone();
    t.call("host/terminal/write", json!({"id": id, "data": "echo dart-sees-$((6*7))\n"}))
        .await
        .unwrap();
    use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
    let mut seen = String::new();
    for _ in 0..100 {
        if let Some(d) = wait_host_event(&mut t, "terminal", "data", 1).await {
            if d["id"] == id {
                seen.push_str(&String::from_utf8_lossy(
                    &B64.decode(d["data"].as_str().unwrap()).unwrap(),
                ));
            }
        }
        if seen.contains("dart-sees-42") {
            break;
        }
    }
    assert!(seen.contains("dart-sees-42"), "got {seen:?}");
    // the read fallback carries the same output
    let r = t.call("host/terminal/read", json!({"id": id})).await.unwrap();
    let text = String::from_utf8_lossy(&B64.decode(r["data"].as_str().unwrap()).unwrap()).to_string();
    assert!(text.contains("dart-sees-42"), "{text}");
    t.call("host/terminal/dispose", json!({"id": id})).await.unwrap();
}

#[test]
fn session_service_forwards_to_a_live_cli_process() {
    use reev_protocol::cli_bridge::{CliClient, SpawnOptions};
    use reev_protocol::services::{ServiceRegistry, ZCodeSessionService};
    use std::sync::Arc;
    // Fake CLI: replies to every request with {method, params} so the mapping is observable.
    let script = "import sys,json\nfor l in sys.stdin.buffer:\n m=json.loads(l)\n if 'id' in m and 'method' in m: print(json.dumps({'id':m['id'],'result':{'method':m['method'],'params':m.get('params')}}),flush=True)\n";
    let Ok(cli) = CliClient::spawn(SpawnOptions::new("python3", &["-u", "-c", script])) else { return };
    let mut reg = ServiceRegistry::with_defaults();
    reg.register(Arc::new(ZCodeSessionService::with_backend(cli)));
    let r = reg
        .dispatch("host/zcode-session/createSession", json!({"workspacePath": "/w"}))
        .unwrap()
        .unwrap();
    assert_eq!(r["method"], "session/create");
    assert_eq!(r["params"]["workspacePath"], "/w");
    let r = reg.dispatch("host/zcode-session/setMode", json!({"sessionId": "s", "mode": "plan"})).unwrap().unwrap();
    assert_eq!(r["method"], "session/setMode");
    // commands without a CLI mapping still use the local implementation
    let r = reg.dispatch("host/zcode-session/getWorkspaceRuntimeIdentity", json!({"workspacePath": "/w"})).unwrap().unwrap();
    assert_eq!(r["workspaceKey"], "/w");
}

#[tokio::test]
async fn server_keepalive_closes_silent_link_and_keeps_live_one() {
    use std::time::Duration;
    // fast timers: ping every 100 ms, close after 400 ms of silence
    let mut live = start_cfg(|c| {
        c.keepalive_ping_ms = 100;
        c.pong_timeout_ms = 400;
    })
    .await;
    // a client that keeps reading answers pings (tungstenite auto-pong): stays open past the timeout
    let mut pings = 0;
    let end = tokio::time::Instant::now() + Duration::from_millis(1000);
    while let Ok(Some(Ok(m))) = tokio::time::timeout_at(end, live.ws.next()).await {
        pings += matches!(m, Ws::Ping(_)) as u32;
    }
    assert!(pings >= 5, "server pinged the live link: {pings}");
    assert!(live.call("reev/workspace/list", json!({})).await.is_ok(), "live link still answers");
    // a silent client (never reads, so never pongs) is closed by the server
    let mut silent = connect(live.addr).await;
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let end = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            match silent.next().await {
                None | Some(Err(_)) | Some(Ok(Ws::Close(_))) => break true,
                Some(Ok(_)) => continue,
            }
        }
    })
    .await;
    assert_eq!(end, Ok(true), "silent connection closed by the server");
}

async fn next_compressed(ws: &mut Conn, dec: &mut reev_protocol::bandwidth::StreamDecoder) -> Value {
    loop {
        match tokio::time::timeout(Duration::from_secs(5), ws.next()).await.expect("timeout").unwrap().unwrap() {
            Ws::Binary(b) => return serde_json::from_slice::<Value>(&dec.decode(&b).unwrap()).unwrap(),
            Ws::Text(t) => panic!("text after compression was negotiated: {t}"),
            _ => {}
        }
    }
}

#[tokio::test]
async fn lazy_rows_and_deflate_stream_are_opt_in_and_range_fetchable() {
    use reev_protocol::bandwidth::{dict_bytes, StreamDecoder};
    let mut t = start(vec![]).await;
    // a client that did not negotiate gets plain text frames with the whole output
    let big = "line of tool output\n".repeat(2000);
    let tool = |id: u64| -> Row {
        serde_json::from_value(json!({"rowId": id, "entityId": format!("e{id}"), "kind": "toolCall", "toolName": "Bash",
            "toolCallId": format!("c{id}"), "status": "complete", "inputText": "{}", "output": {"text": big}}))
        .unwrap()
    };
    t.call("v4/conversation/subscribe", sub("conversation/s1")).await.unwrap();
    t.frames(1).await;
    t.hub.publish("s1", vec![Delta::RowAppended { row: tool(1) }]).unwrap();
    let f = t.frames(2).await;
    assert!(f.iter().any(|x| x.to_string().contains("line of tool output")), "plain client sees full output");
    // negotiate: lazy rows + compression; the ack itself is still text
    let r = t.call("reev/bandwidth/negotiate", json!({"lazyRows": true, "compression": "deflate-stream"})).await.unwrap();
    assert_eq!((r["lazyRows"].clone(), r["compression"].clone()), (json!(true), json!("deflate-stream")));
    t.hub.publish("s1", vec![Delta::RowAppended { row: tool(2) }]).unwrap();
    let mut dec = StreamDecoder::new(dict_bytes());
    let frame = next_compressed(&mut t.ws, &mut dec).await;
    let s = frame.to_string();
    assert!(s.contains("\"elided\":true"), "row output elided: {}", &s[..s.len().min(300)]);
    assert!(s.len() < 4000, "frame is small: {}", s.len());
    let id = s.split("\"id\":\"").nth(1).unwrap().split('"').next().unwrap().to_string();
    // range fetch (response comes back compressed on the same stream)
    t.id += 1;
    let rid = t.id;
    t.ws.send(Ws::text(json!({"id": rid, "method": "reev/blob/range", "params": {"id": id, "offset": 20, "length": 40}}).to_string())).await.unwrap();
    let resp = next_compressed(&mut t.ws, &mut dec).await;
    assert_eq!(resp["id"], rid);
    assert_eq!(resp["result"]["text"], big[20..60]);
    assert_eq!(resp["result"]["totalBytes"], big.len());
}

struct SchedulerProbe;
impl reev_protocol::services::Service for SchedulerProbe {
    fn channel(&self) -> &'static str {
        "scheduler"
    }
    fn commands(&self) -> &'static [&'static str] {
        &["save", "list"]
    }
    fn call(&self, c: &str, p: Value) -> reev_protocol::services::SvcResult {
        Ok(json!({"command": c, "params": p}))
    }
}

#[tokio::test]
async fn ws_stamps_user_source_on_scheduler_mutations() {
    let mut t = start_cfg(|c| c.services.register(Arc::new(SchedulerProbe))).await;
    // a client claiming to be the agent (or anything else) is still stamped as the user
    let r = t.call("host/scheduler/save", json!({"automation": {}, "source": "agent"})).await.unwrap();
    assert_eq!(r["params"]["source"], "user");
    let r = t.call("host/scheduler/save", json!({"automation": {}})).await.unwrap();
    assert_eq!(r["params"]["source"], "user");
    // read-only commands are passed through untouched
    let r = t.call("host/scheduler/list", json!({"source": "agent"})).await.unwrap();
    assert_eq!(r["params"]["source"], "agent");
}

#[tokio::test]
async fn ws_stamps_user_source_on_subagent_runs_mutations() {
    // ext d23: the same WS-level user stamping must cover the subagent-runs mutating commands;
    // a client-supplied source is overwritten, a missing one counts as non-user upstream.
    let mut t = start_cfg(|c| c.services.register(Arc::new(SubagentRunsProbe))).await;
    for m in ["host/subagent-runs/stop", "host/subagent-runs/compact", "host/subagent-runs/handoff", "host/subagent-runs/policySet", "host/subagent-runs/thresholdSet"] {
        let r = t.call(m, json!({"runId": "r1", "source": "agent"})).await.unwrap();
        assert_eq!(r["params"]["source"], "user", "{m} stamped");
    }
    // read-only subagent-runs commands keep whatever the client sent
    let r = t.call("host/subagent-runs/list", json!({"source": "agent"})).await.unwrap();
    assert_eq!(r["params"]["source"], "agent");
}

struct SubagentRunsProbe;
impl reev_protocol::services::Service for SubagentRunsProbe {
    fn channel(&self) -> &'static str { "subagent-runs" }
    fn commands(&self) -> &'static [&'static str] {
        &["stop", "compact", "handoff", "policySet", "thresholdSet", "list"]
    }
    fn call(&self, c: &str, p: Value) -> reev_protocol::services::SvcResult {
        Ok(json!({"command": c, "params": p}))
    }
}

#[tokio::test]
async fn conversation_attachment_read_stat_and_file_changes_queries() {
    use reev_protocol::frame::{Row, RowKind};
    let data = b"hello attachment world".to_vec();
    let rf = format!("att_{}_1", &sha(&data)[7..23]);
    let rf2 = rf.clone();
    let mut t = start_cfg(move |c| {
        let rf = rf2.clone();
        c.provider = Arc::new(move |id: &str| {
            let mut seed = reev_protocol::publisher::SessionSeed::empty(id);
            let mut rest = serde_json::Map::new();
            rest.insert("text".into(), json!("hi"));
            rest.insert("attachments".into(), json!([{"ref": rf, "mime": "text/plain"}]));
            seed.rows.push(Row { row_id: 1, entity_id: Some("e1".into()), kind: RowKind::UserInput, rest });
            Some(seed)
        });
        c.file_changes = Some(Arc::new(|_sid, row| Ok(json!({"files": 0, "additions": 0, "deletions": 0, "items": [], "row": row.row_id}))));
    })
    .await;
    let begin = json!({"connectionId": "c1", "uploadId": "up1", "sessionId": "s1", "fileName": "a.txt", "mime": "text/plain", "totalBytes": data.len(), "totalChunks": 1, "checksum": sha(&data)});
    t.call("v4/attachment/begin", begin).await.unwrap();
    t.call("v4/attachment/chunk", json!({"connectionId": "c1", "uploadId": "up1", "sessionId": "s1", "chunkIndex": 0, "dataBase64": base64_encode(&data)})).await.unwrap();
    let r = t.call("v4/attachment/commit", json!({"connectionId": "c1", "uploadId": "up1", "sessionId": "s1"})).await.unwrap();
    assert_eq!(r["ref"], rf);
    let tgt = json!({"rowId": 1, "entityId": "e1"});
    let q = |off: u64, lim: u64| json!({"sessionId": "s1", "ref": rf, "target": tgt, "attachmentIndex": 0, "offset": off, "limit": lim});
    let s = t.call("v4/conversation/attachmentStat", json!({"sessionId": "s1", "ref": rf, "target": tgt, "attachmentIndex": 0})).await.unwrap();
    assert_eq!(s, json!({"mediaType": "text/plain", "totalBytes": 22}));
    let a = t.call("v4/conversation/attachmentRead", q(0, 10)).await.unwrap();
    assert_eq!(a["nextOffset"], 10);
    assert_eq!(a["totalBytes"], 22);
    let b = t.call("v4/conversation/attachmentRead", q(10, 100)).await.unwrap();
    assert!(b["nextOffset"].is_null());
    // a ref the row does not carry, and a non-user row target, are refused
    let mut bad = q(0, 10);
    bad["ref"] = json!("att_other_9");
    assert_eq!(t.call("v4/conversation/attachmentRead", bad).await.unwrap_err().0, "fault.attachment.shareReadNotAuthorized");
    let mut bad = q(0, 10);
    bad["target"] = json!({"rowId": 1, "entityId": "nope"});
    assert_eq!(t.call("v4/conversation/attachmentRead", bad).await.unwrap_err().0, "fault.attachment.shareReadNotAuthorized");
    assert_eq!(t.call("v4/conversation/attachmentRead", q(99, 10)).await.unwrap_err().0, "fault.attachment.previewRangeInvalid");
    // fileChanges: stale guards, then the host source
    let fc = |rev: u64, ep: &str| json!({"sessionId": "s1", "target": tgt, "baseRevision": rev, "baseLogEpoch": ep});
    assert_eq!(t.call("v4/conversation/fileChanges", fc(999, "x")).await.unwrap_err().0, "proto.staleLogEpoch");
}

async fn redeem_http(addr: std::net::SocketAddr, body: &str) -> (u16, Value) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
    let req = format!(
        "POST /api/v1/pair/redeem HTTP/1.1\r\nhost: {addr}\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).await.unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).await.unwrap();
    let status: u16 = out.split(' ').nth(1).unwrap().parse().unwrap();
    let body = out.split("\r\n\r\n").nth(1).unwrap_or("{}");
    (status, serde_json::from_str(body).unwrap_or(Value::Null))
}

async fn connect_with(addr: std::net::SocketAddr, auth: Option<&str>, origin: Option<&str>) -> Result<Conn, ()> {
    let mut req = format!("ws://{addr}/ws").into_client_request().unwrap();
    if let Some(a) = auth {
        req.headers_mut().insert("authorization", format!("Bearer {a}").parse().unwrap());
    }
    if let Some(o) = origin {
        req.headers_mut().insert("origin", o.parse().unwrap());
    }
    tokio_tungstenite::connect_async(req).await.map(|c| c.0).map_err(|_| ())
}

#[tokio::test]
async fn upgrade_checks_token_origin_and_host() {
    let t = start(vec![]).await;
    assert!(connect_with(t.addr, None, None).await.is_err(), "no token");
    assert!(connect_with(t.addr, Some("nope"), None).await.is_err(), "wrong token");
    assert!(connect_with(t.addr, Some(TOKEN), Some("http://evil.example")).await.is_err(), "foreign origin");
    assert!(connect_with(t.addr, Some(TOKEN), None).await.is_ok());
}

#[tokio::test]
async fn paired_device_tokens_redeem_tiers_revoke() {
    use reev_services::device_auth::{DeviceAuthStore, Requester};
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(DeviceAuthStore::open(dir.path().join("devices.json")));
    let st2 = store.clone();
    let mut t = start_cfg(move |c| c.devices = Some(st2)).await;
    let code = store.create_code(&Requester::Local, "viewer").unwrap()["code"].as_str().unwrap().to_string();
    let (s, r) = redeem_http(t.addr, &json!({"code": code, "deviceName": "phone"}).to_string()).await;
    assert_eq!(s, 200);
    let token = r["token"].as_str().unwrap().to_string();
    let dev_id = r["deviceId"].as_str().unwrap().to_string();
    assert_eq!(r["tier"], "viewer");
    // replayed code and garbage are refused
    assert_eq!(redeem_http(t.addr, &json!({"code": code, "deviceName": "phone"}).to_string()).await.0, 401);
    assert_eq!(redeem_http(t.addr, "not json").await.0, 400);
    // viewer: read ok, mutation refused
    let ws = connect_with(t.addr, Some(&token), None).await.unwrap();
    let mut v = T { hub: t.hub.clone(), ws, addr: t.addr, id: 0, events: vec![] };
    v.handshake().await;
    assert!(v.call("host/_methods", json!({})).await.is_ok());
    assert_eq!(v.call("v4/command", json!({})).await.unwrap_err().0, "auth.forbidden");
    assert_eq!(v.call("host/file/read", json!({})).await.unwrap_err().0, "auth.forbidden");
    // the hub token is unaffected and a bad device token is refused
    assert!(t.call("host/_methods", json!({})).await.is_ok());
    assert!(connect_with(t.addr, Some("0".repeat(64).as_str()), None).await.is_err());
    // revoked device can no longer connect
    store.revoke(&dev_id).unwrap();
    assert!(connect_with(t.addr, Some(&token), None).await.is_err());
}

#[tokio::test]
async fn attachment_status_reports_resume_point() {
    let mut t = start(vec![]).await;
    let data = b"hello attachment world".to_vec();
    let begin = json!({"connectionId": "c1", "uploadId": "upst", "sessionId": "s1", "fileName": "a.txt", "mime": "text/plain", "totalBytes": data.len(), "totalChunks": 2, "checksum": sha(&data)});
    let q = json!({"connectionId": "c1", "uploadId": "upst", "sessionId": "s1"});
    assert_eq!(t.call("v4/attachment/status", q.clone()).await.unwrap_err().0, "fault.attachment.uploadNotFound");
    t.call("v4/attachment/begin", begin).await.unwrap();
    t.call("v4/attachment/chunk", json!({"connectionId": "c1", "uploadId": "upst", "sessionId": "s1", "chunkIndex": 0, "dataBase64": base64_encode(&data[..10])})).await.unwrap();
    let s = t.call("v4/attachment/status", q.clone()).await.unwrap();
    assert_eq!(s["state"], "staging");
    assert_eq!(s["receivedChunks"], json!([0]));
    assert_eq!(s["nextChunkIndex"], 1);
    assert_eq!(s["totalChunks"], 2);
}

/// A client that stops reading with a pinned tiny receive buffer: the hub-side write stalls. The
/// connection must still be torn down (keepalive timeout / queue cap) instead of becoming a zombie
/// the peer never sees close.
#[tokio::test]
async fn stalled_client_is_closed_not_left_as_a_zombie() {
    let closed = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let c2 = closed.clone();
    let t = start_cfg(move |cfg| {
        cfg.on_event = Some(Arc::new(move |e: Value| {
            if e["ev"] == "conn_close" && e["conn"] != 1 {
                c2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }
        }));
        cfg.keepalive_ping_ms = 100;
        cfg.pong_timeout_ms = 600;
        cfg.conn_queue_cap_bytes = 64 * 1024;
    })
    .await;
    let sock = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None).unwrap();
    sock.set_recv_buffer_size(4096).unwrap();
    sock.connect(&socket2::SockAddr::from(t.addr)).unwrap();
    sock.set_nonblocking(true).unwrap();
    let stream = tokio::net::TcpStream::from_std(sock.into()).unwrap();
    let mut req = format!("ws://{}/ws", t.addr).into_client_request().unwrap();
    req.headers_mut().insert("authorization", format!("Bearer {TOKEN}").parse().unwrap());
    let mut ws = tokio_tungstenite::client_async(req, stream).await.unwrap().0;
    for (i, (m, p)) in [
        ("v4/hello", json!({})),
        ("v4/initialize", json!({"kind": "clientHello", "protocolVersion": 3, "clientId": "slow", "appVersion": "4"})),
        ("v4/conversation/subscribe", sub("conversation/s1")),
    ]
    .into_iter()
    .enumerate()
    {
        ws.send(Ws::text(json!({"id": i + 1, "method": m, "params": p}).to_string())).await.unwrap();
        loop {
            let Some(Ok(Ws::Text(x))) = ws.next().await else { panic!("closed during setup") };
            let v: Value = serde_json::from_str(&x).unwrap();
            if v["id"] == i as u64 + 1 {
                break;
            }
        }
    }
    // Stop reading; flood big rows until the hub's kernel send buffer and queue are stuffed.
    let big = "x".repeat(100_000);
    for id in 1..=200u64 {
        let _ = t.hub.publish("s1", vec![Delta::RowAppended { row: row(id, &big) }]);
        tokio::time::sleep(Duration::from_millis(15)).await;
    }
    // Still not reading: the hub must drop the conn by itself (keepalive timeout + bounded close).
    tokio::time::sleep(Duration::from_secs(4)).await;
    assert_eq!(closed.load(std::sync::atomic::Ordering::SeqCst), 1, "hub kept a stalled conn open (zombie)");
    // Now read: the peer must see the connection end (EOF / reset), not hang forever.
    let ended = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            match ws.next().await {
                None | Some(Err(_)) | Some(Ok(Ws::Close(_))) => return,
                Some(Ok(_)) => {}
            }
        }
    })
    .await;
    assert!(ended.is_ok(), "stalled connection was never closed by the hub (zombie)");
}

#[tokio::test]
async fn notifier_fires_once_for_approval_needed_and_run_completed() {
    let seen = Arc::new(std::sync::Mutex::new(Vec::<Value>::new()));
    let s2 = seen.clone();
    let t = start_cfg(move |cfg| cfg.notifier = Some(Arc::new(move |n: Value| s2.lock().unwrap().push(n)))).await;
    let st = |k: &str, v: Value| Delta::StateUpdated { patch: serde_json::from_value(json!({ k: v })).unwrap() };
    let ctl = |p: &str| st("control", json!({"phase": p, "sessionEnded": false, "canStop": true, "stopState": "none", "stopTargetKind": null, "activeWorks": [], "lastError": null, "apiRetry": null}));
    t.hub.publish("s1", vec![ctl("running")]).unwrap();
    // The row v4_bridge publishes: toolName and the answer options live under `payload`, not at the top.
    // A fixture with toolName at the top made this event's `toolName` look correct while every real one
    // was null, so the shape here is the producer's, not the reader's.
    let pend = json!([{"interactionId": "i1", "kind": "permission", "anchorRowId": null, "createdAt": 1,
        "payload": {"kind": "permission", "toolName": "bash", "options": [
            {"optionId": "allow_once", "label": "Allow once", "kind": "allowOnce"},
            {"optionId": "deny", "label": "Deny", "kind": "deny"}]}}]);
    t.hub.publish("s1", vec![st("pendingInteractions", pend.clone())]).unwrap();
    // an unrelated update with the same pending set must not re-notify
    t.hub.publish("s1", vec![st("pendingInteractions", pend)]).unwrap();
    t.hub.publish("s1", vec![st("pendingInteractions", json!([]))]).unwrap();
    t.hub.publish("s1", vec![ctl("completedSuccess")]).unwrap();
    t.hub.publish("s1", vec![ctl("completedSuccess")]).unwrap();
    let n = seen.lock().unwrap().clone();
    // approvalNeeded, then the resolution for the request that left the pending set, then runCompleted.
    assert_eq!(n.len(), 3, "{n:?}");
    assert_eq!(n[0]["kind"], "approvalNeeded");
    assert_eq!(n[0]["interactionId"], "i1");
    assert_eq!(n[0]["toolName"], "bash", "toolName comes from the row's payload");
    // The notification's two buttons need the request's own optionIds; the labels stay on the device.
    assert_eq!(n[0]["options"], json!([{"optionId": "allow_once", "kind": "allowOnce"},
                                       {"optionId": "deny", "kind": "deny"}]), "{:?}", n[0]);
    assert!(!n[0].to_string().contains("Allow once"), "a label never leaves Rust: {}", n[0]);
    assert_eq!(n[1]["kind"], "approvalResolved", "the request left pendingInteractions, so its notification goes");
    assert_eq!(n[1]["interactionId"], "i1");
    assert_eq!(n[2]["kind"], "runCompleted");
    assert_eq!(n[2]["phase"], "completedSuccess");
}

/// The notification for an answered request has to disappear, and only that one: he answers in the app, the
/// shade keeps a live-looking Allow and Deny, and a tap a minute later is refused as "no longer valid" - which
/// reads as a broken app rather than a stale control. A cancel-all would pass a weaker test and would also
/// hide a bug where the wrong notification disappears, so this asserts the id that left and not the one that
/// is still waiting.
#[tokio::test]
async fn a_request_that_leaves_the_pending_set_is_named_in_its_own_resolution() {
    let seen = Arc::new(std::sync::Mutex::new(Vec::<Value>::new()));
    let s2 = seen.clone();
    let t = start_cfg(move |cfg| cfg.notifier = Some(Arc::new(move |n: Value| s2.lock().unwrap().push(n)))).await;
    let st = |k: &str, v: Value| Delta::StateUpdated { patch: serde_json::from_value(json!({ k: v })).unwrap() };
    let row = |id: &str| {
        json!({"interactionId": id, "kind": "permission", "anchorRowId": null, "createdAt": 1,
            "payload": {"kind": "permission", "toolName": "bash", "options": [
                {"optionId": "allow_once", "label": "Allow once", "kind": "allowOnce"},
                {"optionId": "deny", "label": "Deny", "kind": "deny"}]}})
    };
    t.hub.publish("s1", vec![st("pendingInteractions", json!([row("i1"), row("i2")]))]).unwrap();
    seen.lock().unwrap().clear();
    // i1 is answered somewhere else (the app, or the timeout); i2 is still waiting.
    t.hub.publish("s1", vec![st("pendingInteractions", json!([row("i2")]))]).unwrap();
    let n = seen.lock().unwrap().clone();
    let resolved: Vec<&Value> = n.iter().filter(|e| e["kind"] == "approvalResolved").collect();
    assert_eq!(resolved.len(), 1, "one resolution, for one request: {n:?}");
    assert_eq!(resolved[0]["interactionId"], "i1", "the id that left, never the one still pending: {n:?}");
    assert_eq!(resolved[0]["sessionId"], "s1");
    // Nothing is re-announced for the request that stayed.
    assert!(n.iter().all(|e| e["kind"] != "approvalNeeded"), "i2 was already pending and is not new: {n:?}");
}

/// The Rust contract under the notification's Allow and Deny buttons. The device sends the optionId the
/// request published; this drives that answer through the real command path (`host/zcode-session/...` over
/// the same websocket the app speaks) into the engine, and checks the two things a mis-tap depends on: the
/// answer names the request's own option, and an optionId the request never offered is refused with the
/// request left where it was. The row is published in the producer's shape, the one the test above asserts.
#[tokio::test]
async fn an_approval_answer_resolves_the_request_with_its_own_option_id() {
    use reev_protocol::services::{AgentBackend, ServiceRegistry, ZCodeSessionService};
    // The engine, as far as the backend can see it: it owns the pending request and records the answer.
    #[derive(Default)]
    struct FakeAgent {
        request_handler: std::sync::Mutex<Option<reev_agent_core::HostRequestFn>>,
        answered: std::sync::Mutex<Vec<(Value, Value)>>,
    }
    impl reev_agent_core::AgentClient for FakeAgent {
        fn request(&self, _m: &str, _p: Value) -> Result<Value, reev_agent_core::AgentError> { Ok(json!({})) }
        fn respond(&self, id: &Value, result: Value) { self.answered.lock().unwrap().push((id.clone(), result)); }
        fn respond_error(&self, _id: &Value, _c: i64, _m: &str) {}
        fn set_notification_handler(&self, _f: reev_agent_core::NotifyFn) {}
        fn set_request_handler(&self, f: reev_agent_core::HostRequestFn) { *self.request_handler.lock().unwrap() = Some(f); }
        fn close(&self) {}
    }
    let agent = Arc::new(FakeAgent::default());
    let backend = Arc::new(AgentBackend::new(agent.clone()));
    let svc = Arc::new(ZCodeSessionService::with_backend(backend));
    let seen = Arc::new(std::sync::Mutex::new(Vec::<Value>::new()));
    let s2 = seen.clone();
    let mut t = start_cfg(move |cfg| {
        cfg.notifier = Some(Arc::new(move |n: Value| s2.lock().unwrap().push(n)));
        cfg.services.register(svc.clone());
        // Attaching a sink is what installs the notification handler on the agent - the same call the hub
        // makes at boot, so the request below arrives the way a real one does.
        cfg.services.set_event_sink(Arc::new(|_c: &str, _e: &str, _d: Value| {}));
    })
    .await;

    // The engine asks for two decisions; the option ids are the request's own. The request arrives on the
    // request handler (`interaction/requestPermission`), which is the one that remembers a pending request -
    // the notification handler only mirrors session events - so this is the path a real ask takes.
    let ask = |rid: &str| json!({"requestId": rid, "sessionId": "s1", "options": [
        {"optionId": "allow_once", "label": "Allow once", "kind": "allowOnce", "response": {"decision": "allow"}},
        {"optionId": "deny", "label": "Deny", "kind": "deny", "response": {"decision": "deny"}}]});
    {
        let h = agent.request_handler.lock().unwrap().clone().expect("attach installed a request handler");
        h(json!("proto-1"), "interaction/requestPermission", ask("i1"));
        h(json!("proto-2"), "interaction/requestPermission", ask("i2"));
    }

    // The row the producer publishes, same shape as the notification test above.
    let st = |k: &str, v: Value| Delta::StateUpdated { patch: serde_json::from_value(json!({ k: v })).unwrap() };
    let row = |id: &str| json!({"interactionId": id, "kind": "permission", "anchorRowId": null, "createdAt": 1,
        "payload": {"kind": "permission", "toolName": "bash", "options": [
            {"optionId": "allow_once", "label": "Allow once", "kind": "allowOnce"},
            {"optionId": "deny", "label": "Deny", "kind": "deny"}]}});
    t.hub.publish("s1", vec![st("pendingInteractions", json!([row("i1"), row("i2")]))]).unwrap();
    seen.lock().unwrap().clear();

    // The negative first, because a wrong answer must not consume the request: an optionId this request never
    // offered is refused, and the request is still answerable afterwards.
    let bad = t.call("host/zcode-session/resolveInteraction", json!({"requestId": "i1", "answer": {"optionId": "allow_always"}})).await;
    assert!(bad.is_err(), "an optionId the request never offered must be refused: {bad:?}");
    assert!(agent.answered.lock().unwrap().is_empty(), "nothing reached the engine on a refused answer");
    let good = t.call("host/zcode-session/resolveInteraction", json!({"requestId": "i1", "answer": {"optionId": "allow_once"}})).await;
    assert!(good.is_ok(), "the request survived the bad answer: {good:?}");

    // What reached the engine: the request's own protocol id, and the option the device tapped.
    let answered = agent.answered.lock().unwrap().clone();
    assert_eq!(answered.len(), 1, "exactly one answer reached the engine: {answered:?}");
    assert_eq!(answered[0].0, json!("proto-1"), "answered against the protocol request that asked: {answered:?}");
    assert_eq!(answered[0].1["optionId"], "allow_once", "the answer names the published option: {answered:?}");

    // The engine then republishes the set without i1, which is when the shade's notification goes - and only
    // that one, while i2 is still waiting.
    t.hub.publish("s1", vec![st("pendingInteractions", json!([row("i2")]))]).unwrap();
    let n = seen.lock().unwrap().clone();
    let resolved: Vec<&Value> = n.iter().filter(|e| e["kind"] == "approvalResolved").collect();
    assert_eq!(resolved.len(), 1, "one resolution, for the request that was answered: {n:?}");
    assert_eq!(resolved[0]["interactionId"], "i1", "the id that was answered, never the one still pending: {n:?}");

    // And the answered request is gone: the same answer again is no longer pending, which is what the shade
    // shows as "no longer valid" if a stale button is tapped.
    let again = t.call("host/zcode-session/resolveInteraction", json!({"requestId": "i1", "answer": {"optionId": "deny"}})).await;
    assert!(again.is_err(), "an answered request is not pending any more: {again:?}");
    assert_eq!(agent.answered.lock().unwrap().len(), 1, "and nothing second reached the engine");
}

/// A command whose engine emits synchronously used to deadlock the hub: `handle` holds the state
/// lock across `executor.execute`, and the engine's event sink feeds those events back into that
/// same mutex on the same thread. A std mutex cannot be re-entered, so the thread hung forever and
/// the accept loop - which also takes the lock - stopped with it: every request (ping included) and
/// every new connection died until the process was restarted. The sink must not re-enter the lock
/// from inside a command.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn command_that_emits_from_the_engine_does_not_deadlock_the_hub() {
    use reev_protocol::command::CommandEnvelope;
    use reev_protocol::publisher::{CommandExecutor, ConversationPublisher, ExecResult};
    use reev_protocol::services::{EventSink, Service, SvcResult};

    #[derive(Default)]
    struct Emitter {
        sink: std::sync::Mutex<Option<EventSink>>,
    }
    impl Service for Emitter {
        fn set_event_sink(&self, sink: EventSink) {
            *self.sink.lock().unwrap_or_else(|e| e.into_inner()) = Some(sink);
        }
        fn channel(&self) -> &'static str {
            "test-emitter"
        }
        fn commands(&self) -> &'static [&'static str] {
            &["emit"]
        }
        fn call(&self, _cmd: &str, p: Value) -> SvcResult {
            if let Some(s) = self.sink.lock().unwrap_or_else(|e| e.into_inner()).clone() {
                s(
                    "zcode-session",
                    "event",
                    json!({"sessionId": p["sessionId"], "event": {"type": "session.event",
                        "event": {"type": "state.updated", "sessionId": p["sessionId"]}}}),
                );
            }
            Ok(json!({"ok": true}))
        }
    }
    struct Emitting(Arc<Emitter>);
    impl CommandExecutor for Emitting {
        fn execute(&self, env: &CommandEnvelope, _s: &ConversationPublisher) -> ExecResult {
            // exactly what the engine does from inside a command
            let sid = env.session_id.clone().unwrap_or_default();
            let _ = self.0.call("emit", json!({"sessionId": sid}));
            ExecResult::accepted(vec![])
        }
    }

    let emitter = Arc::new(Emitter::default());
    let (reg, ex) = (emitter.clone(), emitter.clone());
    let mut t = start_cfg(move |cfg| {
        cfg.services.register(reg);
        cfg.executor = Arc::new(Emitting(ex));
    })
    .await;
    t.call("v4/conversation/subscribe", sub("conversation/s1")).await.unwrap();
    t.frames(1).await;
    let c = envelope("cmd-emit", "sendText", json!({"text": "hi"}), json!({}));
    let a = tokio::time::timeout(Duration::from_secs(10), t.call("v4/command", c))
        .await
        .expect("hub stopped answering: a command that emits deadlocked on the state lock")
        .unwrap();
    assert_eq!(a["status"], "accepted", "{a}");
    // the connection is still served, and a fresh one is still accepted
    let p = tokio::time::timeout(Duration::from_secs(10), t.call("v4/ping", json!({})))
        .await
        .expect("v4/ping stopped answering after a command that emits");
    assert!(p.is_ok(), "{p:?}");
}

/// The preview query answers from its own callback, and never from `file_changes`: with only the
/// sibling wired it must fault, not borrow. Both directions of the viewer allowlist are checked here
/// too, because a narrowing proved only forward is indistinguishable from a check that was turned off.
#[test]
fn viewer_allowlist_permits_the_preview_and_refuses_every_mutation() {
    use reev_protocol::hub::viewer_allows;
    // permitted: the read-only queries, including the new one
    assert!(viewer_allows("v4/conversation/fileRewindPreview"), "a viewer may preview a rewind");
    assert!(viewer_allows("v4/conversation/fileChanges"), "control: the sibling query stays permitted");
    assert!(viewer_allows("v4/conversation/rowsRange"), "control: reads stay permitted");
    // refused: the apply it previews, and the mutation channel generally
    assert!(!viewer_allows("v4/commands/execute"), "a viewer may not run a command");
    assert!(!viewer_allows("host/session/applyFileRewind"), "a viewer may not apply a rewind");
    assert!(!viewer_allows("v4/attachment/begin"), "a viewer may not upload");
    assert!(!viewer_allows(""), "the empty method is not permitted by accident");
}

#[tokio::test]
async fn file_rewind_preview_answers_from_its_own_callback_only() {
    use reev_protocol::frame::{Row, RowKind};
    let seed = || {
        Arc::new(|id: &str| {
            let mut s = reev_protocol::publisher::SessionSeed::empty(id);
            let mut rest = serde_json::Map::new();
            rest.insert("text".into(), json!("hi"));
            s.rows.push(Row { row_id: 1, entity_id: Some("e1".into()), kind: RowKind::UserInput, rest });
            Some(s)
        })
    };
    let target = json!({"rowId": 1, "entityId": "e1"});

    // A: only the sibling is wired. The preview must fault rather than borrow file_changes.
    let mut t = start_cfg(|c| {
        c.provider = seed();
        c.file_changes = Some(Arc::new(|_sid, row| Ok(json!({"files": 0, "row": row.row_id}))));
    })
    .await;
    let r = t.call("v4/conversation/subscribe", sub("conversation/s1")).await.unwrap();
    let ack = r["ack"].clone();
    let ep = ack["logEpoch"].as_str().expect("logEpoch in the subscribe ack").to_string();
    let rev = ack["seq"].as_u64().or_else(|| ack["resumeSeq"].as_u64()).unwrap_or(0);
    let q = json!({"sessionId": "s1", "target": target, "baseRevision": rev, "baseLogEpoch": ep});
    assert_eq!(
        t.call("v4/conversation/fileRewindPreview", q.clone()).await.unwrap_err().0,
        "fault.fileRewindPreview.unsupported",
        "the preview must not be served by file_changes"
    );
    // ...and the sibling still answers from its own callback, so the fault above is about the
    // preview's callback and not about the query plumbing being dead.
    assert_eq!(t.call("v4/conversation/fileChanges", q).await.unwrap()["row"], 1);

    // B: the preview callback is wired, and it is what answers.
    let mut t = start_cfg(|c| {
        c.provider = seed();
        c.file_rewind_preview = Some(Arc::new(|_sid, row| {
            Ok(json!({"canApply": true, "safeFiles": [{"path": "a.txt", "action": "restore", "operationCount": 1, "toolNames": []}],
                      "unsafeFiles": [], "ignoredFiles": [], "row": row.row_id}))
        }));
    })
    .await;
    let r = t.call("v4/conversation/subscribe", sub("conversation/s1")).await.unwrap();
    let ack = r["ack"].clone();
    let ep = ack["logEpoch"].as_str().expect("logEpoch in the subscribe ack").to_string();
    let rev = ack["seq"].as_u64().or_else(|| ack["resumeSeq"].as_u64()).unwrap_or(0);
    let q = json!({"sessionId": "s1", "target": target, "baseRevision": rev, "baseLogEpoch": ep});
    let r = t.call("v4/conversation/fileRewindPreview", q).await.unwrap();
    assert_eq!(r["canApply"], true, "{r}");
    assert_eq!(r["safeFiles"][0]["path"], "a.txt", "{r}");
}

/// The ready gate, exercised rather than named: on a connection that has not handshaked the query is
/// refused, and the same connection is served once the handshake completes. The second half is what
/// makes the first half mean something - without it, a query that was always refused would pass.
#[tokio::test]
async fn file_rewind_preview_is_refused_until_the_handshake_completes() {
    use reev_protocol::frame::{Row, RowKind};
    let mut t = start_cfg_with(
        |c| {
            c.provider = Arc::new(|id: &str| {
                let mut s = reev_protocol::publisher::SessionSeed::empty(id);
                let mut rest = serde_json::Map::new();
                rest.insert("text".into(), json!("hi"));
                s.rows.push(Row { row_id: 1, entity_id: Some("e1".into()), kind: RowKind::UserInput, rest });
                Some(s)
            });
            c.file_rewind_preview = Some(Arc::new(|_sid, row| {
                Ok(json!({"canApply": true, "safeFiles": [], "unsafeFiles": [], "ignoredFiles": [], "row": row.row_id}))
            }));
        },
        false,
    )
    .await;
    let q = json!({"sessionId": "s1", "target": {"rowId": 1, "entityId": "e1"}, "baseRevision": 0, "baseLogEpoch": "epoch-1"});
    assert_eq!(
        t.call("v4/conversation/fileRewindPreview", q).await.unwrap_err().0,
        "fault.connection.handshakeRequired",
        "an unready connection must be refused before the query is served"
    );
    t.handshake().await;
    let r = t.call("v4/conversation/subscribe", sub("conversation/s1")).await.unwrap();
    let ep = r["ack"]["logEpoch"].as_str().expect("logEpoch in the subscribe ack").to_string();
    let q = json!({"sessionId": "s1", "target": {"rowId": 1, "entityId": "e1"}, "baseRevision": 0, "baseLogEpoch": ep});
    assert_eq!(t.call("v4/conversation/fileRewindPreview", q).await.unwrap()["canApply"], true);
}
