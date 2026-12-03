//! Host-to-CLI stdio client (port of `ZCodeStdioTransport` + `ZCodeProtocolClient`).
//!
//! Frames are one JSON object per LF-terminated line (split on the 0x0A byte only, so U+2028/U+2029
//! inside model text never cut a frame). Shapes: request `{id,method,params?,trace?}`,
//! notification `{method,params?}`, response `{id,result}`, error `{id,error:{code,message,data?}}`.
//! The CLI may also send requests to the host (permission, user input); they go to the request
//! handler and are answered with `respond` / `respond_error`.
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(180);

#[derive(Debug, Clone, PartialEq)]
pub enum CliError {
    Closed(String),
    Timeout(String),
    Remote { code: i64, message: String, data: Option<Value> },
    Io(String),
}
impl std::fmt::Display for CliError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

type Pending = Arc<Mutex<HashMap<u64, Sender<Result<Value, CliError>>>>>;
type NotifyCb = Arc<dyn Fn(&str, Value) + Send + Sync>;
type RequestCb = Arc<dyn Fn(Value, &str, Value) + Send + Sync>;

pub struct CliClient {
    child: Mutex<Child>,
    stdin: Mutex<ChildStdin>,
    pending: Pending,
    next_id: Mutex<u64>,
    closed: Arc<Mutex<Option<String>>>,
    last_traffic: Arc<Mutex<std::time::Instant>>,
    stderr_tail: Arc<Mutex<Vec<String>>>,
}

pub struct SpawnOptions {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: Option<String>,
    pub env: Vec<(String, String)>,
    pub on_notification: NotifyCb,
    /// `(request id, method, params)` for CLI-initiated requests.
    pub on_request: RequestCb,
}

impl SpawnOptions {
    pub fn new(program: &str, args: &[&str]) -> Self {
        Self {
            program: program.into(),
            args: args.iter().map(|s| s.to_string()).collect(),
            cwd: None,
            env: vec![],
            on_notification: Arc::new(|_, _| {}),
            on_request: Arc::new(|_, _, _| {}),
        }
    }
}

fn read_lines<R: std::io::Read>(r: R, mut f: impl FnMut(String)) {
    let mut br = BufReader::new(r);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match br.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                if buf.last() == Some(&b'\n') {
                    buf.pop();
                }
                if buf.last() == Some(&b'\r') {
                    buf.pop();
                }
                if !buf.is_empty() {
                    f(String::from_utf8_lossy(&buf).into_owned());
                }
            }
        }
    }
}

impl CliClient {
    pub fn spawn(o: SpawnOptions) -> std::io::Result<Arc<Self>> {
        let mut cmd = Command::new(&o.program);
        cmd.args(&o.args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if let Some(c) = &o.cwd {
            cmd.current_dir(c);
        }
        for (k, v) in &o.env {
            cmd.env(k, v);
        }
        let mut child = cmd.spawn()?;
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        let pending: Pending = Arc::default();
        let closed: Arc<Mutex<Option<String>>> = Arc::default();
        let last = Arc::new(Mutex::new(std::time::Instant::now()));
        let tail: Arc<Mutex<Vec<String>>> = Arc::default();
        let (p2, c2, l2) = (pending.clone(), closed.clone(), last.clone());
        let (ncb, rcb) = (o.on_notification.clone(), o.on_request.clone());
        std::thread::spawn(move || {
            read_lines(stdout, |line| {
                *crate::lock_recover(&l2) = std::time::Instant::now();
                let Ok(v) = serde_json::from_str::<Value>(&line) else { return };
                let id = v.get("id").cloned();
                if let Some(m) = v.get("method").and_then(Value::as_str) {
                    let params = v.get("params").cloned().unwrap_or(Value::Null);
                    match id {
                        Some(id) => rcb(id, m, params),
                        None => ncb(m, params),
                    }
                    return;
                }
                let Some(n) = id.as_ref().and_then(Value::as_u64) else { return };
                let tx = crate::lock_recover(&p2).remove(&n);
                if let Some(tx) = tx {
                    let r = if let Some(e) = v.get("error") {
                        Err(CliError::Remote {
                            code: e.get("code").and_then(Value::as_i64).unwrap_or(0),
                            message: e.get("message").and_then(Value::as_str).unwrap_or("").into(),
                            data: e.get("data").cloned(),
                        })
                    } else {
                        Ok(v.get("result").cloned().unwrap_or(Value::Null))
                    };
                    let _ = tx.send(r);
                }
            });
            // stdout EOF: fail everything in flight.
            let reason = "CLI stdout closed".to_string();
            *crate::lock_recover(&c2) = Some(reason.clone());
            for (_, tx) in crate::lock_recover(&p2).drain() {
                let _ = tx.send(Err(CliError::Closed(reason.clone())));
            }
        });
        let t2 = tail.clone();
        std::thread::spawn(move || {
            read_lines(stderr, |l| {
                let mut t = crate::lock_recover(&t2);
                t.push(l);
                if t.len() > 200 {
                    t.remove(0);
                }
            })
        });
        Ok(Arc::new(Self {
            child: Mutex::new(child),
            stdin: Mutex::new(stdin),
            pending,
            next_id: Mutex::new(1),
            closed,
            last_traffic: last,
            stderr_tail: tail,
        }))
    }

    fn send(&self, v: &Value) -> Result<(), CliError> {
        if let Some(r) = crate::lock_recover(&self.closed).clone() {
            return Err(CliError::Closed(r));
        }
        let mut line = v.to_string();
        line.push('\n');
        let mut w = crate::lock_recover(&self.stdin);
        w.write_all(line.as_bytes()).and_then(|_| w.flush()).map_err(|e| CliError::Io(e.to_string()))
    }

    pub fn request(&self, method: &str, params: Value, timeout: Duration) -> Result<Value, CliError> {
        let id = {
            let mut n = crate::lock_recover(&self.next_id);
            let id = *n;
            *n += 1;
            id
        };
        let (tx, rx) = channel();
        crate::lock_recover(&self.pending).insert(id, tx);
        *crate::lock_recover(&self.last_traffic) = std::time::Instant::now();
        let mut frame = json!({"id": id, "method": method});
        if !params.is_null() {
            frame["params"] = params;
        }
        if let Err(e) = self.send(&frame) {
            crate::lock_recover(&self.pending).remove(&id);
            return Err(e);
        }
        match rx.recv_timeout(timeout) {
            Ok(r) => r,
            Err(RecvTimeoutError::Timeout) => {
                crate::lock_recover(&self.pending).remove(&id);
                Err(CliError::Timeout(method.into()))
            }
            Err(RecvTimeoutError::Disconnected) => Err(CliError::Closed("dropped".into())),
        }
    }

    pub fn notify(&self, method: &str, params: Value) -> Result<(), CliError> {
        let mut f = json!({"method": method});
        if !params.is_null() {
            f["params"] = params;
        }
        self.send(&f)
    }
    pub fn respond(&self, id: Value, result: Value) -> Result<(), CliError> {
        self.send(&json!({"id": id, "result": result}))
    }
    pub fn respond_error(&self, id: Value, code: i64, message: &str) -> Result<(), CliError> {
        self.send(&json!({"id": id, "error": {"code": code, "message": message}}))
    }
    pub fn pending_count(&self) -> usize {
        crate::lock_recover(&self.pending).len()
    }
    pub fn is_closed(&self) -> bool {
        crate::lock_recover(&self.closed).is_some() || crate::lock_recover(&self.child).try_wait().map(|s| s.is_some()).unwrap_or(true)
    }
    /// Seconds since the last frame in either direction (idle-reclaim signal).
    pub fn idle_for(&self) -> Duration {
        crate::lock_recover(&self.last_traffic).elapsed()
    }
    pub fn stderr_tail(&self) -> Vec<String> {
        crate::lock_recover(&self.stderr_tail).clone()
    }
    pub fn kill(&self) {
        let _ = crate::lock_recover(&self.child).kill();
    }
}

impl Drop for CliClient {
    fn drop(&mut self) {
        let _ = crate::lock_recover(&self.child).kill();
    }
}

/// `CliClient` as a `reev_agent_core::AgentClient`. Notification/request handlers of a stdio client
/// are fixed at spawn time (`SpawnOptions`), so the setters below are no-ops; wire them there.
impl reev_agent_core::AgentClient for CliClient {
    fn request(&self, method: &str, params: Value) -> Result<Value, reev_agent_core::AgentError> {
        use reev_agent_core::{AgentError, RpcError};
        CliClient::request(self, method, params, DEFAULT_REQUEST_TIMEOUT).map_err(|e| match e {
            CliError::Remote { code, message, data } => AgentError::Rpc(RpcError { code, message, data }),
            CliError::Timeout(m) => AgentError::Rpc(RpcError::new(RpcError::INTERNAL, format!("timeout: {m}"))),
            CliError::Closed(m) | CliError::Io(m) => AgentError::Closed(m),
        })
    }
    fn respond(&self, id: &Value, result: Value) {
        let _ = CliClient::respond(self, id.clone(), result);
    }
    fn respond_error(&self, id: &Value, code: i64, message: &str) {
        let _ = CliClient::respond_error(self, id.clone(), code, message);
    }
    fn set_notification_handler(&self, _f: reev_agent_core::NotifyFn) {}
    fn set_request_handler(&self, _f: reev_agent_core::HostRequestFn) {}
    fn close(&self) {
        self.kill();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const FAKE: &str = r#"
import sys, json
for line in sys.stdin.buffer:
    m = json.loads(line.decode('utf-8'))
    if 'id' in m and 'method' in m:
        meth = m['method']
        if meth == 'echo':
            print(json.dumps({'id': m['id'], 'result': m.get('params')}, ensure_ascii=False), flush=True)
        elif meth == 'fail':
            print(json.dumps({'id': m['id'], 'error': {'code': -32000, 'message': 'boom'}}), flush=True)
        elif meth == 'ask':
            print(json.dumps({'id': 'p1', 'method': 'permission/request', 'params': {'tool': 'bash'}}), flush=True)
        elif meth == 'notify':
            print(json.dumps({'method': 'state/updated', 'params': {'n': 1}}), flush=True)
            print(json.dumps({'id': m['id'], 'result': None}), flush=True)
        elif meth == 'exit':
            sys.exit(0)
        # 'hang' -> no reply
    elif 'id' in m and 'result' in m:
        print(json.dumps({'method': 'got/response', 'params': m}), flush=True)
"#;

    fn fake(on_n: NotifyCb, on_r: RequestCb) -> Option<Arc<CliClient>> {
        let mut o = SpawnOptions::new("python3", &["-u", "-c", FAKE]);
        o.on_notification = on_n;
        o.on_request = on_r;
        CliClient::spawn(o).ok()
    }
    fn quiet() -> (NotifyCb, RequestCb) {
        (Arc::new(|_, _| {}), Arc::new(|_, _, _| {}))
    }
    const T: Duration = Duration::from_secs(5);

    #[test]
    fn echo_preserves_arabic_and_line_separators() {
        let (n, r) = quiet();
        let Some(c) = fake(n, r) else { return };
        let v = json!({"text": "مرحبا\u{2028}بالعالم\u{2029}x", "emoji": "😀"});
        assert_eq!(c.request("echo", v.clone(), T).unwrap(), v);
    }
    #[test]
    fn remote_error_timeout_and_close() {
        let (n, r) = quiet();
        let Some(c) = fake(n, r) else { return };
        assert_eq!(
            c.request("fail", Value::Null, T).unwrap_err(),
            CliError::Remote { code: -32000, message: "boom".into(), data: None }
        );
        assert_eq!(c.request("hang", Value::Null, Duration::from_millis(200)).unwrap_err(), CliError::Timeout("hang".into()));
        assert_eq!(c.pending_count(), 0);
        let e = c.request("exit", Value::Null, T).unwrap_err();
        assert!(matches!(e, CliError::Closed(_)), "{e:?}");
        assert!(matches!(c.request("echo", Value::Null, T), Err(CliError::Closed(_))));
        assert!(c.is_closed());
    }
    #[test]
    fn notifications_and_cli_requests_are_routed() {
        let notes = Arc::new(Mutex::new(vec![]));
        let n2 = notes.clone();
        let reqs = Arc::new(AtomicUsize::new(0));
        let r2 = reqs.clone();
        let cell: Arc<Mutex<Option<Arc<CliClient>>>> = Arc::default();
        let cell2 = cell.clone();
        let on_n: NotifyCb = Arc::new(move |m, p| n2.lock().unwrap().push((m.to_string(), p)));
        let on_r: RequestCb = Arc::new(move |id, m, _p| {
            assert_eq!(m, "permission/request");
            r2.fetch_add(1, Ordering::SeqCst);
            let c = cell2.lock().unwrap().clone().unwrap();
            c.respond(id, json!({"decision": "allow"})).unwrap();
        });
        let Some(c) = fake(on_n, on_r) else { return };
        *cell.lock().unwrap() = Some(c.clone());
        c.request("notify", Value::Null, T).unwrap();
        c.notify("ask", Value::Null).ok();
        c.request("ask", Value::Null, Duration::from_millis(300)).ok();
        std::thread::sleep(Duration::from_millis(300));
        let n = notes.lock().unwrap().clone();
        assert!(n.iter().any(|(m, p)| m == "state/updated" && p["n"] == 1), "{n:?}");
        assert_eq!(reqs.load(Ordering::SeqCst), 1);
        assert!(n.iter().any(|(m, p)| m == "got/response" && p["result"]["decision"] == "allow"), "{n:?}");
    }
}

#[cfg(test)]
mod agent_adapter_tests {
    use super::*;
    use reev_agent_core::AgentClient;
    #[cfg(unix)]
    #[test]
    fn cli_client_satisfies_agent_client() {
        // child answers the first request with a result, then the second with an error
        let script = r#"read a; echo '{"id":1,"result":{"ok":true}}'; read b; echo '{"id":2,"error":{"code":-32601,"message":"nope"}}'; sleep 1"#;
        let c = CliClient::spawn(SpawnOptions::new("sh", &["-c", script])).unwrap();
        let a: &dyn AgentClient = &*c;
        assert_eq!(a.request("x", json!({})).unwrap()["ok"], true);
        match a.request("y", json!({})) {
            Err(reev_agent_core::AgentError::Rpc(r)) => assert_eq!((r.code, r.message.as_str()), (-32601, "nope")),
            o => panic!("{o:?}"),
        }
        a.close();
    }
}
