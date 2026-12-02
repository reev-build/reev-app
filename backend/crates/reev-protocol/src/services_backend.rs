//! Backend host channels beyond the settings family (see `reev_services::host_misc` and siblings).
use crate::services::{svc_err, EventSink, Service, ServiceRegistry, SvcResult};
use reev_services::host_misc::{Broadcast, ClientScenes, PromptAttachmentTransfer};
use reev_services::oauth_providers::HttpClient;
use reev_services::ServiceError;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub(crate) fn args(p: Value) -> Result<Vec<Value>, (String, String)> {
    match p {
        Value::Null => Ok(vec![]),
        Value::Array(a) => Ok(a),
        Value::Object(mut o) => match o.remove("args") {
            Some(Value::Array(a)) => Ok(a),
            None if o.is_empty() => Ok(vec![]),
            _ => Err(svc_err("proto.invalidPayload", "params must be an argument array")),
        },
        _ => Err(svc_err("proto.invalidPayload", "params must be an argument array")),
    }
}

pub(crate) fn map_err(e: ServiceError) -> (String, String) {
    let code = match &e {
        ServiceError::Ui { code, message } => return (code.to_string(), message.clone()),
        ServiceError::Invalid(_) | ServiceError::Json(_) => "proto.invalidPayload",
        ServiceError::Project(m) => return (m.clone(), m.clone()),
        ServiceError::Db(_) => "fault.service.db",
        ServiceError::Network(_) => "fault.service.network",
        ServiceError::UnknownMethod(_) => "fault.service.unknownCommand",
        ServiceError::Conflict(_) => "fault.service.conflict",
        ServiceError::NotFound(_) => "fault.service.notFound",
        ServiceError::Decrypt(_) => "fault.credential.decrypt",
        ServiceError::Corrupt(_) => "fault.credential.corrupt",
        ServiceError::Io(_) => "fault.service.io",
    };
    (code.to_string(), e.to_string())
}

type Handler = Box<dyn Fn(&str, &[Value], &dyn Fn(&str, &str, Value)) -> Result<Value, ServiceError> + Send + Sync>;

/// Generic channel: a command list plus a handler that may push events.
pub struct FnChannel {
    name: &'static str,
    commands: &'static [&'static str],
    handler: Handler,
    sink: Mutex<Option<EventSink>>,
}
impl FnChannel {
    pub fn new(name: &'static str, commands: &'static [&'static str], handler: Handler) -> Self {
        Self { name, commands, handler, sink: Mutex::new(None) }
    }
}
impl Service for FnChannel {
    fn set_event_sink(&self, sink: EventSink) { *self.sink.lock().unwrap_or_else(|e| e.into_inner()) = Some(sink); }
    fn channel(&self) -> &'static str { self.name }
    fn commands(&self) -> &'static [&'static str] { self.commands }
    fn call(&self, command: &str, params: Value) -> SvcResult {
        let sink = self.sink.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let emit = move |c: &str, e: &str, d: Value| { if let Some(s) = &sink { s(c, e, d) } };
        (self.handler)(command, &args(params)?, &emit).map_err(map_err)
    }
}

/// One registration line for the bootstrap: prompt-attachment-transfer, client-scenes, broadcast.
pub fn register_backend(r: &mut ServiceRegistry, http: Arc<dyn HttpClient>, env: HashMap<String, String>) {
    let pat = PromptAttachmentTransfer;
    r.register(Arc::new(FnChannel::new("prompt-attachment-transfer", PromptAttachmentTransfer::COMMANDS, Box::new(move |c, a, _| pat.call(c, a)))));
    let cs = ClientScenes::new(http, env);
    r.register(Arc::new(FnChannel::new("client-scenes", ClientScenes::COMMANDS, Box::new(move |c, a, _| cs.call(c, a)))));
    let bc = Broadcast::default();
    r.register(Arc::new(FnChannel::new("broadcast", Broadcast::COMMANDS, Box::new(move |c, a, e| bc.call(c, a, e)))));
}
