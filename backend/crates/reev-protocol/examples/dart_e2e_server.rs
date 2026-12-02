//! v4 server for the Dart client end-to-end tests. Runs the REAL handlers from
//! `reev_protocol::hub` (subscribe / resync / unsubscribe / rowsRange / command / commands.query,
//! publisher, flush timers, snapshot + delta + recovery frames). Only the stdin control channel
//! below is test-harness code: it injects events and faults through the hub's public API.
//!
//! Output: `READY {"port":..,"token":..}` then `LOG {...}` lines.
//! Control: JSON lines on stdin: delta,row,gap,big,kill,refuse,withhold,bump_epoch,corrupt,invalid,ph04,stats.
//! `REEV_E2E_STRICT=1` serves the strict TS shapes (default: also accept the first Dart client's
//! legacy shapes, see hub module docs).
use reev_protocol::frame::{Delta, Row, StreamPath};
use reev_protocol::handshake::HelloMessage;
use reev_protocol::hub::{Hub, HubConfig, IngestOpts, Tamper};
use reev_protocol::publisher::SessionSeed;
use reev_protocol::ws::{bind_loopback, ServerConfig};
use serde_json::{json, Value};
use std::sync::Arc;

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn row(v: Value) -> Row {
    serde_json::from_value(v).expect("row")
}
fn text_delta(s: &str) -> Vec<Delta> {
    vec![Delta::RowDelta {
        row_id: 1,
        path: StreamPath::Text,
        append: s.into(),
    }]
}

fn control(hub: &Hub, line: &str) {
    let Ok(c) = serde_json::from_str::<Value>(line) else {
        return;
    };
    let sid = c["session"].as_str().unwrap_or("s1").to_string();
    let next_id = || hub.with_session(&sid, |p| p.next_row_id()).unwrap_or(1);
    let o = IngestOpts::default;
    let _ = match c["cmd"].as_str().unwrap_or("") {
        "delta" => hub.ingest(&sid, text_delta(c["append"].as_str().unwrap_or("x")), o()),
        "row" => {
            let id = next_id();
            let r = row(
                json!({"rowId": id, "entityId": format!("e{id}"), "kind": "assistantText", "text": c["text"].as_str().unwrap_or("")}),
            );
            hub.ingest(&sid, vec![Delta::RowAppended { row: r }], o())
        }
        "gap" => hub.ingest(
            &sid,
            text_delta(c["append"].as_str().unwrap_or("[lost]")),
            IngestOpts {
                hidden: true,
                ..o()
            },
        ),
        "big" => {
            let n = c["bytes"].as_u64().unwrap_or(20000) as usize;
            let t = "مرحبا🙂x".repeat(n / 12 + 1);
            hub.ingest(
                &sid,
                text_delta(&t),
                IngestOpts {
                    max_physical_frame_bytes: Some(c["maxPhys"].as_u64().unwrap_or(4096) as usize),
                    ..o()
                },
            )
        }
        "corrupt" => hub.ingest(
            &sid,
            text_delta(&"y".repeat(6000)),
            IngestOpts {
                max_physical_frame_bytes: Some(2048),
                tamper: Some(Tamper::Corrupt),
                ..o()
            },
        ),
        "invalid" => hub.ingest(
            &sid,
            text_delta("z"),
            IngestOpts {
                tamper: Some(Tamper::InvalidFrame),
                ..o()
            },
        ),
        "ph04" => {
            use reev_protocol::assembler::{reassemble_topic_wire_frames, Reassembled};
            use reev_protocol::frame::is_valid_conversation_frame;
            let name = c["name"].as_str().unwrap_or("small-delta");
            let path = format!(
                "{}/tests/fixtures/{}.json",
                env!("CARGO_MANIFEST_DIR"),
                name
            );
            let g: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
            let logical = if g["logicalFrame"]["payload"].is_string() {
                let wires: Vec<Value> = g["wires"].as_array().unwrap().clone();
                match reassemble_topic_wire_frames(
                    &wires,
                    &|v| is_valid_conversation_frame(v),
                    None,
                ) {
                    Reassembled::Complete { frame, .. } => frame,
                    other => panic!("{other:?}"),
                }
            } else {
                g["logicalFrame"].clone()
            };
            let deltas: Vec<Delta> =
                serde_json::from_value(logical["payload"]["deltas"].clone()).unwrap();
            hub.ingest(
                &sid,
                deltas,
                IngestOpts {
                    max_physical_frame_bytes: g["options"]["maxPhysicalFrameBytes"]
                        .as_u64()
                        .map(|n| n as usize),
                    ..o()
                },
            )
        }
        "bump_epoch" => {
            hub.bump_epoch(&sid);
            Ok(())
        }
        "kill" => {
            hub.kill_connections();
            Ok(())
        }
        "held_choice" => {
            hub.set_held_choice(c["on"].as_bool().unwrap_or(true));
            Ok(())
        }
        "refuse" => {
            hub.set_refuse(c["on"].as_bool().unwrap_or(true));
            Ok(())
        }
        "withhold" => {
            hub.set_withhold(c["on"].as_bool().unwrap_or(true));
            Ok(())
        }
        "stats" => {
            let (conns, subs) = hub.stats();
            println!(
                "LOG {}",
                json!({"ev": "stats", "conns": conns, "subs": subs})
            );
            Ok(())
        }
        _ => Ok(()),
    };
}

#[tokio::main]
async fn main() {
    let (l, addr) = bind_loopback().await.unwrap();
    let server = ServerConfig {
        token: Arc::new(TOKEN.into()),
        allowed_origins: vec![
            "https://reev.local".into(),
            format!("http://127.0.0.1:{}", addr.port()),
            format!("http://localhost:{}", addr.port()),
        ],
        allow_missing_origin: true,
        allowed_hosts: vec![
            format!("127.0.0.1:{}", addr.port()),
            format!("localhost:{}", addr.port()),
        ],
        host_caps: HelloMessage::mobile_default_capabilities(),
        auth_rate: None,
    };
    let mut cfg = HubConfig::new(server);
    cfg.legacy_client_shapes = std::env::var("REEV_E2E_STRICT").is_err();
    cfg.provider = Arc::new(|id: &str| {
        let mut s = SessionSeed::empty(id);
        s.rows.push(row(json!({"rowId": 1, "entityId": "e1", "kind": "assistantText", "text": "", "turnId": "t1"})));
        s.revision = 1;
        Some(s)
    });
    if let Ok(r) = std::env::var("REEV_E2E_ROOTS") {
        cfg.allowed_roots = r
            .split(':')
            .filter(|s| !s.is_empty())
            .map(Into::into)
            .collect();
    }
    cfg.on_event = Some(Arc::new(|mut v: Value| {
        v["t"] = json!(std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0));
        println!("LOG {v}");
    }));
    cfg.sequential_epochs = true;
    let hub = Hub::new(cfg);
    println!("READY {}", json!({"port": addr.port(), "token": TOKEN}));
    let h2 = hub.clone();
    std::thread::spawn(move || {
        let mut line = String::new();
        while std::io::stdin()
            .read_line(&mut line)
            .map(|n| n > 0)
            .unwrap_or(false)
        {
            control(&h2, line.trim());
            line.clear();
        }
    });
    hub.serve(l).await;
}
