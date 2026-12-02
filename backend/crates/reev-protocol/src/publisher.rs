//! Server-side conversation topic publisher and command inbox (pure, synchronous, no IO).
//!
//! Port of the original `zcode-protocol-v4/conversation-topic-publisher.ts` and
//! `command-inbox.ts`, which are the ground truth. The network layer (`hub`) drives this core
//! and owns timers and sockets.
//!
//! Semantics kept from the original:
//! * One subscription per (connection, topic): subscribing again replaces the old one.
//! * `subscribe` / `resync` decide resume vs snapshot from the client's `base {logEpoch, seq}`:
//!   resume only when `base.logEpoch == logEpoch && floorSeq <= base.seq <= currentSeq`.
//!   Otherwise a snapshot frame (`fromSeq = 0`). Resume with `base.seq == currentSeq` and no
//!   missed deltas sends no frame at all (subscribe) or an empty recovery frame (resync, so a
//!   resync always ends with a recovery frame the client can wait for).
//! * Frames cover `(fromSeq, toSeq]`; online flush frames start at the subscription's `sentSeq`
//!   so seqs filtered out by the delivery profile do not break client continuity.
//! * Two-phase watermark: a frame is *reserved*, and `sentSeq` only advances on `commit` after
//!   the wire frames were accepted by the transport.
//! * Bounded per-subscriber buffer (500 ops / 1 MiB): overflow clears the buffer and the next
//!   flush is a snapshot (`online`).
//! * Every ingest that carries a structural delta bumps `revision` and appends
//!   `state.updated {revision}` (CAS base for commands).
//! * Snapshot wire window: last `snapshotTailWindowRows` (60) rows, `totalCount` and
//!   `firstRowId` describe the whole visible list.
//!
//! Documented simplifications: delivery-profile row filtering (`desktopOnlyRows`) is not applied
//! because the row kinds that are desktop-only live in the tool layer; stream-path filtering is.
//! `workflowRun.*` legacy folding and the persisted-transcript lookups are not implemented.
use crate::apply::apply_delta;
use crate::command::{
    parse_command_envelope, AckStatus, CommandAck, CommandEnvelope, CommandError, CommandType,
};
use crate::frame::{ConversationSnapshot, Delta, Row, RowsWindow, StreamPath};
use crate::limits::{
    EVENT_RETENTION_PER_SESSION, IDEMPOTENCY_TABLE_PER_SESSION, ROWS_RANGE_MAX_LIMIT,
    SNAPSHOT_TAIL_WINDOW_ROWS, SUBSCRIBER_BUFFER_MAX_BYTES, SUBSCRIBER_BUFFER_MAX_OPS,
};
use crate::wire::DeliveryKind;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

/// Delivery profile (original `DELIVERY_PROFILES`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    /// Desktop: 30 ms flush, all stream paths.
    Continuous,
    /// WebSocket / mobile default: 150 ms flush, only `text` streams.
    Replayable,
}

impl Profile {
    pub fn flush_window(self) -> Duration {
        Duration::from_millis(match self {
            Profile::Continuous => 30,
            Profile::Replayable => 150,
        })
    }
    fn allows_stream(self, p: StreamPath) -> bool {
        match self {
            Profile::Continuous => true,
            Profile::Replayable => matches!(p, StreamPath::Text),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Snapshot,
    Resume,
}
impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Snapshot => "snapshot",
            Mode::Resume => "resume",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ack {
    pub subscription_id: String,
    pub mode: Mode,
    pub log_epoch: String,
}
impl Ack {
    /// `{subscriptionId, mode, logEpoch}` (original `subscribeAckSchema`).
    pub fn to_value(&self) -> Value {
        json!({"subscriptionId": self.subscription_id, "mode": self.mode.as_str(), "logEpoch": self.log_epoch})
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Base {
    pub log_epoch: String,
    pub seq: u64,
}

/// A frame admitted for delivery whose watermark has not advanced yet.
#[derive(Debug, Clone)]
pub struct Reservation {
    pub subscription_id: String,
    pub topic: String,
    pub id: u64,
    pub kind: DeliveryKind,
    pub logical_frame_id: String,
    pub logical_frame_ordinal: u64,
    /// Logical `TopicFrame` as JSON.
    pub frame: Value,
    pub to_seq: u64,
    snapshot_recovery: bool,
}

#[derive(Debug, Clone)]
pub struct SubscribeOutcome {
    pub ack: Ack,
    pub reservation: Option<Reservation>,
    /// Subscription that this one replaced on the same connection.
    pub replaced: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PublishError {
    /// Subscription unknown or owned by another connection (`fault.subscription.notOwned`).
    NotOwned,
    /// Delta failed protocol validation.
    InvalidDelta(String),
}

/// Initial projection for a session.
#[derive(Debug, Clone)]
pub struct SessionSeed {
    pub session_id: String,
    pub rows: Vec<Row>,
    pub state: Map<String, Value>,
    pub revision: u64,
}

impl SessionSeed {
    /// Valid empty conversation (all required state keys present).
    pub fn empty(session_id: &str) -> Self {
        let state = json!({
            "control": {"phase": "idle", "sessionEnded": false, "canStop": false, "stopState": "none",
                "stopTargetKind": null, "activeWorks": [], "lastError": null, "apiRetry": null},
            "availability": {"fork": {"allowed": true}},
            "inputRouting": {"mode": "enqueue"},
            "meta": {"title": session_id, "titleSource": "default"},
            "config": {"provider": "", "model": "", "thought": "medium", "thoughtLevels": [],
                "followupMode": "queue", "mode": "build"},
            "modelTransition": null,
            "usage": {"contextWindow": {"usedTokens": 0, "maxTokens": 0, "autoCompactThresholdTokens": null}, "cumulative": {}},
            "queue": {"items": [], "autoDrain": true},
            "pendingInteractions": [], "pendingCommands": [], "backgroundWorks": [],
            "workspaceHookAdmission": null, "goal": null, "plan": null
        });
        Self {
            session_id: session_id.into(),
            rows: vec![],
            state: state.as_object().cloned().unwrap(),
            revision: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PublisherOptions {
    pub retention: usize,
    pub buffer_max_ops: usize,
    pub buffer_max_bytes: usize,
    pub tail_window_rows: usize,
}
impl Default for PublisherOptions {
    fn default() -> Self {
        Self {
            retention: EVENT_RETENTION_PER_SESSION,
            buffer_max_ops: SUBSCRIBER_BUFFER_MAX_OPS,
            buffer_max_bytes: SUBSCRIBER_BUFFER_MAX_BYTES,
            tail_window_rows: SNAPSHOT_TAIL_WINDOW_ROWS,
        }
    }
}

struct LogEntry {
    seq: u64,
    deltas: Vec<Delta>,
}

struct Sub {
    conn: u64,
    profile: Profile,
    initial_tail_rows: Option<usize>,
    buffer: Vec<Delta>,
    buffer_bytes: usize,
    resync_required: bool,
    sent_seq: u64,
    in_flight: Option<u64>,
    next_ordinal: u64,
    dirty_since: Option<Instant>,
}

pub struct ConversationPublisher {
    topic: String,
    seed: SessionSeed,
    log_epoch: String,
    snap: ConversationSnapshot,
    log: VecDeque<LogEntry>,
    floor_seq: u64,
    subs: HashMap<String, Sub>,
    sub_by_conn: HashMap<u64, String>,
    next_sub: u64,
    next_lf: u64,
    next_res: u64,
    opts: PublisherOptions,
}

fn snapshot_from_seed(seed: &SessionSeed, log_epoch: &str) -> ConversationSnapshot {
    ConversationSnapshot {
        protocol_version: 1,
        session_id: seed.session_id.clone(),
        log_epoch: log_epoch.into(),
        seq: 1,
        revision: seed.revision,
        rows: RowsWindow {
            first_row_id: seed.rows.first().map(|r| r.row_id),
            total_count: seed.rows.len() as u64,
            window: seed.rows.clone(),
        },
        state: seed.state.clone(),
    }
}

fn delta_bumps_revision(d: &Delta) -> bool {
    match d {
        Delta::RowAppended { .. } | Delta::RowUpserted { .. } | Delta::RowRemoved { .. } => true,
        Delta::RowDelta { .. } => false,
        Delta::StateUpdated { patch } => patch.keys().any(|k| k != "revision"),
        _ => false,
    }
}

fn delta_bytes(d: &Delta) -> usize {
    serde_json::to_string(d).map(|s| s.len()).unwrap_or(0)
}

/// Merge adjacent `row.delta` appends to the same row and path (original `coalesce`).
pub fn coalesce(deltas: Vec<Delta>) -> Vec<Delta> {
    let mut out: Vec<Delta> = Vec::with_capacity(deltas.len());
    for d in deltas {
        if let (
            Delta::RowDelta {
                row_id,
                path,
                append,
            },
            Some(Delta::RowDelta {
                row_id: lr,
                path: lp,
                append: la,
            }),
        ) = (&d, out.last_mut())
        {
            if row_id == lr && path == lp {
                la.push_str(append);
                continue;
            }
        }
        out.push(d);
    }
    out
}

impl ConversationPublisher {
    pub fn new(seed: SessionSeed, log_epoch: String, opts: PublisherOptions) -> Self {
        let snap = snapshot_from_seed(&seed, &log_epoch);
        Self {
            topic: format!("conversation/{}", seed.session_id),
            seed,
            log_epoch,
            snap,
            log: VecDeque::new(),
            floor_seq: 1,
            subs: HashMap::new(),
            sub_by_conn: HashMap::new(),
            next_sub: 1,
            next_lf: 1,
            next_res: 1,
            opts,
        }
    }

    pub fn topic(&self) -> &str {
        &self.topic
    }
    pub fn log_epoch(&self) -> &str {
        &self.log_epoch
    }
    pub fn seq(&self) -> u64 {
        self.snap.seq
    }
    pub fn revision(&self) -> u64 {
        self.snap.revision
    }
    pub fn floor_seq(&self) -> u64 {
        self.floor_seq
    }
    pub fn rows(&self) -> &[Row] {
        &self.snap.rows.window
    }
    pub fn snapshot(&self) -> &ConversationSnapshot {
        &self.snap
    }
    pub fn has_subscribers(&self) -> bool {
        !self.subs.is_empty()
    }
    pub fn has_subscription(&self, sub_id: &str, conn: u64) -> bool {
        self.subs.get(sub_id).map_or(false, |s| s.conn == conn)
    }
    pub fn subscription_ids(&self) -> Vec<String> {
        self.subs.keys().cloned().collect()
    }
    pub fn connection_of(&self, sub_id: &str) -> Option<u64> {
        self.subs.get(sub_id).map(|s| s.conn)
    }
    pub fn profile_of(&self, sub_id: &str) -> Option<Profile> {
        self.subs.get(sub_id).map(|s| s.profile)
    }

    /// Authoritative event: advance projection, record log, fan out to subscriber buffers.
    /// `hidden` simulates a live delivery that is lost (fault injection for recovery tests):
    /// the projection and log advance and subscribers' watermarks move as if it was sent.
    pub fn ingest(
        &mut self,
        deltas: Vec<Delta>,
        hidden: bool,
        now: Instant,
    ) -> Result<u64, PublishError> {
        for d in &deltas {
            d.validate().map_err(PublishError::InvalidDelta)?;
        }
        let deltas = self.attach_revision(deltas);
        for d in &deltas {
            apply_delta(&mut self.snap, d);
        }
        self.snap.seq += 1;
        let seq = self.snap.seq;
        self.log.push_back(LogEntry {
            seq,
            deltas: deltas.clone(),
        });
        while self.log.len() > self.opts.retention {
            if let Some(e) = self.log.pop_front() {
                self.floor_seq = e.seq;
            }
        }
        if hidden {
            for s in self.subs.values_mut() {
                s.sent_seq = seq;
            }
            return Ok(seq);
        }
        if deltas.is_empty() {
            return Ok(seq);
        }
        let (max_ops, max_bytes) = (self.opts.buffer_max_ops, self.opts.buffer_max_bytes);
        for s in self.subs.values_mut() {
            if s.resync_required {
                continue;
            }
            let filtered = Self::filter(&deltas, s.profile);
            if filtered.is_empty() {
                continue;
            }
            let add: usize = filtered.iter().map(delta_bytes).sum();
            let mut merged = std::mem::take(&mut s.buffer);
            merged.extend(filtered);
            let merged = coalesce(merged);
            let bytes = s.buffer_bytes + add;
            if merged.len() > max_ops || bytes > max_bytes {
                s.buffer_bytes = 0;
                s.resync_required = true;
            } else {
                s.buffer = merged;
                s.buffer_bytes = bytes;
            }
            if s.dirty_since.is_none() {
                s.dirty_since = Some(now);
            }
        }
        for s in self.subs.values_mut() {
            if s.resync_required && s.dirty_since.is_none() {
                s.dirty_since = Some(now);
            }
        }
        Ok(seq)
    }

    fn attach_revision(&mut self, mut deltas: Vec<Delta>) -> Vec<Delta> {
        if !deltas.iter().any(delta_bumps_revision) {
            return deltas;
        }
        let revision = self.snap.revision + 1;
        match deltas.last_mut() {
            Some(Delta::StateUpdated { patch }) => {
                patch.insert("revision".into(), json!(revision));
            }
            _ => {
                let mut patch = Map::new();
                patch.insert("revision".into(), json!(revision));
                deltas.push(Delta::StateUpdated { patch });
            }
        }
        deltas
    }

    fn filter(deltas: &[Delta], profile: Profile) -> Vec<Delta> {
        deltas
            .iter()
            .filter(|d| match d {
                Delta::RowDelta { path, .. } => profile.allows_stream(*path),
                _ => true,
            })
            .cloned()
            .collect()
    }

    /// Replace the projection with a fresh seed under a new epoch (original `rehydrate`).
    /// Existing subscriptions keep their identity and get a snapshot on the next flush.
    pub fn rehydrate(&mut self, seed: SessionSeed, log_epoch: String, now: Instant) {
        self.snap = snapshot_from_seed(&seed, &log_epoch);
        self.seed = seed;
        self.log_epoch = log_epoch;
        self.log.clear();
        self.floor_seq = self.snap.seq;
        for s in self.subs.values_mut() {
            s.buffer.clear();
            s.buffer_bytes = 0;
            s.in_flight = None;
            s.resync_required = true;
            s.dirty_since = Some(now);
        }
    }

    pub fn wire_snapshot(&self, tail: Option<usize>) -> ConversationSnapshot {
        let limit = tail
            .unwrap_or(self.opts.tail_window_rows)
            .min(self.opts.tail_window_rows)
            .max(1);
        let all = &self.snap.rows.window;
        let mut s = self.snap.clone();
        s.rows = RowsWindow {
            total_count: all.len() as u64,
            first_row_id: all.first().map(|r| r.row_id),
            window: all[all.len().saturating_sub(limit)..].to_vec(),
        };
        s
    }

    fn base_ok(&self, base: &Option<Base>) -> Option<u64> {
        let b = base.as_ref()?;
        (b.log_epoch == self.log_epoch && b.seq >= self.floor_seq && b.seq <= self.snap.seq)
            .then_some(b.seq)
    }

    fn replay_since(&self, seq: u64, profile: Profile) -> Vec<Delta> {
        let all: Vec<Delta> = self
            .log
            .iter()
            .filter(|e| e.seq > seq)
            .flat_map(|e| Self::filter(&e.deltas, profile))
            .collect();
        coalesce(all)
    }

    fn reserve(
        &mut self,
        sub_id: &str,
        from: u64,
        payload: Value,
        kind: DeliveryKind,
        snapshot_recovery: bool,
        to: u64,
    ) -> Reservation {
        let lf = self.next_lf;
        self.next_lf += 1;
        let rid = self.next_res;
        self.next_res += 1;
        let topic = self.topic.clone();
        let s = self.subs.get_mut(sub_id).expect("sub exists");
        let ord = s.next_ordinal;
        s.next_ordinal += 1;
        s.in_flight = Some(rid);
        let frame = json!({
            "topic": topic, "subscriptionId": sub_id, "fromSeq": from, "toSeq": to,
            "sentAt": now_ms(), "payload": payload,
        });
        Reservation {
            subscription_id: sub_id.into(),
            topic,
            id: rid,
            kind,
            logical_frame_id: format!("{sub_id}-lf-{lf}"),
            logical_frame_ordinal: ord,
            frame,
            to_seq: to,
            snapshot_recovery,
        }
    }

    fn snapshot_payload(&self, sub_id: &str) -> Value {
        let tail = self.subs.get(sub_id).and_then(|s| s.initial_tail_rows);
        json!({"kind": "snapshot", "snapshot": self.wire_snapshot(tail)})
    }

    /// `v4/conversation/subscribe`.
    pub fn subscribe(
        &mut self,
        conn: u64,
        base: Option<Base>,
        profile: Profile,
        initial_tail_rows: Option<usize>,
    ) -> SubscribeOutcome {
        let replaced = self.sub_by_conn.remove(&conn);
        if let Some(old) = &replaced {
            self.subs.remove(old);
        }
        let sub_id = format!("sub-{}-{}", self.log_epoch, self.next_sub);
        self.next_sub += 1;
        self.subs.insert(
            sub_id.clone(),
            Sub {
                conn,
                profile,
                initial_tail_rows,
                buffer: vec![],
                buffer_bytes: 0,
                resync_required: false,
                sent_seq: 0,
                in_flight: None,
                next_ordinal: 1,
                dirty_since: None,
            },
        );
        self.sub_by_conn.insert(conn, sub_id.clone());
        let cur = self.snap.seq;
        let epoch = self.log_epoch.clone();
        let ack = |mode| Ack {
            subscription_id: sub_id.clone(),
            mode,
            log_epoch: epoch.clone(),
        };
        match self.base_ok(&base) {
            None => {
                let payload = self.snapshot_payload(&sub_id);
                let r = self.reserve(&sub_id, 0, payload, DeliveryKind::Initial, false, cur);
                SubscribeOutcome {
                    ack: ack(Mode::Snapshot),
                    reservation: Some(r),
                    replaced,
                }
            }
            Some(b) if b == cur => {
                self.subs.get_mut(&sub_id).unwrap().sent_seq = b;
                SubscribeOutcome {
                    ack: ack(Mode::Resume),
                    reservation: None,
                    replaced,
                }
            }
            Some(b) => {
                let replay = self.replay_since(b, profile);
                self.subs.get_mut(&sub_id).unwrap().sent_seq = b;
                let payload = json!({"kind": "deltas", "deltas": replay});
                let r = self.reserve(&sub_id, b, payload, DeliveryKind::Initial, false, cur);
                SubscribeOutcome {
                    ack: ack(Mode::Resume),
                    reservation: Some(r),
                    replaced,
                }
            }
        }
    }

    /// `v4/conversation/resync`: same-subscription recovery from the client's base.
    pub fn resync(
        &mut self,
        sub_id: &str,
        conn: u64,
        base: Option<Base>,
        force_snapshot: bool,
    ) -> Result<SubscribeOutcome, PublishError> {
        if !self.has_subscription(sub_id, conn) {
            return Err(PublishError::NotOwned);
        }
        let profile = {
            let s = self.subs.get_mut(sub_id).unwrap();
            // The old reservation is superseded; its late commit must fail.
            s.in_flight = None;
            s.buffer.clear();
            s.buffer_bytes = 0;
            s.resync_required = false;
            s.dirty_since = None;
            s.profile
        };
        let cur = self.snap.seq;
        let epoch = self.log_epoch.clone();
        let ack = |mode| Ack {
            subscription_id: sub_id.into(),
            mode,
            log_epoch: epoch.clone(),
        };
        let resumable = if force_snapshot {
            None
        } else {
            self.base_ok(&base)
        };
        match resumable {
            None => {
                self.subs.get_mut(sub_id).unwrap().sent_seq = 0;
                let payload = self.snapshot_payload(sub_id);
                let r = self.reserve(sub_id, 0, payload, DeliveryKind::Recovery, false, cur);
                Ok(SubscribeOutcome {
                    ack: ack(Mode::Snapshot),
                    reservation: Some(r),
                    replaced: None,
                })
            }
            Some(b) => {
                self.subs.get_mut(sub_id).unwrap().sent_seq = b;
                let replay = self.replay_since(b, profile);
                let payload = json!({"kind": "deltas", "deltas": replay});
                let r = self.reserve(sub_id, b, payload, DeliveryKind::Recovery, false, cur);
                Ok(SubscribeOutcome {
                    ack: ack(Mode::Resume),
                    reservation: Some(r),
                    replaced: None,
                })
            }
        }
    }

    /// `v4/conversation/unsubscribe`. Unknown or foreign subscriptions are a no-op.
    pub fn unsubscribe(&mut self, sub_id: &str, conn: u64) {
        if !self.has_subscription(sub_id, conn) {
            return;
        }
        self.subs.remove(sub_id);
        if self.sub_by_conn.get(&conn).map(String::as_str) == Some(sub_id) {
            self.sub_by_conn.remove(&conn);
        }
    }

    /// Connection closed: drop every subscription it owned.
    pub fn drop_connection(&mut self, conn: u64) {
        if let Some(id) = self.sub_by_conn.remove(&conn) {
            self.subs.remove(&id);
        }
    }

    /// Subscriptions whose flush window has elapsed.
    pub fn due_flushes(&self, now: Instant) -> Vec<String> {
        self.subs
            .iter()
            .filter(|(_, s)| {
                s.in_flight.is_none()
                    && s.dirty_since
                        .map_or(false, |t| now.duration_since(t) >= s.profile.flush_window())
            })
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Drain one subscriber's buffer into one online frame `(sentSeq, currentSeq]`.
    pub fn reserve_flush(&mut self, sub_id: &str) -> Option<Reservation> {
        let cur = self.snap.seq;
        let s = self.subs.get_mut(sub_id)?;
        s.dirty_since = None;
        if s.in_flight.is_some() {
            return None;
        }
        if s.resync_required {
            s.buffer.clear();
            s.buffer_bytes = 0;
            let payload = self.snapshot_payload(sub_id);
            return Some(self.reserve(sub_id, 0, payload, DeliveryKind::Online, true, cur));
        }
        if s.buffer.is_empty() && s.sent_seq == cur {
            return None;
        }
        let deltas = std::mem::take(&mut s.buffer);
        s.buffer_bytes = 0;
        let from = s.sent_seq;
        let payload = json!({"kind": "deltas", "deltas": deltas});
        Some(self.reserve(sub_id, from, payload, DeliveryKind::Online, false, cur))
    }

    /// Advance the watermark once the wire frames were accepted. `false` = superseded.
    pub fn commit(&mut self, r: &Reservation) -> bool {
        let cur = self.snap.seq;
        let Some(s) = self.subs.get_mut(&r.subscription_id) else {
            return false;
        };
        if s.in_flight != Some(r.id) {
            return false;
        }
        s.sent_seq = r.to_seq;
        s.in_flight = None;
        if r.snapshot_recovery {
            s.resync_required = cur > r.to_seq;
        }
        if !s.buffer.is_empty() || s.resync_required || s.sent_seq != cur {
            s.dirty_since = Some(Instant::now());
        }
        true
    }

    /// The transport refused the frame: schedule a fresh snapshot instead of losing the gap.
    pub fn abort(&mut self, r: &Reservation) {
        if let Some(s) = self.subs.get_mut(&r.subscription_id) {
            if s.in_flight == Some(r.id) {
                s.in_flight = None;
                s.buffer.clear();
                s.buffer_bytes = 0;
                s.resync_required = true;
                s.dirty_since = Some(Instant::now());
            }
        }
    }

    /// `v4/conversation/rowsRange`: rows with `rowId < beforeRowId`, ascending, last `limit`.
    pub fn rows_range(&self, before_row_id: Option<u64>, limit: usize) -> Value {
        let limit = limit.clamp(1, ROWS_RANGE_MAX_LIMIT);
        let eligible: Vec<&Row> = self
            .snap
            .rows
            .window
            .iter()
            .filter(|r| before_row_id.map_or(true, |b| r.row_id < b))
            .collect();
        let start = eligible.len().saturating_sub(limit);
        let rows: Vec<&Row> = eligible[start..].to_vec();
        json!({
            "rows": rows,
            "atSeq": self.snap.seq,
            "atRevision": self.snap.revision,
            "atLogEpoch": self.log_epoch,
            "hasMore": start > 0,
        })
    }

    /// Row-target check for row-targeting commands (`payload.target {rowId, entityId}`).
    pub fn target_matches(&self, row_id: u64, entity_id: &str) -> bool {
        self.snap
            .rows
            .window
            .iter()
            .any(|r| r.row_id == row_id && r.entity_id.as_deref() == Some(entity_id))
    }

    pub fn next_row_id(&self) -> u64 {
        self.snap.rows.window.last().map_or(1, |r| r.row_id + 1)
    }

    #[cfg(test)]
    fn sub_sent_seq(&self, id: &str) -> u64 {
        self.subs[id].sent_seq
    }
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

// ───────────────────────────── command inbox ─────────────────────────────

/// What a command executor reports. `deltas` are ingested as one event each.
#[derive(Debug, Clone)]
pub struct ExecResult {
    pub status: AckStatus,
    pub reason_code: Option<String>,
    pub message: Option<String>,
    pub result: Option<Value>,
    pub events: Vec<Vec<Delta>>,
    /// Fault injection: record the events but lose their live delivery.
    pub hidden: bool,
}
impl ExecResult {
    pub fn accepted(events: Vec<Vec<Delta>>) -> Self {
        Self {
            status: AckStatus::Accepted,
            reason_code: None,
            message: None,
            result: None,
            events,
            hidden: false,
        }
    }
    pub fn failed(code: &str) -> Self {
        Self {
            status: AckStatus::Failed,
            reason_code: Some(code.into()),
            message: None,
            result: None,
            events: vec![],
            hidden: false,
        }
    }
}

/// Host-side effects of admitted commands (the original `executeCommand`).
pub trait CommandExecutor: Send + Sync {
    fn execute(&self, env: &CommandEnvelope, session: &ConversationPublisher) -> ExecResult;
    /// Commands without a conversation publisher yet (`createSession`, `sessionId: null`).
    fn execute_detached(&self, _env: &CommandEnvelope) -> ExecResult {
        ExecResult::failed("fault.command.executionFailed")
    }
}

/// Default executor: `sendText` appends a `userInput` row; every other type is not wired and
/// settles `failed` with `fault.command.notImplemented` (original gateway behavior).
pub struct DefaultExecutor;
impl CommandExecutor for DefaultExecutor {
    /// Detached `createSession`: admit and echo the client-picked
    /// `payload.sessionId` in the ack result, mirroring the engine executor's
    /// service-backed creation (this mock has no session service).
    fn execute_detached(&self, env: &CommandEnvelope) -> ExecResult {
        match env.kind {
            CommandType::CreateSession => {
                let mut r = ExecResult::accepted(vec![]);
                if let Some(s) = env.payload.get("sessionId").and_then(Value::as_str) {
                    r.result = Some(json!({"sessionId": s}));
                }
                r
            }
            _ => ExecResult::failed("fault.command.executionFailed"),
        }
    }
    fn execute(&self, env: &CommandEnvelope, session: &ConversationPublisher) -> ExecResult {
        match env.kind {
            CommandType::SendText => {
                let id = session.next_row_id();
                let row: Row = serde_json::from_value(json!({
                    "rowId": id, "entityId": format!("e{id}"), "kind": "userInput", "origin": "realUser",
                    "sourceCommandId": env.command_id, "turnId": "t1", "text": env.payload.get("text").cloned().unwrap_or(Value::Null),
                }))
                .expect("row");
                ExecResult::accepted(vec![vec![Delta::RowAppended { row }]])
            }
            _ => ExecResult::failed("fault.command.notImplemented"),
        }
    }
}

#[derive(Default)]
struct Bucket {
    settled: HashMap<String, CommandAck>,
    order: VecDeque<String>,
}

/// Idempotency table + CAS admission (original `CommandInbox`, minus persistent lookups).
#[derive(Default)]
pub struct CommandInbox {
    buckets: HashMap<Option<String>, Bucket>,
}

pub enum Decision {
    /// Answer immediately (rejected, stale, duplicate, noop).
    Ack(CommandAck),
    /// Admitted: run the executor, then call `settle`.
    Execute(CommandEnvelope, CommandAck),
}

fn reject(id: &str, status: AckStatus, code: &str, rev: u64, msg: Option<String>) -> CommandAck {
    CommandAck {
        memory_enabled: None,
        ttft_excluded: None,
        command_id: id.into(),
        status,
        reason_code: Some(code.into()),
        message: msg,
        revision_at_decision: rev,
        result: None,
    }
}

impl CommandInbox {
    fn lookup(&self, session: &Option<String>, id: &str) -> Option<CommandAck> {
        self.buckets.get(session)?.settled.get(id).cloned()
    }
    fn remember(&mut self, session: Option<String>, ack: CommandAck) {
        let b = self.buckets.entry(session).or_default();
        let id = ack.command_id.clone();
        if b.settled.insert(id.clone(), ack).is_none() {
            b.order.push_back(id);
        }
        while b.order.len() > IDEMPOTENCY_TABLE_PER_SESSION {
            if let Some(old) = b.order.pop_front() {
                b.settled.remove(&old);
            }
        }
    }
    pub fn query(&self, session: &Option<String>, id: &str) -> Option<CommandAck> {
        self.lookup(session, id)
    }

    /// Admission. `session` is `None` when the command's session is unknown to the hub.
    pub fn admit(&mut self, raw: &Value, session: Option<&ConversationPublisher>) -> Decision {
        let env = match parse_command_envelope(raw) {
            Ok(e) => e,
            Err(e) => {
                let id = raw
                    .get("commandId")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let msg = match &e {
                    CommandError::Invalid(m) => m.clone(),
                    other => other.to_string(),
                };
                return Decision::Ack(reject(
                    &id,
                    AckStatus::Rejected,
                    e.reason_code(),
                    0,
                    Some(msg),
                ));
            }
        };
        if let Some(prev) = self.lookup(&env.session_id, &env.command_id) {
            // failed is a terminal fact and is not rewritten to duplicate.
            let mut a = prev;
            if a.status != AckStatus::Failed {
                a.status = AckStatus::Duplicate;
            }
            return Decision::Ack(a);
        }
        let Some(pubr) = session else {
            // Session-less admission: `createSession` /
            // `createSelectionSideSession` legitimately carry no session yet
            // (the executor creates it, detached). Every other command type
            // with an unknown session is rejected.
            if matches!(
                env.kind,
                CommandType::CreateSession | CommandType::CreateSelectionSideSession
            ) {
                let ack = CommandAck {
                    memory_enabled: None,
                    ttft_excluded: None,
                    command_id: env.command_id.clone(),
                    status: AckStatus::Accepted,
                    reason_code: None,
                    message: None,
                    revision_at_decision: 0,
                    result: None,
                };
                return Decision::Execute(env, ack);
            }
            return Decision::Ack(reject(
                &env.command_id,
                AckStatus::Rejected,
                "proto.sessionNotFound",
                0,
                None,
            ));
        };
        let rev = pubr.revision();
        if env.kind.requires_base_revision() {
            if env.kind.is_row_targeting()
                && env.base_log_epoch.as_deref() != Some(pubr.log_epoch())
            {
                return Decision::Ack(reject(
                    &env.command_id,
                    AckStatus::Stale,
                    "proto.staleLogEpoch",
                    rev,
                    None,
                ));
            }
            if env.base_revision != Some(rev) {
                return Decision::Ack(reject(
                    &env.command_id,
                    AckStatus::Stale,
                    "proto.staleRevision",
                    rev,
                    None,
                ));
            }
        }
        if env.kind.is_row_targeting() {
            let t = &env.payload["target"];
            let ok = match (t["rowId"].as_u64(), t["entityId"].as_str()) {
                (Some(r), Some(e)) => pubr.target_matches(r, e),
                _ => false,
            };
            if !ok {
                return Decision::Ack(reject(
                    &env.command_id,
                    AckStatus::Stale,
                    "proto.staleTarget",
                    rev,
                    None,
                ));
            }
        }
        let ack = CommandAck {
            memory_enabled: None,
            ttft_excluded: None,
            command_id: env.command_id.clone(),
            status: AckStatus::Accepted,
            reason_code: None,
            message: None,
            revision_at_decision: rev,
            result: None,
        };
        Decision::Execute(env, ack)
    }

    /// Fold the executor's outcome into the admission ack and remember it.
    pub fn settle(
        &mut self,
        env: &CommandEnvelope,
        mut ack: CommandAck,
        r: &ExecResult,
    ) -> CommandAck {
        ack.status = r.status;
        ack.reason_code = r.reason_code.clone();
        ack.message = r.message.clone();
        ack.result = r.result.clone();
        self.remember(env.session_id.clone(), ack.clone());
        ack
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed() -> SessionSeed {
        let mut s = SessionSeed::empty("s1");
        s.rows.push(
            serde_json::from_value(
                json!({"rowId": 1, "entityId": "e1", "kind": "assistantText", "text": ""}),
            )
            .unwrap(),
        );
        s.revision = 1;
        s
    }
    fn p() -> ConversationPublisher {
        ConversationPublisher::new(seed(), "epoch-1".into(), PublisherOptions::default())
    }
    fn text(a: &str) -> Vec<Delta> {
        vec![Delta::RowDelta {
            row_id: 1,
            path: StreamPath::Text,
            append: a.into(),
        }]
    }

    #[test]
    fn subscribe_without_base_sends_snapshot_and_commit_moves_watermark() {
        let mut p = p();
        let o = p.subscribe(1, None, Profile::Replayable, None);
        assert_eq!(o.ack.mode, Mode::Snapshot);
        let r = o.reservation.unwrap();
        assert_eq!(r.kind, DeliveryKind::Initial);
        assert_eq!(r.frame["fromSeq"], 0);
        assert_eq!(r.frame["payload"]["kind"], "snapshot");
        assert!(crate::frame::is_valid_conversation_frame(&r.frame));
        assert_eq!(p.sub_sent_seq(&o.ack.subscription_id), 0);
        assert!(p.commit(&r));
        assert_eq!(p.sub_sent_seq(&o.ack.subscription_id), p.seq());
        assert!(
            !p.commit(&r),
            "double commit is refused after in_flight cleared"
        );
    }

    #[test]
    fn online_frames_are_contiguous_and_coalesced() {
        let mut p = p();
        let o = p.subscribe(1, None, Profile::Replayable, None);
        p.commit(&o.reservation.unwrap());
        let t0 = Instant::now();
        p.ingest(text("a"), false, t0).unwrap();
        p.ingest(text("b"), false, t0).unwrap();
        assert!(p.due_flushes(t0).is_empty(), "window not elapsed");
        assert_eq!(
            p.due_flushes(t0 + Duration::from_millis(150)),
            vec![o.ack.subscription_id.clone()]
        );
        let r = p.reserve_flush(&o.ack.subscription_id).unwrap();
        assert_eq!(r.kind, DeliveryKind::Online);
        assert_eq!(r.frame["fromSeq"], 1);
        assert_eq!(r.frame["toSeq"], 3);
        let ds = r.frame["payload"]["deltas"].as_array().unwrap();
        assert_eq!(ds.len(), 1);
        assert_eq!(ds[0]["append"], "ab");
        assert!(
            p.reserve_flush(&o.ack.subscription_id).is_none(),
            "in flight"
        );
        assert!(p.commit(&r));
        assert!(
            p.reserve_flush(&o.ack.subscription_id).is_none(),
            "nothing new"
        );
    }

    #[test]
    fn structural_delta_bumps_revision_with_state_updated() {
        let mut p = p();
        let row: Row = serde_json::from_value(
            json!({"rowId": 2, "entityId": "e2", "kind": "assistantText", "text": "x"}),
        )
        .unwrap();
        p.ingest(vec![Delta::RowAppended { row }], false, Instant::now())
            .unwrap();
        assert_eq!(p.revision(), 2);
        let last = &p.log.back().unwrap().deltas;
        assert!(
            matches!(last.last(), Some(Delta::StateUpdated { patch }) if patch["revision"] == 2)
        );
        p.ingest(text("x"), false, Instant::now()).unwrap();
        assert_eq!(p.revision(), 2, "streaming appends do not bump revision");
    }

    #[test]
    fn resume_within_retention_and_epoch_rules() {
        let mut p = p();
        let t = Instant::now();
        for i in 0..5 {
            p.ingest(text(&i.to_string()), true, t).unwrap();
        }
        let base = |epoch: &str, seq| {
            Some(Base {
                log_epoch: epoch.into(),
                seq,
            })
        };
        let o = p.subscribe(1, base("epoch-1", 2), Profile::Replayable, None);
        assert_eq!(o.ack.mode, Mode::Resume);
        let r = o.reservation.unwrap();
        assert_eq!(
            (r.frame["fromSeq"].as_u64(), r.frame["toSeq"].as_u64()),
            (Some(2), Some(6))
        );
        // seq == current: resume, no frame
        let o = p.subscribe(2, base("epoch-1", 6), Profile::Replayable, None);
        assert_eq!(o.ack.mode, Mode::Resume);
        assert!(o.reservation.is_none());
        // wrong epoch / future seq -> snapshot
        assert_eq!(
            p.subscribe(3, base("epoch-0", 2), Profile::Replayable, None)
                .ack
                .mode,
            Mode::Snapshot
        );
        assert_eq!(
            p.subscribe(4, base("epoch-1", 99), Profile::Replayable, None)
                .ack
                .mode,
            Mode::Snapshot
        );
    }

    #[test]
    fn retention_floor_forces_snapshot() {
        let opts = PublisherOptions {
            retention: 3,
            ..Default::default()
        };
        let mut p = ConversationPublisher::new(seed(), "e".into(), opts);
        for i in 0..6 {
            p.ingest(text(&i.to_string()), true, Instant::now())
                .unwrap();
        }
        assert_eq!(p.floor_seq(), 4);
        let b = |seq| {
            Some(Base {
                log_epoch: "e".into(),
                seq,
            })
        };
        assert_eq!(
            p.subscribe(1, b(3), Profile::Replayable, None).ack.mode,
            Mode::Snapshot
        );
        assert_eq!(
            p.subscribe(2, b(4), Profile::Replayable, None).ack.mode,
            Mode::Resume
        );
    }

    #[test]
    fn resubscribe_replaces_and_resync_is_owned_and_supersedes() {
        let mut p = p();
        let a = p.subscribe(1, None, Profile::Replayable, None);
        let b = p.subscribe(1, None, Profile::Replayable, None);
        assert_eq!(b.replaced.as_deref(), Some(a.ack.subscription_id.as_str()));
        assert!(!p.has_subscription(&a.ack.subscription_id, 1));
        assert_eq!(
            p.resync(&b.ack.subscription_id, 2, None, false).err(),
            Some(PublishError::NotOwned)
        );
        let r1 = p
            .resync(&b.ack.subscription_id, 1, None, false)
            .unwrap()
            .reservation
            .unwrap();
        let r2 = p
            .resync(&b.ack.subscription_id, 1, None, true)
            .unwrap()
            .reservation
            .unwrap();
        assert_eq!(r2.kind, DeliveryKind::Recovery);
        assert!(!p.commit(&r1), "superseded reservation cannot commit");
        assert!(p.commit(&r2));
    }

    #[test]
    fn resync_resume_sends_empty_recovery_frame_when_nothing_missed() {
        let mut p = p();
        let o = p.subscribe(1, None, Profile::Replayable, None);
        p.commit(&o.reservation.unwrap());
        let base = Some(Base {
            log_epoch: "epoch-1".into(),
            seq: p.seq(),
        });
        let r = p.resync(&o.ack.subscription_id, 1, base, false).unwrap();
        assert_eq!(r.ack.mode, Mode::Resume);
        let f = r.reservation.unwrap();
        assert_eq!(f.kind, DeliveryKind::Recovery);
        assert_eq!(f.frame["payload"]["deltas"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn hidden_delta_creates_a_client_visible_gap() {
        let mut p = p();
        let o = p.subscribe(1, None, Profile::Replayable, None);
        p.commit(&o.reservation.unwrap());
        p.ingest(text("lost"), true, Instant::now()).unwrap();
        p.ingest(text("seen"), false, Instant::now()).unwrap();
        let r = p.reserve_flush(&o.ack.subscription_id).unwrap();
        assert_eq!(
            r.frame["fromSeq"], 2,
            "client is at seq 1, so this is a gap"
        );
    }

    #[test]
    fn buffer_overflow_degrades_to_online_snapshot() {
        let opts = PublisherOptions {
            buffer_max_ops: 2,
            ..Default::default()
        };
        let mut p = ConversationPublisher::new(seed(), "e".into(), opts);
        let o = p.subscribe(1, None, Profile::Replayable, None);
        p.commit(&o.reservation.unwrap());
        for i in 0..3 {
            let row: Row = serde_json::from_value(json!({"rowId": 10 + i, "entityId": format!("x{i}"), "kind": "assistantText", "text": ""})).unwrap();
            p.ingest(vec![Delta::RowAppended { row }], false, Instant::now())
                .unwrap();
        }
        let r = p.reserve_flush(&o.ack.subscription_id).unwrap();
        assert_eq!(r.frame["payload"]["kind"], "snapshot");
        assert_eq!(r.kind, DeliveryKind::Online);
        assert!(p.commit(&r));
        assert!(p.reserve_flush(&o.ack.subscription_id).is_none());
    }

    #[test]
    fn replayable_profile_drops_non_text_streams() {
        let mut p = p();
        let o = p.subscribe(1, None, Profile::Replayable, None);
        p.commit(&o.reservation.unwrap());
        p.ingest(
            vec![Delta::RowDelta {
                row_id: 1,
                path: StreamPath::SummaryText,
                append: "z".into(),
            }],
            false,
            Instant::now(),
        )
        .unwrap();
        let r = p.reserve_flush(&o.ack.subscription_id).unwrap();
        assert_eq!(r.frame["payload"]["deltas"].as_array().unwrap().len(), 0);
        assert_eq!(r.frame["toSeq"], 2, "range still covers the filtered seq");
    }

    #[test]
    fn snapshot_tail_window_and_rows_range() {
        let mut s = seed();
        for i in 2..=100u64 {
            s.rows.push(serde_json::from_value(json!({"rowId": i, "entityId": format!("e{i}"), "kind": "assistantText", "text": ""})).unwrap());
        }
        let p = ConversationPublisher::new(s, "e".into(), PublisherOptions::default());
        let w = p.wire_snapshot(None);
        assert_eq!(w.rows.window.len(), 60);
        assert_eq!(w.rows.window[0].row_id, 41);
        assert_eq!(w.rows.total_count, 100);
        assert_eq!(w.rows.first_row_id, Some(1));
        assert_eq!(p.wire_snapshot(Some(10)).rows.window.len(), 10);
        assert_eq!(p.wire_snapshot(Some(500)).rows.window.len(), 60);
        let r = p.rows_range(Some(41), 30);
        let ids: Vec<u64> = r["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x["rowId"].as_u64().unwrap())
            .collect();
        assert_eq!((ids[0], *ids.last().unwrap(), ids.len()), (11, 40, 30));
        assert_eq!(r["hasMore"], true);
        assert_eq!(
            p.rows_range(Some(41), 1000)["rows"]
                .as_array()
                .unwrap()
                .len(),
            40
        );
        assert_eq!(p.rows_range(Some(41), 1000)["hasMore"], false);
    }

    fn env(kind: &str, id: &str, extra: Value) -> Value {
        let mut v = json!({"commandId": id, "clientId": "c", "sessionId": "s1", "type": kind, "payload": {}, "issuedAt": 1});
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        v
    }

    #[test]
    fn inbox_cas_idempotency_and_executor() {
        let mut p = p();
        let mut inbox = CommandInbox::default();
        // unknown session
        assert!(
            matches!(inbox.admit(&env("sendText", "a", json!({})), None), Decision::Ack(a) if a.reason_code.as_deref() == Some("proto.sessionNotFound"))
        );
        // malformed (CAS command without baseRevision) -> rejected ack, not an RPC error
        assert!(
            matches!(inbox.admit(&env("pauseGoal", "b", json!({})), Some(&p)), Decision::Ack(a) if a.status == AckStatus::Rejected && a.reason_code.as_deref() == Some("proto.invalidPayload"))
        );
        // stale revision
        assert!(
            matches!(inbox.admit(&env("pauseGoal", "c", json!({"baseRevision": 9})), Some(&p)), Decision::Ack(a) if a.status == AckStatus::Stale && a.reason_code.as_deref() == Some("proto.staleRevision"))
        );
        // row-targeting: epoch is checked first
        let t = json!({"baseRevision": 1, "baseLogEpoch": "other", "payload": {"target": {"rowId": 1, "entityId": "e1"}}});
        assert!(
            matches!(inbox.admit(&env("retryTurn", "d", t), Some(&p)), Decision::Ack(a) if a.reason_code.as_deref() == Some("proto.staleLogEpoch"))
        );
        let t = json!({"baseRevision": 1, "baseLogEpoch": "epoch-1", "payload": {"target": {"rowId": 7, "entityId": "e7"}}});
        assert!(
            matches!(inbox.admit(&env("retryTurn", "e", t), Some(&p)), Decision::Ack(a) if a.reason_code.as_deref() == Some("proto.staleTarget"))
        );
        // accepted, executed, settled, then duplicate
        let raw = env("sendText", "f", json!({"payload": {"text": "hi"}}));
        let Decision::Execute(e, ack) = inbox.admit(&raw, Some(&p)) else {
            panic!()
        };
        assert_eq!(ack.revision_at_decision, 1);
        let res = DefaultExecutor.execute(&e, &p);
        for ev in &res.events {
            p.ingest(ev.clone(), false, Instant::now()).unwrap();
        }
        let fin = inbox.settle(&e, ack, &res);
        assert_eq!(fin.status, AckStatus::Accepted);
        assert_eq!(p.rows().len(), 2);
        assert_eq!(p.revision(), 2);
        assert!(
            matches!(inbox.admit(&raw, Some(&p)), Decision::Ack(a) if a.status == AckStatus::Duplicate)
        );
        // not-implemented settles failed and stays failed on retry
        let raw = env("compact", "g", json!({}));
        let Decision::Execute(e, ack) = inbox.admit(&raw, Some(&p)) else {
            panic!()
        };
        let res = DefaultExecutor.execute(&e, &p);
        assert_eq!(
            inbox.settle(&e, ack, &res).reason_code.as_deref(),
            Some("fault.command.notImplemented")
        );
        assert!(
            matches!(inbox.admit(&raw, Some(&p)), Decision::Ack(a) if a.status == AckStatus::Failed)
        );
        assert!(inbox.query(&Some("s1".into()), "f").is_some());
    }
}
