//! Incremental wire assembler (state machine) and one-shot reassembly.
//! Inputs are untrusted JSON candidates; every outcome is either a validated logical frame or
//! a typed fault with a stable `proto.*` reason code.
use crate::binary::{base64_decode, crc32_hex};
use crate::codec::measure_topic_notification_envelope_bytes;
use crate::limits;
use crate::wire::{utf8_json_len, DeliveryKind};
use serde_json::Value;
use std::collections::HashMap;

pub const WIRE_FAULT_INVALID_PAYLOAD: &str = "proto.frameAssemblyInvalidPayload";
pub const SUBSCRIPTION_CONTENT_REJECTED: &str = "fault.subscription.contentRejected";

/// Schema-rejected content will be rejected again on re-delivery. Only this code is deterministic.
pub fn is_deterministic_content_fault(reason: Option<&str>) -> bool {
    reason == Some(WIRE_FAULT_INVALID_PAYLOAD)
}

/// Frame-schema check supplied by the topic (conversation, sessions-index, workspace-config).
pub type FrameValidator = dyn Fn(&Value) -> bool;

#[derive(Debug, Clone, PartialEq)]
pub struct Fault {
    pub delivery_kind: Option<DeliveryKind>,
    pub reason_code: String,
    pub logical_frame_id: String,
    pub logical_frame_ordinal: u64,
    pub topic: String,
    pub subscription_id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AssemblyEvent {
    Complete {
        frame: Value,
        delivery_kind: DeliveryKind,
    },
    Fault(Fault),
}

#[derive(Debug, Clone, Default)]
pub struct AssemblerOptions {
    pub max_assembly_bytes: Option<usize>,
    pub max_fragments: Option<usize>,
    pub max_concurrent: Option<usize>,
    pub max_staged_bytes: Option<usize>,
    pub timeout_ms: Option<u64>,
    pub max_physical_frame_bytes: Option<usize>,
}

struct Assembly {
    kind: DeliveryKind,
    id: String,
    ordinal: u64,
    topic: String,
    sub: String,
    count: usize,
    logical_bytes: usize,
    checksum: String,
    frags: Vec<Option<Vec<u8>>>,
    received: usize,
    decoded: usize,
    first_seen: u64,
}

#[derive(Clone)]
struct Settled {
    id: String,
    ordinal: u64,
}

const COMPLETE_KEYS: &[&str] = &[
    "wireVersion",
    "kind",
    "deliveryKind",
    "logicalFrameId",
    "logicalFrameOrdinal",
    "topic",
    "subscriptionId",
    "frame",
];
const FRAGMENT_KEYS: &[&str] = &[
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
];

fn only_keys(v: &serde_json::Map<String, Value>, allowed: &[&str]) -> bool {
    v.keys().all(|k| allowed.contains(&k.as_str()))
}
fn route(topic: &str, sub: &str) -> String {
    format!("{topic}\0{sub}")
}
fn clamp(v: Option<usize>, max: usize) -> usize {
    v.filter(|n| *n > 0).map_or(max, |n| n.min(max))
}

struct Cand<'a> {
    kind_complete: bool,
    id: &'a str,
    ordinal: u64,
    topic: &'a str,
    sub: &'a str,
    delivery: Option<DeliveryKind>,
    raw: &'a serde_json::Map<String, Value>,
}

pub struct Assembler<'v> {
    validator: &'v FrameValidator,
    assemblies: HashMap<String, Assembly>,
    settled: HashMap<String, Settled>,
    staged: usize,
    max_asm: usize,
    max_frags: usize,
    max_conc: usize,
    max_staged: usize,
    timeout_ms: u64,
    max_phys: usize,
}

impl<'v> Assembler<'v> {
    pub fn new(validator: &'v FrameValidator, o: AssemblerOptions) -> Self {
        Self {
            validator,
            assemblies: HashMap::new(),
            settled: HashMap::new(),
            staged: 0,
            max_asm: clamp(o.max_assembly_bytes, limits::ASSEMBLY_MAX_BYTES),
            max_frags: clamp(o.max_fragments, limits::ASSEMBLY_MAX_FRAGMENTS),
            max_conc: clamp(o.max_concurrent, limits::ASSEMBLY_MAX_CONCURRENT),
            max_staged: clamp(o.max_staged_bytes, limits::ASSEMBLY_MAX_STAGED_BYTES),
            timeout_ms: clamp(
                o.timeout_ms.map(|v| v as usize),
                limits::ASSEMBLY_TIMEOUT_MS as usize,
            ) as u64,
            max_phys: clamp(o.max_physical_frame_bytes, limits::MAX_FRAME_BYTES),
        }
    }

    pub fn stats(&self) -> (usize, usize) {
        (self.assemblies.len(), self.staged)
    }

    pub fn next_expiry_at(&self) -> Option<u64> {
        self.assemblies
            .values()
            .map(|a| a.first_seen + self.timeout_ms)
            .min()
    }

    fn fault(
        delivery: Option<DeliveryKind>,
        id: &str,
        ordinal: u64,
        topic: &str,
        sub: &str,
        reason: &str,
    ) -> AssemblyEvent {
        AssemblyEvent::Fault(Fault {
            delivery_kind: delivery,
            reason_code: reason.into(),
            logical_frame_id: id.into(),
            logical_frame_ordinal: ordinal,
            topic: topic.into(),
            subscription_id: sub.into(),
        })
    }
    fn fault_c(c: &Cand, reason: &str) -> AssemblyEvent {
        Self::fault(c.delivery, c.id, c.ordinal, c.topic, c.sub, reason)
    }
    fn fault_a(a: &Assembly, reason: &str) -> AssemblyEvent {
        Self::fault(Some(a.kind), &a.id, a.ordinal, &a.topic, &a.sub, reason)
    }

    fn release(&mut self, key: &str) -> Option<Assembly> {
        let a = self.assemblies.remove(key)?;
        self.staged -= a.decoded;
        Some(a)
    }
    fn settle(&mut self, key: &str, id: &str, ordinal: u64) {
        if let Some(p) = self.settled.get(key) {
            if p.ordinal > ordinal {
                return;
            }
        }
        self.settled.insert(
            key.into(),
            Settled {
                id: id.into(),
                ordinal,
            },
        );
    }
    fn release_and_settle(&mut self, key: &str, id: &str, ordinal: u64) {
        if let Some(a) = self.assemblies.get(key) {
            if a.ordinal == ordinal && a.id == id {
                self.release(key);
            }
        }
        self.settle(key, id, ordinal);
    }
    fn drop_settle(&mut self, key: &str) {
        if let Some(a) = self.release(key) {
            self.settle(key, &a.id, a.ordinal);
        }
    }

    pub fn expire(&mut self, now: u64) -> Vec<AssemblyEvent> {
        let keys: Vec<String> = self
            .assemblies
            .iter()
            .filter(|(_, a)| now.saturating_sub(a.first_seen) >= self.timeout_ms)
            .map(|(k, _)| k.clone())
            .collect();
        let mut ev = vec![];
        for k in keys {
            if let Some(a) = self.release(&k) {
                self.settle(&k, &a.id, a.ordinal);
                ev.push(Self::fault_a(&a, "proto.frameAssemblyTimedOut"));
            }
        }
        ev
    }

    /// Forget a route entirely (unsubscribe).
    pub fn discard(&mut self, topic: &str, sub: &str) {
        let k = route(topic, sub);
        self.release(&k);
        self.settled.remove(&k);
    }
    /// Fault path: release staged bytes but keep the ordinal tombstone.
    pub fn abort(&mut self, topic: &str, sub: &str) {
        self.drop_settle(&route(topic, sub));
    }
    pub fn clear(&mut self) {
        self.assemblies.clear();
        self.settled.clear();
        self.staged = 0;
    }

    pub fn accept(&mut self, wire: &Value, now: u64) -> Vec<AssemblyEvent> {
        let mut events = self.expire(now);
        let Some(raw) = wire.as_object() else {
            return events;
        };
        let (Some(topic), Some(sub), Some(id)) = (
            raw.get("topic")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty()),
            raw.get("subscriptionId")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty()),
            raw.get("logicalFrameId")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty()),
        ) else {
            return events;
        };
        let kind_complete = match raw.get("kind").and_then(Value::as_str) {
            Some("complete") => true,
            Some("fragment") => false,
            _ => return events,
        };
        let ord_val = raw.get("logicalFrameOrdinal");
        let ordinal_ok = ord_val
            .and_then(Value::as_u64)
            .filter(|n| *n >= 1 && *n <= (1u64 << 53) - 1);
        let delivery = raw.get("deliveryKind").and_then(DeliveryKind::parse);
        let c = Cand {
            kind_complete,
            id,
            ordinal: ordinal_ok.unwrap_or(0),
            topic,
            sub,
            delivery,
            raw,
        };
        let Some(ordinal) = ordinal_ok else {
            events.push(Self::fault_c(&c, "proto.frameAssemblyMetadataMismatch"));
            return events;
        };
        let key = route(topic, sub);

        if let Some(s) = self.settled.get(&key).cloned() {
            if ordinal < s.ordinal {
                return events;
            }
            if ordinal == s.ordinal {
                if id != s.id {
                    events.push(Self::fault_c(&c, "proto.frameAssemblyOrdinalConflict"));
                }
                return events;
            }
        }

        if delivery == Some(DeliveryKind::Recovery) {
            events.retain(|e| !matches!(e, AssemblyEvent::Fault(f) if f.topic == topic && f.subscription_id == sub && f.logical_frame_ordinal < ordinal));
        }

        if let Some(cur) = self.assemblies.get(&key) {
            let (cid, cord) = (cur.id.clone(), cur.ordinal);
            if ordinal < cord {
                return events;
            }
            if ordinal == cord {
                if id != cid {
                    let a = self.release(&key).unwrap();
                    self.settle(&key, &a.id, a.ordinal);
                    events.push(Self::fault_c(&c, "proto.frameAssemblyOrdinalConflict"));
                    return events;
                }
            } else {
                let a = self.release(&key).unwrap();
                self.settle(&key, &a.id, a.ordinal);
                if delivery != Some(DeliveryKind::Recovery) {
                    events.push(Self::fault_a(&a, "proto.frameAssemblySuperseded"));
                }
            }
        }

        let Some(delivery) = delivery else {
            self.release_and_settle(&key, id, ordinal);
            events.push(Self::fault_c(&c, "proto.frameAssemblyMetadataMismatch"));
            return events;
        };

        if c.kind_complete {
            self.accept_complete(&c, &key, delivery, &mut events);
        } else {
            self.accept_fragment(&c, &key, delivery, now, &mut events);
        }
        events
    }

    fn accept_complete(
        &mut self,
        c: &Cand,
        key: &str,
        delivery: DeliveryKind,
        ev: &mut Vec<AssemblyEvent>,
    ) {
        let frame = c.raw.get("frame");
        if !only_keys(c.raw, COMPLETE_KEYS) || frame.is_none() {
            self.release_and_settle(key, c.id, c.ordinal);
            ev.push(Self::fault_c(c, "proto.frameAssemblyMetadataMismatch"));
            return;
        }
        let frame = frame.unwrap();
        let wire = Value::Object(c.raw.clone());
        if measure_topic_notification_envelope_bytes(&wire).reev_carrier() > self.max_phys {
            self.release_and_settle(key, c.id, c.ordinal);
            ev.push(Self::fault_c(c, "proto.frameEnvelopeTooLarge"));
            return;
        }
        if let Some(a) = self.release(key) {
            self.settle(key, &a.id, a.ordinal);
            ev.push(Self::fault_a(&a, "proto.frameAssemblyMetadataMismatch"));
            return;
        }
        if utf8_json_len(frame) > self.max_asm {
            self.settle(key, c.id, c.ordinal);
            ev.push(Self::fault_c(c, "proto.frameAssemblyTooLarge"));
            return;
        }
        if !frame_matches(frame, c.topic, c.sub) {
            self.settle(key, c.id, c.ordinal);
            ev.push(Self::fault_c(c, "proto.frameAssemblyMetadataMismatch"));
            return;
        }
        if !(self.validator)(frame) {
            self.settle(key, c.id, c.ordinal);
            ev.push(Self::fault_c(c, WIRE_FAULT_INVALID_PAYLOAD));
            return;
        }
        self.settle(key, c.id, c.ordinal);
        ev.push(AssemblyEvent::Complete {
            frame: frame.clone(),
            delivery_kind: delivery,
        });
    }

    fn accept_fragment(
        &mut self,
        c: &Cand,
        key: &str,
        delivery: DeliveryKind,
        now: u64,
        ev: &mut Vec<AssemblyEvent>,
    ) {
        macro_rules! bail {
            ($r:expr) => {{
                self.release_and_settle(key, c.id, c.ordinal);
                ev.push(Self::fault_c(c, $r));
                return;
            }};
        }
        // Inner shape: only known keys, numbers are numbers, checksum is {algorithm,value} strings.
        let num = |k: &str| {
            c.raw
                .get(k)
                .and_then(|v| if v.is_number() { Some(v) } else { None })
        };
        let cks = c.raw.get("checksum").and_then(Value::as_object);
        let shape_ok = only_keys(c.raw, FRAGMENT_KEYS)
            && num("fragmentIndex").is_some()
            && num("fragmentCount").is_some()
            && num("logicalBytes").is_some()
            && c.raw.get("dataBase64").map_or(false, Value::is_string)
            && cks.map_or(false, |m| {
                only_keys(m, &["algorithm", "value"])
                    && m.get("algorithm").map_or(false, Value::is_string)
                    && m.get("value").map_or(false, Value::is_string)
            });
        if !shape_ok {
            bail!("proto.frameAssemblyMetadataMismatch");
        }
        let wire = Value::Object(c.raw.clone());
        if measure_topic_notification_envelope_bytes(&wire).reev_carrier() > self.max_phys {
            bail!("proto.frameEnvelopeTooLarge");
        }
        // Numbers: reject non-integers/negatives as metadata mismatch, huge as the specific limits.
        let as_u = |k: &str| num(k).and_then(|v| v.as_u64());
        let (idx, count, lbytes) = (
            as_u("fragmentIndex"),
            as_u("fragmentCount"),
            as_u("logicalBytes"),
        );
        if let Some(n) = count {
            if n as usize > self.max_frags {
                bail!("proto.frameFragmentCountExceeded");
            }
        }
        if let Some(n) = lbytes {
            if n as usize > self.max_asm {
                bail!("proto.frameAssemblyTooLarge");
            }
        }
        let cks = cks.unwrap();
        let cks_alg = cks["algorithm"].as_str().unwrap();
        let cks_val = cks["value"].as_str().unwrap().to_string();
        let (Some(idx), Some(count), Some(lbytes)) = (idx, count, lbytes) else {
            bail!("proto.frameAssemblyMetadataMismatch")
        };
        let (idx, count, lbytes) = (idx as usize, count as usize, lbytes as usize);
        let hex_ok = cks_val.len() == 8
            && cks_val
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if count < 1
            || idx >= count
            || lbytes < 1
            || count > lbytes
            || cks_alg != "crc32"
            || !hex_ok
        {
            bail!("proto.frameAssemblyMetadataMismatch");
        }
        let Some(decoded) = base64_decode(c.raw["dataBase64"].as_str().unwrap()) else {
            bail!("proto.frameAssemblyInvalidBase64")
        };

        if let Some(a) = self.assemblies.get(key) {
            if a.count != count
                || a.kind != delivery
                || a.logical_bytes != lbytes
                || a.checksum != cks_val
            {
                let a = self.release(key).unwrap();
                self.settle(key, &a.id, a.ordinal);
                ev.push(Self::fault_c(c, "proto.frameAssemblyMetadataMismatch"));
                return;
            }
        } else {
            if self.assemblies.len() >= self.max_conc {
                self.settle(key, c.id, c.ordinal);
                ev.push(Self::fault_c(c, "proto.frameAssemblyConcurrentLimit"));
                return;
            }
            if self.staged + decoded.len() > self.max_staged {
                self.settle(key, c.id, c.ordinal);
                ev.push(Self::fault_c(c, "proto.frameAssemblyBudgetExceeded"));
                return;
            }
            self.assemblies.insert(
                key.into(),
                Assembly {
                    kind: delivery,
                    id: c.id.into(),
                    ordinal: c.ordinal,
                    topic: c.topic.into(),
                    sub: c.sub.into(),
                    count,
                    logical_bytes: lbytes,
                    checksum: cks_val.clone(),
                    frags: vec![None; count],
                    received: 0,
                    decoded: 0,
                    first_seen: now,
                },
            );
        }
        let a = self.assemblies.get(key).unwrap();
        if let Some(prev) = &a.frags[idx] {
            if prev != &decoded {
                let a = self.release(key).unwrap();
                self.settle(key, &a.id, a.ordinal);
                ev.push(Self::fault_c(c, "proto.frameAssemblyFragmentConflict"));
            }
            return;
        }
        if self.staged + decoded.len() > self.max_staged {
            let a = self.release(key).unwrap();
            self.settle(key, &a.id, a.ordinal);
            ev.push(Self::fault_c(c, "proto.frameAssemblyBudgetExceeded"));
            return;
        }
        if a.decoded + decoded.len() > a.logical_bytes {
            let a = self.release(key).unwrap();
            self.settle(key, &a.id, a.ordinal);
            ev.push(Self::fault_c(c, "proto.frameAssemblyLengthMismatch"));
            return;
        }
        let len = decoded.len();
        let a = self.assemblies.get_mut(key).unwrap();
        a.frags[idx] = Some(decoded);
        a.received += 1;
        a.decoded += len;
        self.staged += len;
        if a.received != a.count {
            return;
        }

        let a = self.release(key).unwrap();
        self.settle(key, &a.id, a.ordinal);
        if a.decoded != a.logical_bytes {
            ev.push(Self::fault_a(&a, "proto.frameAssemblyLengthMismatch"));
            return;
        }
        let mut logical = Vec::with_capacity(a.decoded);
        for f in &a.frags {
            logical.extend_from_slice(f.as_ref().unwrap());
        }
        if crc32_hex(&logical) != a.checksum {
            ev.push(Self::fault_a(&a, "proto.frameAssemblyChecksumMismatch"));
            return;
        }
        let Ok(text) = std::str::from_utf8(&logical) else {
            ev.push(Self::fault_a(&a, "proto.frameAssemblyInvalidUtf8"));
            return;
        };
        let Ok(value) = serde_json::from_str::<Value>(text) else {
            ev.push(Self::fault_a(&a, "proto.frameAssemblyInvalidJson"));
            return;
        };
        if !frame_matches(&value, &a.topic, &a.sub) {
            ev.push(Self::fault_a(&a, "proto.frameAssemblyMetadataMismatch"));
            return;
        }
        if !(self.validator)(&value) {
            ev.push(Self::fault_a(&a, WIRE_FAULT_INVALID_PAYLOAD));
            return;
        }
        ev.push(AssemblyEvent::Complete {
            frame: value,
            delivery_kind: a.kind,
        });
    }
}

fn frame_matches(frame: &Value, topic: &str, sub: &str) -> bool {
    frame.get("topic").and_then(Value::as_str) == Some(topic)
        && frame.get("subscriptionId").and_then(Value::as_str) == Some(sub)
}

#[derive(Debug, Clone, PartialEq)]
pub enum Reassembled {
    Complete {
        frame: Value,
        delivery_kind: DeliveryKind,
    },
    Incomplete {
        logical_frame_id: String,
        missing_indexes: Vec<usize>,
    },
    Rejected {
        reason_code: String,
    },
}

fn rej(r: &str) -> Reassembled {
    Reassembled::Rejected {
        reason_code: r.into(),
    }
}

/// One-shot reassembly of a whole set of wire frames (any order, duplicates allowed).
pub fn reassemble_topic_wire_frames(
    wires: &[Value],
    validator: &FrameValidator,
    max_assembly_bytes: Option<usize>,
) -> Reassembled {
    let Some(first) = wires.first() else {
        return rej("proto.frameAssemblyEmpty");
    };
    if max_assembly_bytes == Some(0) {
        return rej("proto.invalidLimit.maxAssemblyBytes");
    }
    let max = clamp(max_assembly_bytes, limits::ASSEMBLY_MAX_BYTES);
    let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    let u = |v: &Value, k: &str| v.get(k).and_then(Value::as_u64);
    let delivery = |v: &Value| v.get("deliveryKind").and_then(DeliveryKind::parse);
    let (topic, sub) = (
        s(first, "topic").unwrap_or_default(),
        s(first, "subscriptionId").unwrap_or_default(),
    );
    if first.get("kind").and_then(Value::as_str) == Some("complete") {
        let frame = first.get("frame").unwrap_or(&Value::Null);
        if wires.len() != 1 || !frame_matches(frame, &topic, &sub) {
            return rej("proto.frameAssemblyMetadataMismatch");
        }
        if utf8_json_len(frame) > max {
            return rej("proto.frameAssemblyTooLarge");
        }
        return match (validator(frame), delivery(first)) {
            (true, Some(d)) => Reassembled::Complete {
                frame: frame.clone(),
                delivery_kind: d,
            },
            _ => rej(WIRE_FAULT_INVALID_PAYLOAD),
        };
    }
    let count = u(first, "fragmentCount").unwrap_or(0) as usize;
    let lbytes = u(first, "logicalBytes").unwrap_or(0) as usize;
    if count > limits::ASSEMBLY_MAX_FRAGMENTS {
        return rej("proto.frameFragmentCountExceeded");
    }
    if lbytes > max {
        return rej("proto.frameAssemblyTooLarge");
    }
    let cks = first.get("checksum").cloned().unwrap_or(Value::Null);
    let mut frags: HashMap<usize, Vec<u8>> = HashMap::new();
    let mut total = 0usize;
    for w in wires {
        let idx = u(w, "fragmentIndex");
        let same = w.get("kind").and_then(Value::as_str) == Some("fragment")
            && s(w, "logicalFrameId") == s(first, "logicalFrameId")
            && u(w, "logicalFrameOrdinal") == u(first, "logicalFrameOrdinal")
            && delivery(w) == delivery(first)
            && s(w, "topic").as_deref() == Some(&topic)
            && s(w, "subscriptionId").as_deref() == Some(&sub)
            && u(w, "fragmentCount") == u(first, "fragmentCount")
            && u(w, "logicalBytes") == u(first, "logicalBytes")
            && w.get("checksum") == Some(&cks)
            && (u(w, "fragmentCount").unwrap_or(0) <= u(w, "logicalBytes").unwrap_or(0))
            && idx.map_or(false, |i| (i as usize) < count);
        if !same {
            return rej("proto.frameAssemblyMetadataMismatch");
        }
        let Some(dec) = w
            .get("dataBase64")
            .and_then(Value::as_str)
            .and_then(base64_decode)
        else {
            return rej("proto.frameAssemblyInvalidBase64");
        };
        let i = idx.unwrap() as usize;
        if let Some(prev) = frags.get(&i) {
            if prev != &dec {
                return rej("proto.frameAssemblyFragmentConflict");
            }
            continue;
        }
        let next = total + dec.len();
        if next > max {
            return rej("proto.frameAssemblyTooLarge");
        }
        if next > lbytes {
            return rej("proto.frameAssemblyLengthMismatch");
        }
        frags.insert(i, dec);
        total = next;
    }
    let missing: Vec<usize> = (0..count).filter(|i| !frags.contains_key(i)).collect();
    if !missing.is_empty() {
        return Reassembled::Incomplete {
            logical_frame_id: s(first, "logicalFrameId").unwrap_or_default(),
            missing_indexes: missing,
        };
    }
    if total != lbytes {
        return rej("proto.frameAssemblyLengthMismatch");
    }
    let mut logical = Vec::with_capacity(total);
    for i in 0..count {
        logical.extend_from_slice(&frags[&i]);
    }
    if Some(crc32_hex(&logical).as_str()) != cks.get("value").and_then(Value::as_str) {
        return rej("proto.frameAssemblyChecksumMismatch");
    }
    let Ok(text) = std::str::from_utf8(&logical) else {
        return rej("proto.frameAssemblyInvalidUtf8");
    };
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return rej("proto.frameAssemblyInvalidJson");
    };
    if !frame_matches(&value, &topic, &sub) {
        return rej("proto.frameAssemblyMetadataMismatch");
    }
    match (validator(&value), delivery(first)) {
        (true, Some(d)) => Reassembled::Complete {
            frame: value,
            delivery_kind: d,
        },
        _ => rej(WIRE_FAULT_INVALID_PAYLOAD),
    }
}
