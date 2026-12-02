use reev_services::bots_core::*;
use serde_json::json;

#[test]
fn commands() {
    use BotCommand::*;
    assert_eq!(parse_bot_command("hello"), Message("hello".into()));
    assert_eq!(parse_bot_command(" 0 "), SelectionCancel);
    assert_eq!(parse_bot_command("/HELP"), Help);
    assert_eq!(parse_bot_command("/帮助"), Help);
    assert_eq!(parse_bot_command("/history"), GroupHistory(None));
    assert_eq!(parse_bot_command("/history on"), GroupHistory(Some(true)));
    assert_eq!(parse_bot_command("/history off"), GroupHistory(Some(false)));
    assert!(matches!(parse_bot_command("/history maybe"), Unknown { .. }));
    assert_eq!(parse_bot_command("/model provider  zai "), ModelProviderSet("zai".into()));
    assert_eq!(parse_bot_command("/model model glm-5"), ModelSet("glm-5".into()));
    assert_eq!(parse_bot_command("/model glm-5"), ModelSet("glm-5".into()));
    assert_eq!(parse_bot_command("/model"), ModelList);
    assert_eq!(parse_bot_command("/project\tmy app"), WorkspaceSet("my app".into()));
    assert_eq!(parse_bot_command("/answer DONE"), ElicitationSubmit);
    assert_eq!(parse_bot_command("/answer 2"), ElicitationRespond("2".into()));
    assert_eq!(parse_bot_command("/approve r1 allow extra"), Approve { request_id: "r1".into(), option_id: "allow".into() });
    assert!(matches!(parse_bot_command("/approve r1"), Unknown { .. }));
    assert_eq!(parse_bot_command("/bind"), Unknown { name: "bind".into(), raw: "/bind".into() });
    assert_eq!(parse_bot_command("/nope x"), Unknown { name: "nope".into(), raw: "/nope x".into() });
    assert_eq!(parse_bot_command("/think high"), ThoughtLevelSet("high".into()));
}

#[test]
fn config_and_workspaces() {
    assert_eq!(credential_key("b1"), "bot:b1:credential");
    assert_eq!(normalize_reply_granularity("feishu", Some("summary_changes")), "streaming_card");
    assert_eq!(normalize_reply_granularity("telegram", Some("streaming_card")), "assistant_changes");
    let bot = normalize_bot_config(&json!({"id": "w", "provider": "weixin", "webhookUrl": "x", "allowedWorkspaces": [], "allowedCommands": {"cli": true, "model": false}, "currentOptions": {"modelSelection": {"providerId": ""}, "mode": "plan"}}));
    assert_eq!(bot["allowedWorkspaces"], json!(["*"]));
    assert!(bot.get("webhookUrl").is_none() && bot["allowedCommands"].get("cli").is_none());
    assert_eq!((bot["allowedCommands"]["model"].clone(), bot["currentOptions"].clone(), bot["replyMode"].clone()), (json!(false), json!({"mode": "plan"}), json!("assistant_changes")));
    assert!(!is_user_command_allowed(&bot, "model") && is_user_command_allowed(&bot, "stop") && is_user_command_allowed(&bot, "reconnect"));
    assert_eq!(normalize_allowed_workspaces(&[" a ".into(), "a".into(), "b".into()]), vec!["a", "b"]);
    assert_eq!(normalize_allowed_workspaces(&["a".into(), "*".into()]), vec!["*"]);
    let refs = vec![create_workspace_ref("/x/App", None), create_workspace_ref("/y/Lib", Some("id-lib"))];
    assert_eq!(workspace_label("C:\\p\\Q\\"), "Q");
    let allowed = vec!["id-lib".to_string()];
    assert_eq!(filter_allowed_workspaces(&refs, &allowed).len(), 1);
    assert_eq!(resolve_workspace_by_value(&refs, "1", &["*".into()]).unwrap()["label"], "App");
    assert_eq!(resolve_workspace_by_value(&refs, "LIB", &["*".into()]).unwrap()["id"], "id-lib");
    assert!(resolve_workspace_by_value(&refs, "2", &allowed).is_none());
    assert_eq!(normalize_configured_allowed_workspaces(&["/y/Lib".into()], &refs), vec!["id-lib"]);
    let cfg = json!({"bots": [{"id": "a", "provider": "telegram", "enabled": true, "providerUserId": "u1"}, {"id": "f", "provider": "feishu", "enabled": true}]});
    assert_eq!(find_authorized_bot(&cfg, &json!({"provider": "telegram", "providerUserId": "u1"})).unwrap()["id"], "a");
    assert!(find_authorized_bot(&cfg, &json!({"provider": "telegram", "providerUserId": "u2"})).is_none());
    assert_eq!(find_authorized_bot(&cfg, &json!({"provider": "feishu", "chatType": "group", "botId": "f"})).unwrap()["id"], "f");
    assert_eq!(find_callback_bot(&cfg, "feishu", &json!({})).unwrap()["id"], "f");
}

#[test]
fn messages_and_status() {
    use reev_services::{bots_messages::*, bots_status::*};
    assert!(MESSAGE_IDS.len() > 100);
    assert_eq!(format_bot_message("unknownCommand", &[("command", "x")]), "Unknown command: **/x**");
    assert_eq!(format_bot_message("remoteDisconnected", &[("workspacePath", "/w")]).contains("/w"), true);
    assert!(template("groupEnabled").unwrap().contains("im:message.group_msg"));
    assert_eq!(format_running_duration(90_061_000), "1d 1h 1m 1s");
    assert_eq!(format_running_duration(0), "0s");
    assert_eq!(format_running_duration(-5), "0s");
    let task = json!({"taskId": "t1", "title": "Fix", "status": "running", "createdAt": 100});
    assert_eq!(format_status_task_line(&task, "Task"), "Task: Fix (t1)");
    let snap = json!({"messages": [{"role": "user", "timestamp": 1000}, {"role": "assistant", "timestamp": 2000, "durationMs": 77, "parts": [{"type": "tool-call", "toolIndex": 0}, {"type": "content", "content": "  done \n  now "}], "tools": [{"title": "Bash", "status": "ok", "input": {"command": "ls  -la"}}]}]});
    assert_eq!(task_worked_duration_ms(&snap, &task, 5000), Some(3000));
    assert_eq!(task_worked_duration_ms(&snap, &json!({"status": "completed"}), 5000), Some(77));
    assert_eq!(latest_task_progress(&snap).as_deref(), Some("done now"));
    let snap2 = json!({"messages": [{"role": "assistant", "parts": [{"type": "tool-call", "toolIndex": 0}], "tools": [{"title": "Bash", "status": "ok", "input": {"command": "ls  -la"}}]}, {"role": "user", "content": "hi"}]});
    assert_eq!(latest_task_progress(&snap2).as_deref(), Some("Bash [ok]: ls -la"));
    assert_eq!(truncate_live_progress("abcdef", 3), "def");
    let long = "x".repeat(300);
    let s3 = json!({"messages": [{"role": "assistant", "content": long}]});
    assert_eq!(latest_task_progress(&s3).unwrap().len(), 180);
    assert_eq!(stream_tool_progress(&json!({"kind": "execute", "status": "pending", "content": {"path": "a/b"}})).as_deref(), Some("execute [pending]: a/b"));
}
