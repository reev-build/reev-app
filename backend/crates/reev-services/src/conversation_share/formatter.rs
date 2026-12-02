//! Shared context formatter v1 (`sharedContextFormatter.ts`): rows -> Markdown
//! with a sha256. The document accompanies an import so the receiving session
//! gets the shared conversation as context.

use super::rows::ConversationRow;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap};

/// One structured share failure (`ConversationShareFailureIssue`). Optional
/// fields stay optional on the wire; the UI keys deselection off
/// `productTurnId` (turnOrdinal is display-only there too).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FailureIssue {
    pub code: String,
    pub scope: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row_id: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_ordinal: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product_turn_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_display_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actual: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_formats: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_artifacts: Option<Vec<AllowedArtifactIssue>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub availability: Option<String>,
}

impl FailureIssue {
    pub fn new(code: &str, scope: &str) -> Self {
        Self {
            code: code.to_string(),
            scope: scope.to_string(),
            row_id: None,
            turn_ordinal: None,
            product_turn_id: None,
            artifact_display_name: None,
            artifact_type: None,
            extension: None,
            mime_type: None,
            actual: None,
            limit: None,
            retry_after_ms: None,
            phase: None,
            allowed_formats: None,
            allowed_artifacts: None,
            availability: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AllowedArtifactIssue {
    #[serde(rename = "type")]
    pub type_: String,
    pub extensions: Vec<String>,
    pub mime_types: Vec<String>,
}

/// Share-layer error carrying the original issue code (`conversationShare.ts`
/// `ConversationShareFailureIssueCode`). `reason_code` and `errno` mirror
/// `reasonCode` and the whitelisted `diagnostics.errno`: the discovery layer
/// downgrades only explicit missing-file reads to warnings.
#[derive(Debug, Clone)]
pub struct ShareError {
    pub code: String,
    pub message: String,
    pub reason_code: Option<String>,
    pub errno: Option<String>,
    pub issues: Vec<FailureIssue>,
}

impl ShareError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
            reason_code: None,
            errno: None,
            issues: vec![],
        }
    }

    pub fn invalid_contract(message: impl Into<String>) -> Self {
        Self::new("invalid_contract", message)
    }

    pub fn invalid_conversation(message: impl Into<String>) -> Self {
        Self::new("invalid_conversation", message)
    }

    pub fn with_reason_code(mut self, reason_code: &str) -> Self {
        self.reason_code = Some(reason_code.to_string());
        self
    }

    pub fn with_errno(mut self, errno: &str) -> Self {
        self.errno = Some(errno.to_string());
        self
    }

    pub fn with_issues(mut self, issues: Vec<FailureIssue>) -> Self {
        self.issues = issues;
        self
    }
}

impl std::fmt::Display for ShareError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ShareError {}

pub struct ShareRef {
    pub share_id: String,
    pub title: String,
}

#[derive(Debug, Clone)]
pub struct InstalledArtifact {
    pub artifact_id: String,
    pub workspace_relative_path: String,
    pub display_name: String,
    pub mime_type: String,
    pub sha256: String,
}

pub struct SharedContextFormatterInputV1 {
    pub share: ShareRef,
    pub rows: Vec<ConversationRow>,
    pub installed_artifacts: Vec<InstalledArtifact>,
}

#[derive(Debug)]
pub struct SharedContextDocumentV1 {
    pub formatter_version: u8,
    pub markdown: String,
    pub markdown_sha256: String,
    /// Row kinds this build could not place into Markdown; the caller logs them.
    pub unsupported_kinds: Vec<String>,
}

fn fenced(value: &str) -> String {
    let fence = if value.contains("```") { "````" } else { "```" };
    format!("{fence}\n{value}\n{fence}")
}

const SHARE_REF_PREFIX: &str = "zcode-artifact://share/";

pub fn format_shared_context_v1(
    input: &SharedContextFormatterInputV1,
) -> Result<SharedContextDocumentV1, ShareError> {
    let paths: HashMap<&str, &InstalledArtifact> = input
        .installed_artifacts
        .iter()
        .map(|a| (a.artifact_id.as_str(), a))
        .collect();
    let mut sections = vec![format!("# Shared conversation: {}", input.share.title)];
    let unsupported: BTreeSet<String> = BTreeSet::new();

    for row in &input.rows {
        match row {
            ConversationRow::TurnHeader(_) => {}
            ConversationRow::UserInput(r) => {
                let mut attachment_lines: Vec<String> = vec![];
                for attachment in r.attachments.as_deref().unwrap_or(&[]) {
                    let artifact_id = attachment
                        .ref_
                        .strip_prefix(SHARE_REF_PREFIX)
                        .unwrap_or("");
                    if let Some(installed) = paths.get(artifact_id) {
                        attachment_lines.push(format!("- {}", installed.display_name));
                        attachment_lines
                            .push(format!("  - Path: {}", installed.workspace_relative_path));
                        attachment_lines.push(format!("  - MIME: {}", installed.mime_type));
                        attachment_lines.push(format!("  - SHA-256: {}", installed.sha256));
                    }
                }
                sections.push(format!(
                    "## User\n\n{}{}",
                    r.text,
                    if attachment_lines.is_empty() {
                        String::new()
                    } else {
                        format!("\n\n### Attachments\n\n{}", attachment_lines.join("\n"))
                    }
                ));
            }
            ConversationRow::AssistantText(r) => {
                sections.push(format!("## Assistant\n\n{}", r.text));
            }
            ConversationRow::Reasoning(r) => {
                sections.push(format!("## Reasoning\n\n{}", r.text));
            }
            ConversationRow::ToolCall(r) => {
                sections.push(format!(
                    "## Tool: {}\n\n### Input\n\n{}{}",
                    r.tool_name,
                    fenced(&r.input_text),
                    match &r.output {
                        Some(o) if !o.text.is_empty() =>
                            format!("\n\n### Output\n\n{}", fenced(&o.text)),
                        _ => String::new(),
                    }
                ));
            }
            ConversationRow::TimelineMarker(r) => {
                sections.push(format!(
                    "## Timeline\n\n{}",
                    fenced(&serde_json::to_string(&r.marker).unwrap_or_default())
                ));
            }
            ConversationRow::Artifact(r) => {
                let artifact = paths
                    .get(r.artifact_version_id.as_str())
                    .ok_or_else(|| {
                        ShareError::invalid_contract("Shared context artifact was not installed")
                    })?;
                sections.push(
                    [
                        format!("## Artifact: {}", artifact.display_name),
                        format!("- Path: {}", artifact.workspace_relative_path),
                        format!("- MIME: {}", artifact.mime_type),
                        format!("- SHA-256: {}", artifact.sha256),
                    ]
                    .join("\n"),
                );
            }
            ConversationRow::Subagent(_) | ConversationRow::HookInvocation(_) => {
                return Err(ShareError::invalid_contract(format!(
                    "Unsupported shared context row: {}",
                    row.kind()
                )));
            }
        }
    }

    let markdown = format!("{}\n", sections.join("\n\n"));
    let markdown_sha256 = hex_sha256(markdown.as_bytes());
    Ok(SharedContextDocumentV1 {
        formatter_version: 1,
        markdown,
        markdown_sha256,
        unsupported_kinds: unsupported.into_iter().collect(),
    })
}

fn hex_sha256(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn merge_base(extra: Value) -> Value {
        let mut m = serde_json::Map::new();
        m.insert("rowId".into(), 1.into());
        m.insert("turnId".into(), "t1".into());
        m.insert("createdAt".into(), 1.0.into());
        m.insert("createdAtSeq".into(), 1.into());
        if let Value::Object(o) = extra {
            m.extend(o);
        }
        Value::Object(m)
    }
    use serde_json::json;

    fn row(v: Value) -> ConversationRow {
        serde_json::from_value(v).unwrap()
    }
    use serde_json::Value;

    fn base() -> Value {
        json!({"rowId": 1, "turnId": "t1", "createdAt": 1.0, "createdAtSeq": 1})
    }

    fn input(rows: Vec<ConversationRow>) -> SharedContextFormatterInputV1 {
        SharedContextFormatterInputV1 {
            share: ShareRef {
                share_id: "s1".into(),
                title: "Demo".into(),
            },
            rows,
            installed_artifacts: vec![InstalledArtifact {
                artifact_id: "av1".into(),
                workspace_relative_path: "out/a.png".into(),
                display_name: "a.png".into(),
                mime_type: "image/png".into(),
                sha256: "b".repeat(64),
            }],
        }
    }

    #[test]
    fn formats_all_supported_kinds() {
        let rows = vec![
            row(merge_base(json!({"kind": "turnHeader", "origin": "userInput", "state": "completedSuccess", "startedAt": 1.0}))),
            row(merge_base(json!({"kind": "userInput", "text": "look at this", "origin": "realUser",
                "attachments": [{"ref": "zcode-artifact://share/av1", "fileName": "a.png", "mime": "image/png", "bytes": 5}]}))),
            row(merge_base(json!({"kind": "assistantText", "text": "sure", "state": "complete"}))),
            row(merge_base(json!({"kind": "reasoning", "text": "hmm", "state": "complete"}))),
            row(merge_base(json!({"kind": "toolCall", "toolCallId": "c1", "toolName": "bash", "status": "success", "inputText": "ls -la", "output": {"text": "file1"}}))),
            row(merge_base(json!({"kind": "timelineMarker", "marker": {"type": "goalSet", "objective": "ship"}}))),
            row(merge_base(json!({"kind": "artifact", "artifactVersionId": "av1", "logicalArtifactKey": "k", "displayName": "a.png", "artifactType": "image", "mimeType": "image/png", "sizeBytes": 5, "sha256": "b".repeat(64), "ref": "zcode-artifact://share/av1", "state": "current"}))),
        ];
        let doc = format_shared_context_v1(&input(rows)).unwrap();
        assert_eq!(doc.formatter_version, 1);
        assert!(doc.markdown.starts_with("# Shared conversation: Demo\n"));
        assert!(doc.markdown.contains("## User\n\nlook at this\n\n### Attachments\n\n- a.png\n  - Path: out/a.png"));
        assert!(doc.markdown.contains("## Assistant\n\nsure"));
        assert!(doc.markdown.contains("## Reasoning\n\nhmm"));
        assert!(doc.markdown.contains("## Tool: bash\n\n### Input\n\n```\nls -la\n```\n\n### Output\n\n```\nfile1\n```"));
        assert!(doc.markdown.contains("## Timeline\n\n```\n{"));
        assert!(doc.markdown.contains("## Artifact: a.png\n- Path: out/a.png"));
        assert_eq!(doc.markdown_sha256.len(), 64);
        assert!(doc.unsupported_kinds.is_empty());
        // sha256 matches the markdown.
        assert_eq!(doc.markdown_sha256, hex_sha256(doc.markdown.as_bytes()));
    }

    #[test]
    fn fenced_upgrades_on_triple_backtick() {
        let rows = vec![row(
            merge_base(json!({"kind": "toolCall", "toolCallId": "c1", "toolName": "bash", "status": "success", "inputText": "```\nhi\n```"})),
        )];
        let doc = format_shared_context_v1(&input(rows)).unwrap();
        assert!(doc.markdown.contains("````\n```\nhi\n```\n````"));
    }

    #[test]
    fn subagent_and_hook_rows_are_invalid_contract() {
        for v in [
            merge_base(json!({"kind": "subagent", "subagentType": "x", "status": "running", "summaryText": "s"})),
            merge_base(json!({"kind": "hookInvocation", "hookInvocationId": "h", "hookEventName": "Stop", "hookCount": 1, "state": "completed", "startedAt": 1.0, "lane": "assistantWork", "executions": []})),
        ] {
            let err = format_shared_context_v1(&input(vec![row(v)])).unwrap_err();
            assert_eq!(err.code, "invalid_contract");
        }
    }

    #[test]
    fn uninstalled_artifact_row_is_invalid_contract() {
        let rows = vec![row(
            merge_base(json!({"kind": "artifact", "artifactVersionId": "nope", "logicalArtifactKey": "k", "displayName": "a.png", "artifactType": "image", "mimeType": "image/png", "sizeBytes": 5, "sha256": "b".repeat(64), "ref": "zcode-artifact://share/nope", "state": "current"})),
        )];
        let err = format_shared_context_v1(&input(rows)).unwrap_err();
        assert_eq!(err.code, "invalid_contract");
    }

    #[test]
    fn non_share_attachment_refs_are_skipped() {
        let rows = vec![row(merge_base(json!({"kind": "userInput", "text": "hi", "origin": "realUser",
            "attachments": [{"ref": "local://x", "fileName": "a.png", "mime": "image/png", "bytes": 5}]})))];
        let doc = format_shared_context_v1(&input(rows)).unwrap();
        assert!(!doc.markdown.contains("### Attachments"));
    }
}
