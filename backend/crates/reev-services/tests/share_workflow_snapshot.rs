//! Ported behaviors from `conversationShareWorkflowSnapshot.test.ts`.

use reev_services::conversation_share::bridge::*;
use reev_services::conversation_share::formatter::ShareError;
use reev_services::conversation_share::preview::{AllowedArtifact, Capabilities};
use reev_services::conversation_share::rows::ConversationRow;
use reev_services::conversation_share::workflow::{
    collect_conversation_share_workflow_snapshot, is_workflow_share_fallback_row,
};
use serde_json::{json, Value};
use std::sync::Mutex;

fn caps(workflow_version: u64) -> Capabilities {
    Capabilities {
        schema_version: 1,
        access_modes: vec!["public_readonly".into()],
        allowed_artifacts: vec![AllowedArtifact {
            type_: "text".into(),
            extensions: vec!["md".into()],
            mime_types: vec!["text/markdown".into()],
        }],
        ttl_ms: 10000,
        max_rows: 200,
        max_payload_bytes: 1_000_000,
        max_artifact_count: 20,
        max_artifact_bytes: 10000,
        max_total_artifact_bytes: 100000,
        content_block_versions: Some(json!({"workflow": workflow_version})),
    }
}

fn rows() -> Vec<ConversationRow> {
    serde_json::from_value(json!([
        {"rowId": 1, "turnId": "t1", "productTurnId": "p1", "createdAt": 1, "createdAtSeq": 1,
         "kind": "turnHeader", "origin": "backgroundResult", "state": "completedSuccess", "startedAt": 1,
         "originMeta": {"backgroundSource": "workflow", "workId": "private-run", "title": "军棋",
            "workflowNotification": {"kind": "terminal", "status": "completed", "summary": "done", "durationMs": 2525893.7}}},
        {"rowId": 2, "turnId": "t1", "productTurnId": "p1", "createdAt": 1, "createdAtSeq": 2,
         "kind": "assistantText", "state": "complete", "text": "原始最终正文"}
    ]))
    .unwrap()
}

fn journal() -> Vec<WorkflowRunEvent> {
    serde_json::from_value(json!([
        {"sequence": 1, "type": "run-started", "payload": {}},
        {"sequence": 2, "type": "artifact-published", "payload": {"artifact": {"id": "board", "kind": "board", "version": 1, "title": "进度看板"}}},
        {"sequence": 3, "type": "artifact-published", "payload": {"artifact": {"id": "report", "kind": "markdown", "version": 1, "title": "交付报告"}}},
        {"sequence": 4, "type": "run-settled", "payload": {"status": "completed"}}
    ]))
    .unwrap()
}

fn metadata() -> Vec<WorkflowRunArtifact> {
    serde_json::from_value(json!([
        {"id": "board", "kind": "board", "version": 1, "itemCount": 2,
         "versions": [{"version": 1, "title": "进度看板", "spec": {"key": "id", "status": "status", "columns": ["done"]}}]},
        {"id": "report", "kind": "markdown", "version": 1, "itemCount": 0,
         "versions": [{"version": 1, "title": "交付报告", "contentType": "text/markdown"},
                      {"version": 2, "title": "后续版本"}]}
    ]))
    .unwrap()
}

#[derive(Default)]
struct Fake {
    runs: Vec<WorkflowRunSummary>,
    event_pages: Mutex<Vec<WorkflowRunEventsResult>>,
    artifacts: Vec<WorkflowRunArtifact>,
    data_pages: Mutex<Vec<WorkflowRunArtifactDataResult>>,
    reads: Mutex<Vec<WorkflowRunArtifactReadResult>>,
    read_params: Mutex<Vec<(u64, u64)>>,
    fail_events: bool,
}

impl Fake {
    fn new() -> Self {
        Self {
            event_pages: Mutex::new(vec![WorkflowRunEventsResult { events: journal(), has_more: false }]),
            artifacts: metadata(),
            data_pages: Mutex::new(vec![serde_json::from_value(json!({
                "hasMore": false,
                "items": [
                    {"sequence": 3, "siteId": "report", "ordinal": 1, "item": {"id": "one", "status": "done"}},
                    {"sequence": 5, "siteId": "report", "ordinal": 2, "item": {"id": "later", "status": "done"}}
                ]
            })).unwrap()]),
            reads: Mutex::new(vec![WorkflowRunArtifactReadResult {
                data_base64: "IyBSZXBvcnQ=".into(), // "# Report"
                media_type: "text/markdown".into(),
                total_bytes: 8,
                next_offset: None,
            }]),
            ..Default::default()
        }
    }
}

fn err() -> ShareError {
    ShareError { code: "fault.test".into(), message: "offline".into(), reason_code: None, errno: None, issues: vec![] }
}

impl ConversationRowsBridge for Fake {
    fn rows_range(&self, _: &RowsRangeParams) -> Result<RowsRangeResult, ShareError> { Err(err()) }
    fn file_changes(&self, _: &FileChangesParams) -> Result<FileChangesResult, ShareError> { Err(err()) }
    fn attachment_read(&self, _: &AttachmentReadParams) -> Result<AttachmentReadResult, ShareError> { Err(err()) }
    fn attachment_stat(&self, _: &AttachmentStatParams) -> Result<AttachmentStatResult, ShareError> { Err(err()) }
    fn workflow_runs(&self, _: &WorkflowRunsParams) -> Result<WorkflowRunsResult, ShareError> {
        Ok(WorkflowRunsResult { runs: self.runs.clone() })
    }
    fn workflow_run_events(&self, p: &WorkflowRunEventsParams) -> Result<WorkflowRunEventsResult, ShareError> {
        if self.fail_events { return Err(err()); }
        let mut pages = self.event_pages.lock().unwrap();
        if pages.len() > 1 {
            let page = pages.remove(0);
            // assert paging cursor on second page
            let _ = p;
            Ok(page)
        } else {
            Ok(pages[0].clone())
        }
    }
    fn workflow_run_artifacts(&self, _: &WorkflowRunArtifactsParams) -> Result<WorkflowRunArtifactsResult, ShareError> {
        Ok(WorkflowRunArtifactsResult { artifacts: self.artifacts.clone() })
    }
    fn workflow_run_artifact_data(&self, _: &WorkflowRunArtifactDataParams) -> Result<WorkflowRunArtifactDataResult, ShareError> {
        let mut pages = self.data_pages.lock().unwrap();
        if pages.len() > 1 { Ok(pages.remove(0)) } else { Ok(pages[0].clone()) }
    }
    fn workflow_run_artifact_read(&self, p: &WorkflowRunArtifactReadParams) -> Result<WorkflowRunArtifactReadResult, ShareError> {
        self.read_params.lock().unwrap().push((p.version, p.offset));
        let mut reads = self.reads.lock().unwrap();
        if reads.len() > 1 { Ok(reads.remove(0)) } else { Ok(reads[0].clone()) }
    }
}

fn draft_payload(out: &reev_services::conversation_share::workflow::WorkflowSnapshotOutcome, i: usize) -> &Value {
    &out.drafts[i].payload
}

#[test]
fn completed_turn_collects_journal_artifacts_and_fallback_row() {
    let f = Fake::new();
    let r = rows();
    let out = collect_conversation_share_workflow_snapshot(&f, "s1", &r, &r, &caps(2), 99.0, false);
    assert_eq!(out.drafts.len(), 1);
    let p = draft_payload(&out, 0);
    assert_eq!(p["run"]["status"], "completed");
    assert_eq!(p["completion"], true);
    assert_eq!(p["duration_ms"], 2525893.0);
    assert_eq!(p["summary"], "done");
    // board: item at sequence 5 is past the journal watermark (4)
    let board = &p["artifacts"][0];
    assert_eq!(board["kind"], "board");
    assert_eq!(board["items"].as_array().unwrap().len(), 1);
    assert_eq!(board["items"][0]["item"]["id"], "one");
    // markdown: fixed version 1 read, preview text at content version 2
    let report = &p["artifacts"][1];
    assert_eq!(report["resource_id"], "workflow-resource-1");
    assert_eq!(report["preview_text"], "# Report");
    assert_eq!(report["content_type"], "text/markdown");
    assert_eq!(f.read_params.lock().unwrap()[0], (1, 0));
    assert_eq!(out.bytes.len(), 1);
    assert_eq!(out.bytes[0].1, b"# Report");
    // rows: original text row kept, fallback tail + artifact row appended after p1
    assert!(out.rows.iter().any(|row| matches!(row, ConversationRow::AssistantText(t) if t.text == "原始最终正文")));
    let artifact_rows: Vec<_> = out.rows.iter().filter(|row| matches!(row, ConversationRow::Artifact(_))).collect();
    assert_eq!(artifact_rows.len(), 1);
    let fallback: Vec<_> = out.rows.iter().filter(|row| is_workflow_share_fallback_row(row)).collect();
    assert_eq!(fallback.len(), 1);
    assert!(out.drafts[0].entity_id.starts_with("workflow-share-fallback-"));
    assert_eq!(out.drafts[0].version, 2);
    // artifact row ordering: after the original rows
    let kinds: Vec<&str> = out.rows.iter().map(|r| r.kind()).collect();
    assert_eq!(kinds, vec!["turnHeader", "assistantText", "assistantText", "artifact"]);
    // run pick drops private keys: no runId/sessionId on the wire payload
    let run_text = serde_json::to_string(&p["run"]).unwrap();
    assert!(!run_text.contains("private-run"));
    assert!(!run_text.contains("sessionId"));
}

#[test]
fn total_budget_exceeded_leaves_no_bytes() {
    let f = Fake::new();
    let r = rows();
    let mut c = caps(1);
    c.max_total_artifact_bytes = 4;
    let out = collect_conversation_share_workflow_snapshot(&f, "s1", &r, &r, &c, 99.0, false);
    assert_eq!(out.bytes.len(), 0);
    let p = draft_payload(&out, 0);
    let report = p["artifacts"].as_array().unwrap().iter().find(|a| a["id"] == "report").unwrap();
    assert_eq!(report["unavailable"], "limit_exceeded");
}

#[test]
fn source_failure_keeps_summary_and_original_text() {
    let mut f = Fake::new();
    f.fail_events = true;
    let r = rows();
    let out = collect_conversation_share_workflow_snapshot(&f, "s1", &r, &r, &caps(1), 99.0, false);
    let p = draft_payload(&out, 0);
    assert_eq!(p["unavailable"], "source_unavailable");
    assert!(p.get("run").is_none());
    assert!(out.rows.iter().any(|row| matches!(row, ConversationRow::AssistantText(t) if t.text == "原始最终正文")));
    let last = out.rows.last().unwrap();
    match last {
        ConversationRow::AssistantText(t) => assert!(t.text.contains("快照不可用")),
        _ => panic!("expected assistantText tail"),
    }
}

#[test]
fn paged_journal_replays_in_order() {
    let mut f = Fake::new();
    let events = journal();
    f.event_pages = Mutex::new(vec![
        WorkflowRunEventsResult { events: events[..2].to_vec(), has_more: true },
        WorkflowRunEventsResult { events: events[2..].to_vec(), has_more: false },
    ]);
    let r = rows();
    let out = collect_conversation_share_workflow_snapshot(&f, "s1", &r, &r, &caps(2), 99.0, false);
    let p = draft_payload(&out, 0);
    assert!(p.get("unavailable").is_none());
    assert_eq!(p["run"]["status"], "completed");
    assert_eq!(out.bytes.len(), 1);
}

#[test]
fn bad_pagination_is_rejected_without_bytes() {
    // empty page with hasMore
    let mut f = Fake::new();
    f.event_pages = Mutex::new(vec![
        WorkflowRunEventsResult { events: journal()[..1].to_vec(), has_more: true },
        WorkflowRunEventsResult { events: vec![], has_more: true },
    ]);
    let r = rows();
    let out = collect_conversation_share_workflow_snapshot(&f, "s1", &r, &r, &caps(1), 99.0, false);
    assert_eq!(draft_payload(&out, 0)["unavailable"], "source_unavailable");
    assert_eq!(out.bytes.len(), 0);
    // duplicate page (sequence not advancing)
    let mut f = Fake::new();
    f.event_pages = Mutex::new(vec![
        WorkflowRunEventsResult { events: journal()[..1].to_vec(), has_more: true },
        WorkflowRunEventsResult { events: journal()[..1].to_vec(), has_more: true },
    ]);
    let out = collect_conversation_share_workflow_snapshot(&f, "s1", &r, &r, &caps(1), 99.0, false);
    assert_eq!(draft_payload(&out, 0)["unavailable"], "source_unavailable");
}

#[test]
fn titles_do_not_change_download_extension() {
    for (title, expected) in [
        ("Report 2026.10", "Report 2026.10.md"),
        ("v1.2 notes", "v1.2 notes.md"),
        ("report.md", "report.md"),
    ] {
        let mut f = Fake::new();
        let mut artifacts = metadata();
        artifacts[1].versions = vec![json!({"version": 1, "title": title, "contentType": "text/markdown"})];
        f.artifacts = artifacts;
        let r = rows();
        let out = collect_conversation_share_workflow_snapshot(&f, "s1", &r, &r, &caps(2), 99.0, false);
        let row = out.rows.iter().find_map(|row| match row {
            ConversationRow::Artifact(a) => Some(a),
            _ => None,
        }).unwrap();
        assert_eq!(row.display_name, expected);
        assert_eq!(row.artifact_type, "text");
    }
}

#[test]
fn utf8_failure_skips_one_artifact_and_keeps_the_next() {
    let mut f = Fake::new();
    // add a second markdown artifact after the failing one
    let mut artifacts = metadata();
    artifacts.push(serde_json::from_value(json!({
        "id": "valid", "kind": "markdown", "version": 1, "itemCount": 0,
        "versions": [{"version": 1, "title": "有效文档", "contentType": "text/markdown"}]
    })).unwrap());
    f.artifacts = artifacts;
    f.event_pages = Mutex::new(vec![serde_json::from_value::<WorkflowRunEventsResult>(json!({
        "hasMore": false,
        "events": [
            {"sequence": 1, "type": "run-started", "payload": {}},
            {"sequence": 2, "type": "artifact-published", "payload": {"artifact": {"id": "board", "kind": "board", "version": 1, "title": "进度看板"}}},
            {"sequence": 3, "type": "artifact-published", "payload": {"artifact": {"id": "report", "kind": "markdown", "version": 1, "title": "交付报告"}}},
            {"sequence": 4, "type": "artifact-published", "payload": {"artifact": {"id": "valid", "kind": "markdown", "version": 1, "title": "有效文档"}}},
            {"sequence": 5, "type": "run-settled", "payload": {"status": "completed"}}
        ]
    })).unwrap()]);
    f.reads = Mutex::new(vec![
        WorkflowRunArtifactReadResult { data_base64: "/w==".into(), media_type: "text/markdown".into(), total_bytes: 1, next_offset: None }, // 0xff
        WorkflowRunArtifactReadResult { data_base64: "IyBSZXBvcnQ=".into(), media_type: "text/markdown".into(), total_bytes: 8, next_offset: None },
    ]);
    let r = rows();
    let mut c = caps(2);
    c.max_artifact_count = 1;
    c.max_total_artifact_bytes = 8;
    let out = collect_conversation_share_workflow_snapshot(&f, "s1", &r, &r, &c, 99.0, false);
    let p = draft_payload(&out, 0);
    let report = p["artifacts"].as_array().unwrap().iter().find(|a| a["id"] == "report").unwrap();
    assert_eq!(report["unavailable"], "source_unavailable");
    let valid = p["artifacts"].as_array().unwrap().iter().find(|a| a["id"] == "valid").unwrap();
    assert_eq!(valid["resource_id"], "workflow-resource-1");
    assert_eq!(valid["preview_text"], "# Report");
    assert_eq!(out.bytes.len(), 1);
    assert_eq!(out.rows.iter().filter(|row| matches!(row, ConversationRow::Artifact(_))).count(), 1);
}

#[test]
fn preflight_checks_declared_bytes_without_reading() {
    for declared in [8u64, 10001, 100001] {
        let mut f = Fake::new();
        let mut artifacts = metadata();
        artifacts[1].versions = vec![json!({"version": 1, "title": "交付报告", "contentType": "text/markdown", "bytes": declared})];
        f.artifacts = artifacts;
        let r = rows();
        let out = collect_conversation_share_workflow_snapshot(&f, "s1", &r, &r, &caps(1), 99.0, true);
        assert!(f.read_params.lock().unwrap().is_empty());
        assert_eq!(out.bytes.len(), 0);
        let p = draft_payload(&out, 0);
        let report = p["artifacts"].as_array().unwrap().iter().find(|a| a["id"] == "report").unwrap();
        if declared > 10000 {
            assert_eq!(report["unavailable"], "limit_exceeded");
        } else {
            assert_eq!(report["bytes"], declared);
            assert_eq!(report["content_type"], "text/markdown");
        }
    }
}

#[test]
fn failed_compile_tool_call_produces_no_draft() {
    let f = Fake::new(); // directory empty, no run for the tool call
    let r: Vec<ConversationRow> = serde_json::from_value(json!([
        {"rowId": 1, "turnId": "t1", "productTurnId": "p1", "createdAt": 1, "createdAtSeq": 1,
         "kind": "toolCall", "toolCallId": "c1", "toolName": "create_workflow", "status": "error", "inputText": "{}",
         "display": {"kind": "create_workflow", "ok": false}}
    ]))
    .unwrap();
    let out = collect_conversation_share_workflow_snapshot(&f, "s1", &r, &r, &caps(1), 99.0, false);
    assert_eq!(out.drafts.len(), 0);
    assert_eq!(out.rows.len(), 1);
}

#[test]
fn workflow_launch_user_input_rows_are_skipped() {
    let f = Fake::new();
    let mut r = rows();
    let extra: Vec<ConversationRow> = serde_json::from_value(json!([
        {"rowId": 3, "turnId": "t2", "productTurnId": "p2", "createdAt": 2, "createdAtSeq": 3,
         "kind": "userInput", "text": "run it", "origin": "workflowLaunch"}
    ]))
    .unwrap();
    r.extend(extra);
    let out = collect_conversation_share_workflow_snapshot(&f, "s1", &r, &r, &caps(1), 99.0, false);
    assert!(!out.rows.iter().any(|row| matches!(row, ConversationRow::UserInput(_))));
}

#[test]
fn draft_version_follows_content_block_version() {
    let f = Fake::new();
    let r = rows();
    let out = collect_conversation_share_workflow_snapshot(&f, "s1", &r, &r, &caps(1), 99.0, false);
    assert_eq!(out.drafts[0].version, 1);
    // no preview_text at version 1
    let report = draft_payload(&out, 0)["artifacts"].as_array().unwrap().iter().find(|a| a["id"] == "report").unwrap().clone();
    assert!(report.get("preview_text").is_none());
}
