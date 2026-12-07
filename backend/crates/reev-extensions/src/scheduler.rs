//! Automation store + run records + tick planner. Pure logic over one JSON file; the engine owns actually running sessions.
//! Contract with the engine: call `tick(now)` on a timer, start a session per returned directive (tag it with
//! `automationId`/`runId`), then report back with `run_started`, `run_finished`, `run_needs_approval`.
use reev_services::automation_schedule as sched;
use crate::mcp::write_text_atomic;
use serde_json::{json, Map, Value};
use std::{fs, path::{Path, PathBuf}};

pub const KEEP_RUNS: usize = 50;
pub const KEEP_MS: i64 = 30 * 86_400_000;
pub const APPROVAL_TIMEOUT_MS: i64 = 24 * 3_600_000;
pub const MAX_SUMMARY: usize = 2000;
pub const MAX_FILES: usize = 100;
const PROFILES: &[&str] = &["readonly", "restricted", "acceptEdits", "bypassPermissions"];
const STATUSES: &[&str] = &["running", "ok", "failed", "needs_approval", "cancelled", "missed"];

pub struct Scheduler { pub path: PathBuf }

#[derive(Default)]
struct Db { automations: Vec<Value>, runs: Vec<Value>, settings: Value }

#[derive(Debug, PartialEq)]
pub struct Push { pub kind: &'static str, pub automation_id: String, pub run_id: String, pub body: String }

fn u(v: &Value, k: &str) -> Option<i64> { v.get(k).and_then(|x| x.as_i64()) }
fn s<'a>(v: &'a Value, k: &str) -> &'a str { v.get(k).and_then(|x| x.as_str()).unwrap_or("") }

fn slug(n: &str) -> String {
    let t: String = n.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    t.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-")
}
fn hash32(s: &str) -> u32 { s.bytes().fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619)) }

/// Validate and normalize an automation. Budget caps are mandatory; bypassPermissions needs explicit `allowBypass`.
pub fn normalize(v: &Value) -> Result<Value, String> {
    let name = s(v, "name").trim();
    if name.is_empty() { return Err("name is required".into()) }
    let prompt = s(v, "prompt").trim();
    if prompt.is_empty() { return Err("prompt is required".into()) }
    let ws = s(v, "workspace").trim();
    if ws.is_empty() { return Err("workspace is required".into()) }
    let id = { let i = s(v, "id").trim(); if i.is_empty() { slug(name) } else { i.to_string() } };
    if id.is_empty() || id.len() > 80 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') { return Err("invalid id".into()) }
    let sch = v.get("schedule").filter(|x| x.is_object()).ok_or("schedule is required")?;
    let mut schedule = Map::new();
    if let Some(c) = sch.get("cron").and_then(|c| c.as_str()) {
        if !sched::is_valid_cron_expr(c) { return Err("bad cron".into()) }
        schedule.insert("cron".into(), json!(c));
        let off = sch.get("tzOffsetMin").and_then(|x| x.as_i64()).unwrap_or(0);
        if !(-840..=840).contains(&off) { return Err("tzOffsetMin out of range".into()) }
        schedule.insert("tzOffsetMin".into(), json!(off));
    } else if let Some(r) = sch.get("rule").filter(|r| r.is_object()) {
        let rule: sched::ScheduleRule = serde_json::from_value(r.clone()).map_err(|e| format!("bad rule: {e}"))?;
        sched::assert_valid_schedule_rule(&rule).map_err(|e| format!("bad rule: {e:?}"))?;
        schedule.insert("rule".into(), serde_json::to_value(&rule).map_err(|e| e.to_string())?);
        let off = sch.get("tzOffsetMin").and_then(|x| x.as_i64()).unwrap_or(0);
        if !(-840..=840).contains(&off) { return Err("tzOffsetMin out of range".into()) }
        schedule.insert("tzOffsetMin".into(), json!(off));
    } else if let Some(at) = sch.get("runAt").and_then(|x| x.as_i64()) {
        if at <= 0 { return Err("runAt must be epoch ms".into()) }
        schedule.insert("runAt".into(), json!(at));
    } else if let Some(m) = sch.get("intervalMin").and_then(|x| x.as_i64()) {
        if !(5..=10080).contains(&m) { return Err("intervalMin must be 5..10080".into()) }
        schedule.insert("intervalMin".into(), json!(m));
    } else { return Err("schedule needs cron or intervalMin".into()) }
    let b = v.get("budget").filter(|x| x.is_object()).ok_or("budget caps are mandatory")?;
    let mut budget = Map::new();
    for (k, max) in [("maxTurns", 1000.0), ("maxTokens", 20_000_000.0), ("maxUsd", 1000.0)] {
        let n = b.get(k).and_then(|x| x.as_f64()).filter(|n| *n > 0.0).ok_or_else(|| format!("budget.{k} must be > 0"))?;
        if n > max { return Err(format!("budget.{k} exceeds {max}")) }
        budget.insert(k.into(), json!(n));
    }
    let profile = { let p = s(v, "permissionProfile"); if p.is_empty() { "readonly" } else { p } };
    if !PROFILES.contains(&profile) { return Err(format!("unknown permissionProfile {profile}")) }
    let allow_bypass = v.get("allowBypass") == Some(&json!(true));
    if profile == "bypassPermissions" && !allow_bypass { return Err("bypassPermissions requires explicit allowBypass".into()) }
    let mut o = Map::new();
    o.insert("id".into(), json!(id));
    o.insert("name".into(), json!(name));
    o.insert("prompt".into(), json!(prompt));
    o.insert("workspace".into(), json!(ws));
    o.insert("schedule".into(), Value::Object(schedule));
    o.insert("budget".into(), Value::Object(budget));
    o.insert("permissionProfile".into(), json!(profile));
    o.insert("allowBypass".into(), json!(allow_bypass));
    if let Some(m) = v.get("model").and_then(|m| m.as_str()).filter(|m| !m.is_empty()) { o.insert("model".into(), json!(m)); }
    o.insert("enabled".into(), json!(v.get("enabled").and_then(|e| e.as_bool()).unwrap_or(true)));
    o.insert("offPeakOnly".into(), json!(v.get("offPeakOnly") == Some(&json!(true))));
    o.insert("jitterSec".into(), json!(v.get("jitterSec").and_then(|x| x.as_i64()).unwrap_or(30).clamp(0, 600)));
    o.insert("missedPolicy".into(), json!(match s(v, "missedPolicy") { "skip" => "skip", _ => "runOnce" }));
    Ok(Value::Object(o))
}

impl Scheduler {
    pub fn new(dir: &Path) -> Self { Scheduler { path: dir.join("scheduler.json") } }

    fn load(&self) -> Db {
        let v: Value = fs::read_to_string(&self.path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
        let arr = |k: &str| v.get(k).and_then(|a| a.as_array()).cloned().unwrap_or_default();
        Db { automations: arr("automations"), runs: arr("runs"), settings: v.get("settings").cloned().unwrap_or(json!({})) }
    }
    fn store(&self, d: &Db) -> Result<(), String> {
        if let Some(p) = self.path.parent() { fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        write_text_atomic(&self.path, &serde_json::to_string_pretty(&json!({"automations": d.automations, "runs": d.runs, "settings": d.settings})).unwrap()).map_err(|e| e.to_string())
    }

    /// `source` is "user" or "agent". An agent may never create or edit automations: it gets an approval-required error.
    pub fn save(&self, v: &Value, source: &str) -> Result<Value, String> {
        if source != "user" { return Err("approval required: only the user can create or edit automations".into()) }
        let mut a = normalize(v)?;
        let mut d = self.load();
        if let Some(old) = d.automations.iter().find(|x| x["id"] == a["id"]) {
            for k in ["lastRunMs", "createdMs"] { if let Some(x) = old.get(k) { a[k] = x.clone(); } }
            if let Some(n) = old.get("lastPushMs") { a["lastPushMs"] = n.clone(); }
        }
        d.automations.retain(|x| x["id"] != a["id"]);
        d.automations.push(a.clone());
        self.store(&d)?;
        Ok(a)
    }
    pub fn delete(&self, id: &str, source: &str) -> Result<bool, String> {
        if source != "user" { return Err("approval required: only the user can delete automations".into()) }
        let mut d = self.load();
        let n = d.automations.len();
        d.automations.retain(|x| x["id"] != id);
        self.store(&d)?;
        Ok(d.automations.len() != n)
    }
    pub fn set_enabled(&self, id: &str, enabled: bool, source: &str) -> Result<bool, String> {
        if source != "user" { return Err("approval required: only the user can enable or disable automations".into()) }
        let mut d = self.load();
        let Some(a) = d.automations.iter_mut().find(|x| x["id"] == id) else { return Ok(false) };
        a["enabled"] = json!(enabled);
        self.store(&d)?;
        Ok(true)
    }

    /// Effective UTC offset in seconds for time computations. The app-shell-published live
    /// offset (.zcode/tz_offset.json, sibling of this store's v2 dir) wins, so crons keep firing
    /// at the same LOCAL wall-clock time across DST and travel; the schedule's stored
    /// tzOffsetMin is the last-known-zone fallback when the file is gone, so existing
    /// automations never silently stop. Scheduling (creation) still refuses without the file.
    fn effective_offset_s(&self, stored_min: i64, now_ms: i64) -> i64 {
        let live = self
            .path
            .parent()
            .and_then(|v2| v2.parent())
            .and_then(|zcode| crate::tz_offset::live_offset_min(zcode, now_ms).ok());
        live.unwrap_or(stored_min) * 60
    }

    fn next_fire(&self, a: &Value, after_ms: i64) -> Option<i64> {
        let sch = &a["schedule"];
        let off_s = self.effective_offset_s(sch["tzOffsetMin"].as_i64().unwrap_or(0), after_ms);
        if let Some(c) = sch["cron"].as_str() {
            return sched::compute_next_run_at(c, after_ms, off_s).ok().flatten();
        }
        if sch["rule"].is_object() {
            let rule: sched::ScheduleRule = serde_json::from_value(sch["rule"].clone()).ok()?;
            return sched::compute_schedule_rule_next_run_at(&rule, after_ms, off_s);
        }
        if let Some(at) = sch["runAt"].as_i64() {
            return if at > after_ms { Some(at) } else { None };
        }
        sch["intervalMin"].as_i64().map(|m| after_ms + m * 60_000)
    }

    pub fn list(&self, now_ms: i64) -> Vec<Value> {
        let d = self.load();
        d.automations.iter().map(|a| {
            let mut a = a.clone();
            let base = u(&a, "lastRunMs").or(u(&a, "createdMs")).unwrap_or(now_ms);
            a["nextRunMs"] = self.next_fire(&a, base).map(|n| json!(n)).unwrap_or(Value::Null);
            a["lastRun"] = d.runs.iter().rev().find(|r| r["automationId"] == a["id"]).cloned().unwrap_or(Value::Null);
            a
        }).collect()
    }

    pub fn runs(&self, automation: Option<&str>, limit: usize) -> Vec<Value> {
        let d = self.load();
        d.runs.iter().rev().filter(|r| automation.map(|a| r["automationId"] == a).unwrap_or(true)).take(limit).cloned().collect()
    }
    pub fn unread(&self) -> usize { self.load().runs.iter().filter(|r| r["read"] == false && r["status"] != "running").count() }
    pub fn mark_read(&self, run_ids: &[String]) -> Result<(), String> {
        let mut d = self.load();
        for r in d.runs.iter_mut() { if run_ids.is_empty() || run_ids.iter().any(|i| r["runId"] == i.as_str()) { r["read"] = json!(true); } }
        self.store(&d)
    }

    pub fn set_settings(&self, v: &Value) -> Result<(), String> {
        let mut d = self.load();
        let mut o = Map::new();
        o.insert("maxConcurrent".into(), json!(v.get("maxConcurrent").and_then(|x| x.as_i64()).unwrap_or(1).clamp(1, 2)));
        o.insert("muted".into(), json!(v.get("muted") == Some(&json!(true))));
        if let Some(q) = v.get("quietHours").filter(|q| q.is_object()) {
            let h = |k: &str| q.get(k).and_then(|x| x.as_i64()).filter(|x| (0..24).contains(x));
            if let (Some(a), Some(b)) = (h("startHour"), h("endHour")) {
                o.insert("quietHours".into(), json!({"startHour": a, "endHour": b, "tzOffsetMin": q.get("tzOffsetMin").and_then(|x| x.as_i64()).unwrap_or(0)}));
            }
        }
        d.settings = Value::Object(o);
        self.store(&d)
    }

    /// Restart recovery: runs left "running" were interrupted. Expired approvals become cancelled.
    pub fn recover(&self, now_ms: i64) -> Result<usize, String> {
        let mut d = self.load();
        let mut n = 0;
        for r in d.runs.iter_mut() {
            if r["status"] == "running" { r["status"] = json!("failed"); r["summary"] = json!("interrupted by restart"); r["finishedMs"] = json!(now_ms); r["read"] = json!(false); n += 1; }
        }
        self.store(&d)?;
        Ok(n)
    }

    /// Plan work at `now_ms`. Returns directives for the engine to start. Records overlap/missed runs.
    pub fn tick(&self, now_ms: i64) -> Result<Vec<Value>, String> { self.tick_with(now_ms, true) }

    /// `off_peak`: whether the off-peak window is open now. Automations with `offPeakOnly:true` stay pending (nothing is
    /// stamped or recorded) while it is closed, and fire on the first tick after it opens.
    pub fn tick_with(&self, now_ms: i64, off_peak: bool) -> Result<Vec<Value>, String> {
        let mut d = self.load();
        // approval timeouts
        for r in d.runs.iter_mut() {
            if r["status"] == "needs_approval" && u(r, "approvalExpiresMs").is_some_and(|e| now_ms >= e) {
                r["status"] = json!("cancelled"); r["summary"] = json!("approval timed out"); r["finishedMs"] = json!(now_ms); r["read"] = json!(false);
            }
        }
        let cap = d.settings.get("maxConcurrent").and_then(|x| x.as_i64()).unwrap_or(1) as usize;
        let mut active = d.runs.iter().filter(|r| r["status"] == "running").count();
        let mut out = vec![];
        let mut new_runs = vec![];
        for a in d.automations.iter_mut().filter(|a| a["enabled"] != false) {
            let id = s(a, "id").to_string();
            if u(a, "createdMs").is_none() { a["createdMs"] = json!(now_ms); }
            let base = u(a, "lastRunMs").or(u(a, "createdMs")).unwrap();
            let mut fires = vec![];
            let mut cur = base;
            while let Some(n) = self.next_fire(a, cur) {
                if n > now_ms || fires.len() >= 10_000 { break }
                fires.push(n);
                cur = n;
            }
            let Some(&latest) = fires.last() else { continue };
            if a["offPeakOnly"] == true && !off_peak { continue }
            let jitter = (hash32(&id) as i64 % (a["jitterSec"].as_i64().unwrap_or(30) + 1)) * 1000;
            if now_ms < latest + jitter { continue }
            // everything older than the latest due fire was missed (collapsed to one record)
            if fires.len() > 1 {
                new_runs.push(json!({"runId": format!("run-{id}-{}-missed", fires[0]), "automationId": id, "status": "missed", "scheduledMs": fires[0],
                    "summary": format!("{} runs missed while the hub was not running", fires.len() - 1), "read": false, "startedMs": now_ms, "finishedMs": now_ms}));
            }
            a["lastRunMs"] = json!(latest);
            if fires.len() > 1 && a["missedPolicy"] == "skip" {
                new_runs.push(json!({"runId": format!("run-{id}-{latest}"), "automationId": id, "status": "missed", "scheduledMs": latest, "summary": "skipped by missed-run policy", "read": false, "startedMs": now_ms, "finishedMs": now_ms}));
                continue;
            }
            out.push(json!({"automationId": id, "scheduledMs": latest}));
        }
        // apply overlap + concurrency against persisted runs
        let running_ids: Vec<String> = d.runs.iter().filter(|r| r["status"] == "running" || r["status"] == "needs_approval").map(|r| s(r, "automationId").to_string()).collect();
        let mut directives = vec![];
        for o in out {
            let id = s(&o, "automationId").to_string();
            let at = u(&o, "scheduledMs").unwrap();
            if running_ids.contains(&id) {
                new_runs.push(json!({"runId": format!("run-{id}-{at}"), "automationId": id, "status": "missed", "scheduledMs": at, "summary": "previous run still active", "read": false, "startedMs": now_ms, "finishedMs": now_ms}));
                continue;
            }
            if active >= cap {
                // concurrency cap: push the fire back so it is retried on a later tick
                if let Some(a) = d.automations.iter_mut().find(|a| a["id"] == id.as_str()) {
                    let back = a["schedule"]["intervalMin"].as_i64().map(|m| m * 60_000).unwrap_or(60_000);
                    a["lastRunMs"] = json!(at - back);
                }
                continue;
            }
            active += 1;
            let a = d.automations.iter().find(|a| a["id"] == id.as_str()).unwrap().clone();
            let run_id = format!("run-{id}-{at}");
            new_runs.push(json!({"runId": run_id, "automationId": id, "status": "running", "scheduledMs": at, "startedMs": now_ms, "read": true}));
            directives.push(json!({"runId": run_id, "automationId": id, "name": a["name"], "prompt": a["prompt"], "workspace": a["workspace"], "model": a.get("model").cloned().unwrap_or(Value::Null),
                "permissionProfile": a["permissionProfile"], "budget": a["budget"], "unattended": true, "scheduledMs": at}));
        }
        d.runs.extend(new_runs);
        Self::prune(&mut d, now_ms);
        self.store(&d)?;
        Ok(directives)
    }

    fn prune(d: &mut Db, now_ms: i64) {
        d.runs.retain(|r| r["status"] == "running" || r["status"] == "needs_approval" || u(r, "finishedMs").map(|f| now_ms - f <= KEEP_MS).unwrap_or(true));
        let ids: Vec<String> = d.automations.iter().map(|a| s(a, "id").to_string()).collect();
        for id in ids {
            let idxs: Vec<usize> = d.runs.iter().enumerate().filter(|(_, r)| r["automationId"] == id.as_str()).map(|(i, _)| i).collect();
            if idxs.len() > KEEP_RUNS {
                let drop: std::collections::HashSet<usize> = idxs[..idxs.len() - KEEP_RUNS].iter().copied().collect();
                let mut i = 0;
                d.runs.retain(|_| { let k = !drop.contains(&i); i += 1; k });
            }
        }
    }

    fn update_run(&self, run_id: &str, f: impl FnOnce(&mut Value, &Value)) -> Result<Option<(Value, Value)>, String> {
        let mut d = self.load();
        let Some(i) = d.runs.iter().position(|r| r["runId"] == run_id) else { return Ok(None) };
        let a = d.automations.iter().find(|a| a["id"] == d.runs[i]["automationId"]).cloned().unwrap_or(json!({}));
        let settings = d.settings.clone();
        f(&mut d.runs[i], &settings);
        let r = d.runs[i].clone();
        self.store(&d)?;
        Ok(Some((r, a)))
    }

    pub fn run_started(&self, run_id: &str, session_id: &str) -> Result<bool, String> {
        Ok(self.update_run(run_id, |r, _| { r["sessionId"] = json!(session_id); })?.is_some())
    }

    /// Finish a run. Returns the push (if any) after mute, quiet hours and repeat-collapse rules.
    #[allow(clippy::too_many_arguments)] // run record fields, mirrors the TS scheduler push
    pub fn run_finished(&self, run_id: &str, status: &str, summary: &str, changed_files: &[String], cost_usd: f64, duration_ms: i64, now_ms: i64) -> Result<Option<Push>, String> {
        if !STATUSES.contains(&status) || status == "running" { return Err(format!("bad status {status}")) }
        let sum: String = summary.chars().take(MAX_SUMMARY).collect();
        let files: Vec<&String> = changed_files.iter().take(MAX_FILES).collect();
        let r = self.update_run(run_id, |r, _| {
            r["status"] = json!(status); r["summary"] = json!(sum); r["changedFiles"] = json!(files); r["costUsd"] = json!(cost_usd);
            r["durationMs"] = json!(duration_ms); r["finishedMs"] = json!(now_ms); r["read"] = json!(false);
            r.as_object_mut().unwrap().remove("approvalExpiresMs");
        })?;
        let Some((run, auto)) = r else { return Ok(None) };
        self.push_for(&run, &auto, now_ms)
    }

    /// A tool needed permission the unattended profile does not grant. The run pauses; never auto-widened.
    pub fn run_needs_approval(&self, run_id: &str, what: &str, now_ms: i64) -> Result<Option<Push>, String> {
        let what: String = what.chars().take(200).collect();
        let r = self.update_run(run_id, |r, _| { r["status"] = json!("needs_approval"); r["pending"] = json!(what); r["approvalExpiresMs"] = json!(now_ms + APPROVAL_TIMEOUT_MS); r["read"] = json!(false); })?;
        let Some((run, auto)) = r else { return Ok(None) };
        self.push_for(&run, &auto, now_ms)
    }

    /// Unattended budget enforcement: which cap (`maxTurns`/`maxTokens`/`maxUsd`) the run has reached, if any.
    /// The engine calls this each turn and stops the session (then `run_finished` with status failed) on `Some`.
    pub fn budget_exceeded(&self, run_id: &str, turns: u64, tokens: u64, usd: f64) -> Option<&'static str> {
        let d = self.load();
        let run = d.runs.iter().find(|r| r["runId"] == run_id)?;
        if run["status"] != "running" { return None }
        let a = d.automations.iter().find(|a| a["id"] == run["automationId"])?;
        let b = &a["budget"];
        if b["maxTurns"].as_f64().is_some_and(|m| turns as f64 >= m) { return Some("maxTurns") }
        if b["maxTokens"].as_f64().is_some_and(|m| tokens as f64 >= m) { return Some("maxTokens") }
        if b["maxUsd"].as_f64().is_some_and(|m| usd >= m) { return Some("maxUsd") }
        None
    }

    pub fn cancel(&self, run_id: &str, now_ms: i64) -> Result<bool, String> {
        Ok(self.update_run(run_id, |r, _| { if r["status"] == "running" || r["status"] == "needs_approval" { r["status"] = json!("cancelled"); r["finishedMs"] = json!(now_ms); r["read"] = json!(false); } })?.is_some())
    }

    fn push_for(&self, run: &Value, auto: &Value, now_ms: i64) -> Result<Option<Push>, String> {
        let kind = match s(run, "status") { "needs_approval" => "approval", "ok" => "finished", "failed" => "failed", _ => return Ok(None) };
        let d = self.load();
        if d.settings["muted"] == true { return Ok(None) }
        if let Some(q) = d.settings.get("quietHours") {
            let (a, b, off) = (q["startHour"].as_i64().unwrap_or(0), q["endHour"].as_i64().unwrap_or(0), q["tzOffsetMin"].as_i64().unwrap_or(0));
            let off = self.effective_offset_s(off, now_ms) / 60;
            let h = (now_ms.div_euclid(3_600_000) + off.div_euclid(60)).rem_euclid(24);
            let quiet = if a <= b { h >= a && h < b } else { h >= a || h < b };
            if quiet && kind != "approval" { return Ok(None) }
        }
        // collapse repeats: same kind for same automation within 10 minutes
        let key = format!("lastPush_{kind}");
        let mut d = d;
        if let Some(a) = d.automations.iter_mut().find(|a| a["id"] == run["automationId"]) {
            if a.get(&key).and_then(|x| x.as_i64()).is_some_and(|t| now_ms - t < 600_000) { return Ok(None) }
            a[&key] = json!(now_ms);
        }
        self.store(&d)?;
        let name: String = s(auto, "name").chars().filter(|c| c.is_alphanumeric() || " _-.".contains(*c)).take(40).collect();
        let body = match kind { "approval" => format!("Approval needed in {name}"), "finished" => format!("Automation finished: {name}"), _ => format!("Automation failed: {name}") };
        Ok(Some(Push { kind, automation_id: s(run, "automationId").to_string(), run_id: s(run, "runId").to_string(), body }))
    }
}

pub fn templates(workspace: &str) -> Vec<Value> {
    let t = |name: &str, prompt: &str, cron: &str, profile: &str, turns: u32, usd: f64| json!({
        "name": name, "prompt": prompt, "workspace": workspace, "schedule": {"cron": cron}, "permissionProfile": profile,
        "budget": {"maxTurns": turns, "maxTokens": 400_000, "maxUsd": usd}, "enabled": false});
    vec![
        t("Daily repo summary", "Summarize commits, open PRs and failing checks since yesterday. Read only. Keep it under 15 lines.", "0 8 * * *", "readonly", 20, 0.5),
        t("CI flaky test fix", "Find tests that failed intermittently in recent CI runs, reproduce locally, and fix the cause on a new branch. Do not push.", "0 3 * * 1-5", "acceptEdits", 60, 2.0),
        t("Weekly dependency update", "Check outdated dependencies, update safe minor versions on a new branch, run tests, and describe the change. Do not push or open a PR.", "0 9 * * 1", "acceptEdits", 60, 2.0),
        t("Morning issues triage", "List new issues since yesterday, group them, and suggest labels and owners. Read only.", "30 8 * * 1-5", "readonly", 20, 0.5),
    ]
}

#[cfg(test)]
mod restart_tests {
    use super::*;

    /// CronCreate's description tells the model a schedule "survives app restarts", and the model
    /// repeats that to the user as a fact about their automations. The store is the only thing that
    /// can keep that true, so this is a restart as far as the store is concerned: one Scheduler
    /// writes, it is dropped with everything it held in memory, and a second one built over the same
    /// directory reads the schedule back with the same due time. If this ever fails, the sentence in
    /// the tool description is wrong and the user loses automations they believe are set.
    #[test]
    fn a_schedule_survives_a_new_scheduler_over_the_same_directory() {
        let d = tempfile::tempdir().unwrap();
        let now = 1_765_000_000_000i64;
        let due = now + 3_600_000;
        let a = json!({
            "id": "cron-1", "name": "nightly", "prompt": "run the tests", "workspace": "/w",
            "schedule": {"runAt": due},
            "budget": {"maxTurns": 10, "maxTokens": 1000, "maxUsd": 1}
        });
        {
            let s = Scheduler::new(d.path());
            s.save(&a, "user").expect("the user may create an automation");
        }
        let after = Scheduler::new(d.path()).list(now);
        assert_eq!(after.len(), 1, "the schedule is still there after the restart: {after:?}");
        assert_eq!(after[0]["id"], json!("cron-1"));
        assert_eq!(after[0]["nextRunMs"], json!(due), "and it is due at the same time");

        // And the read is the store's, not something remembered in the process: a scheduler over a
        // different directory has nothing.
        let other = tempfile::tempdir().unwrap();
        assert!(Scheduler::new(other.path()).list(now).is_empty(), "the schedule came back from this directory, not from a shared cache");
    }
}
