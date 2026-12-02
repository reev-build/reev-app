use reev_services::bots_core::*;
use reev_services::bots_repo::*;
use reev_services::bots_types::*;
use serde_json::json;
use std::sync::Arc;

fn tmp(n: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("br-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn model_identity_helpers() {
    assert_eq!(migrate_legacy_model_provider_id("builtin:zai-coding-plan").as_deref(), Some("account:zai-individual-coding-plan"));
    assert_eq!(migrate_legacy_model_provider_id("builtin:zai").as_deref(), Some("zai-api"));
    assert_eq!(migrate_legacy_model_provider_id("builtin:other"), None);
    assert_eq!(migrate_legacy_model_provider_id("custom-x").as_deref(), Some("custom-x"));
    assert_eq!(migrate_legacy_official_glm_model_id("builtin:zai", "glm-5.1"), "GLM-5.1");
    assert_eq!(migrate_legacy_official_glm_model_id("my-provider", "glm-5.1"), "glm-5.1");
    let enc = encode_custom_model_value("p:1", Some("m/x y"));
    assert_eq!(enc, "custom:p%3A1:m%2Fx%20y");
    assert_eq!(decode_custom_model_value(&enc), Some(("p:1".into(), Some("m/x y".into()))));
    assert_eq!(decode_custom_model_value("custom:builtin:zai:glm:5"), Some(("builtin:zai".into(), Some("glm:5".into()))));
    assert_eq!(decode_custom_model_value("custom:abc"), Some(("abc".into(), None)));
    assert_eq!(decode_custom_model_value("plain"), None);
}

#[test]
fn legacy_config_import_and_v3_authority() {
    let d = tmp("cfg");
    let legacy = json!({"version": 2, "bots": [{"id": "b", "name": "n", "provider": "telegram", "enabled": true, "allowedWorkspaces": [], "allowedCommands": {"status": true, "new": true, "workspace": true, "model": true, "thoughtLevel": true, "reply": true},
        "currentOptions": {"model": "builtin:zai-coding-plan/glm-5", "thoughtLevel": " high ", "mode": "plan"}, "replyMode": "assistant_changes"}]});
    std::fs::write(d.join(BOTS_LEGACY_CONFIG_FILE), legacy.to_string()).unwrap();
    let repo = BotsRepo::new(d.clone());
    let cfg = repo.read_config().unwrap();
    let sel = cfg.bots[0].current_options.model_selection.clone().unwrap();
    assert_eq!((sel.provider_id.as_str(), sel.model_id.as_str(), sel.options.unwrap().reasoning_level.as_deref().map(String::from)), ("account:zai-individual-coding-plan", "GLM-5", Some("high".into())));
    assert!(d.join(BOTS_CONFIG_FILE).exists(), "migration pinned to v3");
    // once v3 exists a corrupt file errors instead of resurrecting legacy
    std::fs::write(d.join(BOTS_CONFIG_FILE), "{ not json").unwrap();
    assert!(repo.read_config().is_err());
    // an invalid config is refused on write and leaves the file alone
    let before = std::fs::read_to_string(d.join(BOTS_CONFIG_FILE)).unwrap();
    let mut bad = cfg.clone(); bad.bots[0].reply_mode = "nope".into();
    assert!(repo.write_config(&bad).is_err());
    assert_eq!(std::fs::read_to_string(d.join(BOTS_CONFIG_FILE)).unwrap(), before);
    assert!(repo.write_config(&cfg).is_ok() && repo.read_config().unwrap() == cfg);
    // unreadable model identity is dropped, not written as garbage
    let legacy2 = json!({"version": 2, "bots": [{"id": "b", "name": "n", "provider": "telegram", "enabled": true, "allowedWorkspaces": [], "allowedCommands": {"status": true, "new": true, "workspace": true, "model": true, "thoughtLevel": true, "reply": true}, "currentOptions": {"model": "builtin:mystery/x"}, "replyMode": "assistant_changes"}]});
    let v = import_legacy_bot_config(&legacy2);
    assert!(v["bots"][0]["currentOptions"].get("modelSelection").is_none());
}

#[test]
fn state_migration_and_locked_update() {
    let d = tmp("st");
    let v2 = json!({"version": 2, "bots": {"b1": {"botId": "b1", "workspacePath": "/w", "mode": "draft", "activeTaskId": null, "updatedAt": 1, "draftOptions": {"provider": "claude", "model": "custom:zai-api:glm-5", "mode": "plan"}}}});
    std::fs::write(d.join(BOTS_V2_STATE_FILE), v2.to_string()).unwrap();
    let repo = Arc::new(BotsRepo::new(d.clone()));
    let st = repo.read_state().unwrap();
    let dr = st.bots["b1"].draft_options.clone().unwrap();
    assert_eq!((dr.provider.as_str(), dr.mode.as_deref()), ("glm", Some("plan")));
    let ms = dr.model_selection.unwrap();
    assert_eq!((ms.provider_id.as_str(), ms.model_id.as_str()), ("zai-api", "glm-5"));
    assert!(d.join(BOTS_STATE_FILE).exists());
    // concurrent read-modify-write never loses an update
    let mut hs = vec![];
    for i in 0..8 {
        let r = repo.clone();
        hs.push(std::thread::spawn(move || {
            r.update_context(&format!("bot{i}"), |_| Some(serde_json::from_value(json!({"botId": format!("bot{i}"), "workspacePath": "/w", "mode": "task", "activeTaskId": "t", "updatedAt": i})).unwrap())).unwrap();
        }));
    }
    for h in hs { h.join().unwrap(); }
    assert_eq!(repo.read_state().unwrap().bots.len(), 9);
    // returning None deletes; an invalid result is rejected and nothing is written
    assert!(repo.update_context("bot0", |_| None).unwrap().is_none());
    assert!(repo.update_context("bad", |_| Some(serde_json::from_value(json!({"botId": "bad", "workspacePath": "", "mode": "task", "activeTaskId": null, "updatedAt": 1})).unwrap())).is_err());
    assert_eq!(repo.read_state().unwrap().bots.len(), 8);
}

#[test]
fn keys_and_ownership() {
    let mk = |t: &str, chat: Option<&str>, th: Option<&str>, conv: Option<Option<&str>>| BotActor { mentioned_bot: None, provider: "feishu".into(), bot_id: "b".into(), provider_user_id: "u".into(), display_name: None, chat_type: t.into(), chat_id: chat.map(String::from), thread_id: th.map(String::from), conversation_thread_id: conv.map(|c| c.map(String::from)), root_message_id: None, topic_title: None, topic_url: None, provider_message_id: None, provider_context_token: None };
    assert_eq!(conversation_key(&mk("private", None, None, None)).unwrap(), "b");
    assert_eq!(conversation_key(&mk("group", Some(" c "), None, None)).unwrap(), r#"["b","c"]"#);
    assert_eq!(conversation_key(&mk("group", Some("c"), Some("t"), None)).unwrap(), r#"["b","c","t"]"#);
    assert_eq!(conversation_key(&mk("group", Some("c"), Some("t"), Some(None))).unwrap(), r#"["b","c"]"#, "explicit null = group default task");
    assert_eq!(conversation_key(&mk("group", Some("c"), Some("t"), Some(Some("x")))).unwrap(), r#"["b","c","x"]"#);
    assert!(conversation_key(&mk("group", None, None, None)).is_err());
    assert!(is_group_owner_command("model") && !is_group_owner_command("status"));
    assert!(can_answer_group_question("o", "o", None, true) && can_answer_group_question("i", "o", Some("i"), false) && !can_answer_group_question("i", "o", Some("i"), true));
    assert_eq!(resolve_task_model(Some("default")), None);
    assert_eq!(native_model_provider_id("glm"), "native:glm");
    assert_eq!(BOT_MENU_COMMAND_ORDER[0], "help");
}
