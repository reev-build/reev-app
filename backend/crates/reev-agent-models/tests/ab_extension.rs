//! A/B extension (synthetic, mock model, simulated billing: cached prefix 0.1, uncached 1.25, tokens = bytes/4).
//! Three engine features that ship OFF/opt-in, each measured for cost AND for what it does to the answer:
//!  A. history-context retrieval (off / on-reference / always): can the model still recall a fact after compaction?
//!  B. late tool-set hold policy (hold-until-cold / default policy / apply at once): does the model get its tool, at what cost?
//!  C. incremental model-view cache: what a full rebuild per request would cost (equivalence is proven in reev-agent-core viewcache test).
//! Run: `cargo test -p reev-agent-models --features auth --test ab_extension -- --nocapture --test-threads=1`
use reev_agent_core::engine::model_view;
use reev_agent_core::holdpolicy::HoldPolicy;
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Row = (String, Option<String>, String);
fn tok(m: &Row) -> f64 { (m.0.len() + m.1.as_deref().unwrap_or("").len() + m.2.len()) as f64 / 4.0 }
/// (cost, cache-hit share, mean tokens/request): message-level longest identical leading run against the previous request.
fn bill(reqs: &[Vec<Row>]) -> (f64, f64, f64) {
    let (mut cost, mut cached, mut total) = (0.0, 0.0, 0.0);
    let mut prev: &[Row] = &[];
    for r in reqs {
        let mut k = 0;
        while k < r.len() && k < prev.len() && r[k] == prev[k] { k += 1; }
        let c: f64 = r[..k].iter().map(tok).sum();
        let t: f64 = r.iter().map(tok).sum();
        cost += 0.1 * c + 1.25 * (t - c); cached += c; total += t; prev = r;
    }
    (cost, cached / total.max(1.0), total / reqs.len().max(1) as f64)
}

/// The summary request is recognized by its prompt, never by the caller. If the compaction prompt changes
/// shape again the fixture must fail loudly instead of silently counting a summary call as a user turn
/// (that is exactly how the 102 regression hid: the 5 KB prompt became an ordinary user turn).
fn is_summary_prompt(last: &str) -> bool {
    last.starts_with("CRITICAL: Respond with TEXT ONLY")
        || last.starts_with("Your task is to create a detailed summary")
        || last.starts_with("Summarize the conversation")
}

// ---------------------------------------------------------------- A. history context
const NEEDLE: &str = "K-7731";
#[derive(Default)]
struct Recall { reqs: Mutex<Vec<Vec<Row>>>, seen: Arc<Mutex<Vec<String>>>, asked_after_compaction: Mutex<u32>, found: Mutex<u32>, summaries: Mutex<u32>, summary_tokens: Mutex<f64> }
impl ModelClient for Recall {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, req: &ModelRequest, _c: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        let last = req.messages.last().map(|m| m.text()).unwrap_or_default();
        if is_summary_prompt(&last) {
            *self.summaries.lock().unwrap() += 1;
            // a summary call is billed like any other request: count its input, which is the whole history plus the prompt
            *self.summary_tokens.lock().unwrap() += req.messages.iter().map(|m| tok(&(format!("{:?}", m.role), m.kind.clone(), m.text()))).sum::<f64>();
            emit(ModelEvent::Text("ملخص قصير بدون تفاصيل".into()));
            return Ok(StopReason::EndTurn);
        }
        { // the host index: every user turn the model has been shown
            let mut s = self.seen.lock().unwrap();
            for m in req.messages.iter().filter(|m| m.role == Role::User && m.kind.is_none()) { let t = m.text(); if !s.contains(&t) { s.push(t); } }
        }
        self.reqs.lock().unwrap().push(req.messages.iter().map(|m| (format!("{:?}", m.role), m.kind.clone(), m.text())).collect());
        let user = req.messages.iter().rev().find(|m| m.role == Role::User && m.kind.is_none()).map(|m| m.text()).unwrap_or_default();
        if user.contains("KEYQ") {
            let compacted = req.messages.iter().any(|m| m.kind.as_deref() == Some("compactSummary"));
            let visible = req.messages.iter().any(|m| m.text().contains(NEEDLE));
            if std::env::var("DBG").is_ok() { eprintln!("Q {:?} compacted={compacted} visible={visible}", user.chars().take(30).collect::<String>()); }
            if compacted { *self.asked_after_compaction.lock().unwrap() += 1; if visible { *self.found.lock().unwrap() += 1; } }
            emit(ModelEvent::Text(if visible { "found it".to_string() } else { "لا أعرف".into() }));
        } else { emit(ModelEvent::Text("تمام ".repeat(20))); }
        Ok(StopReason::EndTurn)
    }
}
struct Index(Arc<Mutex<Vec<String>>>);
impl HistoryContextProvider for Index {
    fn history_context(&self, q: &HistoryContextQuery) -> Option<String> {
        let words = |s: &str| s.to_lowercase().split_whitespace().map(|w| w.to_string()).collect::<std::collections::HashSet<_>>();
        let qw = words(&q.query);
        let mut hits: Vec<(usize, String)> = self.0.lock().unwrap().iter().filter(|t| **t != q.query).map(|t| (words(t).intersection(&qw).count(), t.clone())).filter(|x| x.0 >= 3).collect();
        hits.sort_by_key(|x| std::cmp::Reverse(x.0));
        hits.truncate(3); // top-3 hits, like the real "Related history" block
        (!hits.is_empty()).then(|| format!("## Related history\n{}", hits.iter().map(|h| format!("- {}", h.1)).collect::<Vec<_>>().join("\n")))
    }
}
fn run_hist(mode: u8) -> (f64, f64, f64, u32, u32, u32, f64) {
    let m = Arc::new(Recall::default());
    let mut cfg = EngineConfig::new(Arc::new(MemStore::default()), m.clone(), Arc::new(FakeTools));
    cfg.context_window = Some(1000); // deliberately pathological: below reserve+buffer the reference formula is 0 (compact every turn); the 25% floor makes it 250, still ~10 compactions in 32 turns. Recall must survive heavy compaction.
    cfg.history_context = match mode { 0 => None, 1 => Some(HistoryContextCfg::new(Arc::new(Index(m.seen.clone())))), _ => Some(HistoryContextCfg::new(Arc::new(Index(m.seen.clone()))).always()) };
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    for i in 0..32 {
        if std::env::var("DBG").is_ok() { eprintln!("MODE {mode} turn {i}"); }
        let text = match i {
            0 => format!("remember the deploy key id is {NEEDLE} please"),
            12 | 20 | 28 => "as we discussed earlier what was the deploy key id? KEYQ".to_string(),
            24 => "what is the deploy key id now? KEYQ".to_string(), // no back-reference phrase
            _ => format!("سؤال {i} {}", "كلام ".repeat(30)),
        };
        e.handle("session/send", json!({"sessionId": id, "text": text})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(10)));
    }
    let r = m.reqs.lock().unwrap().clone();
    let (cost, hit, tpr) = bill(&r);
    let (a, f, sc, st) = (*m.asked_after_compaction.lock().unwrap(), *m.found.lock().unwrap(), *m.summaries.lock().unwrap(), *m.summary_tokens.lock().unwrap());
    (cost, hit, tpr, a, f, sc, st)
}
#[test]
fn a_history_context_recall_vs_cost() {
    let rows: Vec<_> = [("off", 0u8), ("on-reference (default trigger)", 1), ("always", 2)].iter().map(|(n, k)| (*n, run_hist(*k))).collect();
    // summary calls are side requests billed at full price: the turn-only bill hides them, so count them in
    let full = |r: &(f64, f64, f64, u32, u32, u32, f64)| r.0 + 1.25 * r.6;
    let base = full(&rows[0].1);
    println!("\n| history context | recall after compaction | tokens/request | prefix-cache hit | summary calls | summary tokens | relative cost incl. summaries |\n|---|---|---|---|---|---|---|");
    for (n, r) in &rows { println!("| {n} | {}/{} | {:.0} | {:.1}% | {} | {:.0} | {:.2}x |", r.4, r.3, r.2, r.1 * 100.0, r.5, r.6, full(r) / base); }
    let (off, onr, alw) = (&rows[0].1, &rows[1].1, &rows[2].1);
    // the fixture must actually reach the compaction prompt in every mode, or the recall columns are vacuous
    assert!(rows.iter().all(|r| r.1 .5 >= 1), "every mode reaches compaction");
    assert!(off.3 >= 3, "questions were asked after compaction");
    assert!(onr.4 > off.4, "on-reference recalls more than off");
    assert!(alw.4 >= onr.4, "always never recalls less than on-reference");
    assert!(onr.0 <= alw.0, "on-reference never costs more than always");
}

// ---------------------------------------------------------------- B. late tool-set hold policy
struct Late(Arc<AtomicBool>);
impl ToolRuntime for Late {
    fn specs(&self, mode: Mode) -> Vec<ToolSpec> {
        let mut v = FakeTools.specs(mode);
        if self.0.load(Ordering::SeqCst) { v.push(ToolSpec { name: "late".into(), description: "late".into(), input_schema: json!({"type": "object"}) }); }
        v
    }
    fn permission(&self, c: &ToolCall, x: &ToolContext) -> PermissionNeed { if c.name == "late" { PermissionNeed::Allow } else { FakeTools.permission(c, x) } }
    fn is_mutating(&self, c: &ToolCall) -> bool { FakeTools.is_mutating(c) }
    fn execute(&self, c: &ToolCall, x: &ToolContext, k: &Cancel) -> ToolOutput { FakeTools.execute(c, x, k) }
}
#[derive(Default)]
struct Wants { reqs: Mutex<Vec<Vec<Row>>>, want_turn: Mutex<bool>, got: Mutex<bool>, failed_calls: Mutex<u32> }
impl ModelClient for Wants {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, req: &ModelRequest, _c: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        let last = req.messages.last().map(|m| m.text()).unwrap_or_default();
        if is_summary_prompt(&last) { emit(ModelEvent::Text("ملخص".into())); return Ok(StopReason::EndTurn); }
        let mut rows: Vec<Row> = vec![("tools".into(), None, req.tools.iter().map(|t| format!("{}{}{}", t.name, t.description, t.input_schema)).collect::<Vec<_>>().join("|"))];
        rows.extend(req.messages.iter().map(|m| (format!("{:?}", m.role), m.kind.clone(), m.text())));
        self.reqs.lock().unwrap().push(rows);
        let user = req.messages.iter().rposition(|m| m.role == Role::User && m.kind.is_none()).unwrap_or(0);
        let tail = &req.messages[user..];
        if *self.want_turn.lock().unwrap() {
            let results: Vec<&Message> = tail.iter().filter(|m| m.role == Role::Tool).collect();
            let ok = results.iter().any(|m| m.parts.iter().any(|p| matches!(p, Part::ToolResult { name, is_error: false, .. } if name == "late")));
            let tries = results.len();
            if ok { *self.got.lock().unwrap() = true; }
            else if tries < 4 { *self.failed_calls.lock().unwrap() = tries as u32; emit(ModelEvent::ToolCall(ToolCall { id: format!("l{tries}"), name: "late".into(), input: json!({}) })); return Ok(StopReason::ToolUse); }
        }
        emit(ModelEvent::Text("تمام ".repeat(10)));
        Ok(StopReason::EndTurn)
    }
}
fn run_hold(policy: Option<HoldPolicy>, ctx_chars: usize) -> (f64, bool, u32, usize) {
    let late = Arc::new(AtomicBool::new(false));
    let m = Arc::new(Wants::default());
    let mut cfg = EngineConfig::new(Arc::new(MemStore::default()), m.clone(), Arc::new(Late(late.clone())));
    cfg.hold_policy = policy;
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    for i in 0..12 {
        if i == 6 { late.store(true, Ordering::SeqCst); }
        *m.want_turn.lock().unwrap() = i == 7;
        e.handle("session/send", json!({"sessionId": id, "text": format!("سؤال {i} {}", "كلام ".repeat(ctx_chars / 5))})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(10)));
    }
    let r = m.reqs.lock().unwrap().clone();
    let (cost, _, _) = bill(&r);
    let (got, wasted) = (*m.got.lock().unwrap(), *m.failed_calls.lock().unwrap());
    (cost, got, wasted, r.len())
}
#[test]
fn b_toolset_hold_policy_cost_and_outcome() {
    for (label, chars) in [("small context (~2k tokens/turn)", 8_000usize), ("large context (~20k tokens/turn)", 80_000)] {
        let rows = [("hold until cold (no policy, previous behaviour)", run_hold(None, chars)), ("default policy (apply below 20k tokens)", run_hold(Some(HoldPolicy::default()), chars)),
            ("apply at once", run_hold(Some(HoldPolicy { apply_below_tokens: usize::MAX }), chars)),
            ("hold, apply when the model asks (apply_below 0)", run_hold(Some(HoldPolicy { apply_below_tokens: 0 }), chars))];
        let base = rows[2].1 .0;
        println!("\n{label}\n| tool-set change | model got its tool | wasted calls | requests | cost vs apply-at-once |\n|---|---|---|---|---|");
        for (n, (c, got, w, rq)) in &rows { println!("| {n} | {got} | {w} | {rq} | {:.2}x |", c / base); }
        assert!(rows[2].1 .1, "applying at once always gives the model its tool");
    }
}

// ---------------------------------------------------------------- C. incremental view cache
#[test]
fn c_full_view_rebuild_cost_per_request() {
    println!("\n| messages in history | full model_view rebuild per request |\n|---|---|");
    for n in [200usize, 1_000, 5_000] {
        let msgs: Vec<Message> = (0..n).map(|i| if i % 2 == 0 { Message::user(&format!("سؤال {i} {}", "كلام ".repeat(40)), None) } else { { let mut m = Message::user(&format!("جواب {i} {}", "تمام ".repeat(40)), None); m.role = Role::Assistant; m } }).collect();
        let t = std::time::Instant::now();
        let reps = 20;
        for _ in 0..reps { std::hint::black_box(model_view(&msgs)); }
        println!("| {n} | {:.2} ms |", t.elapsed().as_secs_f64() * 1000.0 / reps as f64);
    }
}

// ---------------------------------------------------------------- D. prefix cache
/// Records every request with its system prompt, so a volatile prefix shows up as a diff rather than as a bill.
#[derive(Default)]
struct Cache { reqs: Mutex<Vec<(Option<String>, Vec<Row>)>>, summaries: Mutex<u32> }
impl ModelClient for Cache {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, req: &ModelRequest, _c: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        let last = req.messages.last().map(|m| m.text()).unwrap_or_default();
        for m in req.messages.iter() {
            if m.text().starts_with("CRITICAL: Respond with TEXT ONLY") {
                assert_eq!(m.kind.as_deref(), Some("compactPrompt"), "the compact prompt must not look like a user turn: retrieval indexes user turns");
            }
        }
        if is_summary_prompt(&last) { *self.summaries.lock().unwrap() += 1; emit(ModelEvent::Text("ملخص".into())); return Ok(StopReason::EndTurn); }
        self.reqs.lock().unwrap().push((req.system.clone(), req.messages.iter().map(|m| (format!("{:?}", m.role), m.kind.clone(), m.text())).collect()));
        emit(ModelEvent::Text("تمام ".repeat(10)));
        Ok(StopReason::EndTurn)
    }
}

/// The prompt is part of the cacheable prefix: a token count, a threshold, a timestamp or a session id in it
/// makes every request a fresh prefix. Compaction may move the message prefix once per compaction; it must
/// not move the system prompt at all, and the bill must stay in the same range as an uncompacted session.
#[test]
fn d_prefix_cache_survives_compaction() {
    let m = Arc::new(Cache::default());
    let mut cfg = EngineConfig::new(Arc::new(MemStore::default()), m.clone(), Arc::new(FakeTools));
    cfg.context_window = Some(200_000); // a real window: the reference formula puts the trigger far above this fixture
    cfg.system_prompt = Some("You are REEV, the on-device agent. Reply in the language the user writes in.".into());
    cfg.reply_language_rule = true; // the one block the engine appends to the system prompt
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    for i in 0..24 {
        if i == 12 {
            let r = e.handle("session/compact", json!({"sessionId": id})).unwrap();
            assert_eq!(r["compacted"], json!(true), "the fixture compacts");
        }
        e.handle("session/send", json!({"sessionId": id, "text": format!("سؤال {i} {}", "كلام ".repeat(60))})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(10)));
    }
    let reqs = m.reqs.lock().unwrap().clone();
    let rows: Vec<Vec<Row>> = reqs.iter().map(|r| r.1.clone()).collect();
    let (cost, hit, tpr) = bill(&rows);
    let first = reqs[0].0.clone();
    assert!(first.is_some(), "the fixture runs with a system prompt, or the prefix check is vacuous");
    println!("\n| requests | system prompt | tokens/request | prefix-cache hit | summaries | cost |\n|---|---|---|---|---|---|");
    println!("| {} | {} chars | {tpr:.0} | {:.1}% | {} | {cost:.0} |", reqs.len(), first.as_deref().map(str::len).unwrap_or(0), hit * 100.0, *m.summaries.lock().unwrap());
    for (i, (sys, _)) in reqs.iter().enumerate() {
        assert_eq!(sys, &first, "request {i} has a different system prompt: something volatile entered the cacheable prefix");
    }
    assert!(*m.summaries.lock().unwrap() >= 1, "the fixture reaches compaction");
    assert!(hit >= 0.80, "prefix-cache hit {:.1}% below the 80% floor", hit * 100.0);
    assert!(tpr <= 1_200.0, "tokens/request {tpr:.0} above the 1200 ceiling");
}
