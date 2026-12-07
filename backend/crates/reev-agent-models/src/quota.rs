//! Plan / balance limit notices for the quota banner. Providers report "you ran out" in many shapes (ChatGPT plan
//! sharing codes, OpenAI `insufficient_quota`, coding-plan "usage limit reached, resets at ...", long Retry-After).
//! `classify` turns a model error (kind + message) into one `QuotaNotice` the app can show as a banner; a successful
//! call from the same provider clears it. Wire codes beyond the ones named here are matched by wording only.
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq)]
pub struct QuotaNotice {
    /// `plan_limit` (window/plan usage used up), `insufficient_balance` (credit/billing), `rate_limit` (short throttle).
    pub kind: String,
    pub message: String,
    /// When the limit should lift, if the provider said so (ms since epoch).
    pub resets_at_ms: Option<i64>,
    /// The reset time was written without a UTC offset, so UTC was assumed.
    pub tz_assumed: bool,
    pub provider_id: String,
    pub ts: i64,
}
impl QuotaNotice {
    /// What the banner shows: the provider's text, plus the one thing a reader cannot infer - a reset time written with
    /// no zone was read as UTC, and someone in another zone will take it as local time. `resetTimezoneAssumed` was
    /// published and read by nobody; this is its reader.
    fn shown_message(&self) -> String {
        if self.tz_assumed && self.resets_at_ms.is_some() {
            format!("{} (the reset time was read as UTC: the provider gave no zone)", self.message)
        } else {
            self.message.clone()
        }
    }
    pub fn to_json(&self) -> Value {
        json!({"kind":self.kind,"message":self.shown_message(),"resetsAtMs":self.resets_at_ms,"resetTimezoneAssumed":self.tz_assumed,"providerId":self.provider_id,"ts":self.ts})
    }
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Words a provider puts in front of the time a limit lifts. A date anywhere else in the message - a request id, a log
/// line, the day a plan started - is not the reset.
const RESET_CUES: [&str; 5] = ["reset", "renew", "restored", "available again", "unlock"];

/// First `YYYY-MM-DD[ T]HH:MM[:SS]` with optional `Z` / `+hh:mm` at or after byte `from` of the lowercased text.
/// Returns (ms, offset_was_given).
fn datetime_after(l: &str, from: usize) -> Option<(i64, bool)> {
    let b = l.as_bytes();
    let dig = |i: usize| b.get(i).is_some_and(|c| c.is_ascii_digit());
    let num = |i: usize, n: usize| l.get(i..i + n).and_then(|x| x.parse::<i64>().ok());
    for i in from..b.len().saturating_sub(15) {
        if !(dig(i) && dig(i + 3) && b[i + 4] == b'-' && b[i + 7] == b'-' && (b[i + 10] == b' ' || b[i + 10] == b't') && b[i + 13] == b':') { continue; }
        let (y, mo, d, h, mi) = (num(i, 4)?, num(i + 5, 2)?, num(i + 8, 2)?, num(i + 11, 2)?, num(i + 14, 2)?);
        if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 { continue; }
        let mut j = i + 16;
        let mut sec = 0;
        if b.get(j) == Some(&b':') && dig(j + 1) { sec = num(j + 1, 2).unwrap_or(0); j += 3; }
        if b.get(j) == Some(&b'.') { j += 1; while dig(j) { j += 1; } }
        let (mut off, mut given) = (0i64, false);
        if b.get(j) == Some(&b'z') { given = true; }
        else if matches!(b.get(j), Some(b'+') | Some(b'-')) && dig(j + 1) && dig(j + 2) {
            let sign = if b[j] == b'-' { -1 } else { 1 };
            let oh = num(j + 1, 2).unwrap_or(0);
            let om = if b.get(j + 3) == Some(&b':') { num(j + 4, 2).unwrap_or(0) } else if dig(j + 3) { num(j + 3, 2).unwrap_or(0) } else { 0 };
            off = sign * (oh * 60 + om) * 60_000;
            given = true;
        }
        let ms = (days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + sec) * 1000 - off;
        return Some((ms, given));
    }
    None
}

/// The reset time the text names: the first datetime that follows a reset cue. A date with no cue beside it is not a
/// reset - reading one as the reset put the notice behind the clock as soon as that date passed, and the banner drops a
/// notice whose reset has passed (usage.rs), so a real limit vanished without a word.
fn find_datetime(s: &str) -> Option<(i64, bool)> {
    let l = s.to_lowercase();
    let mut cues: Vec<usize> = RESET_CUES.iter().flat_map(|c| l.match_indices(c).map(|(at, m)| at + m.len())).collect();
    cues.sort_unstable();
    cues.dedup();
    cues.into_iter().find_map(|from| datetime_after(&l, from))
}

/// "in 2 hours 30 minutes", "after 45 minutes", "try again in 20s", "1h 5m".
fn find_duration_ms(s: &str) -> Option<i64> {
    let l = s.to_lowercase();
    let toks: Vec<&str> = l.split(|c: char| !(c.is_alphanumeric() || c == '.')).filter(|t| !t.is_empty()).collect();
    let mut total = 0f64;
    let mut found = false;
    let mut i = 0;
    while i < toks.len() {
        let t = toks[i];
        // "2h", "30m", "45s" or "2" + unit word
        let split = t.find(|c: char| c.is_alphabetic()).unwrap_or(t.len());
        let (n, unit) = if split > 0 && split < t.len() { (t[..split].parse::<f64>().ok(), &t[split..]) } else { (t.parse::<f64>().ok(), toks.get(i + 1).copied().unwrap_or("")) };
        if let Some(n) = n {
            // A clause at the end of a sentence carries the full stop into the unit ("try again in 20 minutes."), and a
            // unit that does not match is no duration at all: the notice then keeps no reset, and the banner keeps it
            // until a later success from the same provider clears it. The period is the only punctuation the split above
            // leaves inside a token, so trimming it here cannot join two words, and a decimal keeps the dot in the number.
            let unit = unit.trim_end_matches('.');
            let mult = match unit { "d" | "day" | "days" => 86_400_000.0, "h" | "hr" | "hrs" | "hour" | "hours" => 3_600_000.0,
                "m" | "min" | "mins" | "minute" | "minutes" => 60_000.0, "s" | "sec" | "secs" | "second" | "seconds" => 1000.0, _ => 0.0 };
            if mult > 0.0 && (i == 0 || toks[..i].iter().rev().take(3).any(|w| ["in", "after", "again", "reset", "resets", "retry", "within"].contains(w)) || found) {
                total += n * mult; found = true;
            }
        }
        i += 1;
    }
    found.then_some(total as i64)
}

pub fn classify(provider_id: &str, kind: &str, message: &str, now_ms: i64) -> Option<QuotaNotice> {
    let l = message.to_lowercase();
    let balance = l.contains("insufficient_quota") || l.contains("insufficient balance") || l.contains("insufficient_balance") || l.contains("out of credit")
        || l.contains("credit balance is too low") || l.contains("billing") && (l.contains("hard limit") || l.contains("not active") || l.contains("payment"))
        || l.contains("exceeded your current quota") || l.contains("arrearage") || l.contains("account balance");
    // Wording that names a plan or a window outright: a provider saying one of these means the account is spent, with
    // or without a reset time to quote.
    let plan_named = l.contains("usage_limit") || l.contains("usage limit") || l.contains("plan limit") || l.contains("subscription_sharing") || l.contains("5 hour")
        || l.contains("weekly limit") || l.contains("monthly limit") || l.contains("quota exceeded") || l.contains("quota reached") || l.contains("limit will reset");
    // "limit reached" alone is not one of those: a per-minute throttle says it too ("Rate limit reached ... try again
    // in 12ms"). It counts as a plan limit only when no short reset contradicts it, so the reset is read first.
    let plan = plan_named || l.contains("limit reached");
    let k = if balance { "insufficient_balance" } else if plan { "plan_limit" } else if kind == "rate_limited" { "rate_limit" } else { return None };
    let (mut resets, mut tz_assumed) = (None, false);
    if let Some((ms, given)) = find_datetime(message) { resets = Some(ms); tz_assumed = !given; }
    else if let Some(d) = find_duration_ms(message) { resets = Some(now_ms + d); }
    // A plain rate limit without a reset is the ordinary throttle: no banner. And a reset under ten minutes away is that
    // same throttle whatever the wording was, because the banner outlives the wait: a notice with no reset is kept until
    // a later success from the same provider clears it, so calling a 12ms wait a plan limit leaves "usage limit reached"
    // on screen for an account that is not limited. Wording that names the window is still a plan limit.
    if kind == "rate_limited" && !balance && !plan_named && resets.is_none_or(|r| r - now_ms < 10 * 60_000) { return None; }
    let k = if k == "rate_limit" { "plan_limit" } else { k };
    Some(QuotaNotice { kind: k.into(), message: message.chars().take(300).collect(), resets_at_ms: resets, tz_assumed, provider_id: provider_id.into(), ts: now_ms })
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: i64 = 1_800_000_000_000;
    #[test]
    fn plan_limit_with_reset_time() {
        let n = classify("zai", "rate_limited", "Usage limit reached for 5 hour. Your limit will reset at 2026-12-02 14:30:00", NOW).unwrap();
        assert_eq!(n.kind, "plan_limit");
        assert!(n.tz_assumed);
        // 2026-12-02 14:30 UTC
        assert_eq!(n.resets_at_ms, Some(1_796_221_800_000));
        let z = classify("zai", "rate_limited", "limit will reset at 2026-12-02T14:30:00+08:00", NOW).unwrap();
        assert!(!z.tz_assumed);
        assert_eq!(z.resets_at_ms, Some(1_796_221_800_000 - 8 * 3_600_000));
    }
    #[test]
    fn chatgpt_sharing_and_balance_and_duration() {
        let c = classify("chatgpt", "rate_limited", "subscription_sharing_usage_limit_exceeded", NOW).unwrap();
        assert_eq!((c.kind.as_str(), c.resets_at_ms), ("plan_limit", None));
        let b = classify("openai", "rate_limited", "You exceeded your current quota, please check your plan and billing details. insufficient_quota", NOW).unwrap();
        assert_eq!(b.kind, "insufficient_balance");
        let d = classify("p", "rate_limited", "Plan limit reached, try again in 2 hours 30 minutes", NOW).unwrap();
        assert_eq!(d.resets_at_ms, Some(NOW + 9_000_000));
        let e = classify("p", "rate_limited", "plan limit reached. resets in 45m", NOW).unwrap();
        assert_eq!(e.resets_at_ms, Some(NOW + 2_700_000));
    }
    #[test]
    fn ordinary_throttle_and_other_errors_give_no_banner() {
        assert!(classify("p", "rate_limited", "Too many requests, slow down", NOW).is_none());
        assert!(classify("p", "rate_limited", "Rate limit, retry in 20s", NOW).is_none());
        assert!(classify("p", "unavailable", "overloaded", NOW).is_none());
        assert!(classify("p", "bad_request", "invalid json", NOW).is_none());
    }
    /// The provider's own 429 for a per-minute token cap: `limit reached` is in the text and the wait it names is
    /// 12ms. This is a throttle, not a spent plan - and a plan notice here sticks, because a notice with no reset is
    /// kept until a later success from the same provider clears it (usage.rs), which for a 12ms wait is never.
    #[test]
    fn a_short_throttle_is_not_a_plan_limit_even_when_it_says_limit_reached() {
        let m = "Rate limit reached for gpt-4o in organization org-abc123 on tokens per min (TPM): Limit 30000, Used 30000, Requested 500. Please try again in 12ms. Visit https://platform.openai.com/account/rate-limits to learn more.";
        assert_eq!(classify("openai", "rate_limited", m, NOW), None);
        // The same wording with a wait long enough to matter still reports the window it lifts.
        let long = classify("openai", "rate_limited", "Rate limit reached for gpt-4o. Please try again in 2 hours 30 minutes", NOW).unwrap();
        assert_eq!((long.kind.as_str(), long.resets_at_ms), ("plan_limit", Some(NOW + 9_000_000)));
        // A short wait the parser does read is the same throttle.
        assert_eq!(classify("openai", "rate_limited", "Rate limit reached for gpt-4o, try again in 20 seconds", NOW), None);
        // And a throttle with no reset at all must not leave a notice up that only a later success can clear.
        assert_eq!(classify("openai", "rate_limited", "Rate limit reached for gpt-4o", NOW), None);
        // Wording that names the window is still a plan limit, even when the provider quotes a short retry with it.
        assert_eq!(classify("zai", "rate_limited", "Usage limit reached for 5 hour, try again in 12ms", NOW).map(|n| n.kind), Some("plan_limit".to_string()));
    }
}
