//! Zod-parse equivalents over `schemas`: structural validation via the crate's
//! zod-semantics validator plus the refines JSON Schema cannot express.

use super::schemas;
use crate::contract::{validate, Violation};
use serde_json::Value;

fn refine(path: &str, message: &str, got: &Value) -> Vec<Violation> {
    vec![Violation { path: path.to_string(), expected: message.to_string(), got: got.to_string() }]
}

/// The three `browserRecordingOutputPathSchema` refines, with their exact messages.
pub fn check_output_path(path: &str, value: &str) -> Result<(), Vec<Violation>> {
    let got = Value::String(value.to_string());
    if value.starts_with(['/', '\\'])
        || (value.len() >= 3
            && value.as_bytes()[0].is_ascii_alphabetic()
            && &value[1..2] == ":"
            && (value.as_bytes()[2] == b'/' || value.as_bytes()[2] == b'\\'))
    {
        return Err(refine(path, "recording outputPath must be relative to the workspace", &got));
    }
    if value
        .split(['/', '\\'])
        .any(|segment| segment.is_empty() || segment == "." || segment == "..")
    {
        return Err(refine(path, "recording outputPath cannot escape the workspace", &got));
    }
    if !value.to_lowercase().ends_with(".webm") {
        return Err(refine(path, "recording outputPath must end with .webm", &got));
    }
    Ok(())
}

/// browserCommandSchema.parse
pub fn command(value: &Value) -> Result<(), Vec<Violation>> {
    validate(schemas::command(), value)?;
    if value.get("method").and_then(Value::as_str) == Some("recordingStatus") {
        if let Some(out) = value.get("outputPath").and_then(Value::as_str) {
            check_output_path("outputPath", out)?;
        }
    }
    Ok(())
}

/// browserCommandResultSchema.safeParse (the executor validates backend responses).
pub fn command_result(value: &Value) -> Result<(), Vec<Violation>> {
    validate(schemas::command_result(), value)
}

/// nodeReplBrowserBrokerRequestSchema.parse
pub fn broker_request(value: &Value) -> Result<(), Vec<Violation>> {
    validate(schemas::broker_request(), value)?;
    if value.get("op").and_then(Value::as_str) == Some("execute") {
        if let Some(cmd) = value.get("command") {
            command(cmd).map_err(|vs| {
                vs.into_iter()
                    .map(|v| Violation { path: format!("command.{}", v.path), ..v })
                    .collect::<Vec<_>>()
            })?;
        }
    }
    Ok(())
}

/// nodeReplBrowserBrokerResponseSchema.parse
pub fn broker_response(value: &Value) -> Result<(), Vec<Violation>> {
    validate(schemas::broker_response(), value)
}

/// browserBackendDescriptorSchema.parse
pub fn backend_descriptor(value: &Value) -> Result<(), Vec<Violation>> {
    validate(schemas::backend_descriptor(), value)
}
