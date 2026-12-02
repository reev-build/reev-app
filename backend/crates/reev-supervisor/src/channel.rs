//! `runtime` host channel: exposes the supervisor over the hub's WS RPC
//! (`host/runtime/{getState,getTail,start,stop,getInfo}`).
use crate::{State, Supervisor};
use reev_protocol::services::{svc_err, EventSink, Service, SvcResult};
use serde_json::{json, Value};

pub struct RuntimeService {
    sup: Supervisor,
    port: u16,
}

impl RuntimeService {
    pub fn new(sup: Supervisor, port: u16) -> Self {
        Self { sup, port }
    }
}

pub fn state_json(s: &State) -> Value {
    match s {
        State::Stopped => json!({"state": "stopped", "phase": "", "detail": ""}),
        State::Starting(p) => json!({"state": "starting", "phase": p, "detail": ""}),
        State::Ready => json!({"state": "ready", "phase": "ready", "detail": ""}),
        State::Crashed { phase, detail } => {
            json!({"state": "crashed", "phase": phase, "detail": detail})
        }
    }
}

impl Service for RuntimeService {
    /// Pushes `stateChanged` {state,phase,detail} and `log` {lines} on channel `runtime`.
    fn set_event_sink(&self, sink: EventSink) {
        let sup = self.sup.clone();
        std::thread::Builder::new()
            .name("reev-runtime-events".into())
            .spawn(move || {
                let mut last: Option<State> = None;
                let mut seq = 0u64;
                loop {
                    let st = sup.state();
                    if last.as_ref() != Some(&st) {
                        sink("runtime", "stateChanged", state_json(&st));
                        last = Some(st);
                    }
                    let (lines, next) = sup.tail_since(seq);
                    if !lines.is_empty() {
                        sink("runtime", "log", json!({"lines": lines}));
                    }
                    seq = next;
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
            })
            .expect("spawn runtime event thread");
    }
    fn channel(&self) -> &'static str {
        "runtime"
    }
    fn commands(&self) -> &'static [&'static str] {
        &["getState", "getTail", "start", "stop", "getInfo"]
    }
    fn call(&self, command: &str, _params: Value) -> SvcResult {
        match command {
            "getState" => Ok(state_json(&self.sup.state())),
            "getTail" => Ok(json!({"lines": self.sup.tail()})),
            "start" => {
                self.sup.start();
                Ok(state_json(&self.sup.state()))
            }
            "stop" => {
                self.sup.stop();
                Ok(state_json(&self.sup.state()))
            }
            "getInfo" => Ok(
                json!({"port": self.port, "restartCount": self.sup.restart_count(), "pid": self.sup.pid()}),
            ),
            other => Err(svc_err("fault.service.unknownCommand", other)),
        }
    }
}
