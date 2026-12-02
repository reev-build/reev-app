//! Automation scheduling math, ported from `automationCron.ts`, `automationCronValidation.ts` and
//! `automationIntervalCarrier.ts`. Pure and synchronous. Rust has no tz database, so every function takes
//! `off_s`, the host's local UTC offset in seconds at the relevant time (the original uses the process's
//! local zone). Times are epoch milliseconds like the original.
//! Cron: standard 5 fields (minute hour dom month dow) with lists, ranges, steps, month/day names,
//! `L` (last day of month), `n#k` (k-th weekday), `?`; when both dom and dow are restricted a day matches
//! if EITHER matches (croner's default legacy mode).
use crate::{ServiceError, ServiceResult};
use serde::{Deserialize, Serialize};

const MIN_MS: i64 = 60_000;
const ONE_SHOT_MISSED_RUN_GRACE_MS: i64 = 60_000;
const ONE_SHOT_STALE_TARGET_WINDOW_MS: i64 = 30 * 60_000;
const MAX_MONTHLY_INTERVAL: i64 = 1200;
const MAX_SESSION_INTERVAL: i64 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit { Minute, Hourly, Daily, Weekly, Monthly, Yearly }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MonthlyMode { Date, Weekday }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleRule {
    pub unit: Unit,
    pub interval: i64,
    pub hour: i64,
    pub minute: i64,
    pub anchor_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weekdays: Option<Vec<i64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub month_days: Option<Vec<i64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub months: Option<Vec<i64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monthly_mode: Option<MonthlyMode>,
}

fn bad<T>(m: &str) -> ServiceResult<T> { Err(ServiceError::Invalid(m.into())) }

// ---- local calendar helpers (fixed offset) ----
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    // month may overflow (JS Date semantics): normalise
    let (y, m) = (y + (m - 1).div_euclid(12), (m - 1).rem_euclid(12) + 1);
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468 + (d - 1)
}
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}
fn weekday_of_day(days: i64) -> i64 { (days + 4).rem_euclid(7) } // 0 = Sunday
fn days_in_month(y: i64, m: i64) -> i64 { days_from_civil(y, m + 1, 1) - days_from_civil(y, m, 1) }

#[derive(Clone, Copy)]
struct Local { y: i64, mo: i64, d: i64, h: i64, mi: i64, wd: i64, day: i64 }
fn local(ms: i64, off_s: i64) -> Local {
    let l = ms + off_s * 1000;
    let day = l.div_euclid(86_400_000);
    let rem = l.rem_euclid(86_400_000);
    let (y, mo, d) = civil_from_days(day);
    Local { y, mo, d, h: rem / 3_600_000, mi: rem % 3_600_000 / MIN_MS, wd: weekday_of_day(day), day }
}
/// Local wall-clock (day may overflow) -> epoch ms.
fn at(y: i64, mo: i64, d: i64, h: i64, mi: i64, off_s: i64) -> i64 {
    days_from_civil(y, mo, d) * 86_400_000 + h * 3_600_000 + mi * MIN_MS - off_s * 1000
}

// ---- cron ----
#[derive(Debug, Clone)]
pub struct Cron {
    minutes: [bool; 60],
    hours: [bool; 24],
    months: [bool; 13],
    dom: [bool; 32],
    dom_last: bool,
    dow: [bool; 7],
    dow_nth: Vec<(i64, i64)>,
    dow_last: Vec<i64>,
    dom_any: bool,
    dow_any: bool,
}

fn name_val(tok: &str, names: &[&str], base: i64) -> Option<i64> {
    let t = tok.to_ascii_lowercase();
    names.iter().position(|n| *n == t).map(|i| i as i64 + base)
}
const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
const DAYS: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];

impl Cron {
    pub fn parse(expr: &str) -> Result<Self, String> {
        let parts: Vec<&str> = expr.split_whitespace().collect();
        if parts.len() != 5 { return Err("cron must have 5 fields".into()); }
        let mut c = Cron { minutes: [false; 60], hours: [false; 24], months: [false; 13], dom: [false; 32], dom_last: false, dow: [false; 7], dow_nth: vec![], dow_last: vec![], dom_any: false, dow_any: false };
        let num = |t: &str, names: &[&str], base: i64| -> Result<i64, String> {
            t.parse::<i64>().ok().or_else(|| name_val(t, names, base)).ok_or_else(|| format!("bad value {t}"))
        };
        // generic list/range/step parser into a bool slice
        fn field(tok: &str, lo: i64, hi: i64, num: &dyn Fn(&str) -> Result<i64, String>, set: &mut dyn FnMut(i64)) -> Result<bool, String> {
            let mut any = false;
            for piece in tok.split(',') {
                let (range, step) = match piece.split_once('/') {
                    Some((r, s)) => (r, s.parse::<i64>().ok().filter(|s| *s >= 1).ok_or("bad step")?),
                    None => (piece, 1),
                };
                let (a, b) = if range == "*" || range == "?" {
                    any = any || step == 1;
                    (lo, hi)
                } else if let Some((a, b)) = range.split_once('-') {
                    (num(a)?, num(b)?)
                } else {
                    let v = num(range)?;
                    (v, if piece.contains('/') { hi } else { v })
                };
                if a < lo || b > hi || a > b { return Err(format!("{piece} out of range")); }
                let mut v = a;
                while v <= b { set(v); v += step; }
            }
            Ok(any)
        }
        field(parts[0], 0, 59, &|t| num(t, &[], 0), &mut |v| c.minutes[v as usize] = true)?;
        field(parts[1], 0, 23, &|t| num(t, &[], 0), &mut |v| c.hours[v as usize] = true)?;
        field(parts[3], 1, 12, &|t| num(t, &MONTHS, 1), &mut |v| c.months[v as usize] = true)?;
        // day of month with `L`
        {
            let tok = parts[2];
            let mut rest = vec![];
            for p in tok.split(',') { if p.eq_ignore_ascii_case("L") { c.dom_last = true; } else { rest.push(p); } }
            if rest.is_empty() { c.dom_any = false; } else {
                c.dom_any = field(&rest.join(","), 1, 31, &|t| num(t, &[], 0), &mut |v| c.dom[v as usize] = true)?;
            }
        }
        // day of week with `n#k` and `nL`
        {
            let mut rest = vec![];
            for p in parts[4].split(',') {
                if let Some((d, k)) = p.split_once('#') {
                    let d = num(d, &DAYS, 0)? % 7;
                    let k: i64 = k.parse().map_err(|_| "bad nth")?;
                    if !(1..=5).contains(&k) { return Err("nth out of range".into()); }
                    c.dow_nth.push((d, k));
                } else if let Some(d) = p.strip_suffix(['L', 'l']).filter(|d| !d.is_empty()) {
                    c.dow_last.push(num(d, &DAYS, 0)? % 7);
                } else { rest.push(p); }
            }
            if rest.is_empty() { c.dow_any = false; } else {
                c.dow_any = field(&rest.join(","), 0, 7, &|t| num(t, &DAYS, 0), &mut |v| c.dow[(v % 7) as usize] = true)?;
            }
        }
        Ok(c)
    }
    fn restricted_dom(&self) -> bool { !self.dom_any }
    fn restricted_dow(&self) -> bool { !self.dow_any }
    fn day_matches(&self, y: i64, mo: i64, d: i64, wd: i64) -> bool {
        if !self.months[mo as usize] { return false; }
        let dim = days_in_month(y, mo);
        let dom_ok = self.dom[d as usize] || (self.dom_last && d == dim) || self.dom_any;
        let dow_ok = self.dow[wd as usize]
            || self.dow_nth.iter().any(|(w, k)| *w == wd && (d - 1) / 7 + 1 == *k)
            || self.dow_last.iter().any(|w| *w == wd && d + 7 > dim)
            || self.dow_any;
        if self.restricted_dom() && self.restricted_dow() { dom_ok || dow_ok } else { dom_ok && dow_ok }
    }
    /// First fire strictly after `from` (ms).
    pub fn next_after(&self, from: i64, off_s: i64) -> Option<i64> {
        let start_min = (from + off_s * 1000).div_euclid(MIN_MS) + 1;
        let first_day = start_min.div_euclid(1440);
        for day in first_day..first_day + 366 * 9 {
            let (y, mo, d) = civil_from_days(day);
            if !self.day_matches(y, mo, d, weekday_of_day(day)) { continue; }
            let from_m = if day == first_day { start_min.rem_euclid(1440) } else { 0 };
            for m in from_m..1440 {
                if self.hours[(m / 60) as usize] && self.minutes[(m % 60) as usize] {
                    return Some((day * 1440 + m) * MIN_MS - off_s * 1000);
                }
            }
        }
        None
    }
    /// Last fire strictly before `from` (ms).
    pub fn prev_before(&self, from: i64, off_s: i64) -> Option<i64> {
        let l = from + off_s * 1000;
        let start_min = l.div_euclid(MIN_MS) - i64::from(l.rem_euclid(MIN_MS) == 0);
        let first_day = start_min.div_euclid(1440);
        for day in (first_day - 366 * 9..=first_day).rev() {
            let (y, mo, d) = civil_from_days(day);
            if !self.day_matches(y, mo, d, weekday_of_day(day)) { continue; }
            let to_m = if day == first_day { start_min.rem_euclid(1440) } else { 1439 };
            for m in (0..=to_m).rev() {
                if self.hours[(m / 60) as usize] && self.minutes[(m % 60) as usize] {
                    return Some((day * 1440 + m) * MIN_MS - off_s * 1000);
                }
            }
        }
        None
    }
}

pub fn is_valid_cron_expr(expr: &str) -> bool { Cron::parse(expr).is_ok() }

/// Next fire of a cron expression strictly after `from`; `None` when it never fires again.
pub fn compute_next_run_at(cron_expr: &str, from: i64, off_s: i64) -> ServiceResult<Option<i64>> {
    let c = Cron::parse(cron_expr).map_err(ServiceError::Invalid)?;
    Ok(c.next_after(from, off_s))
}

// ---- schedule rules ----
pub fn assert_valid_schedule_rule(r: &ScheduleRule) -> ServiceResult<()> {
    let m = |s: &str| ServiceError::Invalid(format!("非法的定时任务调度规则：{s}"));
    let ints = |v: &Option<Vec<i64>>, lo: i64, hi: i64| v.as_ref().is_some_and(|v| !v.is_empty() && v.iter().all(|x| (lo..=hi).contains(x)));
    if r.interval < 1 { return Err(m("interval 必须是正整数")); }
    if r.unit == Unit::Monthly && r.interval > MAX_MONTHLY_INTERVAL { return Err(m(&format!("monthly interval 不能超过 {MAX_MONTHLY_INTERVAL}"))); }
    if !(0..=23).contains(&r.hour) { return Err(m("hour 必须是 0-23 的整数")); }
    if !(0..=59).contains(&r.minute) { return Err(m("minute 必须是 0-59 的整数")); }
    if r.weekdays.is_some() && !ints(&r.weekdays, 0, 6) { return Err(m("weekdays 必须是 0-6 的非空整数数组")); }
    if r.unit == Unit::Weekly && !ints(&r.weekdays, 0, 6) { return Err(m("weekly 规则必须包含有效的 weekdays")); }
    if r.unit == Unit::Monthly {
        if r.monthly_mode == Some(MonthlyMode::Weekday) && !ints(&r.weekdays, 0, 6) { return Err(m("monthly weekday 规则必须包含有效的 weekdays")); }
        if r.monthly_mode != Some(MonthlyMode::Weekday) && !ints(&r.month_days, 1, 31) { return Err(m("monthly date 规则必须包含有效的 monthDays")); }
    }
    if r.months.is_some() && !ints(&r.months, 1, 12) { return Err(m("months 必须是 1-12 的非空整数数组")); }
    if r.month_days.is_some() && !ints(&r.month_days, 1, 31) { return Err(m("monthDays 必须是 1-31 的非空整数数组")); }
    Ok(())
}

/// Definition fingerprint ignoring `anchorAt` (used to tell display-only edits from schedule changes).
pub fn schedule_rule_definition(r: &ScheduleRule) -> String {
    let sorted = |v: &Option<Vec<i64>>| v.as_ref().map(|v| { let mut v = v.clone(); v.sort(); v });
    serde_json::json!([r.unit, r.interval, r.hour, r.minute, sorted(&r.weekdays), sorted(&r.month_days), sorted(&r.months), r.monthly_mode]).to_string()
}

fn first_weekday_of_month(y: i64, m: i64, wd: i64) -> (i64, i64, i64) {
    let first = days_from_civil(y, m, 1);
    (y, m, 1 + (wd - weekday_of_day(first) + 7).rem_euclid(7))
}

pub fn compute_schedule_rule_next_run_at(rule: &ScheduleRule, from: i64, off_s: i64) -> Option<i64> {
    let interval = rule.interval.max(1);
    let a = local(rule.anchor_at, off_s);
    let (h, mi) = (rule.hour, rule.minute);
    match rule.unit {
        Unit::Minute => {
            let step = interval * MIN_MS;
            let steps = ((from - rule.anchor_at).div_euclid(step) + 1).max(1);
            Some(rule.anchor_at + steps * step)
        }
        Unit::Hourly => {
            let base = at(a.y, a.mo, a.d, a.h, mi, off_s);
            let step = interval * 3_600_000;
            let steps = ((from - base).div_euclid(step) + 1).max(0);
            Some(base + steps * step)
        }
        Unit::Daily => (0..36_600).map(|i| at(a.y, a.mo, a.d + i * interval, h, mi, off_s)).find(|c| *c > from),
        Unit::Weekly => {
            let week_start = a.d - (a.wd + 6) % 7; // Monday of the anchor week
            let mut wds = rule.weekdays.clone().filter(|v| !v.is_empty()).unwrap_or_else(|| vec![1]);
            wds.sort(); // JS default sort is lexicographic; weekdays are single digits so identical
            let mut week = 0;
            while week < 5_220 {
                for wd in &wds {
                    let c = at(a.y, a.mo, week_start + week * 7 + (wd + 6) % 7, h, mi, off_s);
                    if c > from { return Some(c); }
                }
                week += interval;
            }
            None
        }
        Unit::Monthly => {
            let mut off = 0;
            while off <= 1200 {
                let (y, mo) = (a.y + (a.mo - 1 + off).div_euclid(12), (a.mo - 1 + off).rem_euclid(12) + 1);
                let cands: Vec<(i64, i64, i64)> = if rule.monthly_mode == Some(MonthlyMode::Weekday) {
                    vec![first_weekday_of_month(y, mo, rule.weekdays.as_ref().and_then(|v| v.first().copied()).unwrap_or(1))]
                } else {
                    let mut days = rule.month_days.clone().filter(|v| !v.is_empty()).unwrap_or_else(|| vec![1]);
                    days.sort();
                    days.into_iter().filter(|d| *d <= days_in_month(y, mo)).map(|d| (y, mo, d)).collect()
                };
                for (y, mo, d) in cands {
                    let c = at(y, mo, d, h, mi, off_s);
                    if c > from { return Some(c); }
                }
                off += interval;
            }
            None
        }
        Unit::Yearly => {
            let tm = rule.months.as_ref().and_then(|v| v.first().copied()).map(|m| (m - 1).rem_euclid(12) + 1).unwrap_or(a.mo);
            let td = rule.month_days.as_ref().and_then(|v| v.first().copied()).unwrap_or(a.d);
            let mut off = 0;
            while off < 400 {
                let y = a.y + off;
                if td <= days_in_month(y, tm) {
                    let c = at(y, tm, td, h, mi, off_s);
                    if c > from { return Some(c); }
                }
                off += interval;
            }
            None
        }
    }
}

/// `cronExpr` + optional `scheduleRule` (rule wins) -> next run.
pub fn compute_automation_next_run_at(cron_expr: &str, rule: Option<&ScheduleRule>, from: i64, off_s: i64) -> ServiceResult<Option<i64>> {
    match rule {
        Some(r) => Ok(compute_schedule_rule_next_run_at(r, from, off_s)),
        None => compute_next_run_at(cron_expr, from, off_s),
    }
}

pub fn is_one_shot(recurring: bool, max_runs: Option<i64>) -> bool { !recurring && max_runs.unwrap_or(1) <= 1 }

pub const STALE_ONE_SHOT: &str = "automation.staleOneShotSchedule";

pub struct RelativeDelay { pub cron_expr: String, pub rule: ScheduleRule }
/// "N minutes from now" anchored on the real clock (seconds preserved).
pub fn build_relative_delay_schedule(delay_minutes: i64, from: i64, off_s: i64) -> RelativeDelay {
    let t = local(from + delay_minutes * MIN_MS, off_s);
    RelativeDelay {
        cron_expr: format!("{} {} {} {} *", t.mi, t.h, t.d, t.mo),
        rule: ScheduleRule { unit: Unit::Minute, interval: delay_minutes, hour: t.h, minute: t.mi, anchor_at: from, weekdays: None, month_days: None, months: None, monthly_mode: None },
    }
}

fn is_fixed_calendar_cron(s: &str) -> bool {
    let p: Vec<&str> = s.split_whitespace().collect();
    p.len() == 5 && p[4] == "*" && p[..4].iter().all(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit()))
}

/// First fire for a new automation. A one-shot fixed month/day cron whose target minute just passed would
/// roll to next year: <1 min late runs now, up to 30 min late is rejected (`STALE_ONE_SHOT`), older keeps
/// next-year semantics.
pub fn compute_initial_next_run_at(cron_expr: &str, recurring: bool, rule: Option<&ScheduleRule>, from: i64, off_s: i64) -> ServiceResult<Option<i64>> {
    let next = compute_automation_next_run_at(cron_expr, rule, from, off_s)?;
    if recurring || rule.is_some() || !is_fixed_calendar_cron(cron_expr) { return Ok(next); }
    let c = Cron::parse(cron_expr).map_err(ServiceError::Invalid)?;
    let age = c.prev_before(from, off_s).filter(|p| from >= *p && from - *p <= ONE_SHOT_STALE_TARGET_WINDOW_MS).map(|p| from - p);
    let rolled = next.map_or(true, |n| n - from > ONE_SHOT_STALE_TARGET_WINDOW_MS);
    if let (Some(age), true) = (age, rolled) {
        if age < ONE_SHOT_MISSED_RUN_GRACE_MS { return Ok(Some(from)); }
        return Err(ServiceError::Project(STALE_ONE_SHOT.into()));
    }
    Ok(next)
}

pub fn infer_minute_interval_rule(cron_expr: &str, anchor_at: i64, off_s: i64) -> Option<ScheduleRule> {
    let p: Vec<&str> = cron_expr.split_whitespace().collect();
    if p.len() != 5 || p[1..].iter().any(|x| *x != "*") { return None; }
    let d = p[0].strip_prefix("*/")?;
    if d.starts_with('0') || d.is_empty() || !d.bytes().all(|b| b.is_ascii_digit()) { return None; }
    let n: i64 = d.parse().ok()?;
    let a = local(anchor_at, off_s);
    Some(ScheduleRule { unit: Unit::Minute, interval: n, hour: a.h, minute: a.mi, anchor_at, weekdays: None, month_days: None, months: None, monthly_mode: None })
}

/// Controlled "every N units" carrier -> authoritative rule; the compat cron supplies hour/minute/etc.
pub fn build_interval_schedule_rule(unit: Unit, interval: i64, cron_expr: &str, anchor_at: i64, off_s: i64) -> ScheduleRule {
    let parts: Vec<&str> = cron_expr.split_whitespace().collect();
    let single = |i: usize| parts.get(i).filter(|_| parts.len() >= 5).and_then(|t| t.parse::<i64>().ok());
    let list = |i: usize| parts.get(i).filter(|_| parts.len() >= 5).and_then(|t| {
        let v: Vec<i64> = t.split(',').filter_map(|x| x.parse().ok()).collect();
        (!v.is_empty() && *t != "*" && *t != "?").then_some(v)
    });
    let a = local(anchor_at, off_s);
    let (minute, hour) = (single(0).unwrap_or(a.mi), single(1).unwrap_or(a.h));
    let month_days = list(2).unwrap_or_else(|| vec![a.d]);
    let months = list(3).unwrap_or_else(|| vec![a.mo]);
    let weekdays = list(4).unwrap_or_else(|| vec![1]);
    let mut r = ScheduleRule { unit, interval, hour, minute, anchor_at, weekdays: None, month_days: None, months: None, monthly_mode: None };
    match unit {
        Unit::Minute => { r.hour = a.h; r.minute = a.mi; }
        Unit::Hourly => { r.hour = 0; }
        Unit::Daily => {}
        Unit::Weekly => r.weekdays = Some(weekdays),
        Unit::Monthly => { r.month_days = Some(month_days); r.monthly_mode = Some(MonthlyMode::Date); }
        Unit::Yearly => { r.months = Some(months); r.month_days = Some(month_days); }
    }
    r
}

#[derive(Default)]
pub struct CarrierInput { pub interval_unit: Option<Unit>, pub interval: Option<i64>, pub has_schedule_rule: bool, pub relative_delay_minutes: Option<i64>, pub recurring: Option<bool>, pub max_runs: Option<i64> }

pub fn assert_valid_interval_carrier(i: &CarrierInput) -> ServiceResult<()> {
    let m = |s: &str| ServiceError::Invalid(format!("非法的自定义重复入参：{s}"));
    if i.interval_unit.is_some() != i.interval.is_some() { return Err(m("intervalUnit 与 interval 必须同时提交或同时省略")); }
    if i.interval.is_some_and(|n| !(1..=MAX_SESSION_INTERVAL).contains(&n)) { return Err(m("interval 必须是 1-200 的整数")); }
    if i.interval_unit.is_some() {
        if i.relative_delay_minutes.is_some() { return Err(m("intervalUnit 是周期 carrier，不能与一次性 relativeDelayMinutes 同时提交")); }
        if i.has_schedule_rule { return Err(m("intervalUnit carrier 不能与直传 scheduleRule 同时提交")); }
        if i.recurring == Some(false) { return Err(m("intervalUnit carrier 必须使用 recurring=true")); }
        if i.max_runs.is_some() { return Err(m("intervalUnit carrier 不能与有限 maxRuns 同时提交")); }
    }
    Ok(())
}
