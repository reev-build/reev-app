//! Wire encoder: choose `complete` when the measured physical frame fits, otherwise fragment
//! the UTF-8 JSON bytes with a binary-searched chunk size.
use crate::binary::{base64_encode, crc32_hex};
use crate::limits;
use crate::wire::{utf8_json_len, Checksum, DeliveryKind, WireFrame};
use crate::PROTOCOL_VERSION;
use serde_json::{json, Value};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("{0}")]
pub struct EncodeError(pub String);

impl EncodeError {
    pub fn reason_code(&self) -> &str {
        &self.0
    }
}

pub struct EncodeOptions<'a> {
    pub delivery_kind: DeliveryKind,
    pub topic: String,
    pub subscription_id: String,
    pub logical_frame_id: String,
    pub logical_frame_ordinal: u64,
    pub max_physical_frame_bytes: Option<usize>,
    pub max_assembly_bytes: Option<usize>,
    pub measure: &'a dyn Fn(&WireFrame) -> usize,
}

fn hard_bound(v: Option<usize>, max: usize, name: &str) -> Result<usize, EncodeError> {
    match v {
        None => Ok(max),
        Some(0) => Err(EncodeError(format!("proto.invalidLimit.{name}"))),
        Some(n) => Ok(n.min(max)),
    }
}

fn vql_len(mut v: usize) -> usize {
    let mut n = 1;
    v >>= 7;
    while v > 0 {
        n += 1;
        v >>= 7;
    }
    n
}

/// Measured size of one topic notification across the three carriers (CLI NDJSON line,
/// channel socket, mobile relay). `max` is the conservative budget the encoder uses.
pub struct EnvelopeBytes {
    pub cli_ndjson: usize,
    pub channel_socket: usize,
    pub mobile_relay: usize,
}
impl EnvelopeBytes {
    /// REEV carries one JSON WS text message per wire frame (no mobile relay), so the physical
    /// budget is the NDJSON-equivalent size. Deviation from the reference, which also budgets
    /// the relay carrier (`max`).
    pub fn reev_carrier(&self) -> usize {
        self.cli_ndjson
    }
    pub fn max(&self) -> usize {
        self.cli_ndjson
            .max(self.channel_socket)
            .max(self.mobile_relay)
    }
}

pub fn measure_topic_notification_envelope_bytes(wire: &Value) -> EnvelopeBytes {
    let cli = utf8_json_len(&json!({"method": "v4/conversation/frame", "params": wire})) + 1;
    let wire_json = utf8_json_len(wire);
    let max_id_json = (9007199254740991u64).to_string().len();
    let max_id_ser = 1 + vql_len(max_id_json) + max_id_json;
    let header = 1 + vql_len(2) + 1 + vql_len(204) + max_id_ser;
    let payload = header + 1 + vql_len(wire_json) + wire_json;
    let channel_socket = payload + 13;
    let b64 = 4 * payload.div_ceil(3);
    let tid = "x".repeat(limits::TRANSPORT_ENVELOPE_ID_MAX_CHARS);
    let fixed = utf8_json_len(&json!({
        "type":"data",
        "payload":{"zcode_type":"rpc-frame","bridgeSessionId":tid,"bridgeGeneration":9007199254740991u64,
                   "recoveryId":tid,"seq":9007199254740991u64,"dataBase64":""},
        "client_ts":9007199254740991u64,"server_ts":9007199254740991u64
    }));
    EnvelopeBytes {
        cli_ndjson: cli,
        channel_socket,
        mobile_relay: fixed + b64,
    }
}

/// Default measure: the conservative three-carrier budget.
pub fn default_measure(w: &WireFrame) -> usize {
    measure_topic_notification_envelope_bytes(&w.to_value()).reev_carrier()
}

fn fragment(
    o: &EncodeOptions,
    index: u64,
    count: u64,
    logical_bytes: u64,
    checksum: &Checksum,
    data: String,
) -> WireFrame {
    WireFrame::Fragment {
        wire_version: PROTOCOL_VERSION,
        delivery_kind: o.delivery_kind,
        logical_frame_id: o.logical_frame_id.clone(),
        logical_frame_ordinal: o.logical_frame_ordinal,
        topic: o.topic.clone(),
        subscription_id: o.subscription_id.clone(),
        fragment_index: index,
        fragment_count: count,
        logical_bytes,
        checksum: checksum.clone(),
        data_base64: data,
    }
}

pub fn encode_topic_wire_frames(
    frame: &Value,
    o: &EncodeOptions,
) -> Result<Vec<WireFrame>, EncodeError> {
    let max_phys = hard_bound(
        o.max_physical_frame_bytes,
        limits::MAX_FRAME_BYTES,
        "maxPhysicalFrameBytes",
    )?;
    let max_asm = hard_bound(
        o.max_assembly_bytes,
        limits::ASSEMBLY_MAX_BYTES,
        "maxAssemblyBytes",
    )?;
    let logical = serde_json::to_vec(frame)
        .map_err(|_| EncodeError("proto.frameAssemblyInvalidJson".into()))?;
    if logical.len() > max_asm {
        return Err(EncodeError("proto.frameAssemblyTooLarge".into()));
    }
    let complete = WireFrame::Complete {
        wire_version: PROTOCOL_VERSION,
        delivery_kind: o.delivery_kind,
        logical_frame_id: o.logical_frame_id.clone(),
        logical_frame_ordinal: o.logical_frame_ordinal,
        topic: o.topic.clone(),
        subscription_id: o.subscription_id.clone(),
        frame: frame.clone(),
    };
    if (o.measure)(&complete) <= max_phys {
        return Ok(vec![complete]);
    }
    let checksum = Checksum::crc32(crc32_hex(&logical));
    let lb = logical.len() as u64;
    // Binary search the largest chunk whose worst-case envelope still fits.
    let (mut low, mut high, mut best) = (1usize, logical.len().min(max_phys), 0usize);
    while low <= high {
        let cand = (low + high) / 2;
        let w = fragment(
            o,
            lb.saturating_sub(1),
            lb,
            lb,
            &checksum,
            "A".repeat(4 * cand.div_ceil(3)),
        );
        if (o.measure)(&w) <= max_phys {
            best = cand;
            low = cand + 1
        } else {
            high = cand - 1
        }
    }
    if best < 1 {
        return Err(EncodeError("proto.frameEnvelopeTooLarge".into()));
    }
    let count = logical.len().div_ceil(best);
    if count > limits::ASSEMBLY_MAX_FRAGMENTS {
        return Err(EncodeError("proto.frameFragmentCountExceeded".into()));
    }
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let s = i * best;
        let e = (s + best).min(logical.len());
        let w = fragment(
            o,
            i as u64,
            count as u64,
            lb,
            &checksum,
            base64_encode(&logical[s..e]),
        );
        if (o.measure)(&w) > max_phys {
            return Err(EncodeError("proto.frameEnvelopeTooLarge".into()));
        }
        out.push(w);
    }
    Ok(out)
}
