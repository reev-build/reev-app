//! Pure mappers of usage-stats: quota limits, subscription pick and time ranges.
//! Ported from usage-stats/providers/{bigmodelUsageQuotaMapper,bigmodelUsageMonitorRange}.ts.
//! Local-time behavior of the original (`new Date(...)`) is parameterized by a UTC offset in seconds
//! (the host passes the device offset; tests use 0).
use crate::{ServiceError, ServiceResult};
use serde_json::{json, Map, Value};

// ---------- civil date helpers (proleptic Gregorian, days since 1970-01-01) ----------
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}
pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}
pub fn date_key(days: i64) -> String {
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}
fn key_days(k: &str) -> i64 {
    let mut it = k.split('-').map(|p| p.parse::<i64>().unwrap_or(0));
    days_from_civil(it.next().unwrap_or(1970), it.next().unwrap_or(1), it.next().unwrap_or(1))
}
pub fn add_days_to_date_key(k: &str, n: i64) -> String { date_key(key_days(k) + n) }
fn iso_from_ms(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    let rem = ms.rem_euclid(86_400_000);
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z", rem / 3_600_000, rem / 60_000 % 60, rem / 1000 % 60, rem % 1000)
}

// ---------- quota mapper ----------
fn num(v: &Value, k: &str) -> Option<Value> { v.get(k).filter(|x| x.is_number()).cloned() }

fn normalize_usage_details(d: Option<&Value>) -> Value {
    let Some(a) = d.and_then(Value::as_array) else { return json!([]) };
    Value::Array(a.iter().filter(|x| x.get("modelCode").map(Value::is_string).unwrap_or(false)).map(|x| {
        let mut o = Map::new();
        o.insert("modelCode".into(), x["modelCode"].clone());
        if let Some(n) = x.get("displayName").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()) { o.insert("displayName".into(), json!(n)); }
        o.insert("usage".into(), x.get("usage").filter(|u| u.is_number()).cloned().unwrap_or(json!(0)));
        Value::Object(o)
    }).collect())
}

/// `normalizeLimits`: keep limits with a non-empty string `type`, copy known numeric fields, normalize usageDetails.
pub fn normalize_limits(limits: Option<&Value>) -> Vec<Value> {
    let Some(a) = limits.and_then(Value::as_array) else { return vec![] };
    a.iter().filter(|l| l.get("type").and_then(Value::as_str).map(|t| !t.is_empty()).unwrap_or(false)).map(|l| {
        let mut o = Map::new();
        o.insert("type".into(), l["type"].clone());
        for k in ["unit", "number", "usage", "currentValue", "remaining", "percentage", "nextResetTime"] {
            if let Some(v) = num(l, k) { o.insert(k.into(), v); }
        }
        o.insert("usageDetails".into(), normalize_usage_details(l.get("usageDetails")));
        Value::Object(o)
    }).collect()
}

pub fn pick_primary_limit(limits: &[Value]) -> Option<&Value> {
    limits.iter().find(|l| l["type"] == "TIME_LIMIT")
        .or_else(|| limits.iter().find(|l| l.get("remaining").map(Value::is_number).unwrap_or(false)))
        .or_else(|| limits.first())
}

pub fn format_plan_name(level: &str) -> String {
    let mut c = level.chars();
    let first: String = c.next().map(|f| f.to_uppercase().collect()).unwrap_or_default();
    format!("GLM Coding {}{}", first, c.as_str().to_lowercase())
}

pub fn is_no_plan_message(m: &str) -> bool { m.contains("不存在coding plan") || m.contains("没有资格") }

fn is_coding_plan_product(v: &Value) -> bool {
    ["productId", "productName"].iter().any(|k| v.get(*k).and_then(Value::as_str).map(|s| s.to_lowercase().contains("coding")).unwrap_or(false))
}
pub fn is_active_personal_coding_plan(v: &Value) -> bool {
    is_coding_plan_product(v) && v.get("status").and_then(Value::as_str) == Some("VALID") && v.get("inCurrentPeriod") == Some(&Value::Bool(true))
}

/// `new Date(s).toISOString()` for "YYYY-MM-DD[ T]HH:MM:SS" read as host-local time (`offset_secs` east of UTC).
pub fn parse_local_datetime(value: Option<&str>, offset_secs: i64) -> Option<String> {
    let t = value?.trim();
    if t.is_empty() { return None; }
    let n = if t.contains('T') || !t.contains(' ') { t.to_string() } else { t.replacen(' ', "T", 1) };
    let b = n.as_bytes();
    let d = |i: usize, l: usize| n.get(i..i + l).and_then(|s| s.parse::<i64>().ok());
    if b.len() < 10 || b[4] != b'-' || b[7] != b'-' { return None; }
    let (y, mo, da) = (d(0, 4)?, d(5, 2)?, d(8, 2)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&da) { return None; }
    let (h, mi, s) = if b.len() >= 19 && b[10] == b'T' && b[13] == b':' && b[16] == b':' { (d(11, 2)?, d(14, 2)?, d(17, 2)?) } else if b.len() == 10 { (0, 0, 0) } else { return None };
    // date-only forms are UTC in JS; date-time without zone is local
    let off = if b.len() == 10 { 0 } else { offset_secs };
    let ms = (days_from_civil(y, mo, da) * 86_400 + h * 3600 + mi * 60 + s - off) * 1000;
    Some(iso_from_ms(ms))
}

fn valid_period_end(valid: Option<&str>, off: i64) -> Option<String> {
    let s = valid?;
    // last `\d{4}-\d{2}-\d{2}( |T)\d{2}:\d{2}:\d{2}` or date-only match
    let b = s.as_bytes();
    let is_d = |i: usize| i + 10 <= b.len() && b[i..i + 4].iter().all(u8::is_ascii_digit) && b[i + 4] == b'-' && b[i + 5..i + 7].iter().all(u8::is_ascii_digit) && b[i + 7] == b'-' && b[i + 8..i + 10].iter().all(u8::is_ascii_digit);
    let is_t = |i: usize| i + 9 <= b.len() && (b[i] == b' ' || b[i] == b'T') && b[i + 1..i + 3].iter().all(u8::is_ascii_digit) && b[i + 3] == b':' && b[i + 4..i + 6].iter().all(u8::is_ascii_digit) && b[i + 6] == b':' && b[i + 7..i + 9].iter().all(u8::is_ascii_digit);
    let mut last = None;
    let mut i = 0;
    while i + 10 <= b.len() {
        if is_d(i) { let l = if is_t(i + 10) { 19 } else { 10 }; last = Some(&s[i..i + l]); i += l; } else { i += 1; }
    }
    parse_local_datetime(last, off)
}

/// `pickCurrentSubscriptionFromList`.
pub fn pick_current_subscription_from_list(list: Option<&Value>, offset_secs: i64) -> Option<Value> {
    let a = list?.as_array().filter(|a| !a.is_empty())?;
    let cur = a.iter().find(|s| is_active_personal_coding_plan(s))?;
    let product_id = cur.get("productId").and_then(Value::as_str).filter(|s| !s.is_empty())?;
    let auto = matches!(cur.get("autoRenew"), Some(Value::Bool(true))) || cur.get("autoRenew").and_then(Value::as_i64) == Some(1);
    let next = parse_local_datetime(cur.get("nextRenewTime").and_then(Value::as_str), offset_secs);
    let renew = if auto { next.clone() } else { None };
    // auto-renew: nextRenewTime is the next charge, not the end; otherwise it is the entitlement end
    let expire = match (&next, auto) { (Some(n), false) => Some(n.clone()), _ => valid_period_end(cur.get("valid").and_then(Value::as_str), offset_secs) };
    Some(json!({
        "productId": product_id,
        "productName": cur.get("productName").and_then(Value::as_str).unwrap_or(product_id),
        "billingCycle": cur.get("billingCycle").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()),
        "renewTime": renew,
        "expireTime": expire,
    }))
}

// ---------- time ranges ----------
const MONITOR_MAX_RANGE_DAYS: i64 = 30;

fn fmt_monitor(local_secs: i64) -> String {
    let (days, rem) = (local_secs.div_euclid(86_400), local_secs.rem_euclid(86_400));
    format!("{} {:02}:{:02}:{:02}", date_key(days), rem / 3600, rem / 60 % 60, rem % 60)
}

/// `resolveUsageTimeRange`: `now_ms` is the current epoch ms, `offset_secs` the host UTC offset.
pub fn resolve_usage_time_range(range: Option<&str>, now_ms: i64, offset_secs: i64) -> (String, String) {
    let days = match range { Some("7d") => 7, Some("30d") => 30, _ => 30 }.min(MONITOR_MAX_RANGE_DAYS);
    let today = (now_ms / 1000 + offset_secs).div_euclid(86_400);
    let end = today * 86_400 + 23 * 3600 + 59 * 60 + 59;
    let start = (today - (days - 1)) * 86_400;
    (fmt_monitor(start), fmt_monitor(end))
}

/// `resolveCodingPlanUsageTimeRange`. `today_key` is the current date in the request timezone
/// (the host resolves IANA zones; Rust has no tz database here).
pub fn resolve_coding_plan_usage_time_range(req: &Value, today_key: &str) -> ServiceResult<Value> {
    let err = |m: &str| ServiceError::Invalid(m.to_string());
    let hourly: Vec<String> = (0..24).map(|h| format!("{h:02}:00:00")).collect();
    let daily = |start: &str, n: i64| -> Vec<String> { (0..n).map(|i| add_days_to_date_key(start, i)).collect() };
    let mk = |start: &str, end: &str, gran: &str, x: Vec<String>| json!({
        "startTime": format!("{start} 00:00:00"), "endTime": format!("{end} 23:59:59"),
        "granularity": gran, "xTime": x, "startDateKey": start, "endDateKey": end,
    });
    match req.get("range").and_then(Value::as_str) {
        Some("today") => Ok(mk(today_key, today_key, "hour", hourly)),
        Some("7d") => { let s = add_days_to_date_key(today_key, -6); Ok(mk(&s, today_key, "day", daily(&s, 7))) }
        Some("30d") => { let s = add_days_to_date_key(today_key, -29); Ok(mk(&s, today_key, "day", daily(&s, 30))) }
        Some("custom") => {
            let norm = |k: &str, label: &str| -> ServiceResult<String> {
                let t = req.get(k).and_then(Value::as_str).map(str::trim).unwrap_or("");
                let b = t.as_bytes();
                if b.len() == 10 && b[4] == b'-' && b[7] == b'-' && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit()) { Ok(t.into()) } else { Err(err(&format!("coding_plan_usage_custom_{label}_date_invalid"))) }
            };
            let s = norm("customStartDate", "start")?;
            let e = norm("customEndDate", "end")?;
            let days = key_days(&e) - key_days(&s) + 1;
            if days <= 0 { return Err(err("coding_plan_usage_custom_range_invalid_order")); }
            if days > MONITOR_MAX_RANGE_DAYS { return Err(err("coding_plan_usage_custom_range_too_long")); }
            Ok(mk(&s, &e, "day", daily(&s, days)))
        }
        _ => Err(err("coding_plan_usage_range_invalid")),
    }
}

// ---------- usageStatsConfig.ts ----------

/// `USAGE_STATS_CONFIG.unknownModelKey`: bucket for usage rows whose model is missing.
pub const USAGE_STATS_UNKNOWN_MODEL_KEY: &str = "__unknown__";

/// `USAGE_STATS_CONFIG.ranges`: days covered by a usage-stats range label ("7d" | "30d").
pub fn usage_stats_range_days(range: &str) -> Option<u32> {
    match range {
        "7d" => Some(7),
        "30d" => Some(30),
        _ => None,
    }
}
