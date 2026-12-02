//! Property test (deterministic xorshift, fixed seeds): seq-resume convergence.
//!
//! A model client follows a publisher through random ingests, online flushes, disconnects and
//! resumes with its own (epoch, seq) base, stale epochs, and a tiny log retention (so resumes
//! fall past the floor and must degrade to a snapshot). Invariants after every delivery:
//!   R1 frames are contiguous: a deltas frame starts exactly at the client's seq;
//!   R2 once the client reaches the publisher's seq its view equals the publisher's snapshot
//!      (tail rows, state, revision);
//!   R3 a base from another epoch or beyond the head never resumes (always a snapshot).
use reev_protocol::apply::apply_delta;
use reev_protocol::frame::{ConversationSnapshot, Delta, Row};
use reev_protocol::publisher::{Base, ConversationPublisher, Mode, Profile, PublisherOptions, SessionSeed};
use serde_json::{json, Value};
use std::time::Instant;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
}

struct Client {
    snap: Option<ConversationSnapshot>,
    epoch: String,
}

fn row(id: u64) -> Row {
    serde_json::from_value(json!({"rowId": id, "entityId": format!("e{id}"), "kind": "assistantText", "text": format!("r{id}")})).unwrap()
}

fn apply(c: &mut Client, frame: &Value, epoch: &str) {
    let payload = &frame["payload"];
    let (from, to) = (frame["fromSeq"].as_u64().unwrap(), frame["toSeq"].as_u64().unwrap());
    match payload["kind"].as_str().unwrap() {
        "snapshot" => {
            assert_eq!(from, 0);
            c.snap = Some(serde_json::from_value(payload["snapshot"].clone()).unwrap());
        }
        "deltas" => {
            let s = c.snap.as_mut().expect("deltas before any snapshot");
            assert_eq!(from, s.seq, "R1: frame must start at the client's seq");
            let ds: Vec<Delta> = serde_json::from_value(payload["deltas"].clone()).unwrap();
            for d in &ds {
                apply_delta(s, d);
            }
            s.seq = to;
        }
        k => panic!("unexpected payload kind {k}"),
    }
    c.epoch = epoch.to_string();
}

fn check_converged(c: &Client, p: &ConversationPublisher) {
    let Some(s) = c.snap.as_ref() else { return };
    if s.seq != p.seq() {
        return;
    }
    let head = p.wire_snapshot(None);
    assert_eq!(s.state, head.state, "R2 state");
    let n = head.rows.window.len().min(s.rows.window.len()).min(20);
    assert_eq!(
        serde_json::to_value(&s.rows.window[s.rows.window.len() - n..]).unwrap(),
        serde_json::to_value(&head.rows.window[head.rows.window.len() - n..]).unwrap(),
        "R2 tail rows"
    );
    assert_eq!(s.rows.total_count, head.rows.total_count);
}

#[test]
fn resume_converges_under_random_ingest_disconnects_and_stale_bases() {
    for seed in 1..=200u64 {
        let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let opts = PublisherOptions { retention: 3 + r.below(10) as usize, ..Default::default() };
        let mut p = ConversationPublisher::new(SessionSeed::empty("s"), format!("ep{seed}"), opts);
        let mut c = Client { snap: None, epoch: String::new() };
        let mut next_row = 1u64;
        let mut conn = 1u64;
        let mut sub: Option<String> = None;
        let t0 = Instant::now();
        for _step in 0..80 {
            // random ingest burst
            for _ in 0..r.below(4) {
                let d = match r.below(3) {
                    0 => Delta::RowAppended { row: row(next_row) },
                    1 if next_row > 1 => serde_json::from_value(json!({"op": "row.delta", "rowId": 1 + r.below(next_row - 1), "path": "text", "append": "x"})).unwrap(),
                    _ => Delta::StateUpdated { patch: serde_json::from_value(json!({"meta": {"title": format!("t{}", r.below(100)), "titleSource": "generated"}})).unwrap() },
                };
                if matches!(d, Delta::RowAppended { .. }) {
                    next_row += 1;
                }
                p.ingest(vec![d], false, t0).unwrap();
            }
            match r.below(4) {
                0 | 1 => {
                    if let Some(id) = &sub {
                        if let Some(res) = p.reserve_flush(id) {
                            apply(&mut c, &res.frame, p.log_epoch());
                            assert!(p.commit(&res));
                        }
                    }
                }
                2 => {
                    // reconnect: resume from the client's base, a stale epoch, or a future seq
                    conn += 1;
                    let (base, must_snapshot) = match (r.below(4), &c.snap) {
                        (0, _) | (_, None) => (None, true),
                        (1, Some(s)) => (Some(Base { log_epoch: "other-epoch".into(), seq: s.seq }), true),
                        (2, Some(s)) => (Some(Base { log_epoch: c.epoch.clone(), seq: p.seq() + 1 + r.below(5) }), true),
                        (_, Some(s)) => (Some(Base { log_epoch: c.epoch.clone(), seq: s.seq }), false),
                    };
                    let o = p.subscribe(conn, base, Profile::Replayable, None);
                    if must_snapshot {
                        assert_eq!(o.ack.mode, Mode::Snapshot, "R3");
                    }
                    sub = Some(o.ack.subscription_id.clone());
                    if let Some(res) = o.reservation {
                        apply(&mut c, &res.frame, p.log_epoch());
                        assert!(p.commit(&res));
                    }
                }
                _ => {}
            }
            check_converged(&c, &p);
        }
        // final drain converges
        if let Some(id) = &sub {
            while let Some(res) = p.reserve_flush(id) {
                apply(&mut c, &res.frame, p.log_epoch());
                assert!(p.commit(&res));
            }
            assert_eq!(c.snap.as_ref().unwrap().seq, p.seq(), "seed {seed}: drained to head");
            check_converged(&c, &p);
        }
    }
}
