//! Port of `engine/errors.ts`: stable error codes and the structured `WorkflowError`.
//! Flow decisions use `code`, never message text.

use serde_json::{json, Map, Value};
use std::fmt;

macro_rules! codes {
    ($($v:ident),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum ErrorCode { $($v),* }
        impl ErrorCode {
            pub fn as_str(&self) -> &'static str { match self { $(ErrorCode::$v => stringify!($v)),* } }
            pub fn parse(s: &str) -> Option<ErrorCode> { match s { $(stringify!($v) => Some(ErrorCode::$v),)* _ => None } }
        }
    };
}

codes!(
    ValidationFailed, ResultNotSubmitted, DriverError, WorldReadCapExceeded, Cancelled, ContextLimit,
    ReportCapExceeded, InputHashMismatch, UnknownActor, MissingAskSpec, DuplicateActorName,
    ScriptHashMismatch, Interrupted, ProviderStop, ArtifactSourceMissing, ArtifactPathOutsideWorkspace,
    ArtifactTooLarge, ArtifactStoreUnavailable, ArtifactVersionCapExceeded, ArtifactKindMismatch,
    ArtifactCapExceeded, ArtifactSpecInvalid, ArtifactRedeclared, ArtifactUndeclared, ArtifactPrimaryConflict,
);

#[derive(Debug, Clone, PartialEq)]
pub struct Violation {
    pub path: String,
    pub expected: String,
    pub got: String,
}

impl Violation {
    pub fn to_json(&self) -> Value {
        json!({"path": self.path, "expected": self.expected, "got": self.got})
    }
    pub fn from_json(v: &Value) -> Violation {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        Violation { path: s("path"), expected: s("expected"), got: s("got") }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkflowError {
    pub code: ErrorCode,
    pub message: String,
    pub violations: Option<Vec<Violation>>,
    pub final_text: Option<String>,
    /// (expected, got)
    pub mismatch: Option<(String, String)>,
    pub provider_stop: Option<Value>,
}

impl WorkflowError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self { code, message: message.into(), violations: None, final_text: None, mismatch: None, provider_stop: None }
    }
    pub fn with_violations(mut self, v: Vec<Violation>) -> Self {
        self.violations = Some(v);
        self
    }
    pub fn with_final_text(mut self, t: impl Into<String>) -> Self {
        self.final_text = Some(t.into());
        self
    }
    pub fn with_mismatch(mut self, expected: impl Into<String>, got: impl Into<String>) -> Self {
        self.mismatch = Some((expected.into(), got.into()));
        self
    }
    pub fn with_provider_stop(mut self, d: Value) -> Self {
        self.provider_stop = Some(d);
        self
    }
    /// `WorkflowErrorJson`, key order as the reference writes it.
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("code".into(), json!(self.code.as_str()));
        m.insert("message".into(), json!(self.message));
        if let Some(v) = &self.violations {
            m.insert("violations".into(), Value::Array(v.iter().map(Violation::to_json).collect()));
        }
        if let Some(t) = &self.final_text {
            m.insert("finalText".into(), json!(t));
        }
        if let Some((e, g)) = &self.mismatch {
            m.insert("mismatch".into(), json!({"expected": e, "got": g}));
        }
        if let Some(p) = &self.provider_stop {
            m.insert("providerStop".into(), p.clone());
        }
        Value::Object(m)
    }
    pub fn from_json(v: &Value) -> WorkflowError {
        let code = v.get("code").and_then(Value::as_str).and_then(ErrorCode::parse).unwrap_or(ErrorCode::DriverError);
        let mut e = WorkflowError::new(code, v.get("message").and_then(Value::as_str).unwrap_or(""));
        if let Some(a) = v.get("violations").and_then(Value::as_array) {
            e.violations = Some(a.iter().map(Violation::from_json).collect());
        }
        e.final_text = v.get("finalText").and_then(Value::as_str).map(str::to_string);
        if let Some(m) = v.get("mismatch") {
            e.mismatch = Some((
                m.get("expected").and_then(Value::as_str).unwrap_or("").into(),
                m.get("got").and_then(Value::as_str).unwrap_or("").into(),
            ));
        }
        e.provider_stop = v.get("providerStop").cloned();
        e
    }
}

impl fmt::Display for WorkflowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code.as_str(), self.message)
    }
}
impl std::error::Error for WorkflowError {}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn json_round_trip_keeps_structure() {
        let e = WorkflowError::new(ErrorCode::ValidationFailed, "bad")
            .with_violations(vec![Violation { path: "$.a".into(), expected: "string".into(), got: "number".into() }])
            .with_mismatch("aaaa0000", "bbbb1111");
        let j = e.to_json();
        assert_eq!(j["code"], "ValidationFailed");
        assert_eq!(WorkflowError::from_json(&j), e);
        assert_eq!(ErrorCode::parse("ProviderStop"), Some(ErrorCode::ProviderStop));
        assert!(ErrorCode::parse("nope").is_none());
    }
}
