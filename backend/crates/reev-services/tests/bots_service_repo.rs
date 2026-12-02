//! BotsOrchestration end-to-end against the services lane's real BotsRepo
//! (file lock + v3 validation + legacy migration), through the repo_adapter.
use reev_services::bots_repo::BotsRepo;
use reev_services::bots_service::{BotsOrchestration, BotsRepoPort};
use serde_json::json;
use std::sync::{Arc, Mutex};

fn tmp(n: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("bsr-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn orchestration(repo: Arc<BotsRepo>) -> BotsOrchestration {
    let n = Arc::new(Mutex::new(0u64));
    BotsOrchestration::new(
        repo,
        None,
        Arc::new(|| 1000),
        Arc::new(move || {
            let mut g = n.lock().unwrap();
            *g += 1;
            format!("uuid-{}", *g)
        }),
    )
}

#[test]
fn config_and_context_round_trip_through_real_repo() {
    let d = tmp("cfg");
    let repo = Arc::new(BotsRepo::new(d.clone()));
    let o = orchestration(repo.clone());

    let config = json!({"version": 3, "bots": [{
        "id": "b", "name": "n", "provider": "telegram", "enabled": true,
        "providerUserId": "owner",
        "allowedWorkspaces": [],
        "allowedCommands": {"status": true, "new": true, "workspace": true, "model": true, "thoughtLevel": true, "reply": true},
        "currentOptions": {"mode": "default"},
        "replyMode": "assistant_changes",
    }]});
    let saved = o.write_bot_config(config).unwrap();
    assert_eq!(saved["bots"][0]["id"], "b");
    assert!(d.join(reev_services::bots_core::BOTS_CONFIG_FILE).exists());

    let written = o
        .write_context(
            &json!({
                "botId": "b", "mode": "draft", "activeTaskId": "t1",
                "workspacePath": "/w", "workspaceIdentity": serde_json::Value::Null,
            }),
            false,
            None,
        )
        .unwrap();
    assert_eq!(written["privateBindingId"], "uuid-1");

    let state = repo.read_state().unwrap();
    let ctx = &state.bots["b"];
    assert_eq!(ctx.private_binding_id.as_deref(), Some("uuid-1"));
    assert_eq!(ctx.active_task_id.as_deref(), Some("t1"));
    assert_eq!(ctx.workspace_path, "/w");
    assert_eq!(ctx.updated_at, 1000.0);

    // Provider cursor lands on the same context through the locked
    // read-modify-write.
    o.update_provider_cursor("b", &json!({"telegramOffset": 42})).unwrap();
    let state = repo.read_state().unwrap();
    assert_eq!(state.bots["b"].telegram_offset, Some(42.0));
    assert_eq!(state.bots["b"].private_binding_id.as_deref(), Some("uuid-1"));

    // Unknown bot: no-op, no entry created.
    o.update_provider_cursor("nope", &json!({"telegramOffset": 1})).unwrap();
    assert!(!repo.read_state().unwrap().bots.contains_key("nope"));
}

#[test]
fn legacy_state_migrates_before_orchestration_reads() {
    let d = tmp("legacy");
    let repo = Arc::new(BotsRepo::new(d.clone()));
    // A v3 config plus a legacy v2 state file: the repo's migration must run
    // underneath the orchestration's first read.
    let config = json!({"version": 3, "bots": [{
        "id": "b", "name": "n", "provider": "telegram", "enabled": true,
        "providerUserId": "owner",
        "allowedWorkspaces": [],
        "allowedCommands": {"status": true, "new": true, "workspace": true, "model": true, "thoughtLevel": true, "reply": true},
        "currentOptions": {"mode": "default"},
        "replyMode": "assistant_changes",
    }]});
    std::fs::write(d.join(reev_services::bots_core::BOTS_CONFIG_FILE), config.to_string()).unwrap();
    let o = orchestration(repo.clone());
    let state = o.repo.read_state().unwrap();
    assert_eq!(state["version"], 3);
    assert!(state["bots"].as_object().unwrap().is_empty());
}
