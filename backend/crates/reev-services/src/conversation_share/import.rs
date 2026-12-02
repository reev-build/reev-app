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
use super::client::ConversationShareHttpClient;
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

impl<T: ShareHttpTransport> super::service::ConversationShareService<T> {
    fn import_index_path(&self) -> PathBuf {
        Path::new(&self.config.conversation_workspace_root).join(".zcode-share-imports.json")
    }

    fn report_import(&self, operation_id: &str, phase: &str, completed: u64, total: u64) {
        if let Some(cb) = &self.import_progress {
            cb(&super::service::ConversationShareImportProgress {
                operation_id: operation_id.to_string(),
                phase: phase.to_string(),
                completed_artifacts: completed,
                total_artifacts: total,
            });
        }
    }

    /// `getContinuation`.
    pub fn get_continuation(
        &self,
        share_code: &str,
        client_request_id: &str,
    ) -> Result<Continuation, ShareError> {
        self.client
            .get_continuation(
                share_code,
                &json!({"schema_version": 1, "client_request_id": client_request_id}),
            )
            .map_err(super::service::api_err)
    }

    fn load_completed_import_index(&self) {
        {
            if *self.import_state.index_loaded.lock().unwrap() {
                return;
            }
        }
        let mut loaded = self.import_state.index_loaded.lock().unwrap();
        if *loaded {
            return;
        }
        *loaded = true;
        drop(loaded);
        let Ok(raw) = std::fs::read_to_string(self.import_index_path()) else {
            return;
        };
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&raw) else {
            return;
        };
        for (key, value) in map {
            let workspace_path = value
                .get("workspacePath")
                .and_then(Value::as_str)
                .unwrap_or("");
            let session_id = value.get("sessionId").and_then(Value::as_str).unwrap_or("");
            let title = value.get("title").and_then(Value::as_str).unwrap_or("");
            let context_id = value.get("contextId").and_then(Value::as_str).unwrap_or("");
            let share_url = value.get("shareUrl").and_then(Value::as_str).unwrap_or("");
            if workspace_path.is_empty()
                || session_id.is_empty()
                || title.is_empty()
                || context_id.is_empty()
                || share_url.is_empty()
            {
                continue;
            }
            if std::fs::metadata(workspace_path)
                .map(|m| !m.is_dir())
                .unwrap_or(true)
            {
                continue;
            }
            let workspace_identity = value
                .get("workspaceIdentity")
                .and_then(Value::as_str)
                .map(str::to_string);
            let key_parts: Vec<&str> = key.split('\u{0}').collect();
            let share_code = key_parts[0];
            let workspace_key = key_parts
                .get(1)
                .map(|s| s.to_string())
                .unwrap_or_else(|| {
                    workspace_key_of(Some(workspace_path), workspace_identity.as_deref())
                });
            let workspace_keyed_share = import_dedupe_key(share_code, &workspace_key);
            let result = ImportConversationShareResult {
                workspace_path: workspace_path.to_string(),
                workspace_identity,
                session_id: session_id.to_string(),
                context_id: context_id.to_string(),
                share_url: share_url.to_string(),
                title: title.to_string(),
                reused: true,
                fallback_reason: None,
            };
            self.import_state
                .completed
                .lock()
                .unwrap()
                .insert(key.clone(), result.clone());
            self.import_state
                .completed_by_workspace
                .lock()
                .unwrap()
                .insert(workspace_keyed_share, result);
        }
    }

    fn persist_completed_import_index(&self) -> Result<(), ShareError> {
        let completed = self.import_state.completed.lock().unwrap();
        let mut data = serde_json::Map::new();
        for (key, result) in completed.iter() {
            data.insert(
                key.clone(),
                serde_json::to_value(ImportIndexRecord {
                    workspace_path: result.workspace_path.clone(),
                    workspace_identity: result.workspace_identity.clone(),
                    session_id: result.session_id.clone(),
                    context_id: result.context_id.clone(),
                    share_url: result.share_url.clone(),
                    title: result.title.clone(),
                })
                .map_err(|e| ShareError::new("invalid_contract", e.to_string()))?,
            );
        }
        let path = self.import_index_path();
        let tmp = path.with_file_name(format!(
            "{}.{}.tmp",
            path.file_name().unwrap_or_default().to_string_lossy(),
            new_uuid()
        ));
        let write_result = (|| -> Result<(), std::io::Error> {
            std::fs::write(&tmp, Value::Object(data).to_string())?;
            std::fs::rename(&tmp, &path)?;
            Ok(())
        })();
        let _ = std::fs::remove_file(&tmp);
        write_result.map_err(|e| ShareError::new("unknown", e.to_string()))
    }

    /// `importShare`: dedupe by (shareCode, workspaceKey) + clientRequestId.
    pub fn import_share(
        &self,
        input: &ImportConversationShareInput,
        operation_id: &str,
    ) -> Result<ImportConversationShareResult, ShareError> {
        self.load_completed_import_index();
        let workspace_key = workspace_key_of(
            input.target_workspace_path.as_deref(),
            input.target_workspace_identity.as_deref(),
        );
        let workspace_keyed_share = import_dedupe_key(&input.share_code, &workspace_key);
        let key = format!("{workspace_keyed_share}\u{0}{}", input.client_request_id);
        let completed = {
            let by_key = self.import_state.completed.lock().unwrap().get(&key).cloned();
            by_key.or_else(|| {
                self.import_state
                    .completed_by_workspace
                    .lock()
                    .unwrap()
                    .get(&workspace_keyed_share)
                    .cloned()
            })
        };
        if let Some(completed) = completed {
            let mut reused = completed;
            reused.reused = true;
            return Ok(reused);
        }
        // Sync host: an in-flight same-workspace import rejects rather than
        // returning the same promise (deviation from TS; the WS channel
        // serializes commands, so this is the mkdir-EEXIST backstop surfaced).
        {
            let mut in_flight = self.import_state.in_flight.lock().unwrap();
            if in_flight.contains(&workspace_keyed_share) {
                return Err(ShareError::new(
                    "unknown",
                    "Conversation share import is already in progress",
                ));
            }
            in_flight.insert(workspace_keyed_share.clone());
        }
        let result = self.import_share_internal(input, operation_id);
        self.import_state
            .in_flight
            .lock()
            .unwrap()
            .remove(&workspace_keyed_share);
        let result = result?;
        self.import_state
            .completed
            .lock()
            .unwrap()
            .insert(key, result.clone());
        self.import_state
            .completed_by_workspace
            .lock()
            .unwrap()
            .insert(workspace_keyed_share, result.clone());
        // Index loss only costs a re-import; never fail the import for it.
        let _ = self.persist_completed_import_index();
        Ok(result)
    }

    fn import_share_internal(
        &self,
        input: &ImportConversationShareInput,
        operation_id: &str,
    ) -> Result<ImportConversationShareResult, ShareError> {
        let sessions = self.sessions.as_ref().ok_or_else(|| {
            ShareError::new("feature_disabled", "Conversation share import is unavailable")
        })?;
        let downloader = self.downloader.as_ref().ok_or_else(|| {
            ShareError::new("feature_disabled", "Conversation share import is unavailable")
        })?;
        let continuation = self.get_continuation(&input.share_code, &input.client_request_id)?;
        let share_id = continuation
            .wire
            .share
            .share_id
            .clone()
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| ShareError::new("invalid_contract", "share_id missing"))?;

        let remote_target = input.target_workspace_kind.as_deref() == Some("remote")
            || input.target_workspace_identity.is_some();
        let workspace_path = match &input.target_workspace_path {
            Some(p) if !remote_target => p.clone(),
            _ => self.config.conversation_workspace_root.clone(),
        };
        let workspace_identity = if remote_target {
            None
        } else {
            input.target_workspace_identity.clone()
        };
        let share_root = Path::new(&workspace_path).join(".zcode-share");
        let import_root = share_root.join(sanitize_file_segment(&share_id));
        let marker_path = import_root.join(".zcode-share-import.json");
        let staging_path = import_root.join(".share-import-staging");
        let final_artifacts_path = import_root.join("shared-artifacts");
        let conversation_path = import_root.join("shared-conversation.json");
        let import_id = new_uuid();
        let context_id = format!("shared-context-{}", new_uuid());
        let session_id = format!("share-import-{}", new_uuid());
        // Canonical URL for durable provenance; localization is display-only.
        let share_url = format!(
            "{}/{}",
            self.config.share_web_url.trim_end_matches('/'),
            super::client::encode_segment(&input.share_code)
        );
        std::fs::create_dir_all(&share_root)
            .map_err(|e| ShareError::new("unknown", e.to_string()))?;

        // Reuse: complete marker + live session wins over a new import.
        if let Ok(marker_raw) = std::fs::read_to_string(&marker_path) {
            let parsed = serde_json::from_str::<Value>(&marker_raw).unwrap_or(Value::Null);
            let marker_session = parsed.get("sessionId").and_then(Value::as_str);
            if parsed.get("shareCode").and_then(Value::as_str) == Some(input.share_code.as_str())
                && marker_session
                    .map(|s| s.starts_with("share-import-"))
                    .unwrap_or(false)
            {
                let sessions_list = sessions
                    .list_sessions(&workspace_path, 100)?;
                if let Some(existing) = sessions_list
                    .iter()
                    .find(|s| Some(s.session_id.as_str()) == marker_session)
                {
                    if let (Some(ctx), Some(url)) = (
                        parsed.get("contextId").and_then(Value::as_str),
                        parsed.get("shareUrl").and_then(Value::as_str),
                    ) {
                        return Ok(ImportConversationShareResult {
                            workspace_path,
                            workspace_identity,
                            session_id: existing.session_id.clone(),
                            context_id: ctx.to_string(),
                            share_url: url.to_string(),
                            title: existing.title.clone(),
                            reused: true,
                            fallback_reason: None,
                        });
                    }
                }
                let _ = std::fs::remove_dir_all(&import_root);
            }
        }

        let mut import_root_cleanup_armed;
        match std::fs::create_dir(&import_root) {
            Ok(()) => import_root_cleanup_armed = true,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                return Err(ShareError::new(
                    "unknown",
                    "Conversation share import is already in progress",
                ));
            }
            Err(e) => return Err(ShareError::new("unknown", e.to_string())),
        }

        let result = self.import_share_body(
            input,
            operation_id,
            downloader,
            sessions,
            &continuation,
            &share_id,
            &workspace_path,
            &workspace_identity,
            &import_root,
            &marker_path,
            &staging_path,
            &final_artifacts_path,
            &conversation_path,
            &import_id,
            &context_id,
            &session_id,
            &share_url,
            &mut import_root_cleanup_armed,
        );
        if result.is_err() && import_root_cleanup_armed {
            let _ = std::fs::remove_dir_all(&import_root);
        }
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn import_share_body(
        &self,
        input: &ImportConversationShareInput,
        operation_id: &str,
        downloader: &Arc<dyn ShareArtifactDownloader>,
        sessions: &Arc<dyn ShareSessionsPort>,
        continuation: &Continuation,
        share_id: &str,
        workspace_path: &str,
        workspace_identity: &Option<String>,
        import_root: &Path,
        marker_path: &Path,
        staging_path: &Path,
        final_artifacts_path: &Path,
        conversation_path: &Path,
        import_id: &str,
        context_id: &str,
        session_id: &str,
        share_url: &str,
        import_root_cleanup_armed: &mut bool,
    ) -> Result<ImportConversationShareResult, ShareError> {
        let remote_target = input.target_workspace_kind.as_deref() == Some("remote")
            || input.target_workspace_identity.is_some();
        let write_marker = |phase: &str| -> Result<(), ShareError> {
            std::fs::write(
                marker_path,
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
                    "createdAt": super::service::now_ms(),
                })
                .to_string(),
            )
            .map_err(|e| ShareError::new("unknown", e.to_string()))
        };
        if let Err(e) = write_marker("preparing") {
            let _ = std::fs::remove_dir_all(import_root);
            return Err(e);
        }
        std::fs::create_dir(staging_path).map_err(|e| ShareError::new("unknown", e.to_string()))?;
        let mut installed: Vec<InstalledArtifact> = vec![];
        let mut used_names: HashSet<String> = HashSet::new();
        let total = continuation.wire.artifacts.len() as u64;
        self.report_import(operation_id, "downloading", 0, total);
        write_marker("downloading")?;
        for artifact in &continuation.wire.artifacts {
            let d = &artifact.descriptor;
            let downloaded = downloader.download(
                &artifact.download_url,
                self.config.download_timeout_ms,
                d.size_bytes as f64,
            )?;
            let got_sha = sha256_hex(&downloaded.bytes);
            if downloaded.bytes.len() as u64 != d.size_bytes || got_sha != d.sha256 {
                let mut e = ShareError::new(
                    "invalid_contract",
                    "Conversation artifact integrity check failed",
                );
                let mut i = FailureIssue::new("artifact_changed", "artifact");
                i.artifact_display_name = Some(d.display_name.clone());
                i.artifact_type = Some(d.artifact_type.clone());
                i.extension = Some(d.extension.clone());
                i.mime_type = Some(d.mime_type.clone());
                i.actual = Some(downloaded.bytes.len() as f64);
                i.limit = Some(d.size_bytes as f64);
                i.phase = Some("downloading".into());
                e.issues = vec![i];
                return Err(e);
            }
            // content-type mismatches are log-only (CDN labels differ); the
            // size + SHA-256 check above plus artifact_set_sha256 are authoritative.
            let file_name =
                unique_imported_file_name(&d.display_name, &d.artifact_id, &mut used_names);
            std::fs::write(staging_path.join(&file_name), &downloaded.bytes)
                .map_err(|e| ShareError::new("unknown", e.to_string()))?;
            installed.push(InstalledArtifact {
                artifact_id: d.artifact_id.clone(),
                workspace_relative_path: format!(
                    ".zcode-share/{}/shared-artifacts/{file_name}",
                    sanitize_file_segment(share_id)
                ),
                display_name: d.display_name.clone(),
                mime_type: d.mime_type.clone(),
                sha256: d.sha256.clone(),
            });
            self.report_import(operation_id, "downloading", installed.len() as u64, total);
        }
        self.report_import(operation_id, "installing", installed.len() as u64, total);
        write_marker("installing")?;
        std::fs::rename(staging_path, final_artifacts_path)
            .map_err(|e| ShareError::new("unknown", e.to_string()))?;
        // 公开 rows 落 rawRows：本端认不出的行升级后仍可见。
        let mut conversation_file = json!({
            "formatVersion": IMPORTED_CONVERSATION_SHARE_FORMAT_VERSION,
            "shareId": share_id,
            "contextId": context_id,
            "title": continuation.wire.share.title,
            "rows": continuation.wire.rows,
            "artifacts": continuation
                .wire
                .artifacts
                .iter()
                .map(|a| {
                    let rel = installed
                        .iter()
                        .find(|i| i.artifact_id == a.descriptor.artifact_id)
                        .map(|i| i.workspace_relative_path.clone());
                    json!({
                        "artifactId": a.descriptor.artifact_id,
                        "displayName": a.descriptor.display_name,
                        "mimeType": a.descriptor.mime_type,
                        "workspaceRelativePath": rel,
                    })
                })
                .collect::<Vec<_>>(),
        });
        if let Some(blocks) = &continuation.wire.content_blocks {
            conversation_file["content_blocks"] = json!(blocks);
        }
        std::fs::write(conversation_path, conversation_file.to_string())
            .map_err(|e| ShareError::new("unknown", e.to_string()))?;

        let context = format_shared_context_v1(
            &continuation.wire.share.title,
            &continuation.rows,
            &installed,
        )?;
        // unsupportedKinds: TS logs; the import continues (model-side trace only).
        self.report_import(operation_id, "committing", installed.len() as u64, total);
        write_marker("committing")?;
        let integrity = &continuation.wire.integrity;
        let created = sessions.create_imported_session(&CreateImportedSession {
            workspace_path: workspace_path.to_string(),
            workspace_identity: workspace_identity.clone(),
            session_id: session_id.to_string(),
            title: format_imported_share_session_title(
                &continuation.wire.share.title,
                input.locale.as_deref(),
            ),
            markdown: context.markdown,
            provenance: ImportProvenance {
                share_id: share_id.to_string(),
                context_id: context_id.to_string(),
                share_url: share_url.to_string(),
                status: "pending".into(),
                projection_sha256: integrity
                    .get("projection_sha256")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                artifact_set_sha256: integrity
                    .get("artifact_set_sha256")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                formatter_version: 1,
                markdown_sha256: context.markdown_sha256,
                installed_artifacts: installed
                    .iter()
                    .map(|a| InstalledArtifactRefSerde {
                        artifact_id: a.artifact_id.clone(),
                        workspace_relative_path: a.workspace_relative_path.clone(),
                    })
                    .collect(),
            },
        })?;
        // Session committed: disarm import-root cleanup before any fallible step.
        *import_root_cleanup_armed = false;
        let _ = std::fs::remove_file(marker_path);
        self.report_import(operation_id, "complete", installed.len() as u64, total);
        Ok(ImportConversationShareResult {
            workspace_path: workspace_path.to_string(),
            workspace_identity: workspace_identity.clone(),
            session_id: created.session_id,
            context_id: context_id.to_string(),
            share_url: share_url.to_string(),
            title: continuation.wire.share.title.clone(),
            reused: false,
            fallback_reason: if remote_target {
                Some("remote_workspace".into())
            } else if input.target_workspace_path.is_none() {
                Some("default_workspace".into())
            } else {
                None
            },
        })
    }

    /// `getImportedConversation`.
    pub fn get_imported_conversation(
        &self,
        workspace_path: &str,
        context_id: &str,
    ) -> Result<Option<ImportedConversationShare>, ShareError> {
        let share_root = Path::new(workspace_path).join(".zcode-share");
        let entries = match std::fs::read_dir(&share_root) {
            Ok(e) => e,
            Err(_) => return Ok(None),
        };
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else { continue };
            if !ft.is_dir() {
                continue;
            }
            let parsed: Value = match std::fs::read_to_string(
                entry.path().join("shared-conversation.json"),
            )
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            {
                Some(v) => v,
                None => continue,
            };
            let Some(validated) = validate_imported_conversation_file(&parsed) else {
                continue;
            };
            if validated.context_id != context_id {
                continue;
            }
            let decoded = api::decode_conversation_share_rows(&validated.rows);
            let unsupported_row_count = decoded.unsupported_count
                + if validated.format_version > IMPORTED_CONVERSATION_SHARE_FORMAT_VERSION {
                    1
                } else {
                    0
                };
            return Ok(Some(ImportedConversationShare {
                share_id: validated.share_id,
                context_id: validated.context_id,
                title: validated.title,
                rows: decoded.rows,
                content_blocks: validated.content_blocks,
                unsupported_row_count,
                artifacts: validated.artifacts,
            }));
        }
        Ok(None)
    }

    /// `cleanupAbandonedImports`: default conversation workspace only.
    pub fn cleanup_abandoned_imports(&self) {
        let Some(sessions) = self.sessions.clone() else {
            return;
        };
        self.load_completed_import_index();
        let share_root = Path::new(&self.config.conversation_workspace_root).join(".zcode-share");
        let entries = match std::fs::read_dir(&share_root) {
            Ok(e) => e,
            Err(_) => return,
        };
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else { continue };
            if !ft.is_dir() {
                continue;
            }
            let import_root = entry.path();
            let marker_path = import_root.join(".zcode-share-import.json");
            let marker: Value = match std::fs::read_to_string(&marker_path)
                .ok()
                .and_then(|raw| serde_json::from_str(&raw).ok())
            {
                Some(v) => v,
                None => continue,
            };
            let marker_session = marker.get("sessionId").and_then(Value::as_str);
            if !marker_session
                .map(|s| s.starts_with("share-import-"))
                .unwrap_or(false)
            {
                continue;
            }
            let sweep = (|| -> Result<(), ShareError> {
                let sessions_list = sessions.list_sessions(
                    &self.config.conversation_workspace_root,
                    100,
                )?;
                if let Some(session) = sessions_list
                    .iter()
                    .find(|s| Some(s.session_id.as_str()) == marker_session)
                {
                    if let (Some(share_code), Some(client_request_id), Some(ctx), Some(url)) = (
                        marker.get("shareCode").and_then(Value::as_str),
                        marker.get("clientRequestId").and_then(Value::as_str),
                        marker.get("contextId").and_then(Value::as_str),
                        marker.get("shareUrl").and_then(Value::as_str),
                    ) {
                        let workspace_keyed_share = import_dedupe_key(
                            share_code,
                            marker
                                .get("workspaceKey")
                                .and_then(Value::as_str)
                                .unwrap_or(&self.config.conversation_workspace_root),
                        );
                        let result = ImportConversationShareResult {
                            workspace_path: self.config.conversation_workspace_root.clone(),
                            workspace_identity: None,
                            session_id: session.session_id.clone(),
                            context_id: ctx.to_string(),
                            share_url: url.to_string(),
                            title: session.title.clone(),
                            reused: true,
                            fallback_reason: None,
                        };
                        self.import_state.completed.lock().unwrap().insert(
                            format!("{workspace_keyed_share}\u{0}{client_request_id}"),
                            result.clone(),
                        );
                        self.import_state
                            .completed_by_workspace
                            .lock()
                            .unwrap()
                            .insert(workspace_keyed_share, result);
                        let _ = self.persist_completed_import_index();
                    }
                    let _ = std::fs::remove_file(&marker_path);
                } else {
                    let _ = std::fs::remove_dir_all(&import_root);
                }
                Ok(())
            })();
            // 无法证明 session 状态时保留 importRoot。
            let _ = sweep;
        }
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::bridge::*;
    use super::super::client::{ShareHttpRequest, ShareHttpResponse};
    use super::super::discovery::LocalArtifactSource;
    use super::super::service::{ConversationShareService, ShareServiceConfig};
    use serde_json::json;

    fn ok_envelope(data: Value) -> ShareHttpResponse {
        ShareHttpResponse {
            status: 200,
            headers: vec![],
            body: serde_json::to_string(&json!({"code": 0, "msg": "m", "data": data})).unwrap(),
            redirected: false,
        }
    }

    fn sha(s: char) -> String {
        s.to_string().repeat(64)
    }

    fn continuation_data() -> Value {
        continuation_data_for("share-xyz")
    }

    fn continuation_data_for(share_id: &str) -> Value {
        let rows = json!([
            {"rowId": 1, "turnId": "t1", "createdAt": 1.0, "createdAtSeq": 1, "kind": "userInput", "text": "hi", "origin": "user",
             "attachments": [{"ref": "zcode-artifact://share/art-1", "fileName": "pic.png", "mime": "image/png", "bytes": 4}]},
            {"rowId": 2, "turnId": "t1", "createdAt": 1.0, "createdAtSeq": 2, "kind": "assistantText", "text": "answer", "state": "complete"}
        ]);
        let mut artifact = json!({
            "artifact_id": "art-1",
            "logical_artifact_key": "key-1",
            "producer_product_turn_id": "p1",
            "artifact_version": 1,
            "state": "current",
            "ref": "zcode-artifact://share/art-1",
            "artifact_type": "image",
            "display_name": "pic.png",
            "extension": "png",
            "mime_type": "image/png",
            "size_bytes": 4,
            "sha256": sha256_hex(b"png!"),
            "download_url": "https://cdn.test/pic",
            "download_url_expires_at": 1700000000000i64
        });
        // The client re-verifies both digests against the raw values: rows as
        // sent, artifacts sorted by id with the URL fields stripped.
        let mut stripped = artifact.clone();
        let so = stripped.as_object_mut().unwrap();
        so.remove("download_url");
        so.remove("download_url_expires_at");
        let artifact_set = super::super::integrity::sha256_conversation_share_json(
            &json!([stripped]),
        )
        .unwrap();
        let projection =
            super::super::integrity::sha256_conversation_share_json(&rows).unwrap();
        artifact.as_object_mut().unwrap();
        json!({
            "schema_version": 1,
            "import_grant_id": "grant-1",
            "import_grant_expires_at": 1700000000000i64,
            "share": {
                "title": "Shared Chat",
                "access_mode": "public_importable",
                "created_at": 1,
                "expires_at": 1700000000000i64,
                "share_id": share_id
            },
            "rows": rows,
            "artifacts": [artifact],
            "integrity": {"projection_sha256": projection, "artifact_set_sha256": artifact_set}
        })
    }

    struct ImportTransport {
        calls: Mutex<Vec<String>>,
        data: Value,
    }

    impl ShareHttpTransport for ImportTransport {
        fn request(&self, req: &ShareHttpRequest) -> Result<ShareHttpResponse, String> {
            let path = req.url.trim_start_matches("https://api.test").to_string();
            self.calls
                .lock()
                .unwrap()
                .push(format!("{} {}", req.method, path));
            if path.starts_with("/shares/") && path.ends_with("/continuation") {
                return Ok(ok_envelope(self.data.clone()));
            }
            Err(format!("unexpected {path}"))
        }
    }

    struct StubBridge;
    impl ConversationRowsBridge for StubBridge {
        fn rows_range(&self, _: &RowsRangeParams) -> Result<RowsRangeResult, ShareError> {
            unimplemented!()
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

    struct FakeSessions {
        list: Vec<ImportSessionSummary>,
        created: Mutex<Vec<(String, String, ImportProvenance)>>,
    }

    impl ShareSessionsPort for FakeSessions {
        fn list_sessions(&self, _: &str, _: u32) -> Result<Vec<ImportSessionSummary>, ShareError> {
            Ok(self.list.iter().map(|s| ImportSessionSummary {
                session_id: s.session_id.clone(),
                title: s.title.clone(),
            }).collect())
        }
        fn create_imported_session(
            &self,
            input: &CreateImportedSession,
        ) -> Result<CreatedImportSession, ShareError> {
            self.created.lock().unwrap().push((
                input.title.clone(),
                input.markdown.clone(),
                input.provenance.clone(),
            ));
            Ok(CreatedImportSession {
                session_id: input.session_id.clone(),
            })
        }
    }

    struct FakeDownloader {
        bytes: Vec<u8>,
    }

    impl ShareArtifactDownloader for FakeDownloader {
        fn download(&self, _: &str, _: u64, _: f64) -> Result<DownloadedArtifact, ShareError> {
            Ok(DownloadedArtifact {
                bytes: self.bytes.clone(),
                response_mime_type: Some("image/png".into()),
            })
        }
    }

    struct ImportFixture {
        svc: ConversationShareService<ImportTransport>,
        sessions: Arc<FakeSessions>,
        phases: Arc<Mutex<Vec<String>>>,
        _ws: tempfile::TempDir,
        ws_path: String,
        _root: tempfile::TempDir,
    }

    fn import_fixture(downloader_bytes: Vec<u8>) -> ImportFixture {
        let ws = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let ws_path = ws.path().to_string_lossy().to_string();
        let sessions = Arc::new(FakeSessions {
            list: vec![],
            created: Mutex::new(vec![]),
        });
        let phases = Arc::new(Mutex::new(vec![]));
        let phases2 = phases.clone();
        let svc = ConversationShareService::new(
            ConversationShareHttpClient::new(
                ImportTransport {
                    calls: Mutex::new(vec![]),
                    data: continuation_data(),
                },
                "https://api.test",
                Box::new(|| Ok(Some("tok".into()))),
            ),
            Arc::new(LocalArtifactSource),
            Arc::new(StubBridge),
            ShareServiceConfig {
                confirm_poll_interval_ms: 0,
                confirm_poll_timeout_ms: 1000,
                download_timeout_ms: 1000,
                share_web_url: "https://zcode.z.ai".into(),
                conversation_workspace_root: root.path().to_string_lossy().to_string(),
            },
            None,
        )
        .with_import_support(
            Some(sessions.clone()),
            Arc::new(FakeDownloader { bytes: downloader_bytes }),
            Some(Box::new(move |p: &super::super::service::ConversationShareImportProgress| {
                phases2.lock().unwrap().push(p.phase.clone());
            })),
        );
        ImportFixture {
            svc,
            sessions,
            phases,
            _ws: ws,
            ws_path,
            _root: root,
        }
    }

    fn import_input(ws_path: &str) -> ImportConversationShareInput {
        ImportConversationShareInput {
            share_code: "ABC123".into(),
            client_request_id: "req-1".into(),
            target_workspace_path: Some(ws_path.into()),
            target_workspace_identity: None,
            target_workspace_kind: None,
            locale: None,
        }
    }

    #[test]
    fn import_end_to_end_installs_artifacts_and_session() {
        let fx = import_fixture(b"png!".to_vec());
        let result = fx
            .svc
            .import_share(&import_input(&fx.ws_path), "op1")
            .unwrap();
        assert!(!result.reused);
        assert!(result.session_id.starts_with("share-import-"));
        assert_eq!(result.title, "Shared Chat");
        assert_eq!(result.share_url, "https://zcode.z.ai/ABC123");
        assert_eq!(result.fallback_reason, None);

        let import_root = Path::new(&fx.ws_path).join(".zcode-share/share-xyz");
        assert!(import_root.join("shared-artifacts/pic.png").is_file());
        assert_eq!(
            std::fs::read(import_root.join("shared-artifacts/pic.png")).unwrap(),
            b"png!"
        );
        // Marker is removed once the session is committed.
        assert!(!import_root.join(".zcode-share-import.json").exists());
        let conversation: Value = serde_json::from_str(
            &std::fs::read_to_string(import_root.join("shared-conversation.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(conversation["formatVersion"], 1);
        assert_eq!(conversation["shareId"], "share-xyz");
        assert_eq!(conversation["rows"].as_array().unwrap().len(), 2);
        assert_eq!(
            conversation["artifacts"][0]["workspaceRelativePath"],
            ".zcode-share/share-xyz/shared-artifacts/pic.png"
        );

        let created = fx.sessions.created.lock().unwrap();
        assert_eq!(created.len(), 1);
        assert_eq!(created[0].0, "From Share: Shared Chat");
        assert!(created[0].1.contains("## User"));
        assert!(created[0].1.contains("- pic.png"));
        assert!(created[0].1.contains("## Assistant"));
        let provenance = &created[0].2;
        assert_eq!(provenance.share_id, "share-xyz");
        assert_eq!(provenance.status, "pending");
        assert_eq!(provenance.projection_sha256.len(), 64);
        assert!(provenance
            .projection_sha256
            .chars()
            .all(|c| c.is_ascii_hexdigit()));
        assert_eq!(provenance.artifact_set_sha256.len(), 64);
        assert_eq!(provenance.formatter_version, 1);
        assert_eq!(provenance.markdown_sha256.len(), 64);
        assert_eq!(provenance.installed_artifacts.len(), 1);
        drop(created);

        assert_eq!(
            fx.phases.lock().unwrap().clone(),
            vec!["downloading", "downloading", "installing", "committing", "complete"]
        );

        // Completed-import index persisted; a repeat import reuses without HTTP.
        let index_raw = std::fs::read_to_string(
            Path::new(&fx.svc.config.conversation_workspace_root)
                .join(".zcode-share-imports.json"),
        )
        .unwrap();
        assert!(index_raw.contains("ABC123"));
        let calls_before = fx.svc.client.transport.calls.lock().unwrap().len();
        let again = fx
            .svc
            .import_share(&import_input(&fx.ws_path), "op2")
            .unwrap();
        assert!(again.reused);
        assert_eq!(again.session_id, result.session_id);
        assert_eq!(
            fx.svc.client.transport.calls.lock().unwrap().len(),
            calls_before
        );
    }

    #[test]
    fn import_integrity_failure_cleans_import_root() {
        let fx = import_fixture(b"bad!".to_vec());
        let e = fx
            .svc
            .import_share(&import_input(&fx.ws_path), "op1")
            .unwrap_err();
        assert_eq!(e.code, "invalid_contract");
        assert_eq!(e.issues[0].code, "artifact_changed");
        assert_eq!(e.issues[0].phase.as_deref(), Some("downloading"));
        assert!(!Path::new(&fx.ws_path).join(".zcode-share/share-xyz").exists());
    }

    #[test]
    fn get_imported_conversation_reads_the_disk_copy() {
        let fx = import_fixture(b"png!".to_vec());
        let result = fx
            .svc
            .import_share(&import_input(&fx.ws_path), "op1")
            .unwrap();
        let imported = fx
            .svc
            .get_imported_conversation(&fx.ws_path, &result.context_id)
            .unwrap()
            .unwrap();
        assert_eq!(imported.share_id, "share-xyz");
        assert_eq!(imported.title, "Shared Chat");
        assert_eq!(imported.rows.len(), 2);
        assert_eq!(imported.unsupported_row_count, 0);
        assert_eq!(imported.artifacts.len(), 1);
        assert_eq!(
            imported.artifacts[0].workspace_relative_path.as_deref(),
            Some(".zcode-share/share-xyz/shared-artifacts/pic.png")
        );
        // Unknown contextId / missing workspace -> None.
        assert!(fx
            .svc
            .get_imported_conversation(&fx.ws_path, "shared-context-nope")
            .unwrap()
            .is_none());
        assert!(fx
            .svc
            .get_imported_conversation("/nonexistent-workspace", &result.context_id)
            .unwrap()
            .is_none());
    }

    #[test]
    fn cleanup_sweeps_orphans_and_keeps_session_backed_imports() {
        let root = tempfile::tempdir().unwrap();
        let root_path = root.path().to_string_lossy().to_string();
        // Orphan: marker session is gone -> importRoot removed.
        let orphan = root.path().join(".zcode-share/share-old");
        std::fs::create_dir_all(&orphan).unwrap();
        std::fs::write(
            orphan.join(".zcode-share-import.json"),
            json!({"sessionId": "share-import-gone", "shareCode": "OLD", "clientRequestId": "r", "contextId": "c", "shareUrl": "u"}).to_string(),
        )
        .unwrap();
        // Backed: session exists -> marker removed, importRoot kept, index warm.
        let backed = root.path().join(".zcode-share/share-kept");
        std::fs::create_dir_all(&backed).unwrap();
        std::fs::write(backed.join("keep.txt"), "bytes").unwrap();
        std::fs::write(
            backed.join(".zcode-share-import.json"),
            json!({"sessionId": "share-import-live", "shareCode": "KEPT", "clientRequestId": "r2", "contextId": "c2", "shareUrl": "u2"}).to_string(),
        )
        .unwrap();

        let ws = tempfile::tempdir().unwrap();
        let sessions = Arc::new(FakeSessions {
            list: vec![ImportSessionSummary {
                session_id: "share-import-live".into(),
                title: "Kept Import".into(),
            }],
            created: Mutex::new(vec![]),
        });
        let svc = ConversationShareService::new(
            ConversationShareHttpClient::new(
                ImportTransport {
                    calls: Mutex::new(vec![]),
                    data: continuation_data_for("share-kept"),
                },
                "https://api.test",
                Box::new(|| Ok(Some("tok".into()))),
            ),
            Arc::new(LocalArtifactSource),
            Arc::new(StubBridge),
            ShareServiceConfig {
                confirm_poll_interval_ms: 0,
                confirm_poll_timeout_ms: 1000,
                download_timeout_ms: 1000,
                share_web_url: "https://zcode.z.ai".into(),
                conversation_workspace_root: root_path.clone(),
            },
            None,
        )
        .with_import_support(
            Some(sessions),
            Arc::new(FakeDownloader { bytes: vec![] }),
            None,
        );
        assert!(!orphan.exists());
        assert!(backed.join("keep.txt").is_file());
        assert!(!backed.join(".zcode-share-import.json").exists());
        // TS-faithful edge: cleanup warmed the index under the resolved
        // root-path key, but a no-target import dedupes under
        // "__default_conversation_workspace__" — a key mismatch that exists in
        // the TS original. The marker is gone, so the re-import reaches the
        // mkdir-EEXIST backstop (after fetching the continuation).
        let e = svc
            .import_share(
                &ImportConversationShareInput {
                    share_code: "KEPT".into(),
                    client_request_id: "r2".into(),
                    target_workspace_path: None,
                    target_workspace_identity: None,
                    target_workspace_kind: None,
                    locale: None,
                },
                "op9",
            )
            .unwrap_err();
        assert_eq!(e.code, "unknown");
        assert!(e.message.contains("already in progress"));
        assert_eq!(svc.client.transport.calls.lock().unwrap().len(), 1);
    }

    #[test]
    fn sanitize_file_segment_replaces_forbidden_and_controls() {
        assert_eq!(sanitize_file_segment("a/b\\c:d*e?f\"g<h>i|j"), "a-b-c-d-e-f-g-h-i-j");
        assert_eq!(sanitize_file_segment("plain-name_1.txt"), "plain-name_1.txt");
        assert_eq!(sanitize_file_segment("a\u{7}b"), "a-b");
    }

    #[test]
    fn unique_imported_file_name_dedupes_case_insensitively() {
        let mut used = HashSet::new();
        let a = unique_imported_file_name("dir\\Report.PNG", "artifact-abc12345", &mut used);
        assert_eq!(a, "Report.PNG");
        let b = unique_imported_file_name("report.png", "artifact-def67890", &mut used);
        assert_eq!(b, "report-def67890.png");
        // Dotless collision gets a plain suffix.
        let c = unique_imported_file_name("Makefile", "artifact-zzz99999", &mut used);
        assert_eq!(c, "Makefile");
        let d = unique_imported_file_name("makefile", "artifact-yyy11111", &mut used);
        assert_eq!(d, "makefile-yyy11111");
        // Empty/ dotted names fall back to "artifact".
        assert_eq!(unique_imported_file_name("...", "artifact-q", &mut used), "artifact");
    }

    #[test]
    fn workspace_key_and_dedupe_key() {
        assert_eq!(workspace_key_of(None, None), "__default_conversation_workspace__");
        assert_eq!(workspace_key_of(Some(" /w "), None), "/w");
        assert_eq!(workspace_key_of(Some("/w"), Some(" id ")), "id");
        assert_eq!(import_dedupe_key("ABC", "k"), "ABC\u{0}k");
    }

    #[test]
    fn imported_title_prefix_is_stable() {
        assert_eq!(
            format_imported_share_session_title("  My Chat  ", None),
            "From Share: My Chat"
        );
        // No intl in the services layer: any locale takes the en-US prefix.
        assert_eq!(
            format_imported_share_session_title("T", Some("zh-CN")),
            "From Share: T"
        );
    }

    #[test]
    fn formatter_renders_sections_and_tracks_unsupported() {
        let installed = vec![];
        let rows: Vec<ConversationRow> = vec![];
        let doc = format_shared_context_v1("T", &rows, &installed).unwrap();
        assert_eq!(doc.markdown, "# Shared conversation: T\n");
        assert_eq!(doc.markdown_sha256.len(), 64);
        assert!(doc.unsupported_kinds.is_empty());
    }

    #[test]
    fn imported_file_schema_is_lenient_but_checks_identity() {
        let v = json!({
            "formatVersion": 1,
            "shareId": "s1",
            "contextId": "c1",
            "title": "t",
            "rows": [],
            "artifacts": [{"artifactId": "a1", "displayName": "f.png"}],
            "futureField": {"x": 1}
        });
        let parsed = validate_imported_conversation_file(&v).unwrap();
        assert_eq!(parsed.share_id, "s1");
        assert_eq!(parsed.artifacts.len(), 1);
        assert!(parsed.artifacts[0].mime_type.is_none());
        // Missing required identity fields reject.
        assert!(validate_imported_conversation_file(&json!({"formatVersion":1,"shareId":" ","contextId":"c","title":"t","rows":[],"artifacts":[]})).is_none());
        assert!(validate_imported_conversation_file(&json!({"formatVersion":0,"shareId":"s","contextId":"c","title":"t","rows":[],"artifacts":[]})).is_none());
        assert!(validate_imported_conversation_file(&json!({"formatVersion":1,"shareId":"s","contextId":"c","title":"t","rows":[],"artifacts":[{"displayName":"f"}]})).is_none());
    }
}
