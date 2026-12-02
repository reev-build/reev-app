//! JSON-over-WebSocket framing (settled decision). One WS **text** message = one JSON object:
//!   request  `{"id":N,"method":"...","params":{...}}`
//!   success  `{"id":N,"result":...}`
//!   error    `{"id":N,"error":{"code":"fault.x","message":"...","data":...}}`
//!   event    `{"event":"v4/conversation/frame","payload":{...}}`
//! No binary frames, no VQL, no Int tag. `id` is a non-negative integer chosen by the caller.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub mod method {
    pub const HELLO: &str = "v4/hello";
    pub const INITIALIZE: &str = "v4/initialize";
    pub const SUBSCRIBE: &str = "v4/conversation/subscribe";
    pub const RESYNC: &str = "v4/conversation/resync";
    pub const UNSUBSCRIBE: &str = "v4/conversation/unsubscribe";
    pub const ROWS_RANGE: &str = "v4/conversation/rowsRange";
    pub const COMMAND: &str = "v4/command";
    pub const COMMANDS_QUERY: &str = "v4/commands/query";
    pub const PING: &str = "v4/ping";
}
pub mod event {
    pub const FRAME: &str = "v4/conversation/frame";
}

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    Request {
        id: u64,
        method: String,
        params: Value,
    },
    Success {
        id: u64,
        result: Value,
    },
    Error {
        id: u64,
        error: ErrorBody,
    },
    Event {
        event: String,
        payload: Value,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ErrorBody {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum FrameError {
    #[error("message exceeds {0} bytes")]
    TooLarge(usize),
    #[error("not valid JSON")]
    Parse,
    #[error("not a protocol message: {0}")]
    Shape(&'static str),
}

pub fn parse(text: &str) -> Result<Message, FrameError> {
    if text.len() > crate::limits::MAX_WS_MESSAGE_BYTES {
        return Err(FrameError::TooLarge(crate::limits::MAX_WS_MESSAGE_BYTES));
    }
    let v: Value = serde_json::from_str(text).map_err(|_| FrameError::Parse)?;
    let o = v.as_object().ok_or(FrameError::Shape("not an object"))?;
    let id = o
        .get("id")
        .map(|i| {
            i.as_u64()
                .ok_or(FrameError::Shape("id must be a non-negative integer"))
        })
        .transpose()?;
    if let Some(ev) = o.get("event") {
        if id.is_some() {
            return Err(FrameError::Shape("event with id"));
        }
        return Ok(Message::Event {
            event: ev.as_str().ok_or(FrameError::Shape("event name"))?.into(),
            payload: o.get("payload").cloned().unwrap_or(Value::Null),
        });
    }
    let id = id.ok_or(FrameError::Shape("missing id"))?;
    if let Some(m) = o.get("method") {
        return Ok(Message::Request {
            id,
            method: m.as_str().ok_or(FrameError::Shape("method"))?.into(),
            params: o.get("params").cloned().unwrap_or(Value::Null),
        });
    }
    if let Some(e) = o.get("error") {
        let body: ErrorBody =
            serde_json::from_value(e.clone()).map_err(|_| FrameError::Shape("error body"))?;
        return Ok(Message::Error { id, error: body });
    }
    if let Some(r) = o.get("result") {
        return Ok(Message::Success {
            id,
            result: r.clone(),
        });
    }
    Err(FrameError::Shape("no method, result or error"))
}

impl Message {
    pub fn to_json(&self) -> String {
        match self {
            Message::Request { id, method, params } => {
                json!({"id": id, "method": method, "params": params})
            }
            Message::Success { id, result } => json!({"id": id, "result": result}),
            Message::Error { id, error } => json!({"id": id, "error": error}),
            Message::Event { event, payload } => json!({"event": event, "payload": payload}),
        }
        .to_string()
    }
    pub fn error(id: u64, code: &str, message: &str, data: Option<Value>) -> Self {
        Message::Error {
            id,
            error: ErrorBody {
                code: code.into(),
                message: message.into(),
                data,
            },
        }
    }
}

/// Constant-time byte comparison for tokens (length is not secret here, content is).
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}
