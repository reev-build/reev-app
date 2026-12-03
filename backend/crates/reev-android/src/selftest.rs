//! Launch self-test: a real WebSocket client against the hub's own loopback port.
//! Steps: handshake, createSession, (mock mode) one prompt turn, readSessionMessages, listSessions, runtime state.
//! Output is JSON `{"ok":bool,"mode":..,"steps":[{"name","ok","detail"}]}`; the smoke app logs it as REEV_WS_SELFTEST.
use futures_util::{SinkExt, StreamExt};
use reev_agent_core::Engine;
use serde_json::{json, Value};
use std::time::Duration;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message as Ws;

type Conn = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

struct Client {
    ws: Conn,
    id: u64,
    pushes: Vec<String>,
}

impl Client {
    async fn call(&mut self, m: &str, params: Value) -> Result<Value, String> {
        self.id += 1;
        let id = self.id;
        self.ws.send(Ws::text(json!({"id": id, "method": m, "params": params}).to_string())).await.map_err(|e| e.to_string())?;
        loop {
            let msg = tokio::time::timeout(Duration::from_secs(10), self.ws.next())
                .await
                .map_err(|_| format!("timeout waiting for {m}"))?
                .ok_or("closed")?
                .map_err(|e| e.to_string())?;
            if let Ws::Text(t) = msg {
                let v: Value = serde_json::from_str(&t).map_err(|e| e.to_string())?;
                if v.get("event").is_some() || v["id"] != json!(id) {
                    if v.get("event").is_some() { self.pushes.push(t.to_string()); }
                    continue;
                }
                return match v.get("error") {
                    Some(e) => Err(format!("{} {}", e["code"], e["message"])),
                    None => Ok(v["result"].clone()),
                };
            }
        }
    }
}

pub fn run(port: u16, token: &str, engine: Option<Engine>, mock: bool, files_dir: &std::path::Path, start_ms: u64) -> String {
    let total = std::time::Instant::now();
    let rt = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(r) => r,
        Err(e) => return json!({"ok": false, "error": e.to_string()}).to_string(),
    };
    let token = token.to_string();
    let steps = rt.block_on(async move {
        let mut steps: Vec<Value> = vec![];
        let mut last = std::time::Instant::now();
        let mut step = |name: &str, r: Result<String, String>| {
            let ok = r.is_ok();
            let ms = last.elapsed().as_millis() as u64;
            last = std::time::Instant::now();
            steps.push(json!({"name": name, "ok": ok, "ms": ms, "detail": r.unwrap_or_else(|e| e)}));
            ok
        };
        let conn = async {
            let mut req = format!("ws://127.0.0.1:{port}/ws").into_client_request().map_err(|e| e.to_string())?;
            req.headers_mut().insert("authorization", format!("Bearer {token}").parse().map_err(|_| "bad token")?);
            tokio::time::timeout(Duration::from_secs(10), tokio_tungstenite::connect_async(req))
                .await
                .map_err(|_| "connect timeout".to_string())?
                .map_err(|e| e.to_string())
                .map(|c| c.0)
        }
        .await;
        let mut c = match conn {
            Ok(ws) => {
                step("connect", Ok(format!("127.0.0.1:{port}")));
                Client { pushes: vec![], ws, id: 0 }
            }
            Err(e) => {
                step("connect", Err(e));
                return steps;
            }
        };
        let r = c.call("v4/hello", json!({})).await.map(|v| v.to_string().chars().take(120).collect());
        if !step("hello", r) {
            return steps;
        }
        let r = c
            .call("v4/initialize", json!({"kind": "clientHello", "protocolVersion": 3, "clientId": "selftest", "appVersion": "0"}))
            .await
            .map(|_| "ok".into());
        if !step("initialize", r) {
            return steps;
        }
        let created = c
            .call("host/zcode-session/createSession", json!({"workspacePath": "/selftest", "workspaceKey": "selftest", "mode": "build"}))
            .await;
        let sid = created.as_ref().ok().and_then(|v| v.pointer("/projection/sessionId").or(v.get("sessionId")).and_then(Value::as_str)).map(String::from);
        let ok = step("createSession", created.and_then(|_| sid.clone().ok_or("no session id in result".to_string())));
        let Some(sid) = sid.filter(|_| ok) else { return steps };
        let sub = c.call("host/_subscribe", json!({"channels": ["zcode-session"]})).await.map(|_| "subscribed zcode-session".into());
        step("subscribe(zcode-session)", sub);
        if mock {
            let r = match &engine {
                Some(e) => e
                    .handle("session/send", json!({"sessionId": sid, "text": "ping"}))
                    .map_err(|e| e.to_string())
                    .and_then(|_| if e.wait_idle(&sid, Duration::from_secs(20)) { Ok("turn finished".into()) } else { Err("turn did not finish".into()) }),
                None => Err("no engine".into()),
            };
            step("promptTurn(mock model)", r);
            let r = c.call("host/zcode-session/readSessionMessages", json!({"sessionId": sid})).await.and_then(|v| {
                let s = v.to_string();
                if s.contains("pong") { Ok(format!("{} bytes, reply present", s.len())) } else { Err(format!("reply 'pong' missing: {}", s.chars().take(200).collect::<String>())) }
            });
            step("readSessionMessages", r);
            let n = c.pushes.iter().filter(|p| p.contains("zcode-session") && p.contains("session.event")).count();
            step("streamEvents(zcode-session pushes)", if n > 0 { Ok(format!("{n} session.event frames pushed")) } else { Err(format!("no session.event frames ({} other pushes)", c.pushes.len())) });
            // tool-call latency: one turn = Read + Bash, scripted model (no network), real tools; cwd = files dir
            // the mock agent's scripted Read fixture is written by build_mock_agent itself (<workspace>/selftest.txt)
            let r = match &engine {
                Some(e) => (|| -> Result<String, String> {
                    let v = e.handle("session/create", json!({"cwd": files_dir.to_string_lossy()})).map_err(|e| e.to_string())?;
                    let tsid = v["sessionId"].as_str().ok_or("no id")?.to_string();
                    let t0 = std::time::Instant::now();
                    e.handle("session/send", json!({"sessionId": tsid, "text": "use tools"})).map_err(|e| e.to_string())?;
                    if !e.wait_idle(&tsid, Duration::from_secs(30)) {
                        return Err("tool turn did not finish".into());
                    }
                    let ms = t0.elapsed().as_millis();
                    let ev = e.handle("session/events", json!({"sessionId": tsid})).map_err(|e| e.to_string())?.to_string();
                    let results = ev.matches("tool.result").count();
                    let bash_ok = ev.contains("selftest-ok");
                    let read_ok = ev.contains("selftest file");
                    if results >= 2 && bash_ok && read_ok {
                        Ok(format!("turn(Read+Bash) {ms} ms for {results} tool results"))
                    } else {
                        Err(format!("tool turn incomplete: results={results} bash_ok={bash_ok} read_ok={read_ok} ({ms} ms) | read snippet: {}", {
                            let k = ev.find("\"t1\"").unwrap_or(0);
                            &ev[k..(k + 600).min(ev.len())]
                        }))
                    }
                })(),
                None => Err("no engine".into()),
            };
            step("toolLatency(Read+Bash)", r);
        } else {
            step("promptTurn", Ok("skipped (real provider needed)".into()));
        }
        let r = c.call("host/zcode-session/listSessions", json!({"workspace": {"workspacePath": "/selftest", "workspaceKey": "selftest"}})).await.map(|v| v.to_string().chars().take(160).collect());
        step("listSessions", r);
        // no runtime channel in inproc modes by design (no Node supervisor): nothing to probe there
        steps
    });
    let ok = !steps.is_empty() && steps.iter().all(|s| s["ok"] == true);
    json!({"ok": ok, "startMs": start_ms, "totalMs": total.elapsed().as_millis() as u64, "mode": if mock {"inproc-mock"} else {"inproc"}, "steps": steps}).to_string()
}
