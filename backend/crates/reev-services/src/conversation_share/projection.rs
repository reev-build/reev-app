//! Public projection (`conversationSharePublicProjection.ts`): local rows ->
//! the shareable V1 projection. Every row kind is rebuilt from an allow-list
//! (no spread of the local row), all identities are re-issued as closed
//! `share-*` ids, and the result is re-validated. Content blocks
//! (workflow drafts / tool presentation) land with the workflow-snapshot
//! layer; this covers rows, selection and the artifact manifest.

use super::formatter::ShareError;
use super::rows::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

const ACTIVE_TOOL_STATUSES: [&str; 3] = ["inputStreaming", "pendingApproval", "running"];

fn err(code: &str, message: &str) -> ShareError {
    ShareError::new(code, message)
}

fn visit_strings(value: &Value, f: &mut dyn FnMut(&str)) {
    match value {
        Value::String(s) => f(s),
        Value::Array(items) => {
            for v in items {
                visit_strings(v, f);
            }
        }
        Value::Object(map) => {
            for v in map.values() {
                visit_strings(v, f);
            }
        }
        _ => {}
    }
}

fn assert_safe_string(value: &str) -> Result<(), ShareError> {
    let lower = value.to_lowercase();
    if lower.starts_with("zcode-artifact://") {
        return Err(err(
            "artifact_protocol_not_ready",
            "Artifact references must be represented by formal conversation artifact rows",
        ));
    }
    if lower.starts_with("data:") || lower.starts_with("file:") {
        return Err(err(
            "unsafe_structure",
            "Local and inline URLs cannot be shared",
        ));
    }
    Ok(())
}

fn is_public_artifact_ref(value: &str) -> bool {
    let Some(rest) = value.strip_prefix("zcode-artifact://share/") else {
        return false;
    };
    !rest.is_empty()
        && rest
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '~' | '-'))
}

/// Public ids look like `<prefix>-<positive int>`.
fn is_public_id(prefix: &str, value: &str) -> bool {
    value
        .strip_prefix(prefix)
        .and_then(|s| s.strip_prefix('-'))
        .and_then(|s| s.parse::<u64>().ok())
        .is_some_and(|n| n >= 1)
}

fn marker_str<'a>(marker: &'a Value, key: &str) -> Option<&'a str> {
    marker.get(key).and_then(Value::as_str)
}

/// Rows must be terminal and carry no unsafe URLs. Exclusions match the
/// original: artifact.ref is a host-authorized local read reference replaced
/// by the projection; tool output keeps only `output.text` in the payload, so
/// the local `truncated.ref` is not scanned; userInput attachments are
/// validated separately.
fn assert_terminal_and_safe(rows: &[ConversationRow]) -> Result<(), ShareError> {
    for row in rows {
        let base = row.base();
        if base.product_turn_id.is_none() {
            return Err(err(
                "invalid_conversation",
                "Conversation row is missing its product turn identity",
            ));
        }
        match row {
            ConversationRow::TurnHeader(r) if r.state == "running" => {
                return Err(err(
                    "invalid_conversation",
                    "Running turns cannot be shared",
                ));
            }
            ConversationRow::AssistantText(r) if r.state == "streaming" => {
                return Err(err(
                    "invalid_conversation",
                    "Streaming rows cannot be shared",
                ));
            }
            ConversationRow::Reasoning(r) if r.state == "streaming" => {
                return Err(err(
                    "invalid_conversation",
                    "Streaming rows cannot be shared",
                ));
            }
            ConversationRow::ToolCall(r) if ACTIVE_TOOL_STATUSES.contains(&r.status.as_str()) => {
                return Err(err(
                    "invalid_conversation",
                    "Active tool calls cannot be shared",
                ));
            }
            ConversationRow::Subagent(r) if r.status == "running" => {
                return Err(err(
                    "invalid_conversation",
                    "Active subagents cannot be shared",
                ));
            }
            _ => {}
        }
        if let ConversationRow::TimelineMarker(r) = row {
            let t = marker_str(&r.marker, "type").unwrap_or("");
            if (t == "compact" && marker_str(&r.marker, "status") == Some("running"))
                || (t == "goalVerify" && marker_str(&r.marker, "outcome") == Some("running"))
            {
                return Err(err(
                    "invalid_conversation",
                    "Active timeline operations cannot be shared",
                ));
            }
            if matches!(t, "forkNotice" | "forkCreated" | "checkpointRestored") {
                return Err(err(
                    "invalid_conversation",
                    "Timeline references outside the shared projection are not supported",
                ));
            }
            if t == "compact" && r.marker.get("summaryRef").is_some() {
                return Err(err(
                    "artifact_protocol_not_ready",
                    "Conversation summary references require the artifact row protocol",
                ));
            }
        }
        if let ConversationRow::ToolCall(r) = row {
            if r.display
                .as_ref()
                .and_then(|d| d.get("kind"))
                .and_then(Value::as_str)
                == Some("node_repl_images")
            {
                return Err(err(
                    "unsafe_structure",
                    "Inline tool images cannot be shared",
                ));
            }
        }
        // URL-leak scan over the serialized row, with the original exclusions.
        let mut v = serde_json::to_value(row).map_err(|e| {
            err("invalid_conversation", &format!("row serialization failed: {e}"))
        })?;
        match row {
            ConversationRow::Artifact(_) => {
                v.as_object_mut().map(|m| m.remove("ref"));
            }
            ConversationRow::ToolCall(r) => {
                if r.output.is_some() {
                    v.as_object_mut().map(|m| {
                        m.insert(
                            "output".into(),
                            json!({"text": r.output.as_ref().unwrap().text}),
                        )
                    });
                }
            }
            ConversationRow::UserInput(_) => {
                v.as_object_mut().map(|m| m.remove("attachments"));
            }
            _ => {}
        }
        let mut result = Ok(());
        visit_strings(&v, &mut |s| {
            if result.is_ok() {
                result = assert_safe_string(s);
            }
        });
        result?;
    }
    Ok(())
}

/// A row's display on the public path. Three cases, in this order:
///   1. The tool-call display validator accepts it: unchanged from before this fix.
///   2. It is a kind the share carries (`SHARE_PUBLIC_KINDS`, tool_display.rs:702-711) that the
///      validator does not know - `bash_output` is one - so it is projected with the share's own
///      rules (public keys only, `SHARE_OMIT` fields dropped).
///   3. Neither: the card is dropped and the row carries `display: null`. Not an empty card, and not
///      a card claiming a kind it is not.
/// The point of 2 and 3 is that one card must not cost the whole conversation: before this, a Bash
/// row refused every share with "Invalid tool display in shared conversation", because the row path
/// ran the eleven-kind validator over a display whose kind is public but not in that set.
fn project_share_display(display: &Value) -> Result<Option<Value>, ShareError> {
    if let Ok(v) = project_tool_display(display) {
        return Ok(Some(v));
    }
    let kind = display.get("kind").and_then(Value::as_str).unwrap_or("");
    if super::tool_display::SHARE_PUBLIC_KINDS.contains(&kind) {
        return Ok(crate::conversation_share::service::project_share_tool_display(display));
    }
    Ok(None)
}

fn project_tool_display(display: &Value) -> Result<Value, ShareError> {
    // projectToolDisplay: strict per-kind validation, then strip mcp_tool.ui.
    super::tool_display::project_tool_call_display(display)
        .map_err(|_| err("invalid_conversation", "Invalid tool display in shared conversation"))
}

#[derive(Default)]
struct PublicIdMaps {
    product_turn_ids: HashMap<String, String>,
    turn_ids: HashMap<String, String>,
    entity_ids: HashMap<String, String>,
    tool_call_ids: HashMap<String, String>,
    artifact_ids: HashMap<String, String>,
    artifact_keys: HashMap<String, String>,
}

fn allocate_ids<'a>(values: impl IntoIterator<Item = &'a str>, prefix: &str) -> HashMap<String, String> {
    let mut result = HashMap::new();
    for value in values {
        if !result.contains_key(value) {
            result.insert(value.to_string(), format!("{prefix}-{}", result.len() + 1));
        }
    }
    result
}

fn mapped(ids: &HashMap<String, String>, source: &str, label: &str) -> Result<String, ShareError> {
    ids.get(source).cloned().ok_or_else(|| {
        err(
            "invalid_conversation",
            &format!("Conversation {label} reference is outside the shared projection"),
        )
    })
}

fn build_id_maps(rows: &[ConversationRow], selected: &[String]) -> PublicIdMaps {
    PublicIdMaps {
        product_turn_ids: allocate_ids(selected.iter().map(String::as_str), "share-product-turn"),
        turn_ids: allocate_ids(
            rows.iter().map(|r| r.base().turn_id.as_str()),
            "share-turn",
        ),
        entity_ids: allocate_ids(
            rows.iter()
                .filter_map(|r| r.base().entity_id.as_deref()),
            "share-entity",
        ),
        tool_call_ids: allocate_ids(
            rows.iter().filter_map(|r| match r {
                ConversationRow::ToolCall(t) => Some(t.tool_call_id.as_str()),
                _ => None,
            }),
            "share-tool-call",
        ),
        artifact_ids: allocate_ids(
            rows.iter().filter_map(|r| match r {
                ConversationRow::Artifact(a) => Some(a.artifact_version_id.as_str()),
                _ => None,
            }),
            "share-artifact",
        ),
        artifact_keys: allocate_ids(
            rows.iter().filter_map(|r| match r {
                ConversationRow::Artifact(a) => Some(a.logical_artifact_key.as_str()),
                _ => None,
            }),
            "share-artifact-key",
        ),
    }
}

fn project_base(
    base: &RowBase,
    index: usize,
    ids: &PublicIdMaps,
) -> Result<RowBase, ShareError> {
    let Some(product_turn_id) = &base.product_turn_id else {
        return Err(err(
            "invalid_conversation",
            "Conversation row is missing its product turn identity",
        ));
    };
    Ok(RowBase {
        row_id: (index + 1) as f64,
        turn_id: mapped(&ids.turn_ids, &base.turn_id, "turn")?,
        entity_id: base
            .entity_id
            .as_deref()
            .map(|e| mapped(&ids.entity_ids, e, "entity"))
            .transpose()?,
        product_turn_id: Some(mapped(
            &ids.product_turn_ids,
            product_turn_id,
            "product turn",
        )?),
        visibility: base.visibility.clone(),
        created_at: base.created_at,
        created_at_seq: base.created_at_seq,
        actions: None,
    })
}

fn project_timeline_marker(marker: &Value) -> Result<Value, ShareError> {
    let t = marker_str(marker, "type").unwrap_or("");
    match t {
        "compact" => {
            let mut out = Map::new();
            for k in ["type", "origin", "status", "tokensBefore", "tokensAfter"] {
                if let Some(v) = marker.get(k) {
                    out.insert(k.to_string(), v.clone());
                }
            }
            Ok(Value::Object(out))
        }
        "modelChange" | "goalSet" | "goalVerify" | "retryNotice" => Ok(marker.clone()),
        _ => Err(err(
            "invalid_conversation",
            "Timeline references outside the shared projection are not supported",
        )),
    }
}

fn project_row(
    row: &ConversationRow,
    index: usize,
    ids: &PublicIdMaps,
) -> Result<ConversationRow, ShareError> {
    let base = project_base(row.base(), index, ids)?;
    Ok(match row {
        ConversationRow::TurnHeader(r) => {
            let work_segments = r
                .work_segments
                .as_ref()
                .map(|segments| -> Result<Value, ShareError> {
                    let Some(list) = segments.as_array() else {
                        return Err(err(
                            "invalid_conversation",
                            "Invalid work segments in shared conversation",
                        ));
                    };
                    let mut out = vec![];
                    for segment in list {
                        let Some(obj) = segment.as_object() else {
                            return Err(err(
                                "invalid_conversation",
                                "Invalid work segments in shared conversation",
                            ));
                        };
                        let mut s = obj.clone();
                        if let Some(trigger) = obj
                            .get("triggerEntityId")
                            .and_then(Value::as_str)
                        {
                            s.insert(
                                "triggerEntityId".into(),
                                json!(mapped(ids.entity_ids_ref(), trigger, "work segment entity")?),
                            );
                        }
                        out.push(Value::Object(s));
                    }
                    Ok(Value::Array(out))
                })
                .transpose()?;
            ConversationRow::TurnHeader(TurnHeaderRow {
                base,
                origin: r.origin.clone(),
                execution_kind: r.execution_kind.clone(),
                source_command_id: None,
                history_round_count: None,
                state: r.state.clone(),
                started_at: r.started_at,
                ended_at: r.ended_at,
                active_ms: r.active_ms,
                output_tokens: None,
                model_duration_ms: None,
                tool_duration_ms: None,
                other_duration_ms: None,
                work_segments,
                origin_meta: None,
                workflow_launch: None,
                file_changes: r.file_changes.clone(),
            })
        }
        ConversationRow::UserInput(r) => {
            let origin_meta = r.origin_meta.as_ref().and_then(|m| {
                let obj = m.as_object()?;
                let mut out = Map::new();
                for k in ["backgroundSource", "senderLabel"] {
                    if let Some(v) = obj.get(k) {
                        out.insert(k.to_string(), v.clone());
                    }
                }
                if out.is_empty() {
                    None
                } else {
                    Some(Value::Object(out))
                }
            });
            let attachments: Vec<AttachmentRef> = r
                .attachments
                .as_deref()
                .unwrap_or(&[])
                .iter()
                .filter(|a| {
                    is_public_artifact_ref(&a.ref_)
                        && a.preview_ref
                            .as_deref()
                            .is_none_or(is_public_artifact_ref)
                })
                .map(|a| AttachmentRef {
                    ref_: a.ref_.clone(),
                    file_name: a.file_name.clone(),
                    mime: a.mime.clone(),
                    bytes: a.bytes,
                    source_kind: None,
                    message_count: None,
                    preview_ref: a.preview_ref.clone(),
                })
                .collect();
            ConversationRow::UserInput(UserInputRow {
                base,
                input_origin: None,
                bot_group_source: None,
                conversation_quotes: None,
                text: r.text.clone(),
                epilogue_start: None,
                origin: r.origin.clone(),
                origin_meta,
                workflow_launch: None,
                guided: r.guided,
                source_command_id: None,
                root_source_command_id: None,
                client_id: None,
                highspeed: None,
                attachments: if attachments.is_empty() {
                    None
                } else {
                    Some(attachments)
                },
                source: None,
            })
        }
        ConversationRow::AssistantText(r) => ConversationRow::AssistantText(AssistantTextRow {
            base,
            assistant_response_id: None,
            text: r.text.clone(),
            state: r.state.clone(),
            model: r.model.clone(),
            feedback: None,
        }),
        ConversationRow::Reasoning(r) => ConversationRow::Reasoning(ReasoningRow {
            base,
            assistant_response_id: None,
            text: r.text.clone(),
            state: r.state.clone(),
            duration_ms: r.duration_ms,
        }),
        ConversationRow::ToolCall(r) => ConversationRow::ToolCall(ToolCallRow {
            base,
            assistant_response_id: None,
            tool_call_id: mapped(&ids.tool_call_ids, &r.tool_call_id, "tool call")?,
            tool_name: r.tool_name.clone(),
            status: r.status.clone(),
            input_text: r.input_text.clone(),
            input: r.input.clone(),
            cua_app: None,
            output: r.output.as_ref().map(|o| ToolOutput {
                text: o.text.clone(),
                display: None,
                truncated: None,
            }),
            display: r.display.as_ref().map(project_share_display).transpose()?.flatten(),
            error: r.error.clone(),
            progress: None,
            output_preview: None,
            approval_interaction_id: None,
            backgrounded: r.backgrounded,
            work_id: None,
            started_at: r.started_at,
            ended_at: r.ended_at,
        }),
        ConversationRow::Artifact(r) => {
            let artifact_version_id =
                mapped(&ids.artifact_ids, &r.artifact_version_id, "artifact")?;
            ConversationRow::Artifact(ArtifactRow {
                base,
                ref_: format!("zcode-artifact://share/{artifact_version_id}"),
                logical_artifact_key: mapped(
                    &ids.artifact_keys,
                    &r.logical_artifact_key,
                    "artifact key",
                )?,
                artifact_version_id,
                display_name: r.display_name.clone(),
                artifact_type: r.artifact_type.clone(),
                mime_type: r.mime_type.clone(),
                size_bytes: r.size_bytes,
                sha256: r.sha256.clone(),
                state: r.state.clone(),
            })
        }
        ConversationRow::TimelineMarker(r) => ConversationRow::TimelineMarker(TimelineMarkerRow {
            base,
            source_command_id: None,
            lane: r.lane.clone(),
            marker: project_timeline_marker(&r.marker)?,
        }),
        ConversationRow::Subagent(_) => {
            return Err(err(
                "invalid_conversation",
                "Subagent detail rows must be filtered before public projection",
            ));
        }
        ConversationRow::HookInvocation(_) => {
            return Err(err(
                "invalid_conversation",
                "Hook invocation rows are not part of the V1 public projection",
            ));
        }
    })
}

impl PublicIdMaps {
    fn entity_ids_ref(&self) -> &HashMap<String, String> {
        &self.entity_ids
    }
}

fn assert_unique(values: &[String], label: &str) -> Result<(), ShareError> {
    let set: HashSet<&String> = values.iter().collect();
    if set.len() != values.len() {
        return Err(err(
            "invalid_conversation",
            &format!("Conversation public {label} identities must be unique"),
        ));
    }
    Ok(())
}

/// The artifact manifest entry (`ConversationShareArtifactDescriptor`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactDescriptor {
    pub artifact_id: String,
    pub logical_artifact_key: String,
    pub producer_product_turn_id: String,
    pub artifact_version: u32,
    pub state: String,
    #[serde(rename = "ref")]
    pub ref_: String,
    pub artifact_type: String,
    pub display_name: String,
    pub extension: String,
    pub mime_type: String,
    pub size_bytes: f64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicArtifact {
    #[serde(rename = "sourceRef")]
    pub source_ref: String,
    pub descriptor: ArtifactDescriptor,
}

#[derive(Debug, Clone)]
pub struct PublicProjection {
    pub rows: Vec<ConversationRow>,
    pub selected_product_turn_ids: Vec<String>,
    pub artifacts: Vec<PublicArtifact>,
}

pub struct ProjectionInput {
    pub rows: Vec<ConversationRow>,
    /// Source (local) product turn ids selected for sharing.
    pub selected_product_turn_ids: Vec<String>,
    pub additional_artifacts: Vec<PublicArtifact>,
}

fn extension_of(display_name: &str) -> Result<String, ShareError> {
    let name = display_name.trim();
    match name.rfind('.') {
        Some(dot) if dot > 0 && dot < name.len() - 1 => {
            Ok(name[dot + 1..].to_lowercase())
        }
        _ => Err(err(
            "invalid_conversation",
            "Conversation artifact extension is missing",
        )),
    }
}

pub fn build_public_projection(
    input: &ProjectionInput,
) -> Result<PublicProjection, ShareError> {
    assert_terminal_and_safe(&input.rows)?;
    assert_unique(&input.selected_product_turn_ids, "source product turn")?;
    if input.selected_product_turn_ids.is_empty() {
        return Err(err(
            "invalid_conversation",
            "Conversation product turn selection cannot be empty",
        ));
    }
    let selected: HashSet<&str> = input
        .selected_product_turn_ids
        .iter()
        .map(String::as_str)
        .collect();
    if input
        .rows
        .iter()
        .any(|r| r.base().product_turn_id.as_deref().is_none_or(|p| !selected.contains(p)))
    {
        return Err(err(
            "invalid_conversation",
            "Conversation rows fall outside the selected product turns",
        ));
    }

    // Local rows carry subagent details and write-state identity; filter the
    // non-V1 kinds first, then issue a closed set of public ids.
    let retained: Vec<&ConversationRow> = input
        .rows
        .iter()
        .filter(|r| {
            !matches!(
                r,
                ConversationRow::Subagent(_) | ConversationRow::HookInvocation(_)
            )
        })
        .collect();
    let artifact_rows: Vec<&ArtifactRow> = retained
        .iter()
        .filter_map(|r| match r {
            ConversationRow::Artifact(a) => Some(a),
            _ => None,
        })
        .collect();
    assert_unique(
        &artifact_rows
            .iter()
            .map(|a| a.artifact_version_id.clone())
            .collect::<Vec<_>>(),
        "source artifact",
    )?;
    assert_unique(
        &artifact_rows
            .iter()
            .map(|a| a.logical_artifact_key.clone())
            .collect::<Vec<_>>(),
        "source artifact logical key",
    )?;

    let ids = build_id_maps(
        &retained.iter().map(|r| (*r).clone()).collect::<Vec<_>>(),
        &input.selected_product_turn_ids,
    );
    let mut rows = vec![];
    for (index, row) in retained.iter().enumerate() {
        rows.push(project_row(row, index, &ids)?);
    }

    let mut artifacts = vec![];
    for source in &artifact_rows {
        let projected_id = mapped(&ids.artifact_ids, &source.artifact_version_id, "artifact")?;
        let projected = rows.iter().find_map(|r| match r {
            ConversationRow::Artifact(a) if a.artifact_version_id == projected_id => Some(a),
            _ => None,
        });
        let Some(projected) = projected else {
            return Err(err("invalid_conversation", "Projected artifact row is missing"));
        };
        let Some(producer_turn) = &projected.base.product_turn_id else {
            return Err(err("invalid_conversation", "Projected artifact row is missing"));
        };
        artifacts.push(PublicArtifact {
            source_ref: source.ref_.clone(),
            descriptor: ArtifactDescriptor {
                artifact_id: projected.artifact_version_id.clone(),
                logical_artifact_key: projected.logical_artifact_key.clone(),
                producer_product_turn_id: producer_turn.clone(),
                artifact_version: 1,
                state: projected.state.clone(),
                ref_: projected.ref_.clone(),
                artifact_type: projected.artifact_type.clone(),
                display_name: projected.display_name.clone(),
                extension: extension_of(&projected.display_name)?,
                mime_type: projected.mime_type.clone(),
                size_bytes: projected.size_bytes,
                sha256: projected.sha256.clone(),
            },
        });
    }
    let mut additional = vec![];
    for artifact in &input.additional_artifacts {
        let mut a = artifact.clone();
        a.descriptor.producer_product_turn_id = mapped(
            &ids.product_turn_ids,
            &artifact.descriptor.producer_product_turn_id,
            "input attachment product turn",
        )?;
        additional.push(a);
    }
    let all_ids: Vec<String> = artifacts
        .iter()
        .chain(additional.iter())
        .map(|a| a.descriptor.artifact_id.clone())
        .collect();
    assert_unique(&all_ids, "artifact manifest")?;

    let projection = PublicProjection {
        rows,
        selected_product_turn_ids: input
            .selected_product_turn_ids
            .iter()
            .map(|p| mapped(&ids.product_turn_ids, p, "product turn"))
            .collect::<Result<_, _>>()?,
        artifacts: [artifacts, additional].concat(),
    };
    assert_public_projection(&projection)?;
    Ok(projection)
}

/// Closure validation for an already-public projection
/// (`assertConversationSharePublicProjection`).
pub fn assert_public_projection(p: &PublicProjection) -> Result<(), ShareError> {
    if p.rows.is_empty() || p.selected_product_turn_ids.is_empty() {
        return Err(err(
            "invalid_conversation",
            "Conversation public projection cannot be empty",
        ));
    }
    assert_terminal_and_safe(&p.rows)?;
    assert_unique(&p.selected_product_turn_ids, "product turn")?;
    if p.selected_product_turn_ids
        .iter()
        .any(|id| !is_public_id("share-product-turn", id))
    {
        return Err(err(
            "invalid_conversation",
            "Conversation public product turn identity is invalid",
        ));
    }
    let selected: HashSet<&str> = p
        .selected_product_turn_ids
        .iter()
        .map(String::as_str)
        .collect();

    let mut header_counts: HashMap<&str, usize> = HashMap::new();
    let mut entity_ids: HashSet<&str> = HashSet::new();
    let mut tool_call_ids: Vec<&str> = vec![];
    let mut artifact_ids: Vec<&str> = vec![];
    let mut turn_ids: HashSet<&str> = HashSet::new();
    let mut work_segment_refs: Vec<&str> = vec![];

    for (index, row) in p.rows.iter().enumerate() {
        let base = row.base();
        if base.row_id != (index + 1) as f64 {
            return Err(err(
                "invalid_conversation",
                "Conversation public row identities must be contiguous",
            ));
        }
        if !is_public_id("share-turn", &base.turn_id) {
            return Err(err(
                "invalid_conversation",
                "Conversation public turn identity is invalid",
            ));
        }
        turn_ids.insert(&base.turn_id);
        match &base.product_turn_id {
            Some(id) if is_public_id("share-product-turn", id) && selected.contains(id.as_str()) => {}
            _ => {
                return Err(err(
                    "invalid_conversation",
                    "Conversation row belongs to an unselected product turn",
                ));
            }
        }
        if let Some(entity) = &base.entity_id {
            if !is_public_id("share-entity", entity) {
                return Err(err(
                    "invalid_conversation",
                    "Conversation public entity identity is invalid",
                ));
            }
            entity_ids.insert(entity);
        }
        if base.actions.is_some() {
            return Err(err(
                "invalid_conversation",
                "Conversation public rows cannot contain local actions",
            ));
        }
        match row {
            ConversationRow::TurnHeader(r) => {
                *header_counts
                    .entry(base.product_turn_id.as_deref().unwrap_or(""))
                    .or_insert(0) += 1;
                if r.origin_meta.is_some() {
                    return Err(err(
                        "invalid_conversation",
                        "Conversation public turn headers cannot contain local work identity",
                    ));
                }
                if let Some(segments) = &r.work_segments {
                    if let Some(list) = segments.as_array() {
                        for s in list {
                            if let Some(t) = s.get("triggerEntityId").and_then(Value::as_str) {
                                work_segment_refs.push(t);
                            }
                        }
                    }
                }
            }
            ConversationRow::UserInput(r) => {
                if r.source_command_id.is_some()
                    || r.root_source_command_id.is_some()
                    || r.client_id.is_some()
                    || r.origin_meta
                        .as_ref()
                        .and_then(|m| m.get("workId"))
                        .is_some()
                    || r.origin_meta
                        .as_ref()
                        .and_then(|m| m.get("senderSessionId"))
                        .is_some()
                {
                    return Err(err(
                        "invalid_conversation",
                        "Conversation public input contains local write identity",
                    ));
                }
                for a in r.attachments.as_deref().unwrap_or(&[]) {
                    if !is_public_artifact_ref(&a.ref_) {
                        return Err(err(
                            "invalid_conversation",
                            "Conversation public input attachment reference is invalid",
                        ));
                    }
                    if let Some(preview) = &a.preview_ref {
                        if !is_public_artifact_ref(preview) {
                            return Err(err(
                                "invalid_conversation",
                                "Conversation public input preview reference is invalid",
                            ));
                        }
                    }
                }
            }
            ConversationRow::AssistantText(r) => {
                if r.feedback.is_some() {
                    return Err(err(
                        "invalid_conversation",
                        "Conversation public assistant text contains local feedback",
                    ));
                }
            }
            ConversationRow::ToolCall(r) => {
                if !is_public_id("share-tool-call", &r.tool_call_id) {
                    return Err(err(
                        "invalid_conversation",
                        "Conversation public tool call identity is invalid",
                    ));
                }
                tool_call_ids.push(&r.tool_call_id);
                if r.progress.is_some()
                    || r.approval_interaction_id.is_some()
                    || r.work_id.is_some()
                {
                    return Err(err(
                        "invalid_conversation",
                        "Conversation public tool call contains local runtime identity",
                    ));
                }
            }
            ConversationRow::Artifact(r) => {
                if !is_public_id("share-artifact", &r.artifact_version_id)
                    || r.ref_ != format!("zcode-artifact://share/{}", r.artifact_version_id)
                {
                    return Err(err(
                        "invalid_conversation",
                        "Conversation public artifact identity is invalid",
                    ));
                }
                artifact_ids.push(&r.artifact_version_id);
            }
            ConversationRow::TimelineMarker(r) => {
                if r.source_command_id.is_some() {
                    return Err(err(
                        "invalid_conversation",
                        "Conversation public timeline contains local command identity",
                    ));
                }
            }
            ConversationRow::Subagent(_) => {
                return Err(err(
                    "invalid_conversation",
                    "Conversation public projection cannot contain subagent details",
                ));
            }
            ConversationRow::Reasoning(_) | ConversationRow::HookInvocation(_) => {}
        }
    }

    assert_unique(
        &tool_call_ids.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        "tool call",
    )?;
    assert_unique(
        &artifact_ids.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        "artifact",
    )?;
    if turn_ids.is_empty() {
        return Err(err(
            "invalid_conversation",
            "Conversation public projection has no turns",
        ));
    }
    for product_turn_id in &p.selected_product_turn_ids {
        if header_counts.get(product_turn_id.as_str()).copied().unwrap_or(0) != 1 {
            return Err(err(
                "invalid_conversation",
                "Conversation public product turns require exactly one header",
            ));
        }
    }
    for reference in work_segment_refs {
        if !entity_ids.contains(reference) {
            return Err(err(
                "invalid_conversation",
                "Conversation work segment entity reference is unresolved",
            ));
        }
    }
    Ok(())
}


#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn merge_base(extra: Value) -> Value {
        let mut m = Map::new();
        m.insert("rowId".into(), 1.into());
        m.insert("turnId".into(), "t1".into());
        m.insert("createdAt".into(), 1.0.into());
        m.insert("createdAtSeq".into(), 1.into());
        m.insert("productTurnId".into(), json!("pt1"));
        if let Value::Object(o) = extra {
            m.extend(o);
        }
        Value::Object(m)
    }

    fn row(v: Value) -> ConversationRow {
        serde_json::from_value(v).unwrap()
    }

    fn sample_rows() -> Vec<ConversationRow> {
        vec![
            row(merge_base(json!({"kind": "turnHeader", "origin": "userInput", "state": "completedSuccess", "startedAt": 1.0, "originMeta": {"workId": "w1"}}))),
            row(merge_base(json!({"kind": "userInput", "text": "hi", "origin": "realUser", "clientId": "c1", "sourceCommandId": "sc1",
                "attachments": [
                    {"ref": "zcode-artifact://share/ext1", "fileName": "a.png", "mime": "image/png", "bytes": 5, "previewRef": "file:///tmp/x"},
                    {"ref": "local://nope", "fileName": "b.png", "mime": "image/png", "bytes": 5}
                ]}))),
            row(merge_base(json!({"kind": "assistantText", "text": "ok", "state": "complete", "feedback": "like"}))),
            row(merge_base(json!({"kind": "toolCall", "toolCallId": "tc1", "toolName": "bash", "status": "success", "inputText": "ls", "progress": {"bytes": 1}, "workId": "w1",
                "output": {"text": "done", "truncated": {"totalBytes": 9, "ref": "local-ref"}},
                "display": {"kind": "mcp_tool", "serverName": "srv", "toolName": "tool", "ui": {"pluginId": "p", "resourceUri": "ui://x"}}}))),
            row(merge_base(json!({"kind": "artifact", "artifactVersionId": "av1", "logicalArtifactKey": "k1", "displayName": "a.pdf", "artifactType": "pdf", "mimeType": "application/pdf", "sizeBytes": 10, "sha256": "a".repeat(64), "ref": "host-local-ref", "state": "current"}))),
            row(merge_base(json!({"kind": "subagent", "subagentType": "explore", "status": "success", "summaryText": "s"}))),
            row(merge_base(json!({"kind": "timelineMarker", "sourceCommandId": "sc1", "marker": {"type": "compact", "origin": "auto", "status": "success", "tokensBefore": 10, "tokensAfter": 5, "summaryRef": "x"}}))),
        ]
    }

    fn build(rows: Vec<ConversationRow>) -> Result<PublicProjection, ShareError> {
        build_public_projection(&ProjectionInput {
            rows,
            selected_product_turn_ids: vec!["pt1".into()],
            additional_artifacts: vec![],
        })
    }

    /// A Bash row in a shared conversation. Its result display is `bash_output`, one of the eight
    /// public card kinds (tool_display.rs:702-711), but the strict tool-display validator knows
    /// eleven kinds and not that one (tool_display.rs:660-671). If a row's display went through
    /// that validator, one Bash card would refuse the entire share.
    #[test]
    fn a_bash_row_does_not_refuse_the_whole_share() {
        let rows = vec![
            row(merge_base(json!({"kind": "turnHeader", "origin": "userInput", "state": "completedSuccess", "startedAt": 1.0, "originMeta": {"workId": "w1"}}))),
            row(merge_base(json!({"kind": "toolCall", "toolCallId": "tc1", "toolName": "bash", "status": "success", "inputText": "ls",
                "output": {"text": "done"},
                "display": {"kind": "bash_output", "output": "done", "truncated": false, "outputPath": "/tmp/x"}}))),
        ];
        let p = build(rows).expect("a Bash row must not refuse the share");
        let tc = p
            .rows
            .iter()
            .find_map(|r| match r {
                ConversationRow::ToolCall(t) => Some(t),
                _ => None,
            })
            .expect("the row is still there");
        let display = tc.display.as_ref().expect("the Bash card survives the share");
        assert_eq!(display.get("kind").and_then(Value::as_str), Some("bash_output"));
        assert_eq!(display.get("output").and_then(Value::as_str), Some("done"));
        assert!(display.get("outputPath").is_none(), "share-only keys are dropped");
    }

    /// A card of a kind the share does not carry, and the validator does not know: the card goes,
    /// the row stays with no display. Not an empty card, and not a card claiming a kind it is not.
    #[test]
    fn an_unshareable_card_drops_alone_and_leaves_no_empty_card() {
        let rows = vec![
            row(merge_base(json!({"kind": "turnHeader", "origin": "userInput", "state": "completedSuccess", "startedAt": 1.0, "originMeta": {"workId": "w1"}}))),
            row(merge_base(json!({"kind": "toolCall", "toolCallId": "tc1", "toolName": "mystery", "status": "success", "inputText": "x",
                "output": {"text": "y"},
                "display": {"kind": "no_such_card", "output": "y"}}))),
        ];
        let p = build(rows).expect("one unshareable card must not refuse the share");
        let tc = p
            .rows
            .iter()
            .find_map(|r| match r {
                ConversationRow::ToolCall(t) => Some(t),
                _ => None,
            })
            .expect("the row is still there");
        assert!(tc.display.is_none(), "the card is dropped, not rewritten");
        assert_eq!(tc.output.as_ref().map(|o| o.text.as_str()), Some("y"));
    }

    #[test]
    fn projection_strips_local_identity_and_reissues_ids() {
        // Drop the compact marker (summaryRef is artifact-protocol-blocked).
        let rows: Vec<ConversationRow> = sample_rows().into_iter().take(6).collect();
        let p = build(rows).unwrap();

        // Ids re-issued and contiguous.
        for (i, r) in p.rows.iter().enumerate() {
            assert_eq!(r.base().row_id, (i + 1) as f64);
            assert!(is_public_id("share-turn", &r.base().turn_id));
            assert_eq!(r.base().product_turn_id.as_deref(), Some("share-product-turn-1"));
            assert!(r.base().actions.is_none());
        }
        assert_eq!(p.selected_product_turn_ids, vec!["share-product-turn-1"]);
        // Subagent row filtered out.
        assert!(p.rows.iter().all(|r| r.kind() != "subagent"));
        // Header: local work identity gone.
        let ConversationRow::TurnHeader(h) = &p.rows[0] else { panic!() };
        assert!(h.origin_meta.is_none());
        // Input: local identity and non-public attachments gone; the
        // attachment with a local previewRef is dropped entirely.
        let ConversationRow::UserInput(u) = &p.rows[1] else { panic!() };
        assert!(u.client_id.is_none() && u.source_command_id.is_none());
        assert!(u.attachments.is_none());
        // Assistant: feedback gone.
        let ConversationRow::AssistantText(a) = &p.rows[2] else { panic!() };
        assert!(a.feedback.is_none());
        // Tool: mapped id, runtime identity gone, output keeps only text,
        // mcp display keeps static fields but drops ui.
        let ConversationRow::ToolCall(t) = &p.rows[3] else { panic!() };
        assert_eq!(t.tool_call_id, "share-tool-call-1");
        assert!(t.progress.is_none() && t.work_id.is_none());
        assert!(t.output.as_ref().unwrap().truncated.is_none());
        let d = t.display.as_ref().unwrap();
        assert_eq!(d["kind"], "mcp_tool");
        assert!(d.get("ui").is_none());
        assert_eq!(d["serverName"], "srv");
        // Artifact: mapped ids and share ref.
        let ConversationRow::Artifact(a) = &p.rows[4] else { panic!() };
        assert_eq!(a.artifact_version_id, "share-artifact-1");
        assert_eq!(a.ref_, "zcode-artifact://share/share-artifact-1");
        // Manifest.
        assert_eq!(p.artifacts.len(), 1);
        assert_eq!(p.artifacts[0].source_ref, "host-local-ref");
        assert_eq!(p.artifacts[0].descriptor.extension, "pdf");
        assert_eq!(
            p.artifacts[0].descriptor.producer_product_turn_id,
            "share-product-turn-1"
        );
    }

    #[test]
    fn projection_rejects_active_and_leaking_rows() {
        let cases: Vec<(Value, &str)> = vec![
            (json!({"kind": "turnHeader", "origin": "userInput", "state": "running", "startedAt": 1.0}), "invalid_conversation"),
            (json!({"kind": "assistantText", "text": "x", "state": "streaming"}), "invalid_conversation"),
            (json!({"kind": "toolCall", "toolCallId": "t", "toolName": "b", "status": "running", "inputText": "x"}), "invalid_conversation"),
            (json!({"kind": "assistantText", "text": "file:///etc/passwd", "state": "complete"}), "unsafe_structure"),
            (json!({"kind": "assistantText", "text": "zcode-artifact://x", "state": "complete"}), "artifact_protocol_not_ready"),
            (json!({"kind": "toolCall", "toolCallId": "t", "toolName": "b", "status": "success", "inputText": "x", "display": {"kind": "node_repl_images"}}), "unsafe_structure"),
            (json!({"kind": "timelineMarker", "marker": {"type": "forkNotice", "parentSessionId": "s", "parentRowId": 1}}), "invalid_conversation"),
            (json!({"kind": "timelineMarker", "marker": {"type": "compact", "origin": "auto", "status": "success", "summaryRef": "x"}}), "artifact_protocol_not_ready"),
        ];
        for (extra, code) in cases {
            let label = format!("{extra}");
            let rows = vec![
                row(merge_base(json!({"kind": "turnHeader", "origin": "userInput", "state": "completedSuccess", "startedAt": 1.0}))),
                row(merge_base(extra)),
            ];
            assert_eq!(build(rows).unwrap_err().code, code, "{label}");
        }
    }

    #[test]
    fn projection_rejects_out_of_selection_and_empty() {
        let mut r = merge_base(json!({"kind": "assistantText", "text": "x", "state": "complete"}));
        r.as_object_mut().unwrap().insert("productTurnId".into(), json!("other"));
        let rows = vec![
            row(merge_base(json!({"kind": "turnHeader", "origin": "userInput", "state": "completedSuccess", "startedAt": 1.0}))),
            row(r),
        ];
        assert_eq!(build(rows).unwrap_err().code, "invalid_conversation");
        let err = build_public_projection(&ProjectionInput {
            rows: vec![],
            selected_product_turn_ids: vec![],
            additional_artifacts: vec![],
        })
        .unwrap_err();
        assert_eq!(err.code, "invalid_conversation");
    }

    #[test]
    fn compact_marker_projection_drops_summary_ref() {
        let rows = vec![
            row(merge_base(json!({"kind": "turnHeader", "origin": "userInput", "state": "completedSuccess", "startedAt": 1.0}))),
            row(merge_base(json!({"kind": "timelineMarker", "marker": {"type": "compact", "origin": "auto", "status": "success", "tokensBefore": 10, "tokensAfter": 5}}))),
        ];
        let p = build(rows).unwrap();
        let ConversationRow::TimelineMarker(m) = &p.rows[1] else { panic!() };
        assert_eq!(m.marker["type"], "compact");
        assert!(m.marker.get("summaryRef").is_none());
    }

    #[test]
    fn artifact_without_extension_is_rejected() {
        let rows = vec![
            row(merge_base(json!({"kind": "turnHeader", "origin": "userInput", "state": "completedSuccess", "startedAt": 1.0}))),
            row(merge_base(json!({"kind": "artifact", "artifactVersionId": "av1", "logicalArtifactKey": "k1", "displayName": "noext", "artifactType": "text", "mimeType": "text/plain", "sizeBytes": 1, "sha256": "a".repeat(64), "ref": "r", "state": "current"}))),
        ];
        assert_eq!(build(rows).unwrap_err().code, "invalid_conversation");
    }
}
