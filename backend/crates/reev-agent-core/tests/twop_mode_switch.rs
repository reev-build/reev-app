//! 2P mode (spec §34): a mid-conversation switch into 2P must put the database tools in front of the
//! model on the very next request.
//!
//! The tool block is frozen per session so the provider's cached prefix stays byte-stable, and a new
//! tool is normally held until the cache goes cold (305 s idle), the window is 90% full, or a
//! compaction rewrites the history anyway. A mode change is a third case of the same kind: the user
//! asked for it, and in 2P the system prompt gains the database section, so the prefix is being
//! rewritten regardless. Holding the tools there bought nothing and cost a session that looked wired
//! and had no database tools in it.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

/// A runtime with the 2P database tools registered, as the device registers them (the engine filters
/// the block by session mode; the registry itself always holds all eight).
struct DbTools;
impl ToolRuntime for DbTools {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
        ["echo", "DbQuery", "DbSchema", "DbSearch"]
            .iter()
            .map(|n| ToolSpec { name: (*n).to_string(), description: (*n).to_string(), input_schema: json!({"type": "object"}) })
            .collect()
    }
    fn permission(&self, _call: &ToolCall, _ctx: &ToolContext) -> PermissionNeed {
        PermissionNeed::Allow
    }
    fn is_mutating(&self, _call: &ToolCall) -> bool {
        false
    }
    fn execute(&self, call: &ToolCall, _ctx: &ToolContext, _cancel: &Cancel) -> ToolOutput {
        // No step in these tests calls a tool; a call here would be a bug in the harness, not a
        // behaviour under test, so it answers as an error instead of pretending to succeed.
        ToolOutput { content: format!("{} not scripted in this test", call.name), is_error: true }
    }
}

fn names(m: &ModelRequest) -> Vec<String> {
    m.tools.iter().map(|t| t.name.clone()).collect()
}

fn engine(steps: usize) -> (Engine, Arc<ScriptedModel>, String) {
    let m = Arc::new(ScriptedModel::new((0..steps).map(|_| vec![ModelEvent::Text("ok".into())]).collect()));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(DbTools));
    cfg.system_prompt = Some("BASE".into());
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w", "mode": "build"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    (e, m, id)
}

fn turn(e: &Engine, id: &str) {
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(id, Duration::from_secs(5)));
}

#[test]
fn a_switch_into_2p_reaches_the_next_request() {
    let (e, m, id) = engine(2);
    turn(&e, &id);
    let before = names(&m.requests.lock().unwrap()[0]);
    assert!(before.contains(&"echo".to_string()), "the normal tools are there: {before:?}");
    assert!(!before.contains(&"DbQuery".to_string()), "build mode must not advertise the 2P tools: {before:?}");

    // the user switches the composer to 2P mid-conversation
    e.set_config(&id, None, None, Some(Mode::Twop)).unwrap();
    turn(&e, &id);

    let after = names(&m.requests.lock().unwrap()[1]);
    assert!(
        after.contains(&"DbQuery".to_string()) && after.contains(&"DbSchema".to_string()),
        "the switch must reach the very next request, not a later cold one: {after:?}"
    );
}

#[test]
fn switching_between_modes_that_share_the_block_does_not_move_it() {
    // Anti-thrash: only a change that actually alters the set may pay for a rewrite. Build and
    // guarded advertise the same tools, so the second request must carry the same block.
    let (e, m, id) = engine(2);
    turn(&e, &id);
    e.set_config(&id, None, None, Some(Mode::Guarded)).unwrap();
    turn(&e, &id);
    let reqs = m.requests.lock().unwrap();
    let first = names(&reqs[0]);
    // The block has to be there before "it does not move" can mean anything: two empty blocks are
    // equal, so the equality below survives the tool block being deleted. Name what must be in it.
    assert!(first.contains(&"echo".to_string()), "the block both modes share must be there: {first:?}");
    assert!(!first.contains(&"DbQuery".to_string()), "and neither mode advertises the 2P tools: {first:?}");
    assert_eq!(first, names(&reqs[1]), "a mode change that changes nothing must not churn the block");
}

#[test]
fn leaving_2p_drops_the_tools_on_the_next_request_too() {
    let (e, m, id) = engine(2);
    e.set_config(&id, None, None, Some(Mode::Twop)).unwrap();
    turn(&e, &id);
    assert!(names(&m.requests.lock().unwrap()[0]).contains(&"DbQuery".to_string()));
    e.set_config(&id, None, None, Some(Mode::Build)).unwrap();
    turn(&e, &id);
    let after = names(&m.requests.lock().unwrap()[1]);
    assert!(!after.contains(&"DbQuery".to_string()), "leaving 2P must remove them at once: {after:?}");
}

/// The block depends on the session mode, so the engine has to hand the session's mode to the
/// runtime that builds it instead of filtering a mode-blind block afterwards. `DbTools` above cannot
/// tell the two apart (it advertises the database tools in every mode); this runtime records what it
/// was asked for, which is the wiring the block contents depend on.
#[test]
fn the_engine_asks_for_the_block_in_the_session_mode() {
    use std::sync::Mutex;
    struct Rec(Arc<Mutex<Vec<Mode>>>);
    impl ToolRuntime for Rec {
        fn specs(&self, mode: Mode) -> Vec<ToolSpec> {
            self.0.lock().unwrap().push(mode);
            FakeTools.specs(mode)
        }
        fn permission(&self, c: &ToolCall, x: &ToolContext) -> PermissionNeed { FakeTools.permission(c, x) }
        fn is_mutating(&self, c: &ToolCall) -> bool { FakeTools.is_mutating(c) }
        fn execute(&self, c: &ToolCall, x: &ToolContext, k: &Cancel) -> ToolOutput { FakeTools.execute(c, x, k) }
    }

    let seen: Arc<Mutex<Vec<Mode>>> = Arc::new(Mutex::new(vec![]));
    let m = Arc::new(ScriptedModel::new((0..2).map(|_| vec![ModelEvent::Text("ok".into())]).collect()));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(Rec(seen.clone())));
    cfg.system_prompt = Some("BASE".into());
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w", "mode": "build"})).unwrap()["sessionId"].as_str().unwrap().to_string();

    turn(&e, &id);
    e.set_config(&id, None, None, Some(Mode::Twop)).unwrap();
    turn(&e, &id);

    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen.first(), Some(&Mode::Build), "the first block is built for the session's own mode: {seen:?}");
    assert_eq!(seen.last(), Some(&Mode::Twop), "after the switch the block is built for twop: {seen:?}");
}
