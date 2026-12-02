use reev_hub::rows_bridge::HubRowsBridge;
use reev_protocol::hub::{Hub, HubConfig};
use reev_protocol::ws::ServerConfig;
use reev_services::conversation_share::bridge::*;
use std::sync::Arc;

fn hub() -> Hub {
    let server = ServerConfig {
        token: Arc::new("t".into()),
        allowed_origins: vec![],
        allow_missing_origin: true,
        allowed_hosts: vec![],
        host_caps: reev_protocol::handshake::HelloMessage::mobile_default_capabilities(),
        auth_rate: None,
    };
    Hub::new(HubConfig::new(server))
}

#[test]
fn rows_range_and_unsupported_workflow_reads() {
    let b = HubRowsBridge::new(hub());
    let r = b.rows_range(&RowsRangeParams { session_id: "s1".into(), before_row_id: None, limit: 50 }).unwrap();
    assert!(r.rows.is_empty() && !r.has_more);
    assert!(!r.at_log_epoch.is_empty());
    let e = b.rows_range(&RowsRangeParams { session_id: "s1".into(), before_row_id: None, limit: 201 }).unwrap_err();
    assert_eq!(e.code, "proto.invalidPayload");
    let e = b.workflow_runs(&WorkflowRunsParams { session_id: "s1".into(), limit: None }).unwrap_err();
    assert_eq!(e.code, "fault.service.notSupported");
    let t = RowTarget { row_id: 1, entity_id: "e1".into() };
    let e = b.attachment_stat(&AttachmentStatParams { session_id: "s1".into(), ref_: "r".into(), target: t, attachment_index: 0 }).unwrap_err();
    assert_eq!(e.code, "fault.attachment.shareStatNotAuthorized");
}
