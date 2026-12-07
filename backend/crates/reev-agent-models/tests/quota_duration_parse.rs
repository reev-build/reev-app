//! A wait quoted at the end of a sentence is still a wait. The stop belongs to the sentence, and a notice that parses
//! no reset is kept until a later success clears it (usage.rs), which for a throttle that lifts in 20 minutes is never:
//! the banner claims a spent plan for the rest of the session.
use reev_agent_models::quota::classify;

const NOW: i64 = 1_800_000_000_000;

#[test]
fn a_duration_at_the_end_of_a_sentence_is_still_a_duration() {
    // Sentence-final: the unit carries the full stop.
    let a = classify("p", "rate_limited", "Plan limit reached, try again in 20 minutes.", NOW).unwrap();
    assert_eq!(a.resets_at_ms, Some(NOW + 1_200_000));
    // Mid-sentence: the same clause followed by more text, which is the shape the provider's own 429 has.
    let b = classify("openai", "rate_limited", "Rate limit reached for gpt-4o. Please try again in 20 minutes. Visit https://platform.openai.com/account/rate-limits to learn more.", NOW).unwrap();
    assert_eq!(b.resets_at_ms, Some(NOW + 1_200_000));
    // The fix is not "strip punctuation": a decimal still reads as a decimal.
    let c = classify("p", "rate_limited", "Plan limit reached, try again in 1.5 hours", NOW).unwrap();
    assert_eq!(c.resets_at_ms, Some(NOW + 5_400_000));
}
