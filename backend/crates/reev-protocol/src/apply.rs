//! Client apply algorithm (reference `apply.ts` + sync rules 1-11).
//! Pure: callers feed acks and frames, and act on the returned [`Outcome`].
use crate::frame::{ConversationSnapshot, Delta, Payload, StreamPath, TopicFrame};
use crate::wire::DeliveryKind;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Base {
    pub log_epoch: String,
    pub seq: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DropReason {
    ForeignSubscription,
    AlreadyApplied,
    OnlineDuringRecovery,
    NoBase,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Applied,
    Dropped(DropReason),
    /// Continuity gap: issue ONE resync with this base (single flight).
    Resync {
        base: Option<Base>,
        force_snapshot: bool,
    },
    /// A resync is already in flight; nothing to send.
    ResyncPending,
    /// Frame content was rejected; terminal after a repeat.
    ContentRejected,
}

#[derive(Debug, Default)]
pub struct ConversationStore {
    pub subscription_id: Option<String>,
    pub log_epoch: Option<String>,
    pub seq: u64,
    pub has_applied_base: bool,
    pub snapshot: Option<ConversationSnapshot>,
    recovery_in_flight: bool,
    recovery_seen: bool,
    successor_resync: bool,
    invalid_payload_strikes: u8,
}

impl ConversationStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ack from subscribe/resync. An ack alone never creates a base.
    pub fn on_ack(&mut self, subscription_id: &str, log_epoch: &str) {
        if self.subscription_id.as_deref() != Some(subscription_id) {
            self.has_applied_base = false;
            self.snapshot = None;
            self.seq = 0;
        }
        self.subscription_id = Some(subscription_id.into());
        self.log_epoch = Some(log_epoch.into());
    }

    pub fn resume_base(&self) -> Option<Base> {
        if !self.has_applied_base {
            return None;
        }
        Some(Base {
            log_epoch: self.log_epoch.clone()?,
            seq: self.seq,
        })
    }

    /// Mark a resync as sent (starts the 30 s first-frame deadline owned by the caller).
    pub fn resync_sent(&mut self) {
        self.recovery_in_flight = true;
        self.recovery_seen = false;
        self.successor_resync = false;
    }

    pub fn recovery_in_flight(&self) -> bool {
        self.recovery_in_flight
    }

    /// Deadline passed with no recovery frame.
    pub fn recovery_timed_out(&mut self) -> Outcome {
        self.recovery_in_flight = false;
        Outcome::Resync {
            base: self.resume_base(),
            force_snapshot: true,
        }
    }

    pub fn apply(&mut self, frame: &TopicFrame, delivery: DeliveryKind) -> Outcome {
        if self.subscription_id.as_deref() != Some(&frame.subscription_id) {
            return Outcome::Dropped(DropReason::ForeignSubscription);
        }
        match &frame.payload {
            Payload::Snapshot { snapshot } => {
                self.snapshot = Some(snapshot.clone());
                self.seq = frame.to_seq;
                if let Some(s) = self.snapshot.as_mut() {
                    s.seq = frame.to_seq;
                }
                self.log_epoch = Some(snapshot.log_epoch.clone());
                self.has_applied_base = true;
                self.invalid_payload_strikes = 0;
                if delivery == DeliveryKind::Recovery {
                    self.finish_recovery();
                }
                Outcome::Applied
            }
            Payload::Deltas { deltas } => {
                if !self.has_applied_base {
                    return Outcome::Dropped(DropReason::NoBase);
                }
                if frame.to_seq <= self.seq {
                    if delivery == DeliveryKind::Recovery {
                        self.recovery_seen = true;
                        self.finish_recovery();
                    }
                    return Outcome::Dropped(DropReason::AlreadyApplied);
                }
                if delivery == DeliveryKind::Online && self.recovery_in_flight {
                    if self.recovery_seen {
                        self.successor_resync = true;
                    }
                    return Outcome::Dropped(DropReason::OnlineDuringRecovery);
                }
                if frame.from_seq != self.seq {
                    if self.recovery_in_flight {
                        return Outcome::ResyncPending;
                    }
                    return Outcome::Resync {
                        base: self.resume_base(),
                        force_snapshot: delivery == DeliveryKind::Recovery,
                    };
                }
                let snap = self.snapshot.as_mut().expect("base implies snapshot");
                for d in deltas {
                    apply_delta(snap, d);
                }
                snap.seq = frame.to_seq;
                self.seq = frame.to_seq;
                if delivery == DeliveryKind::Recovery {
                    self.finish_recovery();
                }
                Outcome::Applied
            }
        }
    }

    fn finish_recovery(&mut self) {
        self.recovery_in_flight = false;
        self.recovery_seen = false;
    }

    /// Assembly fault for this subscription. Invalid payload skips straight to forceSnapshot,
    /// and a repeat is terminal (`fault.subscription.contentRejected`).
    pub fn on_assembly_fault(&mut self, reason: &str) -> Outcome {
        if crate::assembler::is_deterministic_content_fault(Some(reason)) {
            self.invalid_payload_strikes += 1;
            self.recovery_in_flight = false;
            if self.invalid_payload_strikes >= 2 {
                return Outcome::ContentRejected;
            }
            return Outcome::Resync {
                base: self.resume_base(),
                force_snapshot: true,
            };
        }
        if self.recovery_in_flight {
            return Outcome::ResyncPending;
        }
        Outcome::Resync {
            base: self.resume_base(),
            force_snapshot: false,
        }
    }
}

pub fn apply_delta(s: &mut ConversationSnapshot, d: &Delta) {
    match d {
        Delta::RowAppended { row } => {
            s.rows.window.push(row.clone());
            s.rows.total_count += 1;
            if s.rows.first_row_id.is_none() {
                s.rows.first_row_id = Some(row.row_id);
            }
        }
        Delta::RowUpserted { row } => {
            if let Some(slot) = s.rows.window.iter_mut().find(|r| r.row_id == row.row_id) {
                *slot = row.clone();
            }
        }
        Delta::RowRemoved { from_row_id } => {
            let before = s.rows.window.len();
            s.rows.window.retain(|r| r.row_id < *from_row_id);
            let removed = (before - s.rows.window.len()) as u64;
            s.rows.total_count = s.rows.total_count.saturating_sub(removed);
            if s.rows.window.is_empty() {
                s.rows.total_count = 0;
                s.rows.first_row_id = None;
            }
        }
        Delta::RowDelta {
            row_id,
            path,
            append,
        } => {
            let Some(row) = s.rows.window.iter_mut().find(|r| r.row_id == *row_id) else {
                return;
            };
            let target = match path {
                StreamPath::Text => row.rest.get_mut("text"),
                StreamPath::InputText => row.rest.get_mut("inputText"),
                StreamPath::SummaryText => row.rest.get_mut("summaryText"),
                StreamPath::OutputText => {
                    row.rest.get_mut("output").and_then(|o| o.get_mut("text"))
                }
            };
            match target {
                Some(Value::String(t)) => t.push_str(append),
                Some(v) if v.is_null() => *v = Value::String(append.clone()),
                None if matches!(
                    path,
                    StreamPath::Text | StreamPath::InputText | StreamPath::SummaryText
                ) =>
                {
                    let key = match path {
                        StreamPath::Text => "text",
                        StreamPath::InputText => "inputText",
                        _ => "summaryText",
                    };
                    row.rest.insert(key.into(), Value::String(append.clone()));
                }
                _ => {}
            }
        }
        Delta::StateUpdated { patch } => {
            for (k, v) in patch {
                // Whole-key replace, never deep merge.
                if k == "revision" {
                    if let Some(n) = v.as_u64() {
                        s.revision = n;
                    }
                    continue;
                }
                s.state.insert(k.clone(), v.clone());
            }
        }
        _ => {} // pluginUi.* and workflowRun.* do not touch the conversation snapshot rows/state here
    }
}
