//! REEV feature (not a port item): subagent run records, context metrics, lifecycle policy, stop / compact / handoff.
//! Pure state + decisions. The engine runs sessions: it calls `report` each turn and executes the returned directive.
//! Stop, compact, handoff and policy writes need `source:"user"`. The one exception is a handoff that follows an open
//! `handoff` directive the user's own policy issued. A subagent can never call any of this itself.
use crate::mcp::write_text_atomic;
use serde_json::{json, Map, Value};
use std::{collections::HashMap, fs, path::{Path, PathBuf}, sync::{Mutex, OnceLock}};

pub const MAX_RUNS: usize = 200;
pub const MAX_BRIEF: usize = 20_000;
pub const REARM_MARGIN: f64 = 5.0;
/// Statuses a run never leaves. `lost` is here because it is written only by observation (see
/// `Store::mark_lost`) and, once written, nothing will report a terminal status for that child.
pub const TERMINAL: &[&str] = &["stopped", "handedOff", "done", "failed", "lost"];

/// What a liveness probe can say about a run's child session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Liveness {
    /// A running session holds the child: the row's own state stands.
    Live,
    /// The child is alive and waiting on a permission or approval. Derived on every read, never stored:
    /// a permission can be granted, and the state has to disappear by itself when it is.
    WaitingPermission,
    /// No running session holds the child. Nothing will ever report a terminal status for it, so the row
    /// would stay "running" forever - the one row a user reads as a broken app.
    Gone,
}

/// Where the host says whether a run's child is still there. The run store cannot know this: it holds
/// rows, not processes.
pub trait RunLiveness: Send + Sync {
    /// Answer from live runtime state only. An implementation that reads a stored session answers `Live`
    /// for a child that is not running, which defeats the derivation it exists for.
    fn probe(&self, child_session_id: &str) -> Liveness;
}

static LIVENESS: std::sync::RwLock<Option<std::sync::Arc<dyn RunLiveness>>> = std::sync::RwLock::new(None);

/// Install the liveness probe (once, by the host that owns the engine).
pub fn set_liveness(probe: std::sync::Arc<dyn RunLiveness>) {
    *LIVENESS.write().unwrap_or_else(|e| e.into_inner()) = Some(probe);
}

/// The installed probe, if this build holds a running engine. No probe means no claim: `list` stamps
/// nothing rather than guessing.
pub fn liveness() -> Option<std::sync::Arc<dyn RunLiveness>> {
    LIVENESS.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Test hook: remove the installed probe so one test cannot leak into another.
#[doc(hidden)]
pub fn clear_liveness() {
    *LIVENESS.write().unwrap_or_else(|e| e.into_inner()) = None;
}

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

/// What has to reach the disk, as opposed to what only feeds the next decision. A run's metrics move on
/// every model step; its identity, status and directives move a handful of times in its whole life.
const SIG_FIELDS: &[&str] = &["runId", "childSessionId", "title", "status", "lastDirective", "handoffOf"];
const SIG_FLAGS: &[&str] = &["actionPending", "armed", "backstopArmed", "directiveOpen"];

fn structural_sig(d: &Db) -> String {
    let mut sig = String::with_capacity(d.runs.len() * 96 + 64);
    for r in &d.runs {
        for k in SIG_FIELDS {
            sig.push_str(s(r, k));
            sig.push('\u{1}');
        }
        for k in SIG_FLAGS {
            sig.push(if r[k] == true { '1' } else { '0' });
        }
        if let Some(t) = u(r, "thresholdOverride") {
            sig.push_str(&t.to_string());
        }
        sig.push('\u{2}');
    }
    sig.push('\u{3}');
    sig.push_str(&d.policy.as_ref().map(|p| p.to_string()).unwrap_or_default());
    sig
}

struct Cached { db: Db, sig: String }

/// One entry per runs file, shared by every `Store` in the process: the service builds a `Store` per
/// call, and re-reading and re-writing the whole file on every model step was the cost that mattered.
fn cache() -> &'static Mutex<HashMap<PathBuf, Cached>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, Cached>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn snapshot(d: &Db) -> Db { Db { runs: d.runs.clone(), policy: d.policy.clone() } }

/// What a call changed, for the broadcast layer.
#[derive(Debug, Default)]
pub struct Events { pub changed: Vec<(String, String, f64)>, pub progress: Option<Value>, pub directive: Option<(String, String)> }

impl Store {
    pub fn new(dir: &Path) -> Self { Store { path: dir.join("subagent-runs.json") } }
    fn load(&self) -> Db {
        if let Some(c) = cache().lock().unwrap_or_else(|e| e.into_inner()).get(&self.path) {
            return snapshot(&c.db);
        }
        let v: Value = fs::read_to_string(&self.path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
        let d = Db { runs: v.get("runs").and_then(|a| a.as_array()).cloned().unwrap_or_default(), policy: v.get("policy").cloned() };
        let sig = structural_sig(&d);
        cache().lock().unwrap_or_else(|e| e.into_inner()).insert(self.path.clone(), Cached { db: snapshot(&d), sig });
        d
    }
    fn save(&self, d: &mut Db) -> R<()> {
        // keep running records; drop the oldest terminal ones beyond the cap
        while d.runs.len() > MAX_RUNS {
            match d.runs.iter().position(|r| TERMINAL.contains(&s(r, "status"))) { Some(i) => { d.runs.remove(i); } None => break }
        }
        let sig = structural_sig(d);
        // A report that only moved the numbers leaves the file alone: memory stays current, and the next
        // change that matters (a status, a directive, a new or healed run) flushes the latest metrics too.
        {
            let mut c = cache().lock().unwrap_or_else(|e| e.into_inner());
            let entry = c.entry(self.path.clone()).or_insert_with(|| Cached { db: snapshot(d), sig: sig.clone() });
            if entry.sig == sig {
                entry.db = snapshot(d);
                return Ok(());
            }
        }
        if let Some(p) = self.path.parent() { fs::create_dir_all(p).map_err(|e| Err::Invalid(e.to_string()))?; }
        let text = serde_json::to_string_pretty(&json!({"runs": d.runs, "policy": d.policy})).unwrap();
        write_text_atomic(&self.path, &text).map_err(|e| Err::Invalid(e.to_string()))?;
        cache().lock().unwrap_or_else(|e| e.into_inner()).insert(self.path.clone(), Cached { db: snapshot(d), sig });
        Ok(())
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

    /// Close a run whose child is gone. This is an observation, not a prediction: it is written only at the
    /// moment a liveness probe saw no running session holding the child, and no terminal report will ever
    /// arrive for it. The probe in `SubagentRunsSvc::call("list")` is its only caller - any other caller
    /// turns the observation back into a guess.
    ///
    /// It writes only from a non-terminal status, so it can never overwrite a real ending, and a terminal row
    /// is what lets `save` trim it: a non-terminal row is never pruned.
    pub fn mark_lost(&self, run_id: &str, ev: &mut Events) -> R<Value> {
        let mut d = self.load();
        let r = d.runs.iter_mut().find(|r| r["runId"] == run_id).ok_or_else(|| Err::NotFound(run_id.into()))?;
        if TERMINAL.contains(&s(r, "status")) { return Ok(r.clone()); }
        r["status"] = json!("lost");
        r["directiveOpen"] = json!(false);
        ev.changed.push((run_id.into(), "lost".into(), r["contextPct"].as_f64().unwrap_or(0.0)));
        let out = r.clone();
        self.save(&mut d)?;
        Ok(out)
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

/// A fixture directory this call owns, and the only one it ever touches.
///
/// The name used to be pid plus nanoseconds, and a clock is not a source of uniqueness: on a machine whose realtime
/// clock ticks at a millisecond (a virtualised clocksource, a container) two tests in this binary get the same name,
/// and the `remove_dir_all` that followed deleted the directory the other test was writing into - or handed both
/// tests one store, which is the same bug wearing its other face. linux-gates 48370600837 is the integration-test
/// form of it, and these unit tests failed the same way at a 1 ms clock. A per-process counter cannot repeat, and
/// creating with `create_dir` instead of removing first means a name that is somehow already taken is skipped
/// rather than deleted.
#[cfg(test)]
fn owned_temp_dir(prefix: &str) -> PathBuf {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    loop {
        let d = std::env::temp_dir().join(format!("{prefix}-{}-{}", std::process::id(), SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        match fs::create_dir(&d) {
            Ok(()) => return d,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => panic!("the fixture cannot create {}: {e}", d.display()),
        }
    }
}

#[cfg(test)]
mod run_identity_tests {
    use super::*;

    fn store() -> (Store, PathBuf) {
        let dir = owned_temp_dir("reev-subagent-runs-test");
        (Store::new(&dir), dir)
    }

    fn feed(st: &Store, extra: Value) {
        let mut ev = Events::default();
        let mut p = json!({"runId": "run-ses_a", "parentSessionId": "ses_p", "agentName": "Explore", "depth": 1,
            "tokensUsed": 10, "contextWindow": 200000, "turns": 1});
        for (k, v) in extra.as_object().unwrap() { p[k.as_str()] = v.clone(); }
        st.report(&p, 1, &mut ev).unwrap();
    }

    /// A lost row is written once, by observation, and never over a real ending: this is the direction that
    /// matters, because mark_lost exists to close a row nothing else will ever close.
    #[test]
    fn mark_lost_closes_a_running_row_and_cannot_overwrite_an_ending() {
        let (st, _d) = store();
        feed(&st, json!({"childSessionId": "ses_a"}));
        let mut ev = Events::default();
        let r = st.mark_lost("run-ses_a", &mut ev).unwrap();
        assert_eq!(r["status"], json!("lost"));
        assert_eq!(ev.changed.len(), 1);
        assert_eq!(ev.changed[0].1, "lost");
        // idempotent: a second observation of the same gone child changes nothing and reports nothing
        let mut ev2 = Events::default();
        assert_eq!(st.mark_lost("run-ses_a", &mut ev2).unwrap()["status"], json!("lost"));
        assert!(ev2.changed.is_empty());

        for end in ["done", "failed", "stopped"] {
            let (s2, _d2) = store();
            feed(&s2, json!({"childSessionId": "ses_b"}));
            let mut e = Events::default();
            s2.run_finished("run-ses_a", end, &mut e).unwrap();
            let mut e2 = Events::default();
            let r = s2.mark_lost("run-ses_a", &mut e2).unwrap();
            assert_eq!(r["status"], json!(end), "mark_lost overwrote {end}");
            assert!(e2.changed.is_empty(), "a terminal row reported a change for {end}");
        }

        // handedOff is terminal too, and only handoff writes it
        let (s3, _d3) = store();
        feed(&s3, json!({"childSessionId": "ses_c"}));
        let mut e = Events::default();
        s3.handoff("run-ses_a", "brief", "user", 2, &mut e).unwrap();
        let mut e2 = Events::default();
        let r = s3.mark_lost("run-ses_a", &mut e2).unwrap();
        assert_eq!(r["status"], json!("handedOff"), "mark_lost overwrote a handoff");
        assert!(e2.changed.is_empty());

        // an unknown run is a miss, not a silent success
        let mut e3 = Events::default();
        assert!(matches!(st.mark_lost("run-nope", &mut e3), Err(Err::NotFound(_))));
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

#[cfg(test)]
mod write_throttle_tests {
    use super::*;

    fn store() -> (Store, PathBuf) {
        let dir = owned_temp_dir("reev-runs-throttle");
        (Store::new(&dir), dir)
    }

    fn feed(st: &Store, extra: Value) {
        let mut ev = Events::default();
        let mut p = json!({"runId": "run-ses_a", "parentSessionId": "ses_p", "agentName": "Explore", "depth": 1,
            "tokensUsed": 10, "contextWindow": 200000, "turns": 1, "childSessionId": "ses_a", "title": "T"});
        for (k, v) in extra.as_object().unwrap() { p[k.as_str()] = v.clone(); }
        st.report(&p, 1, &mut ev).unwrap();
    }

    fn file(dir: &Path) -> String { fs::read_to_string(dir.join("subagent-runs.json")).unwrap_or_default() }

    /// The cost that mattered: report() ran once per model step per child, and each call re-read and
    /// rewrote the whole file to change one row's numbers.
    #[test]
    fn a_metrics_only_report_does_not_rewrite_the_file() {
        let (st, dir) = store();
        feed(&st, json!({}));
        let first = file(&dir);
        assert!(first.contains("\"running\""), "the new run reached the disk");
        // Under thresholdPct (40% of 200000 = 80000): a report that crosses the threshold arms an
        // action, and an armed action is a change that matters, so the file is rewritten on purpose.
        feed(&st, json!({"tokensUsed": 50000, "turns": 7}));
        assert_eq!(first, file(&dir), "a metrics-only report rewrote the file");
        // the numbers are not lost: the next change that matters flushes them
        let mut ev = Events::default();
        st.run_finished("run-ses_a", "done", &mut ev).unwrap();
        let third = file(&dir);
        assert!(third.contains("50000"), "the flush carried the latest metrics");
        assert!(third.contains("\"done\""), "and the status change");
    }

    #[test]
    fn a_status_change_reaches_the_disk_immediately() {
        let (st, dir) = store();
        feed(&st, json!({}));
        let mut ev = Events::default();
        st.stop("run-ses_a", "user", &mut ev).unwrap();
        assert!(file(&dir).contains("\"stopping\""), "a stop must be durable at once");
    }

    #[test]
    fn a_healed_row_is_written_when_its_identity_appears() {
        let (st, dir) = store();
        feed(&st, json!({"childSessionId": "", "title": ""}));
        feed(&st, json!({"childSessionId": "ses_a", "title": "Look at the parser"}));
        let f = file(&dir);
        assert!(f.contains("ses_a") && f.contains("Look at the parser"), "identity changes are structural");
    }

    #[test]
    fn the_cache_serves_the_next_read() {
        let (st, dir) = store();
        feed(&st, json!({}));
        // a second Store on the same path sees the run without re-reading the file
        let st2 = Store::new(&dir);
        assert_eq!(st2.list(None, None).len(), 1);
    }
}
