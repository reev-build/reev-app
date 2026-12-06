//! Opt-in history-context hook: a fake provider stands in for the index.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
struct Rec {
    reqs: Mutex<Vec<Vec<(String, Option<String>, String)>>>,
}
impl ModelClient for Rec {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, req: &ModelRequest, _c: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        let v: Vec<_> = req.messages.iter().map(|m| (format!("{:?}", m.role), m.kind.clone(), m.text())).collect();
        let last = v.last().map(|x| x.2.clone()).unwrap_or_default();
        if last.starts_with("Summarize the conversation") {
            emit(ModelEvent::Text("ملخص قصير".into()));
        } else {
            self.reqs.lock().unwrap().push(v);
            emit(ModelEvent::Text("تمام ".repeat(20)));
        }
        Ok(StopReason::EndTurn)
    }
}

struct Fake {
    calls: Mutex<Vec<HistoryContextQuery>>,
    block: String,
    knows: bool,
}
impl HistoryContextProvider for Fake {
    fn knows(&self, _s: &str, _t: &[String]) -> bool {
        self.knows
    }
    fn history_context(&self, q: &HistoryContextQuery) -> Option<String> {
        self.calls.lock().unwrap().push(q.clone());
        // the block differs every turn, like real "Related history"
        Some(format!("{} #{}", self.block, self.calls.lock().unwrap().len()))
    }
}


fn text(i: usize) -> String {
    // every 4th turn points back at earlier content
    let q = if i % 4 == 3 { "قلنا قبل كده إيه في الموضوع ده" } else { "سؤال جديد تماما" };
    format!("{q} {i} {}", "كلام ".repeat(30))
}
fn run(hook: Option<Arc<Fake>>, turns: usize, always: bool) -> Arc<Rec> {
    let m = Arc::new(Rec::default());
    let mut cfg = EngineConfig::new(Arc::new(MemStore::default()), m.clone(), Arc::new(FakeTools));
    cfg.context_window = Some(1000);
    cfg.system_prompt = Some("sys".into());
    cfg.history_context = hook.map(|h| if always { HistoryContextCfg::new(h).always() } else { HistoryContextCfg::new(h) });
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    for i in 0..turns {
        e.handle("session/send", json!({"sessionId": id, "text": text(i)})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(10)));
    }
    m
}
fn fake(knows: bool) -> Arc<Fake> {
    Arc::new(Fake { calls: Mutex::new(vec![]), block: "## Related history\n[قديم] نص قديم".into(), knows })
}
fn has_block(r: &[(String, Option<String>, String)]) -> bool {
    r.last().map(|l| l.1.as_deref() == Some("historyContext")).unwrap_or(false)
}

#[test]
fn default_cap_is_three_percent_and_configurable() {
    assert_eq!(HistoryContextCfg::new(fake(true)).budget_pct, 3);
    assert_eq!(HistoryContextCfg::new(fake(true)).with_budget_pct(7).budget_pct, 7);
    assert_eq!(HistoryContextCfg::new(fake(true)).trigger, HistoryTrigger::OnReference);
}

#[test]
fn reference_heuristic_arabic_and_english() {
    for q in ["what did we discuss earlier", "as I said before", "remember the plan?", "قلنا قبل كده", "فاكر الملف اللي كتبناه", "زي ما ذكرت"] {
        assert!(histctx::references_earlier(q), "{q}");
    }
    for q in ["write a function", "اعمل لي دالة جديدة", "ok"] {
        assert!(!histctx::references_earlier(q), "{q}");
    }
    let t = histctx::identifier_tokens("fix `parse_args` in src/main.rs and the SessionStore struct, then run now");
    assert_eq!(t, ["parse_args", "src/main.rs", "SessionStore"]);
    assert!(histctx::identifier_tokens("اعمل حاجة جديدة please").is_empty());
}

#[test]
fn block_only_on_referencing_turns_and_prefix_stays_identical() {
    let f = fake(true);
    let on = run(Some(f.clone()), 16, false).reqs.lock().unwrap().clone();
    let off = run(None, 16, false).reqs.lock().unwrap().clone();
    let all = run(Some(fake(true)), 16, true).reqs.lock().unwrap().clone();
    assert_eq!(on.len(), off.len());
    let (n_on, n_all) = (on.iter().filter(|r| has_block(r)).count(), all.iter().filter(|r| has_block(r)).count());
    assert!(n_on > 0, "referencing turns get the block once the history outgrew the window");
    assert!(n_on * 2 < n_all, "far fewer blocks than always-on: {n_on} vs {n_all}");
    for (a, b) in on.iter().zip(off.iter()) {
        if has_block(a) {
            assert_eq!(&a[..a.len() - 1], &b[..], "prefix byte-identical to hook-off");
            assert!(a.last().unwrap().2.contains("نص قديم"));
        } else {
            assert_eq!(a, b, "non-referencing turns are identical to hook-off");
        }
    }
    // the provider is only asked on referencing turns
    assert!(f.calls.lock().unwrap().iter().all(|c| c.query.starts_with("قلنا")));
    assert!(f.calls.lock().unwrap().iter().all(|c| c.max_bytes == 1000 * 4 * 3 / 100));
}

#[test]
fn identifier_needs_the_index_to_know_it() {
    for (knows, expect) in [(true, true), (false, false)] {
        let f = fake(knows);
        let m = Arc::new(Rec::default());
        let mut cfg = EngineConfig::new(Arc::new(MemStore::default()), m.clone(), Arc::new(FakeTools));
        cfg.context_window = Some(1000);
        cfg.history_context = Some(HistoryContextCfg::new(f.clone()));
        let e = Engine::new(cfg);
        let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
        for i in 0..12 {
            let t = if i == 11 { format!("افتح src/engine.rs {}", "كلام ".repeat(30)) } else { text(i % 3) };
            e.handle("session/send", json!({"sessionId": id, "text": t})).unwrap();
            assert!(e.wait_idle(&id, Duration::from_secs(10)));
        }
        let last = m.reqs.lock().unwrap().last().cloned().unwrap();
        assert_eq!(has_block(&last), expect, "knows={knows}");
    }
}
