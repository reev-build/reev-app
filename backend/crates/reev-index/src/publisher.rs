//! seq accounting + snapshot/delta frame construction + one subscription per connection
//! (sessions-index-publisher.ts). Two-phase delivery: `subscribe_reserved`/`reserve_flush` hand out a
//! [`Reservation`]; the watermark only advances on [`SessionsIndexPublisher::commit`].
use crate::projection::{ConversationFacts, SessionsIndexProjection, SummaryExtra};
use crate::types::*;
use std::collections::{HashMap, HashSet, VecDeque};

const MAX_DELTA_LOG: usize = 512;
const MAX_COMMITTED_MEMO: usize = 4096;

#[derive(Debug, Clone, PartialEq)]
pub struct Reservation {
    pub delivery_kind: DeliveryKind,
    pub logical_frame_id: String,
    /// monotone per subscription (rejects stale PersistentProtocol replays)
    pub logical_frame_ordinal: u64,
    pub frame: SessionsIndexTopicFrame,
    token: u64,
    subscription_id: String,
}

#[derive(Debug, Clone)]
struct Subscription {
    subscription_id: String,
    connection_id: String,
    sent_seq: u64,
    in_flight: Option<Reservation>,
    next_logical_frame_ordinal: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubscribeMode {
    Snapshot,
    Resume,
}

#[derive(Debug)]
enum RollbackPlan {
    Subscribe { connection_id: String, previous: Option<Subscription>, token: u64 },
    Resync { prev_sent_seq: u64, prev_in_flight: Option<Reservation>, token: u64 },
}

#[derive(Debug)]
pub struct SubscribeResult {
    pub subscription_id: String,
    pub mode: SubscribeMode,
    pub reservation: Option<Reservation>,
    rollback: Option<RollbackPlan>,
}
impl SubscribeResult {
    pub fn frame(&self) -> Option<&SessionsIndexTopicFrame> {
        self.reservation.as_ref().map(|r| &r.frame)
    }
}

#[derive(Debug, Clone)]
pub struct Base {
    pub log_epoch: String,
    pub seq: u64,
}

pub struct SessionsIndexPublisher {
    projection: SessionsIndexProjection,
    pub workspace_id: String,
    pub log_epoch: String,
    now: Box<dyn FnMut() -> i64 + Send>,
    current_seq: u64,
    delta_log: VecDeque<(u64, SessionsIndexDelta)>,
    subscriptions: HashMap<String, Subscription>,
    subscription_id_by_connection: HashMap<String, String>,
    next_subscription_serial: u64,
    next_logical_frame_serial: u64,
    next_token: u64,
    committed: HashSet<u64>,
    committed_order: VecDeque<u64>,
}

impl SessionsIndexPublisher {
    pub fn new(workspace_id: impl Into<String>, log_epoch: impl Into<String>, now: impl FnMut() -> i64 + Send + 'static) -> Self {
        let (w, e) = (workspace_id.into(), log_epoch.into());
        Self {
            projection: SessionsIndexProjection::new(w.clone(), e.clone()),
            workspace_id: w,
            log_epoch: e,
            now: Box::new(now),
            current_seq: 0,
            delta_log: VecDeque::new(),
            subscriptions: HashMap::new(),
            subscription_id_by_connection: HashMap::new(),
            next_subscription_serial: 1,
            next_logical_frame_serial: 1,
            next_token: 1,
            committed: HashSet::new(),
            committed_order: VecDeque::new(),
        }
    }

    /// Forwarded to the projection: see `SessionsIndexProjection::set_sessions_root`.
    pub fn set_sessions_root(&mut self, root: impl Into<std::path::PathBuf>) {
        self.projection.set_sessions_root(root);
    }

    fn topic(&self) -> String {
        sessions_index_topic(&self.workspace_id)
    }
    pub fn seq(&self) -> u64 {
        self.current_seq
    }
    /// What a subscriber's snapshot frame carries: the sessions the sidebar renders, in order. Read-only,
    /// for a host or a test that needs to ask what the index holds without opening a subscription.
    pub fn snapshot(&self) -> SessionsIndexSnapshot {
        self.projection.get_snapshot()
    }

    /// Cold-start seed (store session without a live projection).
    pub fn seed(&mut self, summary: SessionSummary) {
        self.projection.seed(summary);
    }
    /// Migration re-read: fills summaries missing from the first cold seed, with normal deltas.
    pub fn merge_missing_stored_summaries(&mut self, summaries: Vec<SessionSummary>) -> bool {
        let deltas = summaries.into_iter().flat_map(|s| self.projection.insert_seed_if_missing(s)).collect();
        self.record(deltas)
    }
    pub fn ingest_conversation(&mut self, facts: &ConversationFacts, extra: &SummaryExtra) -> bool {
        let d = self.projection.upsert_from_conversation(facts, extra);
        self.record(d)
    }
    pub fn remove_session(&mut self, session_id: &str) -> bool {
        let d = self.projection.remove(session_id);
        self.record(d)
    }
    fn record(&mut self, deltas: Vec<SessionsIndexDelta>) -> bool {
        if deltas.is_empty() {
            return false;
        }
        for d in deltas {
            self.current_seq += 1;
            self.delta_log.push_back((self.current_seq, d));
        }
        while self.delta_log.len() > MAX_DELTA_LOG {
            self.delta_log.pop_front();
        }
        true
    }

    pub fn subscribe(&mut self, connection_id: &str, base: Option<&Base>) -> SubscribeResult {
        let r = self.subscribe_reserved(connection_id, base);
        if let Some(res) = &r.reservation {
            self.commit(res);
        }
        r
    }

    pub fn subscribe_reserved(&mut self, connection_id: &str, base: Option<&Base>) -> SubscribeResult {
        let previous_id = self.subscription_id_by_connection.get(connection_id).cloned();
        let previous = previous_id.as_ref().and_then(|id| self.subscriptions.get(id).cloned());
        if let Some(id) = &previous_id {
            self.subscriptions.remove(id);
        }
        let subscription_id = format!("six-{}-{}", self.log_epoch, self.next_subscription_serial);
        self.next_subscription_serial += 1;
        let sub = Subscription {
            subscription_id: subscription_id.clone(),
            connection_id: connection_id.to_string(),
            sent_seq: 0,
            in_flight: None,
            next_logical_frame_ordinal: 1,
        };
        self.subscriptions.insert(subscription_id.clone(), sub);
        self.subscription_id_by_connection.insert(connection_id.to_string(), subscription_id.clone());

        let can_resume = base.is_some_and(|b| b.log_epoch == self.log_epoch && self.can_resume_from(b.seq));
        let (mode, reservation) = if can_resume {
            let base_seq = base.expect("checked").seq;
            self.subscriptions.get_mut(&subscription_id).expect("just inserted").sent_seq = base_seq;
            let r = if base_seq == self.current_seq { None } else { Some(self.reserve_delta_frame(&subscription_id, DeliveryKind::Initial)) };
            (SubscribeMode::Resume, r)
        } else {
            let frame = self.snapshot_frame(&subscription_id);
            (SubscribeMode::Snapshot, Some(self.reserve_frame(&subscription_id, frame, DeliveryKind::Initial)))
        };
        let rollback = reservation.as_ref().map(|r| RollbackPlan::Subscribe { connection_id: connection_id.to_string(), previous, token: r.token });
        SubscribeResult { subscription_id, mode, reservation, rollback }
    }

    /// Undo a `subscribe_reserved` whose frame could not be delivered. False when no longer applicable.
    pub fn rollback(&mut self, result: &SubscribeResult) -> bool {
        let Some(plan) = &result.rollback else { return false };
        let id = &result.subscription_id;
        match plan {
            RollbackPlan::Subscribe { connection_id, previous, token } => {
                let valid = self.subscriptions.get(id).is_some_and(|s| s.in_flight.as_ref().is_some_and(|r| r.token == *token))
                    && self.subscription_id_by_connection.get(connection_id) == Some(id);
                if !valid {
                    return false;
                }
                self.subscriptions.remove(id);
                match previous {
                    Some(p) => {
                        self.subscriptions.insert(p.subscription_id.clone(), p.clone());
                        self.subscription_id_by_connection.insert(connection_id.clone(), p.subscription_id.clone());
                    }
                    None => {
                        self.subscription_id_by_connection.remove(connection_id);
                    }
                }
                true
            }
            RollbackPlan::Resync { prev_sent_seq, prev_in_flight, token } => {
                let Some(s) = self.subscriptions.get_mut(id) else { return false };
                if s.in_flight.as_ref().map(|r| r.token) != Some(*token) {
                    return false;
                }
                s.sent_seq = *prev_sent_seq;
                s.in_flight = prev_in_flight.clone();
                true
            }
        }
    }

    /// Same-subscription recovery: rebuild from the client's base, never trust sentSeq.
    pub fn resync_reserved(&mut self, subscription_id: &str, base: Option<&Base>, force_snapshot: bool) -> Option<SubscribeResult> {
        let sub = self.subscriptions.get_mut(subscription_id)?;
        let prev_sent_seq = sub.sent_seq;
        let prev_in_flight = sub.in_flight.take();
        let can_resume = !force_snapshot && base.is_some_and(|b| b.log_epoch == self.log_epoch && self.can_resume_from(b.seq));
        let (mode, reservation) = if can_resume {
            let b = base.expect("checked");
            self.subscriptions.get_mut(subscription_id).expect("exists").sent_seq = b.seq;
            let r = if b.seq == self.current_seq {
                let frame = SessionsIndexTopicFrame {
                    topic: self.topic(),
                    subscription_id: subscription_id.to_string(),
                    from_seq: b.seq,
                    to_seq: b.seq,
                    sent_at: ((self.now)()).into(),
                    payload: FramePayload::Deltas { deltas: vec![] },
                };
                self.reserve_frame(subscription_id, frame, DeliveryKind::Recovery)
            } else {
                self.reserve_delta_frame(subscription_id, DeliveryKind::Recovery)
            };
            (SubscribeMode::Resume, r)
        } else {
            self.subscriptions.get_mut(subscription_id).expect("exists").sent_seq = 0;
            let frame = self.snapshot_frame(subscription_id);
            (SubscribeMode::Snapshot, self.reserve_frame(subscription_id, frame, DeliveryKind::Recovery))
        };
        let token = reservation.token;
        Some(SubscribeResult {
            subscription_id: subscription_id.to_string(),
            mode,
            reservation: Some(reservation),
            rollback: Some(RollbackPlan::Resync { prev_sent_seq, prev_in_flight, token }),
        })
    }

    fn can_resume_from(&self, seq: u64) -> bool {
        if seq > self.current_seq {
            return false;
        }
        if seq == self.current_seq {
            return true;
        }
        self.delta_log.iter().find(|(s, _)| *s > seq).is_some_and(|(s, _)| *s == seq + 1)
    }

    pub fn unsubscribe(&mut self, subscription_id: &str, connection_id: Option<&str>) {
        let Some(s) = self.subscriptions.get(subscription_id) else { return };
        if connection_id.is_some_and(|c| s.connection_id != c) {
            return;
        }
        let conn = s.connection_id.clone();
        self.subscriptions.remove(subscription_id);
        if self.subscription_id_by_connection.get(&conn).map(String::as_str) == Some(subscription_id) {
            self.subscription_id_by_connection.remove(&conn);
        }
    }

    pub fn has_subscription(&self, subscription_id: &str, connection_id: Option<&str>) -> bool {
        self.subscriptions.get(subscription_id).is_some_and(|s| connection_id.is_none_or(|c| s.connection_id == c))
    }
    pub fn has_subscribers(&self) -> bool {
        !self.subscriptions.is_empty()
    }
    pub fn subscription_ids(&self) -> Vec<String> {
        let mut v: Vec<String> = self.subscriptions.keys().cloned().collect();
        v.sort();
        v
    }
    pub fn connection_id_for_subscription(&self, subscription_id: &str) -> Option<&str> {
        self.subscriptions.get(subscription_id).map(|s| s.connection_id.as_str())
    }

    fn snapshot_frame(&mut self, subscription_id: &str) -> SessionsIndexTopicFrame {
        SessionsIndexTopicFrame {
            topic: self.topic(),
            subscription_id: subscription_id.to_string(),
            from_seq: 0,
            to_seq: self.current_seq,
            sent_at: ((self.now)()).into(),
            payload: FramePayload::Snapshot { snapshot: self.projection.get_snapshot() },
        }
    }

    /// Drain the unsent delta frame of a subscription; None when nothing pending.
    pub fn flush(&mut self, subscription_id: &str) -> Option<SessionsIndexTopicFrame> {
        let r = self.reserve_flush(subscription_id)?;
        if !self.commit(&r) {
            return None;
        }
        Some(r.frame)
    }

    pub fn reserve_flush(&mut self, subscription_id: &str) -> Option<Reservation> {
        let sub = self.subscriptions.get(subscription_id)?;
        if let Some(r) = &sub.in_flight {
            return Some(r.clone());
        }
        if sub.sent_seq >= self.current_seq {
            return None;
        }
        Some(self.reserve_delta_frame(subscription_id, DeliveryKind::Online))
    }

    fn reserve_delta_frame(&mut self, subscription_id: &str, kind: DeliveryKind) -> Reservation {
        let sent_seq = self.subscriptions.get(subscription_id).expect("subscription exists").sent_seq;
        let pending: Vec<&(u64, SessionsIndexDelta)> = self.delta_log.iter().filter(|(s, _)| *s > sent_seq).collect();
        // The replay buffer dropped part of the range (seq gap) -> snapshot (equivalent under conflation).
        if pending.first().is_none_or(|(s, _)| *s != sent_seq + 1) {
            let frame = self.snapshot_frame(subscription_id);
            return self.reserve_frame(subscription_id, frame, kind);
        }
        let deltas = pending.iter().map(|(_, d)| d.clone()).collect();
        let frame = SessionsIndexTopicFrame {
            topic: self.topic(),
            subscription_id: subscription_id.to_string(),
            from_seq: sent_seq,
            to_seq: self.current_seq,
            sent_at: ((self.now)()).into(),
            payload: FramePayload::Deltas { deltas },
        };
        self.reserve_frame(subscription_id, frame, kind)
    }

    fn reserve_frame(&mut self, subscription_id: &str, frame: SessionsIndexTopicFrame, kind: DeliveryKind) -> Reservation {
        let serial = self.next_logical_frame_serial;
        self.next_logical_frame_serial += 1;
        let token = self.next_token;
        self.next_token += 1;
        let sub = self.subscriptions.get_mut(subscription_id).expect("subscription exists");
        let ordinal = sub.next_logical_frame_ordinal;
        sub.next_logical_frame_ordinal += 1;
        let r = Reservation {
            delivery_kind: kind,
            logical_frame_id: format!("{subscription_id}-lf-{serial}"),
            logical_frame_ordinal: ordinal,
            frame,
            token,
            subscription_id: subscription_id.to_string(),
        };
        sub.in_flight = Some(r.clone());
        r
    }

    /// Advance the watermark. Only valid while the subscription generation and in-flight reservation are current.
    pub fn commit(&mut self, r: &Reservation) -> bool {
        if self.committed.contains(&r.token) {
            return true;
        }
        let Some(sub) = self.subscriptions.get_mut(&r.subscription_id) else { return false };
        if sub.in_flight.as_ref().map(|x| x.token) != Some(r.token) {
            return false;
        }
        sub.sent_seq = r.frame.to_seq;
        sub.in_flight = None;
        self.committed.insert(r.token);
        self.committed_order.push_back(r.token);
        while self.committed_order.len() > MAX_COMMITTED_MEMO {
            if let Some(old) = self.committed_order.pop_front() {
                self.committed.remove(&old);
            }
        }
        true
    }
}

/// Workspace-level publisher lifecycle: dispose forbids later writes (registry.ts, sync core;
/// the async same-key serialisation is the caller's tokio mutex).
#[derive(Default)]
pub struct PublisherRegistry {
    publishers: HashMap<String, SessionsIndexPublisher>,
    disposed: bool,
}
pub const GATEWAY_DISPOSED_FAULT: &str = "fault.gateway.disposed";
impl PublisherRegistry {
    pub fn get_mut(&mut self, workspace_id: &str) -> Option<&mut SessionsIndexPublisher> {
        self.publishers.get_mut(workspace_id)
    }
    pub fn contains(&self, workspace_id: &str) -> bool {
        self.publishers.contains_key(workspace_id)
    }
    pub fn set(&mut self, workspace_id: &str, p: SessionsIndexPublisher) -> Result<(), &'static str> {
        self.ensure_active()?;
        self.publishers.insert(workspace_id.to_string(), p);
        Ok(())
    }
    pub fn keys(&self) -> Vec<String> {
        let mut k: Vec<String> = self.publishers.keys().cloned().collect();
        k.sort();
        k
    }
    pub fn ensure_active(&self) -> Result<(), &'static str> {
        if self.disposed {
            Err(GATEWAY_DISPOSED_FAULT)
        } else {
            Ok(())
        }
    }
    pub fn dispose(&mut self) {
        self.disposed = true;
        self.publishers.clear();
    }
}
