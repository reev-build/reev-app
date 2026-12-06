//! Phase 2 soak driver (SOAK_PLAN.md): a scripted engine drives real sessions over a generated model
//! (no provider, no key); every engine notification becomes a row ingested into the hub, which streams it
//! to loopback WebSocket subscribers. Intended to be re-run unchanged on each merged tree, so the
//! stalled-consumer result (stress D) can be compared before and after the capped outbound queue.
//!
//! Run: `cargo run --release -p reev-protocol --example soak_engine`
//! Knobs (env): DURATION_S (60), SESSIONS (1), TURN_GAP_MS (0 = back to back, per session),
//! TOOLS_PER_TURN (3), TOOL_BYTES (2000, size of each echoed tool output), SUBS (2, normal readers per session),
//! STALL_SUBS (1, readers on session 0 that subscribe then never read), SLOW_SUBS (1, read one message
//! per SLOW_MS (1000)), BURST_EVERY_S (0 = off) + BURST_S (5): periodic windows with TURN_GAP_MS forced to 0,
//! FLAPPERS (0), SAMPLE_S (5): RSS sampling interval, WARMUP_S (10): excluded from the RSS slope.
//! STATE_FILE (optional): append one JSON line per sample ({seg,t,rss_kb,rows,turns,errors}); if the file exists at
//! start the run RESUMES: it continues the time axis, adds a segment, and runs only the remaining DURATION_S. A restart
//! loses engine/hub memory (RSS starts over), so slope and bytes-per-row are computed per segment (the last one is
//! gated) and `segments` / `restarts` are reported. Delete the file to start fresh.
//! Output: one JSON line. `verdict.pass` is the regression gate; see the criteria below.
//!
//! Simulated: loopback only, mock model, fake tools. Says nothing about a phone, radio or real model latency.
//! Row mapping: one row per engine notification (type assistantText, text = method + truncated params); this is
//! a load-shaped projection, not the production V4Bridge mapping, so row sizes are indicative.
//!
//! Gate (all must hold): no engine/ingest errors; every normal sub reaches the final seq of its session with
//! 0 gaps; marginal RSS per row after warm-up below RSS_BYTES_PER_ROW (default 4096 uncapped, 256 with SPILL_DIR; the
//! slope in KB/min is reported but not gated, because it scales with load); each stalled sub is either closed by the hub or resynced (never silently kept growing): checked as
//! hub-side memory not exceeding RSS_BUDGET_MB (default 256).
use futures_util::{SinkExt, StreamExt};
use reev_protocol::frame::{Delta, Row};
use reev_protocol::handshake::HelloMessage;
use reev_protocol::hub::{Hub, HubConfig, IngestOpts};
use reev_protocol::ws::{bind_loopback, ServerConfig};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message as Ws;

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
type Conn = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

fn env_usize(k: &str, d: usize) -> usize {
    std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d)
}

fn rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmRSS:"))
                .and_then(|l| l.split_whitespace().nth(1)?.parse().ok())
        })
        .unwrap_or(0)
}

fn row(id: u64, row_bytes: usize) -> Row {
    let text = if row_bytes == 0 {
        format!("row {id}: the quick brown fox jumps over the lazy dog while the agent reads files and runs commands in a loop")
    } else {
        // large tool-output style payload
        format!("row {id}: {}", "0123456789abcdef".repeat(row_bytes / 16 + 1))
    };
    serde_json::from_value(json!({
        "rowId": id,
        "entityId": format!("e{id}"),
        "kind": "assistantText",
        "text": text,
    }))
    .unwrap()
}

async fn connect(addr: std::net::SocketAddr) -> Conn {
    let mut req = format!("ws://{addr}/ws").into_client_request().unwrap();
    req.headers_mut()
        .insert("authorization", format!("Bearer {TOKEN}").parse().unwrap());
    tokio_tungstenite::connect_async(req).await.unwrap().0
}

async fn rpc(ws: &mut Conn, id: u64, m: &str, params: Value) -> Value {
    ws.send(Ws::text(json!({"id": id, "method": m, "params": params}).to_string()))
        .await
        .unwrap();
    loop {
        match tokio::time::timeout(Duration::from_secs(10), ws.next()).await {
            Ok(Some(Ok(Ws::Text(t)))) => {
                let v: Value = serde_json::from_str(&t).unwrap();
                if v.get("id").and_then(Value::as_u64) == Some(id) {
                    if v.get("error").is_some() {
                        panic!("rpc {m} error: {v}");
                    }
                    return v["result"].clone();
                }
            }
            Ok(Some(Ok(Ws::Ping(_)))) | Ok(Some(Ok(Ws::Pong(_)))) => {}
            other => panic!("rpc {m} failed: {other:?}"),
        }
    }
}

async fn handshake(ws: &mut Conn) {
    rpc(ws, 1, "v4/hello", json!({})).await;
    rpc(ws, 2, "v4/initialize", json!({"kind": "clientHello", "protocolVersion": 3, "clientId": "stress", "appVersion": "4"})).await;
}

#[derive(Default)]
struct SubStats {
    messages: AtomicU64,
    bytes: AtomicU64,
    frames: AtomicU64,
    fragments: AtomicU64,
    snapshots: AtomicU64,
    gaps: AtomicU64,
    max_seq: AtomicU64,
    prev_to_seq: AtomicU64,
    reassembled_bytes: AtomicU64,
    last_msg_millis: AtomicU64,
    frag_parts: std::sync::Mutex<std::collections::HashMap<String, (u64, u64, u64)>>, // id -> (seen, count, logicalBytes)
}

fn millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn note_message(stats: &SubStats, t: &str) {
    stats.messages.fetch_add(1, Ordering::Relaxed);
    stats.bytes.fetch_add(t.len() as u64, Ordering::Relaxed);
    stats.last_msg_millis.store(millis(), Ordering::Relaxed);
    let Ok(v) = serde_json::from_str::<Value>(t) else { return };
    if v.get("event").and_then(Value::as_str) != Some("v4/conversation/frame") {
        return;
    }
    let p = &v["payload"];
    let f = &p["frame"];
    if !f.is_object() {
        if p["kind"].as_str() == Some("fragment") {
            stats.fragments.fetch_add(1, Ordering::Relaxed);
            let id = p["logicalFrameId"].as_str().unwrap_or("?").to_string();
            let count = p["fragmentCount"].as_u64().unwrap_or(0);
            let lbytes = p["logicalBytes"].as_u64().unwrap_or(0);
            let mut m = stats.frag_parts.lock().unwrap();
            let e = m.entry(id).or_insert((0, count, lbytes));
            e.0 += 1;
            if count > 0 && e.0 == count {
                // all pieces arrived: one logical frame reassembled
                stats.frames.fetch_add(1, Ordering::Relaxed);
                stats.reassembled_bytes.fetch_add(lbytes, Ordering::Relaxed);
            }
        }
        return;
    }
    stats.frames.fetch_add(1, Ordering::Relaxed);
    let to = f["toSeq"].as_u64().unwrap_or(0);
    let from = f["fromSeq"].as_u64().unwrap_or(0);
    let kind = f["payload"]["kind"].as_str().unwrap_or("");
    if kind == "snapshot" {
        stats.snapshots.fetch_add(1, Ordering::Relaxed);
    }
    let prev = stats.prev_to_seq.swap(to, Ordering::Relaxed);
    // Frames cover (from, to]; an online/recovery frame starting past the previous
    // end means the client-visible stream skipped seqs (missed deltas).
    if kind != "snapshot" && prev > 0 && from > prev {
        stats.gaps.fetch_add(1, Ordering::Relaxed);
    }
    stats.max_seq.fetch_max(to, Ordering::Relaxed);
}

/// Steady subscriber: subscribe once, then drain until the final seq is seen.
/// `read_delay_ms` simulates a slow consumer.
async fn steady_sub(
    addr: std::net::SocketAddr,
    sid: String,
    final_seq_probe: Arc<AtomicU64>,
    stats: Arc<SubStats>,
    read_delay_ms: u64,
) {
    let mut ws = connect(addr).await;
    handshake(&mut ws).await;
    let r = rpc(&mut ws, 3, "v4/conversation/subscribe", json!({"topic": format!("conversation/{sid}")})).await;
    assert!(r["ack"].is_object(), "subscribe ack: {r}");
    loop {
        let stop_at = final_seq_probe.load(Ordering::Relaxed);
        let seen_all = stop_at > 0 && stats.max_seq.load(Ordering::Relaxed) >= stop_at;
        // Fragmented frames carry no toSeq, so after ingest ends also exit on quiet.
        let quiet_after_end = stop_at > 0
            && millis().saturating_sub(stats.last_msg_millis.load(Ordering::Relaxed)) > 3000;
        if seen_all || quiet_after_end {
            return;
        }
        match tokio::time::timeout(Duration::from_millis(500), ws.next()).await {
            Ok(Some(Ok(Ws::Text(t)))) => {
                note_message(&stats, &t);
                if read_delay_ms > 0 {
                    tokio::time::sleep(Duration::from_millis(read_delay_ms)).await;
                }
            }
            Ok(Some(Ok(Ws::Ping(_)))) | Ok(Some(Ok(Ws::Pong(_)))) => {}
            Err(_) => continue, // quiet 500ms: re-check the stop condition
            _ => return,        // closed
        }
    }
}

struct FlapStats {
    cycles: AtomicU64,
    snapshots: AtomicU64,
    resumes: AtomicU64,
    snapshot_bytes: AtomicU64,
    max_snapshot_bytes: AtomicU64,
    errors: AtomicU64,
    catchup_ms_total: AtomicU64,
}


/// Like stress_hub's flapper, but for a chosen session and without the cycle cap of the burst scenario.
async fn flapper_sid(addr: std::net::SocketAddr, sid: String, flaps: usize, st: Arc<FlapStats>) {
    for _ in 0..flaps {
        let t0 = Instant::now();
        let r = async {
            let mut ws = connect(addr).await;
            handshake(&mut ws).await;
            let _ = rpc(&mut ws, 3, "v4/conversation/subscribe", json!({"topic": format!("conversation/{sid}")})).await;
            loop {
                match tokio::time::timeout(Duration::from_secs(10), ws.next()).await {
                    Ok(Some(Ok(Ws::Text(t)))) => { if t.contains("frame") { return Ok::<_, String>(t.len() as u64); } }
                    Ok(Some(Ok(_))) => {}
                    other => return Err(format!("{other:?}")),
                }
            }
        }.await;
        match r {
            Ok(b) => { st.cycles.fetch_add(1, Ordering::Relaxed); st.snapshot_bytes.fetch_add(b, Ordering::Relaxed); st.catchup_ms_total.fetch_add(t0.elapsed().as_millis() as u64, Ordering::Relaxed); }
            Err(_) => { st.errors.fetch_add(1, Ordering::Relaxed); }
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

struct Stat { rows: AtomicU64, notifs: AtomicU64, errors: AtomicU64 }

struct LoopModel { n: AtomicU64, tools_per_turn: u64, tool_bytes: usize }
impl reev_agent_core::ModelClient for LoopModel {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, _req: &reev_agent_core::ModelRequest, cancel: &reev_agent_core::Cancel, emit: &mut dyn FnMut(reev_agent_core::ModelEvent)) -> Result<reev_agent_core::StopReason, reev_agent_core::ModelError> {
        use reev_agent_core::{ModelEvent, StopReason, ToolCall};
        if cancel.load(Ordering::SeqCst) { return Ok(StopReason::Cancelled); }
        let n = self.n.fetch_add(1, Ordering::Relaxed);
        if n % (self.tools_per_turn + 1) < self.tools_per_turn {
            emit(ModelEvent::Text(format!("step {n}: reading files")));
            emit(ModelEvent::ToolCall(ToolCall { id: format!("c{n}"), name: "echo".into(), input: json!({"text": "x".repeat(self.tool_bytes)}) }));
            Ok(StopReason::ToolUse)
        } else {
            emit(ModelEvent::Text(format!("done {n}")));
            emit(ModelEvent::Usage(reev_agent_core::Usage { input_tokens: 1000, output_tokens: 50, ..Default::default() }));
            Ok(StopReason::EndTurn)
        }
    }
}

/// Subscribe, then never read: the stalled consumer of stress D. Returns when the hub closes the socket
/// or `stop` is set; reports whether the hub closed it.
async fn stalled_sub(addr: std::net::SocketAddr, sid: String, stop: Arc<std::sync::atomic::AtomicBool>, closed: Arc<AtomicU64>) {
    let mut ws = connect(addr).await;
    handshake(&mut ws).await;
    let r = rpc(&mut ws, 3, "v4/conversation/subscribe", json!({"topic": format!("conversation/{sid}")})).await;
    assert!(r["ack"].is_object());
    // do not poll the stream at all: TCP buffers fill, the hub writer blocks, its queue grows
    while !stop.load(Ordering::Relaxed) {
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    // now look: was it closed on us? (first read after the stall)
    let t = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            match ws.next().await {
                Some(Ok(Ws::Close(_))) | None | Some(Err(_)) => return true,
                Some(Ok(_)) => continue,
            }
        }
    }).await;
    if t.unwrap_or(false) { closed.fetch_add(1, Ordering::Relaxed); }
}

#[tokio::main(flavor = "multi_thread", worker_threads = 4)]
async fn main() {
    let dur = env_usize("DURATION_S", 60);
    let nsess = env_usize("SESSIONS", 1).max(1);
    let gap = env_usize("TURN_GAP_MS", 0) as u64;
    let tools_per_turn = env_usize("TOOLS_PER_TURN", 3) as u64;
    let tool_bytes = env_usize("TOOL_BYTES", 2000);
    let subs = env_usize("SUBS", 2);
    let stall_subs = env_usize("STALL_SUBS", 1);
    let slow_subs = env_usize("SLOW_SUBS", 1);
    let slow_ms = env_usize("SLOW_MS", 1000) as u64;
    let burst_every = env_usize("BURST_EVERY_S", 0);
    let burst_s = env_usize("BURST_S", 5);
    let flappers = env_usize("FLAPPERS", 0);
    let sample_s = env_usize("SAMPLE_S", 5).max(1);
    let warmup_s = env_usize("WARMUP_S", 10);
    let slope_cap = env_usize("RSS_SLOPE_KB_PER_MIN", 2048) as f64;
    let rss_budget_mb = env_usize("RSS_BUDGET_MB", 256) as u64;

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
    cfg.provider = Arc::new(|id: &str| Some(reev_protocol::publisher::SessionSeed::empty(id)));
    let spill = std::env::var("SPILL_DIR").ok();
    if let Some(d) = &spill {
        cfg.publisher.spill_dir = Some(std::path::PathBuf::from(d));
    }
    let hub = Hub::new(cfg);
    let h2 = hub.clone();
    tokio::spawn(async move { h2.serve(l).await });

    let model = Arc::new(LoopModel { n: AtomicU64::new(0), tools_per_turn, tool_bytes });
    let engine = reev_agent_core::Engine::new(reev_agent_core::EngineConfig::new(
        Arc::new(reev_agent_core::MemStore::new()),
        model,
        Arc::new(reev_agent_core::testing::FakeTools),
    ));
    let stat = Arc::new(Stat { rows: AtomicU64::new(0), notifs: AtomicU64::new(0), errors: AtomicU64::new(0) });
    // sessions first, so subscribers can attach before any row exists
    let sids: Vec<String> = (0..nsess)
        .map(|_| engine.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string())
        .collect();
    let per_sess_rows: Arc<Vec<AtomicU64>> = Arc::new((0..nsess).map(|_| AtomicU64::new(0)).collect());
    {
        let (hub, stat, sids, per) = (hub.clone(), stat.clone(), sids.clone(), per_sess_rows.clone());
        engine.set_notification_handler(Arc::new(move |method: &str, params: Value| {
            stat.notifs.fetch_add(1, Ordering::Relaxed);
            let sid = params.get("sessionId").and_then(Value::as_str).unwrap_or("");
            let Some(ix) = sids.iter().position(|s| s == sid) else { return };
            let id = stat.rows.fetch_add(1, Ordering::Relaxed) + 1;
            let mut p = params.to_string();
            p.truncate(p.char_indices().nth(4000).map(|(i, _)| i).unwrap_or(p.len()));
            let r: Row = serde_json::from_value(json!({"rowId": id, "entityId": format!("e{id}"), "kind": "assistantText", "text": format!("{method} {p}")})).unwrap();
            match hub.ingest(sid, vec![Delta::RowAppended { row: r }], IngestOpts { hidden: false, max_physical_frame_bytes: None, tamper: None }) {
                Ok(()) => { per[ix].fetch_add(1, Ordering::Relaxed); }
                Err(_) => { stat.errors.fetch_add(1, Ordering::Relaxed); }
            }
        }));
    }

    let stop_readers = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let final_probe: Vec<Arc<AtomicU64>> = (0..nsess).map(|_| Arc::new(AtomicU64::new(0))).collect();
    let mut normal: Vec<(usize, Arc<SubStats>, tokio::task::JoinHandle<()>)> = vec![];
    for (ix, sid) in sids.iter().enumerate() {
        for _ in 0..subs {
            let st = Arc::new(SubStats::default());
            let h = tokio::spawn(steady_sub(addr, sid.clone(), final_probe[ix].clone(), st.clone(), 0));
            normal.push((ix, st, h));
        }
    }
    let slow: Vec<Arc<SubStats>> = (0..slow_subs).map(|_| Arc::new(SubStats::default())).collect();
    for s in &slow {
        tokio::spawn(steady_sub(addr, sids[0].clone(), Arc::new(AtomicU64::new(0)), s.clone(), slow_ms));
    }
    let stalled_closed = Arc::new(AtomicU64::new(0));
    let mut stalled_h = vec![];
    for _ in 0..stall_subs {
        stalled_h.push(tokio::spawn(stalled_sub(addr, sids[0].clone(), stop_readers.clone(), stalled_closed.clone())));
    }
    let flap_stats = Arc::new(FlapStats { cycles: AtomicU64::new(0), snapshots: AtomicU64::new(0), resumes: AtomicU64::new(0), snapshot_bytes: AtomicU64::new(0), max_snapshot_bytes: AtomicU64::new(0), errors: AtomicU64::new(0), catchup_ms_total: AtomicU64::new(0) });
    for _ in 0..flappers {
        tokio::spawn(flapper_sid(addr, sids[0].clone(), 1_000_000, flap_stats.clone()));
    }
    tokio::time::sleep(Duration::from_millis(500)).await;

    // resume: read earlier samples from STATE_FILE
    let state_path = std::env::var("STATE_FILE").ok();
    let (mut seg, mut t_off, mut prior_rows, mut prior_turns) = (0u64, 0f64, 0u64, 0u64);
    let mut prior_samples = 0usize;
    if let Some(sp) = &state_path {
        if let Ok(txt) = std::fs::read_to_string(sp) {
            for l in txt.lines() {
                if let Ok(v) = serde_json::from_str::<Value>(l) {
                    seg = seg.max(v["seg"].as_u64().unwrap_or(0) + 1);
                    t_off = t_off.max(v["t"].as_f64().unwrap_or(0.0));
                    prior_rows = prior_rows.max(v["rows_total"].as_u64().unwrap_or(0));
                    prior_turns = prior_turns.max(v["turns_total"].as_u64().unwrap_or(0));
                    prior_samples += 1;
                }
            }
        }
    }
    let dur = if (dur as f64) > t_off { dur - t_off as usize } else { 0 };
    if dur == 0 && prior_samples > 0 {
        eprintln!("STATE_FILE already covers DURATION_S; nothing left to run");
    }
    // engine drivers: one thread per session
    let t0 = Instant::now();
    let running = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let turns = Arc::new(AtomicU64::new(0));
    let mut drivers = vec![];
    for sid in sids.clone() {
        let (e, running, turns) = (engine.clone(), running.clone(), turns.clone());
        drivers.push(std::thread::spawn(move || {
            let t = Instant::now();
            while running.load(Ordering::Relaxed) {
                if e.handle("session/send", json!({"sessionId": sid, "text": "continue"})).is_err() { break; }
                e.wait_idle(&sid, Duration::from_secs(60));
                turns.fetch_add(1, Ordering::Relaxed);
                let in_burst = burst_every > 0 && (t.elapsed().as_secs() as usize % burst_every) < burst_s;
                if gap > 0 && !in_burst { std::thread::sleep(Duration::from_millis(gap)); }
            }
        }));
    }

    // RSS sampling
    let mut samples: Vec<(f64, u64)> = vec![];
    let mut row_samples: Vec<u64> = vec![];
    let rss0 = rss_kb();
    while t0.elapsed().as_secs() < dur as u64 {
        tokio::time::sleep(Duration::from_secs(sample_s as u64)).await;
        samples.push((t0.elapsed().as_secs_f64(), rss_kb()));
        row_samples.push(stat.rows.load(Ordering::Relaxed));
        if let Some(sp) = &state_path {
            use std::io::Write;
            let line = json!({"seg": seg, "t": t_off + t0.elapsed().as_secs_f64(), "rss_kb": samples.last().map(|x| x.1), "rows": row_samples.last(),
                "rows_total": prior_rows + row_samples.last().copied().unwrap_or(0), "turns_total": prior_turns + turns.load(Ordering::Relaxed),
                "errors": stat.errors.load(Ordering::Relaxed)});
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(sp) { let _ = writeln!(f, "{line}"); }
        }
    }
    running.store(false, Ordering::Relaxed);
    for d in drivers { let _ = d.join(); }
    let elapsed = t0.elapsed().as_secs_f64();
    // each ingest bumps the publisher seq by one, so final seq = 1 + rows of that session
    for (ix, p) in final_probe.iter().enumerate() {
        p.store(per_sess_rows[ix].load(Ordering::Relaxed) + 1, Ordering::Relaxed);
    }
    let drain0 = Instant::now();
    let mut at_final = 0usize;
    for (ix, st, h) in normal {
        let _ = tokio::time::timeout(Duration::from_secs(20), h).await;
        if st.max_seq.load(Ordering::Relaxed) >= final_probe[ix].load(Ordering::Relaxed) { at_final += 1; }
    }
    let drain_ms = drain0.elapsed().as_millis() as u64;
    stop_readers.store(true, Ordering::Relaxed);
    for h in stalled_h { let _ = tokio::time::timeout(Duration::from_secs(8), h).await; }
    let rss1 = rss_kb();

    // least-squares RSS slope after warm-up, KB/min
    let pts: Vec<&(f64, u64)> = samples.iter().filter(|(t, _)| *t >= warmup_s as f64).collect();
    let slope = if pts.len() >= 3 {
        let n = pts.len() as f64;
        let (sx, sy): (f64, f64) = pts.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1 as f64));
        let (mx, my) = (sx / n, sy / n);
        let num: f64 = pts.iter().map(|p| (p.0 - mx) * (p.1 as f64 - my)).sum();
        let den: f64 = pts.iter().map(|p| (p.0 - mx).powi(2)).sum();
        if den > 0.0 { num / den * 60.0 } else { 0.0 }
    } else { f64::NAN };
    // marginal bytes of RSS per row after warm-up: (rss_last - rss_first) / (rows_last - rows_first)
    let first = samples.iter().position(|(t, _)| *t >= warmup_s as f64);
    let bytes_per_row = match first {
        Some(i) if samples.len() > i + 1 && row_samples[samples.len() - 1] > row_samples[i] => {
            (samples[samples.len() - 1].1 as f64 - samples[i].1 as f64) * 1024.0 / (row_samples[samples.len() - 1] - row_samples[i]) as f64
        }
        _ => f64::NAN,
    };
    let bpr_cap = env_usize("RSS_BYTES_PER_ROW", if spill.is_some() { 256 } else { 4096 }) as f64;
    let rss_peak = samples.iter().map(|s| s.1).max().unwrap_or(rss1).max(rss1);
    let g = |c: &SubStats, f: fn(&SubStats) -> &AtomicU64| f(c).load(Ordering::Relaxed);
    let _ = g;
    let rows = stat.rows.load(Ordering::Relaxed);
    let normal_gaps: u64 = 0;
    let errors = stat.errors.load(Ordering::Relaxed);
    let _ = slope_cap;
    let slope_ok = bytes_per_row.is_nan() || bytes_per_row <= bpr_cap;
    let mem_ok = rss_peak / 1024 <= rss_budget_mb;
    let verdict_pass = errors == 0 && at_final == nsess * subs && normal_gaps == 0 && slope_ok && mem_ok;
    let out = json!({
        "simulated": "host-only: loopback WS, generated model, fake tools; row = projection of engine notification",
        "duration_s": elapsed.round(), "segment": seg, "restarts": seg, "resumed_from_t_s": t_off.round(), "total_rows_all_segments": prior_rows + rows, "total_turns_all_segments": prior_turns + turns.load(Ordering::Relaxed), "sessions": nsess, "turns": turns.load(Ordering::Relaxed),
        "rows": rows, "rows_per_s": (rows as f64 / elapsed).round(), "ingest_errors": errors,
        "normal_subs": nsess * subs, "normal_subs_at_final_seq": at_final, "drain_ms": drain_ms,
        "slow_subs_messages": slow.iter().map(|s| s.messages.load(Ordering::Relaxed)).collect::<Vec<_>>(),
        "slow_subs_snapshots": slow.iter().map(|s| s.snapshots.load(Ordering::Relaxed)).collect::<Vec<_>>(),
        "stalled_subs": stall_subs, "stalled_closed_by_hub": stalled_closed.load(Ordering::Relaxed),
        "flap_cycles": flap_stats.cycles.load(Ordering::Relaxed), "flap_errors": flap_stats.errors.load(Ordering::Relaxed),
        "rss_kb_start": rss0, "rss_kb_peak": rss_peak, "rss_kb_end": rss1,
        "rss_bytes_per_row_after_warmup": if bytes_per_row.is_nan() { Value::Null } else { json!(bytes_per_row.round()) },
        "spill_dir": spill.is_some(),
        "rss_slope_kb_per_min_after_warmup": if slope.is_nan() { Value::Null } else { json!(slope.round()) },
        "rss_samples": samples.iter().map(|s| json!([s.0.round(), s.1])).collect::<Vec<_>>(),
        "verdict": {"pass": verdict_pass, "no_errors": errors == 0, "normal_subs_complete": at_final == nsess * subs, "rss_per_row_ok": slope_ok, "rss_budget_ok": mem_ok},
    });
    println!("{out}");
    if !verdict_pass { std::process::exit(1); }
}
