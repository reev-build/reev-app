use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn run(e: &Engine, id: &str, text: &str) {
    e.handle("session/send", json!({"sessionId": id, "text": text})).unwrap();
    assert!(e.wait_idle(id, Duration::from_secs(5)));
}
fn types(e: &Engine, id: &str) -> Vec<Value> {
    let v = e.handle("session/events", json!({"sessionId": id})).unwrap();
    v.as_array().cloned().or_else(|| v["events"].as_array().cloned()).unwrap()
}

#[test]
fn instructions_change_banner_and_skills_announcement_are_per_turn() {
    let hash = Arc::new(Mutex::new("h1".to_string()));
    let skills = Arc::new(Mutex::new(vec!["a".to_string()]));
    let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("1".into())], vec![ModelEvent::Text("2".into())], vec![ModelEvent::Text("3".into())]]));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools));
    let h2 = hash.clone();
    cfg.instructions_hash = Some(Arc::new(move |_| h2.lock().unwrap().clone()));
    let s2 = skills.clone();
    cfg.skills_live = Some(Arc::new(move |_| s2.lock().unwrap().clone()));
    let e = Engine::new(cfg);
    e.handle("session/create", json!({"cwd": "/w", "sessionId": "p1"})).unwrap();
    run(&e, "p1", "one"); // baseline only
    assert!(types(&e, "p1").iter().all(|x| x["type"] != "instructions.changed" && x["type"] != "skills.live"));
    *hash.lock().unwrap() = "h2".into();
    *skills.lock().unwrap() = vec!["a".into(), "b".into()];
    run(&e, "p1", "two");
    let ev = types(&e, "p1");
    let ic = ev.iter().filter(|x| x["type"] == "instructions.changed").count();
    assert_eq!(ic, 1);
    let sl = ev.iter().find(|x| x["type"] == "skills.live").unwrap();
    assert_eq!(sl["data"]["added"], json!(["b"]));
    run(&e, "p1", "three"); // unchanged: no repeat
    let ev = types(&e, "p1");
    assert_eq!(ev.iter().filter(|x| x["type"] == "instructions.changed").count(), 1);
    assert_eq!(ev.iter().filter(|x| x["type"] == "skills.live").count(), 1);
}

#[test]
fn workspace_hooks_come_only_from_the_trust_provider() {
    let dir = std::env::temp_dir().join(format!("hk-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mark = dir.join("ran");
    let hook = json!({"event": "UserPromptSubmit", "command": format!("touch {}", mark.display())});
    let r = CommandHookRunner::new(vec![]);
    let ev = HookEvent::UserPromptSubmit { prompt: "x".into() };
    let cwd = dir.to_string_lossy().to_string();
    r.run(&ev, Mode::Build, false, "s", &cwd);
    assert!(!mark.exists(), "no provider: nothing runs");
    let h = hook.clone();
    let allow = Arc::new(Mutex::new(false));
    let a2 = allow.clone();
    let r = CommandHookRunner::new(vec![]).with_workspace_hooks(Arc::new(move |_| if *a2.lock().unwrap() { vec![h.clone()] } else { vec![] }));
    r.run(&ev, Mode::Build, false, "s", &cwd);
    assert!(!mark.exists(), "untrusted: provider returns nothing");
    *allow.lock().unwrap() = true;
    r.run(&ev, Mode::Build, false, "s", &cwd);
    assert!(mark.exists(), "trusted hook runs");
    let _ = std::fs::remove_dir_all(&dir);
}
