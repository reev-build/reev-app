#![allow(dead_code)]
use reev_protocol::codec::{
    encode_topic_wire_frames, measure_topic_notification_envelope_bytes, EncodeOptions,
};
use reev_protocol::frame::is_valid_conversation_frame;
use reev_protocol::wire::{DeliveryKind, WireFrame};
use serde_json::{json, Value};

pub const TOPIC: &str = "conversation/session-wire";
pub const SUB: &str = "sub-wire";

pub fn fixture(name: &str) -> Value {
    let p = format!("{}/tests/fixtures/{}", env!("CARGO_MANIFEST_DIR"), name);
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

pub fn delta_frame(append: &str) -> Value {
    json!({"topic": TOPIC, "subscriptionId": SUB, "fromSeq": 10, "toSeq": 11, "sentAt": 1700000000000u64,
      "payload": {"kind": "deltas", "deltas": [{"op": "row.delta", "rowId": 1, "path": "text", "append": append}]}})
}

pub fn cli_bytes(w: &WireFrame) -> usize {
    measure_topic_notification_envelope_bytes(&w.to_value()).cli_ndjson
}

pub fn encode(frame: &Value, id: &str, max: Option<usize>) -> Vec<WireFrame> {
    encode_topic_wire_frames(
        frame,
        &EncodeOptions {
            delivery_kind: DeliveryKind::Online,
            topic: TOPIC.into(),
            subscription_id: SUB.into(),
            logical_frame_id: id.into(),
            logical_frame_ordinal: 1,
            max_physical_frame_bytes: max,
            max_assembly_bytes: None,
            measure: &cli_bytes,
        },
    )
    .unwrap()
}

pub fn valid(v: &Value) -> bool {
    is_valid_conversation_frame(v)
}

pub fn snapshot_frame(title: &str, sub: &str, seq: u64, epoch: &str) -> Value {
    json!({"topic": TOPIC, "subscriptionId": sub, "fromSeq": 0, "toSeq": seq, "sentAt": 1700000000000u64,
      "payload": {"kind": "snapshot", "snapshot": snapshot(title, seq, epoch)}})
}

pub fn snapshot(title: &str, seq: u64, epoch: &str) -> Value {
    json!({"protocolVersion": 1, "sessionId": "session-wire", "logEpoch": epoch, "seq": seq, "revision": 1,
      "control": {"phase": "running", "sessionEnded": false, "canStop": true, "stopState": "stoppable", "stopTargetKind": "assistant",
        "activeWorks": [{"kind": "primaryTurn", "startedAt": 1000}], "lastError": null, "apiRetry": null},
      "availability": {"fork": {"allowed": true}, "compact": {"allowed": true}, "switchModelConfig": {"allowed": true},
        "setFollowupMode": {"allowed": true}, "queueEdit": {"allowed": true}, "sendQueuedNow": {"allowed": true},
        "pauseGoal": {"allowed": false, "reasonCode": "guard.noGoal"}, "resumeGoal": {"allowed": false, "reasonCode": "guard.noGoal"}},
      "inputRouting": {"mode": "enqueue"},
      "meta": {"title": title, "titleSource": "custom"},
      "config": {"provider": "glm", "model": "glm-5", "thought": "medium", "thoughtLevels": [], "followupMode": "queue", "mode": "build"},
      "modelTransition": null,
      "usage": {"contextWindow": {"usedTokens": 0, "maxTokens": 200000, "autoCompactThresholdTokens": null},
        "cumulative": {"inputTokens": 0, "outputTokens": 0, "cacheReadTokens": 0, "cacheWriteTokens": 0}},
      "queue": {"items": [], "autoDrain": true}, "pendingInteractions": [], "pendingCommands": [], "backgroundWorks": [],
      "workspaceHookAdmission": null, "goal": null, "plan": null,
      "rows": {"window": [], "totalCount": 0, "firstRowId": null}})
}
