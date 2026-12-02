//! `system` channel: port of the original `system/systemService.ts`.
//! `info` (homedir+platform), `listIntegratedTerminalShells` (Windows-only in the
//! original; returns [] elsewhere), and `probeIntranet` with the same normalization
//! (attempts 1-3 default 2, timeout clamp 100..10_000 default 800, port default 22),
//! per-target retry, and strategy/result aggregation.
use super::{svc_err, Service, SvcResult};
use serde_json::{json, Value};
use std::io::Read;
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

const DEFAULT_PROBE_TIMEOUT_MS: u64 = 800;
const DEFAULT_PROBE_ATTEMPTS: u64 = 2;
const MAX_PROBE_ATTEMPTS: u64 = 3;
const DEFAULT_PROBE_PORT: u64 = 22;

fn serr(msg: String) -> (String, String) {
    svc_err("fault.system.failed", &msg)
}

pub struct SystemService {
    agent: ureq::Agent,
}

impl Default for SystemService {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemService {
    pub fn new() -> Self {
        Self {
            agent: ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_millis(10_000))
                .timeout_read(Duration::from_millis(10_000))
                .build(),
        }
    }

    fn tcp_probe(host: &str, port: u16, timeout_ms: u64) -> Result<u128, String> {
        let started = Instant::now();
        let timeout = Duration::from_millis(timeout_ms);
        let mut last_err = String::new();
        let addrs = (host, port)
            .to_socket_addrs()
            .map_err(|e| e.to_string())?;
        for addr in addrs {
            match TcpStream::connect_timeout(&addr, timeout) {
                Ok(_) => return Ok(started.elapsed().as_millis()),
                Err(e) => {
                    last_err = if started.elapsed() >= timeout {
                        format!("timeout({timeout_ms}ms)")
                    } else {
                        e.to_string()
                    };
                }
            }
        }
        if started.elapsed() >= timeout && last_err.is_empty() {
            return Err(format!("timeout({timeout_ms}ms)"));
        }
        Err(last_err)
    }

    fn service_probe(&self, url: &str, timeout_ms: u64, token: Option<&str>) -> Result<(u128, Option<String>), String> {
        let started = Instant::now();
        let mut req = self
            .agent
            .get(url)
            .timeout(Duration::from_millis(timeout_ms));
        if let Some(t) = token {
            req = req.set("x-zcode-intranet-token", t);
        }
        let resp = req.call().map_err(|e| match e {
            ureq::Error::Status(code, _) => format!("HTTP {code}"),
            ureq::Error::Transport(t) => {
                let msg = t.to_string();
                if started.elapsed() >= Duration::from_millis(timeout_ms) {
                    format!("timeout({timeout_ms}ms)")
                } else {
                    msg
                }
            }
        })?;
        let mut body = String::new();
        resp.into_reader()
            .take(1024 * 1024)
            .read_to_string(&mut body)
            .map_err(|e| e.to_string())?;
        let parsed: Value = serde_json::from_str(&body).map_err(|_| "invalid service response".to_string())?;
        let ok = parsed
            .get("ok")
            .and_then(Value::as_bool)
            .ok_or("invalid service response: missing ok")?;
        if !ok {
            return Err("service returned ok=false".into());
        }
        let marker = parsed.get("marker").and_then(Value::as_str).map(str::to_string);
        Ok((started.elapsed().as_millis(), marker))
    }

    fn probe_intranet(&self, p: &Value) -> Result<Value, String> {
        let o = p.as_object().ok_or("params")?;
        let targets = o
            .get("targets")
            .and_then(Value::as_array)
            .ok_or("targets")?;
        let attempts = o
            .get("attempts")
            .and_then(Value::as_u64)
            .map(|n| n.clamp(1, MAX_PROBE_ATTEMPTS))
            .unwrap_or(DEFAULT_PROBE_ATTEMPTS);

        // Normalize targets (original normalizeProbeTarget; invalid entries dropped).
        enum T {
            Tcp { id: String, host: String, port: u16, timeout_ms: u64 },
            Service { id: String, url: String, marker: Option<String>, token: Option<String>, timeout_ms: u64 },
        }
        let norm_timeout = |v: Option<u64>| v.map(|n| n.clamp(100, 10_000)).unwrap_or(DEFAULT_PROBE_TIMEOUT_MS);
        let mut normalized: Vec<T> = vec![];
        for t in targets {
            let kind = t.get("kind").and_then(Value::as_str).unwrap_or("tcp");
            if kind == "service" {
                let url = t.get("url").and_then(Value::as_str).unwrap_or("").trim();
                if url.is_empty() || !(url.starts_with("http://") || url.starts_with("https://")) {
                    continue;
                }
                let id = t
                    .get("id")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| url.to_string());
                normalized.push(T::Service {
                    id,
                    url: url.to_string(),
                    marker: t.get("expectedMarker").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string),
                    token: t.get("token").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string),
                    timeout_ms: norm_timeout(t.get("timeoutMs").and_then(Value::as_u64)),
                });
            } else {
                let host = t.get("host").and_then(Value::as_str).unwrap_or("").trim();
                if host.is_empty() {
                    continue;
                }
                let port = t
                    .get("port")
                    .and_then(Value::as_u64)
                    .filter(|p| (1..=65535).contains(p))
                    .unwrap_or(DEFAULT_PROBE_PORT) as u16;
                let id = t
                    .get("id")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("{host}:{port}"));
                normalized.push(T::Tcp {
                    id,
                    host: host.to_string(),
                    port,
                    timeout_ms: norm_timeout(t.get("timeoutMs").and_then(Value::as_u64)),
                });
            }
        }

        let total = normalized.len();
        let required = o
            .get("requiredSuccessCount")
            .and_then(Value::as_u64)
            .map(|n| n.clamp(1, total.max(1) as u64))
            .unwrap_or(1);

        let mut results: Vec<Value> = vec![];
        let mut tcp_only = total > 0;
        let mut service_only = total > 0;
        for t in &normalized {
            match t {
                T::Tcp { id, host, port, timeout_ms } => {
                    service_only = false;
                    let mut attempt = 0;
                    let mut last_err = String::new();
                    let mut ok_latency = None;
                    while attempt < attempts {
                        attempt += 1;
                        match Self::tcp_probe(host, *port, *timeout_ms) {
                            Ok(lat) => {
                                ok_latency = Some(lat);
                                break;
                            }
                            Err(e) => last_err = e,
                        }
                    }
                    results.push(match ok_latency {
                        Some(lat) => json!({
                            "targetId": id, "kind": "tcp", "host": host, "port": port,
                            "reachable": true, "attemptCount": attempt, "latencyMs": lat,
                        }),
                        None => json!({
                            "targetId": id, "kind": "tcp", "host": host, "port": port,
                            "reachable": false, "attemptCount": attempts, "latencyMs": Value::Null,
                            "error": if last_err.is_empty() { "probe failed".into() } else { last_err },
                        }),
                    });
                }
                T::Service { id, url, marker, token, timeout_ms } => {
                    tcp_only = false;
                    let mut attempt = 0;
                    let mut last_err = String::new();
                    let mut ok_result: Option<(u128, Option<String>)> = None;
                    while attempt < attempts {
                        attempt += 1;
                        match self.service_probe(url, *timeout_ms, token.as_deref()) {
                            Ok((lat, m)) => {
                                if let Some(expected) = marker {
                                    if m.as_deref() != Some(expected.as_str()) {
                                        last_err = format!(
                                            "marker mismatch(expected={}, actual={})",
                                            expected,
                                            m.as_deref().unwrap_or("<empty>")
                                        );
                                        continue;
                                    }
                                }
                                ok_result = Some((lat, m));
                                break;
                            }
                            Err(e) => last_err = e,
                        }
                    }
                    results.push(match ok_result {
                        Some((lat, m)) => json!({
                            "targetId": id, "kind": "service", "url": url,
                            "reachable": true, "attemptCount": attempt, "latencyMs": lat,
                            "marker": m,
                        }),
                        None => json!({
                            "targetId": id, "kind": "service", "url": url,
                            "reachable": false, "attemptCount": attempts, "latencyMs": Value::Null,
                            "error": if last_err.is_empty() { "probe failed".into() } else { last_err },
                        }),
                    });
                }
            }
        }

        let reached = results.iter().filter(|r| r["reachable"] == json!(true)).count() as u64;
        let strategy = if tcp_only {
            "tcp-connect"
        } else if service_only {
            "service-http"
        } else {
            "mixed"
        };
        let checked_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        Ok(json!({
            "isIntranet": total > 0 && reached >= required,
            "reachedTargetCount": reached,
            "requiredSuccessCount": required,
            "totalTargets": total,
            "checkedAt": checked_at,
            "strategy": strategy,
            "results": results,
        }))
    }
}

impl Service for SystemService {
    fn channel(&self) -> &'static str {
        "system"
    }

    fn commands(&self) -> &'static [&'static str] {
        &["info", "listIntegratedTerminalShells", "probeIntranet"]
    }

    fn call(&self, cmd: &str, p: Value) -> SvcResult {
        match cmd {
            "info" => {
                let home = std::env::var_os("HOME")
                    .map(|h| h.to_string_lossy().into_owned())
                    .unwrap_or_default();
                Ok(json!({"homedir": home, "platform": std::env::consts::OS}))
            }
            // Windows-only in the original; empty on unix.
            "listIntegratedTerminalShells" => Ok(json!([])),
            "probeIntranet" => self.probe_intranet(&p).map_err(serr),
            _ => Err(serr(format!("unknown command {cmd}"))),
        }
    }
}
