//! Conversation share orchestration, part 1 (`conversationShareService.ts`
//! module helpers + `conversationShare.ts` contracts +
//! `conversationShareInlineImages.ts`): selection, structure/artifact
//! sanitizers, issue hygiene, capabilities helpers, and the inline tool-image
//! materializer. The `ConversationShareService` itself (preflight / publish /
//! import) lands on top of these in the next layer.
//!
//! Fidelity notes:
//! - `project_share_tool_display` applies the PUBLIC_KINDS/OMIT field filter
//!   but not the per-kind strict schema validation; that lands with the
//!   toolDisplay.ts port (tool snapshot item).
//! - `sanitize_file_segment` drops the TS NFKC normalization (no unicode
//!   normalization crate in the dep set); control-char and forbidden-char
//!   replacement is preserved.
//! - String length bounds are char counts (the established JS UTF-16
//!   approximation convention).

use super::api;
use super::discovery::attachment_faults;
use super::formatter::{AllowedArtifactIssue, FailureIssue, ShareError};
use super::preview::Capabilities;
use super::rows::{ArtifactRow, ConversationRow, RowBase};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

// ── wire contracts (conversationShare.ts) ──

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ShareSelection {
    All,
    #[serde(rename_all = "camelCase")]
    ProductTurns { product_turn_ids: Vec<String> },
    #[serde(rename_all = "camelCase")]
    RowAnchors { row_ids: Vec<f64> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishTextConversationInput {
    pub workspace_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_identity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_session_id: Option<String>,
    pub session_id: String,
    pub title: String,
    pub access_mode: String,
    pub selection: ShareSelection,
    pub client_request_id: String,
    pub disclosure_accepted_at: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationSharePreflightInput {
    pub workspace_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_identity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_session_id: Option<String>,
    pub session_id: String,
    pub selection: ShareSelection,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationShareTurnPreflightResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row_budget: Option<RowBudget>,
    pub product_turn_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_fingerprint: Option<String>,
    pub blocking_issues: Vec<FailureIssue>,
    pub skippable_warnings: Vec<FailureIssue>,
    pub deferred_issues: Vec<FailureIssue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RowBudget {
    pub count: u64,
    pub limit: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationSharePreflightResult {
    pub revision: u64,
    pub log_epoch: String,
    pub capabilities_fingerprint: String,
    pub blocking_issues: Vec<FailureIssue>,
    pub skippable_warnings: Vec<FailureIssue>,
    pub deferred_issues: Vec<FailureIssue>,
    pub supported_artifact_types: Vec<AllowedArtifactIssue>,
    pub turn_results: Vec<ConversationShareTurnPreflightResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationSharePublishProgress {
    pub operation_id: String,
    /// collecting | uploading | checking | complete
    pub phase: String,
    pub completed_artifacts: u64,
    pub total_artifacts: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warnings: Option<Vec<FailureIssue>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub omitted_warning_count: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationShareImportProgress {
    pub operation_id: String,
    /// downloading | installing | committing | complete
    pub phase: String,
    pub completed_artifacts: u64,
    pub total_artifacts: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportConversationShareInput {
    pub share_code: String,
    pub client_request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_workspace_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_workspace_identity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_workspace_kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedArtifact {
    pub artifact_id: String,
    pub display_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_relative_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedConversationShare {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_blocks: Option<Vec<Value>>,
    pub share_id: String,
    pub context_id: String,
    pub title: String,
    pub rows: Vec<ConversationRow>,
    pub unsupported_row_count: u64,
    pub artifacts: Vec<ImportedArtifact>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportConversationShareResult {
    pub workspace_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_identity: Option<String>,
    pub session_id: String,
    pub context_id: String,
    pub share_url: String,
    pub title: String,
    pub reused: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_reason: Option<String>,
}

/// 本端产出的只读副本格式版本 (`IMPORTED_CONVERSATION_SHARE_FORMAT_VERSION`).
pub const IMPORTED_CONVERSATION_SHARE_FORMAT_VERSION: u64 = 1;

/// On-disk read-only copy shape (`importedConversationShareFileSchema`,
/// .strip() semantics: unknown keys ignored, missing required keys rejected).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedConversationShareFile {
    pub format_version: u64,
    pub share_id: String,
    pub context_id: String,
    pub title: String,
    pub rows: Vec<Value>,
    #[serde(default)]
    pub content_blocks: Option<Vec<Value>>,
    pub artifacts: Vec<ImportedArtifact>,
}

impl ImportedConversationShareFile {
    /// zod parity: formatVersion int >= 1, shareId/contextId trim().min(1).
    pub fn parse(v: &Value) -> Option<Self> {
        let parsed: Self = serde_json::from_value(v.clone()).ok()?;
        if parsed.format_version < 1
            || parsed.share_id.trim().is_empty()
            || parsed.context_id.trim().is_empty()
            || parsed
                .artifacts
                .iter()
                .any(|a| a.artifact_id.trim().is_empty())
        {
            return None;
        }
        Some(parsed)
    }
}

// ── connection error normalization ──

const CONNECTION_UNAVAILABLE_ERRORS: [&str; 3] = [
    "fault.conversation.rowsRangeConnectionUntrusted",
    "fault.connection.handshakeRequired",
    "fault.connection.closed",
];

pub fn normalize_connection_error(error: ShareError) -> ShareError {
    if CONNECTION_UNAVAILABLE_ERRORS
        .iter()
        .any(|c| error.code == *c || error.message == *c)
    {
        return ShareError::new(
            "connection_unavailable",
            "Conversation share connection is not ready",
        );
    }
    error
}

// ── keys ──

const DEFAULT_WORKSPACE_KEY: &str = "__default_conversation_workspace__";

pub fn workspace_key_of(path: Option<&str>, identity: Option<&str>) -> String {
    if let Some(id) = identity.map(str::trim).filter(|s| !s.is_empty()) {
        return id.to_string();
    }
    if let Some(p) = path.map(str::trim).filter(|s| !s.is_empty()) {
        return p.to_string();
    }
    DEFAULT_WORKSPACE_KEY.to_string()
}

pub fn import_dedupe_key(share_code: &str, workspace_key: &str) -> String {
    format!("{share_code}\u{0}{workspace_key}")
}

pub fn preview_preflight_key(
    workspace_path: Option<&str>,
    workspace_identity: Option<&str>,
    remote_session_id: Option<&str>,
    session_id: &str,
    product_turn_id: &str,
) -> String {
    [
        workspace_key_of(workspace_path, workspace_identity),
        remote_session_id.unwrap_or("").to_string(),
        session_id.to_string(),
        product_turn_id.to_string(),
    ]
    .join("\u{0}")
}

// ── titles / urls ──

/// `IMPORTED_SHARE_TITLE_PREFIX`: the services layer has no intl; the map holds
/// only en-US, so every locale gets this prefix. Frozen at import time.
pub const IMPORTED_SHARE_TITLE_PREFIX: &str = "From Share: ";

pub fn format_imported_share_session_title(share_title: &str) -> String {
    format!("{IMPORTED_SHARE_TITLE_PREFIX}{}", share_title.trim())
}

/// localizePublishedShare: rewrite the returned record's share_url for the UI
/// locale; unknown URL shapes pass through untouched. The locale prefix map
/// holds only en-US in this build, so the rewrite is locale-independent; the
/// parameter is kept for the TS signature parity.
pub fn localize_published_share(mut share: Value, locale: Option<&str>) -> Value {
    if locale.is_none() {
        return share;
    }
    let Some(url) = share.get("share_url").and_then(Value::as_str) else {
        return share;
    };
    let localized = api::localize_conversation_share_url(url);
    if localized != url {
        share["share_url"] = Value::String(localized);
    }
    share
}

// ── turn ordinals ──

pub fn turn_ordinal_by_product_turn(rows: &[ConversationRow]) -> HashMap<String, u64> {
    let mut result = HashMap::new();
    for row in rows {
        let ConversationRow::TurnHeader(h) = row else { continue };
        let Some(id) = h.base.product_turn_id.as_deref() else {
            continue;
        };
        if result.contains_key(id) {
            continue;
        }
        result.insert(id.to_string(), result.len() as u64 + 1);
    }
    result
}

pub fn row_turn_ordinal(row: &ConversationRow, ordinals: &HashMap<String, u64>) -> Option<u64> {
    row.base()
        .product_turn_id
        .as_deref()
        .and_then(|id| ordinals.get(id).copied())
}

// ── unsafe structure scans ──

fn walk_strings(value: &Value, pred: &dyn Fn(&str) -> bool) -> bool {
    match value {
        Value::String(s) => pred(s),
        Value::Array(items) => items.iter().any(|v| walk_strings(v, pred)),
        // TS: `key === "ref" ? false : recurse` — attachment refs are opaque.
        Value::Object(map) => map
            .iter()
            .any(|(k, v)| k != "ref" && walk_strings(v, pred)),
        _ => false,
    }
}

/// `hasUnsafeShareString`: any string starting with `data:` or `file:`
/// (case-insensitive), skipping `ref` keys (they carry internal references).
pub fn has_unsafe_share_string(row: &ConversationRow) -> bool {
    let v = serde_json::to_value(row).unwrap_or(Value::Null);
    walk_strings(&v, &|s| {
        let l = s.to_lowercase();
        l.starts_with("data:") || l.starts_with("file:")
    })
}

/// `hasUnsupportedArtifactReference`: any `zcode-artifact://` string.
pub fn has_unsupported_artifact_reference(row: &ConversationRow) -> bool {
    let v = serde_json::to_value(row).unwrap_or(Value::Null);
    walk_strings(&v, &|s| s.to_lowercase().starts_with("zcode-artifact://"))
}

// ── sanitizers ──

/// `sanitizeUnsupportedShareStructures`: silently drop finalized structures
/// the V1 public projection cannot carry; running markers stay so
/// `collect_share_structure_issues` still blocks them.
pub fn sanitize_unsupported_share_structures(rows: &[ConversationRow]) -> Vec<ConversationRow> {
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        match row {
            ConversationRow::TimelineMarker(m) => {
                let ty = m.marker.get("type").and_then(Value::as_str).unwrap_or("");
                let running = (ty == "compact"
                    && m.marker.get("status").and_then(Value::as_str) == Some("running"))
                    || (ty == "goalVerify"
                        && m.marker.get("outcome").and_then(Value::as_str) == Some("running"));
                if running {
                    out.push(row.clone());
                }
                // forkNotice / forkCreated / checkpointRestored / compact / goalVerify /
                // goalSet / retryNotice / modelChange: dropped silently.
            }
            ConversationRow::ToolCall(t) if t.tool_name == "EnterPlanMode" => {}
            _ => out.push(row.clone()),
        }
    }
    out
}

/// `removeIndependentArtifactRows`: artifact rows are not an independent
/// discovery source; candidates come from input attachments and visible
/// assistant preview cards, inline images convert separately.
pub fn remove_independent_artifact_rows(rows: &[ConversationRow]) -> Vec<ConversationRow> {
    rows.iter()
        .filter(|r| !matches!(r, ConversationRow::Artifact(_)))
        .cloned()
        .collect()
}

/// `sanitizeUnsupportedShareArtifacts`: drop artifact rows the server will not
/// accept, each with an `artifact_type_not_allowed` warning.
pub fn sanitize_unsupported_share_artifacts(
    rows: &[ConversationRow],
    capabilities: &Capabilities,
    ordinal_rows: &[ConversationRow],
) -> (Vec<ConversationRow>, Vec<FailureIssue>) {
    let ordinals = turn_ordinal_by_product_turn(ordinal_rows);
    let mut warnings = vec![];
    let mut retained = Vec::with_capacity(rows.len());
    for row in rows {
        let ConversationRow::Artifact(a) = row else {
            retained.push(row.clone());
            continue;
        };
        let extension = file_extension(&a.display_name);
        let mime_type = normalized_mime_type(&a.mime_type);
        let allowed = capabilities.allowed_artifacts.iter().find(|c| {
            c.type_ == a.artifact_type
                && extension
                    .as_deref()
                    .map(|e| {
                        c.extensions
                            .iter()
                            .any(|v| v.trim_start_matches('.').to_lowercase() == e)
                    })
                    .unwrap_or(false)
                && c.mime_types
                    .iter()
                    .any(|v| v.to_lowercase() == mime_type)
        });
        if allowed.is_some() {
            retained.push(row.clone());
            continue;
        }
        let mut issue = FailureIssue::new("artifact_type_not_allowed", "artifact");
        issue.row_id = Some(a.base.row_id);
        issue.turn_ordinal = row_turn_ordinal(row, &ordinals);
        issue.product_turn_id = a.base.product_turn_id.clone();
        issue.artifact_display_name = Some(a.display_name.clone());
        issue.artifact_type = Some(a.artifact_type.clone());
        issue.extension = extension;
        issue.mime_type = Some(mime_type);
        issue.allowed_formats = Some(allowed_format_labels(capabilities));
        issue.allowed_artifacts = Some(allowed_artifact_summaries(capabilities));
        warnings.push(issue);
    }
    (retained, warnings)
}

// ── structure issues ──

/// `collectShareStructureIssues`: blocking issues for not-yet-final or unsafe
/// content. Default ordinal source is the row set itself.
pub fn collect_share_structure_issues(
    rows: &[ConversationRow],
    ordinal_rows: Option<&[ConversationRow]>,
) -> Vec<FailureIssue> {
    let ordinals = turn_ordinal_by_product_turn(ordinal_rows.unwrap_or(rows));
    let mut issues = vec![];
    let mut add = |row: &ConversationRow, code: &str| {
        let mut issue = FailureIssue::new(
            code,
            if code == "missing_product_turn" {
                "conversation"
            } else {
                "turn"
            },
        );
        issue.row_id = Some(row.base().row_id);
        issue.turn_ordinal = row_turn_ordinal(row, &ordinals);
        issue.product_turn_id = row.base().product_turn_id.clone();
        issues.push(issue);
    };
    for row in rows {
        if row.base().product_turn_id.is_none() {
            add(row, "missing_product_turn");
        }
        match row {
            ConversationRow::TurnHeader(h) if h.state == "running" => add(row, "running_turn"),
            ConversationRow::AssistantText(t) if t.state == "streaming" => {
                add(row, "streaming_row")
            }
            ConversationRow::Reasoning(t) if t.state == "streaming" => add(row, "streaming_row"),
            ConversationRow::ToolCall(t)
                if t.status == "inputStreaming"
                    || t.status == "pendingApproval"
                    || t.status == "running" =>
            {
                add(row, "active_tool_call")
            }
            ConversationRow::Subagent(s) if s.status == "running" => add(row, "active_subagent"),
            ConversationRow::TimelineMarker(m) => {
                let ty = m.marker.get("type").and_then(Value::as_str).unwrap_or("");
                let running = (ty == "compact"
                    && m.marker.get("status").and_then(Value::as_str) == Some("running"))
                    || (ty == "goalVerify"
                        && m.marker.get("outcome").and_then(Value::as_str) == Some("running"));
                if running {
                    add(row, "unsupported_timeline");
                }
            }
            _ => {}
        }
        if has_unsafe_share_string(row) {
            add(row, "unsafe_url");
        }
        if has_unsupported_artifact_reference(row) {
            add(row, "artifact_protocol_not_ready");
        }
    }
    issues
}

// ── capabilities helpers ──

pub fn allowed_format_labels(capabilities: &Capabilities) -> Vec<String> {
    capabilities
        .allowed_artifacts
        .iter()
        .flat_map(|a| {
            a.extensions
                .iter()
                .map(|e| format!("{} (.{})", a.type_.to_uppercase(), e.trim_start_matches('.')))
                .collect::<Vec<_>>()
        })
        .collect()
}

pub fn allowed_artifact_summaries(capabilities: &Capabilities) -> Vec<AllowedArtifactIssue> {
    capabilities
        .allowed_artifacts
        .iter()
        .map(|a| AllowedArtifactIssue {
            type_: a.type_.clone(),
            extensions: a.extensions.clone(),
            mime_types: a.mime_types.clone(),
        })
        .collect()
}

/// `capabilitiesFingerprint`: sha256 hex of the narrowed capabilities JSON
/// (TS hashes the narrowed object returned by getCapabilities). Computed from
/// the same struct in preflight and publish, so snapshots stay consistent.
pub fn capabilities_fingerprint(capabilities: &Capabilities) -> String {
    hex_sha256(
        serde_json::to_string(&serde_json::to_value(capabilities).unwrap_or(Value::Null))
            .unwrap_or_default()
            .as_bytes(),
    )
}

/// `supportsConversationShareContent(capabilities, type = "workflow", version = 1)`.
pub fn supports_conversation_share_content(
    capabilities: &Capabilities,
    type_: &str,
    version: u64,
) -> bool {
    capabilities
        .content_block_versions
        .as_ref()
        .and_then(|v| v.get(type_))
        .and_then(Value::as_u64)
        .unwrap_or(0)
        >= version
}

pub fn file_extension(file_name: &str) -> Option<String> {
    let base = file_name.replace('\\', "/");
    let base_name = base.rsplit('/').next().unwrap_or(file_name);
    let dot = base_name.rfind('.')?;
    if dot > 0 && dot < base_name.len() - 1 {
        Some(base_name[dot + 1..].to_lowercase())
    } else {
        None
    }
}

pub fn normalized_mime_type(mime: &str) -> String {
    let head = mime.split(';').next().unwrap_or("").trim().to_lowercase();
    if head.is_empty() {
        "application/octet-stream".to_string()
    } else {
        head
    }
}

pub fn attachment_display_name(file_name: &str) -> String {
    let base = file_name.replace('\\', "/");
    let name = base.rsplit('/').next().unwrap_or("").to_string();
    if name.is_empty() {
        "附件".to_string()
    } else {
        name
    }
}

pub fn allowed_artifact_for<'a>(
    capabilities: &'a Capabilities,
    extension: Option<&str>,
    mime_type: &str,
) -> Option<&'a super::preview::AllowedArtifact> {
    let extension = extension?;
    capabilities.allowed_artifacts.iter().find(|a| {
        a.extensions
            .iter()
            .any(|v| v.trim_start_matches('.').to_lowercase() == extension)
            && a.mime_types.iter().any(|v| v.to_lowercase() == mime_type)
    })
}

// ── attachment fault classifiers ──

/// `isDefiniteMissingAttachment`: protocol fault code first; the message
/// regex is only a fallback for old CLIs without structured codes.
pub fn is_definite_missing_attachment(error: &ShareError) -> bool {
    if !error.code.is_empty() {
        if error.code == attachment_faults::SHARE_STAT_NOT_FOUND
            || error.code == attachment_faults::STAT_NOT_FILE
        {
            return true;
        }
        if error.code.starts_with("fault.") {
            return false;
        }
    }
    let m = error.message.to_lowercase();
    m.contains("enoent")
        || m.contains("not found")
        || m.contains("not_found")
        || m.contains("statnotfile")
        || m.contains("is_directory")
}

pub fn is_attachment_authorization_error(error: &ShareError) -> bool {
    if !error.code.is_empty() {
        if error.code == attachment_faults::SHARE_STAT_NOT_AUTHORIZED
            || error.code == attachment_faults::SHARE_READ_NOT_AUTHORIZED
            || error.code == attachment_faults::SHARE_STAT_CONNECTION_UNTRUSTED
            || error.code == attachment_faults::SHARE_READ_CONNECTION_UNTRUSTED
        {
            return true;
        }
        if error.code.starts_with("fault.") {
            return false;
        }
    }
    let m = error.message.to_lowercase();
    m.contains("sharestatnotauthorized")
        || m.contains("sharereadnotauthorized")
        || m.contains("connectionuntrusted")
}

/// `isAttachmentTooLargeError`: the attachment is too big to even stat; a
/// definite block, never a deferred unknown.
pub fn is_attachment_too_large_error(error: &ShareError) -> bool {
    error.code == attachment_faults::SHARE_STAT_TOO_LARGE
        || error.code == attachment_faults::PREVIEW_TOO_LARGE
}

// ── preflight aggregation ──

pub fn build_turn_preflight_results(
    product_turn_ids: &[String],
    turn_ordinal_by_id: &HashMap<String, u64>,
    blocking_issues: &[FailureIssue],
    skippable_warnings: &[FailureIssue],
    deferred_issues: &[FailureIssue],
) -> Vec<ConversationShareTurnPreflightResult> {
    let for_turn = |issues: &[FailureIssue], ordinal: Option<u64>| -> Vec<FailureIssue> {
        issues
            .iter()
            .filter(|issue| {
                issue.turn_ordinal == ordinal
                    || (issue.turn_ordinal.is_none()
                        && issue.row_id.is_none()
                        && issue.artifact_display_name.is_none()
                        && (issue.scope == "conversation" || issue.scope == "transport"))
            })
            .cloned()
            .collect()
    };
    product_turn_ids
        .iter()
        .map(|id| {
            let ordinal = turn_ordinal_by_id.get(id).copied();
            ConversationShareTurnPreflightResult {
                row_budget: None,
                product_turn_id: id.clone(),
                turn_fingerprint: None,
                blocking_issues: for_turn(blocking_issues, ordinal),
                skippable_warnings: for_turn(skippable_warnings, ordinal),
                deferred_issues: for_turn(deferred_issues, ordinal),
            }
        })
        .collect()
}

// ── selection ──

/// `selectRows`: resolve the selection into rows + ordered product turn ids.
pub fn select_rows(
    rows: &[ConversationRow],
    selection: &ShareSelection,
) -> Result<(Vec<ConversationRow>, Vec<String>), ShareError> {
    let invalid = || {
        ShareError::new(
            "invalid_selection",
            "At least one conversation row must be selected",
        )
    };
    let mut selected: HashSet<String> = HashSet::new();
    match selection {
        ShareSelection::All => {
            for row in rows {
                if let ConversationRow::TurnHeader(h) = row {
                    if let Some(id) = h.base.product_turn_id.as_deref() {
                        selected.insert(id.to_string());
                    }
                }
            }
        }
        ShareSelection::ProductTurns { product_turn_ids } => {
            if product_turn_ids.is_empty() {
                return Err(ShareError::new(
                    "invalid_selection",
                    "At least one product turn must be selected",
                ));
            }
            selected.extend(product_turn_ids.iter().cloned());
        }
        ShareSelection::RowAnchors { row_ids } => {
            if row_ids.is_empty() {
                return Err(invalid());
            }
            let unique: HashSet<u64> = row_ids.iter().map(|r| r.to_bits()).collect();
            for bits in unique {
                let row = rows.iter().find(|r| r.base().row_id.to_bits() == bits);
                match row.and_then(|r| r.base().product_turn_id.as_deref()) {
                    Some(id) => {
                        selected.insert(id.to_string());
                    }
                    None => {
                        return Err(ShareError::new(
                            "invalid_selection",
                            "A selected row no longer exists",
                        ))
                    }
                }
            }
        }
    }

    let mut ordered: Vec<String> = vec![];
    let mut header_counts: HashMap<String, u64> = HashMap::new();
    for row in rows {
        let ConversationRow::TurnHeader(h) = row else { continue };
        let Some(id) = h.base.product_turn_id.as_deref() else {
            continue;
        };
        *header_counts.entry(id.to_string()).or_insert(0) += 1;
        if selected.contains(id) {
            ordered.push(id.to_string());
        }
    }
    if ordered.is_empty()
        || ordered.len() != selected.len()
        || ordered
            .iter()
            .any(|id| header_counts.get(id).copied() != Some(1))
    {
        return Err(ShareError::new(
            "invalid_selection",
            "Selected product turns are incomplete or ambiguous",
        ));
    }

    let selected_turn_ids: HashSet<&str> = rows
        .iter()
        .filter_map(|row| match row {
            ConversationRow::TurnHeader(h) => match h.base.product_turn_id.as_deref() {
                Some(id) if selected.contains(id) => Some(h.base.turn_id.as_str()),
                _ => None,
            },
            _ => None,
        })
        .collect();

    // Rows without productTurnId are kept when their turnId is selected so
    // validation rejects them explicitly instead of silently publishing an
    // incomplete conversation.
    let selected_rows: Vec<ConversationRow> = rows
        .iter()
        .filter(|row| {
            match row.base().product_turn_id.as_deref() {
                Some(id) => selected.contains(id),
                None => selected_turn_ids.contains(row.base().turn_id.as_str()),
            }
        })
        .cloned()
        .collect();
    Ok((selected_rows, ordered))
}

// ── issue hygiene (conversationShare.ts) ──

pub const MAX_FAILURE_ISSUES: usize = 5;

fn safe_string_128(value: &Option<String>) -> Option<String> {
    let v = value.as_deref()?;
    if v.chars().count() <= 128 && !v.contains(['/', '\\']) && !v.contains("://") {
        Some(v.to_string())
    } else {
        None
    }
}

fn safe_mime_type(value: &Option<String>) -> Option<String> {
    let v = value.as_deref()?;
    if v.chars().count() <= 128 && is_mime_shape(v) {
        Some(v.to_string())
    } else {
        None
    }
}

fn is_mime_shape(v: &str) -> bool {
    let Some((a, b)) = v.split_once('/') else {
        return false;
    };
    let ok = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'+' | b'-'))
    };
    ok(a) && ok(b)
}

/// `sanitizeFailureIssue`: strip fields that could leak paths/URLs; the issue
/// itself is kept (TS drops only the displayName field now, not the issue).
pub fn sanitize_failure_issue(issue: &FailureIssue) -> FailureIssue {
    let mut out = FailureIssue::new(&issue.code, &issue.scope);
    out.row_id = issue.row_id;
    out.turn_ordinal = issue.turn_ordinal;
    out.product_turn_id = issue
        .product_turn_id
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    out.artifact_display_name = issue
        .artifact_display_name
        .as_deref()
        .map(str::trim)
        .filter(|v| {
            !v.is_empty() && v.chars().count() <= 128 && !v.contains(['/', '\\']) && !v.contains("://")
        })
        .map(str::to_string);
    out.artifact_type = safe_string_128(&issue.artifact_type);
    out.extension = safe_string_128(&issue.extension);
    out.mime_type = safe_mime_type(&issue.mime_type);
    out.actual = issue.actual;
    out.limit = issue.limit;
    out.retry_after_ms = issue.retry_after_ms;
    out.phase = issue.phase.clone();
    let allowed_formats: Vec<String> = issue
        .allowed_formats
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(|v| v.trim().to_string())
        .filter(|v| {
            !v.is_empty() && v.chars().count() <= 128 && !v.contains(['/', '\\']) && !v.contains("://")
        })
        .collect();
    if !allowed_formats.is_empty() {
        out.allowed_formats = Some(allowed_formats);
    }
    let allowed_artifacts: Vec<AllowedArtifactIssue> = issue
        .allowed_artifacts
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(|a| AllowedArtifactIssue {
            type_: a.type_.trim().to_string(),
            extensions: a
                .extensions
                .iter()
                .map(|e| e.trim().trim_start_matches('.').to_string())
                .filter(|e| !e.is_empty() && e.chars().count() <= 32)
                .collect(),
            mime_types: a
                .mime_types
                .iter()
                .map(|m| m.trim().to_lowercase())
                .filter(|m| is_mime_shape(m))
                .collect(),
        })
        .filter(|a| {
            !a.type_.is_empty()
                && !a.type_.contains(['/', '\\'])
                && !a.type_.contains("://")
                && !a.extensions.is_empty()
        })
        .collect();
    if !allowed_artifacts.is_empty() {
        out.allowed_artifacts = Some(allowed_artifacts);
    }
    out.availability = issue.availability.clone();
    out
}

pub struct SanitizedIssues {
    pub issues: Vec<FailureIssue>,
    pub issue_count: u64,
    pub omitted_issue_count: u64,
}

/// `sanitizeConversationShareIssues`: cap at MAX_FAILURE_ISSUES and scrub.
pub fn sanitize_conversation_share_issues(issues: &[FailureIssue]) -> SanitizedIssues {
    let sanitized: Vec<FailureIssue> = issues
        .iter()
        .take(MAX_FAILURE_ISSUES)
        .map(sanitize_failure_issue)
        .collect();
    SanitizedIssues {
        issue_count: issues.len() as u64,
        omitted_issue_count: issues.len().saturating_sub(sanitized.len()) as u64,
        issues: sanitized,
    }
}

/// `inferFailureReasonCode`: order matters; first match wins.
pub fn infer_failure_reason_code(message: &str) -> &'static str {
    let m = message.to_lowercase();
    let has = |needle: &str| m.contains(needle);
    if has("running turns") {
        return "running_turn";
    }
    if has("streaming rows") {
        return "streaming_row";
    }
    if has("active tool calls") {
        return "active_tool_call";
    }
    if has("active subagents") || has("subagent detail") {
        return "active_subagent";
    }
    if has("attachment") || has("public input contains local write identity") {
        return "input_attachment";
    }
    if has("inline tool images") {
        return "inline_tool_image";
    }
    if has("timeline") || has("fork") || has("checkpoint") || has("summary references") {
        return "unsupported_timeline";
    }
    if has("local and inline urls") {
        return "unsafe_url";
    }
    if has("missing its product turn") || has("product turn identity") {
        return "missing_product_turn";
    }
    if has("selected product turns") || has("selected row") || has("selection") {
        return "invalid_selection";
    }
    if has("not allowed by server capabilities") {
        return "artifact_type_not_allowed";
    }
    if has("extension is missing") {
        return "artifact_extension_missing";
    }
    if has("outside the workspace") {
        return "artifact_outside_workspace";
    }
    if has("changed after") || has("file changed") || has("size/mtime") {
        return "artifact_changed";
    }
    if has("artifact ended")
        || has("artifact source")
        || has("artifact chunk")
        || has("artifact readable")
        || has("artifact cannot be read")
    {
        return "artifact_read_failed";
    }
    if has("artifact identifiers")
        || has("artifact manifest")
        || has("artifact acknowledgement")
        || has("artifact missing")
    {
        return "artifact_manifest";
    }
    if has("payload") || has("too many rows") || has("too many artifacts") {
        return "payload_limit";
    }
    "invalid_conversation"
}

// ── import file naming ──

/// `sanitizeFileSegment`. Deviation: no NFKC normalization (see module doc).
pub fn sanitize_file_segment(value: &str) -> String {
    const FORBIDDEN: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
    value
        .chars()
        .map(|c| {
            if (c as u32) < 32 || FORBIDDEN.contains(&c) {
                '-'
            } else {
                c
            }
        })
        .collect()
}

/// `uniqueImportedFileName`: collision-safe final name for a shared artifact.
pub fn unique_imported_file_name(
    display_name: &str,
    artifact_id: &str,
    used_names: &mut HashSet<String>,
) -> String {
    let base = display_name.replace('\\', "/");
    let base_name = base.rsplit('/').next().unwrap_or("");
    let sanitized = sanitize_file_segment(base_name);
    let trimmed = sanitized.trim_matches(|c| c == '.' || c == ' ');
    let truncated: String = trimmed.chars().take(180).collect();
    let base = if truncated.is_empty() {
        "artifact".to_string()
    } else {
        truncated
    };
    let mut candidate = base.clone();
    if used_names.contains(&candidate.to_lowercase()) {
        let suffix: String = artifact_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .chars()
            .rev()
            .take(8)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        let suffix = if suffix.is_empty() {
            "artifact".to_string()
        } else {
            suffix
        };
        // Insert before the final extension dot (dot index > 0, byte-safe via
        // char_indices).
        let dot = base
            .char_indices()
            .filter(|(_, c)| *c == '.')
            .map(|(i, _)| i)
            .next_back()
            .filter(|i| *i > 0);
        candidate = match dot {
            Some(i) => format!("{}-{}{}", &base[..i], suffix, &base[i..]),
            None => format!("{base}-{suffix}"),
        };
    }
    used_names.insert(candidate.to_lowercase());
    candidate
}

// ── tool display projection (conversation-share-tool-presentation.ts) ──

const TOOL_DISPLAY_OMIT: [&str; 6] = [
    "outputPath",
    "input",
    "targetApp",
    "media",
    "ui",
    "permissionStatus",
];

const TOOL_DISPLAY_PUBLIC_KINDS: [&str; 8] = [
    "bash_output",
    "file_diff",
    "local_agent_message",
    "task_stop",
    "task_output",
    "respond_to_coordinator",
    "mcp_tool",
    "cua",
];

/// `projectShareToolDisplay`: copy only the public keys of a recognized
/// terminal display. Deviation: per-kind strict schema validation is deferred
/// to the toolDisplay.ts port; unrecognized kinds still project to None.
pub fn project_share_tool_display(value: &Value) -> Option<Value> {
    let record = value.as_object()?;
    let kind = record.get("kind")?.as_str()?;
    if !TOOL_DISPLAY_PUBLIC_KINDS.contains(&kind) {
        return None;
    }
    let mut out = serde_json::Map::new();
    for (key, v) in record {
        if TOOL_DISPLAY_OMIT.contains(&key.as_str()) || v.is_null() {
            continue;
        }
        out.insert(key.clone(), v.clone());
    }
    Some(Value::Object(out))
}

// ── inline tool images (conversationShareInlineImages.ts) ──

pub struct ToolImageRef {
    pub resource_id: String,
    pub mime_type: String,
}

pub struct InlineImagesOutcome {
    pub rows: Vec<ConversationRow>,
    pub bytes_by_source_ref: HashMap<String, Vec<u8>>,
    pub warnings: Vec<FailureIssue>,
    /// rowId (int-valued) -> image refs for the projection's toolImages input.
    pub tool_images: HashMap<i64, Vec<ToolImageRef>>,
}

/// `materializeConversationShareInlineImages`: convert inline tool images to
/// artifact rows with bytes captured at share time; deterministic between
/// preflight and publish, no new file-read channel.
pub fn materialize_conversation_share_inline_images(
    source_rows: &[ConversationRow],
    capabilities: &Capabilities,
    turn_ordinals: &HashMap<String, u64>,
) -> InlineImagesOutcome {
    let mut rows: Vec<ConversationRow> = Vec::with_capacity(source_rows.len());
    let mut tool_images: HashMap<i64, Vec<ToolImageRef>> = HashMap::new();
    let mut bytes_by_source_ref: HashMap<String, Vec<u8>> = HashMap::new();
    let mut warnings: Vec<FailureIssue> = vec![];
    let mut next_row_id = source_rows
        .iter()
        .map(|r| r.base().row_id)
        .fold(0.0_f64, f64::max);

    for row in source_rows {
        let ConversationRow::ToolCall(tool) = row else {
            rows.push(row.clone());
            continue;
        };
        let display = tool
            .display
            .as_ref()
            .filter(|d| d.get("kind").and_then(Value::as_str) == Some("node_repl_images"));
        let media: Vec<&Value> = tool
            .output
            .as_ref()
            .and_then(|o| o.display.as_ref())
            .filter(|d| d.get("kind").and_then(Value::as_str) == Some("cua"))
            .and_then(|d| d.get("media"))
            .and_then(Value::as_array)
            .map(|a| a.iter().collect())
            .unwrap_or_default();
        if media.iter().any(|item| {
            item.get("artifactUri").is_some_and(|v| !v.is_null())
                && item.get("data").is_none_or(|v| v.is_null())
        }) {
            // Resource reference without publicly readable bytes: keep the
            // text fallback, do not carry local read access into the share.
            let mut w = FailureIssue::new("content_unavailable", "turn");
            w.row_id = Some(tool.base.row_id);
            w.product_turn_id = tool.base.product_turn_id.clone();
            warnings.push(w);
        }
        let mut images: Vec<(String, String)> = vec![]; // (base64, mimeType)
        if let Some(d) = display {
            if let Some(arr) = d.get("images").and_then(Value::as_array) {
                for img in arr {
                    let base64 = img.get("base64").and_then(Value::as_str).unwrap_or("");
                    let mime = img.get("mimeType").and_then(Value::as_str).unwrap_or("");
                    images.push((base64.to_string(), mime.to_string()));
                }
            }
        }
        for item in &media {
            let data = item.get("data").and_then(Value::as_str);
            let mime = item.get("mimeType").and_then(Value::as_str).unwrap_or("");
            if let Some(data) = data {
                if mime.to_lowercase().starts_with("image/") {
                    let stripped = data
                        .split_once(";base64,")
                        .map(|(_, b)| b)
                        .unwrap_or(data);
                    images.push((stripped.to_string(), mime.to_string()));
                }
            }
        }
        // Strip the display from the row when it was node_repl_images.
        if display.is_some() {
            let mut tool = tool.clone();
            tool.display = None;
            rows.push(ConversationRow::ToolCall(tool));
        } else {
            rows.push(row.clone());
        }

        for (index, (base64, mime)) in images.iter().enumerate() {
            let mime_type = mime.to_lowercase();
            let allowed = capabilities.allowed_artifacts.iter().find(|c| {
                c.type_ == "image"
                    && c.mime_types.iter().any(|m| m.to_lowercase() == mime_type)
            });
            let known: [(&str, [&str; 2]); 5] = [
                ("image/png", ["png", ""]),
                ("image/jpeg", ["jpg", "jpeg"]),
                ("image/webp", ["webp", ""]),
                ("image/gif", ["gif", ""]),
                ("image/svg+xml", ["svg", ""]),
            ];
            let extension = allowed.and_then(|a| {
                a.extensions
                    .iter()
                    .map(|v| v.trim_start_matches('.').to_lowercase())
                    .find(|value| {
                        known
                            .iter()
                            .find(|(m, _)| *m == mime_type)
                            .map(|(_, exts)| exts.iter().any(|e| !e.is_empty() && e == value))
                            .unwrap_or(false)
                    })
            });
            let display_name = format!(
                "tool-image-{}-{}.{}",
                tool.base.row_id,
                index + 1,
                extension.as_deref().unwrap_or("image")
            );
            let mut issue = FailureIssue::new("", "artifact");
            issue.row_id = Some(tool.base.row_id);
            issue.product_turn_id = tool.base.product_turn_id.clone();
            issue.turn_ordinal = tool
                .base
                .product_turn_id
                .as_deref()
                .and_then(|id| turn_ordinals.get(id).copied());
            issue.artifact_display_name = Some(display_name.clone());
            issue.artifact_type = Some("image".to_string());
            issue.mime_type = Some(mime_type.clone());

            let Some(extension) = extension else {
                let mut w = issue.clone();
                w.code = "artifact_type_not_allowed".to_string();
                w.allowed_artifacts = Some(allowed_artifact_summaries(capabilities));
                warnings.push(w);
                continue;
            };
            let bytes = decode_base64_lenient(base64);
            let valid = bytes
                .as_ref()
                .map(|b| !b.is_empty() && reencode_matches(b, base64))
                .unwrap_or(false);
            if !valid {
                let mut w = issue.clone();
                w.code = "artifact_read_failed".to_string();
                w.availability = Some("unknown".to_string());
                warnings.push(w);
                continue;
            }
            let bytes = bytes.unwrap();
            let ref_ = format!("inline-tool-image:{}:{index}", tool.base.row_id);
            bytes_by_source_ref.insert(ref_.clone(), bytes.clone());
            tool_images
                .entry(tool.base.row_id as i64)
                .or_default()
                .push(ToolImageRef {
                    resource_id: ref_.clone(),
                    mime_type: mime_type.clone(),
                });
            next_row_id += 1.0;
            let _ = extension;
            rows.push(ConversationRow::Artifact(ArtifactRow {
                base: RowBase {
                    row_id: next_row_id,
                    turn_id: tool.base.turn_id.clone(),
                    entity_id: None,
                    product_turn_id: tool.base.product_turn_id.clone(),
                    visibility: None,
                    created_at: tool.base.created_at,
                    created_at_seq: tool.base.created_at_seq,
                    actions: None,
                },
                artifact_version_id: ref_.clone(),
                logical_artifact_key: ref_.clone(),
                display_name,
                artifact_type: "image".to_string(),
                mime_type,
                size_bytes: bytes.len() as f64,
                sha256: hex_sha256(&bytes),
                ref_,
                state: "current".to_string(),
            }));
        }
    }
    InlineImagesOutcome {
        rows,
        bytes_by_source_ref,
        warnings,
        tool_images,
    }
}

fn hex_sha256(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Buffer.from(base64) tolerance: ignore characters outside the alphabet.
fn decode_base64_lenient(input: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    let filtered: String = input
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '+' || *c == '/' || *c == '=')
        .collect();
    let no_pad = filtered.trim_end_matches('=');
    base64::engine::general_purpose::STANDARD_NO_PAD
        .decode(no_pad)
        .ok()
}

/// TS recheck: re-encode and compare without padding, catching corrupt input
/// that lenient decoding would otherwise hide.
fn reencode_matches(bytes: &[u8], original: &str) -> bool {
    use base64::Engine;
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    let encoded = encoded.trim_end_matches('=');
    let filtered: String = original
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '+' || *c == '/' || *c == '=')
        .collect();
    let original = filtered.trim_end_matches('=');
    encoded == original
}


// ── bounded concurrency ──

/// `mapWithConcurrency`: bounded parallel map with input-order output. Sync
/// port over scoped threads; each stat is a blocking network round-trip on
/// remote workspaces, and classification stays deterministic.
pub fn map_with_concurrency<Input, Output>(
    items: &[Input],
    limit: usize,
    run: &(dyn Fn(&Input, usize) -> Output + Sync),
) -> Vec<Output>
where
    Input: Sync,
    Output: Send,
{
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;
    if items.is_empty() {
        return vec![];
    }
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<Output>>> = Mutex::new((0..items.len()).map(|_| None).collect());
    let workers = limit.min(items.len());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, Ordering::Relaxed);
                if index >= items.len() {
                    return;
                }
                let value = run(&items[index], index);
                crate::lock_recover(&results)[index] = Some(value);
            });
        }
    });
    let mut results = results.into_inner().unwrap();
    results.drain(..).map(Option::unwrap).collect()
}

/// `settle`: capture the failure for ordered classification later.
pub enum Settled<T> {
    Ok(T),
    Err(ShareError),
}

pub fn settle<T>(run: impl FnOnce() -> Result<T, ShareError>) -> Settled<T> {
    match run() {
        Ok(v) => Settled::Ok(v),
        Err(e) => Settled::Err(e),
    }
}

// ── rows loading (loadAllRows) ──

#[derive(Debug)]
pub struct ConversationRowsRead {
    pub rows: Vec<ConversationRow>,
    pub revision: u64,
    pub log_epoch: String,
}

pub const ROWS_RANGE_MAX_LIMIT: u32 = 200;

/// `loadAllRows`: page backwards from the tail until the oldest row; the
/// watermark must not move mid-read and pagination must advance.
pub fn load_all_rows(
    bridge: &dyn super::bridge::ConversationRowsBridge,
    session_id: &str,
) -> Result<ConversationRowsRead, ShareError> {
    let mut pages: Vec<Vec<ConversationRow>> = vec![];
    let mut before_row_id: Option<u64> = None;
    let mut log_epoch: Option<String> = None;
    let mut revision: Option<u64> = None;
    loop {
        let result = bridge.rows_range(&super::bridge::RowsRangeParams {
            session_id: session_id.to_string(),
            before_row_id,
            limit: ROWS_RANGE_MAX_LIMIT,
        })?;
        if (log_epoch.is_some() && result.at_log_epoch != *log_epoch.as_ref().unwrap())
            || (revision.is_some() && result.at_revision != revision.unwrap())
        {
            return Err(ShareError::new(
                "invalid_conversation",
                "Conversation changed while preparing share",
            ));
        }
        log_epoch = Some(result.at_log_epoch.clone());
        revision = Some(result.at_revision);
        let first_row_id = result.rows.first().map(|r| r.base().row_id);
        let has_more = result.has_more;
        pages.insert(0, result.rows);
        if !has_more {
            break;
        }
        let first = first_row_id.ok_or_else(|| {
            ShareError::new("invalid_contract", "Conversation row pagination did not advance")
        })?;
        if before_row_id == Some(first as u64) {
            return Err(ShareError::new(
                "invalid_contract",
                "Conversation row pagination did not advance",
            ));
        }
        before_row_id = Some(first as u64);
    }
    let rows: Vec<ConversationRow> = pages.into_iter().flatten().collect();
    for pair in rows.windows(2) {
        if pair[0].base().row_id >= pair[1].base().row_id {
            return Err(ShareError::new(
                "invalid_contract",
                "Conversation rows are not globally ordered",
            ));
        }
    }
    let (Some(log_epoch), Some(revision)) = (log_epoch, revision) else {
        return Err(ShareError::new(
            "invalid_contract",
            "Conversation rows are missing a read watermark",
        ));
    };
    Ok(ConversationRowsRead {
        rows,
        revision,
        log_epoch,
    })
}

// ── service ──

pub const DEFAULT_CONFIRM_POLL_INTERVAL_MS: u64 = 5_000;
pub const DEFAULT_CONFIRM_POLL_TIMEOUT_MS: u64 = 120_000;
pub const DOWNLOAD_TIMEOUT_MS: u64 = 120_000;
/// `PREVIEW_PREFLIGHT_SNAPSHOT_MAX_ENTRIES`: preflight snapshots for sessions
/// that never publish must not grow the long-lived host without bound.
pub const PREVIEW_PREFLIGHT_SNAPSHOT_MAX_ENTRIES: usize = 200;

pub struct ShareServiceConfig {
    pub confirm_poll_interval_ms: u64,
    pub confirm_poll_timeout_ms: u64,
    pub download_timeout_ms: u64,
    pub share_web_url: String,
    pub conversation_workspace_root: String,
}

/// Map a classified client error onto the share-layer error type. The
/// original kind becomes the code; request/status details are host-log only.
pub fn api_err(e: super::client::ShareApiError) -> ShareError {
    ShareError::new(e.kind, e.message)
}

/// `confirmUntilReady`: serially retry the 3215 safety-check non-terminal
/// until the deadline; never re-prepare, never wait forever. now/sleep are
/// injected so tests do not wait in real time.
pub fn confirm_until_ready<T: super::client::ShareHttpTransport>(
    client: &super::client::ConversationShareHttpClient<T>,
    preparation_id: &str,
    request: &Value,
    poll_interval_ms: u64,
    poll_timeout_ms: u64,
    now_ms: &dyn Fn() -> f64,
    sleep: &dyn Fn(u64),
) -> Result<super::api::ShareRecord, ShareError> {
    let mut deadline: Option<f64> = None;
    loop {
        match client.confirm(preparation_id, request) {
            Ok(record) => return Ok(record),
            Err(e) => {
                if e.kind != "safety_check_pending" {
                    return Err(api_err(e));
                }
                let current = now_ms();
                let deadline = deadline.get_or_insert(current + poll_timeout_ms as f64);
                let remaining = *deadline - current;
                if remaining <= 0.0 {
                    return Err(ShareError::new(
                        "safety_check_timeout",
                        "Conversation share safety check timed out",
                    ));
                }
                let requested = e.retry_after_ms.unwrap_or(poll_interval_ms) as f64;
                sleep(requested.min(remaining) as u64);
                if now_ms() >= *deadline {
                    return Err(ShareError::new(
                        "safety_check_timeout",
                        "Conversation share safety check timed out",
                    ));
                }
            }
        }
    }
}

/// Preflight snapshot store with FIFO eviction (`setPreviewPreflightSnapshot`):
/// re-inserting a key moves it to the back, so eviction is truly least
/// recently updated.
#[derive(Default)]
pub struct PreviewPreflightSnapshots {
    entries: Vec<(String, super::discovery::PreviewPreflightSnapshot)>,
}

impl PreviewPreflightSnapshots {
    pub fn set(&mut self, key: String, snapshot: super::discovery::PreviewPreflightSnapshot) {
        self.entries.retain(|(k, _)| *k != key);
        self.entries.push((key, snapshot));
        while self.entries.len() > PREVIEW_PREFLIGHT_SNAPSHOT_MAX_ENTRIES {
            self.entries.remove(0);
        }
    }

    pub fn get(&self, key: &str) -> Option<&super::discovery::PreviewPreflightSnapshot> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn delete(&mut self, key: &str) {
        self.entries.retain(|(k, _)| k != key);
    }

    /// `clearPreviewPreflightSnapshots`: drop every snapshot for a
    /// workspace+session prefix once the share ends.
    pub fn clear_prefix(&mut self, prefix: &str) {
        self.entries.retain(|(k, _)| !k.starts_with(prefix));
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}


// ── the service (conversationShareService.ts) ──

use std::sync::{Arc, Mutex};

/// `SHARE_PREFLIGHT_STAT_CONCURRENCY`: each stat is a network round-trip on
/// remote workspaces; bounded parallelism without hammering the remote host.
pub const SHARE_PREFLIGHT_STAT_CONCURRENCY: usize = 6;

/// Session lifecycle port the import path needs (`zcodeSessionService`).
/// Implemented hub-side by dispatching the `zcode-session` channel.
pub trait ShareSessionCreator: Send + Sync {
    fn list_sessions(&self, workspace_path: &str, limit: u64) -> Result<Vec<Value>, ShareError>;
    /// createSession({workspacePath, workspaceIdentity?, sessionId, persistence, importedHistory})
    /// -> {session: {sessionId, title, ...}}.
    fn create_session(&self, params: Value) -> Result<Value, ShareError>;
}

pub struct ConversationShareService<T: super::client::ShareHttpTransport> {
    pub client: super::client::ConversationShareHttpClient<T>,
    pub artifact_source: Arc<dyn super::discovery::ArtifactSource>,
    pub bridge: Arc<dyn super::bridge::ConversationRowsBridge>,
    pub config: ShareServiceConfig,
    pub preview_snapshots: Mutex<PreviewPreflightSnapshots>,
    publish_phases: Mutex<HashMap<String, String>>,
    publish_progress: Option<Box<dyn Fn(&ConversationSharePublishProgress) + Send + Sync>>,
    pub session_creator: Option<Arc<dyn ShareSessionCreator>>,
    completed_imports: Mutex<HashMap<String, ImportConversationShareResult>>,
    completed_imports_by_workspace: Mutex<HashMap<String, ImportConversationShareResult>>,
    import_progress: Mutex<Option<Box<dyn Fn(&ConversationShareImportProgress) + Send + Sync>>>,
}

fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as f64)
        .unwrap_or(0.0)
}

/// `collectArtifactManifestIssues`.
pub fn collect_artifact_manifest_issues(
    capabilities: &Capabilities,
    artifacts: &[super::projection::PublicArtifact],
) -> Vec<FailureIssue> {
    let mut issues = vec![];
    if artifacts.len() as u64 > capabilities.max_artifact_count {
        let mut i = FailureIssue::new("artifact_count_limit", "conversation");
        i.actual = Some(artifacts.len() as f64);
        i.limit = Some(capabilities.max_artifact_count as f64);
        issues.push(i);
    }
    let mut artifact_ids: HashSet<&str> = HashSet::new();
    let mut declared_total: f64 = 0.0;
    for artifact in artifacts {
        let d = &artifact.descriptor;
        if artifact_ids.contains(d.artifact_id.as_str()) {
            let mut i = FailureIssue::new("artifact_manifest", "artifact");
            i.artifact_display_name = Some(d.display_name.clone());
            issues.push(i);
            continue;
        }
        artifact_ids.insert(d.artifact_id.as_str());
        declared_total += d.size_bytes;
        if d.size_bytes > capabilities.max_artifact_bytes as f64 {
            let mut i = FailureIssue::new("artifact_size_limit", "artifact");
            i.artifact_display_name = Some(d.display_name.clone());
            i.artifact_type = Some(d.artifact_type.clone());
            i.extension = Some(d.extension.clone());
            i.mime_type = Some(d.mime_type.clone());
            i.actual = Some(d.size_bytes);
            i.limit = Some(capabilities.max_artifact_bytes as f64);
            issues.push(i);
        }
        let allowed = capabilities.allowed_artifacts.iter().any(|c| {
            c.type_ == d.artifact_type
                && c.extensions
                    .iter()
                    .any(|e| e.trim_start_matches('.').to_lowercase() == d.extension)
                && c.mime_types
                    .iter()
                    .any(|m| m.to_lowercase() == d.mime_type.to_lowercase())
        });
        if !allowed {
            let mut i = FailureIssue::new("artifact_type_not_allowed", "artifact");
            i.artifact_display_name = Some(d.display_name.clone());
            i.artifact_type = Some(d.artifact_type.clone());
            i.extension = Some(d.extension.clone());
            i.mime_type = Some(d.mime_type.clone());
            i.allowed_formats = Some(allowed_format_labels(capabilities));
            i.allowed_artifacts = Some(allowed_artifact_summaries(capabilities));
            issues.push(i);
        }
    }
    if declared_total > capabilities.max_total_artifact_bytes as f64 {
        let mut i = FailureIssue::new("artifact_total_size_limit", "conversation");
        i.actual = Some(declared_total);
        i.limit = Some(capabilities.max_total_artifact_bytes as f64);
        issues.push(i);
    }
    issues
}

/// Serialize a descriptor for the wire. JSON.stringify renders integral
/// numbers without a fraction; serde_json keeps `.0` on f64, which the wire
/// validators reject as "not an int". Normalize whole f64 fields to ints.
pub fn artifact_descriptor_wire_value(
    d: &super::projection::ArtifactDescriptor,
) -> Result<Value, ShareError> {
    let mut v = serde_json::to_value(d).map_err(|e| ShareError::new("invalid_contract", e.to_string()))?;
    if let Some(n) = v.get("size_bytes").and_then(Value::as_f64) {
        if n.fract() == 0.0 && n >= 0.0 && n <= u64::MAX as f64 {
            v["size_bytes"] = Value::from(n as u64);
        }
    }
    Ok(v)
}

/// `validateArtifactManifest`.
fn validate_artifact_manifest(
    capabilities: &Capabilities,
    artifacts: &[super::projection::PublicArtifact],
) -> Result<(), ShareError> {
    let issues = collect_artifact_manifest_issues(capabilities, artifacts);
    if issues.is_empty() {
        return Ok(());
    }
    let has_type = issues.iter().any(|i| i.code == "artifact_type_not_allowed");
    let mut e = ShareError::new(
        if has_type {
            "artifact_not_allowed"
        } else {
            "limit_exceeded"
        },
        "Conversation artifacts cannot be shared",
    );
    e.issues = issues;
    Err(e)
}

struct SelectedRows {
    rows: Vec<ConversationRow>,
    product_turn_ids: Vec<String>,
}

impl<T: super::client::ShareHttpTransport> ConversationShareService<T> {
    pub fn new(
        client: super::client::ConversationShareHttpClient<T>,
        artifact_source: Arc<dyn super::discovery::ArtifactSource>,
        bridge: Arc<dyn super::bridge::ConversationRowsBridge>,
        config: ShareServiceConfig,
        publish_progress: Option<Box<dyn Fn(&ConversationSharePublishProgress) + Send + Sync>>,
    ) -> Self {
        let mut svc = Self {
            client,
            artifact_source,
            bridge,
            config,
            preview_snapshots: Mutex::new(PreviewPreflightSnapshots::default()),
            publish_phases: Mutex::new(HashMap::new()),
            publish_progress,
            session_creator: None,
            completed_imports: Mutex::new(HashMap::new()),
            completed_imports_by_workspace: Mutex::new(HashMap::new()),
            import_progress: Mutex::new(None),
        };
        svc.load_completed_import_index();
        svc
    }

    pub fn with_session_creator(mut self, c: Arc<dyn ShareSessionCreator>) -> Self {
        self.cleanup_abandoned_imports(c.as_ref());
        self.session_creator = Some(c);
        self
    }

    pub fn set_import_progress(&self, f: Option<Box<dyn Fn(&ConversationShareImportProgress) + Send + Sync>>) {
        *crate::lock_recover(&self.import_progress) = f;
    }

    pub fn get_capabilities(&self) -> Result<Capabilities, ShareError> {
        self.client.get_capabilities().map(|(c, _, _)| c).map_err(api_err)
    }

    fn load_capabilities(&self) -> Result<Capabilities, ShareError> {
        self.client.get_capabilities().map(|(c, _, _)| c).map_err(api_err)
    }

    fn report(
        &self,
        operation_id: Option<&str>,
        phase: &str,
        completed_artifacts: u64,
        total_artifacts: u64,
        warnings: Option<SanitizedIssues>,
    ) {
        let Some(operation_id) = operation_id else { return };
        if operation_id.is_empty() {
            return;
        }
        self.publish_phases
            .lock()
            .unwrap()
            .insert(operation_id.to_string(), phase.to_string());
        if let Some(cb) = &self.publish_progress {
            cb(&ConversationSharePublishProgress {
                operation_id: operation_id.to_string(),
                phase: phase.to_string(),
                completed_artifacts,
                total_artifacts,
                warnings: warnings.as_ref().map(|w| w.issues.clone()),
                omitted_warning_count: warnings.map(|w| w.omitted_issue_count),
            });
        }
    }

    /// Shared front half of preflight/publish: sanitize + workflow snapshot +
    /// warnings, mirroring the TS pipeline order.
    #[allow(clippy::too_many_arguments)]
    fn prepare_selection(
        &self,
        bridge: &dyn super::bridge::ConversationRowsBridge,
        session_id: &str,
        capabilities: &Capabilities,
        conversation_rows: &[ConversationRow],
        selected: &SelectedRows,
        preflight: bool,
    ) -> (
        super::workflow::WorkflowSnapshotOutcome,
        Vec<FailureIssue>,
        Vec<FailureIssue>,
        HashMap<String, Vec<u8>>,
    ) {
        let inline = materialize_conversation_share_inline_images(
            &remove_independent_artifact_rows(&sanitize_unsupported_share_structures(
                &selected.rows,
            )),
            capabilities,
            &turn_ordinal_by_product_turn(conversation_rows),
        );
        let (artifact_rows, artifact_warnings) = sanitize_unsupported_share_artifacts(
            &inline.rows,
            capabilities,
            conversation_rows,
        );
        let workflow_snapshot = super::workflow::collect_conversation_share_workflow_snapshot(
            bridge,
            session_id,
            &artifact_rows,
            conversation_rows,
            capabilities,
            now_ms(),
            preflight,
        );
        let mut inline_warnings = inline.warnings;
        if !supports_conversation_share_content(capabilities, "tool-presentation", 1) {
            for row in &selected.rows {
                if let ConversationRow::ToolCall(t) = row {
                    let projects = t
                        .output
                        .as_ref()
                        .and_then(|o| o.display.as_ref())
                        .and_then(project_share_tool_display)
                        .is_some();
                    let repl_images = t
                        .display
                        .as_ref()
                        .and_then(|d| d.get("kind"))
                        .and_then(Value::as_str)
                        == Some("node_repl_images");
                    if projects || repl_images {
                        let mut w = FailureIssue::new("content_unavailable", "turn");
                        w.product_turn_id = t.base.product_turn_id.clone();
                        w.row_id = Some(t.base.row_id);
                        inline_warnings.push(w);
                    }
                }
            }
        }
        let ordinals = turn_ordinal_by_product_turn(conversation_rows);
        let content_warnings: Vec<FailureIssue> = workflow_snapshot
            .drafts
            .iter()
            .filter(|draft| {
                let unavailable = draft
                    .payload
                    .get("unavailable")
                    .map(|v| v.as_bool().unwrap_or(!v.is_null()))
                    .unwrap_or(false);
                let artifact_unavailable = draft
                    .payload
                    .get("artifacts")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter().any(|a| {
                            a.get("unavailable")
                                .map(|v| v.as_bool().unwrap_or(!v.is_null()))
                                .unwrap_or(false)
                        })
                    })
                    .unwrap_or(false);
                unavailable
                    || artifact_unavailable
                    || !supports_conversation_share_content(capabilities, "workflow", 1)
            })
            .map(|draft| {
                let mut w = FailureIssue::new("content_unavailable", "turn");
                w.product_turn_id = Some(draft.product_turn_id.clone());
                w.turn_ordinal = ordinals.get(&draft.product_turn_id).copied();
                w
            })
            .collect();
        (
            workflow_snapshot,
            inline_warnings,
            {
                let mut v = artifact_warnings;
                v.extend(content_warnings);
                v
            },
            inline.bytes_by_source_ref,
        )
    }

    /// `preflight`.
    pub fn preflight(
        &self,
        input: &ConversationSharePreflightInput,
    ) -> Result<ConversationSharePreflightResult, ShareError> {
        self.preflight_inner(input).map_err(normalize_connection_error)
    }

    fn preflight_inner(
        &self,
        input: &ConversationSharePreflightInput,
    ) -> Result<ConversationSharePreflightResult, ShareError> {
        let capabilities = self.load_capabilities()?;
        let fingerprint = capabilities_fingerprint(&capabilities);
        let supported_artifact_types = allowed_artifact_summaries(&capabilities);
        let conversation = load_all_rows(self.bridge.as_ref(), &input.session_id)?;
        let mut blocking_issues: Vec<FailureIssue> = vec![];
        let mut skippable_warnings: Vec<FailureIssue> = vec![];
        let mut deferred_issues: Vec<FailureIssue> = vec![];

        let selected = match select_rows(&conversation.rows, &input.selection) {
            Ok((rows, product_turn_ids)) => SelectedRows {
                rows,
                product_turn_ids,
            },
            Err(e) if e.code == "invalid_selection" => {
                blocking_issues.push(FailureIssue::new("invalid_selection", "conversation"));
                return Ok(ConversationSharePreflightResult {
                    revision: conversation.revision,
                    log_epoch: conversation.log_epoch,
                    capabilities_fingerprint: fingerprint,
                    blocking_issues,
                    skippable_warnings,
                    deferred_issues,
                    supported_artifact_types,
                    turn_results: vec![],
                });
            }
            Err(e) => return Err(e),
        };

        let (workflow_snapshot, mut inline_warnings, mut other_warnings, _inline_bytes) = self
            .prepare_selection(
                self.bridge.as_ref(),
                &input.session_id,
                &capabilities,
                &conversation.rows,
                &selected,
                true,
            );
        let selected_rows = &workflow_snapshot.rows;
        let ordinals = turn_ordinal_by_product_turn(&conversation.rows);
        skippable_warnings.append(&mut inline_warnings);
        skippable_warnings.append(&mut other_warnings);
        blocking_issues.extend(collect_share_structure_issues(
            selected_rows,
            Some(&conversation.rows),
        ));

        let mut has_shareable_content = selected_rows.iter().any(|row| match row {
            ConversationRow::TurnHeader(_) | ConversationRow::TimelineMarker(_) => false,
            ConversationRow::AssistantText(t) => !t.text.trim().is_empty(),
            ConversationRow::Reasoning(t) => !t.text.trim().is_empty(),
            ConversationRow::UserInput(u) => !u.text.trim().is_empty(),
            ConversationRow::ToolCall(t) => {
                !t.input_text.trim().is_empty()
                    || t.output
                        .as_ref()
                        .map(|o| !o.text.trim().is_empty())
                        .unwrap_or(false)
                    || t.error
                        .as_ref()
                        .and_then(|e| e.get("message"))
                        .and_then(Value::as_str)
                        .map(|m| !m.trim().is_empty())
                        .unwrap_or(false)
            }
            _ => true,
        });

        // Attachment checks: collect, stat with bounded concurrency, classify
        // in the original order.
        struct AttachmentCheck<'a> {
            row: &'a super::rows::UserInputRow,
            attachment_index: usize,
            allowed: bool,
            base_issue: FailureIssue,
        }
        let mut checks: Vec<AttachmentCheck> = vec![];
        for row in selected_rows {
            let ConversationRow::UserInput(u) = row else { continue };
            let Some(attachments) = &u.attachments else { continue };
            for (attachment_index, attachment) in attachments.iter().enumerate() {
                let extension = file_extension(&attachment.file_name);
                let mime_type = normalized_mime_type(&attachment.mime);
                let allowed = allowed_artifact_for(
                    &capabilities,
                    extension.as_deref(),
                    &mime_type,
                );
                let mut base_issue = FailureIssue::new("", "artifact");
                base_issue.row_id = Some(u.base.row_id);
                if let Some(pt) = u.base.product_turn_id.as_deref() {
                    base_issue.turn_ordinal = ordinals.get(pt).copied();
                    base_issue.product_turn_id = Some(pt.to_string());
                }
                base_issue.artifact_display_name =
                    Some(attachment_display_name(&attachment.file_name));
                base_issue.extension = extension.clone();
                base_issue.mime_type = Some(mime_type);
                base_issue.artifact_type = Some(match allowed {
                    Some(a) => a.type_.clone(),
                    None => extension.clone().unwrap_or_else(|| "unknown".to_string()),
                });
                base_issue.allowed_artifacts = Some(supported_artifact_types.clone());
                if u.base.entity_id.is_none() {
                    let mut issue = FailureIssue::new("input_attachment", "artifact");
                    issue.row_id = base_issue.row_id;
                    issue.turn_ordinal = base_issue.turn_ordinal;
                    issue.product_turn_id = base_issue.product_turn_id.clone();
                    issue.artifact_display_name = base_issue.artifact_display_name.clone();
                    blocking_issues.push(issue);
                    continue;
                }
                checks.push(AttachmentCheck {
                    row: u,
                    attachment_index,
                    allowed: allowed.is_some(),
                    base_issue,
                });
            }
        }
        let bridge = self.bridge.as_ref();
        let session_id = input.session_id.as_str();
        let stats = map_with_concurrency(&checks, SHARE_PREFLIGHT_STAT_CONCURRENCY, &|check, _| {
            settle(|| {
                bridge.attachment_stat(&super::bridge::AttachmentStatParams {
                    session_id: session_id.to_string(),
                    ref_: check.row.attachments.as_ref().unwrap()[check.attachment_index]
                        .ref_
                        .clone(),
                    target: super::bridge::RowTarget {
                        row_id: check.row.base.row_id as u64,
                        entity_id: check.row.base.entity_id.clone().unwrap_or_default(),
                    },
                    attachment_index: check.attachment_index as u64,
                })
            })
        });
        for (check, stat) in checks.iter().zip(stats.into_iter()) {
            let base = &check.base_issue;
            let with_base = |code: &str, base: &FailureIssue| -> FailureIssue {
                let mut issue = FailureIssue::new(code, "artifact");
                issue.row_id = base.row_id;
                issue.turn_ordinal = base.turn_ordinal;
                issue.product_turn_id = base.product_turn_id.clone();
                issue.artifact_display_name = base.artifact_display_name.clone();
                issue.artifact_type = base.artifact_type.clone();
                issue.extension = base.extension.clone();
                issue.mime_type = base.mime_type.clone();
                issue.allowed_artifacts = base.allowed_artifacts.clone();
                issue
            };
            match stat {
                Settled::Ok(stat) => {
                    if !check.allowed {
                        // Existence first: only existing artifacts report
                        // artifact_type_not_allowed; type before size so an
                        // unsupported format is never upgraded to a block.
                        skippable_warnings.push(with_base("artifact_type_not_allowed", base));
                    } else if stat.total_bytes > capabilities.max_artifact_bytes {
                        let mut issue = with_base("artifact_size_limit", base);
                        issue.actual = Some(stat.total_bytes as f64);
                        issue.limit = Some(capabilities.max_artifact_bytes as f64);
                        blocking_issues.push(issue);
                    } else {
                        let declared = check.row.attachments.as_ref().unwrap()
                            [check.attachment_index]
                            .bytes;
                        if declared > 0.0 && stat.total_bytes as f64 != declared {
                            let mut issue = with_base("artifact_changed", base);
                            issue.availability = Some("changed".into());
                            skippable_warnings.push(issue);
                        } else {
                            has_shareable_content = true;
                        }
                    }
                }
                Settled::Err(e) => {
                    if is_attachment_authorization_error(&e) {
                        let mut issue = with_base("artifact_protocol_not_ready", base);
                        issue.artifact_type = None;
                        issue.extension = None;
                        issue.mime_type = None;
                        issue.allowed_artifacts = None;
                        blocking_issues.push(issue);
                    } else if is_attachment_too_large_error(&e) {
                        let mut issue = with_base("artifact_size_limit", base);
                        issue.limit = Some(capabilities.max_artifact_bytes as f64);
                        blocking_issues.push(issue);
                    } else if is_definite_missing_attachment(&e) {
                        let mut issue = with_base("input_attachment_unavailable", base);
                        issue.availability = Some("not_found".into());
                        skippable_warnings.push(issue);
                    } else {
                        has_shareable_content = true;
                        let mut issue = with_base("artifact_read_failed", base);
                        issue.availability = Some("unknown".into());
                        deferred_issues.push(issue);
                    }
                }
            }
        }

        if !has_shareable_content {
            blocking_issues.push(FailureIssue::new("no_shareable_content", "conversation"));
        }

        if !blocking_issues.is_empty() {
            let b = sanitize_conversation_share_issues(&blocking_issues);
            let w = sanitize_conversation_share_issues(&skippable_warnings);
            let d = sanitize_conversation_share_issues(&deferred_issues);
            return Ok(ConversationSharePreflightResult {
                revision: conversation.revision,
                log_epoch: conversation.log_epoch,
                capabilities_fingerprint: fingerprint,
                turn_results: build_turn_preflight_results(
                    &selected.product_turn_ids,
                    &ordinals,
                    &b.issues,
                    &w.issues,
                    &d.issues,
                ),
                blocking_issues: b.issues,
                skippable_warnings: w.issues,
                deferred_issues: d.issues,
                supported_artifact_types,
            });
        }

        let registered_projection = super::projection::build_public_projection(
            &super::projection::ProjectionInput {
                rows: selected_rows.clone(),
                selected_product_turn_ids: selected.product_turn_ids.clone(),
                additional_artifacts: vec![],
            },
        )?;
        if registered_projection.rows.len() as u64 > capabilities.max_rows {
            let mut issue = FailureIssue::new("rows_limit", "conversation");
            issue.actual = Some(registered_projection.rows.len() as f64);
            issue.limit = Some(capabilities.max_rows as f64);
            blocking_issues.push(issue);
        }
        // Manifest issues enriched with turn location for inline images.
        let manifest_issues = collect_artifact_manifest_issues(
            &capabilities,
            &registered_projection.artifacts,
        )
        .into_iter()
        .map(|issue| {
            let row = selected_rows.iter().find(|candidate| {
                matches!(candidate, ConversationRow::Artifact(a)
                    if Some(&a.display_name) == issue.artifact_display_name.as_ref())
            });
            match row {
                Some(row) => {
                    let mut enriched = issue;
                    enriched.row_id = Some(row.base().row_id);
                    enriched.product_turn_id = row.base().product_turn_id.clone();
                    enriched.turn_ordinal = row_turn_ordinal(row, &ordinals);
                    enriched
                }
                None => issue,
            }
        });
        for issue in manifest_issues {
            if issue.code == "artifact_type_not_allowed" {
                skippable_warnings.push(issue);
            } else {
                blocking_issues.push(issue);
            }
        }

        // Assistant preview cards: stat candidates, dedupe, visible-limit
        // type checks, and the per-turn preflight snapshot.
        let mut headers: HashMap<&str, &super::rows::TurnHeaderRow> = HashMap::new();
        let mut texts: HashMap<&str, Vec<&str>> = HashMap::new();
        for row in selected_rows {
            match row {
                ConversationRow::TurnHeader(h) => {
                    if let Some(pt) = h.base.product_turn_id.as_deref() {
                        headers.insert(pt, h);
                    }
                }
                ConversationRow::AssistantText(t) => {
                    if let Some(pt) = t.base.product_turn_id.as_deref() {
                        if !super::workflow::is_workflow_share_fallback_row(row) {
                            texts.entry(pt).or_default().push(t.text.as_str());
                        }
                    }
                }
                _ => {}
            }
        }
        for (product_turn_id, parts) in &texts {
            let Some(header) = headers.get(product_turn_id) else {
                continue;
            };
            let assistant_text = parts.join("\n\n");
            let references = super::preview::extract_preview_file_references(
                &assistant_text,
                &input.workspace_path,
            );
            let needs_file_changes = references
                .iter()
                .any(|r| r.kind == "markdown" || r.kind == "html");
            let mut file_changes: Option<Vec<super::preview::PreviewFileChange>> = None;
            let header_state = header
                .file_changes
                .as_ref()
                .and_then(|f| f.get("state"))
                .and_then(Value::as_str);
            if needs_file_changes && header_state != Some("reverted") {
                let Some(entity_id) = header.base.entity_id.as_deref() else {
                    let mut issue = FailureIssue::new("artifact_read_failed", "artifact");
                    issue.row_id = Some(header.base.row_id);
                    issue.turn_ordinal = ordinals.get(*product_turn_id).copied();
                    issue.product_turn_id = Some(product_turn_id.to_string());
                    issue.availability = Some("unknown".into());
                    deferred_issues.push(issue);
                    continue;
                };
                let result = self.bridge.file_changes(&super::bridge::FileChangesParams {
                    session_id: input.session_id.clone(),
                    target: super::bridge::RowTarget {
                        row_id: header.base.row_id as u64,
                        entity_id: entity_id.to_string(),
                    },
                    base_revision: conversation.revision,
                    base_log_epoch: conversation.log_epoch.clone(),
                })?;
                file_changes = Some(
                    result
                        .items
                        .iter()
                        .map(|item| super::preview::PreviewFileChange {
                            path: item.path.clone(),
                            state: Some(
                                if result.state.as_deref() == Some("reverted") {
                                    "reverted"
                                } else {
                                    "active"
                                }
                                .to_string(),
                            ),
                        })
                        .collect(),
                );
            }
            let candidates = super::preview::build_preview_artifact_candidates(
                &assistant_text,
                product_turn_id,
                &input.workspace_path,
                file_changes.as_deref(),
            );
            let artifact_source = self.artifact_source.clone();
            let workspace_path = input.workspace_path.clone();
            let candidate_stats = map_with_concurrency(
                &candidates,
                SHARE_PREFLIGHT_STAT_CONCURRENCY,
                &|candidate, _| {
                    settle(|| artifact_source.stat(&workspace_path, &candidate.source_ref))
                },
            );
            let mut visible: Vec<&super::preview::PreviewArtifactCandidate> = vec![];
            let mut seen_paths: HashSet<String> = HashSet::new();
            let mut stat_settled = true;
            let issue_for = |candidate: &super::preview::PreviewArtifactCandidate| {
                let mut issue = FailureIssue::new("", "artifact");
                issue.row_id = Some(header.base.row_id);
                issue.turn_ordinal = ordinals.get(*product_turn_id).copied();
                issue.product_turn_id = Some(product_turn_id.to_string());
                issue.artifact_display_name = Some(candidate.display_name.clone());
                issue.artifact_type = Some(candidate.artifact_type.to_string());
                issue.extension = file_extension(&candidate.display_name);
                issue.mime_type = Some(candidate.mime_type.to_string());
                issue.allowed_artifacts = Some(supported_artifact_types.clone());
                issue
            };
            for (candidate, stat) in candidates.iter().zip(candidate_stats.into_iter()) {
                match stat {
                    Settled::Ok(value) => {
                        if seen_paths.contains(&value.canonical_path) {
                            continue;
                        }
                        seen_paths.insert(value.canonical_path);
                    }
                    Settled::Err(e) => {
                        if is_missing_artifact_read_error(&e) {
                            // The UI hides cards for files that no longer
                            // exist; no share warning.
                            continue;
                        }
                        stat_settled = false;
                        let mut issue = issue_for(candidate);
                        issue.code = "artifact_read_failed".into();
                        issue.availability = Some("unknown".into());
                        deferred_issues.push(issue);
                        continue;
                    }
                }
                if visible.len() < super::preview::PREVIEW_CARD_VISIBLE_LIMIT {
                    visible.push(candidate);
                }
            }
            for candidate in &visible {
                let allowed = if candidate.preview_kind == "video" || candidate.preview_kind == "audio"
                {
                    None
                } else {
                    allowed_artifact_for(
                        &capabilities,
                        file_extension(&candidate.display_name).as_deref(),
                        candidate.mime_type,
                    )
                };
                if allowed.is_none() {
                    let mut issue = issue_for(candidate);
                    issue.code = "artifact_type_not_allowed".into();
                    skippable_warnings.push(issue);
                }
            }
            let key = preview_preflight_key(
                Some(&input.workspace_path),
                input.workspace_identity.as_deref(),
                input.remote_session_id.as_deref(),
                &input.session_id,
                product_turn_id,
            );
            let mut store = crate::lock_recover(&self.preview_snapshots);
            if stat_settled {
                store.set(
                    key,
                    super::discovery::PreviewPreflightSnapshot {
                        revision: conversation.revision,
                        log_epoch: conversation.log_epoch.clone(),
                        capabilities_fingerprint: fingerprint.clone(),
                        candidate_fingerprint:
                            super::discovery::preview_candidate_fingerprint(&candidates),
                        visible_source_refs: visible
                            .iter()
                            .map(|c| c.source_ref.clone())
                            .collect(),
                    },
                );
            } else {
                store.delete(&key);
            }
        }

        let b = sanitize_conversation_share_issues(&blocking_issues);
        let w = sanitize_conversation_share_issues(&skippable_warnings);
        let d = sanitize_conversation_share_issues(&deferred_issues);
        let turn_results = build_turn_preflight_results(
            &selected.product_turn_ids,
            &ordinals,
            &b.issues,
            &w.issues,
            &d.issues,
        )
        .into_iter()
        .enumerate()
        .map(|(i, mut result)| {
            let public_id = &registered_projection.selected_product_turn_ids[i];
            let count = registered_projection
                .rows
                .iter()
                .filter(|row| row.base().product_turn_id.as_deref() == Some(public_id.as_str()))
                .count() as u64;
            result.row_budget = Some(RowBudget {
                count,
                limit: capabilities.max_rows,
            });
            result
        })
        .collect();
        Ok(ConversationSharePreflightResult {
            revision: conversation.revision,
            log_epoch: conversation.log_epoch,
            capabilities_fingerprint: fingerprint,
            blocking_issues: b.issues,
            skippable_warnings: w.issues,
            deferred_issues: d.issues,
            supported_artifact_types,
            turn_results,
        })
    }

    /// `publish`.
    pub fn publish(
        &self,
        input: &PublishTextConversationInput,
        operation_id: &str,
    ) -> Result<super::api::ShareRecord, ShareError> {
        let result = self
            .publish_inner(input, operation_id)
            .map_err(normalize_connection_error);
        if result.is_ok() {
            self.clear_preview_snapshots_for(
                Some(&input.workspace_path),
                input.workspace_identity.as_deref(),
                input.remote_session_id.as_deref(),
                &input.session_id,
            );
        }
        crate::lock_recover(&self.publish_phases).remove(operation_id);
        result
    }

    fn clear_preview_snapshots_for(
        &self,
        workspace_path: Option<&str>,
        workspace_identity: Option<&str>,
        remote_session_id: Option<&str>,
        session_id: &str,
    ) {
        let prefix = preview_preflight_key(
            workspace_path,
            workspace_identity,
            remote_session_id,
            session_id,
            "",
        );
        crate::lock_recover(&self.preview_snapshots).clear_prefix(&prefix);
    }

    fn publish_inner(
        &self,
        input: &PublishTextConversationInput,
        operation_id: &str,
    ) -> Result<super::api::ShareRecord, ShareError> {
        self.report(Some(operation_id), "collecting", 0, 0, None);
        if input.title.trim().is_empty() || input.client_request_id.trim().is_empty() {
            return Err(ShareError::new(
                "invalid_contract",
                "Share title and request identity are required",
            ));
        }
        if !(input.disclosure_accepted_at > 0.0 && input.disclosure_accepted_at.is_finite()) {
            return Err(ShareError::new(
                "disclosure_required",
                "Explicit disclosure confirmation is required",
            ));
        }
        if let ShareSelection::RowAnchors { row_ids } = &input.selection {
            if row_ids.is_empty() {
                return Err(ShareError::new(
                    "invalid_selection",
                    "At least one conversation row must be selected",
                ));
            }
        }

        let capabilities = self.load_capabilities()?;
        if !capabilities.access_modes.contains(&input.access_mode) {
            return Err(ShareError::new(
                "feature_disabled",
                "Requested share access mode is unavailable",
            ));
        }
        let fingerprint = capabilities_fingerprint(&capabilities);

        let conversation = load_all_rows(self.bridge.as_ref(), &input.session_id)?;
        let (selected_rows_raw, product_turn_ids) = select_rows(&conversation.rows, &input.selection)?;
        let selected = SelectedRows {
            rows: selected_rows_raw,
            product_turn_ids,
        };
        let (workflow_snapshot, inline_warnings, other_warnings, inline_image_bytes) = self
            .prepare_selection(
                self.bridge.as_ref(),
                &input.session_id,
                &capabilities,
                &conversation.rows,
                &selected,
                false,
            );
        let selected_rows = &workflow_snapshot.rows;
        let ordinals = turn_ordinal_by_product_turn(&conversation.rows);
        let mut publish_warnings = inline_warnings;
        publish_warnings.extend(other_warnings);

        let structure_issues =
            collect_share_structure_issues(selected_rows, Some(&conversation.rows));
        if !structure_issues.is_empty() {
            let kind = if structure_issues
                .iter()
                .any(|i| i.code == "artifact_protocol_not_ready")
            {
                "artifact_protocol_not_ready"
            } else if structure_issues.iter().any(|i| i.code == "unsafe_url") {
                "unsafe_structure"
            } else {
                "invalid_conversation"
            };
            let mut e = ShareError::new(kind, "Selected conversation contains unsupported structure");
            e.issues = structure_issues;
            return Err(e);
        }

        let registered_projection = super::projection::build_public_projection(
            &super::projection::ProjectionInput {
                rows: selected_rows.clone(),
                selected_product_turn_ids: selected.product_turn_ids.clone(),
                additional_artifacts: vec![],
            },
        )?;
        validate_artifact_manifest(&capabilities, &registered_projection.artifacts)?;

        let mut preflight_snapshots: HashMap<String, super::discovery::PreviewPreflightSnapshot> =
            HashMap::new();
        {
            let store = crate::lock_recover(&self.preview_snapshots);
            for pt in &selected.product_turn_ids {
                let key = preview_preflight_key(
                    Some(&input.workspace_path),
                    input.workspace_identity.as_deref(),
                    input.remote_session_id.as_deref(),
                    &input.session_id,
                    pt,
                );
                if let Some(snapshot) = store.get(&key) {
                    preflight_snapshots.insert(pt.clone(), snapshot.clone());
                }
            }
        }

        // TS: new Map([...inlineImages.bytesBySourceRef, ...workflowSnapshot.bytes]).
        let mut inline_bytes: HashMap<String, Vec<u8>> = inline_image_bytes;
        for (k, v) in workflow_snapshot.bytes.iter() {
            inline_bytes.insert(k.clone(), v.clone());
        }
        let artifact_snapshot = super::discovery::build_artifact_snapshot(
            self.bridge.as_ref(),
            self.artifact_source.as_ref(),
            &super::discovery::BuildSnapshotOptions {
                session_id: &input.session_id,
                workspace_path: &input.workspace_path,
                selected_rows,
                registered_artifacts: &registered_projection.artifacts,
                inline_bytes_by_source_ref: Some(&inline_bytes),
                capabilities: &capabilities,
                revision: conversation.revision,
                log_epoch: &conversation.log_epoch,
                turn_ordinal_by_product_turn_id: Some(&ordinals),
                preflight_snapshots: Some(&preflight_snapshots),
                current_capabilities_fingerprint: Some(&fingerprint),
            },
        )?;
        if !artifact_snapshot.issues.is_empty() {
            let mut e = ShareError::new(
                "artifact_not_allowed",
                "Conversation result artifacts are not allowed by server capabilities",
            );
            e.issues = artifact_snapshot.issues;
            return Err(e);
        }
        publish_warnings.extend(artifact_snapshot.warnings.clone());
        if !publish_warnings.is_empty() {
            let sanitized = sanitize_conversation_share_issues(&publish_warnings);
            self.report(Some(operation_id), "collecting", 0, 0, Some(sanitized));
        }

        let public_projection = super::projection::build_public_projection(
            &super::projection::ProjectionInput {
                rows: artifact_snapshot.rows.clone(),
                selected_product_turn_ids: selected.product_turn_ids.clone(),
                additional_artifacts: artifact_snapshot.additional_artifacts.clone(),
            },
        )?;
        validate_artifact_manifest(&capabilities, &public_projection.artifacts)?;
        if public_projection.rows.len() as u64 > capabilities.max_rows {
            let mut issue = FailureIssue::new("rows_limit", "conversation");
            issue.actual = Some(public_projection.rows.len() as f64);
            issue.limit = Some(capabilities.max_rows as f64);
            let mut e = ShareError::new(
                "limit_exceeded",
                "Conversation contains too many rows to share",
            );
            e.issues = vec![issue];
            return Err(e);
        }

        let projection_rows_value = serde_json::to_value(&public_projection.rows)
            .map_err(|e| ShareError::new("invalid_contract", e.to_string()))?;
        let artifact_values: Vec<Value> = public_projection
            .artifacts
            .iter()
            .map(|a| artifact_descriptor_wire_value(&a.descriptor))
            .collect::<Result<_, _>>()?;
        let integrity = super::integrity::build_confirm_integrity(
            &projection_rows_value,
            None,
            &artifact_values,
        )
        .map_err(|e| ShareError::new("invalid_contract", e.to_string()))?;
        let confirm_request = serde_json::json!({
            "selected_product_turn_ids": public_projection.selected_product_turn_ids,
            "projection": { "rows": projection_rows_value },
            "integrity": integrity,
            "disclosure_confirmation": {
                "version": 1,
                // JS serializes integral numbers without a fraction; the wire
                // validator requires an int, so emit u64 when whole.
                "accepted_at": if input.disclosure_accepted_at.fract() == 0.0 {
                    serde_json::json!(input.disclosure_accepted_at as u64)
                } else {
                    serde_json::json!(input.disclosure_accepted_at)
                },
                "acknowledged_no_secret_detection": true,
            }
        });
        let payload_bytes =
            serde_json::to_string(&confirm_request).map(|s| s.len()).unwrap_or(usize::MAX) as u64;
        if payload_bytes > capabilities.max_payload_bytes {
            let mut issue = FailureIssue::new("payload_size_limit", "conversation");
            issue.actual = Some(payload_bytes as f64);
            issue.limit = Some(capabilities.max_payload_bytes as f64);
            let mut e = ShareError::new(
                "limit_exceeded",
                "Conversation share payload is too large",
            );
            e.issues = vec![issue];
            return Err(e);
        }

        let payload_sha256 = super::integrity::sha256_conversation_share_json(&confirm_request)
            .map_err(|e| ShareError::new("invalid_contract", e.to_string()))?;
        let preparation = self
            .client
            .create_preparation(&serde_json::json!({
                "client_request_id": input.client_request_id,
                "title": input.title.trim(),
                "schema_version": 1,
                "access_mode": input.access_mode,
                "payload_sha256": payload_sha256,
                "artifact_count": public_projection.artifacts.len(),
            }))
            .map_err(api_err)?;
        let preparation_id = match preparation {
            super::api::Preparation::Confirmed { share, .. } => {
                let total = public_projection.artifacts.len() as u64;
                self.report(Some(operation_id), "complete", total, total, None);
                return Ok(self.localize(share, input.locale.as_deref()));
            }
            super::api::Preparation::Preparing { preparation_id, .. } => preparation_id,
        };
        let total = public_projection.artifacts.len() as u64;
        self.report(Some(operation_id), "uploading", 0, total, None);
        let mut uploaded = 0u64;
        for artifact in &public_projection.artifacts {
            let Some(bytes) = artifact_snapshot
                .bytes_by_source_ref
                .get(&artifact.source_ref)
            else {
                return Err(ShareError::new(
                    "invalid_conversation",
                    "Conversation artifact bytes are missing from the publication snapshot",
                ));
            };
            let descriptor_value = artifact_descriptor_wire_value(&artifact.descriptor)?;
            let upload = self
                .client
                .upload_artifact(&preparation_id, &descriptor_value, bytes)
                .map_err(api_err)?;
            if upload.artifact_id != artifact.descriptor.artifact_id
                || upload.size_bytes as f64 != artifact.descriptor.size_bytes
                || upload.sha256 != artifact.descriptor.sha256
            {
                let mut issue = FailureIssue::new("upload_incomplete", "artifact");
                issue.artifact_display_name = Some(artifact.descriptor.display_name.clone());
                issue.artifact_type = Some(artifact.descriptor.artifact_type.clone());
                issue.extension = Some(artifact.descriptor.extension.clone());
                issue.mime_type = Some(artifact.descriptor.mime_type.clone());
                issue.actual = Some(upload.size_bytes as f64);
                issue.limit = Some(artifact.descriptor.size_bytes);
                let mut e = ShareError::new(
                    "upload_incomplete",
                    "Conversation artifact upload acknowledgement does not match the manifest",
                );
                e.issues = vec![issue];
                return Err(e);
            }
            uploaded += 1;
            self.report(Some(operation_id), "uploading", uploaded, total, None);
        }
        self.report(Some(operation_id), "checking", uploaded, total, None);
        let share = confirm_until_ready(
            &self.client,
            &preparation_id,
            &confirm_request,
            self.config.confirm_poll_interval_ms,
            self.config.confirm_poll_timeout_ms,
            &now_ms,
            &|ms| std::thread::sleep(std::time::Duration::from_millis(ms)),
        )?;
        self.report(Some(operation_id), "complete", uploaded, total, None);
        Ok(self.localize(share, input.locale.as_deref()))
    }

    fn localize(&self, mut share: super::api::ShareRecord, locale: Option<&str>) -> super::api::ShareRecord {
        if locale.is_some() {
            let localized = super::api::localize_conversation_share_url(&share.share_url);
            if localized != share.share_url {
                share.share_url = localized;
            }
        }
        share
    }
}

/// `isMissingArtifactReadError`: the artifact-read failure carrying a
/// whitelisted missing-file errno.
fn is_missing_artifact_read_error(error: &ShareError) -> bool {
    error.reason_code.as_deref() == Some("artifact_read_failed")
        && error
            .errno
            .as_deref()
            .map(|e| ["ENOENT", "ENOTDIR", "EISDIR"].contains(&e))
            .unwrap_or(false)
}


// ── import (importShare / getImportedConversation / index persistence) ──

fn uuid4() -> String {
    let mut b = [0u8; 16];
    rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn encode_url_component(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

impl<T: super::client::ShareHttpTransport> ConversationShareService<T> {
    fn import_index_path(&self) -> std::path::PathBuf {
        std::path::PathBuf::from(&self.config.conversation_workspace_root).join(".zcode-share-imports.json")
    }

    fn report_import_progress(&self, operation_id: &str, phase: &str, completed: u64, total: u64) {
        if let Some(f) = crate::lock_recover(&self.import_progress).as_ref() {
            f(&ConversationShareImportProgress {
                operation_id: operation_id.to_string(),
                phase: phase.to_string(),
                completed_artifacts: completed,
                total_artifacts: total,
            });
        }
    }

    /// importShare: dedupe by (workspace-keyed share, clientRequestId); a retry with the
    /// same key returns the completed result with `reused: true`.
    pub fn import_share(
        &self,
        input: &ImportConversationShareInput,
        operation_id: &str,
    ) -> Result<ImportConversationShareResult, ShareError> {
        let workspace_key = workspace_key_of(input.target_workspace_path.as_deref(), input.target_workspace_identity.as_deref());
        let workspace_keyed_share = import_dedupe_key(&input.share_code, &workspace_key);
        let key = format!("{workspace_keyed_share}\u{0}{}", input.client_request_id);
        if let Some(r) = self
            .completed_imports
            .lock()
            .unwrap()
            .get(&key)
            .cloned()
            .or_else(|| crate::lock_recover(&self.completed_imports_by_workspace).get(&workspace_keyed_share).cloned())
        {
            return Ok(ImportConversationShareResult { reused: true, ..r });
        }
        let result = self.import_share_internal(input, operation_id).map_err(normalize_connection_error);
        if let Ok(r) = &result {
            crate::lock_recover(&self.completed_imports).insert(key, r.clone());
            crate::lock_recover(&self.completed_imports_by_workspace).insert(workspace_keyed_share, r.clone());
            let _ = self.persist_completed_import_index();
        }
        result
    }

    fn download_artifact_bytes(&self, artifact: &super::api::ContinuationArtifact) -> Result<(Vec<u8>, Option<String>), ShareError> {
        let issue = |code: &str, actual: Option<f64>, limit: Option<f64>| {
            let mut i = FailureIssue::new(code, "artifact");
            i.artifact_display_name = Some(artifact.descriptor.display_name.clone());
            i.artifact_type = Some(artifact.descriptor.artifact_type.clone());
            i.extension = Some(artifact.descriptor.extension.clone());
            i.mime_type = Some(artifact.descriptor.mime_type.clone());
            i.phase = Some("downloading".into());
            i.actual = actual;
            i.limit = limit;
            i
        };
        self.client
            .download(&artifact.download_url, self.config.download_timeout_ms)
            .map_err(|_| {
                let mut e = ShareError::new("network", "Conversation artifact download failed");
                e.issues = vec![issue("unknown", None, None)];
                e
            })
            .and_then(|(bytes, mime)| {
                let sha: String = sha2::Sha256::digest(&bytes).iter().map(|x| format!("{x:02x}")).collect();
                if bytes.len() as u64 != artifact.descriptor.size_bytes || sha != artifact.descriptor.sha256 {
                    let mut e = ShareError::new("invalid_contract", "Conversation artifact integrity check failed");
                    e.issues = vec![issue("artifact_changed", Some(bytes.len() as f64), Some(artifact.descriptor.size_bytes as f64))];
                    return Err(e);
                }
                Ok((bytes, mime))
            })
    }

    fn import_share_internal(
        &self,
        input: &ImportConversationShareInput,
        operation_id: &str,
    ) -> Result<ImportConversationShareResult, ShareError> {
        let creator = self
            .session_creator
            .clone()
            .ok_or_else(|| ShareError::new("feature_disabled", "Conversation share import is unavailable"))?;
        let continuation = self
            .client
            .get_continuation(&input.share_code, &json!({"schema_version": 1, "client_request_id": input.client_request_id}))
            .map_err(api_err)?;
        let remote_target = input.target_workspace_kind.as_deref() == Some("remote") || input.target_workspace_identity.is_some();
        let workspace_path = match (&input.target_workspace_path, remote_target) {
            (Some(p), false) if !p.is_empty() => p.clone(),
            _ => self.config.conversation_workspace_root.clone(),
        };
        let workspace_identity = if remote_target { None } else { input.target_workspace_identity.clone() };
        let share_root = std::path::PathBuf::from(&workspace_path).join(".zcode-share");
        let import_root = share_root.join(sanitize_file_segment(&continuation.wire.share.share_id.clone().unwrap_or_default()));
        let marker_path = import_root.join(".zcode-share-import.json");
        let staging_path = import_root.join(".share-import-staging");
        let final_artifacts_path = import_root.join("shared-artifacts");
        let conversation_path = import_root.join("shared-conversation.json");
        let import_id = uuid4();
        let context_id = format!("shared-context-{}", uuid4());
        let session_id = format!("share-import-{}", uuid4());
        let share_url = format!("{}/{}", self.config.share_web_url, encode_url_component(&input.share_code));
        let _ = std::fs::create_dir_all(&share_root);

        // Completed-marker reuse: same share already imported into this workspace and the
        // session still exists.
        if let Ok(raw) = std::fs::read_to_string(&marker_path) {
            if let Ok(marker) = serde_json::from_str::<Value>(&raw) {
                let marker_session = marker.get("sessionId").and_then(Value::as_str).unwrap_or("");
                if marker.get("shareCode").and_then(Value::as_str) == Some(input.share_code.as_str())
                    && marker_session.starts_with("share-import-")
                {
                    let sessions = creator.list_sessions(&workspace_path, 100).unwrap_or_default();
                    if let Some(existing) = sessions.iter().find(|s| s.get("sessionId").and_then(Value::as_str) == Some(marker_session)) {
                        if let (Some(ctx), Some(url)) = (marker.get("contextId").and_then(Value::as_str), marker.get("shareUrl").and_then(Value::as_str)) {
                            return Ok(ImportConversationShareResult {
                                workspace_path,
                                workspace_identity,
                                session_id: marker_session.to_string(),
                                context_id: ctx.to_string(),
                                share_url: url.to_string(),
                                title: existing.get("title").and_then(Value::as_str).unwrap_or("").to_string(),
                                reused: true,
                                fallback_reason: None,
                            });
                        }
                    }
                    let _ = std::fs::remove_dir_all(&import_root);
                }
            }
        }
        // Failure semantics: cleanup is armed once importRoot exists and MUST disarm after
        // the session commits (its provenance references installed artifacts).
        let mut cleanup_armed: bool;
        match std::fs::create_dir(&import_root) {
            Ok(()) => cleanup_armed = true,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                return Err(ShareError::new("unknown", "Conversation share import is already in progress"));
            }
            Err(e) => return Err(ShareError::new("io", format!("mkdir importRoot: {e}"))),
        }
        let result = self.import_share_staged(
            input, operation_id, creator, &continuation, &workspace_path, &workspace_identity,
            &import_root, &marker_path, &staging_path, &final_artifacts_path, &conversation_path,
            &import_id, &context_id, &session_id, &share_url, &mut cleanup_armed,
        );
        if result.is_err() && cleanup_armed {
            let _ = std::fs::remove_dir_all(&import_root);
        }
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn import_share_staged(
        &self,
        input: &ImportConversationShareInput,
        operation_id: &str,
        creator: Arc<dyn ShareSessionCreator>,
        continuation: &super::client::Continuation,
        workspace_path: &str,
        workspace_identity: &Option<String>,
        _import_root: &std::path::Path,
        marker_path: &std::path::Path,
        staging_path: &std::path::Path,
        final_artifacts_path: &std::path::Path,
        conversation_path: &std::path::Path,
        import_id: &str,
        context_id: &str,
        session_id: &str,
        share_url: &str,
        cleanup_armed: &mut bool,
    ) -> Result<ImportConversationShareResult, ShareError> {
        let share_id = continuation.wire.share.share_id.clone().unwrap_or_default();
        let marker = |phase: &str| {
            json!({
                "importId": import_id,
                "shareCode": input.share_code,
                "clientRequestId": input.client_request_id,
                "sessionId": session_id,
                "shareId": share_id,
                "contextId": context_id,
                "shareUrl": share_url,
                "workspaceKey": workspace_key_of(Some(workspace_path), workspace_identity.as_deref()),
                "phase": phase,
                "createdAt": now_ms(),
            })
        };
        std::fs::write(marker_path, serde_json::to_string(&marker("preparing")).unwrap())
            .map_err(|e| ShareError::new("io", format!("write marker: {e}")))?;
        let total = continuation.wire.artifacts.len() as u64;
        self.report_import_progress(operation_id, "downloading", 0, total);
        std::fs::write(marker_path, serde_json::to_string(&marker("downloading")).unwrap())
            .map_err(|e| ShareError::new("io", format!("write marker: {e}")))?;
        std::fs::create_dir(staging_path).map_err(|e| ShareError::new("io", format!("mkdir staging: {e}")))?;
        let mut installed: Vec<super::formatter::InstalledArtifact> = vec![];
        let mut used_names: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut completed = 0u64;
        for artifact in &continuation.wire.artifacts {
            let (bytes, _mime) = self.download_artifact_bytes(artifact)?;
            let file_name = unique_imported_file_name(&artifact.descriptor.display_name, &artifact.descriptor.artifact_id, &mut used_names);
            std::fs::write(staging_path.join(&file_name), &bytes).map_err(|e| ShareError::new("io", format!("write artifact: {e}")))?;
            installed.push(super::formatter::InstalledArtifact {
                artifact_id: artifact.descriptor.artifact_id.clone(),
                workspace_relative_path: format!(
                    ".zcode-share/{}/shared-artifacts/{}",
                    sanitize_file_segment(&share_id),
                    file_name
                ),
                display_name: artifact.descriptor.display_name.clone(),
                mime_type: artifact.descriptor.mime_type.clone(),
                sha256: artifact.descriptor.sha256.clone(),
            });
            completed += 1;
            self.report_import_progress(operation_id, "downloading", completed, total);
        }
        self.report_import_progress(operation_id, "installing", completed, total);
        std::fs::write(marker_path, serde_json::to_string(&marker("installing")).unwrap())
            .map_err(|e| ShareError::new("io", format!("write marker: {e}")))?;
        std::fs::rename(staging_path, final_artifacts_path).map_err(|e| ShareError::new("io", format!("install artifacts: {e}")))?;
        // Raw rows persist so newer builds can render rows this build cannot parse.
        std::fs::write(
            conversation_path,
            serde_json::to_string(&json!({
                "formatVersion": IMPORTED_CONVERSATION_SHARE_FORMAT_VERSION,
                "shareId": share_id,
                "contextId": context_id,
                "title": continuation.wire.share.title,
                "rows": continuation.wire.rows,
                "content_blocks": continuation.wire.content_blocks,
                "artifacts": continuation.wire.artifacts.iter().map(|a| json!({
                    "artifactId": a.descriptor.artifact_id,
                    "displayName": a.descriptor.display_name,
                    "mimeType": a.descriptor.mime_type,
                    "workspaceRelativePath": installed.iter().find(|i| i.artifact_id == a.descriptor.artifact_id).map(|i| i.workspace_relative_path.clone()),
                })).collect::<Vec<_>>(),
            }))
            .map_err(|e| ShareError::new("io", e.to_string()))?,
        )
        .map_err(|e| ShareError::new("io", format!("write conversation: {e}")))?;
        let context = super::formatter::format_shared_context_v1(&super::formatter::SharedContextFormatterInputV1 {
            share: super::formatter::ShareRef { share_id: share_id.clone(), title: continuation.wire.share.title.clone() },
            rows: continuation.rows.clone(),
            installed_artifacts: installed.clone(),
        })?;
        self.report_import_progress(operation_id, "committing", completed, total);
        std::fs::write(marker_path, serde_json::to_string(&marker("committing")).unwrap())
            .map_err(|e| ShareError::new("io", format!("write marker: {e}")))?;
        let snapshot = creator.create_session(json!({
            "workspacePath": workspace_path,
            "workspaceIdentity": workspace_identity,
            "sessionId": session_id,
            "persistence": "immediate",
            "importedHistory": {
                "source": "sharedContext",
                "title": format_imported_share_session_title(&continuation.wire.share.title),
                "markdown": context.markdown,
                "provenance": {
                    "shareId": share_id,
                    "contextId": context_id,
                    "shareUrl": share_url,
                    "status": "pending",
                    "projectionSha256": continuation.wire.integrity.get("projection_sha256").cloned().unwrap_or(Value::Null),
                    "artifactSetSha256": continuation.wire.integrity.get("artifact_set_sha256").cloned().unwrap_or(Value::Null),
                    "formatterVersion": 1,
                    "markdownSha256": context.markdown_sha256,
                    "installedArtifacts": installed.iter().map(|a| json!({
                        "artifactId": a.artifact_id,
                        "workspaceRelativePath": a.workspace_relative_path,
                    })).collect::<Vec<_>>(),
                },
            },
        }))?;
        // Session committed: failures from here must NOT delete importRoot.
        *cleanup_armed = false;
        let _ = std::fs::remove_file(marker_path);
        self.report_import_progress(operation_id, "complete", completed, total);
        let new_session_id = snapshot
            .get("session")
            .and_then(|s| s.get("sessionId"))
            .and_then(Value::as_str)
            .unwrap_or(session_id)
            .to_string();
        Ok(ImportConversationShareResult {
            workspace_path: workspace_path.to_string(),
            workspace_identity: workspace_identity.clone(),
            session_id: new_session_id,
            context_id: context_id.to_string(),
            share_url: share_url.to_string(),
            title: continuation.wire.share.title.clone(),
            reused: false,
            fallback_reason: if remote_target_fallback(input) {
                Some("remote_workspace".into())
            } else if input.target_workspace_path.is_none() {
                Some("default_workspace".into())
            } else {
                None
            },
        })
    }

    /// getImportedConversation: scan `<workspacePath>/.zcode-share/*` for the import whose
    /// recorded contextId matches.
    pub fn get_imported_conversation(
        &self,
        workspace_path: &str,
        context_id: &str,
    ) -> Result<Option<ImportedConversationShare>, ShareError> {
        let share_root = std::path::PathBuf::from(workspace_path).join(".zcode-share");
        let entries = match std::fs::read_dir(&share_root) {
            Ok(e) => e,
            Err(_) => return Ok(None),
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let parsed: ImportedConversationShareFile = match std::fs::read_to_string(path.join("shared-conversation.json"))
                .ok()
                .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
                .and_then(|v| ImportedConversationShareFile::parse(&v))
            {
                Some(f) => f,
                None => continue,
            };
            if parsed.context_id != context_id {
                continue;
            }
            let decoded = super::api::decode_conversation_share_rows(&parsed.rows);
            let unsupported = decoded.unsupported_count
                + u64::from(parsed.format_version > IMPORTED_CONVERSATION_SHARE_FORMAT_VERSION);
            return Ok(Some(ImportedConversationShare {
                share_id: parsed.share_id,
                context_id: parsed.context_id,
                title: parsed.title,
                rows: decoded.rows,
                content_blocks: parsed.content_blocks,
                artifacts: parsed.artifacts,
                unsupported_row_count: unsupported,
            }));
        }
        Ok(None)
    }

    fn load_completed_import_index(&mut self) {
        let raw: Value = match std::fs::read_to_string(self.import_index_path()).ok().and_then(|s| serde_json::from_str(&s).ok()) {
            Some(v) => v,
            None => return,
        };
        let Some(map) = raw.as_object() else { return };
        for (key, value) in map {
            let Some(rec) = value.as_object() else { continue };
            let get = |k: &str| rec.get(k).and_then(Value::as_str).map(str::to_string);
            let (Some(workspace_path), Some(session_id), Some(title), Some(context_id), Some(share_url)) =
                (get("workspacePath"), get("sessionId"), get("title"), get("contextId"), get("shareUrl"))
            else {
                continue;
            };
            if !std::path::Path::new(&workspace_path).is_dir() {
                continue;
            }
            let workspace_identity = get("workspaceIdentity");
            let mut parts = key.split('\u{0}');
            let share_code = parts.next().unwrap_or("").to_string();
            let workspace_key = parts
                .next()
                .map(str::to_string)
                .unwrap_or_else(|| workspace_key_of(Some(&workspace_path), workspace_identity.as_deref()));
            let workspace_keyed_share = import_dedupe_key(&share_code, &workspace_key);
            let result = ImportConversationShareResult {
                workspace_path,
                workspace_identity,
                session_id,
                context_id,
                share_url,
                title,
                reused: true,
                fallback_reason: None,
            };
            crate::lock_recover(&self.completed_imports).insert(key.clone(), result.clone());
            crate::lock_recover(&self.completed_imports_by_workspace).insert(workspace_keyed_share, result);
        }
    }

    fn persist_completed_import_index(&self) -> Result<(), ShareError> {
        let data: HashMap<_, _> = crate::lock_recover(&self.completed_imports).clone();
        let tmp = self.import_index_path().with_extension(format!("{}.tmp", uuid4()));
        std::fs::write(&tmp, serde_json::to_string(&data).map_err(|e| ShareError::new("io", e.to_string()))?)
            .and_then(|_| std::fs::rename(&tmp, self.import_index_path()))
            .map_err(|e| ShareError::new("io", format!("persist import index: {e}")))?;
        let _ = std::fs::remove_file(&tmp);
        Ok(())
    }

    /// On bind: sweep import-owned dirs under the default conversation workspace, finishing
    /// or removing abandoned imports. Other workspaces are swept on their next import.
    fn cleanup_abandoned_imports(&mut self, creator: &dyn ShareSessionCreator) {
        let share_root = std::path::PathBuf::from(&self.config.conversation_workspace_root).join(".zcode-share");
        let entries = match std::fs::read_dir(&share_root) {
            Ok(e) => e,
            Err(_) => return,
        };
        for entry in entries.flatten() {
            let import_root = entry.path();
            if !import_root.is_dir() {
                continue;
            }
            let marker_path = import_root.join(".zcode-share-import.json");
            let marker: Value = match std::fs::read_to_string(&marker_path).ok().and_then(|s| serde_json::from_str(&s).ok()) {
                Some(v) => v,
                None => continue,
            };
            let session_id = marker.get("sessionId").and_then(Value::as_str).unwrap_or("");
            if !session_id.starts_with("share-import-") {
                continue;
            }
            let sessions = match creator.list_sessions(&self.config.conversation_workspace_root, 100) {
                Ok(s) => s,
                Err(_) => continue, // transient errors must not delete user data
            };
            if let Some(session) = sessions.iter().find(|s| s.get("sessionId").and_then(Value::as_str) == Some(session_id)) {
                if let (Some(share_code), Some(client_request_id), Some(context_id), Some(share_url)) = (
                    marker.get("shareCode").and_then(Value::as_str),
                    marker.get("clientRequestId").and_then(Value::as_str),
                    marker.get("contextId").and_then(Value::as_str),
                    marker.get("shareUrl").and_then(Value::as_str),
                ) {
                    let workspace_key = marker
                        .get("workspaceKey")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                        .unwrap_or_else(|| self.config.conversation_workspace_root.clone());
                    let workspace_keyed_share = import_dedupe_key(share_code, &workspace_key);
                    let result = ImportConversationShareResult {
                        workspace_path: self.config.conversation_workspace_root.clone(),
                        workspace_identity: None,
                        session_id: session.get("sessionId").and_then(Value::as_str).unwrap_or(session_id).to_string(),
                        context_id: context_id.to_string(),
                        share_url: share_url.to_string(),
                        title: session.get("title").and_then(Value::as_str).unwrap_or("").to_string(),
                        reused: true,
                        fallback_reason: None,
                    };
                    self.completed_imports
                        .lock()
                        .unwrap()
                        .insert(format!("{workspace_keyed_share}\u{0}{client_request_id}"), result.clone());
                    crate::lock_recover(&self.completed_imports_by_workspace).insert(workspace_keyed_share, result);
                    let _ = self.persist_completed_import_index();
                }
                let _ = std::fs::remove_file(&marker_path);
            } else {
                let _ = std::fs::remove_dir_all(&import_root);
            }
        }
    }
}

fn remote_target_fallback(input: &ImportConversationShareInput) -> bool {
    input.target_workspace_kind.as_deref() == Some("remote") || input.target_workspace_identity.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation_share::preview::{AllowedArtifact, Capabilities};
    use crate::conversation_share::rows::*;
    use serde_json::json;

    fn caps() -> Capabilities {
        Capabilities {
            schema_version: 1,
            access_modes: vec!["unlisted".into()],
            allowed_artifacts: vec![
                AllowedArtifact {
                    type_: "image".into(),
                    extensions: vec!["png".into(), "jpg".into(), "jpeg".into()],
                    mime_types: vec!["image/png".into(), "image/jpeg".into()],
                },
                AllowedArtifact {
                    type_: "document".into(),
                    extensions: vec!["md".into()],
                    mime_types: vec!["text/markdown".into()],
                },
            ],
            ttl_ms: 1000,
            max_rows: 400,
            max_payload_bytes: 1_000_000,
            max_artifact_count: 20,
            max_artifact_bytes: 10_000,
            max_total_artifact_bytes: 100_000,
            content_block_versions: Some(json!({"workflow": 2, "tool-presentation": 1})),
        }
    }

    fn base_row(row_id: f64, turn: &str, pt: Option<&str>) -> RowBase {
        RowBase {
            row_id,
            turn_id: turn.into(),
            entity_id: None,
            product_turn_id: pt.map(str::to_string),
            visibility: None,
            created_at: 0.0,
            created_at_seq: 0.0,
            actions: None,
        }
    }

    fn header(row_id: f64, turn: &str, pt: &str, state: &str) -> ConversationRow {
        ConversationRow::TurnHeader(TurnHeaderRow {
            base: base_row(row_id, turn, Some(pt)),
            origin: "user".into(),
            execution_kind: None,
            source_command_id: None,
            history_round_count: None,
            state: state.into(),
            started_at: 0.0,
            ended_at: None,
            active_ms: None,
            output_tokens: None,
            model_duration_ms: None,
            tool_duration_ms: None,
            other_duration_ms: None,
            work_segments: None,
            origin_meta: None,
            workflow_launch: None,
            file_changes: None,
        })
    }

    fn assistant(row_id: f64, turn: &str, pt: &str, text: &str, state: &str) -> ConversationRow {
        ConversationRow::AssistantText(AssistantTextRow {
            base: base_row(row_id, turn, Some(pt)),
            assistant_response_id: None,
            text: text.into(),
            state: state.into(),
            model: None,
            feedback: None,
        })
    }

    #[test]
    fn selection_all_and_row_anchors() {
        let rows = vec![
            header(1.0, "t1", "p1", "done"),
            assistant(2.0, "t1", "p1", "hi", "done"),
            header(3.0, "t2", "p2", "done"),
            assistant(4.0, "t2", "p2", "yo", "done"),
        ];
        let (sel, ids) = select_rows(&rows, &ShareSelection::All).unwrap();
        assert_eq!(ids, vec!["p1".to_string(), "p2".to_string()]);
        assert_eq!(sel.len(), 4);
        let (sel, ids) =
            select_rows(&rows, &ShareSelection::RowAnchors { row_ids: vec![4.0] }).unwrap();
        assert_eq!(ids, vec!["p2".to_string()]);
        assert_eq!(sel.len(), 2);
        // Anchor on a row without productTurnId rejects.
        let mut orphan = assistant(9.0, "t1", "p1", "x", "done");
        if let ConversationRow::AssistantText(r) = &mut orphan {
            r.base.product_turn_id = None;
        }
        let rows2 = [rows.clone(), vec![orphan]].concat();
        assert!(select_rows(&rows2, &ShareSelection::RowAnchors { row_ids: vec![9.0] }).is_err());
        assert!(select_rows(&rows, &ShareSelection::ProductTurns { product_turn_ids: vec![] }).is_err());
        // Unknown product turn id is ambiguous -> rejected.
        assert!(select_rows(
            &rows,
            &ShareSelection::ProductTurns { product_turn_ids: vec!["nope".into()] }
        )
        .is_err());
    }

    #[test]
    fn structure_issues_match_ts_rules() {
        let mut running_header = header(1.0, "t1", "p1", "running");
        let mut streaming = assistant(2.0, "t1", "p1", "partial", "streaming");
        let marker = ConversationRow::TimelineMarker(TimelineMarkerRow {
            base: base_row(3.0, "t1", Some("p1")),
            source_command_id: None,
            lane: None,
            marker: json!({"type": "compact", "status": "running"}),
        });
        let fork = ConversationRow::TimelineMarker(TimelineMarkerRow {
            base: base_row(4.0, "t1", Some("p1")),
            source_command_id: None,
            lane: None,
            marker: json!({"type": "forkCreated"}),
        });
        // TS regex is anchored: only strings that START with data:/file: match.
        let unsafe_row = assistant(5.0, "t1", "p1", "file:///etc/passwd", "done");
        let rows = vec![
            running_header.clone(),
            streaming.clone(),
            marker.clone(),
            fork.clone(),
            unsafe_row.clone(),
        ];
        let issues = collect_share_structure_issues(&rows, None);
        let codes: Vec<&str> = issues.iter().map(|i| i.code.as_str()).collect();
        assert!(codes.contains(&"running_turn"));
        assert!(codes.contains(&"streaming_row"));
        assert!(codes.contains(&"unsupported_timeline"));
        assert!(codes.contains(&"unsafe_url"));
        assert!(!codes.contains(&"active_tool_call"));
        // Sanitizer keeps the running compact marker, drops forkCreated.
        let sanitized = sanitize_unsupported_share_structures(&rows);
        assert_eq!(sanitized.len(), 4);
        assert!(sanitized
            .iter()
            .any(|r| matches!(r, ConversationRow::TimelineMarker(_))));
        // Running turn header blocks even after sanitizing.
        let issues = collect_share_structure_issues(&sanitized, None);
        assert!(issues.iter().any(|i| i.code == "running_turn"));
        if let ConversationRow::TurnHeader(h) = &mut running_header {
            h.state = "done".into();
        }
        if let ConversationRow::AssistantText(a) = &mut streaming {
            a.state = "done".into();
        }
        let _ = (running_header, streaming);
    }

    #[test]
    fn capabilities_helpers() {
        let c = caps();
        assert!(supports_conversation_share_content(&c, "workflow", 2));
        assert!(!supports_conversation_share_content(&c, "workflow", 3));
        assert!(supports_conversation_share_content(&c, "tool-presentation", 1));
        assert!(!supports_conversation_share_content(&c, "unknown", 1));
        assert_eq!(file_extension("a/b/C.PNG"), Some("png".into()));
        assert_eq!(file_extension("noext"), None);
        assert_eq!(file_extension(".hidden"), None);
        assert_eq!(normalized_mime_type("Text/Plain; charset=utf-8"), "text/plain");
        assert_eq!(normalized_mime_type(""), "application/octet-stream");
        assert_eq!(attachment_display_name("docs\\note.md"), "note.md");
        assert_eq!(attachment_display_name(""), "附件");
        assert!(allowed_artifact_for(&c, Some("png"), "image/png").is_some());
        assert!(allowed_artifact_for(&c, Some("exe"), "application/x-exe").is_none());
        assert!(allowed_artifact_for(&c, None, "image/png").is_none());
        let labels = allowed_format_labels(&c);
        assert!(labels.contains(&"IMAGE (.png)".to_string()));
        assert!(labels.contains(&"DOCUMENT (.md)".to_string()));
    }

    #[test]
    fn issue_sanitizer_strips_paths() {
        let mut issue = FailureIssue::new("artifact_type_not_allowed", "artifact");
        issue.artifact_display_name = Some("/home/user/secret/file.exe".into());
        issue.artifact_type = Some("binary".into());
        issue.product_turn_id = Some("p1".into());
        let clean = sanitize_failure_issue(&issue);
        assert_eq!(clean.artifact_display_name, None);
        assert_eq!(clean.artifact_type.as_deref(), Some("binary"));
        assert_eq!(clean.product_turn_id.as_deref(), Some("p1"));
        let many: Vec<FailureIssue> = (0..8)
            .map(|_| FailureIssue::new("unknown", "conversation"))
            .collect();
        let s = sanitize_conversation_share_issues(&many);
        assert_eq!(s.issues.len(), 5);
        assert_eq!(s.issue_count, 8);
        assert_eq!(s.omitted_issue_count, 3);
    }

    #[test]
    fn reason_code_inference_order() {
        assert_eq!(infer_failure_reason_code("Running turns cannot be shared"), "running_turn");
        assert_eq!(infer_failure_reason_code("payload too many rows"), "payload_limit");
        assert_eq!(
            infer_failure_reason_code("Conversation artifact cannot be read"),
            "artifact_read_failed"
        );
        assert_eq!(infer_failure_reason_code("something else"), "invalid_conversation");
    }

    #[test]
    fn unique_import_names() {
        let mut used = HashSet::new();
        let a = unique_imported_file_name("report.md", "art-12345678-zz", &mut used);
        assert_eq!(a, "report.md");
        let b = unique_imported_file_name("report.md", "art-99999999", &mut used);
        assert_eq!(b, "report-99999999.md");
        let c = unique_imported_file_name("noext", "art-abcd1234", &mut used);
        assert_eq!(c, "noext");
        let d = unique_imported_file_name("noext", "xx", &mut used);
        assert_eq!(d, "noext-xx");
        let e = unique_imported_file_name("...", "art-1", &mut used);
        assert_eq!(e, "artifact");
        // Forbidden chars replaced.
        let f = unique_imported_file_name("a/b:c.txt", "art-2", &mut used);
        assert_eq!(f, "b-c.txt");
    }

    #[test]
    fn inline_images_convert_to_artifact_rows() {
        use base64::Engine;
        let png = base64::engine::general_purpose::STANDARD.encode(b"\x89PNG fake");
        let tool = ConversationRow::ToolCall(ToolCallRow {
            base: base_row(10.0, "t1", Some("p1")),
            assistant_response_id: None,
            tool_call_id: "tc1".into(),
            tool_name: "node_repl".into(),
            status: "done".into(),
            input_text: String::new(),
            input: None,
            cua_app: None,
            output: None,
            display: Some(json!({
                "kind": "node_repl_images",
                "images": [{"base64": png, "mimeType": "image/png"}]
            })),
            error: None,
            progress: None,
            output_preview: None,
            approval_interaction_id: None,
            backgrounded: None,
            work_id: None,
            started_at: None,
            ended_at: None,
        });
        let rows = vec![header(1.0, "t1", "p1", "done"), tool];
        let ordinals = turn_ordinal_by_product_turn(&rows);
        let out = materialize_conversation_share_inline_images(&rows, &caps(), &ordinals);
        assert!(out.warnings.is_empty(), "warnings: {:?}", out.warnings);
        // header + tool (display stripped) + 1 artifact
        assert_eq!(out.rows.len(), 3);
        let artifact = out
            .rows
            .iter()
            .find_map(|r| match r {
                ConversationRow::Artifact(a) => Some(a),
                _ => None,
            })
            .unwrap();
        assert_eq!(artifact.display_name, "tool-image-10-1.png");
        assert_eq!(artifact.artifact_type, "image");
        assert_eq!(artifact.ref_, "inline-tool-image:10:0");
        assert_eq!(artifact.size_bytes, 9.0);
        assert_eq!(
            artifact.sha256,
            {
                let mut h = Sha256::new();
                h.update(b"\x89PNG fake");
                h.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>()
            }
        );
        assert_eq!(out.bytes_by_source_ref["inline-tool-image:10:0"], b"\x89PNG fake");
        assert_eq!(out.tool_images[&10].len(), 1);
        // The tool row lost its display.
        let tool_row = out
            .rows
            .iter()
            .find_map(|r| match r {
                ConversationRow::ToolCall(t) => Some(t),
                _ => None,
            })
            .unwrap();
        assert!(tool_row.display.is_none());
    }

    #[test]
    fn inline_images_warn_on_unsupported_mime() {
        use base64::Engine;
        let bmp = base64::engine::general_purpose::STANDARD.encode(b"BM fake");
        let tool = ConversationRow::ToolCall(ToolCallRow {
            base: base_row(10.0, "t1", Some("p1")),
            assistant_response_id: None,
            tool_call_id: "tc1".into(),
            tool_name: "node_repl".into(),
            status: "done".into(),
            input_text: String::new(),
            input: None,
            cua_app: None,
            output: None,
            display: Some(json!({
                "kind": "node_repl_images",
                "images": [{"base64": bmp, "mimeType": "image/bmp"}]
            })),
            error: None,
            progress: None,
            output_preview: None,
            approval_interaction_id: None,
            backgrounded: None,
            work_id: None,
            started_at: None,
            ended_at: None,
        });
        let rows = vec![tool];
        let ordinals = HashMap::new();
        let out = materialize_conversation_share_inline_images(&rows, &caps(), &ordinals);
        assert_eq!(out.warnings.len(), 1);
        assert_eq!(out.warnings[0].code, "artifact_type_not_allowed");
        assert_eq!(out.warnings[0].artifact_display_name.as_deref(), Some("tool-image-10-1.image"));
        assert_eq!(out.rows.len(), 1); // tool row kept, no artifact row
        assert!(out.bytes_by_source_ref.is_empty());
    }

    #[test]
    fn tool_display_projection() {
        let v = json!({"kind": "bash_output", "command": "ls", "outputPath": "/tmp/x", "input": {"a": 1}});
        let p = project_share_tool_display(&v).unwrap();
        assert_eq!(p["kind"], "bash_output");
        assert_eq!(p["command"], "ls");
        assert!(p.get("outputPath").is_none());
        assert!(p.get("input").is_none());
        assert!(project_share_tool_display(&json!({"kind": "plan"})).is_none());
        assert!(project_share_tool_display(&json!("nope")).is_none());
    }

    #[test]
    fn keys_and_titles() {
        assert_eq!(workspace_key_of(Some("  "), Some(" id ")), "id");
        assert_eq!(workspace_key_of(Some("/ws "), None), "/ws");
        assert_eq!(workspace_key_of(None, None), "__default_conversation_workspace__");
        assert_eq!(import_dedupe_key("ABC", "ws"), "ABC\u{0}ws");
        assert_eq!(
            preview_preflight_key(Some("/w"), None, None, "s1", "p1"),
            "/w\u{0}\u{0}s1\u{0}p1"
        );
        assert_eq!(format_imported_share_session_title("  T  "), "From Share: T");
    }
}

#[cfg(test)]
mod core_tests {
    use super::*;
    use crate::conversation_share::bridge::*;
    use crate::conversation_share::client::{
        ConversationShareHttpClient, ShareHttpRequest, ShareHttpResponse, ShareHttpTransport,
    };
    use crate::conversation_share::rows::*;
    use serde_json::json;
    use std::sync::Mutex;

    fn base_row(row_id: f64, turn: &str) -> RowBase {
        RowBase {
            row_id,
            turn_id: turn.into(),
            entity_id: None,
            product_turn_id: Some("p1".into()),
            visibility: None,
            created_at: 0.0,
            created_at_seq: 0.0,
            actions: None,
        }
    }

    fn text_row(row_id: f64) -> ConversationRow {
        ConversationRow::AssistantText(AssistantTextRow {
            base: base_row(row_id, "t1"),
            assistant_response_id: None,
            text: format!("row {row_id}"),
            state: "done".into(),
            model: None,
            feedback: None,
        })
    }

    struct FakeBridge {
        pages: Mutex<Vec<RowsRangeResult>>,
        calls: Mutex<Vec<Option<u64>>>,
    }

    impl ConversationRowsBridge for FakeBridge {
        fn rows_range(&self, params: &RowsRangeParams) -> Result<RowsRangeResult, ShareError> {
            self.calls.lock().unwrap().push(params.before_row_id);
            Ok(self.pages.lock().unwrap().remove(0))
        }
        fn file_changes(&self, _: &FileChangesParams) -> Result<FileChangesResult, ShareError> {
            unimplemented!()
        }
        fn attachment_read(&self, _: &AttachmentReadParams) -> Result<AttachmentReadResult, ShareError> {
            unimplemented!()
        }
        fn attachment_stat(&self, _: &AttachmentStatParams) -> Result<AttachmentStatResult, ShareError> {
            unimplemented!()
        }
        fn workflow_runs(&self, _: &WorkflowRunsParams) -> Result<WorkflowRunsResult, ShareError> {
            unimplemented!()
        }
        fn workflow_run_events(&self, _: &WorkflowRunEventsParams) -> Result<WorkflowRunEventsResult, ShareError> {
            unimplemented!()
        }
        fn workflow_run_artifacts(&self, _: &WorkflowRunArtifactsParams) -> Result<WorkflowRunArtifactsResult, ShareError> {
            unimplemented!()
        }
        fn workflow_run_artifact_data(&self, _: &WorkflowRunArtifactDataParams) -> Result<WorkflowRunArtifactDataResult, ShareError> {
            unimplemented!()
        }
        fn workflow_run_artifact_read(&self, _: &WorkflowRunArtifactReadParams) -> Result<WorkflowRunArtifactReadResult, ShareError> {
            unimplemented!()
        }
    }

    fn page(ids: &[f64], rev: u64, epoch: &str, has_more: bool) -> RowsRangeResult {
        RowsRangeResult {
            rows: ids.iter().map(|i| text_row(*i)).collect(),
            at_seq: 0.0,
            at_revision: rev,
            at_log_epoch: epoch.into(),
            has_more,
        }
    }

    #[test]
    fn load_all_rows_pages_backwards() {
        let bridge = FakeBridge {
            // First call (tail) returns newest rows; hasMore pages come next.
            pages: Mutex::new(vec![
                page(&[8.0, 9.0, 10.0], 7, "e1", true),
                page(&[5.0, 6.0, 7.0], 7, "e1", true),
                page(&[1.0, 2.0, 3.0, 4.0], 7, "e1", false),
            ]),
            calls: Mutex::new(vec![]),
        };
        let read = load_all_rows(&bridge, "s1").unwrap();
        let ids: Vec<f64> = read.rows.iter().map(|r| r.base().row_id).collect();
        assert_eq!(ids, vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0]);
        assert_eq!(read.revision, 7);
        assert_eq!(read.log_epoch, "e1");
        assert_eq!(*bridge.calls.lock().unwrap(), vec![None, Some(8), Some(5)]);
    }

    #[test]
    fn load_all_rows_rejects_watermark_drift_and_stall() {
        let drift = FakeBridge {
            pages: Mutex::new(vec![
                page(&[9.0, 10.0], 7, "e1", true),
                page(&[1.0, 8.0], 8, "e1", false),
            ]),
            calls: Mutex::new(vec![]),
        };
        let e = load_all_rows(&drift, "s1").unwrap_err();
        assert_eq!(e.code, "invalid_conversation");

        let stall = FakeBridge {
            pages: Mutex::new(vec![
                page(&[9.0, 10.0], 7, "e1", true),
                page(&[9.0, 10.0], 7, "e1", true),
            ]),
            calls: Mutex::new(vec![]),
        };
        let e = load_all_rows(&stall, "s1").unwrap_err();
        assert_eq!(e.code, "invalid_contract");

        let unordered = FakeBridge {
            pages: Mutex::new(vec![page(&[2.0, 1.0], 7, "e1", false)]),
            calls: Mutex::new(vec![]),
        };
        assert!(load_all_rows(&unordered, "s1").is_err());
    }

    #[test]
    fn map_with_concurrency_preserves_order() {
        let items: Vec<u64> = (0..50).collect();
        let out = map_with_concurrency(&items, 6, &|v, _| v * 2);
        assert_eq!(out, items.iter().map(|v| v * 2).collect::<Vec<_>>());
        let empty: Vec<u64> = vec![];
        let out = map_with_concurrency(&empty, 6, &|v, _| v * 2);
        assert!(out.is_empty());
    }

    #[derive(Default)]
    struct FakeTransport {
        responses: Mutex<Vec<ShareHttpResponse>>,
        calls: Mutex<Vec<String>>,
    }

    impl ShareHttpTransport for FakeTransport {
        fn request(&self, req: &ShareHttpRequest) -> Result<ShareHttpResponse, String> {
            self.calls.lock().unwrap().push(format!("{} {}", req.method, req.url));
            Ok(self.responses.lock().unwrap().remove(0))
        }
    }

    fn envelope(code: i64, data: Value) -> ShareHttpResponse {
        // Error envelopes are only parsed on non-2xx HTTP statuses.
        let status = if code == 0 { 200 } else { 409 };
        ShareHttpResponse {
            status,
            headers: vec![],
            body: serde_json::to_string(&json!({"code": code, "msg": "m", "data": data})).unwrap(),
            redirected: false,
        }
    }

    fn valid_confirm_request() -> Value {
        let row = serde_json::to_value(text_row(1.0)).unwrap();
        json!({
            "selected_product_turn_ids": ["p1"],
            "projection": {"rows": [row]},
            "integrity": {
                "projection_sha256": "a".repeat(64),
                "artifact_set_sha256": "b".repeat(64)
            },
            "disclosure_confirmation": {
                "version": 1,
                "accepted_at": 1700000000000i64,
                "acknowledged_no_secret_detection": true
            }
        })
    }

    fn share_data() -> Value {
        json!({
            "share_code": "ABC123",
            "share_url": "https://zcode.z.ai/share/ABC123",
            "access_mode": "public_importable",
            "expires_at": 1700000000000i64
        })
    }

    fn client_with(t: FakeTransport) -> ConversationShareHttpClient<FakeTransport> {
        ConversationShareHttpClient::new(t, "https://api.test", Box::new(|| Ok(Some("tok".into()))))
    }

    #[test]
    fn confirm_until_ready_polls_then_succeeds() {
        let transport = FakeTransport {
            responses: Mutex::new(vec![
                envelope(3215, json!({})),
                envelope(3215, json!({})),
                envelope(0, share_data()),
            ]),
            calls: Mutex::new(vec![]),
        };
        let client = client_with(transport);
        let sleeps: Mutex<Vec<u64>> = Mutex::new(vec![]);
        let record = confirm_until_ready(
            &client,
            "prep1",
            &valid_confirm_request(),
            5_000,
            120_000,
            &|| 1000.0,
            &|ms| sleeps.lock().unwrap().push(ms),
        )
        .unwrap();
        assert_eq!(record.share_code, "ABC123");
        assert_eq!(sleeps.lock().unwrap().len(), 2);
    }

    #[test]
    fn confirm_until_ready_times_out() {
        let transport = FakeTransport {
            responses: Mutex::new(vec![
                envelope(3215, json!({})),
                envelope(3215, json!({})),
                envelope(3215, json!({})),
                envelope(3215, json!({})),
            ]),
            calls: Mutex::new(vec![]),
        };
        let client = client_with(transport);
        let now = Mutex::new(0.0_f64);
        let e = confirm_until_ready(
            &client,
            "prep1",
            &valid_confirm_request(),
            5_000,
            10_000,
            &|| *now.lock().unwrap(),
            &|ms| *now.lock().unwrap() += ms as f64,
        )
        .unwrap_err();
        assert_eq!(e.code, "safety_check_timeout");
    }

    #[test]
    fn confirm_until_ready_passes_through_terminal_errors() {
        let transport = FakeTransport {
            responses: Mutex::new(vec![envelope(3216, json!({}))]),
            calls: Mutex::new(vec![]),
        };
        let client = client_with(transport);
        let e = confirm_until_ready(
            &client,
            "prep1",
            &valid_confirm_request(),
            5_000,
            10_000,
            &|| 0.0,
            &|_| panic!("no sleep on terminal error"),
        )
        .unwrap_err();
        assert_eq!(e.code, "safety_check_rejected");
    }

    #[test]
    fn preflight_snapshots_fifo_eviction() {
        let mut store = PreviewPreflightSnapshots::default();
        for i in 0..PREVIEW_PREFLIGHT_SNAPSHOT_MAX_ENTRIES + 5 {
            store.set(
                format!("k{i}"),
                crate::conversation_share::discovery::PreviewPreflightSnapshot {
                    revision: 1,
                    log_epoch: "e".into(),
                    capabilities_fingerprint: "f".into(),
                    candidate_fingerprint: "c".into(),
                    visible_source_refs: vec![],
                },
            );
        }
        assert_eq!(store.len(), PREVIEW_PREFLIGHT_SNAPSHOT_MAX_ENTRIES);
        assert!(store.get("k0").is_none());
        assert!(store.get("k4").is_none());
        assert!(store.get("k5").is_some());
        // Re-insert moves to the back.
        let snap = crate::conversation_share::discovery::PreviewPreflightSnapshot {
            revision: 1,
            log_epoch: "e".into(),
            capabilities_fingerprint: "f".into(),
            candidate_fingerprint: "c".into(),
            visible_source_refs: vec![],
        };
        store.set("k5".into(), snap);
        store.set("fresh".into(), crate::conversation_share::discovery::PreviewPreflightSnapshot {
            revision: 1,
            log_epoch: "e".into(),
            capabilities_fingerprint: "f".into(),
            candidate_fingerprint: "c".into(),
            visible_source_refs: vec![],
        });
        assert!(store.get("k5").is_some());
        assert!(store.get("k6").is_none()); // evicted instead of k5
        store.clear_prefix("k1");
        assert!(store.get("k10").is_none());
        assert!(store.get("k100").is_none());
        assert!(store.get("k5").is_some());
    }
    // ── preflight / publish (part 2b) ──

    fn sbase(row_id: f64, turn: &str, pt: &str) -> RowBase {
        RowBase {
            row_id,
            turn_id: turn.into(),
            entity_id: Some(format!("ent-{row_id}")),
            product_turn_id: Some(pt.into()),
            visibility: None,
            created_at: 0.0,
            created_at_seq: 0.0,
            actions: None,
        }
    }

    fn header(row_id: f64, turn: &str, pt: &str, state: &str) -> ConversationRow {
        ConversationRow::TurnHeader(TurnHeaderRow {
            base: sbase(row_id, turn, pt),
            origin: "user".into(),
            execution_kind: None,
            source_command_id: None,
            history_round_count: None,
            state: state.into(),
            started_at: 0.0,
            ended_at: None,
            active_ms: None,
            output_tokens: None,
            model_duration_ms: None,
            tool_duration_ms: None,
            other_duration_ms: None,
            work_segments: None,
            origin_meta: None,
            workflow_launch: None,
            file_changes: None,
        })
    }

    fn assistant(row_id: f64, turn: &str, pt: &str, text: &str, state: &str) -> ConversationRow {
        ConversationRow::AssistantText(AssistantTextRow {
            base: sbase(row_id, turn, pt),
            assistant_response_id: None,
            text: text.into(),
            state: state.into(),
            model: None,
            feedback: None,
        })
    }

    fn caps_wire_json() -> Value {
        json!({
            "schema_version": 1,
            "access_modes": ["public_importable"],
            "allowed_artifacts": [
                {"type": "image", "extensions": ["png", "jpg", "jpeg"], "mime_types": ["image/png", "image/jpeg"]},
                {"type": "md", "extensions": ["md"], "mime_types": ["text/markdown"]}
            ],
            "content_block_versions": {"workflow": 2, "tool-presentation": 1},
            "ttl_ms": 1000,
            "max_rows": 400,
            "max_payload_bytes": 1000000,
            "max_artifact_count": 20,
            "max_artifact_bytes": 10000,
            "max_total_artifact_bytes": 100000
        })
    }

    fn user_row(row_id: f64, turn: &str, pt: &str, text: &str) -> ConversationRow {
        ConversationRow::UserInput(UserInputRow {
            base: sbase(row_id, turn, pt),
            input_origin: None,
            bot_group_source: None,
            conversation_quotes: None,
            text: text.into(),
            epilogue_start: None,
            origin: "user".into(),
            origin_meta: None,
            workflow_launch: None,
            guided: None,
            source_command_id: None,
            root_source_command_id: None,
            client_id: None,
            highspeed: None,
            attachments: None,
            source: None,
        })
    }

    fn share_rows() -> Vec<ConversationRow> {
        vec![
            header(1.0, "t1", "p1", "done"),
            user_row(2.0, "t1", "p1", "question"),
            assistant(3.0, "t1", "p1", "answer", "done"),
        ]
    }

    struct SvcBridge {
        pages: Mutex<Vec<RowsRangeResult>>,
        attachment: Option<(Vec<u8>, String)>,
    }

    impl SvcBridge {
        fn new(rows: Vec<ConversationRow>) -> Self {
            Self {
                pages: Mutex::new(vec![RowsRangeResult {
                    rows,
                    at_seq: 0.0,
                    at_revision: 7,
                    at_log_epoch: "e1".into(),
                    has_more: false,
                }]),
                attachment: None,
            }
        }
        fn with_attachment(rows: Vec<ConversationRow>, bytes: Vec<u8>, mime: &str) -> Self {
            let mut b = Self::new(rows);
            b.attachment = Some((bytes, mime.into()));
            b
        }
    }

    impl ConversationRowsBridge for SvcBridge {
        fn rows_range(&self, _: &RowsRangeParams) -> Result<RowsRangeResult, ShareError> {
            Ok(self.pages.lock().unwrap().remove(0))
        }
        fn file_changes(&self, _: &FileChangesParams) -> Result<FileChangesResult, ShareError> {
            unimplemented!()
        }
        fn attachment_read(
            &self,
            _: &AttachmentReadParams,
        ) -> Result<AttachmentReadResult, ShareError> {
            let (bytes, mime) = self.attachment.as_ref().unwrap();
            use base64::Engine;
            Ok(AttachmentReadResult {
                data_base64: base64::engine::general_purpose::STANDARD.encode(bytes),
                media_type: mime.clone(),
                total_bytes: bytes.len() as u64,
                next_offset: None,
            })
        }
        fn attachment_stat(&self, _: &AttachmentStatParams) -> Result<AttachmentStatResult, ShareError> {
            let (bytes, mime) = self.attachment.as_ref().unwrap();
            Ok(AttachmentStatResult {
                media_type: mime.clone(),
                total_bytes: bytes.len() as u64,
                mtime_ms: None,
            })
        }
        fn workflow_runs(&self, _: &WorkflowRunsParams) -> Result<WorkflowRunsResult, ShareError> {
            Ok(WorkflowRunsResult { runs: vec![] })
        }
        fn workflow_run_events(
            &self,
            _: &WorkflowRunEventsParams,
        ) -> Result<WorkflowRunEventsResult, ShareError> {
            unimplemented!()
        }
        fn workflow_run_artifacts(
            &self,
            _: &WorkflowRunArtifactsParams,
        ) -> Result<WorkflowRunArtifactsResult, ShareError> {
            unimplemented!()
        }
        fn workflow_run_artifact_data(
            &self,
            _: &WorkflowRunArtifactDataParams,
        ) -> Result<WorkflowRunArtifactDataResult, ShareError> {
            unimplemented!()
        }
        fn workflow_run_artifact_read(
            &self,
            _: &WorkflowRunArtifactReadParams,
        ) -> Result<WorkflowRunArtifactReadResult, ShareError> {
            unimplemented!()
        }
    }

    struct CapturingTransport {
        calls: Mutex<Vec<String>>,
        bodies: Mutex<Vec<Value>>,
        uploads: Mutex<Vec<Value>>,
    }

    impl CapturingTransport {
        fn new() -> Self {
            Self {
                calls: Mutex::new(vec![]),
                bodies: Mutex::new(vec![]),
                uploads: Mutex::new(vec![]),
            }
        }
    }

    impl ShareHttpTransport for CapturingTransport {
        fn request(&self, req: &ShareHttpRequest) -> Result<ShareHttpResponse, String> {
            let path = req.url.trim_start_matches("https://api.test").to_string();
            self.calls
                .lock()
                .unwrap()
                .push(format!("{} {}", req.method, path));
            if path == "/shares/capabilities" {
                return Ok(envelope(0, caps_wire_json()));
            }
            if path == "/shares/preparations" {
                let body: Value =
                    serde_json::from_slice(req.body.as_deref().unwrap_or(b"null")).unwrap();
                self.bodies.lock().unwrap().push(body);
                return Ok(envelope(
                    0,
                    json!({
                        "preparation_id": "prep1",
                        "access_mode": "public_importable",
                        "expires_at": 1700000000000i64,
                        "status": "preparing"
                    }),
                ));
            }
            if path.ends_with("/artifacts") {
                let body = String::from_utf8_lossy(req.body.as_deref().unwrap_or(b""));
                let marker = "name=\"descriptor\"\r\n\r\n";
                let start = body.find(marker).map(|i| i + marker.len()).unwrap();
                let end = body[start..].find("\r\n--").map(|i| i + start).unwrap();
                let desc: Value = serde_json::from_str(&body[start..end]).unwrap();
                self.uploads.lock().unwrap().push(desc.clone());
                let size_bytes = desc["size_bytes"].as_f64().unwrap() as u64;
                return Ok(envelope(
                    0,
                    json!({
                        "status": "uploaded",
                        "artifact_id": desc["artifact_id"],
                        "size_bytes": size_bytes,
                        "sha256": desc["sha256"],
                        "safety_status": "passed"
                    }),
                ));
            }
            if path.ends_with("/confirm") {
                let body: Value =
                    serde_json::from_slice(req.body.as_deref().unwrap_or(b"null")).unwrap();
                self.bodies.lock().unwrap().push(body);
                return Ok(envelope(0, share_data()));
            }
            Err(format!("unexpected request {path}"))
        }
    }

    fn svc_with(
        transport: CapturingTransport,
        bridge: SvcBridge,
        workspace: &str,
        phases: Option<Arc<Mutex<Vec<String>>>>,
    ) -> ConversationShareService<CapturingTransport> {
        let cb: Option<Box<dyn Fn(&ConversationSharePublishProgress) + Send + Sync>> =
            phases.map(|p| {
                Box::new(move |prog: &ConversationSharePublishProgress| {
                    p.lock().unwrap().push(prog.phase.clone());
                }) as Box<dyn Fn(&ConversationSharePublishProgress) + Send + Sync>
            });
        ConversationShareService::new(
            ConversationShareHttpClient::new(
                transport,
                "https://api.test",
                Box::new(|| Ok(Some("tok".into()))),
            ),
            Arc::new(crate::conversation_share::discovery::LocalArtifactSource),
            Arc::new(bridge),
            ShareServiceConfig {
                confirm_poll_interval_ms: 0,
                confirm_poll_timeout_ms: 1000,
                download_timeout_ms: 1000,
                share_web_url: "https://zcode.z.ai".into(),
                conversation_workspace_root: workspace.into(),
            },
            cb,
        )
    }

    fn preflight_input(workspace: &str, selection: ShareSelection) -> ConversationSharePreflightInput {
        ConversationSharePreflightInput {
            workspace_path: workspace.into(),
            workspace_identity: None,
            remote_session_id: None,
            session_id: "s1".into(),
            selection,
        }
    }

    fn publish_input(workspace: &str) -> PublishTextConversationInput {
        PublishTextConversationInput {
            workspace_path: workspace.into(),
            workspace_identity: None,
            remote_session_id: None,
            session_id: "s1".into(),
            title: "My share".into(),
            access_mode: "public_importable".into(),
            selection: ShareSelection::All,
            client_request_id: "req1".into(),
            disclosure_accepted_at: 1700000000000.0,
            locale: None,
        }
    }

    #[test]
    fn preflight_happy_path_reports_turns() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = tmp.path().to_string_lossy().to_string();
        let svc = svc_with(
            CapturingTransport::new(),
            SvcBridge::new(share_rows()),
            &ws,
            None,
        );
        let result = svc
            .preflight(&preflight_input(&ws, ShareSelection::All))
            .unwrap();
        assert_eq!(result.revision, 7);
        assert_eq!(result.log_epoch, "e1");
        assert!(!result.capabilities_fingerprint.is_empty());
        assert!(result.blocking_issues.is_empty());
        assert_eq!(result.supported_artifact_types.len(), 2);
        assert_eq!(result.turn_results.len(), 1);
        assert_eq!(result.turn_results[0].product_turn_id, "p1");
        let budget = result.turn_results[0].row_budget.as_ref().unwrap();
        assert_eq!(budget.count, 3);
        assert_eq!(budget.limit, 400);
    }

    #[test]
    fn preflight_invalid_selection_is_blocking_not_fatal() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = tmp.path().to_string_lossy().to_string();
        let svc = svc_with(
            CapturingTransport::new(),
            SvcBridge::new(share_rows()),
            &ws,
            None,
        );
        let result = svc
            .preflight(&preflight_input(
                &ws,
                ShareSelection::ProductTurns {
                    product_turn_ids: vec!["nope".into()],
                },
            ))
            .unwrap();
        assert_eq!(result.blocking_issues.len(), 1);
        assert_eq!(result.blocking_issues[0].code, "invalid_selection");
        assert!(result.turn_results.is_empty());
    }

    #[test]
    fn preflight_flags_running_turn_as_blocking() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = tmp.path().to_string_lossy().to_string();
        let svc = svc_with(
            CapturingTransport::new(),
            SvcBridge::new(vec![
                header(1.0, "t1", "p1", "running"),
                user_row(2.0, "t1", "p1", "question"),
            ]),
            &ws,
            None,
        );
        let result = svc
            .preflight(&preflight_input(&ws, ShareSelection::All))
            .unwrap();
        assert!(result
            .blocking_issues
            .iter()
            .any(|i| i.code == "running_turn"));
    }

    #[test]
    fn publish_guards_before_any_upload() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = tmp.path().to_string_lossy().to_string();

        // Missing disclosure confirmation.
        let svc = svc_with(
            CapturingTransport::new(),
            SvcBridge::new(share_rows()),
            &ws,
            None,
        );
        let mut input = publish_input(&ws);
        input.disclosure_accepted_at = 0.0;
        let e = svc.publish(&input, "op1").unwrap_err();
        assert_eq!(e.code, "disclosure_required");

        // Empty title.
        let svc = svc_with(
            CapturingTransport::new(),
            SvcBridge::new(share_rows()),
            &ws,
            None,
        );
        let mut input = publish_input(&ws);
        input.title = "   ".into();
        let e = svc.publish(&input, "op1").unwrap_err();
        assert_eq!(e.code, "invalid_contract");

        // Empty row-anchor selection.
        let svc = svc_with(
            CapturingTransport::new(),
            SvcBridge::new(share_rows()),
            &ws,
            None,
        );
        let mut input = publish_input(&ws);
        input.selection = ShareSelection::RowAnchors { row_ids: vec![] };
        let e = svc.publish(&input, "op1").unwrap_err();
        assert_eq!(e.code, "invalid_selection");

        // Access mode the server did not offer.
        let svc = svc_with(
            CapturingTransport::new(),
            SvcBridge::new(share_rows()),
            &ws,
            None,
        );
        let mut input = publish_input(&ws);
        input.access_mode = "unlisted".into();
        let e = svc.publish(&input, "op1").unwrap_err();
        assert_eq!(e.code, "feature_disabled");
    }

    #[test]
    fn publish_end_to_end_without_artifacts() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = tmp.path().to_string_lossy().to_string();
        let phases = Arc::new(Mutex::new(vec![]));
        let svc = svc_with(
            CapturingTransport::new(),
            SvcBridge::new(share_rows()),
            &ws,
            Some(phases.clone()),
        );
        let record = svc.publish(&publish_input(&ws), "op1").unwrap();
        assert_eq!(record.share_code, "ABC123");

        let calls = svc.client.transport.calls.lock().unwrap().clone();
        assert_eq!(
            calls,
            vec![
                "GET /shares/capabilities",
                "POST /shares/preparations",
                "POST /shares/preparations/prep1/confirm",
            ]
        );
        let bodies = svc.client.transport.bodies.lock().unwrap();
        let preparation = &bodies[0];
        assert_eq!(preparation["title"], "My share");
        assert_eq!(preparation["access_mode"], "public_importable");
        assert_eq!(preparation["artifact_count"], 0);
        assert_eq!(preparation["client_request_id"], "req1");
        let confirm = &bodies[1];
        // The public projection anonymizes internal turn ids.
        assert_eq!(
            confirm["selected_product_turn_ids"],
            json!(["share-product-turn-1"])
        );
        assert_eq!(
            confirm["projection"]["rows"].as_array().unwrap().len(),
            3
        );
        assert_eq!(
            confirm["disclosure_confirmation"]["accepted_at"],
            json!(1700000000000i64)
        );
        let sha = confirm["integrity"]["projection_sha256"].as_str().unwrap();
        assert_eq!(sha.len(), 64);
        assert!(sha.chars().all(|c| c.is_ascii_hexdigit()));
        drop(bodies);
        assert_eq!(
            phases.lock().unwrap().clone(),
            vec!["collecting", "uploading", "checking", "complete"]
        );
    }

    #[test]
    fn publish_uploads_user_attachment() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = tmp.path().to_string_lossy().to_string();
        let mut rows = share_rows();
        if let ConversationRow::UserInput(u) = &mut rows[1] {
            u.attachments = Some(vec![AttachmentRef {
                ref_: "att-1".into(),
                file_name: "pic.png".into(),
                mime: "image/png".into(),
                bytes: 4.0,
                source_kind: None,
                message_count: None,
                preview_ref: None,
            }]);
        }
        let phases = Arc::new(Mutex::new(vec![]));
        let svc = svc_with(
            CapturingTransport::new(),
            SvcBridge::with_attachment(rows, b"png!".to_vec(), "image/png"),
            &ws,
            Some(phases.clone()),
        );
        let record = svc.publish(&publish_input(&ws), "op1").unwrap();
        assert_eq!(record.share_code, "ABC123");

        let calls = svc.client.transport.calls.lock().unwrap().clone();
        assert_eq!(calls.len(), 4, "calls: {calls:?}");
        assert!(calls[2].ends_with("/artifacts"));
        assert!(calls[3].ends_with("/confirm"));
        let uploads = svc.client.transport.uploads.lock().unwrap();
        assert_eq!(uploads.len(), 1);
        assert_eq!(uploads[0]["size_bytes"], json!(4));
        assert_eq!(uploads[0]["mime_type"], "image/png");
        assert_eq!(uploads[0]["extension"], "png");
        drop(uploads);
        let phases = phases.lock().unwrap().clone();
        assert_eq!(phases.first().map(String::as_str), Some("collecting"));
        assert_eq!(phases.last().map(String::as_str), Some("complete"));
    }

    // ── import path (importShare / getImportedConversation) ──

    struct ImportTransport {
        continuation: Value,
        artifact_bytes: Vec<u8>,
        fail_download: bool,
        calls: Mutex<Vec<String>>,
    }

    impl ShareHttpTransport for ImportTransport {
        fn request(&self, req: &ShareHttpRequest) -> Result<ShareHttpResponse, String> {
            let path = req.url.trim_start_matches("https://api.test").to_string();
            self.calls.lock().unwrap().push(format!("{} {}", req.method, path));
            if path.starts_with("/shares/") && path.ends_with("/continuation") {
                return Ok(envelope(0, self.continuation.clone()));
            }
            Ok(ShareHttpResponse { status: 500, headers: vec![], body: String::new(), redirected: false })
        }
        fn request_bytes(&self, req: &ShareHttpRequest) -> Result<(ShareHttpResponse, Vec<u8>), String> {
            if req.url.contains("/continuation") {
                let r = self.request(req)?;
                return Ok((r, vec![]));
            }
            self.calls.lock().unwrap().push(format!("GET-bytes {}", req.url));
            if self.fail_download {
                return Ok((ShareHttpResponse { status: 500, headers: vec![], body: String::new(), redirected: false }, vec![]));
            }
            Ok((
                ShareHttpResponse {
                    status: 200,
                    headers: vec![("Content-Type".into(), "text/markdown".into())],
                    body: String::new(),
                    redirected: false,
                },
                self.artifact_bytes.clone(),
            ))
        }
    }

    struct MockCreator {
        sessions: Mutex<Vec<Value>>,
        creates: Mutex<Vec<Value>>,
    }

    impl ShareSessionCreator for MockCreator {
        fn list_sessions(&self, _: &str, _: u64) -> Result<Vec<Value>, ShareError> {
            Ok(self.sessions.lock().unwrap().clone())
        }
        fn create_session(&self, params: Value) -> Result<Value, ShareError> {
            self.creates.lock().unwrap().push(params.clone());
            let sid = params.get("sessionId").and_then(Value::as_str).unwrap_or("x").to_string();
            Ok(json!({"session": {"sessionId": sid}}))
        }
    }

    fn sha_hex(bytes: &[u8]) -> String {
        sha2::Sha256::digest(bytes).iter().map(|x| format!("{x:02x}")).collect()
    }

    fn continuation_json(artifact_bytes: &[u8]) -> Value {
        let row = serde_json::to_value(text_row(1.0)).unwrap();
        let rows = json!([row]);
        let artifact = json!({
            "artifact_id": "a1",
            "logical_artifact_key": "k1",
            "producer_product_turn_id": "p1",
            "artifact_version": 1,
            "state": "current",
            "ref": "zcode-artifact://share/a1",
            "artifact_type": "md",
            "display_name": "doc.md",
            "original_path": "/tmp/doc.md",
            "extension": "md",
            "mime_type": "text/markdown",
            "size_bytes": artifact_bytes.len() as u64,
            "sha256": sha_hex(artifact_bytes),
            "download_url": "https://cdn.test/doc.md",
            "download_url_expires_at": 1700000000000i64,
        });
        let mut stripped = artifact.clone();
        {
            let m = stripped.as_object_mut().unwrap();
            for k in ["download_url", "download_url_expires_at", "url", "url_expires_at"] {
                m.remove(k);
            }
        }
        let artifacts_for_hash = json!([stripped]);
        json!({
            "schema_version": 1,
            "import_grant_id": "g1",
            "import_grant_expires_at": 1700000000000i64,
            "share": {"title": "Shared chat", "access_mode": "public_importable", "created_at": 1i64, "expires_at": 1700000000000i64, "share_id": "sh1"},
            "rows": rows,
            "artifacts": [artifact],
            "integrity": {
                "projection_sha256": crate::conversation_share::integrity::sha256_conversation_share_json(&rows).unwrap(),
                "artifact_set_sha256": crate::conversation_share::integrity::sha256_conversation_share_json(&artifacts_for_hash).unwrap(),
            }
        })
    }

    fn import_svc(
        workspace: &str,
        t: ImportTransport,
        creator: Arc<MockCreator>,
        phases: Arc<Mutex<Vec<String>>>,
    ) -> ConversationShareService<ImportTransport> {
        let mut svc = ConversationShareService::new(
            ConversationShareHttpClient::new(t, "https://api.test", Box::new(|| Ok(Some("tok".into())))),
            Arc::new(crate::conversation_share::discovery::LocalArtifactSource),
            Arc::new(FakeBridge { pages: Mutex::new(vec![]), calls: Mutex::new(vec![]) }),
            ShareServiceConfig {
                confirm_poll_interval_ms: 0,
                confirm_poll_timeout_ms: 1000,
                download_timeout_ms: 1000,
                share_web_url: "https://zcode.z.ai".into(),
                conversation_workspace_root: workspace.into(),
            },
            None,
        );
        let sink = phases.clone();
        svc.set_import_progress(Some(Box::new(move |p: &ConversationShareImportProgress| {
            sink.lock().unwrap().push(p.phase.clone());
        })));
        svc.with_session_creator(creator)
    }

    fn import_input(workspace: &str) -> ImportConversationShareInput {
        ImportConversationShareInput {
            share_code: "ABC123".into(),
            client_request_id: "share-req-1".into(),
            target_workspace_path: Some(workspace.to_string()),
            target_workspace_identity: None,
            target_workspace_kind: None,
            locale: None,
        }
    }

    fn temp_workspace(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("zcode-share-it-{tag}-{}", uuid4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn import_share_installs_then_dedupes() {
        let workspace = temp_workspace("happy");
        let artifact_bytes = b"hello artifact".to_vec();
        let t = ImportTransport {
            continuation: continuation_json(&artifact_bytes),
            artifact_bytes: artifact_bytes.clone(),
            fail_download: false,
            calls: Mutex::new(vec![]),
        };
        let creator = Arc::new(MockCreator { sessions: Mutex::new(vec![]), creates: Mutex::new(vec![]) });
        let phases = Arc::new(Mutex::new(vec![]));
        let svc = import_svc(workspace.to_str().unwrap(), t, creator.clone(), phases.clone());
        let input = import_input(workspace.to_str().unwrap());
        let r1 = svc.import_share(&input, "op1").unwrap();
        assert!(!r1.reused);
        assert_eq!(r1.title, "Shared chat");
        assert!(r1.share_url.contains("ABC123"));
        assert!(r1.session_id.starts_with("share-import-"));
        let import_root = workspace.join(".zcode-share").join("sh1");
        assert!(import_root.join("shared-conversation.json").is_file());
        assert!(import_root.join("shared-artifacts").join("doc.md").is_file());
        assert_eq!(std::fs::read(import_root.join("shared-artifacts").join("doc.md")).unwrap(), artifact_bytes);
        assert!(!import_root.join(".zcode-share-import.json").exists(), "marker removed after commit");
        assert_eq!(phases.lock().unwrap().last().map(String::as_str), Some("complete"));
        assert_eq!(creator.creates.lock().unwrap().len(), 1);
        let create = creator.creates.lock().unwrap()[0].clone();
        assert_eq!(create.get("persistence").and_then(Value::as_str), Some("immediate"));
        assert_eq!(
            create.pointer("/importedHistory/source").and_then(Value::as_str),
            Some("sharedContext")
        );
        // Dedupe: same share + workspace + clientRequestId returns the completed result.
        let r2 = svc.import_share(&input, "op2").unwrap();
        assert!(r2.reused);
        assert_eq!(r2.session_id, r1.session_id);
        assert_eq!(creator.creates.lock().unwrap().len(), 1, "no second session create");
        // get_imported_conversation resolves by contextId.
        let got = svc
            .get_imported_conversation(workspace.to_str().unwrap(), &r1.context_id)
            .unwrap()
            .expect("imported conversation found");
        assert_eq!(got.title, "Shared chat");
        assert_eq!(got.share_id, "sh1");
        assert_eq!(got.artifacts.len(), 1);
        assert_eq!(got.artifacts[0].display_name, "doc.md");
        assert_eq!(got.rows.len(), 1);
        std::fs::remove_dir_all(&workspace).ok();
    }

    #[test]
    fn import_share_reuses_completed_marker_session() {
        let workspace = temp_workspace("marker");
        let t = ImportTransport {
            continuation: continuation_json(b"x"),
            artifact_bytes: b"x".to_vec(),
            fail_download: false,
            calls: Mutex::new(vec![]),
        };
        let creator = Arc::new(MockCreator {
            sessions: Mutex::new(vec![json!({"sessionId": "share-import-existing", "title": "Old import"})]),
            creates: Mutex::new(vec![]),
        });
        let phases = Arc::new(Mutex::new(vec![]));
        let svc = import_svc(workspace.to_str().unwrap(), t, creator.clone(), phases);
        // Marker written after construction: with_session_creator runs cleanup_abandoned_imports.
        let import_root = workspace.join(".zcode-share").join("sh1");
        std::fs::create_dir_all(&import_root).unwrap();
        std::fs::write(
            import_root.join(".zcode-share-import.json"),
            json!({
                "shareCode": "ABC123",
                "sessionId": "share-import-existing",
                "contextId": "shared-context-1",
                "shareUrl": "https://zcode.z.ai/share/ABC123"
            })
            .to_string(),
        )
        .unwrap();
        let input = import_input(workspace.to_str().unwrap());
        let r = svc.import_share(&input, "op").unwrap();
        assert!(r.reused);
        assert_eq!(r.session_id, "share-import-existing");
        assert_eq!(r.title, "Old import");
        assert_eq!(r.context_id, "shared-context-1");
        assert_eq!(creator.creates.lock().unwrap().len(), 0, "no new session");
        std::fs::remove_dir_all(&workspace).ok();
    }

    #[test]
    fn import_share_failure_cleans_import_root() {
        let workspace = temp_workspace("fail");
        let t = ImportTransport {
            continuation: continuation_json(b"x"),
            artifact_bytes: b"x".to_vec(),
            fail_download: true,
            calls: Mutex::new(vec![]),
        };
        let creator = Arc::new(MockCreator { sessions: Mutex::new(vec![]), creates: Mutex::new(vec![]) });
        let phases = Arc::new(Mutex::new(vec![]));
        let svc = import_svc(workspace.to_str().unwrap(), t, creator.clone(), phases);
        let input = import_input(workspace.to_str().unwrap());
        let err = svc.import_share(&input, "op").unwrap_err();
        assert_eq!(err.code, "network", "{err:?}");
        assert!(!workspace.join(".zcode-share").join("sh1").exists(), "importRoot cleaned after failure");
        assert_eq!(creator.creates.lock().unwrap().len(), 0);
        std::fs::remove_dir_all(&workspace).ok();
    }
}
