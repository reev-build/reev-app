//! `ConversationRowsBridge` over the WS hub (the share pipeline's read port). rows/file changes/
//! attachment reads go through the same code paths as the `v4/conversation/*` wire queries;
//! workflow reads are `fault.service.notSupported` until the workflow crate exists.
use reev_protocol::hub::Hub;
use reev_services::conversation_share::bridge::*;
use reev_services::conversation_share::formatter::ShareError;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

pub struct HubRowsBridge {
    hub: Hub,
}

impl HubRowsBridge {
    pub fn new(hub: Hub) -> Self {
        Self { hub }
    }
    fn query<T: DeserializeOwned>(&self, method: &str, params: Value) -> Result<T, ShareError> {
        let v = self.hub.read_query(method, &params).map_err(|(c, m)| ShareError::new(&c, m))?;
        serde_json::from_value(v).map_err(|e| ShareError::new("fault.bridge.badResult", e.to_string()))
    }
}

fn unsupported<T>(what: &str) -> Result<T, ShareError> {
    Err(ShareError::new("fault.service.notSupported", format!("{what} needs the workflow runtime")))
}

fn to_value<P: serde::Serialize>(p: &P) -> Value {
    serde_json::to_value(p).unwrap_or(Value::Null)
}

impl ConversationRowsBridge for HubRowsBridge {
    fn rows_range(&self, p: &RowsRangeParams) -> Result<RowsRangeResult, ShareError> {
        if p.limit == 0 || p.limit > 200 {
            return Err(ShareError::new("proto.invalidPayload", "limit"));
        }
        let out = self
            .hub
            .rows_range_of(&p.session_id, p.before_row_id, p.limit as usize)
            .map_err(|(c, m)| ShareError::new(&c, m))?;
        serde_json::from_value(out).map_err(|e| ShareError::new("fault.bridge.badResult", e.to_string()))
    }
    fn file_changes(&self, p: &FileChangesParams) -> Result<FileChangesResult, ShareError> {
        self.query("v4/conversation/fileChanges", to_value(p))
    }
    fn attachment_read(&self, p: &AttachmentReadParams) -> Result<AttachmentReadResult, ShareError> {
        self.query("v4/conversation/attachmentRead", to_value(p))
    }
    fn attachment_stat(&self, p: &AttachmentStatParams) -> Result<AttachmentStatResult, ShareError> {
        self.query("v4/conversation/attachmentStat", to_value(p))
    }
    fn workflow_runs(&self, _: &WorkflowRunsParams) -> Result<WorkflowRunsResult, ShareError> {
        unsupported("workflowRuns")
    }
    fn workflow_run_events(&self, _: &WorkflowRunEventsParams) -> Result<WorkflowRunEventsResult, ShareError> {
        unsupported("workflowRunEvents")
    }
    fn workflow_run_artifacts(&self, _: &WorkflowRunArtifactsParams) -> Result<WorkflowRunArtifactsResult, ShareError> {
        unsupported("workflowRunArtifacts")
    }
    fn workflow_run_artifact_data(&self, _: &WorkflowRunArtifactDataParams) -> Result<WorkflowRunArtifactDataResult, ShareError> {
        unsupported("workflowRunArtifactData")
    }
    fn workflow_run_artifact_read(&self, _: &WorkflowRunArtifactReadParams) -> Result<WorkflowRunArtifactReadResult, ShareError> {
        unsupported("workflowRunArtifactRead")
    }
}

#[allow(dead_code)]
fn _shape() -> Value {
    json!({})
}
