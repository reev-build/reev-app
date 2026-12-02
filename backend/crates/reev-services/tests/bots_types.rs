use reev_services::bots_types::*;
use serde_json::json;

fn cfg() -> serde_json::Value {
    json!({"version": 3, "bots": [{"id": "b1", "name": "n", "provider": "telegram", "enabled": true, "allowedWorkspaces": ["*"],
      "allowedCommands": {"status": true, "new": true, "workspace": true, "model": true, "thoughtLevel": true, "reply": true, "cli": true},
      "currentOptions": {"cli": "claude", "mode": "plan", "modelSelection": {"providerId": "zai", "modelId": "glm-5", "options": {"reasoningLevel": "high"}}},
      "replyMode": "assistant_changes", "webhookUrl": "https://x.example/hook"}]})
}

#[test]
fn config_strict_and_legacy() {
    let f = parse_config_file(&cfg().to_string()).unwrap();
    let out = serde_json::to_value(&f).unwrap();
    assert!(out["bots"][0]["allowedCommands"].get("cli").is_none() && out["bots"][0]["currentOptions"].get("cli").is_none(), "legacy cli never written back");
    for (path, val) in [("/bots/0/extra", json!(1)), ("/version", json!(2)), ("/bots/0/provider", json!("slack")), ("/bots/0/id", json!("")), ("/bots/0/webhookUrl", json!("nope")), ("/bots/0/replyMode", json!("x")), ("/bots/0/currentOptions/cli", json!("gpt")), ("/bots/0/currentOptions/mode", json!("")), ("/bots/0/currentOptions/modelSelection/modelId", json!("  "))] {
        let mut c = cfg();
        if path == "/bots/0/extra" { c["bots"][0]["extra"] = val; } else { *c.pointer_mut(path).unwrap() = val; }
        assert!(parse_config_file(&c.to_string()).is_err(), "{path}");
    }
}

fn state(inner: serde_json::Value) -> String {
    let mut b = json!({"botId": "b1", "workspacePath": "/w", "mode": "draft", "activeTaskId": null, "updatedAt": 5, "draftOptions": {"provider": "codex", "mode": "plan"}});
    for (k, v) in inner.as_object().unwrap() { b[k] = v.clone(); }
    json!({"version": 3, "bots": {"b1": b}}).to_string()
}

#[test]
fn state_file() {
    let f = parse_state_file(&state(json!({}))).unwrap();
    let b = &f.bots["b1"];
    assert_eq!(b.draft_options.as_ref().unwrap().provider, "glm", "legacy provider normalized");
    assert!(b.project_id.is_none());
    let f = parse_state_file(&state(json!({"projectId": null}))).unwrap();
    assert_eq!(f.bots["b1"].project_id, Some(None));
    assert!(serde_json::to_string(&f).unwrap().contains(r#""projectId":null"#), "explicit null survives a round trip");
    assert!(parse_state_file(&state(json!({"mode": "x"}))).is_err());
    assert!(parse_state_file(&state(json!({"additionalDirectories": [""]}))).is_err());
    assert!(parse_state_file(&state(json!({"pendingElicitation": {"taskId": "t", "requestId": "r", "runId": "u", "currentQuestionIndex": -1, "questions": [], "answers": {}}}))).is_err());
    assert!(parse_state_file(&state(json!({"pendingElicitation": {"taskId": "t", "requestId": "r", "runId": "u", "currentQuestionIndex": 0, "questions": [{"question": "q", "header": "h", "options": [{"value": "a", "label": "A"}]}], "answers": {"0": ["a"]}, "origin": {"kind": "subagent", "agentId": "a", "agentType": "t", "childSessionId": "c", "parentSessionId": "p"}}}))).is_ok());
    let g = json!({"chatId": "c1", "name": "g", "ownerId": "o", "enabled": true, "taskIds": ["t"], "currentOptions": {}, "autoReplyGuard": {"consecutive": 6, "messageIds": []}});
    assert!(parse_state_file(&state(json!({"group": g}))).is_err());
    let g = json!({"chatId": "c1", "name": "g", "ownerId": "o", "enabled": true, "taskIds": ["t"], "currentOptions": {}, "autoReplyGuard": {"consecutive": 5, "messageIds": []}, "deliveries": {"d": {"id": "d", "taskId": "t", "text": "x", "status": "sent", "updatedAt": 1, "channelReplyRequestHash": "a".repeat(64)}}});
    assert!(parse_state_file(&state(json!({"group": g}))).is_ok());
}

fn src() -> serde_json::Value {
    json!({"botId": "b", "provider": "feishu", "chatId": "c", "threadId": "th", "senderId": "s", "senderName": "S", "messageId": "m2",
      "messages": [{"messageId": "m1", "senderId": "s", "senderName": "S", "text": "a", "attachmentIndexes": []}, {"messageId": "m2", "senderId": "s", "senderName": "S", "text": "b", "attachmentIndexes": [0]}],
      "topicHistory": {"checkpoint": "m2", "hasGap": false, "messageCount": 2, "resourceMessages": [{"messageId": "m1", "count": 1}]}})
}

#[test]
fn input_source_refinements() {
    assert!(parse_group_input_source(&src()).is_ok());
    let mut s = src(); s["messages"][1]["messageId"] = json!("m1"); assert!(parse_group_input_source(&s).unwrap_err().contains("boundary"));
    let mut s = src(); s["messages"][0]["messageId"] = json!("m2"); assert!(parse_group_input_source(&s).is_err(), "duplicate ids");
    let mut s = src(); s.as_object_mut().unwrap().remove("threadId"); assert!(parse_group_input_source(&s).is_err());
    let mut s = src(); s["topicHistory"]["checkpoint"] = json!("m1"); assert!(parse_group_input_source(&s).unwrap_err().contains("history"));
    let mut s = src(); s["topicContext"] = json!({"messages": [{"id": "x", "chatId": "other", "threadId": "th", "senderId": "s", "senderType": "user", "text": "t", "createdAt": 1, "kind": "text"}], "checkpoint": "m2", "hasGap": false});
    assert!(parse_group_input_source(&s).unwrap_err().contains("context"));
    let mut s = src(); s["provider"] = json!("telegram"); assert!(parse_group_input_source(&s).is_err());
    let mut s = src(); s["contentParts"] = json!([{"type": "channelMention", "refId": "r", "name": "n", "channel": "lark", "targetId": "ou_abc-1", "idType": "open_id", "entityType": "user"}, {"type": "text", "text": "hi"}]);
    assert!(parse_group_input_source(&s).is_ok());
    s["contentParts"][0]["targetId"] = json!("bad"); assert!(parse_group_input_source(&s).is_err());
    let mut s = src(); s["extra"] = json!(1); assert!(parse_group_input_source(&s).is_err());
}

#[test]
fn delivery_and_wire() {
    assert!(parse_group_delivery(&json!({"id": "d", "taskId": "t", "text": "", "status": "pending", "updatedAt": 1})).is_ok());
    assert!(parse_group_delivery(&json!({"id": "d", "taskId": "t", "text": "", "status": "bogus", "updatedAt": 1})).is_err());
    assert!(parse_group_delivery(&json!({"id": "d", "taskId": "t", "text": "", "status": "sent", "updatedAt": 1, "channelReplyRequestHash": "ABC"})).is_err());
    let m: BotInboundMessage = serde_json::from_value(json!({"botId": "b", "text": "hi", "actor": {"provider": "feishu", "botId": "b", "providerUserId": "u", "chatType": "group", "conversationThreadId": null}})).unwrap();
    assert_eq!(m.actor.conversation_thread_id, Some(None));
    let card: BotGroupCard = serde_json::from_value(json!({"chatId": "c", "taskId": null, "authorizationId": "a", "conversationThreadId": null})).unwrap();
    assert!(card.validate().is_ok());
}
