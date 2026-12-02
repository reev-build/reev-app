//! Workflow share snapshot collector (`conversationShareWorkflowSnapshot.ts`).
//! Freezes each workflow run referenced by the selected rows into a share
//! payload: journal replay through the v4 reducer, public run pick, artifact
//! materialization with capability budgets, per-artifact degradation, and a
//! bilingual fallback summary row per product turn.

use base64::Engine;
use serde_json::{Map, Value};
use sha2::Digest;

use crate::conversation_share::bridge::{
    ConversationRowsBridge, WorkflowRunArtifactDataParams, WorkflowRunArtifactReadParams,
    WorkflowRunArtifactsParams, WorkflowRunEventsParams, WorkflowRunsParams,
};
use crate::conversation_share::content;
use crate::conversation_share::preview::Capabilities;
use crate::conversation_share::rows::{ArtifactRow, AssistantTextRow, ConversationRow, RowBase};
use crate::v4_workflow::{reduce_workflow_runs_state, WorkflowRunProgressEnvelope, WorkflowRunsState, ENTRY_LIMITS};

pub const WORKFLOW_FALLBACK_PREFIX: &str = "workflow-share-fallback-";
const MAX_EVENTS: u64 = 20000;
const PAGE_SIZE: u32 = 200;
const CHUNK_SIZE: u64 = 512 * 1024;

/// 合成摘要只用于展示 (fallback rows are display-only).
pub fn is_workflow_share_fallback_row(row: &ConversationRow) -> bool {
    matches!(row, ConversationRow::AssistantText(r)
        if r.base.entity_id.as_deref().map(|e| e.starts_with(WORKFLOW_FALLBACK_PREFIX)).unwrap_or(false))
}

#[derive(Debug, Clone)]
pub struct ShareContentDraft {
    pub version: u8,
    pub entity_id: String,
    pub product_turn_id: String,
    pub captured_at: f64,
    pub payload: Value,
}

#[derive(Debug, Default)]
pub struct WorkflowSnapshotOutcome {
    pub rows: Vec<ConversationRow>,
    pub drafts: Vec<ShareContentDraft>,
    pub bytes: Vec<(String, Vec<u8>)>,
}

struct Source<'a> {
    row: &'a ConversationRow,
    run_id: Option<String>,
    name: String,
    graph: Option<Value>,
    completion: bool,
    summary: Option<String>,
    duration: Option<f64>,
}

fn get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    v.as_object().and_then(|o| o.get(key)).filter(|x| !x.is_null())
}

fn get_str<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    get(v, key).and_then(|x| x.as_str())
}

fn slice_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn basename(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    trimmed.rsplit('/').next().unwrap_or("")
}

fn extname_ext(path: &str) -> String {
    let base = basename(path);
    match base.rfind('.') {
        Some(i) if i > 0 => base[i + 1..].to_string(),
        _ => String::new(),
    }
}

fn workflow_content_version(capabilities: &Capabilities) -> u64 {
    capabilities
        .content_block_versions
        .as_ref()
        .and_then(|v| get(v, "workflow"))
        .and_then(|v| v.as_u64())
        .unwrap_or(0)
}

/// Error marker distinguishing the byte-limit RangeError (limit_exceeded)
/// from every other per-artifact failure (source_unavailable).
enum ArtifactError {
    Limit,
    Source,
}

type ArtifactResult<T> = Result<T, ArtifactError>;

/// 发布/预检共用。所有读取在原 session authority 下进行，不按 sourcePath 猜文件。
pub fn collect_conversation_share_workflow_snapshot(
    bridge: &dyn ConversationRowsBridge,
    session_id: &str,
    rows: &[ConversationRow],
    all_rows: &[ConversationRow],
    capabilities: &Capabilities,
    captured_at: f64,
    preflight: bool,
) -> WorkflowSnapshotOutcome {
    let candidates: Vec<&ConversationRow> = rows
        .iter()
        .filter(|row| match row {
            ConversationRow::TurnHeader(r) => {
                r.workflow_launch.is_some()
                    || get_str(&r.origin_meta.clone().unwrap_or(Value::Null), "backgroundSource")
                        == Some("workflow")
            }
            ConversationRow::ToolCall(r) => matches!(
                r.display.as_ref().and_then(|d| get_str(d, "kind")),
                Some("create_workflow" | "resume_workflow_run")
            ),
            _ => false,
        })
        .collect();
    if candidates.is_empty() {
        return WorkflowSnapshotOutcome { rows: rows.to_vec(), drafts: vec![], bytes: vec![] };
    }
    // 目录仅辅助 Create 行关联；明确 runId 不受最近目录窗口限制。
    let directory = bridge
        .workflow_runs(&WorkflowRunsParams { session_id: session_id.to_string(), limit: Some(64) })
        .map(|r| r.runs)
        .unwrap_or_default();

    let mut sources: Vec<Source> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for row in &candidates {
        let mut source = match row {
            ConversationRow::TurnHeader(r) => {
                let launch = r.workflow_launch.clone().unwrap_or(Value::Null);
                let meta = r.origin_meta.clone().unwrap_or(Value::Null);
                let notification = get(&meta, "workflowNotification").cloned();
                let terminal = notification
                    .as_ref()
                    .and_then(|n| get_str(n, "kind"))
                    == Some("terminal");
                let summary = if terminal {
                    notification.as_ref().and_then(|n| {
                        get_str(n, "error").or_else(|| get_str(n, "summary")).map(|s| slice_chars(s, 2048))
                    })
                } else {
                    None
                };
                let duration = if terminal {
                    notification
                        .as_ref()
                        .and_then(|n| get(n, "durationMs"))
                        .and_then(|d| d.as_f64())
                        .map(|d| d.floor())
                } else {
                    None
                };
                Source {
                    row,
                    run_id: get_str(&launch, "runId")
                        .map(|s| s.to_string())
                        .or_else(|| get_str(&meta, "workId").map(|s| s.to_string())),
                    name: get_str(&launch, "name")
                        .or_else(|| get_str(&meta, "title"))
                        .unwrap_or("Workflow")
                        .to_string(),
                    completion: terminal
                        && notification.as_ref().and_then(|n| get_str(n, "status")) == Some("completed"),
                    summary,
                    graph: get(&launch, "display").and_then(|d| get(d, "causalityGraph")).cloned(),
                    duration,
                }
            }
            ConversationRow::ToolCall(r) => {
                let display = r.display.clone().unwrap_or(Value::Null);
                let kind = get_str(&display, "kind").unwrap_or("");
                let entry = directory.iter().find(|run| {
                    run.tool_call_id.as_deref() == Some(r.tool_call_id.as_str())
                });
                // 编译失败且未产生 run 时只有工具诊断，不能凭空补卡。
                if entry.is_none()
                    && kind == "create_workflow"
                    && get(&display, "ok") != Some(&Value::Bool(true))
                {
                    continue;
                }
                let name = r
                    .input
                    .as_ref()
                    .and_then(|i| get_str(i, "name"))
                    .map(|s| s.to_string())
                    .or_else(|| entry.and_then(|e| e.label.clone()))
                    .unwrap_or_else(|| "Workflow".into());
                Source {
                    row,
                    run_id: if kind == "resume_workflow_run" {
                        get_str(&display, "runId").map(|s| s.to_string())
                    } else {
                        entry.map(|e| e.run_id.clone())
                    },
                    name,
                    completion: false,
                    summary: None,
                    graph: if kind == "create_workflow" {
                        get(&display, "causalityGraph").cloned()
                    } else {
                        None
                    },
                    duration: None,
                }
            }
            _ => continue,
        };
        let Some(product_turn_id) = row.base().product_turn_id.clone() else { continue };
        let key = format!(
            "{}:{}",
            product_turn_id,
            source.run_id.clone().unwrap_or_else(|| row.base().row_id.to_string())
        );
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        let entry = directory
            .iter()
            .find(|run| source.run_id.as_deref() == Some(run.run_id.as_str()));
        if source.graph.is_none() {
            if let Some(ConversationRow::ToolCall(origin)) = all_rows.iter().find(|c| {
                matches!(c, ConversationRow::ToolCall(t)
                    if Some(t.tool_call_id.as_str()) == entry.and_then(|e| e.tool_call_id.as_deref()))
            }) {
                if let Some(d) = &origin.display {
                    if get_str(d, "kind") == Some("create_workflow") {
                        source.graph = get(d, "causalityGraph").cloned();
                    }
                }
            }
        }
        sources.push(source);
    }

    let mut bytes: Vec<(String, Vec<u8>)> = Vec::new();
    let mut artifact_rows: Vec<ConversationRow> = Vec::new();
    let mut drafts: Vec<ShareContentDraft> = Vec::new();
    let mut tails: Vec<(String, Vec<ConversationRow>)> = Vec::new();
    let mut cache: Vec<(String, Value)> = Vec::new();
    let mut next_row: i64 = rows.iter().map(|r| r.base().row_id as i64).max().unwrap_or(0).max(0);
    let mut resource_counter: u64 = 0;
    let mut total_resource_bytes: i128 = 0;

    for source in &sources {
        let producer = source.row;
        let product_turn_id = producer.base().product_turn_id.clone().unwrap_or_default();
        let mut payload = Map::new();
        let name = slice_chars(&source.name, 512);
        payload.insert("name".into(), Value::String(if name.is_empty() { "Workflow".into() } else { name }));
        payload.insert("completion".into(), Value::Bool(source.completion));
        if let Some(s) = &source.summary {
            payload.insert("summary".into(), Value::String(s.clone()));
        }
        payload.insert("artifacts".into(), Value::Array(vec![]));
        if let Some(g) = &source.graph {
            payload.insert("graph".into(), g.clone());
        }
        if let Some(d) = source.duration {
            payload.insert("duration_ms".into(), serde_json::json!(d));
        }
        let mut payload = Value::Object(payload);

        let collected: Result<(), ()> = (|| {
            let run_id = source.run_id.clone().ok_or(())?;
            if let Some((_, cached)) = cache.iter().find(|(id, _)| *id == run_id) {
                // cache hit: reuse run/artifacts, override per-source fields
                let mut merged = cached.as_object().cloned().unwrap_or_default();
                let p = payload.as_object().unwrap();
                merged.insert("completion".into(), p["completion"].clone());
                merged.insert("name".into(), p["name"].clone());
                for k in ["summary", "graph", "duration_ms"] {
                    if let Some(x) = p.get(k) {
                        merged.insert(k.into(), x.clone());
                    }
                }
                payload = Value::Object(merged);
                return Ok(());
            }
            // RPC 受条数和字节双重分页限制；读到末页后才得到可重放的完整前缀。
            let mut state: Option<WorkflowRunsState> = None;
            let mut sequence: i64 = -1;
            let mut event_count: u64 = 0;
            loop {
                let page = bridge
                    .workflow_run_events(&WorkflowRunEventsParams {
                        session_id: session_id.to_string(),
                        run_id: run_id.clone(),
                        after_sequence: if sequence < 0 { None } else { Some(sequence as u64) },
                        limit: None,
                    })
                    .map_err(|_| ())?;
                event_count += page.events.len() as u64;
                if event_count > MAX_EVENTS || (page.events.is_empty() && (page.has_more || event_count == 0)) {
                    return Err(());
                }
                for event in &page.events {
                    if event.sequence as i64 <= sequence {
                        return Err(());
                    }
                    sequence = event.sequence as i64;
                    let envelope = WorkflowRunProgressEnvelope {
                        run_id: Some(run_id.as_str()),
                        sequence: Some(sequence),
                        event_type: Some(event.type_.as_str()),
                        payload: event.payload.as_object(),
                        ..Default::default()
                    };
                    state = reduce_workflow_runs_state(state.as_ref(), &envelope, &ENTRY_LIMITS).or(state);
                }
                if !page.has_more {
                    break;
                }
            }
            let run = state.and_then(|s| s.runs.into_iter().next()).ok_or(())?;
            if payload.get("summary").is_none() {
                if let Some(err) = get_str(&run, "error") {
                    payload["summary"] = Value::String(slice_chars(err, 2048));
                }
            }
            payload["run"] = content::pick_share_workflow_run(&run).map_err(|_| ())?;
            let metadata = bridge
                .workflow_run_artifacts(&WorkflowRunArtifactsParams {
                    session_id: session_id.to_string(),
                    run_id: run_id.clone(),
                })
                .map_err(|_| ())?;
            let empty = vec![];
            let summaries = run.get("artifacts").and_then(|a| a.as_array()).unwrap_or(&empty).clone();
            for summary in summaries {
                let sid = get_str(&summary, "id").unwrap_or("");
                let kind = get_str(&summary, "kind").unwrap_or("").to_string();
                let sversion = get(&summary, "version").and_then(|v| v.as_u64()).unwrap_or(0);
                let record = metadata.artifacts.iter().find(|a| a.id == sid);
                let version = record.and_then(|r| {
                    r.versions.iter().find(|c| get(c, "version").and_then(|v| v.as_u64()) == Some(sversion))
                });
                let mut base = Map::new();
                base.insert("id".into(), Value::String(sid.to_string()));
                base.insert("kind".into(), Value::String(kind.clone()));
                let title = version
                    .and_then(|v| get_str(v, "title"))
                    .or_else(|| get_str(&summary, "title"))
                    .unwrap_or(sid);
                base.insert("title".into(), Value::String(title.to_string()));
                base.insert("version".into(), serde_json::json!(sversion));
                if get(&summary, "primary") == Some(&Value::Bool(true)) {
                    base.insert("primary".into(), Value::Bool(true));
                }
                if let Some(d) = version.and_then(|v| get_str(v, "description")) {
                    base.insert("description".into(), Value::String(d.to_string()));
                }
                let base = Value::Object(base);
                let artifacts = payload["artifacts"].as_array_mut().unwrap();
                let collected_one: ArtifactResult<Option<Value>> = (|| {
                    let version = version.ok_or(ArtifactError::Source)?;
                    if kind == "file" || kind == "markdown" {
                        let mime = get_str(version, "contentType")
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| {
                                if kind == "markdown" { "text/markdown".into() } else { "application/octet-stream".into() }
                            });
                        let extension = {
                            let ext = extname_ext(get_str(version, "sourcePath").unwrap_or(""));
                            if ext.is_empty() {
                                if kind == "markdown" { "md".into() } else { String::new() }
                            } else {
                                ext
                            }
                        };
                        let allowed = capabilities.allowed_artifacts.iter().find(|entry| {
                            entry.mime_types.iter().any(|m| *m == mime)
                                && entry.extensions.iter().any(|e| e.trim_start_matches('.') == extension)
                        });
                        let Some(allowed) = allowed else {
                            let mut a = base.as_object().unwrap().clone();
                            a.insert("unavailable".into(), Value::String("unsupported".into()));
                            return Ok(Some(Value::Object(a)));
                        };
                        let remaining_bytes =
                            capabilities.max_total_artifact_bytes as i128 - total_resource_bytes;
                        let declared = get(version, "bytes").and_then(|b| b.as_i64()).unwrap_or(0) as i128;
                        if resource_counter >= capabilities.max_artifact_count
                            || remaining_bytes <= 0
                            || declared > (capabilities.max_artifact_bytes as i128).min(remaining_bytes)
                        {
                            let mut a = base.as_object().unwrap().clone();
                            a.insert("unavailable".into(), Value::String("limit_exceeded".into()));
                            return Ok(Some(Value::Object(a)));
                        }
                        // 预检只检查元数据预算；物化与校验留到发布。
                        if preflight {
                            let mut a = base.as_object().unwrap().clone();
                            a.insert("bytes".into(), serde_json::json!(declared as u64));
                            a.insert("content_type".into(), Value::String(mime));
                            total_resource_bytes += declared;
                            resource_counter += 1;
                            return Ok(Some(Value::Object(a)));
                        }
                        let mut chunks: Vec<Vec<u8>> = Vec::new();
                        let mut offset: u64 = 0;
                        loop {
                            let part = bridge
                                .workflow_run_artifact_read(&WorkflowRunArtifactReadParams {
                                    session_id: session_id.to_string(),
                                    run_id: run_id.clone(),
                                    artifact_id: sid.to_string(),
                                    version: sversion,
                                    offset,
                                    limit: CHUNK_SIZE,
                                })
                                .map_err(|_| ArtifactError::Source)?;
                            let data = base64::engine::general_purpose::STANDARD
                                .decode(part.data_base64.as_bytes())
                                .map_err(|_| ArtifactError::Source)?;
                            if part.total_bytes as i128
                                > (capabilities.max_artifact_bytes as i128).min(remaining_bytes)
                            {
                                return Err(ArtifactError::Limit);
                            }
                            if offset + data.len() as u64 > part.total_bytes || data.is_empty() {
                                return Err(ArtifactError::Source);
                            }
                            chunks.push(data);
                            offset += chunks.last().unwrap().len() as u64;
                            match part.next_offset {
                                None => {
                                    if offset != part.total_bytes {
                                        return Err(ArtifactError::Source);
                                    }
                                    break;
                                }
                                Some(n) => {
                                    if n != offset {
                                        return Err(ArtifactError::Source);
                                    }
                                }
                            }
                        }
                        let data: Vec<u8> = chunks.concat();
                        let resource_id = format!("workflow-resource-{}", resource_counter + 1);
                        // 标题中的版本号不是文件类型；仅已有正确后缀时不再重复追加。
                        let clean_title = {
                            let t: String = basename(title).chars().map(|c| if c == '/' || c == '\\' { '_' } else { c }).collect();
                            if t.is_empty() { "artifact".into() } else { t }
                        };
                        let suffix = format!(".{}", extension.to_lowercase());
                        let display_name = if clean_title.to_lowercase().ends_with(&suffix) {
                            clean_title
                        } else {
                            format!("{clean_title}.{extension}")
                        };
                        let artifact_row = ConversationRow::Artifact(ArtifactRow {
                            base: RowBase {
                                row_id: (next_row + 1) as f64,
                                turn_id: producer.base().turn_id.clone(),
                                entity_id: None,
                                product_turn_id: Some(product_turn_id.clone()),
                                visibility: None,
                                created_at: captured_at,
                                created_at_seq: (next_row + 1) as f64,
                                actions: None,
                            },
                            artifact_version_id: resource_id.clone(),
                            logical_artifact_key: resource_id.clone(),
                            display_name,
                            artifact_type: allowed.type_.clone(),
                            mime_type: mime.clone(),
                            size_bytes: data.len() as f64,
                            sha256: format!("{:x}", sha2::Sha256::digest(&data)),
                            ref_: resource_id.clone(),
                            state: "current".into(),
                        });
                        let mut a = base.as_object().unwrap().clone();
                        a.insert("resource_id".into(), Value::String(resource_id.clone()));
                        a.insert("content_type".into(), Value::String(mime.clone()));
                        if workflow_content_version(capabilities) >= 2
                            && (mime == "text/markdown" || mime == "text/plain")
                            && data.len() <= 65536
                        {
                            let text = std::str::from_utf8(&data).map_err(|_| ArtifactError::Source)?;
                            a.insert("preview_text".into(), Value::String(text.to_string()));
                        }
                        a.insert("bytes".into(), serde_json::json!(data.len() as u64));
                        // Registered only after validation below succeeds.
                        let artifact = Value::Object(a);
                        content::validate_share_artifact(&artifact).map_err(|_| ArtifactError::Source)?;
                        bytes.push((resource_id.clone(), data));
                        artifact_rows.push(artifact_row);
                        total_resource_bytes += bytes.last().unwrap().1.len() as i128;
                        resource_counter += 1;
                        next_row += 1;
                        Ok(Some(artifact))
                    } else if matches!(kind.as_str(), "board" | "table" | "metrics" | "chart") {
                        let spec_raw = version.get("spec").cloned().unwrap_or(Value::Null);
                        let spec = content::validate_spec(&kind, &spec_raw)
                            .map_err(|_| ArtifactError::Source)?;
                        let mut items: Vec<Value> = Vec::new();
                        let mut after_sequence: Option<i64> = None;
                        loop {
                            let page = bridge
                                .workflow_run_artifact_data(&WorkflowRunArtifactDataParams {
                                    session_id: session_id.to_string(),
                                    run_id: run_id.clone(),
                                    artifact_id: sid.to_string(),
                                    after_sequence: after_sequence.map(|s| s as u64),
                                    limit: Some(PAGE_SIZE),
                                    fields: None,
                                })
                                .map_err(|_| ArtifactError::Source)?;
                            for entry in &page.items {
                                if entry.sequence as i64 <= after_sequence.unwrap_or(-1) {
                                    return Err(ArtifactError::Source);
                                }
                                after_sequence = Some(entry.sequence as i64);
                                if entry.sequence as i64 <= sequence {
                                    items.push(serde_json::to_value(entry).map_err(|_| ArtifactError::Source)?);
                                }
                            }
                            if items.len() > content::LIMIT_ITEMS {
                                return Err(ArtifactError::Source);
                            }
                            if !page.has_more || after_sequence.unwrap_or(-1) >= sequence {
                                break;
                            }
                            if page.items.is_empty() {
                                return Err(ArtifactError::Source);
                            }
                        }
                        let mut a = base.as_object().unwrap().clone();
                        a.insert("spec".into(), spec);
                        a.insert("items".into(), Value::Array(items));
                        let artifact = Value::Object(a);
                        content::validate_share_artifact(&artifact).map_err(|_| ArtifactError::Source)?;
                        Ok(Some(artifact))
                    } else {
                        Err(ArtifactError::Source)
                    }
                })();
                match collected_one {
                    Ok(Some(artifact)) => artifacts.push(artifact),
                    Ok(None) => unreachable!(),
                    Err(ArtifactError::Limit) => {
                        let mut a = base.as_object().unwrap().clone();
                        a.insert("unavailable".into(), Value::String("limit_exceeded".into()));
                        artifacts.push(Value::Object(a));
                    }
                    Err(ArtifactError::Source) => {
                        let mut a = base.as_object().unwrap().clone();
                        a.insert("unavailable".into(), Value::String("source_unavailable".into()));
                        artifacts.push(Value::Object(a));
                    }
                }
            }
            cache.push((run_id, payload.clone()));
            Ok(())
        })();
        if collected.is_err() {
            payload["unavailable"] = Value::String("source_unavailable".into());
        }

        let entity_id = format!("{WORKFLOW_FALLBACK_PREFIX}{}", drafts.len() + 1);
        let status = payload
            .get("run")
            .and_then(|r| get_str(r, "status"))
            .unwrap_or("unavailable");
        let mut parts: Vec<String> = vec![
            payload["name"].as_str().unwrap_or("Workflow").to_string(),
            format!("Workflow · {status}"),
        ];
        if let Some(s) = payload.get("summary").and_then(|s| s.as_str()) {
            parts.push(s.to_string());
        }
        if let Some(run) = payload.get("run") {
            if let Some(phases) = run.get("phases").and_then(|p| p.as_array()) {
                for phase in phases {
                    if let Some(n) = get_str(phase, "name") {
                        parts.push(n.to_string());
                    }
                }
            }
            if let Some(actors) = run.get("actors").and_then(|a| a.as_array()) {
                for actor in actors {
                    let name = get_str(actor, "name")
                        .or_else(|| get_str(actor, "siteId"))
                        .unwrap_or("");
                    parts.push(name.to_string());
                }
            }
        }
        if let Some(artifacts) = payload.get("artifacts").and_then(|a| a.as_array()) {
            for artifact in artifacts {
                let title = get_str(artifact, "title").unwrap_or("");
                if artifact.get("unavailable").is_some() {
                    parts.push(format!("{title} (未包含 / not included)"));
                } else {
                    parts.push(title.to_string());
                }
            }
        }
        if payload.get("unavailable").is_some() {
            parts.push("Workflow snapshot unavailable / 工作流快照不可用".into());
        }
        let text = parts.join("\n\n");

        next_row += 1;
        let tail = ConversationRow::AssistantText(AssistantTextRow {
            base: RowBase {
                row_id: next_row as f64,
                turn_id: producer.base().turn_id.clone(),
                entity_id: Some(entity_id.clone()),
                product_turn_id: Some(product_turn_id.clone()),
                visibility: None,
                created_at: captured_at,
                created_at_seq: next_row as f64,
                actions: None,
            },
            assistant_response_id: None,
            text,
            state: "complete".into(),
            model: None,
            feedback: None,
        });
        match tails.iter_mut().find(|(id, _)| *id == product_turn_id) {
            Some((_, v)) => v.push(tail),
            None => tails.push((product_turn_id.clone(), vec![tail])),
        }
        drafts.push(ShareContentDraft {
            version: if workflow_content_version(capabilities) >= 2 { 2 } else { 1 },
            entity_id,
            product_turn_id,
            captured_at,
            payload,
        });
    }

    let mut out_rows: Vec<ConversationRow> = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let skip = matches!(row, ConversationRow::UserInput(u) if u.origin == "workflowLaunch");
        if !skip {
            out_rows.push(row.clone());
        }
        let next_pt = rows.get(index + 1).and_then(|r| r.base().product_turn_id.as_ref());
        if row.base().product_turn_id.as_ref() != next_pt {
            if let Some(pt) = row.base().product_turn_id.clone() {
                if let Some((_, t)) = tails.iter().find(|(id, _)| *id == pt) {
                    out_rows.extend(t.iter().cloned());
                }
                out_rows.extend(
                    artifact_rows
                        .iter()
                        .filter(|a| a.base().product_turn_id.as_deref() == Some(pt.as_str()))
                        .cloned(),
                );
            }
        }
    }
    WorkflowSnapshotOutcome { rows: out_rows, drafts, bytes }
}
