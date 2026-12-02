//! Port of conversationShareService.ts: importShare, getImportedConversation,
//! cleanupAbandonedImports, the completed-import index, and
//! sharedContextFormatter.ts (formatSharedContextV1).

use std::collections::{HashMap, HashSet};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use unicode_normalization::UnicodeNormalization;

use super::api;
#[cfg(test)]
use super::client::{Continuation, ShareHttpTransport};
use super::formatter::{FailureIssue, ShareError};
use super::rows::ConversationRow;

/// 本端产出的只读副本格式版本；与 wire 的 schema_version 各自独立演进。
pub const IMPORTED_CONVERSATION_SHARE_FORMAT_VERSION: u64 = 1;

fn new_uuid() -> String {
    use rand::Rng;
    let mut b = [0u8; 16];
    rand::thread_rng().fill(&mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13],
        b[14], b[15]
    )
}

/// `sanitizeFileSegment`: NFKC, control chars and `<>:"/\|?*` become `-`.
pub fn sanitize_file_segment(value: &str) -> String {
    const FORBIDDEN: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
    value
        .nfkc()
        .map(|c| {
            if (c as u32) < 32 || FORBIDDEN.contains(&c) {
                '-'
            } else {
                c
            }
        })
        .collect()
}

/// `uniqueImportedFileName`.
pub fn unique_imported_file_name(
    display_name: &str,
    artifact_id: &str,
    used_names: &mut HashSet<String>,
) -> String {
    let base_full = display_name.replace('\\', "/");
    let base_name = base_full.rsplit('/').next().unwrap_or(&base_full);
    let sanitized = sanitize_file_segment(base_name);
    let trimmed = sanitized.trim_matches(|c| c == '.' || c == ' ');
    let mut base: String = trimmed.chars().take(180).collect();
    if base.is_empty() {
        base = "artifact".to_string();
    }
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
        candidate = match base.rfind('.') {
            Some(dot) if dot > 0 => format!("{}-{}{}", &base[..dot], suffix, &base[dot..]),
            _ => format!("{base}-{suffix}"),
        };
    }
    used_names.insert(candidate.to_lowercase());
    candidate
}

/// `workspaceKeyOf`.
pub fn workspace_key_of(path: Option<&str>, identity: Option<&str>) -> String {
    identity
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| path.map(str::trim).filter(|s| !s.is_empty()))
        .unwrap_or("__default_conversation_workspace__")
        .to_string()
}

/// `importDedupeKey`.
pub fn import_dedupe_key(share_code: &str, workspace_key: &str) -> String {
    format!("{share_code}\u{0}{workspace_key}")
}

/// `formatImportedShareSessionTitle`: services 层没有 intl；除 en-US 外暂无映射。
pub fn format_imported_share_session_title(share_title: &str, _locale: Option<&str>) -> String {
    format!("From Share: {}", share_title.trim())
}

// ── import ports ──

pub struct ImportSessionSummary {
    pub session_id: String,
    pub title: String,
}

pub struct CreatedImportSession {
    pub session_id: String,
}

pub struct InstalledArtifactRef {
    pub artifact_id: String,
    pub workspace_relative_path: String,
}

/// `importedHistory.provenance` (sharedContextImport snapshot, status pending).
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportProvenance {
    pub share_id: String,
    pub context_id: String,
    pub share_url: String,
    pub status: String,
    pub projection_sha256: String,
    pub artifact_set_sha256: String,
    pub formatter_version: u64,
    pub markdown_sha256: String,
    pub installed_artifacts: Vec<InstalledArtifactRefSerde>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledArtifactRefSerde {
    pub artifact_id: String,
    pub workspace_relative_path: String,
}

pub struct CreateImportedSession {
    pub workspace_path: String,
    pub workspace_identity: Option<String>,
    pub session_id: String,
    /// Full imported-history title (already carries the "From Share: " prefix).
    pub title: String,
    pub markdown: String,
    pub provenance: ImportProvenance,
}

/// `IZCodeSessionService` pick: createSession + listSessions. Server-coupled;
/// the host injects the real session service.
pub trait ShareSessionsPort: Send + Sync {
    fn list_sessions(
        &self,
        workspace_path: &str,
        limit: u32,
    ) -> Result<Vec<ImportSessionSummary>, ShareError>;
    fn create_imported_session(
        &self,
        input: &CreateImportedSession,
    ) -> Result<CreatedImportSession, ShareError>;
}

pub struct DownloadedArtifact {
    pub bytes: Vec<u8>,
    pub response_mime_type: Option<String>,
}

/// The injected `download` fetch: artifact bytes come from signed CDN URLs,
/// not the API base, so this is a separate port from ShareHttpTransport.
pub trait ShareArtifactDownloader: Send + Sync {
    fn download(
        &self,
        url: &str,
        timeout_ms: u64,
        declared_max_bytes: f64,
    ) -> Result<DownloadedArtifact, ShareError>;
}

pub struct UreqArtifactDownloader {
    pub agent: ureq::Agent,
}

impl Default for UreqArtifactDownloader {
    fn default() -> Self {
        Self::new()
    }
}

impl UreqArtifactDownloader {
    pub fn new() -> Self {
        Self { agent: ureq::Agent::new() }
    }
}

impl ShareArtifactDownloader for UreqArtifactDownloader {
    fn download(
        &self,
        url: &str,
        timeout_ms: u64,
        declared_max_bytes: f64,
    ) -> Result<DownloadedArtifact, ShareError> {
        let call = self
            .agent
            .get(url)
            .timeout(std::time::Duration::from_millis(timeout_ms));
        let response = call.call().map_err(|_| {
            ShareError::new("network", "Conversation artifact download failed")
        })?;
        if let Some(len) = response
            .header("content-length")
            .and_then(|h| h.parse::<f64>().ok())
        {
            if len > declared_max_bytes {
                let mut e = ShareError::new(
                    "invalid_contract",
                    "Conversation artifact integrity check failed",
                );
                let mut i = FailureIssue::new("artifact_changed", "artifact");
                i.phase = Some("downloading".into());
                i.actual = Some(len);
                i.limit = Some(declared_max_bytes);
                e.issues = vec![i];
                return Err(e);
            }
        }
        let mime = response
            .header("content-type")
            .map(|h| h.split(';').next().unwrap_or(h).trim().to_string());
        let mut bytes = vec![];
        response
            .into_reader()
            .read_to_end(&mut bytes)
            .map_err(|_| ShareError::new("network", "Conversation artifact download timed out"))?;
        Ok(DownloadedArtifact {
            bytes,
            response_mime_type: mime,
        })
    }
}

// ── wire contracts (conversationShare.ts) ──

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportConversationShareInput {
    pub share_code: String,
    pub client_request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_workspace_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_workspace_identity: Option<String>,
    /// "local" | "remote"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_workspace_kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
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
    /// "remote_workspace" | "default_workspace"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_reason: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedArtifactMeta {
    pub artifact_id: String,
    pub display_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_relative_path: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedConversationShare {
    pub content_blocks: Option<Vec<Value>>,
    pub share_id: String,
    pub context_id: String,
    pub title: String,
    pub rows: Vec<ConversationRow>,
    pub unsupported_row_count: u64,
    pub artifacts: Vec<ImportedArtifactMeta>,
}

/// Persisted completed-import index record (subset, TS Partial-check shape).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportIndexRecord {
    workspace_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    workspace_identity: Option<String>,
    session_id: String,
    context_id: String,
    share_url: String,
    title: String,
}

pub struct ImportState {
    pub completed: Mutex<HashMap<String, ImportConversationShareResult>>,
    pub completed_by_workspace: Mutex<HashMap<String, ImportConversationShareResult>>,
    /// Sync host: concurrent same-key imports are rejected instead of awaited.
    pub in_flight: Mutex<HashSet<String>>,
    pub index_loaded: Mutex<bool>,
}

impl Default for ImportState {
    fn default() -> Self {
        Self {
            completed: Mutex::new(HashMap::new()),
            completed_by_workspace: Mutex::new(HashMap::new()),
            in_flight: Mutex::new(HashSet::new()),
            index_loaded: Mutex::new(false),
        }
    }
}

// ── shared context formatter (sharedContextFormatter.ts) ──

pub struct SharedContextDocumentV1 {
    pub markdown: String,
    pub markdown_sha256: String,
    pub unsupported_kinds: Vec<String>,
}

fn fenced(value: &str) -> String {
    let fence = if value.contains("```") { "````" } else { "```" };
    format!("{fence}\n{value}\n{fence}")
}

const SHARE_ARTIFACT_REF_PREFIX: &str = "zcode-artifact://share/";

pub struct InstalledArtifact {
    pub artifact_id: String,
    pub workspace_relative_path: String,
    pub display_name: String,
    pub mime_type: String,
    pub sha256: String,
}

/// `formatSharedContextV1`.
pub fn format_shared_context_v1(
    share_title: &str,
    rows: &[ConversationRow],
    installed: &[InstalledArtifact],
) -> Result<SharedContextDocumentV1, ShareError> {
    let paths: HashMap<&str, &InstalledArtifact> = installed
        .iter()
        .map(|a| (a.artifact_id.as_str(), a))
        .collect();
    let mut sections = vec![format!("# Shared conversation: {share_title}")];
    let mut unsupported: Vec<String> = vec![];
    for row in rows {
        match row {
            ConversationRow::TurnHeader(_) => {}
            ConversationRow::UserInput(u) => {
                let mut attachment_lines: Vec<String> = vec![];
                for attachment in u.attachments.as_deref().unwrap_or(&[]) {
                    let artifact_id = attachment
                        .ref_
                        .strip_prefix(SHARE_ARTIFACT_REF_PREFIX)
                        .unwrap_or("");
                    if let Some(installed) = paths.get(artifact_id) {
                        attachment_lines.push(format!("- {}", installed.display_name));
                        attachment_lines
                            .push(format!("  - Path: {}", installed.workspace_relative_path));
                        attachment_lines.push(format!("  - MIME: {}", installed.mime_type));
                        attachment_lines.push(format!("  - SHA-256: {}", installed.sha256));
                    }
                }
                let mut section = format!("## User\n\n{}", u.text);
                if !attachment_lines.is_empty() {
                    section.push_str("\n\n### Attachments\n\n");
                    section.push_str(&attachment_lines.join("\n"));
                }
                sections.push(section);
            }
            ConversationRow::AssistantText(t) => {
                sections.push(format!("## Assistant\n\n{}", t.text));
            }
            ConversationRow::Reasoning(t) => {
                sections.push(format!("## Reasoning\n\n{}", t.text));
            }
            ConversationRow::ToolCall(t) => {
                let mut section =
                    format!("## Tool: {}\n\n### Input\n\n{}", t.tool_name, fenced(&t.input_text));
                if let Some(output) = &t.output {
                    if !output.text.is_empty() {
                        section.push_str(&format!("\n\n### Output\n\n{}", fenced(&output.text)));
                    }
                }
                sections.push(section);
            }
            ConversationRow::TimelineMarker(m) => {
                sections.push(format!("## Timeline\n\n{}", fenced(&m.marker.to_string())));
            }
            ConversationRow::Artifact(a) => {
                let artifact = paths.get(a.artifact_version_id.as_str()).ok_or_else(|| {
                    ShareError::new("invalid_contract", "Shared context artifact was not installed")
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
                return Err(ShareError::new(
                    "invalid_contract",
                    format!("Unsupported shared context row: {}", row.kind()),
                ));
            }
            #[allow(unreachable_patterns)] // future ConversationRow variants land here (TS parity)
            other => {
                let kind = other.kind().to_string();
                if !unsupported.contains(&kind) {
                    unsupported.push(kind);
                }
            }
        }
    }
    let markdown = format!("{}\n", sections.join("\n\n"));
    Ok(SharedContextDocumentV1 {
        markdown_sha256: sha256_hex(markdown.as_bytes()),
        markdown,
        unsupported_kinds: unsupported,
    })
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    let mut h = sha2::Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

// ── service methods ──

#[allow(dead_code)] // progress reporter shape kept for TS parity; wired when the UI progress channel lands
struct ImportProgress<'a>(&'a str);


struct ValidatedImportedFile {
    format_version: u64,
    share_id: String,
    context_id: String,
    title: String,
    rows: Vec<Value>,
    content_blocks: Option<Vec<Value>>,
    artifacts: Vec<ImportedArtifactMeta>,
}

/// `importedConversationShareFileSchema` (zod, strip): formatVersion/rows 刻意
/// 宽容，让回退旧版的用户尽量看到内容。
fn validate_imported_conversation_file(v: &Value) -> Option<ValidatedImportedFile> {
    let o = v.as_object()?;
    let format_version = o.get("formatVersion")?.as_u64().filter(|n| *n > 0)?;
    let share_id = o.get("shareId")?.as_str()?.trim().to_string();
    let context_id = o.get("contextId")?.as_str()?.trim().to_string();
    if share_id.is_empty() || context_id.is_empty() {
        return None;
    }
    let title = o.get("title")?.as_str()?.to_string();
    let rows = o.get("rows")?.as_array()?.clone();
    let content_blocks = o.get("content_blocks").and_then(Value::as_array).cloned();
    let artifacts = o
        .get("artifacts")?
        .as_array()?
        .iter()
        .map(|a| {
            let ao = a.as_object()?;
            let artifact_id = ao.get("artifactId")?.as_str()?.trim().to_string();
            if artifact_id.is_empty() {
                return None;
            }
            Some(ImportedArtifactMeta {
                artifact_id,
                display_name: ao.get("displayName")?.as_str()?.to_string(),
                mime_type: ao
                    .get("mimeType")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                workspace_relative_path: ao
                    .get("workspaceRelativePath")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(ValidatedImportedFile {
        format_version,
        share_id,
        context_id,
        title,
        rows,
        content_blocks,
        artifacts,
    })
}

