//! 2P mode (spec §34): the "Database Analysis Mode (2P)" system-prompt section.
use reev_agent_core::testing::*;
use reev_agent_core::twop::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn ctx(custom: &str) -> TwopContext {
    TwopContext { engine: "mssql".into(), host: "db.example".into(), port: 1433, database: "Recruits".into(), custom_system_prompt: custom.into() }
}

/// One turn in `mode`; returns every system prompt the model saw.
fn systems(mode: &str, source: Option<Arc<dyn Fn() -> Option<TwopContext> + Send + Sync>>, system_override: bool) -> Vec<String> {
    let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("ok".into())]]));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools));
    cfg.system_prompt = Some("BASE".into());
    cfg.twop_context = source;
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w", "mode": mode})).unwrap()["sessionId"].as_str().unwrap().to_string();
    if system_override {
        // a session-level override is a create-time property; use the dedicated constructor
        let r = e.create_session_with_system("/w", None, None, None, Some(Mode::parse(mode).unwrap()), None, None, None, None, None, Some("OVERRIDE".into())).unwrap();
        let oid = r["sessionId"].as_str().unwrap().to_string();
        e.handle("session/send", json!({"sessionId": oid, "text": "go"})).unwrap();
        assert!(e.wait_idle(&oid, Duration::from_secs(5)));
    } else {
        e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(5)));
    }
    let v = m.requests.lock().unwrap().iter().map(|r| r.system.clone().unwrap_or_default()).collect();
    v
}

fn src(c: Option<TwopContext>) -> Option<Arc<dyn Fn() -> Option<TwopContext> + Send + Sync>> {
    Some(Arc::new(move || c.clone()))
}

#[test]
fn twop_turn_carries_the_section_and_the_custom_instructions() {
    let s = systems("twop", src(Some(ctx("  Always answer in Arabic. NEEDLE-42  "))), false);
    assert!(!s.is_empty());
    for sys in &s {
        assert!(sys.starts_with("BASE\n\n# Database Analysis Mode (2P)\n"), "section follows the base prompt: {sys}");
        assert!(sys.contains("- Engine: mssql — Host: db.example:1433 — Database: Recruits"));
        assert!(sys.contains("- DbStatus: current status of MANY entities"));
        assert!(sys.ends_with("\n\n## Custom instructions\n\nAlways answer in Arabic. NEEDLE-42"), "trimmed custom block is last: {sys}");
    }
}

#[test]
fn twop_without_custom_instructions_has_no_custom_block() {
    let s = systems("twop", src(Some(ctx("   \n "))), false);
    assert!(s[0].contains("# Database Analysis Mode (2P)") && !s[0].contains("## Custom instructions"));
}

#[test]
fn other_modes_get_neither_section_nor_instructions() {
    for mode in ["build", "plan", "edit", "yolo", "auto", "guarded"] {
        let s = systems(mode, src(Some(ctx("NEEDLE-42"))), false);
        assert!(!s.is_empty(), "{mode}");
        for sys in &s {
            assert_eq!(sys, "BASE", "{mode}");
            assert!(!sys.contains("Database Analysis Mode") && !sys.contains("NEEDLE-42"), "{mode}");
        }
    }
}

#[test]
fn twop_without_a_usable_profile_adds_nothing() {
    assert_eq!(systems("twop", src(None), false)[0], "BASE");
    assert_eq!(systems("twop", None, false)[0], "BASE");
}

#[test]
fn a_session_system_override_skips_the_section_like_the_reference_custom_prompt() {
    let s = systems("twop", src(Some(ctx("NEEDLE-42"))), true);
    assert_eq!(s[0], "OVERRIDE");
}

#[test]
fn limit_is_the_reference_zod_max_and_over_limit_drops_the_whole_section() {
    let at = "x".repeat(20_000);
    let over = "x".repeat(20_001);
    assert!(build_section(&ctx(&at)).unwrap().ends_with(&at));
    assert!(build_section(&ctx(&over)).is_none(), "reference drops the context, it never truncates");
    // zod counts UTF-16 code units: an astral char is 2
    let astral = "😀".repeat(10_001);
    assert_eq!(astral.chars().count(), 10_001);
    assert!(build_section(&ctx(&astral)).is_none());
    assert!(build_section(&ctx(&"😀".repeat(10_000))).is_some());
    assert!(custom_instructions_fit(&at) && !custom_instructions_fit(&over));
    // end to end: an over-limit saved prompt leaves a twop turn on the base prompt
    assert_eq!(systems("twop", src(Some(ctx(&over))), false)[0], "BASE");
}

#[test]
fn schema_failures_drop_the_section() {
    for bad in [
        TwopContext { engine: "".into(), ..ctx("") },
        TwopContext { host: "".into(), ..ctx("") },
        TwopContext { database: "".into(), ..ctx("") },
        TwopContext { port: 0, ..ctx("") },
    ] {
        assert!(build_section(&bad).is_none());
    }
}

#[test]
fn switching_modes_mid_session_follows_the_live_mode() {
    let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("a".into())], vec![ModelEvent::Text("b".into())]]));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools));
    cfg.system_prompt = Some("BASE".into());
    cfg.twop_context = src(Some(ctx("NEEDLE-42")));
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w", "mode": "build"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "1"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    e.set_config(&id, None, None, Some(Mode::Twop)).unwrap();
    e.handle("session/send", json!({"sessionId": id, "text": "2"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let r = m.requests.lock().unwrap();
    assert_eq!(r[0].system.as_deref(), Some("BASE"));
    assert!(r.last().unwrap().system.as_deref().unwrap().contains("NEEDLE-42"));
    let _ = Mutex::new(0);
}

/// Rule 2 is a deliberate deviation from the reference (twop.rs header, exception two): the
/// reference says DbQuery excludes departed recruits automatically and offers an `includeDeparted`
/// flag, and this build has neither - DbQuery runs the SQL as written, the contract declares only
/// `sql`, and DbQueryPort::query carries only `sql` (ports.rs:570). A model told otherwise reports
/// a departed-inclusive count as the active count.
#[test]
fn rule_two_does_not_promise_a_departure_filter_dbquery_does_not_apply() {
    let s = build_section(&ctx("")).unwrap();
    assert!(!s.contains("includeDeparted"), "the section names a flag no schema offers: {s}");
    assert!(!s.contains("EXCLUDED automatically"), "the section claims an automatic filter: {s}");
    assert!(
        s.contains("DbQuery runs your SQL as written and applies NO departure filter"),
        "rule 2 states what this build does: {s}"
    );
    // DbStatus is the one tool that does filter, and the rule says so instead of generalizing.
    assert!(s.contains("DbStatus is the exception"), "rule 2 names the tool that does filter: {s}");
}
