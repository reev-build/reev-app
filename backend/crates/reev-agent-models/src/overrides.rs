//! Thread-only model / effort overrides. A thread (or session) can pin its own model selection and reasoning
//! effort without touching the global default or other threads. Applied per request, keyed by the thread id the
//! engine puts on the first message's `turn_id`-independent conversation key (first message id).
use reev_agent_core::traits::{ModelClient, ModelError, ModelEvent, ModelRequest, StopReason};
use reev_agent_core::types::Cancel;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThreadOverride {
    /// Full `{providerId, modelId, options}` selection.
    pub model_selection: Option<Value>,
    /// Reasoning effort, e.g. "low" / "high" / "max".
    pub effort: Option<String>,
}

pub struct OverrideClient {
    inner: Arc<dyn ModelClient>,
    map: Mutex<HashMap<String, ThreadOverride>>,
}
impl OverrideClient {
    pub fn new(inner: Arc<dyn ModelClient>) -> Self { Self { inner, map: Default::default() } }
    pub fn key(req: &ModelRequest) -> String { req.messages.first().map(|m| m.id.clone()).unwrap_or_default() }
    pub fn set(&self, thread: &str, o: ThreadOverride) { self.map.lock().unwrap_or_else(|e| e.into_inner()).insert(thread.into(), o); }
    pub fn clear(&self, thread: &str) { self.map.lock().unwrap_or_else(|e| e.into_inner()).remove(thread); }
    pub fn get(&self, thread: &str) -> Option<ThreadOverride> { self.map.lock().unwrap_or_else(|e| e.into_inner()).get(thread).cloned() }
}
impl ModelClient for OverrideClient {
    fn stream_timeout_ms(&self) -> Option<u64> { self.inner.stream_timeout_ms() }
    fn last_call_timings(&self) -> Option<(u64, u64)> { self.inner.last_call_timings() }
    fn context_window(&self, model: Option<&str>, selection: Option<&Value>) -> Option<u64> { self.inner.context_window(model, selection) }
    fn stream(&self, req: &ModelRequest, cancel: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        match self.get(&Self::key(req)) {
            None => self.inner.stream(req, cancel, emit),
            Some(o) => {
                let mut r = req.clone();
                if let Some(sel) = o.model_selection { r.model_selection = Some(sel); }
                if let Some(e) = o.effort {
                    if let Some(Value::Object(m)) = r.model_selection.as_mut() {
                        let opts = m.entry("options").or_insert_with(|| Value::Object(Default::default()));
                        if let Value::Object(om) = opts { om.insert("reasoningLevel".into(), Value::String(e.clone())); }
                    }
                    r.thought_level = Some(e);
                }
                self.inner.stream(&r, cancel, emit)
            }
        }
    }
}
