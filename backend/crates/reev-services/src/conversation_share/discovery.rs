//! Artifact discovery (`conversationShareArtifactDiscovery.ts` +
//! `conversationShareArtifactSource.ts`): materialize registered artifacts,
//! discover preview artifacts referenced by assistant text, and stage user
//! input attachments, all against one immutable snapshot boundary. Server
//! reads (file changes, attachment bytes) go through the
//! `ConversationRowsBridge` port; workspace file reads go through
//! `ArtifactSource` (local filesystem here; a remote fileService impl can be
//! added without touching the pipeline).

use super::bridge::{
    AttachmentReadParams, ConversationRowsBridge, FileChangesParams, RowTarget,
};
use super::formatter::{AllowedArtifactIssue, FailureIssue, ShareError};
use super::preview::{
    build_preview_artifact_candidates_from_references, extract_preview_file_references,
    PreviewArtifactCandidate, PreviewFileChange, PREVIEW_CARD_VISIBLE_LIMIT,
};
use super::projection::{ArtifactDescriptor, PublicArtifact};
use super::rows::{ArtifactRow, ConversationRow, RowBase, UserInputRow};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// `PROTOCOL_V4_LIMITS.attachmentChunkMaxBytes`.
const ATTACHMENT_CHUNK_MAX_BYTES: u64 = 512 * 1024;

/// `zcode-protocol-v4/attachment-faults.ts` codes the discovery layer maps.
pub mod attachment_faults {
    pub const STAT_NOT_FILE: &str = "fault.attachment.statNotFile";
    pub const SHARE_READ_NOT_AUTHORIZED: &str = "fault.attachment.shareReadNotAuthorized";
    pub const SHARE_READ_CONNECTION_UNTRUSTED: &str =
        "fault.attachment.shareReadConnectionUntrusted";
    pub const SHARE_STAT_NOT_AUTHORIZED: &str = "fault.attachment.shareStatNotAuthorized";
    pub const SHARE_STAT_CONNECTION_UNTRUSTED: &str =
        "fault.attachment.shareStatConnectionUntrusted";
    pub const SHARE_STAT_NOT_FOUND: &str = "fault.attachment.shareStatNotFound";
    pub const SHARE_STAT_TOO_LARGE: &str = "fault.attachment.shareStatTooLarge";
    pub const PREVIEW_TOO_LARGE: &str = "fault.attachment.previewTooLarge";
}

/// `conversationShareWorkflowSnapshot.ts` WORKFLOW_FALLBACK_PREFIX: synthetic
/// summary rows must not be re-interpreted as workspace file references.
pub const WORKFLOW_FALLBACK_PREFIX: &str = "workflow-share-fallback-";

pub fn is_workflow_share_fallback_row(row: &ConversationRow) -> bool {
    match row {
        ConversationRow::AssistantText(r) => r
            .base
            .entity_id
            .as_deref()
            .map(|id| id.starts_with(WORKFLOW_FALLBACK_PREFIX))
            .unwrap_or(false),
        _ => false,
    }
}

// ── artifact source ──

#[derive(Debug, Clone)]
pub struct MaterializedArtifact {
    pub bytes: Vec<u8>,
    pub canonical_path: String,
}

#[derive(Debug, Clone)]
pub struct ArtifactStat {
    pub canonical_path: String,
    pub size: u64,
    pub mtime_ms: Option<f64>,
}

pub trait ArtifactSource: Send + Sync {
    fn stat(&self, workspace_path: &str, ref_: &str) -> Result<ArtifactStat, ShareError>;
    fn read(
        &self,
        workspace_path: &str,
        ref_: &str,
        max_bytes: u64,
    ) -> Result<MaterializedArtifact, ShareError>;
}

/// Only an explicit missing-file/not-a-file errno may downgrade to a warning;
/// permissions and other IO errors block the publish.
fn errno_of(e: &std::io::Error) -> &'static str {
    match e.kind() {
        std::io::ErrorKind::NotFound => "ENOENT",
        std::io::ErrorKind::NotADirectory => "ENOTDIR",
        std::io::ErrorKind::IsADirectory => "EISDIR",
        std::io::ErrorKind::PermissionDenied => "EACCES",
        _ => "EIO",
    }
}

fn unreadable_artifact(message: &str, errno: &str) -> ShareError {
    ShareError::invalid_conversation(message)
        .with_reason_code("artifact_read_failed")
        .with_errno(errno)
}

fn is_url(ref_: &str) -> bool {
    let lower = ref_.to_ascii_lowercase();
    lower.contains("://")
        && lower
            .split("://")
            .next()
            .map(|scheme| {
                !scheme.is_empty()
                    && scheme
                        .chars()
                        .enumerate()
                        .all(|(i, c)| c.is_ascii_alphanumeric() || (i > 0 && "+.-".contains(c)))
            })
            .unwrap_or(false)
}

fn is_absolute(path: &str) -> bool {
    path.starts_with('/')
        || path.starts_with("\\\\")
        || {
            let b = path.as_bytes();
            b.len() >= 3
                && b[0].is_ascii_alphabetic()
                && b[1] == b':'
                && (b[2] == b'/' || b[2] == b'\\')
        }
}

fn path_inside_workspace(workspace_real: &Path, target_real: &Path) -> bool {
    target_real.starts_with(workspace_real)
}

/// Local workspace artifact source: realpath boundary check, byte limit, and
/// a stat/read size recheck so growth between staging steps is caught.
pub struct LocalArtifactSource;

impl LocalArtifactSource {
    fn resolve(workspace_path: &str, ref_: &str) -> Result<(PathBuf, PathBuf), ShareError> {
        if is_url(ref_) {
            return Err(ShareError::new(
                "unsafe_structure",
                "Conversation artifact source must be a local workspace path",
            ));
        }
        let workspace_real = std::fs::canonicalize(workspace_path).map_err(|e| {
            unreadable_artifact("Conversation artifact cannot be read", errno_of(&e))
        })?;
        let requested = if is_absolute(ref_) {
            PathBuf::from(ref_)
        } else {
            PathBuf::from(workspace_path).join(ref_)
        };
        let artifact_real = std::fs::canonicalize(&requested).map_err(|e| {
            unreadable_artifact("Conversation artifact cannot be read", errno_of(&e))
        })?;
        // The ref comes from conversation data; the boundary is verified
        // after following symlinks so a share cannot read arbitrary files.
        if !path_inside_workspace(&workspace_real, &artifact_real) {
            return Err(ShareError::new(
                "unsafe_structure",
                "Conversation artifact is outside the workspace",
            ));
        }
        Ok((workspace_real, artifact_real))
    }

    fn stat_path(artifact_real: &Path) -> Result<ArtifactStat, ShareError> {
        let meta = std::fs::metadata(artifact_real).map_err(|e| {
            unreadable_artifact("Conversation artifact source is not a file", errno_of(&e))
        })?;
        if !meta.is_file() {
            return Err(unreadable_artifact(
                "Conversation artifact source is not a file",
                "ENOTDIR",
            ));
        }
        let mtime_ms = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs_f64() * 1000.0);
        Ok(ArtifactStat {
            canonical_path: artifact_real.to_string_lossy().into_owned(),
            size: meta.len(),
            mtime_ms,
        })
    }
}

impl ArtifactSource for LocalArtifactSource {
    fn stat(&self, workspace_path: &str, ref_: &str) -> Result<ArtifactStat, ShareError> {
        let (_, artifact_real) = Self::resolve(workspace_path, ref_)?;
        Self::stat_path(&artifact_real)
    }

    fn read(
        &self,
        workspace_path: &str,
        ref_: &str,
        max_bytes: u64,
    ) -> Result<MaterializedArtifact, ShareError> {
        if max_bytes == 0 {
            return Err(ShareError::new(
                "invalid_contract",
                "Conversation artifact byte limit is invalid",
            ));
        }
        let (_, artifact_real) = Self::resolve(workspace_path, ref_)?;
        let before = Self::stat_path(&artifact_real)?;
        if before.size > max_bytes {
            return Err(ShareError::new(
                "limit_exceeded",
                "Conversation artifact exceeds the byte limit",
            ));
        }
        // Read at most stat_size + 1 bytes: growth between stat and read is
        // detected without allocating the capability ceiling for small files.
        let bytes = match std::fs::File::open(&artifact_real) {
            Ok(mut f) => {
                use std::io::Read;
                let mut buf = Vec::with_capacity((before.size + 1) as usize);
                match f.by_ref().take(max_bytes + 1).read_to_end(&mut buf) {
                    Ok(_) => buf,
                    Err(e) => {
                        return Err(unreadable_artifact(
                            "Conversation artifact cannot be read",
                            errno_of(&e),
                        ))
                    }
                }
            }
            Err(e) => {
                return Err(unreadable_artifact(
                    "Conversation artifact cannot be read",
                    errno_of(&e),
                ))
            }
        };
        if bytes.len() as u64 > max_bytes {
            return Err(ShareError::new(
                "limit_exceeded",
                "Conversation artifact exceeds the byte limit",
            ));
        }
        let after = Self::stat_path(&artifact_real)?;
        if after.size != before.size
            || (before.mtime_ms.is_some() && after.mtime_ms != before.mtime_ms)
        {
            return Err(ShareError::invalid_conversation(
                "Conversation artifact changed during staging",
            ));
        }
        Ok(MaterializedArtifact {
            bytes,
            canonical_path: before.canonical_path,
        })
    }
}

// ── discovery ──

#[derive(Debug, Clone)]
pub struct MaterializedShareArtifact {
    pub source_ref: String,
    pub canonical_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct DiscoveredShareArtifact {
    pub source_ref: String,
    pub canonical_path: String,
    pub bytes: Vec<u8>,
    pub row: ArtifactRow,
}

pub struct ArtifactSnapshot {
    pub rows: Vec<ConversationRow>,
    pub bytes_by_source_ref: HashMap<String, Vec<u8>>,
    pub additional_artifacts: Vec<PublicArtifact>,
    pub issues: Vec<FailureIssue>,
    /// Non-blocking: skipped preview artifacts; the publish continues.
    pub warnings: Vec<FailureIssue>,
}

#[derive(Debug, Clone)]
pub struct PreviewPreflightSnapshot {
    pub revision: u64,
    pub log_epoch: String,
    pub capabilities_fingerprint: String,
    pub candidate_fingerprint: String,
    pub visible_source_refs: Vec<String>,
}

/// JSON.stringify over the stable candidate fields (array order preserved).
pub fn preview_candidate_fingerprint(candidates: &[PreviewArtifactCandidate]) -> String {
    let items: Vec<serde_json::Value> = candidates
        .iter()
        .map(|c| {
            serde_json::json!({
                "sourceRef": c.source_ref,
                "displayName": c.display_name,
                "previewKind": c.preview_kind,
                "artifactType": c.artifact_type,
                "mimeType": c.mime_type,
                "productTurnId": c.product_turn_id,
                "requiresFileChanges": c.requires_file_changes,
            })
        })
        .collect();
    serde_json::Value::Array(items).to_string()
}

fn discovery_error(message: &str) -> ShareError {
    ShareError::invalid_conversation(message)
}

fn file_name_of(path: &str) -> String {
    path.replace('\\', "/")
        .rsplit('/')
        .next()
        .unwrap_or(path)
        .to_string()
}

fn extension_of(path: &str) -> Option<String> {
    let name = file_name_of(path);
    let dot = name.rfind('.')?;
    if dot > 0 && dot < name.len() - 1 {
        Some(name[dot + 1..].to_lowercase())
    } else {
        None
    }
}

fn match_allowed_artifact(
    capabilities: &super::preview::Capabilities,
    candidate: &PreviewArtifactCandidate,
) -> Option<(String, String)> {
    // Video/audio are preview-card candidates only; the artifact manifest has
    // no media type, so a server capability entry must not re-admit them.
    if candidate.preview_kind == "video" || candidate.preview_kind == "audio" {
        return None;
    }
    let extension = extension_of(&candidate.source_ref)?;
    let allowed = capabilities.allowed_artifacts.iter().find(|a| {
        a.extensions
            .iter()
            .any(|e| e.trim_start_matches('.').to_lowercase() == extension)
            && a.mime_types
                .iter()
                .any(|m| m.to_lowercase() == candidate.mime_type)
    })?;
    Some((allowed.type_.clone(), candidate.mime_type.to_string()))
}

fn allowed_artifacts_issues(
    capabilities: &super::preview::Capabilities,
) -> Vec<AllowedArtifactIssue> {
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

fn allowed_formats(capabilities: &super::preview::Capabilities) -> Vec<String> {
    capabilities
        .allowed_artifacts
        .iter()
        .flat_map(|a| {
            a.extensions.iter().map(move |e| {
                format!(
                    "{} (.{})",
                    a.type_.to_uppercase(),
                    e.trim_start_matches('.')
                )
            })
        })
        .collect()
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    hex_lower(&h.finalize())
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

/// Rows registered when a tool finished; the current bytes must still match
/// the recorded descriptor or the manifest would describe an old file while
/// the upload carries the new one.
pub fn materialize_registered_artifacts(
    artifact_source: &dyn ArtifactSource,
    workspace_path: &str,
    max_artifact_bytes: u64,
    artifacts: &[PublicArtifact],
    inline_bytes_by_source_ref: Option<&HashMap<String, Vec<u8>>>,
) -> Result<Vec<MaterializedShareArtifact>, ShareError> {
    let mut out = vec![];
    for artifact in artifacts {
        let inline = inline_bytes_by_source_ref.and_then(|m| m.get(&artifact.source_ref));
        let (bytes, canonical_path) = match inline {
            Some(b) => (b.clone(), artifact.source_ref.clone()),
            None => {
                let m = artifact_source.read(
                    workspace_path,
                    &artifact.source_ref,
                    max_artifact_bytes,
                )?;
                (m.bytes, m.canonical_path)
            }
        };
        let sha256 = sha256_hex(&bytes);
        if bytes.len() as f64 != artifact.descriptor.size_bytes
            || sha256 != artifact.descriptor.sha256
        {
            return Err(discovery_error(
                "Conversation artifact changed after it was registered",
            ));
        }
        out.push(MaterializedShareArtifact {
            source_ref: artifact.source_ref.clone(),
            canonical_path,
            bytes,
        });
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
pub fn discover_preview_artifacts(
    bridge: &dyn ConversationRowsBridge,
    artifact_source: &dyn ArtifactSource,
    session_id: &str,
    workspace_path: &str,
    selected_rows: &[ConversationRow],
    capabilities: &super::preview::Capabilities,
    revision: u64,
    log_epoch: &str,
    existing_canonical_paths: &mut HashSet<String>,
    issues: &mut Vec<FailureIssue>,
    warnings: &mut Vec<FailureIssue>,
    turn_ordinal_by_product_turn_id: Option<&HashMap<String, u64>>,
    preflight_snapshots: Option<&HashMap<String, PreviewPreflightSnapshot>>,
    current_capabilities_fingerprint: Option<&str>,
) -> Result<Vec<DiscoveredShareArtifact>, ShareError> {
    let _ = issues;
    let mut headers: HashMap<String, &super::rows::TurnHeaderRow> = HashMap::new();
    for row in selected_rows {
        if let ConversationRow::TurnHeader(h) = row {
            if h.base.product_turn_id.is_some()
                && (h.state == "completedSuccess" || h.state == "completedInterrupted")
            {
                headers.insert(h.base.product_turn_id.clone().unwrap(), h);
            }
        }
    }
    let mut ordinals: HashMap<String, u64> = turn_ordinal_by_product_turn_id
        .cloned()
        .unwrap_or_default();
    for row in selected_rows {
        if let ConversationRow::TurnHeader(h) = row {
            if let Some(id) = &h.base.product_turn_id {
                if !ordinals.contains_key(id) {
                    let next = ordinals.len() as u64 + 1;
                    ordinals.insert(id.clone(), next);
                }
            }
        }
    }
    let mut texts: HashMap<String, Vec<String>> = HashMap::new();
    for row in selected_rows {
        if let ConversationRow::AssistantText(r) = row {
            if r.base.product_turn_id.is_none() || is_workflow_share_fallback_row(row) {
                continue;
            }
            texts.entry(r.base.product_turn_id.clone().unwrap())
                .or_default()
                .push(r.text.clone());
        }
    }
    let mut discovered: Vec<DiscoveredShareArtifact> = vec![];
    let max_source_row_id = selected_rows.iter().fold(0.0_f64, |m, r| {
        let id = match r {
            ConversationRow::TurnHeader(x) => x.base.row_id,
            ConversationRow::UserInput(x) => x.base.row_id,
            ConversationRow::AssistantText(x) => x.base.row_id,
            ConversationRow::Reasoning(x) => x.base.row_id,
            ConversationRow::ToolCall(x) => x.base.row_id,
            ConversationRow::Artifact(x) => x.base.row_id,
            ConversationRow::Subagent(x) => x.base.row_id,
            ConversationRow::HookInvocation(x) => x.base.row_id,
            ConversationRow::TimelineMarker(x) => x.base.row_id,
        };
        m.max(id)
    });

    for (product_turn_id, text_parts) in &texts {
        let Some(header) = headers.get(product_turn_id) else {
            continue;
        };
        let assistant_text = text_parts.join("\n\n");
        let references = extract_preview_file_references(&assistant_text, workspace_path);
        let needs_file_changes = references
            .iter()
            .any(|r| r.kind == "markdown" || r.kind == "html");
        let header_fc_state = header
            .file_changes
            .as_ref()
            .and_then(|v| v.get("state"))
            .and_then(|s| s.as_str());
        let mut file_changes: Option<Vec<PreviewFileChange>> = None;
        if needs_file_changes && header_fc_state != Some("reverted") {
            let (Some(entity_id), Some(ptid)) =
                (header.base.entity_id.clone(), header.base.product_turn_id.clone())
            else {
                return Err(discovery_error(
                    "Conversation file changes are missing a stable turn identity",
                ));
            };
            let _ = ptid;
            let result = bridge
                .file_changes(&FileChangesParams {
                    session_id: session_id.to_string(),
                    target: RowTarget {
                        row_id: header.base.row_id as u64,
                        entity_id,
                    },
                    base_revision: revision,
                    base_log_epoch: log_epoch.to_string(),
                })
                .map_err(|e| {
                    // rowsRange and fileChanges are two read-only RPCs; if the
                    // projection advanced between them, publishing would mix
                    // revisions. A stale watermark must fail before prepare.
                    if e.message.contains("proto.staleRevision")
                        || e.message.contains("proto.staleLogEpoch")
                        || e.code == "proto.staleRevision"
                        || e.code == "proto.staleLogEpoch"
                    {
                        discovery_error("Conversation changed while preparing share")
                    } else {
                        e
                    }
                })?;
            file_changes = Some(
                result
                    .items
                    .iter()
                    .map(|item| PreviewFileChange {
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

        let candidates = build_preview_artifact_candidates_from_references(
            &references,
            product_turn_id,
            workspace_path,
            file_changes.as_deref(),
            true,
        );
        let preflight = preflight_snapshots.and_then(|m| m.get(product_turn_id));
        let preflight_matches = preflight
            .map(|p| {
                p.revision == revision
                    && p.log_epoch == log_epoch
                    && Some(p.capabilities_fingerprint.as_str())
                        == current_capabilities_fingerprint
                    && p.candidate_fingerprint == preview_candidate_fingerprint(&candidates)
            })
            .unwrap_or(false);
        let candidates_for_publish: Vec<&PreviewArtifactCandidate> = if preflight_matches {
            let p = preflight.unwrap();
            candidates
                .iter()
                .filter(|c| p.visible_source_refs.contains(&c.source_ref))
                .collect()
        } else {
            candidates.iter().collect()
        };
        let mut visible_candidates: Vec<&PreviewArtifactCandidate> = vec![];
        let mut preview_canonical_paths: HashSet<String> = HashSet::new();
        let mut fallback_read_cache: HashMap<String, MaterializedArtifact> = HashMap::new();
        for candidate in candidates_for_publish {
            // Match the UI cards: stat decides whether the card still exists,
            // capability matching comes after. A stat failure at publish time
            // becomes a warning, never a silent drop.
            let stat_result = artifact_source
                .stat(workspace_path, &candidate.source_ref);
            match stat_result {
                Ok(stat) => {
                    if !preview_canonical_paths.insert(stat.canonical_path) {
                        continue;
                    }
                }
                Err(e) => {
                    if e.reason_code.as_deref() == Some("artifact_read_failed") {
                        let mut issue = FailureIssue::new("artifact_read_failed", "artifact");
                        issue.row_id = Some(header.base.row_id);
                        issue.turn_ordinal = ordinals.get(product_turn_id).copied();
                        issue.artifact_display_name = Some(candidate.display_name.clone());
                        issue.artifact_type = Some(candidate.artifact_type.to_string());
                        issue.extension = candidate
                            .display_name
                            .rsplit('.')
                            .next()
                            .map(|s| s.to_lowercase());
                        issue.mime_type = Some(candidate.mime_type.to_string());
                        issue.availability = Some(
                            if e.errno.as_deref() == Some("ENOENT") {
                                "not_found"
                            } else {
                                "unknown"
                            }
                            .to_string(),
                        );
                        warnings.push(issue);
                        continue;
                    }
                    return Err(e);
                }
            }
            if visible_candidates.len() < PREVIEW_CARD_VISIBLE_LIMIT {
                visible_candidates.push(candidate);
            }
        }

        for candidate in visible_candidates {
            let Some((artifact_type, mime_type)) =
                match_allowed_artifact(capabilities, candidate)
            else {
                // An unsupported type skips just this candidate; preflight and
                // publish share the structured warning.
                let mut issue = FailureIssue::new("artifact_type_not_allowed", "artifact");
                issue.row_id = Some(header.base.row_id);
                issue.turn_ordinal = ordinals.get(product_turn_id).copied();
                issue.artifact_display_name = Some(candidate.display_name.clone());
                issue.artifact_type = Some(candidate.artifact_type.to_string());
                issue.extension = candidate
                    .display_name
                    .rsplit('.')
                    .next()
                    .map(|s| s.to_lowercase());
                issue.mime_type = Some(candidate.mime_type.to_string());
                issue.allowed_formats = Some(allowed_formats(capabilities));
                issue.allowed_artifacts = Some(allowed_artifacts_issues(capabilities));
                warnings.push(issue);
                continue;
            };
            // Stat passed but read can still fail: the file may have been
            // deleted or changed between selection and publish.
            let materialized = match fallback_read_cache.get(&candidate.source_ref) {
                Some(m) => m.clone(),
                None => match artifact_source.read(
                    workspace_path,
                    &candidate.source_ref,
                    capabilities.max_artifact_bytes,
                ) {
                    Ok(m) => m,
                    Err(e) => {
                        if e.reason_code.as_deref() != Some("artifact_read_failed") {
                            // limit_exceeded / unsafe_structure still block:
                            // those are real constraints the user must fix.
                            return Err(e);
                        }
                        let mut issue = FailureIssue::new("artifact_read_failed", "artifact");
                        issue.row_id = Some(header.base.row_id);
                        issue.turn_ordinal = ordinals.get(product_turn_id).copied();
                        issue.artifact_display_name = Some(candidate.display_name.clone());
                        issue.artifact_type = Some(candidate.artifact_type.to_string());
                        issue.extension = candidate
                            .display_name
                            .rsplit('.')
                            .next()
                            .map(|s| s.to_lowercase());
                        issue.mime_type = Some(candidate.mime_type.to_string());
                        issue.availability = Some(
                            if e.errno.as_deref() == Some("ENOENT") {
                                "not_found"
                            } else {
                                "unknown"
                            }
                            .to_string(),
                        );
                        warnings.push(issue);
                        continue;
                    }
                },
            };
            if !existing_canonical_paths.insert(materialized.canonical_path.clone()) {
                continue;
            }
            let local_key = format!("preview:{}:{}", product_turn_id, candidate.source_ref);
            discovered.push(DiscoveredShareArtifact {
                source_ref: candidate.source_ref.clone(),
                canonical_path: materialized.canonical_path.clone(),
                row: ArtifactRow {
                    base: RowBase {
                        row_id: max_source_row_id + discovered.len() as f64 + 1.0,
                        turn_id: header.base.turn_id.clone(),
                        entity_id: None,
                        product_turn_id: header.base.product_turn_id.clone(),
                        visibility: None,
                        created_at: header.ended_at.unwrap_or(header.base.created_at),
                        created_at_seq: header.base.created_at_seq,
                        actions: None,
                    },
                    artifact_version_id: local_key.clone(),
                    logical_artifact_key: local_key,
                    display_name: candidate.display_name.clone(),
                    artifact_type,
                    mime_type,
                    size_bytes: materialized.bytes.len() as f64,
                    sha256: sha256_hex(&materialized.bytes),
                    ref_: candidate.source_ref.clone(),
                    state: "current".to_string(),
                },
                bytes: materialized.bytes,
            });
        }
    }
    Ok(discovered)
}

fn read_input_attachment(
    bridge: &dyn ConversationRowsBridge,
    session_id: &str,
    row: &UserInputRow,
    attachment_index: u64,
    max_bytes: u64,
) -> Result<(Vec<u8>, String), ShareError> {
    let attachments = row.attachments.as_deref().unwrap_or(&[]);
    let attachment = attachments.get(attachment_index as usize);
    let (Some(attachment), Some(entity_id)) = (attachment, row.base.entity_id.clone()) else {
        return Err(ShareError::invalid_conversation(
            "Conversation input attachment is missing a stable row identity",
        ));
    };
    let mut chunks: Vec<Vec<u8>> = vec![];
    let mut offset: u64 = 0;
    let mut total_bytes: Option<u64> = None;
    let mut media_type = attachment.mime.clone();
    loop {
        let result = bridge.attachment_read(&AttachmentReadParams {
            session_id: session_id.to_string(),
            ref_: attachment.ref_.clone(),
            target: RowTarget {
                row_id: row.base.row_id as u64,
                entity_id: entity_id.clone(),
            },
            attachment_index,
            offset,
            limit: ATTACHMENT_CHUNK_MAX_BYTES.min(max_bytes),
        })?;
        use base64::Engine;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(&result.data_base64)
            .map_err(|_| {
                ShareError::invalid_conversation(
                    "Conversation input attachment returned invalid bytes",
                )
            })?;
        if total_bytes.is_none() {
            total_bytes = Some(result.total_bytes);
        }
        if !result.media_type.is_empty() {
            media_type = result.media_type.clone();
        }
        if total_bytes.unwrap_or(0) > max_bytes
            || (bytes.is_empty() && result.next_offset.is_some())
        {
            return Err(ShareError::new(
                "limit_exceeded",
                "Conversation input attachment exceeds the byte limit",
            ));
        }
        offset += bytes.len() as u64;
        chunks.push(bytes);
        match result.next_offset {
            None => break,
            Some(next) => {
                if next != offset || next > total_bytes.unwrap_or(0) {
                    return Err(ShareError::invalid_conversation(
                        "Conversation input attachment returned invalid read progress",
                    ));
                }
            }
        }
    }
    let mut output = Vec::with_capacity(offset as usize);
    for chunk in chunks {
        output.extend_from_slice(&chunk);
    }
    let declared = attachments[attachment_index as usize].bytes;
    if total_bytes.unwrap_or(0) != output.len() as u64
        || (declared > 0.0 && declared != output.len() as f64)
    {
        return Err(ShareError::invalid_conversation(
            "Conversation input attachment changed before sharing",
        ));
    }
    if output.is_empty() {
        return Err(ShareError::invalid_conversation(
            "Conversation input attachment is empty",
        ));
    }
    Ok((output, media_type))
}

#[derive(Debug)]
pub struct InputAttachmentStage {
    pub rows: Vec<ConversationRow>,
    pub artifacts: Vec<PublicArtifact>,
    pub bytes_by_source_ref: HashMap<String, Vec<u8>>,
}

pub fn discover_input_attachments(
    bridge: &dyn ConversationRowsBridge,
    session_id: &str,
    selected_rows: &[ConversationRow],
    capabilities: &super::preview::Capabilities,
    warnings: &mut Vec<FailureIssue>,
    turn_ordinal_by_product_turn_id: Option<&HashMap<String, u64>>,
) -> Result<InputAttachmentStage, ShareError> {
    let mut rows: Vec<ConversationRow> = selected_rows.to_vec();
    let mut artifacts: Vec<PublicArtifact> = vec![];
    let mut bytes_by_source_ref: HashMap<String, Vec<u8>> = HashMap::new();
    let mut artifact_index: u64 = 0;
    for row in rows.iter_mut() {
        let ConversationRow::UserInput(user_row) = row else {
            continue;
        };
        if user_row.attachments.as_deref().unwrap_or(&[]).is_empty() {
            continue;
        }
        let attachment_count = user_row.attachments.as_deref().unwrap_or(&[]).len();
        let mut next_attachments = vec![];
        for attachment_index in 0..attachment_count {
            let attachment = user_row.attachments.as_deref().unwrap()[attachment_index].clone();
            let extension =
                extension_of(&attachment.file_name).unwrap_or_else(|| "txt".to_string());
            let mime_type = attachment
                .mime
                .split(';')
                .next()
                .map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "text/plain".to_string());
            let allowed = capabilities.allowed_artifacts.iter().find(|c| {
                c.extensions
                    .iter()
                    .any(|v| v.trim_start_matches('.').to_lowercase() == extension)
                    && c.mime_types.iter().any(|v| v.to_lowercase() == mime_type)
            });
            let turn_ordinal = user_row
                .base
                .product_turn_id
                .as_ref()
                .and_then(|id| turn_ordinal_by_product_turn_id.and_then(|m| m.get(id)).copied());
            let Some(allowed) = allowed else {
                let mut issue = FailureIssue::new("artifact_type_not_allowed", "artifact");
                issue.row_id = Some(user_row.base.row_id);
                issue.turn_ordinal = turn_ordinal;
                issue.artifact_display_name = Some(attachment.file_name.clone());
                issue.artifact_type = Some(if extension == "txt" {
                    "text".to_string()
                } else {
                    extension.clone()
                });
                issue.extension = Some(extension.clone());
                issue.mime_type = Some(mime_type.clone());
                issue.allowed_artifacts = Some(allowed_artifacts_issues(capabilities));
                warnings.push(issue);
                continue;
            };
            let allowed_type = allowed.type_.clone();
            match read_input_attachment(
                bridge,
                session_id,
                user_row,
                attachment_index as u64,
                capabilities.max_artifact_bytes,
            ) {
                Ok((bytes, _media_type)) => {
                    let source_ref = format!("input:{}:{}", user_row.base.row_id, attachment_index);
                    artifact_index += 1;
                    let artifact_id = format!("share-input-artifact-{artifact_index}");
                    let ref_ = format!("zcode-artifact://share/{artifact_id}");
                    let sha256 = sha256_hex(&bytes);
                    artifacts.push(PublicArtifact {
                        source_ref: source_ref.clone(),
                        descriptor: ArtifactDescriptor {
                            artifact_id: artifact_id.clone(),
                            logical_artifact_key: format!("share-input-key-{artifact_index}"),
                            producer_product_turn_id: user_row
                                .base
                                .product_turn_id
                                .clone()
                                .unwrap_or_else(|| user_row.base.turn_id.clone()),
                            artifact_version: 1,
                            state: "current".to_string(),
                            ref_: ref_.clone(),
                            artifact_type: allowed_type.clone(),
                            display_name: attachment.file_name.clone(),
                            extension: extension.clone(),
                            mime_type: mime_type.clone(),
                            size_bytes: bytes.len() as f64,
                            sha256,
                        },
                    });
                    let mut next = attachment.clone();
                    next.ref_ = ref_.clone();
                    next.preview_ref = Some(ref_);
                    next.bytes = bytes.len() as f64;
                    bytes_by_source_ref.insert(source_ref, bytes);
                    next_attachments.push(next);
                }
                Err(e) => {
                    let fault = e.code.as_str();
                    if fault == attachment_faults::SHARE_READ_NOT_AUTHORIZED
                        || fault == attachment_faults::SHARE_READ_CONNECTION_UNTRUSTED
                    {
                        return Err(ShareError::new(
                            "artifact_protocol_not_ready",
                            "Conversation input attachment is not authorized",
                        )
                        .with_reason_code("artifact_protocol_not_ready"));
                    }
                    if fault == attachment_faults::PREVIEW_TOO_LARGE
                        || fault == attachment_faults::SHARE_STAT_TOO_LARGE
                    {
                        // Over-limit is a hard block: downgrading to an
                        // "unavailable" warning would silently publish
                        // without the attachment.
                        let mut issue = FailureIssue::new("artifact_size_limit", "artifact");
                        issue.row_id = Some(user_row.base.row_id);
                        issue.turn_ordinal = turn_ordinal;
                        issue.product_turn_id = user_row.base.product_turn_id.clone();
                        issue.artifact_display_name = Some(attachment.file_name.clone());
                        issue.artifact_type = Some(allowed_type.clone());
                        issue.extension = Some(extension.clone());
                        issue.mime_type = Some(mime_type.clone());
                        issue.limit = Some(capabilities.max_artifact_bytes as f64);
                        return Err(ShareError::new(
                            "limit_exceeded",
                            "Conversation input attachment exceeds the artifact size limit",
                        )
                        .with_reason_code("artifact_size_limit")
                        .with_issues(vec![issue]));
                    }
                    let mut issue =
                        FailureIssue::new("input_attachment_unavailable", "artifact");
                    issue.row_id = Some(user_row.base.row_id);
                    issue.turn_ordinal = turn_ordinal;
                    issue.product_turn_id = user_row.base.product_turn_id.clone();
                    issue.artifact_display_name = Some(attachment.file_name.clone());
                    issue.artifact_type = Some(allowed_type.clone());
                    issue.extension = Some(extension.clone());
                    issue.mime_type = Some(mime_type.clone());
                    issue.availability = Some(
                        if fault == attachment_faults::SHARE_STAT_NOT_FOUND
                            || fault == attachment_faults::STAT_NOT_FILE
                            || e.errno.as_deref() == Some("ENOENT")
                        {
                            "not_found"
                        } else {
                            "unknown"
                        }
                        .to_string(),
                    );
                    warnings.push(issue);
                }
            }
        }
        if next_attachments.is_empty() {
            user_row.attachments = None;
        } else {
            user_row.attachments = Some(next_attachments);
        }
    }
    Ok(InputAttachmentStage {
        rows,
        artifacts,
        bytes_by_source_ref,
    })
}

pub fn insert_discovered_artifacts(
    selected_rows: &[ConversationRow],
    artifacts: &[DiscoveredShareArtifact],
) -> Vec<ConversationRow> {
    if artifacts.is_empty() {
        return selected_rows.to_vec();
    }
    let mut by_turn: HashMap<String, Vec<&ArtifactRow>> = HashMap::new();
    for artifact in artifacts {
        let key = artifact
            .row
            .base
            .product_turn_id
            .clone()
            .unwrap_or_default();
        by_turn.entry(key).or_default().push(&artifact.row);
    }
    let mut last_index: HashMap<String, usize> = HashMap::new();
    for (index, row) in selected_rows.iter().enumerate() {
        if let Some(id) = row_product_turn_id(row) {
            last_index.insert(id.to_string(), index);
        }
    }
    let mut out = vec![];
    for (index, row) in selected_rows.iter().enumerate() {
        out.push(row.clone());
        if let Some(id) = row_product_turn_id(row) {
            if last_index.get(id) == Some(&index) {
                if let Some(extra) = by_turn.get(id) {
                    for artifact_row in extra {
                        out.push(ConversationRow::Artifact((*artifact_row).clone()));
                    }
                }
            }
        }
    }
    out
}

fn row_product_turn_id(row: &ConversationRow) -> Option<&str> {
    let base = match row {
        ConversationRow::TurnHeader(x) => &x.base,
        ConversationRow::UserInput(x) => &x.base,
        ConversationRow::AssistantText(x) => &x.base,
        ConversationRow::Reasoning(x) => &x.base,
        ConversationRow::ToolCall(x) => &x.base,
        ConversationRow::Artifact(x) => &x.base,
        ConversationRow::Subagent(x) => &x.base,
        ConversationRow::HookInvocation(x) => &x.base,
        ConversationRow::TimelineMarker(x) => &x.base,
    };
    base.product_turn_id.as_deref()
}

pub struct BuildSnapshotOptions<'a> {
    pub session_id: &'a str,
    pub workspace_path: &'a str,
    pub selected_rows: &'a [ConversationRow],
    pub registered_artifacts: &'a [PublicArtifact],
    pub inline_bytes_by_source_ref: Option<&'a HashMap<String, Vec<u8>>>,
    pub capabilities: &'a super::preview::Capabilities,
    pub revision: u64,
    pub log_epoch: &'a str,
    pub turn_ordinal_by_product_turn_id: Option<&'a HashMap<String, u64>>,
    pub preflight_snapshots: Option<&'a HashMap<String, PreviewPreflightSnapshot>>,
    pub current_capabilities_fingerprint: Option<&'a str>,
}

pub fn build_artifact_snapshot(
    bridge: &dyn ConversationRowsBridge,
    artifact_source: &dyn ArtifactSource,
    options: &BuildSnapshotOptions,
) -> Result<ArtifactSnapshot, ShareError> {
    let mut issues: Vec<FailureIssue> = vec![];
    let mut warnings: Vec<FailureIssue> = vec![];
    let input_stage = discover_input_attachments(
        bridge,
        options.session_id,
        options.selected_rows,
        options.capabilities,
        &mut warnings,
        options.turn_ordinal_by_product_turn_id,
    )?;
    let selected_rows = input_stage.rows;
    let registered = materialize_registered_artifacts(
        artifact_source,
        options.workspace_path,
        options.capabilities.max_artifact_bytes,
        options.registered_artifacts,
        options.inline_bytes_by_source_ref,
    )?;
    let mut existing: HashSet<String> = registered
        .iter()
        .map(|a| a.canonical_path.clone())
        .collect();
    let discovered = discover_preview_artifacts(
        bridge,
        artifact_source,
        options.session_id,
        options.workspace_path,
        &selected_rows,
        options.capabilities,
        options.revision,
        options.log_epoch,
        &mut existing,
        &mut issues,
        &mut warnings,
        options.turn_ordinal_by_product_turn_id,
        options.preflight_snapshots,
        options.current_capabilities_fingerprint,
    )?;
    let mut bytes_by_source_ref: HashMap<String, Vec<u8>> = HashMap::new();
    for artifact in registered.iter() {
        bytes_by_source_ref.insert(artifact.source_ref.clone(), artifact.bytes.clone());
    }
    for artifact in &discovered {
        bytes_by_source_ref.insert(artifact.source_ref.clone(), artifact.bytes.clone());
    }
    for (source_ref, bytes) in input_stage.bytes_by_source_ref {
        bytes_by_source_ref.insert(source_ref, bytes);
    }
    Ok(ArtifactSnapshot {
        rows: insert_discovered_artifacts(&selected_rows, &discovered),
        bytes_by_source_ref,
        additional_artifacts: input_stage.artifacts,
        issues,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation_share::bridge::{
        AttachmentReadResult, AttachmentStatParams, AttachmentStatResult, FileChangesResult,
        RowsRangeParams, RowsRangeResult, WorkflowRunArtifactDataParams,
        WorkflowRunArtifactDataResult, WorkflowRunArtifactReadParams,
        WorkflowRunArtifactReadResult, WorkflowRunArtifactsParams, WorkflowRunArtifactsResult,
        WorkflowRunEventsParams, WorkflowRunEventsResult, WorkflowRunsParams, WorkflowRunsResult,
    };
    use crate::conversation_share::preview::{AllowedArtifact, Capabilities};
    use crate::conversation_share::rows::{AttachmentRef, UserInputRow};
    use std::sync::Mutex;

    fn capabilities() -> Capabilities {
        Capabilities {
            schema_version: 1,
            access_modes: vec!["private".into()],
            allowed_artifacts: vec![
                AllowedArtifact {
                    type_: "pdf".into(),
                    extensions: vec![".pdf".into()],
                    mime_types: vec!["application/pdf".into()],
                },
                AllowedArtifact {
                    type_: "md".into(),
                    extensions: vec![".md".into()],
                    mime_types: vec!["text/markdown".into()],
                },
            ],
            ttl_ms: 86_400_000,
            max_rows: 10_000,
            max_payload_bytes: 10_000_000,
            max_artifact_count: 20,
            max_artifact_bytes: 5_000_000,
            max_total_artifact_bytes: 50_000_000,
            content_block_versions: None,
        }
    }

    struct StubBridge {
        attachment_chunks: Mutex<Vec<Vec<u8>>>,
    }

    impl ConversationRowsBridge for StubBridge {
        fn rows_range(&self, _: &RowsRangeParams) -> Result<RowsRangeResult, ShareError> {
            unimplemented!()
        }
        fn file_changes(&self, _: &FileChangesParams) -> Result<FileChangesResult, ShareError> {
            unimplemented!()
        }
        fn attachment_read(
            &self,
            params: &AttachmentReadParams,
        ) -> Result<AttachmentReadResult, ShareError> {
            let chunks = self.attachment_chunks.lock().unwrap();
            let all: Vec<u8> = chunks.concat();
            let start = params.offset as usize;
            let end = (start + params.limit as usize).min(all.len());
            let slice = &all[start.min(all.len())..end];
            use base64::Engine;
            let next = if end < all.len() { Some(end as u64) } else { None };
            Ok(AttachmentReadResult {
                data_base64: base64::engine::general_purpose::STANDARD.encode(slice),
                media_type: "application/pdf".into(),
                total_bytes: all.len() as u64,
                next_offset: next,
            })
        }
        fn attachment_stat(
            &self,
            _: &AttachmentStatParams,
        ) -> Result<AttachmentStatResult, ShareError> {
            unimplemented!()
        }
        fn workflow_runs(&self, _: &WorkflowRunsParams) -> Result<WorkflowRunsResult, ShareError> {
            unimplemented!()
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

    fn user_row_with_attachment(bytes: f64) -> UserInputRow {
        UserInputRow {
            base: RowBase {
                row_id: 7.0,
                turn_id: "t1".into(),
                entity_id: Some("e1".into()),
                product_turn_id: Some("pt1".into()),
                visibility: None,
                created_at: 1.0,
                created_at_seq: 1.0,
                actions: None,
            },
            input_origin: None,
            bot_group_source: None,
            conversation_quotes: None,
            text: "hi".into(),
            epilogue_start: None,
            origin: "user".into(),
            origin_meta: None,
            workflow_launch: None,
            guided: None,
            source_command_id: None,
            root_source_command_id: None,
            client_id: None,
            highspeed: None,
            attachments: Some(vec![AttachmentRef {
                ref_: "att-ref".into(),
                file_name: "doc.pdf".into(),
                mime: "application/pdf".into(),
                bytes,
                source_kind: None,
                message_count: None,
                preview_ref: None,
            }]),
            source: None,
        }
    }

    #[test]
    fn input_attachment_stages_chunked_reads() {
        let pattern = 0x0102030405060708u64.to_be_bytes();
        let big: Vec<u8> = pattern
            .iter()
            .cycle()
            .take((ATTACHMENT_CHUNK_MAX_BYTES + 100) as usize)
            .copied()
            .collect();
        let half = ATTACHMENT_CHUNK_MAX_BYTES as usize;
        let bridge = StubBridge {
            attachment_chunks: Mutex::new(vec![big[..half].to_vec(), big[half..].to_vec()]),
        };
        let rows = vec![ConversationRow::UserInput(user_row_with_attachment(
            big.len() as f64,
        ))];
        let mut warnings = vec![];
        let stage = discover_input_attachments(
            &bridge,
            "s1",
            &rows,
            &capabilities(),
            &mut warnings,
            None,
        )
        .unwrap();
        assert!(warnings.is_empty());
        assert_eq!(stage.artifacts.len(), 1);
        let descriptor = &stage.artifacts[0].descriptor;
        assert_eq!(descriptor.sha256, sha256_hex(&big));
        assert_eq!(descriptor.size_bytes, big.len() as f64);
        assert_eq!(descriptor.ref_, "zcode-artifact://share/share-input-artifact-1");
        assert_eq!(
            stage.bytes_by_source_ref.get("input:7:0").map(|b| b.len()),
            Some(big.len())
        );
        // The row's attachment ref is rewritten to the share artifact.
        let ConversationRow::UserInput(row) = &stage.rows[0] else {
            panic!()
        };
        let att = &row.attachments.as_ref().unwrap()[0];
        assert_eq!(att.ref_, descriptor.ref_);
        assert_eq!(att.preview_ref.as_deref(), Some(descriptor.ref_.as_str()));
    }

    #[test]
    fn input_attachment_type_not_allowed_warns_and_strips() {
        let bridge = StubBridge {
            attachment_chunks: Mutex::new(vec![b"x".to_vec()]),
        };
        let mut row = user_row_with_attachment(1.0);
        row.attachments.as_mut().unwrap()[0].file_name = "doc.exe".into();
        row.attachments.as_mut().unwrap()[0].mime = "application/x-msdownload".into();
        let rows = vec![ConversationRow::UserInput(row)];
        let mut warnings = vec![];
        let stage = discover_input_attachments(
            &bridge,
            "s1",
            &rows,
            &capabilities(),
            &mut warnings,
            None,
        )
        .unwrap();
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].code, "artifact_type_not_allowed");
        assert!(stage.artifacts.is_empty());
        let ConversationRow::UserInput(row) = &stage.rows[0] else {
            panic!()
        };
        assert!(row.attachments.is_none());
    }

    #[test]
    fn input_attachment_unauthorized_blocks_publish() {
        struct DenyBridge;
        impl ConversationRowsBridge for DenyBridge {
            fn rows_range(&self, _: &RowsRangeParams) -> Result<RowsRangeResult, ShareError> {
                unimplemented!()
            }
            fn file_changes(&self, _: &FileChangesParams) -> Result<FileChangesResult, ShareError> {
                unimplemented!()
            }
            fn attachment_read(
                &self,
                _: &AttachmentReadParams,
            ) -> Result<AttachmentReadResult, ShareError> {
                Err(ShareError::new(attachment_faults::SHARE_READ_NOT_AUTHORIZED, "denied"))
            }
            fn attachment_stat(
                &self,
                _: &AttachmentStatParams,
            ) -> Result<AttachmentStatResult, ShareError> {
                unimplemented!()
            }
            fn workflow_runs(
                &self,
                _: &WorkflowRunsParams,
            ) -> Result<WorkflowRunsResult, ShareError> {
                unimplemented!()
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
        let rows = vec![ConversationRow::UserInput(user_row_with_attachment(1.0))];
        let mut warnings = vec![];
        let err = discover_input_attachments(
            &DenyBridge,
            "s1",
            &rows,
            &capabilities(),
            &mut warnings,
            None,
        )
        .unwrap_err();
        assert_eq!(err.code, "artifact_protocol_not_ready");
    }

    #[test]
    fn local_source_enforces_workspace_boundary() {
        let dir = tempfile::tempdir().unwrap();
        let ws = dir.path().join("ws");
        std::fs::create_dir(&ws).unwrap();
        std::fs::write(ws.join("a.pdf"), b"pdf-bytes").unwrap();
        std::fs::write(dir.path().join("outside.pdf"), b"outside").unwrap();
        let source = LocalArtifactSource;
        let read = source
            .read(ws.to_str().unwrap(), "a.pdf", 1024)
            .unwrap();
        assert_eq!(read.bytes, b"pdf-bytes");
        // An absolute path outside the workspace is refused after realpath.
        let outside = dir.path().join("outside.pdf");
        let err = source
            .read(ws.to_str().unwrap(), outside.to_str().unwrap(), 1024)
            .unwrap_err();
        assert_eq!(err.code, "unsafe_structure");
        // A symlink escaping the workspace is refused.
        std::os::unix::fs::symlink(dir.path().join("outside.pdf"), ws.join("link.pdf")).unwrap();
        let err = source
            .read(ws.to_str().unwrap(), "link.pdf", 1024)
            .unwrap_err();
        assert_eq!(err.code, "unsafe_structure");
        // URLs are not workspace refs.
        let err = source
            .read(ws.to_str().unwrap(), "https://example.com/a.pdf", 1024)
            .unwrap_err();
        assert_eq!(err.code, "unsafe_structure");
        // Over-limit files fail with limit_exceeded.
        let err = source.read(ws.to_str().unwrap(), "a.pdf", 2).unwrap_err();
        assert_eq!(err.code, "limit_exceeded");
        // Missing files carry the skippable ENOENT marker.
        let err = source
            .read(ws.to_str().unwrap(), "missing.pdf", 1024)
            .unwrap_err();
        assert_eq!(err.reason_code.as_deref(), Some("artifact_read_failed"));
        assert_eq!(err.errno.as_deref(), Some("ENOENT"));
    }

    #[test]
    fn match_allowed_rejects_media_and_unknown() {
        let caps = capabilities();
        let mut candidate = PreviewArtifactCandidate {
            artifact_type: "pdf",
            display_name: "a.pdf".into(),
            mime_type: "application/pdf",
            preview_kind: "pdf",
            product_turn_id: "pt1".into(),
            source_kind: "assistant_preview_card",
            source_ref: "/w/a.pdf".into(),
            requires_file_changes: false,
        };
        assert!(match_allowed_artifact(&caps, &candidate).is_some());
        candidate.preview_kind = "video";
        candidate.mime_type = "video/mp4";
        candidate.source_ref = "/w/a.mp4".into();
        assert!(match_allowed_artifact(&caps, &candidate).is_none());
    }
}
