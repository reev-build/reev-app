use reev_agent_core::testing::*;
use reev_agent_core::text::normalize_user_input as n;
use reev_agent_core::*;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

#[test]
fn digits_become_ascii_only_where_they_must_be_exact() {
    assert_eq!(n("افتح src/main٢.rs"), "افتح src/main2.rs");
    assert_eq!(n("شغل `cargo test -p core٣`"), "شغل `cargo test -p core3`");
    assert_eq!(n("```\nsleep ١٠\n```\nتمام"), "```\nsleep 10\n```\nتمام");
    assert_eq!(n("الصفحة ٣ من ١٠"), "الصفحة ٣ من ١٠", "prose digits stay as typed");
    assert_eq!(n("ملف --port ٨٠٨٠"), "ملف --port ٨٠٨٠", "a bare number next to a flag is still prose; only the flag token is technical");
    assert_eq!(n("run v٢_final"), "run v2_final");
}

#[test]
fn tatweel_and_presentation_forms_fold_in_arabic_prose_only() {
    assert_eq!(n("مــرحـــبا"), "مرحبا");
    assert_eq!(n("\u{FEE3}\u{FEAE}\u{FEA3}\u{FE92}\u{FE8E}"), "مرحبا", "presentation forms to base letters");
    // no Arabic: untouched (superscripts, ligatures stay)
    assert_eq!(n("x² ﬁle"), "x² ﬁle");
    // code keeps everything but digits
    assert_eq!(n("`مــ`"), "`مــ`");
    assert_eq!(n(""), "");
}

#[test]
fn the_model_sees_normalized_text_while_the_store_keeps_the_original() {
    let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("ok".into())]]));
    let mut c = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools));
    c.normalize_user_input = true;
    let e = Engine::new(c);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let typed = "مــرحبا افتح a/b٣.rs";
    e.handle("session/send", json!({"sessionId": id, "text": typed})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(m.requests.lock().unwrap()[0].messages[0].text(), "مرحبا افتح a/b3.rs");
    let stored = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    assert!(stored.to_string().contains(typed), "original kept for the UI");
}

#[test]
fn reply_rule_is_frozen_into_the_system_prompt_and_compaction_uses_the_same_prefix() {
    let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("a1".into())], vec![ModelEvent::Text("a2".into())], vec![ModelEvent::Text("sum".into())]]));
    let mut c = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools));
    c.system_prompt = Some("base".into());
    c.reply_language_rule = true;
    c.project_instructions = Some(Arc::new(|_cwd: &str| "PROJECT RULES".to_string()));
    let e = Engine::new(c);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    for t in ["u1", "u2"] {
        e.handle("session/send", json!({"sessionId": id, "text": t})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(5)));
    }
    e.handle("session/compact", json!({"sessionId": id})).unwrap();
    let r = m.requests.lock().unwrap();
    let sys: Vec<&str> = r.iter().map(|q| q.system.as_deref().unwrap()).collect();
    assert!(sys[0].starts_with("base") && sys[0].contains("PROJECT RULES") && sys[0].contains("left to right"), "{}", sys[0]);
    assert!(sys.iter().all(|s| *s == sys[0]), "turn and compaction requests share one system prefix");
}
