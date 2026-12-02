//! Port of workflow-artifact.ts (singular): serializeWorkflowArtifact.
//! string as-is; everything else pretty JSON (2-space); undefined -> None.
use serde_json::Value;

pub fn serialize_workflow_artifact(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Null => Some("null".to_string()),
        other => Some(serde_json::to_string_pretty(other).unwrap_or_else(|_| "null".to_string())),
    }
}
