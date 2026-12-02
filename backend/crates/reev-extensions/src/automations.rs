//! Scheduled tasks: 5-field cron + event triggers, with missed-run auto-resume.
use serde_json::{json, Value};

/// Parsed cron (minute hour dom month dow); dow 0-7 (0 and 7 = Sunday). Times are UTC minutes since epoch.
#[derive(Debug, Clone, PartialEq)]
pub struct Cron { min: Vec<bool>, hour: Vec<bool>, dom: Vec<bool>, mon: Vec<bool>, dow: Vec<bool>, dom_any: bool, dow_any: bool }

fn field(s: &str, lo: u32, hi: u32, names: &[&str], off: u32) -> Result<(Vec<bool>, bool), String> {
    let mut v = vec![false; (hi + 1) as usize];
    let any = s == "*";
    for part in s.split(',') {
        let (range, step) = match part.split_once('/') { Some((r, st)) => (r, st.parse::<u32>().map_err(|_| format!("bad step in {s}"))?), None => (part, 1) };
        if step == 0 { return Err("step 0".into()) }
        let val = |x: &str| -> Result<u32, String> {
            if let Some(i) = names.iter().position(|n| n.eq_ignore_ascii_case(x)) { return Ok(i as u32 + off) }
            x.parse::<u32>().map_err(|_| format!("bad value {x}"))
        };
        let (a, b) = if range == "*" { (lo, hi) } else if let Some((a, b)) = range.split_once('-') { (val(a)?, val(b)?) } else { let x = val(range)?; (x, if part.contains('/') { hi } else { x }) };
        if a < lo || b > hi || a > b { return Err(format!("out of range: {part}")) }
        let mut i = a;
        while i <= b { v[i as usize] = true; i += step }
    }
    Ok((v, any))
}

impl Cron {
    pub fn parse(expr: &str) -> Result<Cron, String> {
        let f: Vec<&str> = expr.split_whitespace().collect();
        if f.len() != 5 { return Err("cron needs 5 fields".into()) }
        let (min, _) = field(f[0], 0, 59, &[], 0)?;
        let (hour, _) = field(f[1], 0, 23, &[], 0)?;
        let (dom, dom_any) = field(f[2], 1, 31, &[], 0)?;
        let (mon, _) = field(f[3], 1, 12, &["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"], 1)?;
        let (mut dow, dow_any) = field(f[4], 0, 7, &["sun", "mon", "tue", "wed", "thu", "fri", "sat"], 0)?;
        if dow[7] { dow[0] = true; dow[7] = false; }
        Ok(Cron { min, hour, dom, mon, dow, dom_any, dow_any })
    }
    fn matches(&self, t: i64) -> bool {
        let (y, mo, d, h, mi, wd) = civil(t);
        let _ = y;
        let day_ok = match (self.dom_any, self.dow_any) {
            (true, true) => true,
            (false, true) => self.dom[d as usize],
            (true, false) => self.dow[wd as usize],
            (false, false) => self.dom[d as usize] || self.dow[wd as usize],
        };
        self.min[mi as usize] && self.hour[h as usize] && self.mon[mo as usize] && day_ok
    }
    /// Next fire strictly after `after_ms` (UTC ms), searching up to ~4 years of minutes.
    pub fn next_after(&self, after_ms: i64) -> Option<i64> {
        let mut t = after_ms.div_euclid(60_000) + 1;
        for _ in 0..(366 * 4 * 24 * 60) {
            if self.matches(t) { return Some(t * 60_000) }
            t += 1;
        }
        None
    }
}

/// UTC civil from minutes since epoch: (year, month, day, hour, minute, weekday 0=Sun).
fn civil(min: i64) -> (i64, u32, u32, u32, u32, u32) {
    let days = min.div_euclid(1440);
    let rem = min.rem_euclid(1440);
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let wd = ((days % 7 + 11) % 7) as u32; // 1970-01-01 was Thursday (4)
    (if m <= 2 { y + 1 } else { y }, m, d, (rem / 60) as u32, (rem % 60) as u32, wd)
}

#[derive(Debug, Clone, PartialEq)]
pub enum Trigger { Cron(String), Event(String) }

#[derive(Debug, Clone, PartialEq)]
pub struct Task { pub id: String, pub prompt: String, pub trigger: Trigger, pub enabled: bool, pub last_run_ms: Option<i64>, pub resume: bool, pub max_catchup: usize }

impl Task {
    pub fn from_json(v: &Value) -> Result<Task, String> {
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(String::from);
        let trigger = if let Some(c) = s("cron") { Cron::parse(&c)?; Trigger::Cron(c) } else if let Some(e) = s("event") { Trigger::Event(e) } else { return Err("task needs cron or event".into()) };
        Ok(Task { id: s("id").filter(|i| !i.is_empty()).ok_or("id")?, prompt: s("prompt").ok_or("prompt")?, trigger,
            enabled: v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(true), last_run_ms: v.get("lastRunMs").and_then(|x| x.as_i64()),
            resume: v.get("resume").and_then(|x| x.as_bool()).unwrap_or(true), max_catchup: v.get("maxCatchup").and_then(|x| x.as_u64()).unwrap_or(1) as usize })
    }
}

/// Cron tasks due at `now_ms`. With `resume`, runs missed while the app was closed are collapsed to at most
/// `max_catchup` fires (most recent), instead of a flood. Returns `(task id, scheduled fire ms)`.
pub fn due(tasks: &[Task], now_ms: i64) -> Vec<(String, i64)> {
    let mut out = vec![];
    for t in tasks.iter().filter(|t| t.enabled) {
        let Trigger::Cron(expr) = &t.trigger else { continue };
        let Ok(c) = Cron::parse(expr) else { continue };
        let Some(last) = t.last_run_ms else { continue };
        let mut fires = vec![];
        let mut cur = last;
        while let Some(n) = c.next_after(cur) {
            if n > now_ms { break }
            fires.push(n);
            cur = n;
            if fires.len() > 10_000 { break }
        }
        let keep = if t.resume { t.max_catchup.max(1) } else { 1 };
        let start = fires.len().saturating_sub(if t.resume { keep } else { 1 });
        let chosen: Vec<i64> = if t.resume { fires[start..].to_vec() } else { fires.last().copied().filter(|f| now_ms - f < 120_000).into_iter().collect() };
        out.extend(chosen.into_iter().map(|f| (t.id.clone(), f)));
    }
    out
}

/// Event-triggered tasks matching `event` (exact name or `prefix*`).
pub fn on_event<'a>(tasks: &'a [Task], event: &str) -> Vec<&'a Task> {
    tasks.iter().filter(|t| t.enabled).filter(|t| match &t.trigger {
        Trigger::Event(p) => p == event || p.strip_suffix('*').is_some_and(|pre| event.starts_with(pre)),
        _ => false,
    }).collect()
}

pub fn to_json(t: &Task) -> Value {
    let (k, v) = match &t.trigger { Trigger::Cron(c) => ("cron", c), Trigger::Event(e) => ("event", e) };
    json!({"id": t.id, "prompt": t.prompt, k: v, "enabled": t.enabled, "lastRunMs": t.last_run_ms, "resume": t.resume, "maxCatchup": t.max_catchup})
}
