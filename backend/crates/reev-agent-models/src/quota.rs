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
    pub fn to_json(&self) -> Value {
        json!({"kind":self.kind,"message":self.message,"resetsAtMs":self.resets_at_ms,"resetTimezoneAssumed":self.tz_assumed,"providerId":self.provider_id,"ts":self.ts})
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

/// First `YYYY-MM-DD[ T]HH:MM[:SS]` with optional `Z` / `+hh:mm` in the text. Returns (ms, offset_was_given).
fn find_datetime(s: &str) -> Option<(i64, bool)> {
    let b = s.as_bytes();
    let dig = |i: usize| b.get(i).is_some_and(|c| c.is_ascii_digit());
    let num = |i: usize, n: usize| s.get(i..i + n).and_then(|x| x.parse::<i64>().ok());
    for i in 0..b.len().saturating_sub(15) {
        if !(dig(i) && dig(i + 3) && b[i + 4] == b'-' && b[i + 7] == b'-' && (b[i + 10] == b' ' || b[i + 10] == b'T') && b[i + 13] == b':') { continue; }
        let (y, mo, d, h, mi) = (num(i, 4)?, num(i + 5, 2)?, num(i + 8, 2)?, num(i + 11, 2)?, num(i + 14, 2)?);
        if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 { continue; }
        let mut j = i + 16;
        let mut sec = 0;
        if b.get(j) == Some(&b':') && dig(j + 1) { sec = num(j + 1, 2).unwrap_or(0); j += 3; }
        if b.get(j) == Some(&b'.') { j += 1; while dig(j) { j += 1; } }
        let (mut off, mut given) = (0i64, false);
        if b.get(j) == Some(&b'Z') { given = true; }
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
    let plan = l.contains("usage_limit") || l.contains("usage limit") || l.contains("plan limit") || l.contains("subscription_sharing") || l.contains("5 hour")
        || l.contains("weekly limit") || l.contains("monthly limit") || l.contains("quota exceeded") || l.contains("quota reached") || l.contains("limit will reset") || l.contains("limit reached");
    let k = if balance { "insufficient_balance" } else if plan { "plan_limit" } else if kind == "rate_limited" { "rate_limit" } else { return None };
    let (mut resets, mut tz_assumed) = (None, false);
    if let Some((ms, given)) = find_datetime(message) { resets = Some(ms); tz_assumed = !given; }
    else if let Some(d) = find_duration_ms(message) { resets = Some(now_ms + d); }
    // A plain rate limit without a reset is the ordinary throttle: no banner.
    if k == "rate_limit" && resets.map_or(true, |r| r - now_ms < 10 * 60_000) { return None; }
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
}
