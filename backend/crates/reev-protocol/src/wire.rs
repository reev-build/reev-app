//! Physical wire frames (wire version 3). A logical topic frame is sent as one `complete`
//! frame or, if it does not fit the physical limit, as `fragment`s cut on the UTF-8 byte stream.
//!
//! Note: `fragment` wire frames carry no `fromSeq`/`toSeq`. Seq bounds live only on the logical
//! frame, so they are known to a client once the logical frame is reassembled; a client must not
//! advance its seq watermark from individual fragments.
use crate::{limits, PROTOCOL_VERSION};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeliveryKind {
    Initial,
    Online,
    Recovery,
}

impl DeliveryKind {
    pub fn parse(v: &Value) -> Option<Self> {
        match v.as_str()? {
            "initial" => Some(Self::Initial),
            "online" => Some(Self::Online),
            "recovery" => Some(Self::Recovery),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checksum {
    pub algorithm: String,
    pub value: String,
}

impl Checksum {
    pub fn crc32(value: String) -> Self {
        Self {
            algorithm: "crc32".into(),
            value,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum WireFrame {
    #[serde(rename_all = "camelCase")]
    Complete {
        wire_version: u32,
        delivery_kind: DeliveryKind,
        logical_frame_id: String,
        logical_frame_ordinal: u64,
        topic: String,
        subscription_id: String,
        frame: Value,
    },
    #[serde(rename_all = "camelCase")]
    Fragment {
        wire_version: u32,
        delivery_kind: DeliveryKind,
        logical_frame_id: String,
        logical_frame_ordinal: u64,
        topic: String,
        subscription_id: String,
        fragment_index: u64,
        fragment_count: u64,
        logical_bytes: u64,
        checksum: Checksum,
        data_base64: String,
    },
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("{0}")]
pub struct WireSchemaError(pub &'static str);

impl WireFrame {
    pub fn topic(&self) -> &str {
        match self {
            Self::Complete { topic, .. } | Self::Fragment { topic, .. } => topic,
        }
    }
    pub fn subscription_id(&self) -> &str {
        match self {
            Self::Complete {
                subscription_id, ..
            }
            | Self::Fragment {
                subscription_id, ..
            } => subscription_id,
        }
    }

    /// Strict schema check (fail-closed), mirroring `createTopicWireFrameSchema` refinements.
    pub fn validate(&self) -> Result<(), WireSchemaError> {
        match self {
            Self::Complete {
                wire_version,
                logical_frame_id,
                logical_frame_ordinal,
                topic,
                subscription_id,
                frame,
                ..
            } => {
                if *wire_version != PROTOCOL_VERSION {
                    return Err(WireSchemaError("wireVersion"));
                }
                if logical_frame_id.is_empty() || topic.is_empty() || subscription_id.is_empty() {
                    return Err(WireSchemaError("empty id"));
                }
                if *logical_frame_ordinal < 1 || *logical_frame_ordinal > (1u64 << 53) - 1 {
                    return Err(WireSchemaError("logicalFrameOrdinal"));
                }
                if frame.get("topic").and_then(Value::as_str) != Some(topic) {
                    return Err(WireSchemaError(
                        "complete wire topic must match logical frame topic",
                    ));
                }
                if frame.get("subscriptionId").and_then(Value::as_str) != Some(subscription_id) {
                    return Err(WireSchemaError(
                        "complete wire subscriptionId must match logical frame subscriptionId",
                    ));
                }
                Ok(())
            }
            Self::Fragment {
                wire_version,
                logical_frame_id,
                logical_frame_ordinal,
                topic,
                subscription_id,
                fragment_index,
                fragment_count,
                logical_bytes,
                checksum,
                data_base64,
                ..
            } => {
                if *wire_version != PROTOCOL_VERSION {
                    return Err(WireSchemaError("wireVersion"));
                }
                if logical_frame_id.is_empty() || topic.is_empty() || subscription_id.is_empty() {
                    return Err(WireSchemaError("empty id"));
                }
                if *logical_frame_ordinal < 1 {
                    return Err(WireSchemaError("logicalFrameOrdinal"));
                }
                if *fragment_count < 1 || *fragment_count as usize > limits::ASSEMBLY_MAX_FRAGMENTS
                {
                    return Err(WireSchemaError("fragmentCount"));
                }
                if *logical_bytes < 1 {
                    return Err(WireSchemaError("logicalBytes"));
                }
                if checksum.algorithm != "crc32"
                    || checksum.value.len() != 8
                    || !checksum
                        .value
                        .bytes()
                        .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
                {
                    return Err(WireSchemaError("checksum"));
                }
                if !crate::binary::is_valid_base64(data_base64) {
                    return Err(WireSchemaError("dataBase64"));
                }
                if fragment_index >= fragment_count {
                    return Err(WireSchemaError(
                        "fragmentIndex must be smaller than fragmentCount",
                    ));
                }
                if fragment_count > logical_bytes {
                    return Err(WireSchemaError("fragmentCount cannot exceed logicalBytes"));
                }
                Ok(())
            }
        }
    }

    /// Strict parse from untrusted JSON: unknown keys are rejected, then the schema is validated.
    pub fn from_value(v: &Value) -> Result<Self, WireSchemaError> {
        let o = v.as_object().ok_or(WireSchemaError("not an object"))?;
        let allowed: &[&str] = match o.get("kind").and_then(Value::as_str) {
            Some("complete") => &[
                "wireVersion",
                "kind",
                "deliveryKind",
                "logicalFrameId",
                "logicalFrameOrdinal",
                "topic",
                "subscriptionId",
                "frame",
            ],
            Some("fragment") => &[
                "wireVersion",
                "kind",
                "deliveryKind",
                "logicalFrameId",
                "logicalFrameOrdinal",
                "topic",
                "subscriptionId",
                "fragmentIndex",
                "fragmentCount",
                "logicalBytes",
                "checksum",
                "dataBase64",
            ],
            _ => return Err(WireSchemaError("kind")),
        };
        if o.keys().any(|k| !allowed.contains(&k.as_str())) {
            return Err(WireSchemaError("unknown key"));
        }
        let w: WireFrame =
            serde_json::from_value(v.clone()).map_err(|_| WireSchemaError("shape"))?;
        w.validate()?;
        Ok(w)
    }

    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).expect("wire frame serializes")
    }
}

/// Byte length of the UTF-8 JSON encoding of `v` (same as the TS `utf8JsonByteLength`).
pub fn utf8_json_len(v: &Value) -> usize {
    serde_json::to_vec(v).map(|b| b.len()).unwrap_or(usize::MAX)
}
