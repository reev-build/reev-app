//! The reset is the date the provider puts after its reset wording, not the first date anywhere in the message. A
//! request id, a log line or the day a plan started read as the reset puts the notice behind the clock, and the banner
//! drops a notice whose reset has passed (usage.rs): a real limit disappears without a word.
use reev_agent_models::quota::classify;

/// 2027-01-15T08:00:00Z.
const NOW: i64 = 1_800_000_000_000;

#[test]
fn the_reset_is_the_date_after_the_reset_wording_not_any_date_in_the_message() {
    // A past date earlier in the text (2026-01-05T09:00:00Z) used to become the reset, which hid a limit that lifts on
    // 2027-02-01T00:00:00Z.
    let n = classify("p", "rate_limited", "Usage limit reached for 5 hour. Request id 2026-01-05T09:00:00Z. Your limit will reset at 2027-02-01T00:00:00Z", NOW).unwrap();
    assert_eq!(n.resets_at_ms, Some(1_801_440_000_000));
    // A date with no reset wording beside it is not a reset: the notice keeps none instead of expiring on that date.
    let m = classify("p", "rate_limited", "Usage limit reached; this session started 2026-01-05T09:00:00Z", NOW).unwrap();
    assert_eq!(m.resets_at_ms, None);
}
