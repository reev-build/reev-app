//! REEV feature (not a port item): subagent run records, context metrics, lifecycle policy, stop / compact / handoff.
//! Pure state + decisions. The engine runs sessions: it calls `report` each turn and executes the returned directive.
//! Stop, compact, handoff and policy writes need `source:"user"`. The one exception is a handoff that follows an open
//! `handoff` directive the user's own policy issued. A subagent can never call any of this itself.
use crate::mcp::write_text_atomic;
use serde_json::{json, Map, Value};
use std::{fs, path::{Path, PathBuf}};

pub const MAX_RUNS: usize = 200;
pub const MAX_BRIEF: usize = 20_000;
pub const REARM_MARGIN: f64 = 5.0;
const TERMINAL: &[&str] = &["stopped", "handedOff", "done", "failed"];

pub struct Store { path: PathBuf }

#[derive(Debug, PartialEq)]
pub enum Err { Invalid(String), Approval(String), Depth(String), NotFound(String) }
type R<T> = Result<T, Err>;
fn inv<T>(m: &str) -> R<T> { Err(Err::Invalid(m.into())) }

pub fn default_policy() -> Value { json!({"thresholdPct": 40, "action": "compact", "maxDepth": 1, "backstopPct": 80}) }

/// Handoffs already done in the chain this run belongs to (follows `handoffOf` links back to the first run).
fn chain_len(runs: &[Value], run_id: &str) -> u32 {
    let (mut n, mut cur) = (0u32, run_id.to_string());
    while let Some(prev) = runs.iter().find(|r| r["runId"] == cur.as_str()).and_then(|r| r["handoffOf"].as_str()) {
        n += 1;
        cur = prev.to_string();
        if n > 64 { break }
    }
    n
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str { v.get(k).and_then(|x| x.as_str()).unwrap_or("") }
fn u(v: &Value, k: &str) -> Option<u64> { v.get(k).and_then(|x| x.as_u64()) }

#[derive(Default)]
struct Db { runs: Vec<Value>, policy: Option<Value> }

/// What a call changed, for the broadcast layer.
#[derive(Debug, Default)]
pub struct Events { pub changed: Vec<(String, String, f64)>, pub progress: Option<Value>, pub directive: Option<(String, String)> }

impl Store {
    pub fn new(dir: &Path) -> Self { Store { path: dir.join("subagent-runs.json") } }
    fn load(&self) -> Db {
        let v: Value = fs::read_to_string(&self.path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
        Db { runs: v.get("runs").and_then(|a| a.as_array()).cloned().unwrap_or_default(), policy: v.get("policy").cloned() }
    }
    fn save(&self, d: &mut Db) -> R<()> {
        // keep running records; drop the oldest terminal ones beyond the cap
        while d.runs.len() > MAX_RUNS {
            match d.runs.iter().position(|r| TERMINAL.contains(&s(r, "status"))) { Some(i) => { d.runs.remove(i); } None => break }
        }
        if let Some(p) = self.path.parent() { fs::create_dir_all(p).map_err(|e| Err::Invalid(e.to_string()))?; }
        write_text_atomic(&self.path, &serde_json::to_string_pretty(&json!({"runs": d.runs, "policy": d.policy})).unwrap()).map_err(|e| Err::Invalid(e.to_string()))
    }

    pub fn policy(&self) -> Value { self.load().policy.unwrap_or_else(default_policy) }

    pub fn set_policy(&self, v: &Value, source: &str) -> R<Value> {
        if source != "user" { return Err(Err::Approval("only the user can change the subagent lifecycle policy".into())) }
        let cur = self.policy();
        let mut p = cur.clone();
        let pct = |x: &Value| -> R<u64> { let n = x.as_u64().ok_or(Err::Invalid("thresholdPct must be an integer".into()))?; if !(10..=95).contains(&n) { return inv("thresholdPct must be 10..95") } Ok(n) };
        let act = |x: &Value| -> R<String> { match x.as_str() { Some(a @ ("compact" | "handoff" | "off")) => Ok(a.to_string()), _ => inv("action must be compact, handoff or off") } };
        if let Some(x) = v.get("thresholdPct") { p["thresholdPct"] = json!(pct(x)?) }
        if let Some(x) = v.get("action") { p["action"] = json!(act(x)?) }
        if let Some(x) = v.get("backstopPct") { let n = x.as_u64().ok_or(Err::Invalid("backstopPct must be an integer".into()))?; if !(50..=95).contains(&n) { return inv("backstopPct must be 50..95") } p["backstopPct"] = json!(n) }
        if let Some(x) = v.get("maxDepth") { let n = x.as_u64().ok_or(Err::Invalid("maxDepth must be an integer".into()))?; if !(1..=5).contains(&n) { return inv("maxDepth must be 1..5") } p["maxDepth"] = json!(n) }
        if v.get("perAgent").is_some() { return inv("perAgent is not supported; set a per-run thresholdPct instead") }
        // cross-field rule (threshold below backstop) lives in reev-services
        reev_services::subagent_context::Policy::from_value(&p).map_err(Err::Invalid)?;
        let mut d = self.load();
        d.policy = Some(p.clone());
        self.save(&mut d)?;
        Ok(p)
    }

    /// Stored policy JSON -> reev-services policy (the decision logic lives there).
    fn sc_policy(policy: &Value) -> reev_services::subagent_context::Policy {
        use reev_services::subagent_context as sc;
        sc::Policy {
            threshold_pct: policy["thresholdPct"].as_u64().unwrap_or(40).clamp(0, 100) as u8,
            action: match policy["action"].as_str() { Some("handoff") => sc::Action::Handoff, Some("off") => sc::Action::Off, _ => sc::Action::Compact },
            backstop_pct: policy["backstopPct"].as_u64().unwrap_or(80).clamp(0, 100) as u8,
        }
    }

    /// Per-run threshold override (user-set, `null` clears). Floored at 30k tokens of context when applied.
    pub fn set_run_threshold(&self, run_id: &str, v: Option<&Value>, source: &str, ev: &mut Events) -> R<Value> {
        Self::user(source, "change the threshold of")?;
        let o = reev_services::subagent_context::parse_override(v).map_err(Err::Invalid)?;
        let mut d = self.load();
        let r = d.runs.iter_mut().find(|r| r["runId"] == run_id).ok_or_else(|| Err::NotFound(run_id.into()))?;
        if TERMINAL.contains(&s(r, "status")) { return inv("subagent run is already closed") }
        r["thresholdOverride"] = o.map(|n| json!(n)).unwrap_or(Value::Null);
        // a changed threshold must be able to fire again
        r["armed"] = json!(true);
        ev.changed.push((run_id.into(), s(r, "status").into(), r["contextPct"].as_f64().unwrap_or(0.0)));
        let out = r.clone();
        self.save(&mut d)?;
        Ok(out)
    }

    /// Engine feed, once per turn. Returns {directive, reason, contextPct}.
    pub fn report(&self, p: &Value, now_ms: i64, ev: &mut Events) -> R<Value> {
        let run_id = s(p, "runId").trim();
        if run_id.is_empty() || run_id.len() > 200 { return inv("runId") }
        let tokens = u(p, "tokensUsed").ok_or(Err::Invalid("tokensUsed".into()))?;
        let window = u(p, "contextWindow").ok_or(Err::Invalid("contextWindow".into()))?;
        let depth = u(p, "depth").unwrap_or(1);
        let mut d = self.load();
        let policy = d.policy.clone().unwrap_or_else(default_policy);
        let max_depth = policy["maxDepth"].as_u64().unwrap_or(1);
        let idx = d.runs.iter().position(|r| r["runId"] == run_id);
        if idx.is_none() && depth > max_depth { return Err(Err::Depth(format!("subagent depth {depth} exceeds the configured limit {max_depth}"))) }
        if idx.is_none() {
            d.runs.push(json!({"runId": run_id, "parentSessionId": s(p, "parentSessionId"), "parentRunId": p.get("parentRunId").cloned().unwrap_or(Value::Null), "agentName": s(p, "agentName"),
                "childSessionId": s(p, "childSessionId"), "title": s(p, "title"),
                "depth": depth, "status": "running", "tokensUsed": 0, "contextWindow": window, "contextPct": 0.0, "costUsd": 0.0, "turns": 0, "startedMs": now_ms, "armed": true}));
        }
        let i = d.runs.iter().position(|r| r["runId"] == run_id).unwrap();
        let handoffs_done = chain_len(&d.runs, run_id);
        let r = &mut d.runs[i];
        // A row written before the engine sent these has neither: the next report fills them in, so a
        // sidebar row always ends up with the child session and its title without a restart.
        if !s(p, "childSessionId").is_empty() { r["childSessionId"] = json!(s(p, "childSessionId")) }
        if !s(p, "title").is_empty() { r["title"] = json!(s(p, "title")) }
        let status = s(r, "status").to_string();
        if TERMINAL.contains(&status.as_str()) { return Ok(json!({"directive": "none", "reason": "closed", "contextPct": r["contextPct"]})) }
        if status == "pending" { r["status"] = json!("running"); }
        let pct = if window > 0 { (tokens as f64 / window as f64 * 1000.0).round() / 10.0 } else { 0.0 };
        r["tokensUsed"] = json!(tokens); r["contextWindow"] = json!(window); r["contextPct"] = json!(pct); r["updatedMs"] = json!(now_ms);
        if let Some(c) = p.get("costUsd").and_then(|x| x.as_f64()) { r["costUsd"] = json!(c) }
        if let Some(t) = u(p, "turns") { r["turns"] = json!(t) }
        let stop_requested = s(r, "status") == "stopping";
        let (directive, reason) = if stop_requested {
            ("stop", "stop requested".to_string())
        } else if r["pendingDirective"] == "compact" {
            r["pendingDirective"] = Value::Null;
            ("compact", "manual compact".to_string())
        } else {
            // decision logic lives in reev-services (subagent_context): threshold action, hard backstop that always
            // compacts, handoff degrading to compact after MAX_HANDOFFS, no stacking while an action is pending.
            use reev_services::subagent_context as sc;
            let pol = Self::sc_policy(&policy);
            let backstop = pol.backstop_pct as f64;
            let ovr = r["thresholdOverride"].as_u64().map(|n| n.min(100) as u8);
            let pending = r["actionPending"] == true;
            let out = sc::report_directive(&pol, p, handoffs_done, false, pending, ovr);
            let thr = sc::effective_threshold_pct(&pol, &sc::RunContext { max_tokens: window, threshold_override: ovr, ..Default::default() }) as f64;
            let dir = out["directive"].as_str().unwrap_or("none").to_string();
            let why = out["reason"].as_str().unwrap_or("").to_string();
            let is_backstop = why.contains("backstop");
            let gate = if is_backstop { "backstopArmed" } else { "armed" };
            if dir != "none" && r[gate] != false {
                r[gate] = json!(false);
                r["actionPending"] = json!(true);
                if dir == "handoff" { r["lastDirective"] = json!("handoff"); r["directiveOpen"] = json!(true); }
                else { r["lastDirective"] = json!("compact"); }
                (if dir == "handoff" { "handoff" } else { "compact" }, why)
            } else {
                if pct < thr - REARM_MARGIN { r["armed"] = json!(true); r["actionPending"] = json!(false) } // usage fell: the action took effect
                if pct < backstop - REARM_MARGIN { r["backstopArmed"] = json!(true) }
                ("none", String::new())
            }
        };
        let directive = directive.to_string();
        let status_now = s(r, "status").to_string();
        ev.changed.push((run_id.to_string(), status_now, pct));
        ev.progress = Some(json!({"runId": run_id, "tokensUsed": tokens, "contextPct": pct, "costUsd": r["costUsd"], "turns": r["turns"]}));
        if directive != "none" { ev.directive = Some((run_id.to_string(), directive.clone())) }
        self.save(&mut d)?;
        Ok(json!({"directive": directive, "reason": reason, "contextPct": pct}))
    }

    pub fn list(&self, parent_session: Option<&str>, status: Option<&str>) -> Vec<Value> {
        use reev_services::subagent_context as sc;
        let d = self.load();
        let runs = d.runs.clone();
        let policy = d.policy.clone().unwrap_or_else(default_policy);
        runs.into_iter().filter(|r| parent_session.is_none_or(|p| s(r, "parentSessionId") == p) && status.is_none_or(|st| s(r, "status") == st)).map(|mut r| {
            let pol = Self::sc_policy(&policy);
            let rid = s(&r, "runId").to_string();
            let ctx = sc::RunContext {
                used_tokens: r["tokensUsed"].as_u64().unwrap_or(0),
                max_tokens: r["contextWindow"].as_u64().unwrap_or(0),
                handoffs_done: chain_len(&d.runs, &rid),
                action_pending: r["actionPending"] == true,
                terminal: TERMINAL.contains(&s(&r, "status")),
                threshold_override: r["thresholdOverride"].as_u64().map(|n| n.min(100) as u8),
            };
            r["context"] = sc::run_context_view(&pol, &ctx);
            r
        }).collect()
    }
    pub fn get(&self, run_id: &str) -> Option<Value> { self.load().runs.into_iter().find(|r| r["runId"] == run_id) }

    fn user(source: &str, what: &str) -> R<()> { if source == "user" { Ok(()) } else { Err(Err::Approval(format!("only the user can {what} a subagent"))) } }

    pub fn stop(&self, run_id: &str, source: &str, ev: &mut Events) -> R<Value> {
        Self::user(source, "stop")?;
        let mut d = self.load();
        let r = d.runs.iter_mut().find(|r| r["runId"] == run_id).ok_or_else(|| Err::NotFound(run_id.into()))?;
        if TERMINAL.contains(&s(r, "status")) { return inv("subagent run is already closed") }
        r["status"] = json!("stopping");
        ev.changed.push((run_id.into(), "stopping".into(), r["contextPct"].as_f64().unwrap_or(0.0)));
        let out = r.clone();
        self.save(&mut d)?;
        Ok(out)
    }

    pub fn compact(&self, run_id: &str, source: &str, ev: &mut Events) -> R<Value> {
        Self::user(source, "compact")?;
        let mut d = self.load();
        let r = d.runs.iter_mut().find(|r| r["runId"] == run_id).ok_or_else(|| Err::NotFound(run_id.into()))?;
        if TERMINAL.contains(&s(r, "status")) || s(r, "status") == "stopping" { return inv("subagent run is not running") }
        r["pendingDirective"] = json!("compact");
        ev.changed.push((run_id.into(), s(r, "status").into(), r["contextPct"].as_f64().unwrap_or(0.0)));
        let out = r.clone();
        self.save(&mut d)?;
        Ok(out)
    }

    /// Close `run_id` and create its successor. `source:"policy"` is accepted only while the run has an open
    /// policy-issued `handoff` directive.
    pub fn handoff(&self, run_id: &str, brief: &str, source: &str, now_ms: i64, ev: &mut Events) -> R<Value> {
        let brief = brief.trim();
        if brief.is_empty() { return inv("brief is required") }
        if brief.chars().count() > MAX_BRIEF { return inv("brief too long (max 20000 chars)") } // engine truncates before calling
        let mut d = self.load();
        let i = d.runs.iter().position(|r| r["runId"] == run_id).ok_or_else(|| Err::NotFound(run_id.into()))?;
        {
            let r = &d.runs[i];
            if source == "user" {}
            else if source == "policy" && r["lastDirective"] == "handoff" && r["directiveOpen"] == true {}
            else { return Err(Err::Approval("only the user (or an open policy handoff directive) can hand off a subagent".into())) }
            if TERMINAL.contains(&s(r, "status")) { return inv("subagent run is already closed") }
        }
        let n = d.runs.iter().filter(|r| r["handoffOf"] == run_id).count() + 1;
        let new_id = format!("{run_id}-h{n}");
        let old = d.runs[i].clone();
        d.runs[i]["status"] = json!("handedOff"); d.runs[i]["handoffTo"] = json!(new_id); d.runs[i]["directiveOpen"] = json!(false); d.runs[i]["actionPending"] = json!(false); d.runs[i]["updatedMs"] = json!(now_ms);
        d.runs.push(json!({"runId": new_id, "parentSessionId": old["parentSessionId"], "parentRunId": old["parentRunId"], "agentName": old["agentName"], "depth": old["depth"], "status": "pending",
            "tokensUsed": 0, "contextWindow": old["contextWindow"], "contextPct": 0.0, "costUsd": 0.0, "turns": 0, "startedMs": now_ms, "armed": true, "handoffOf": run_id,
            "brief": brief, "briefUntrusted": true}));
        ev.changed.push((run_id.into(), "handedOff".into(), old["contextPct"].as_f64().unwrap_or(0.0)));
        ev.changed.push((new_id.clone(), "pending".into(), 0.0));
        self.save(&mut d)?;
        Ok(json!({"newRunId": new_id, "brief": brief, "briefUntrusted": true, "agentName": old["agentName"], "depth": old["depth"], "parentSessionId": old["parentSessionId"]}))
    }

    /// The engine finished (or failed) the compact it was told to run: the next report may act again.
    pub fn action_done(&self, run_id: &str) -> R<()> {
        let mut d = self.load();
        if let Some(r) = d.runs.iter_mut().find(|r| r["runId"] == run_id) { r["actionPending"] = json!(false); }
        self.save(&mut d)
    }

    pub fn run_finished(&self, run_id: &str, status: &str, ev: &mut Events) -> R<Value> {
        if !["done", "failed", "stopped"].contains(&status) { return inv("status must be done, failed or stopped") }
        let mut d = self.load();
        let r = d.runs.iter_mut().find(|r| r["runId"] == run_id).ok_or_else(|| Err::NotFound(run_id.into()))?;
        if s(r, "status") == "handedOff" { return Ok(r.clone()) } // already closed by handoff
        // a requested stop always ends as stopped
        r["status"] = json!(if s(r, "status") == "stopping" { "stopped" } else { status });
        r["directiveOpen"] = json!(false);
        ev.changed.push((run_id.into(), s(r, "status").into(), r["contextPct"].as_f64().unwrap_or(0.0)));
        let out = r.clone();
        self.save(&mut d)?;
        Ok(out)
    }
}

#[cfg(test)]
mod run_identity_tests {
    use super::*;

    fn store() -> (Store, PathBuf) {
        let dir = std::env::temp_dir().join(format!("reev-subagent-runs-test-{}-{}", std::process::id(), now_uniq()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        (Store::new(&dir), dir)
    }

    fn now_uniq() -> u128 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0) }

    fn feed(st: &Store, extra: Value) {
        let mut ev = Events::default();
        let mut p = json!({"runId": "run-ses_a", "parentSessionId": "ses_p", "agentName": "Explore", "depth": 1,
            "tokensUsed": 10, "contextWindow": 200000, "turns": 1});
        for (k, v) in extra.as_object().unwrap() { p[k.as_str()] = v.clone(); }
        st.report(&p, 1, &mut ev).unwrap();
    }

    /// The engine sends childSessionId and title with every report; the store used to drop them on the
    /// floor, so host/subagent-runs/list had no way to say which session a run was or what it was called.
    #[test]
    fn a_run_row_keeps_the_child_session_and_title() {
        let (st, dir) = store();
        feed(&st, json!({"childSessionId": "ses_a", "title": "Look at the parser"}));
        let rows = st.list(Some("ses_p"), None);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["childSessionId"], json!("ses_a"));
        assert_eq!(rows[0]["title"], json!("Look at the parser"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_row_from_before_the_engine_sent_them_is_filled_by_the_next_report() {
        let (st, dir) = store();
        feed(&st, json!({}));
        assert_eq!(st.list(None, None)[0]["childSessionId"], json!(""));
        feed(&st, json!({"childSessionId": "ses_a", "title": "Look at the parser"}));
        let rows = st.list(None, None);
        assert_eq!(rows.len(), 1, "the second report updates the same row");
        assert_eq!(rows[0]["childSessionId"], json!("ses_a"));
        assert_eq!(rows[0]["title"], json!("Look at the parser"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_report_without_them_never_erases_what_is_stored() {
        let (st, dir) = store();
        feed(&st, json!({"childSessionId": "ses_a", "title": "Look at the parser"}));
        feed(&st, json!({}));
        let rows = st.list(None, None);
        assert_eq!(rows[0]["childSessionId"], json!("ses_a"));
        assert_eq!(rows[0]["title"], json!("Look at the parser"));
        let _ = fs::remove_dir_all(&dir);
    }
}
