//! Retry policy: exponential backoff with jitter, Retry-After, retry classification.
use crate::types::ModelError;
use std::time::Duration;

/// A provider hint longer than this is the provider stalling us rather than pacing us
/// (apps/zcode-cli/packages/adapters/src/model/runner-retry.ts:15
/// `MAX_REASONABLE_RETRY_AFTER_MS = 5 * 60_000`).
pub const MAX_REASONABLE_RETRY_AFTER: Duration = Duration::from_secs(300);

#[derive(Debug, Clone)]
pub struct RetryPolicy {
    pub max_attempts: u32,
    pub base: Duration,
    pub cap: Duration,
    /// Exponential growth between attempts (reference: 2.0).
    pub factor: f64,
    /// 0.0..=1.0 fraction of the delay randomised downward.
    pub jitter: f64,
    /// Stop retrying when the waits already add up to this much (the provider is not coming back soon: report it).
    pub max_total_delay: Duration,
}

/// An environment override for one retry knob, or None when it is unset or unparseable. The knob
/// names are the reference's without its product prefix: a run that needs a longer budget than the
/// default gets it from the environment, not from a rebuild.
fn env_u32(name: &str) -> Option<u32> {
    std::env::var(name).ok().and_then(|v| v.trim().parse::<u32>().ok()).filter(|n| *n > 0)
}
fn env_f64(name: &str) -> Option<f64> {
    std::env::var(name).ok().and_then(|v| v.trim().parse::<f64>().ok()).filter(|f| f.is_finite() && *f > 0.0)
}
fn env_ms(name: &str) -> Option<Duration> {
    std::env::var(name).ok().and_then(|v| v.trim().parse::<u64>().ok()).filter(|n| *n > 0).map(Duration::from_millis)
}

impl Default for RetryPolicy {
    /// The reference's budget, because this agent runs long autonomous sessions and a provider
    /// hiccup must not kill a twenty-minute run after two and a half minutes: 10 retries (11
    /// attempts), 2s base, factor 2, 60s cap, jitter. The total-wait cap stays: a dead provider must
    /// not hang a turn forever, so once the waits add up to 8 minutes the error is reported.
    ///
    /// Overridable per run without a rebuild:
    ///   REEV_MODEL_RETRY_MAX_RETRIES   (retries, not attempts: attempts = this + 1)
    ///   REEV_MODEL_RETRY_BASE_DELAY_MS
    ///   REEV_MODEL_RETRY_BACKOFF_FACTOR
    ///   REEV_MODEL_RETRY_MAX_DELAY_MS
    ///   REEV_MODEL_RETRY_MAX_TOTAL_MS  (the dead-provider guard)
    fn default() -> Self {
        let retries = env_u32("REEV_MODEL_RETRY_MAX_RETRIES").unwrap_or(10);
        Self {
            max_attempts: retries.saturating_add(1),
            base: env_ms("REEV_MODEL_RETRY_BASE_DELAY_MS").unwrap_or(Duration::from_millis(2000)),
            cap: env_ms("REEV_MODEL_RETRY_MAX_DELAY_MS").unwrap_or(Duration::from_secs(60)),
            factor: env_f64("REEV_MODEL_RETRY_BACKOFF_FACTOR").unwrap_or(2.0),
            jitter: 0.25,
            max_total_delay: env_ms("REEV_MODEL_RETRY_MAX_TOTAL_MS").unwrap_or(Duration::from_secs(480)),
        }
    }
}
impl RetryPolicy {
    pub fn none() -> Self { Self { max_attempts: 1, ..Self::default() } }
    /// Delay before retry number `attempt` (1 = first retry). `rand01` in [0,1).
    ///
    /// No overload term: an overloaded provider (529/503) backs off exactly like any other retryable
    /// failure, because the reference's `calculateRetryDelay` has no such term
    /// (apps/zcode-cli/packages/adapters/src/model/runner-retry.ts:38-56).
    pub fn delay(&self, attempt: u32, err: &ModelError, rand01: f64) -> Duration {
        let uncapped = self.base.as_millis() as f64 * self.factor.max(1.0).powi(attempt.saturating_sub(1).min(16) as i32);
        let capped = uncapped.min(self.cap.as_millis() as f64);
        // A provider hint is honoured when it is reasonable (apps/zcode-cli/packages/adapters/src/model/runner-retry.ts:223-233): within
        // MAX_REASONABLE_RETRY_AFTER, or below the backoff we would have waited anyway. A hint longer
        // than both is the provider stalling us, so our own backoff stands. The port used to shorten
        // every hint to 120 s, which obeyed a three-minute hint at two minutes.
        if let Some(ra) = err.retry_after() {
            if ra <= MAX_REASONABLE_RETRY_AFTER || (ra.as_millis() as f64) < uncapped { return ra; }
        }
        let j = 1.0 - self.jitter.clamp(0.0, 1.0) * rand01.clamp(0.0, 0.999999);
        Duration::from_millis((capped * j) as u64)
    }
}

pub trait Sleeper: Send + Sync {
    /// Sleep up to `d`, returning early (false) if cancelled.
    fn sleep(&self, d: Duration, cancel: &crate::types::CancelToken) -> bool;
}
pub struct RealSleeper;
impl Sleeper for RealSleeper {
    fn sleep(&self, d: Duration, cancel: &crate::types::CancelToken) -> bool {
        let end = std::time::Instant::now() + d;
        while std::time::Instant::now() < end {
            if cancel.is_cancelled() { return false; }
            std::thread::sleep(Duration::from_millis(50).min(end.saturating_duration_since(std::time::Instant::now())));
        }
        !cancel.is_cancelled()
    }
}

/// Map an HTTP failure to a typed error. `body` is the (possibly JSON) error payload.
pub fn classify_http(status: u16, body: &str, retry_after: Option<Duration>) -> ModelError {
    let msg = extract_message(body);
    let lower = format!("{} {}", msg.to_lowercase(), body.chars().take(400).collect::<String>().to_lowercase());
    let overflow = lower.contains("context length") || lower.contains("context_length") || lower.contains("context window")
        || lower.contains("prompt is too long") || lower.contains("maximum context") || lower.contains("too many tokens")
        || lower.contains("input is too long") || lower.contains("exceeds the limit of");
    match status {
        401 | 403 => ModelError::Auth { status, message: msg },
        429 => ModelError::RateLimited { message: msg, retry_after },
        400 | 413 | 422 if overflow => ModelError::ContextOverflow(msg),
        408 | 409 | 500..=599 => ModelError::Unavailable { status, message: msg, retry_after },
        _ => ModelError::BadRequest { status, message: msg },
    }
}
pub fn extract_message(body: &str) -> String {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(body) {
        for p in [&v["error"]["message"], &v["message"], &v["error"], &v["msg"], &v["detail"]] {
            if let Some(s) = p.as_str() { return s.to_string(); }
        }
    }
    body.chars().take(500).collect()
}
/// `Retry-After`: delta seconds, or an HTTP date (IMF-fixdate). A date in the past gives zero.
pub fn parse_retry_after(v: &str) -> Option<Duration> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    parse_retry_after_at(v, now)
}
pub fn parse_retry_after_at(v: &str, now_unix: i64) -> Option<Duration> {
    let v = v.trim();
    if let Ok(s) = v.parse::<f64>() { return (s.is_finite() && s >= 0.0).then(|| Duration::from_secs_f64(s)); }
    let t = parse_http_date(v)?;
    Some(Duration::from_secs((t - now_unix).max(0) as u64))
}
/// `retry-after-ms` (OpenAI style): milliseconds.
pub fn parse_retry_after_ms(v: &str) -> Option<Duration> {
    v.trim().parse::<f64>().ok().filter(|s| s.is_finite() && *s >= 0.0).map(|ms| Duration::from_millis(ms as u64))
}
fn days_from_civil(year: i64, mon: i64, day: i64) -> i64 {
    // Howard Hinnant's algorithm
    let y = if mon <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if mon > 2 { mon - 3 } else { mon + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}
/// "Wed, 21 Oct 2026 07:28:00 GMT" to unix seconds.
fn parse_http_date(v: &str) -> Option<i64> {
    let rest = v.split_once(',').map(|x| x.1).unwrap_or(v);
    let mut it = rest.split_whitespace();
    let day: i64 = it.next()?.parse().ok()?;
    let mon = ["Jan","Feb","Mar","Apr","May","Jun","Jul","Aug","Sep","Oct","Nov","Dec"].iter().position(|m| it.clone().next().is_some_and(|x| x.eq_ignore_ascii_case(m)))? as i64 + 1;
    it.next();
    let year: i64 = it.next()?.parse().ok()?;
    let hms: Vec<i64> = it.next()?.split(':').filter_map(|x| x.parse().ok()).collect();
    if hms.len() != 3 || !(1..=31).contains(&day) { return None; }
    Some(days_from_civil(year, mon, day) * 86400 + hms[0] * 3600 + hms[1] * 60 + hms[2])
}
/// RFC 3339 ("2026-12-02T10:00:00Z", fractional seconds and +hh:mm offsets allowed) to unix seconds.
pub fn parse_rfc3339(v: &str) -> Option<i64> {
    let v = v.trim();
    let (date, time) = v.split_once(['T', 't', ' '])?;
    let mut d = date.split('-');
    let (y, m, dd): (i64, i64, i64) = (d.next()?.parse().ok()?, d.next()?.parse().ok()?, d.next()?.parse().ok()?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&dd) { return None; }
    let (clock, off) = if let Some(c) = time.strip_suffix(['Z', 'z']) { (c, 0i64) } else {
        let i = time.rfind(['+', '-'])?;
        let (c, o) = time.split_at(i);
        let sign = if o.starts_with('-') { -1 } else { 1 };
        let mut p = o[1..].split(':');
        let (oh, om): (i64, i64) = (p.next()?.parse().ok()?, p.next().unwrap_or("0").parse().ok()?);
        (c, sign * (oh * 3600 + om * 60))
    };
    let clock = clock.split('.').next()?;
    let hms: Vec<i64> = clock.split(':').filter_map(|x| x.parse().ok()).collect();
    if hms.len() != 3 { return None; }
    Some(days_from_civil(y, m, dd) * 86400 + hms[0] * 3600 + hms[1] * 60 + hms[2] - off)
}
/// Go-style duration as sent by OpenAI rate-limit headers: "1s", "6m0s", "20ms", "1h2m3.5s".
pub fn parse_go_duration(v: &str) -> Option<Duration> {
    let v = v.trim();
    if v.is_empty() { return None; }
    let (mut total, mut num) = (0f64, String::new());
    let mut chars = v.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() || c == '.' { num.push(c); continue; }
        let mut unit = c.to_string();
        while let Some(n) = chars.peek() { if n.is_ascii_alphabetic() || *n == 'µ' { unit.push(*n); chars.next(); } else { break; } }
        let n: f64 = num.parse().ok()?;
        num.clear();
        total += n * match unit.as_str() { "ms" => 0.001, "s" => 1.0, "m" => 60.0, "h" => 3600.0, "us" | "µs" => 0.000_001, _ => return None };
    }
    if !num.is_empty() { return None; }
    Some(Duration::from_secs_f64(total))
}
/// How long the provider says to wait, from response headers. `get` returns a header value by lower-case name.
/// Order: `retry-after-ms`, `retry-after` (seconds or HTTP date), then the rate-limit reset headers of the limits that are
/// exhausted (remaining == 0): OpenAI `x-ratelimit-reset-*` (Go durations), Anthropic `anthropic-ratelimit-*-reset` (RFC 3339).
/// The longest exhausted reset wins. `None` when the headers say nothing usable.
pub fn retry_after_from_headers(get: &dyn Fn(&str) -> Option<String>, now_unix: i64) -> Option<Duration> {
    if let Some(d) = get("retry-after-ms").and_then(|v| parse_retry_after_ms(&v)) { return Some(d); }
    if let Some(d) = get("retry-after").and_then(|v| parse_retry_after_at(&v, now_unix)) { return Some(d); }
    let mut best: Option<Duration> = None;
    let mut take = |d: Option<Duration>| if let Some(d) = d { best = Some(best.map_or(d, |b| b.max(d))); };
    for k in ["requests", "tokens"] {
        if get(&format!("x-ratelimit-remaining-{k}")).and_then(|v| v.trim().parse::<f64>().ok()) == Some(0.0) {
            take(get(&format!("x-ratelimit-reset-{k}")).and_then(|v| parse_go_duration(&v).or_else(|| v.trim().parse::<f64>().ok().map(Duration::from_secs_f64))));
        }
    }
    for k in ["requests", "tokens", "input-tokens", "output-tokens"] {
        if get(&format!("anthropic-ratelimit-{k}-remaining")).and_then(|v| v.trim().parse::<f64>().ok()) == Some(0.0) {
            take(get(&format!("anthropic-ratelimit-{k}-reset")).and_then(|v| parse_rfc3339(&v)).map(|t| Duration::from_secs((t - now_unix).max(0) as u64)));
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The formula, pinned to an explicit policy: what Default happens to be is covered by
    /// `defaults_match_reference_budget` below, so an environment override cannot flake this one.
    fn pinned() -> RetryPolicy {
        RetryPolicy { max_attempts: 11, base: Duration::from_millis(2000), cap: Duration::from_secs(60), factor: 2.0, jitter: 0.0, max_total_delay: Duration::from_secs(480) }
    }
    #[test]
    fn an_overloaded_provider_backs_off_like_any_other_5xx() {
        let p = pinned();
        let busy = ModelError::Unavailable { status: 529, message: "overloaded".into(), retry_after: None };
        let down = ModelError::Unavailable { status: 500, message: "x".into(), retry_after: None };
        assert_eq!(p.delay(1, &busy, 0.0), Duration::from_millis(2000), "no overload term: same wait as a 500");
        assert_eq!(p.delay(1, &down, 0.0), Duration::from_millis(2000));
        assert_eq!(p.max_total_delay, Duration::from_secs(480));
    }
    /// The shipped budget: 10 retries / 11 attempts, 2s base, factor 2, 60s cap, 8-minute total
    /// wait. Skipped when the run has set an override, because then the default is not in force.
    #[test]
    fn defaults_match_reference_budget() {
        let overridden = ["REEV_MODEL_RETRY_MAX_RETRIES", "REEV_MODEL_RETRY_BASE_DELAY_MS", "REEV_MODEL_RETRY_BACKOFF_FACTOR", "REEV_MODEL_RETRY_MAX_DELAY_MS", "REEV_MODEL_RETRY_MAX_TOTAL_MS"]
            .iter().any(|k| std::env::var(k).is_ok());
        if overridden { return; }
        let p = RetryPolicy::default();
        assert_eq!(p.max_attempts, 11);
        assert_eq!(p.base, Duration::from_millis(2000));
        assert_eq!(p.factor, 2.0);
        assert_eq!(p.cap, Duration::from_secs(60));
        assert_eq!(p.max_total_delay, Duration::from_secs(480));
        // The waits the default budget actually spends before the total cap stops it:
        // 2+4+8+16+32+60+60+60+60+60 = 362s, under the 480s guard.
        let e = ModelError::Network("x".into());
        let sum: u64 = (1..=10).map(|a| p.delay(a, &e, 0.0).as_secs()).sum();
        assert_eq!(sum, 362);
    }
    #[test]
    fn retry_after_forms() {
        assert_eq!(parse_retry_after_at("7", 0), Some(Duration::from_secs(7)));
        assert_eq!(parse_retry_after_at("1.5", 0), Some(Duration::from_millis(1500)));
        assert_eq!(parse_retry_after_at("-3", 0), None);
        assert_eq!(parse_retry_after_at("soon", 0), None);
        // 2026-10-21 07:28:00 UTC = 1792567680
        let t = 1_792_567_680;
        assert_eq!(parse_retry_after_at("Wed, 21 Oct 2026 07:28:00 GMT", t - 30), Some(Duration::from_secs(30)));
        assert_eq!(parse_retry_after_at("Wed, 21 Oct 2026 07:28:00 GMT", t + 5), Some(Duration::ZERO));
        assert_eq!(parse_retry_after_ms("250"), Some(Duration::from_millis(250)));
    }
    #[test]
    fn rate_limit_headers() {
        use std::collections::HashMap;
        let h = |pairs: &[(&str, &str)]| { let m: HashMap<String, String> = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(); move |k: &str| m.get(k).cloned() };
        let now = 1_792_567_680; // 2026-10-21T07:28:00Z
        assert_eq!(parse_rfc3339("2026-10-21T07:28:00Z"), Some(now));
        assert_eq!(parse_rfc3339("2026-10-21T09:28:00.250+02:00"), Some(now));
        assert_eq!(parse_rfc3339("2026-10-21T02:28:00-05:00"), Some(now));
        assert_eq!(parse_rfc3339("garbage"), None);
        assert_eq!(parse_go_duration("6m0s"), Some(Duration::from_secs(360)));
        assert_eq!(parse_go_duration("20ms"), Some(Duration::from_millis(20)));
        assert_eq!(parse_go_duration("1h2m3.5s"), Some(Duration::from_millis(3_723_500)));
        assert_eq!(parse_go_duration("5x"), None);
        assert_eq!(parse_go_duration("12"), None);
        // precedence
        assert_eq!(retry_after_from_headers(&h(&[("retry-after-ms", "250"), ("retry-after", "30")]), now), Some(Duration::from_millis(250)));
        assert_eq!(retry_after_from_headers(&h(&[("retry-after", "30")]), now), Some(Duration::from_secs(30)));
        // OpenAI: only exhausted limits count, longest wins
        let o = h(&[("x-ratelimit-remaining-requests", "10"), ("x-ratelimit-reset-requests", "9s"), ("x-ratelimit-remaining-tokens", "0"), ("x-ratelimit-reset-tokens", "1m30s")]);
        assert_eq!(retry_after_from_headers(&o, now), Some(Duration::from_secs(90)));
        // Anthropic: RFC 3339 resets
        let a = h(&[("anthropic-ratelimit-requests-remaining", "0"), ("anthropic-ratelimit-requests-reset", "2026-10-21T07:28:07Z"), ("anthropic-ratelimit-tokens-remaining", "5"), ("anthropic-ratelimit-tokens-reset", "2026-10-21T08:00:00Z")]);
        assert_eq!(retry_after_from_headers(&a, now), Some(Duration::from_secs(7)));
        assert_eq!(retry_after_from_headers(&h(&[]), now), None);
    }
    #[test]
    fn backoff_and_classify() {
        let p = pinned();
        let e = ModelError::Network("x".into());
        assert_eq!(p.delay(1, &e, 0.5), Duration::from_millis(2000));
        assert_eq!(p.delay(3, &e, 0.5), Duration::from_millis(8000));
        assert_eq!(p.delay(20, &e, 0.5), Duration::from_secs(60));
        let r = classify_http(429, r#"{"error":{"message":"slow down"}}"#, Some(Duration::from_secs(7)));
        assert_eq!(p.delay(1, &r, 0.0), Duration::from_secs(7));
        assert!(matches!(classify_http(400, r#"{"error":{"message":"prompt is too long: 300000 tokens"}}"#, None), ModelError::ContextOverflow(_)));
        assert!(matches!(classify_http(529, "overloaded", None), ModelError::Unavailable { .. }));
        assert!(matches!(classify_http(401, "{}", None), ModelError::Auth { .. }));
        assert!(!classify_http(400, "bad", None).is_retryable());
    }
}
