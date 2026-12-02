//! Host-only hub stress: burst row ingest + reconnect storms over a loopback WebSocket.
//!
//! Run: `cargo run --release -p reev-protocol --example stress_hub`
//!
//! Simulated load, no mobile client: K steady subscribers + F flapping reconnectors on
//! loopback WS, host-side ingest at RATE rows/s. Prints one JSON summary line at the end.
//! Knobs (env): SCENARIO (burst|slow|bigrows|multisession, default burst), RATE (rows/s, default 1000;
//!   2000 for slow/multisession), CAP_KB (per-conn outbound queue cap, default 4096; 256 for slow
//!   so the cap trips), SLOW_MS (slow-reader delay, default 2000), PING_MS/PONG_MS (keepalive
//!   override for slow: 500/30000 — a stuffed conn pipe delays pings behind data, so keepalive
//!   would otherwise kill the conn before the cap trips; the Close itself is never wire-delivered
//!   because the per-conn task parks on the blocked socket write — see SOAK_PLAN scenario D),
//! bigrows default 50), BURST_S (default 20), STORM_S (default 10), SUBS (default 4),
//! FLAPPERS (default 3), FLAPS (default 30), ROW_BYTES (bigrows row text size, default
//! 100_000), SPILL_DIR (optional: enables resident_row_cap=2000 with a disk spill).
//!
//! Scenarios:
//!   burst   - 1000 rows/s burst, then a reconnect storm during continued ingest.
//!   slow    - one subscriber reads 1 msg/200ms during a 1000 rows/s burst: measures
//!             outbound backpressure behavior on the hub (see SOAK_PLAN.md).
//!   bigrows - ROW_BYTES-sized rows (large tool outputs): forces multi-fragment frames.
//!   multisession - SESS sessions x one subscriber each, round-robin ingest; checks
//!             per-session seq continuity and cross-talk (frames on the wrong topic).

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
type Conn = tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>;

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

/// `recv_buf` pins the client TCP receive buffer (SO_RCVBUF). On loopback the kernel
/// buffers otherwise absorb megabytes, so a slow reader never produces server-side
/// backpressure and the per-conn cap never trips. A pinned tiny buffer makes ws.send
/// on the hub block, which is what fills the ConnTx queue.
async fn connect(addr: std::net::SocketAddr, recv_buf: Option<usize>) -> Conn {
    let sock = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None).unwrap();
    if let Some(b) = recv_buf {
        sock.set_recv_buffer_size(b).unwrap();
    }
    sock.connect(&socket2::SockAddr::from(addr)).unwrap(); // loopback: instant
    sock.set_nonblocking(true).unwrap();
    let stream = tokio::net::TcpStream::from_std(sock.into()).unwrap();
    let mut req = format!("ws://{addr}/ws").into_client_request().unwrap();
    req.headers_mut()
        .insert("authorization", format!("Bearer {TOKEN}").parse().unwrap());
    tokio_tungstenite::client_async(req, stream).await.unwrap().0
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
    crosstalk: AtomicU64,
    /// WS closed by the peer before the stop condition (e.g. slow-consumer close).
    closed: AtomicU64,
    last_msg_millis: AtomicU64,
    frag_parts: std::sync::Mutex<std::collections::HashMap<String, (u64, u64, u64)>>, // id -> (seen, count, logicalBytes)
}

fn millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn note_message(stats: &SubStats, t: &str, expect_topic: &str) {
    stats.messages.fetch_add(1, Ordering::Relaxed);
    stats.bytes.fetch_add(t.len() as u64, Ordering::Relaxed);
    stats.last_msg_millis.store(millis(), Ordering::Relaxed);
    let Ok(v) = serde_json::from_str::<Value>(t) else { return };
    if v.get("event").and_then(Value::as_str) != Some("v4/conversation/frame") {
        return;
    }
    let p = &v["payload"];
    // per-session isolation: any frame addressed to another session's topic is cross-talk
    let topic = if p["frame"].is_object() { p["frame"]["topic"].as_str() } else { p["topic"].as_str() };
    if topic.is_some_and(|tp| tp != expect_topic) {
        stats.crosstalk.fetch_add(1, Ordering::Relaxed);
    }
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
    final_seq_probe: Arc<AtomicU64>,
    stats: Arc<SubStats>,
    read_delay_ms: u64,
    topic: String,
    recv_buf: Option<usize>,
) {
    let mut ws = connect(addr, recv_buf).await;
    handshake(&mut ws).await;
    let r = rpc(&mut ws, 3, "v4/conversation/subscribe", json!({"topic": topic})).await;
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
                note_message(&stats, &t, &topic);
                if read_delay_ms > 0 {
                    tokio::time::sleep(Duration::from_millis(read_delay_ms)).await;
                }
            }
            // Pong actively: tungstenite only flushes a queued pong on the next write, which a
            // read-only client never performs, so the hub would keepalive-kill it.
            Ok(Some(Ok(Ws::Ping(p)))) => {
                let _ = ws.send(Ws::Pong(p)).await;
            }
            Ok(Some(Ok(Ws::Pong(_)))) => {}
            Err(_) => continue, // quiet 500ms: re-check the stop condition
            _ => {
                stats.closed.store(1, Ordering::Relaxed);
                return;
            } // closed by peer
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

/// Reconnect storm client: connect -> handshake -> subscribe -> read first frame -> drop.
/// Even cycles resume from the previous frame's toSeq; odd cycles force a fresh snapshot.
async fn flapper(addr: std::net::SocketAddr, flaps: usize, st: Arc<FlapStats>) {
    let mut last_base: Option<Value> = None;
    for i in 0..flaps {
        let t0 = Instant::now();
        let r = async {
            let mut ws = connect(addr, None).await;
            handshake(&mut ws).await;
            let mut params = json!({"topic": "conversation/s1"});
            if i % 2 == 0 {
                if let Some(b) = &last_base {
                    params["base"] = b.clone();
                }
            }
            let r = rpc(&mut ws, 3, "v4/conversation/subscribe", params).await;
            let ack = &r["ack"];
            let log_epoch = ack["logEpoch"].clone();
            // first frame after the ACK tells snapshot vs resume; its toSeq becomes the
            // base for the next resume, like a real client applying frames.
            let mut bytes = 0u64;
            let (first_kind, first_to_seq) = loop {
                match tokio::time::timeout(Duration::from_secs(10), ws.next()).await {
                    Ok(Some(Ok(Ws::Text(t)))) => {
                        bytes += t.len() as u64;
                        let v: Value = serde_json::from_str(&t).unwrap();
                        let f = &v["payload"]["frame"];
                        if f.is_object() {
                            break (
                                f["payload"]["kind"].as_str().unwrap_or("?").to_string(),
                                f["toSeq"].as_u64().unwrap_or(0),
                            );
                        }
                    }
                    Ok(Some(Ok(Ws::Ping(_)))) | Ok(Some(Ok(Ws::Pong(_)))) => {}
                    other => return Err(format!("flap read: {other:?}")),
                }
            };
            last_base = Some(json!({"logEpoch": log_epoch, "seq": first_to_seq}));
            Ok::<_, String>((first_kind, bytes))
        }
        .await;
        match r {
            Ok((kind, bytes)) => {
                st.cycles.fetch_add(1, Ordering::Relaxed);
                st.catchup_ms_total.fetch_add(t0.elapsed().as_millis() as u64, Ordering::Relaxed);
                if kind == "snapshot" {
                    st.snapshots.fetch_add(1, Ordering::Relaxed);
                    st.snapshot_bytes.fetch_add(bytes, Ordering::Relaxed);
                    st.max_snapshot_bytes.fetch_max(bytes, Ordering::Relaxed);
                } else {
                    st.resumes.fetch_add(1, Ordering::Relaxed);
                }
            }
            Err(_) => {
                st.errors.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}

#[tokio::main(flavor = "multi_thread", worker_threads = 4)]
async fn main() {
    let scenario = std::env::var("SCENARIO").unwrap_or_else(|_| "burst".into());
    let (def_rate, def_burst, def_storm, def_row_bytes) = match scenario.as_str() {
        "bigrows" => (50, 6, 0, 100_000),
        "slow" => (2000, 12, 0, 0),
        "multisession" => (2000, 12, 0, 0),
        _ => (1000, 20, 10, 0),
    };
    let rate = env_usize("RATE", def_rate);
    let burst_s = env_usize("BURST_S", def_burst);
    let storm_s = env_usize("STORM_S", def_storm);
    let row_bytes = env_usize("ROW_BYTES", def_row_bytes);
    let sessions = env_usize("SESS", 20);
    let subs = env_usize("SUBS", if scenario == "multisession" { sessions } else { 4 });
    let flappers = env_usize("FLAPPERS", 3);
    // Per-connection outbound byte cap (WS delta-32). Scenario `slow` defaults it low so the
    // capped queue actually trips; 4096 reproduces the hub default.
    let cap_kb = env_usize("CAP_KB", if scenario == "slow" { 256 } else { 4096 });
    // Slow-consumer read delay. With a small cap the reader must be slow enough that the
    // queue never drains below cap/2 between overflows, or the strike resets and the close
    // path never fires; 2000ms exercises drop -> resync -> close deterministically.
    let slow_ms = env_usize("SLOW_MS", 2000);
    let flaps = env_usize("FLAPS", 30);
    let spill_dir = std::env::var("SPILL_DIR").ok().map(std::path::PathBuf::from);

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
    cfg.conn_queue_cap_bytes = cap_kb << 10;
    // Slow-cap runs must observe the conn close within the run: the Close signal shares the
    // stalled per-conn pipe, so in practice the conn only dies via keepalive. Shorten it.
    if scenario == "slow" {
        cfg.keepalive_ping_ms = env_usize("PING_MS", 500) as u64;
        cfg.pong_timeout_ms = env_usize("PONG_MS", 30000) as u64;
    }
    let hub_events = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    {
        let ev = hub_events.clone();
        cfg.on_event = Some(std::sync::Arc::new(move |v: Value| {
            let k = v["ev"].as_str().unwrap_or("");
            if k == "conn_queue_drop" || k == "keepalive_timeout" {
                ev.lock().unwrap().push(v);
            }
        }));
    }
    cfg.provider = Arc::new(|id: &str| Some(reev_protocol::publisher::SessionSeed::empty(id)));
    if let Some(d) = &spill_dir {
        cfg.publisher.spill_dir = Some(d.clone());
    }
    let hub = Hub::new(cfg);
    let h2 = hub.clone();
    tokio::spawn(async move { h2.serve(l).await });

    let rss0 = rss_kb();
    let final_seq_probe = Arc::new(AtomicU64::new(0));
    let mk = || Arc::new(SubStats::default());
    let sub_stats: Vec<Arc<SubStats>> = (0..subs).map(|_| mk()).collect();
    let mut sub_handles = vec![];
    for s in &sub_stats {
        let topic = if scenario == "multisession" {
            format!("conversation/s{}", sub_handles.len())
        } else {
            "conversation/s1".to_string()
        };
        sub_handles.push(tokio::spawn(steady_sub(addr, final_seq_probe.clone(), s.clone(), 0, topic, None)));
    }
    // Slow-consumer subscriber for the `slow` scenario: 1 message per 200ms.
    let slow_stats = mk();
    if scenario == "slow" {
        let fp = final_seq_probe.clone();
        let ss = slow_stats.clone();
        tokio::spawn(async move { steady_sub(addr, fp, ss, slow_ms as u64, "conversation/s1".into(), Some(8192)).await });
    }
    tokio::time::sleep(Duration::from_millis(300)).await; // all subs attached

    // Ingest at `rate` rows/s: batches of 50, evenly spaced.
    let batch = 50usize.min(rate);
    let ticks_per_s = (rate / batch).max(1);
    let total_s = burst_s + storm_s;
    let total_rows = rate * total_s;
    let flap_stats = Arc::new(FlapStats {
        cycles: AtomicU64::new(0),
        snapshots: AtomicU64::new(0),
        resumes: AtomicU64::new(0),
        snapshot_bytes: AtomicU64::new(0),
        max_snapshot_bytes: AtomicU64::new(0),
        errors: AtomicU64::new(0),
        catchup_ms_total: AtomicU64::new(0),
    });
    let mut flap_handles = vec![];
    let t0 = Instant::now();
    let mut row_ids = vec![1u64; sessions];
    let mut interval = tokio::time::interval(Duration::from_millis((1000 / ticks_per_s) as u64));
    let mut storm_started = false;
    for tick in 0..(ticks_per_s * total_s) {
        interval.tick().await;
        if storm_s > 0 && !storm_started && tick >= ticks_per_s * burst_s {
            storm_started = true;
            for _ in 0..flappers {
                flap_handles.push(tokio::spawn(flapper(addr, flaps, flap_stats.clone())));
            }
        }
        // Non-multisession scenarios subscribe to conversation/s1, so ingest there.
        let si = if scenario == "multisession" { tick % sessions } else { 1 };
        let deltas: Vec<Delta> = (0..batch)
            .map(|_| {
                let r = Delta::RowAppended { row: row(row_ids[si], row_bytes) };
                row_ids[si] += 1;
                r
            })
            .collect();
        hub.ingest(&format!("s{si}"), deltas, IngestOpts { hidden: false, max_physical_frame_bytes: None, tamper: None })
            .unwrap();
    }
    let ingest_elapsed = t0.elapsed();
    // Publisher seq starts at 1 and each ingest call bumps it once, so the final seq is
    // 1 + number of ingest calls; subs exit once their max observed toSeq reaches it.
    let final_seq = if scenario == "multisession" {
        (ticks_per_s * total_s / sessions) as u64 + 1
    } else {
        (ticks_per_s * total_s) as u64 + 1
    };
    final_seq_probe.store(final_seq, Ordering::Relaxed);

    let drain0 = Instant::now();
    for h in sub_handles {
        let _ = h.await;
    }
    let drain_ms = drain0.elapsed().as_millis() as u64;
    // The slow sub is not expected to catch up; give it a beat, then just read its stats.
    if scenario == "slow" {
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    for h in flap_handles {
        let _ = h.await;
    }
    let rss1 = rss_kb();

    let g = |c: &SubStats, f: fn(&SubStats) -> &AtomicU64| f(c).load(Ordering::Relaxed);
    let out = json!({
        "scenario": scenario,
        "simulated": "host-only loopback WS, no mobile client",
        "rate_target_rows_per_s": rate,
        "rate_actual_rows_per_s": (total_rows as f64 / ingest_elapsed.as_secs_f64()).round() as u64,
        "rows_ingested": total_rows,
        "row_bytes": row_bytes,
        "ingest_elapsed_s": ingest_elapsed.as_secs_f64().round(),
        "subs": subs,
        "sub_messages_total": sub_stats.iter().map(|c| g(c, |c| &c.messages)).sum::<u64>(),
        "sub_bytes_total": sub_stats.iter().map(|c| g(c, |c| &c.bytes)).sum::<u64>(),
        "sub_frames_total": sub_stats.iter().map(|c| g(c, |c| &c.frames)).sum::<u64>(),
        "sub_fragments_total": sub_stats.iter().map(|c| g(c, |c| &c.fragments)).sum::<u64>(),
        "sub_reassembled_bytes_total": sub_stats.iter().map(|c| g(c, |c| &c.reassembled_bytes)).sum::<u64>(),
        "sub_snapshots_total": sub_stats.iter().map(|c| g(c, |c| &c.snapshots)).sum::<u64>(),
        "sub_gaps_total": sub_stats.iter().map(|c| g(c, |c| &c.gaps)).sum::<u64>(),
        "subs_at_final_seq": sub_stats.iter().filter(|c| c.max_seq.load(Ordering::Relaxed) >= final_seq).count(),
        "final_seq": final_seq,
        "drain_ms": drain_ms,
        "flap_cycles": flap_stats.cycles.load(Ordering::Relaxed),
        "flap_snapshots": flap_stats.snapshots.load(Ordering::Relaxed),
        "flap_resumes": flap_stats.resumes.load(Ordering::Relaxed),
        "flap_errors": flap_stats.errors.load(Ordering::Relaxed),
        "flap_avg_catchup_ms": flap_stats.catchup_ms_total.load(Ordering::Relaxed) / flap_stats.cycles.load(Ordering::Relaxed).max(1),
        "snapshot_bytes_avg": flap_stats.snapshot_bytes.load(Ordering::Relaxed) / flap_stats.snapshots.load(Ordering::Relaxed).max(1),
        "snapshot_bytes_max": flap_stats.max_snapshot_bytes.load(Ordering::Relaxed),
        "rss_kb_start": rss0,
        "rss_kb_end": rss1,
        "spill_dir": spill_dir.is_some(),
        "conn_queue_cap_kb": cap_kb,
        "slow_sub": scenario == "slow",
        "slow_sub_read_ms": if scenario == "slow" { slow_ms } else { 0 },
        "slow_sub_messages": slow_stats.messages.load(Ordering::Relaxed),
        "slow_sub_max_seq": slow_stats.max_seq.load(Ordering::Relaxed),
        "slow_sub_snapshots": slow_stats.snapshots.load(Ordering::Relaxed),
        "slow_sub_resyncs": slow_stats.snapshots.load(Ordering::Relaxed).saturating_sub(1),
        "slow_sub_closed": slow_stats.closed.load(Ordering::Relaxed),
        "slow_sub_gaps": slow_stats.gaps.load(Ordering::Relaxed),
        "sessions": sessions,
        "sub_crosstalk_total": sub_stats.iter().map(|c| g(c, |c| &c.crosstalk)).sum::<u64>(),
        "last_row": row_ids[0] - 1,
    });
    println!("{out}");

    // Regression gate for the capped-queue path (WS delta-32): with a small cap the stalled
    // reader must force one drop -> resync, then Close once the queue refills past the cap
    // without draining below half of it. Asserted on hub events: the resync snapshot and the
    // Close itself are queued behind the stuffed conn pipe, so the client cannot observe
    // them; steady subs must be unaffected.
    if scenario == "slow" {
        let evs = hub_events.lock().unwrap();
        let drops: Vec<&str> = evs
            .iter()
            .filter(|v| v["ev"] == "conn_queue_drop")
            .map(|v| v["kind"].as_str().unwrap_or("?"))
            .collect();
        let resyncs = drops.iter().filter(|k| **k == "resync").count();
        let first_resync = drops.iter().position(|k| *k == "resync");
        let close_after = first_resync
            .map(|i| drops[i..].contains(&"close"))
            .unwrap_or(false);
        let keepalive = evs.iter().any(|v| v["ev"] == "keepalive_timeout");
        let subs_ok = out["subs_at_final_seq"].as_u64() == Some(subs as u64)
            && out["sub_gaps_total"].as_u64() == Some(0);
        let ok = resyncs >= 1 && close_after && subs_ok;
        eprintln!(
            "assert slow-cap: resyncs={resyncs} close_after_resync={close_after} keepalive_timeout={keepalive} client_saw_close={} steady_subs_ok={subs_ok} => {}",
            slow_stats.closed.load(Ordering::Relaxed),
            if ok { "PASS" } else { "FAIL" }
        );
        if !ok {
            std::process::exit(1);
        }
    }
}
