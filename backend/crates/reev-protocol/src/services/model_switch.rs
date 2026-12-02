//! Channel `session`: the model-switch contract the client speaks (`overlay49`).
//!
//! Commands (`host/session/<cmd>`):
//! - `modelState {sessionId, clientSwitchSeq?}` -> engine `session/modelState` (reconnect reconcile).
//! - `setModel {sessionId, providerId, modelId, options?, clientSwitchId?, propagateToSubagents?}` ->
//!   engine `session/setModel` (applied now when idle, queued as a pending switch while a turn runs).
//!   A legacy `{model: {...}}` object is accepted too.
//! - `cancelModelSwitch {sessionId, switchId?}` -> engine `session/cancelModelSwitch`.
//!
//! Events: the engine's `model.switch*` session events are mirrored by `AgentBackend` as hub broadcasts on
//! channel `model` (event names `switchQueued`, `switchApplied`, ...). The hub also delivers `model` events to
//! connections subscribed to `zcode-session`.
use super::{invalid, svc_err, Service, SessionBackend, SvcResult};
use serde_json::{json, Map, Value};
use std::sync::Arc;

pub const CHANNEL: &str = "session";
/// Hub broadcast channel the client matches model-switch events on (`isHubBroadcastEvent(e, 'model', name)`).
pub const EVENT_CHANNEL: &str = "model";
pub const MODEL_EVENTS: &[&str] = &[
    "model.switchQueued",
    "model.switchApplied",
    "model.switchFailed",
    "model.switchCancelled",
    "model.switchSuperseded",
];

pub struct ModelSwitchService {
    backend: Arc<dyn SessionBackend>,
}

impl ModelSwitchService {
    pub fn new(backend: Arc<dyn SessionBackend>) -> Self {
        Self { backend }
    }
}

fn str_of<'a>(p: &'a Map<String, Value>, k: &str) -> Option<&'a str> {
    p.get(k).and_then(Value::as_str).filter(|s| !s.is_empty())
}

/// Build the engine `session/setModel` params from the client shape.
pub fn set_model_params(p: &Value) -> Result<Value, (String, String)> {
    let o = p.as_object().ok_or_else(|| invalid("params"))?;
    let sid = str_of(o, "sessionId").ok_or_else(|| invalid("sessionId"))?;
    let mut out = json!({"sessionId": sid});
    // client shape first, then the legacy zcode-session `{model: object}` / plain string
    let (provider, model, options) = if let Some(m) = str_of(o, "modelId") {
        (str_of(o, "providerId").map(String::from), m.to_string(), o.get("options").cloned())
    } else if let Some(m) = o.get("model").and_then(Value::as_object) {
        let id = str_of(m, "modelId").or_else(|| str_of(m, "id")).ok_or_else(|| invalid("model.modelId"))?;
        (
            str_of(m, "providerId").or_else(|| str_of(m, "provider")).map(String::from),
            id.to_string(),
            m.get("options").cloned(),
        )
    } else if let Some(m) = str_of(o, "model") {
        (None, m.to_string(), None)
    } else {
        return Err(invalid("modelId"));
    };
    let mut sel = json!({"modelId": model});
    if let Some(pr) = provider {
        sel["providerId"] = json!(pr);
    }
    if let Some(op) = options.filter(Value::is_object) {
        sel["options"] = op;
    }
    out["modelSelection"] = sel;
    if let Some(c) = str_of(o, "clientSwitchId") {
        out["clientSwitchId"] = json!(c);
    }
    if let Some(b) = o.get("propagateToSubagents").and_then(Value::as_bool) {
        out["propagateToSubagents"] = json!(b);
    }
    Ok(out)
}

impl Service for ModelSwitchService {
    fn channel(&self) -> &'static str {
        CHANNEL
    }
    fn commands(&self) -> &'static [&'static str] {
        &["modelState", "setModel", "cancelModelSwitch"]
    }
    fn call(&self, command: &str, params: Value) -> SvcResult {
        let o = params.as_object().ok_or_else(|| invalid("params"))?;
        let sid = str_of(o, "sessionId").ok_or_else(|| invalid("sessionId"))?;
        match command {
            "setModel" => self.backend.forward("session/setModel", set_model_params(&params)?),
            "modelState" => {
                let mut q = json!({"sessionId": sid});
                if let Some(n) = o.get("clientSwitchSeq").and_then(Value::as_u64) {
                    q["clientSwitchSeq"] = json!(n);
                }
                self.backend.forward("session/modelState", q)
            }
            "cancelModelSwitch" => {
                let mut q = json!({"sessionId": sid});
                if let Some(s) = str_of(o, "switchId") {
                    q["switchId"] = json!(s);
                }
                self.backend.forward("session/cancelModelSwitch", q)
            }
            other => Err(svc_err("fault.service.unknownCommand", &format!("{CHANNEL}/{other}"))),
        }
    }
}

/// If a forwarded `session/event` envelope carries a model-switch event, return `(event name, data)`
/// for the `session` channel. Handles the wire shape (`session.updated` with `kind: model_switchX`)
/// (payload under `payload`, or `data` for raw engine events) and a raw engine event (`type: model.switchX`).
pub fn mirror_model_event(ev: &Value) -> Option<(String, Value)> {
    let raw = ev.get("type").and_then(Value::as_str).filter(|t| MODEL_EVENTS.contains(t));
    if let Some(t) = raw {
        let d = ev.get("payload").or_else(|| ev.get("data")).cloned().unwrap_or(Value::Null);
        return Some((t.to_string(), d));
    }
    let d = ev.get("payload").or_else(|| ev.get("data"))?;
    let kind = d.get("kind").and_then(Value::as_str)?;
    let name = kind.replacen("model_", "model.", 1);
    if MODEL_EVENTS.contains(&name.as_str()) {
        Some((name, d.get("detail").cloned().unwrap_or(Value::Null)))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Rec(Mutex<Vec<(String, Value)>>);
    impl SessionBackend for Rec {
        fn forward(&self, m: &str, p: Value) -> SvcResult {
            self.0.lock().unwrap().push((m.to_string(), p));
            Ok(json!({"ok": true}))
        }
    }

    #[test]
    fn client_shape_maps_to_engine_selection() {
        let r = Arc::new(Rec::default());
        let s = ModelSwitchService::new(r.clone());
        s.call("setModel", json!({"sessionId": "s1", "providerId": "p", "modelId": "m2", "clientSwitchId": "c1", "propagateToSubagents": true})).unwrap();
        let (m, p) = r.0.lock().unwrap()[0].clone();
        assert_eq!(m, "session/setModel");
        assert_eq!(p["modelSelection"], json!({"providerId": "p", "modelId": "m2"}));
        assert_eq!(p["clientSwitchId"], "c1");
        assert_eq!(p["propagateToSubagents"], true);
    }

    #[test]
    fn legacy_model_object_and_string() {
        let p = set_model_params(&json!({"sessionId": "s", "model": {"provider": "pp", "modelId": "mm"}})).unwrap();
        assert_eq!(p["modelSelection"], json!({"providerId": "pp", "modelId": "mm"}));
        let p = set_model_params(&json!({"sessionId": "s", "model": "bare"})).unwrap();
        assert_eq!(p["modelSelection"], json!({"modelId": "bare"}));
        assert!(set_model_params(&json!({"sessionId": "s"})).is_err());
        assert!(set_model_params(&json!({"modelId": "x"})).is_err());
    }

    #[test]
    fn state_and_cancel_forward() {
        let r = Arc::new(Rec::default());
        let s = ModelSwitchService::new(r.clone());
        s.call("modelState", json!({"sessionId": "s", "clientSwitchSeq": 3})).unwrap();
        s.call("cancelModelSwitch", json!({"sessionId": "s", "switchId": "w1"})).unwrap();
        assert!(s.call("nope", json!({"sessionId": "s"})).is_err());
        let v = r.0.lock().unwrap();
        assert_eq!(v[0], ("session/modelState".to_string(), json!({"sessionId": "s", "clientSwitchSeq": 3})));
        assert_eq!(v[1], ("session/cancelModelSwitch".to_string(), json!({"sessionId": "s", "switchId": "w1"})));
    }

    #[test]
    fn mirrors_wire_and_raw_events() {
        let w = json!({"type": "session.updated", "payload": {"kind": "model_switchApplied", "detail": {"switchId": "w"}}});
        assert_eq!(mirror_model_event(&w), Some(("model.switchApplied".into(), json!({"switchId": "w"}))));
        let r = json!({"type": "model.switchQueued", "data": {"switchId": "x"}});
        assert_eq!(mirror_model_event(&r), Some(("model.switchQueued".into(), json!({"switchId": "x"}))));
        assert_eq!(mirror_model_event(&json!({"type": "session.updated", "data": {"kind": "todos_updated"}})), None);
    }
}
