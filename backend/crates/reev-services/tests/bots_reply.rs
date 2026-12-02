use reev_services::bots_reply::*;
use serde_json::{json, Map, Value};

#[test]
fn summaries_and_tool_lines() {
    let sm = compact_tool_call_summary(Some("  Edit  file "), "edit", &json!({"path": "a.rs", "old_string": "a\nb\n", "new_string": "x"}), &Value::Null, &Value::Null);
    assert_eq!((sm.primary.as_str(), sm.secondary.as_deref(), sm.change_stat), ("Edit file", Some("a.rs"), Some((1, 2))));
    assert_eq!(compact_tool_call_summary(None, "bash", &json!("  ls   -la "), &Value::Null, &Value::Null).secondary.as_deref(), Some("ls -la"));
    assert!(compact_tool_call_summary(None, "bash", &json!({"old_string": "a", "new_string": "b"}), &Value::Null, &Value::Null).change_stat.is_none());
    let tc = ToolCallState { tool_id: "1".into(), title: Some("Edit".into()), kind: Some("edit".into()), input: json!({"file_path": "/ws/src/a.rs", "old_string": "a", "new_string": "b\nc"}), status: Some("completed".into()), ..Default::default() };
    let o = FormatOptions { workspace_path: Some("/WS/".into()), locale: None };
    assert_eq!(format_tool_call_summary_line(&tc, &o), "- Completed · Edit · `src/a.rs` · 🟢 `+2` 🔴 `-1`");
    let failed = ToolCallState { tool_id: "2".into(), title: Some("Bash".into()), status: Some("failed".into()), error: Some("boom  \n bad".into()), ..Default::default() };
    assert_eq!(format_tool_call_reply(&failed, &o), "Tool calls:\n- Failed: boom bad · Bash");
    assert!(is_tool_call_reply_terminal(Some("stopped")) && !is_tool_call_reply_terminal(Some("in_progress")));
    assert_eq!(inline_code("a`b\\c"), "`a\\`b\\\\c`");
    assert_eq!(to_workspace_relative_path("C:\\Proj\\x\\y.rs", Some("c:/proj")), "x/y.rs");
    assert_eq!(to_workspace_relative_path("/ws", Some("/ws/")), ".");
}

#[test]
fn stream_updates_and_splitting() {
    let mut t = ToolCalls::default();
    t.update(&json!({"type": "tool_call", "toolId": "a", "title": "Bash", "kind": "execute", "input": {"command": "ls"}}));
    t.update(&json!({"type": "tool_call_update", "toolId": "a", "status": "completed", "content": {"x": 1}}));
    t.update(&json!({"type": "tool_call_update", "toolId": "b", "status": "failed", "error": "e"}));
    t.update(&json!({"type": "other"}));
    assert_eq!(t.0.len(), 2);
    assert_eq!((t.0[0].title.as_deref(), t.0[0].status.as_deref(), t.0[0].input.clone()), (Some("Bash"), Some("completed"), json!({"command": "ls"})));
    assert_eq!(t.0[1].tool_id, "b");
    let long = format!("{} {}", "a".repeat(3000), "b".repeat(3000));
    let chunks = split_long_reply_text(&long);
    assert_eq!(chunks.len(), 2);
    assert_eq!((chunks[0].len(), chunks[1].len()), (3000, 3000));
    let solid = "z".repeat(8000);
    assert_eq!(split_long_reply_text(&solid).iter().map(String::len).collect::<Vec<_>>(), vec![3500, 3500, 1000]);
    assert_eq!(extract_assistant_response_messages("a\r\nb", false), (vec![], "a\nb".to_string()));
    assert_eq!(extract_assistant_response_messages("hi", true), (vec!["hi".to_string()], String::new()));
    let blocks = vec![BotReplyBlock::Content("hello".into()), BotReplyBlock::ChangeSummary(json!({"fileCount": 0, "files": []}))];
    assert_eq!(format_assistant_reply_blocks(&blocks, &FormatOptions::default()), vec!["hello"]);
}

#[test]
fn permission_previews() {
    let cmd = json!({"title": "Run", "kind": "execute", "raw": {"rawInput": {"command": "git", "args": ["push", "-f"]}, "cwd": "/x"}});
    let p = permission_request_preview(&cmd);
    assert_eq!((p.scope, p.command.as_deref()), ("command", Some("git push -f")));
    assert_eq!(format_permission_request_summary(&cmd, &FormatOptions::default()), "Permission required:\nRun\n`git push -f`");
    let edit = json!({"title": "Edit /ws/a.rs", "kind": "edit", "raw": {"input": {"file_path": "/ws/a.rs", "cwd": "/ws"}, "changes": {"/ws/a.rs": {"type": "add"}}}});
    let p = permission_request_preview(&edit);
    assert_eq!((p.scope, p.file_paths.clone(), p.file_change.map(|c| c.ty)), ("file", vec!["/ws/a.rs".to_string()], Some("add".to_string())));
    let o = FormatOptions { workspace_path: Some("/ws".into()), locale: None };
    assert_eq!(format_permission_request_summary(&edit, &o), "Permission required:\nWriting /ws/a.rs\n`a.rs`");
    let generic = json!({"kind": "net", "raw": {}});
    assert_eq!(format_permission_request_summary(&generic, &o), "Permission required:\nnet");
    assert_eq!(format_change_summary(&json!({"fileCount": 1, "added": 2, "removed": 0, "files": [{"path": "a", "added": 2, "removed": 0}]}), Some("en-US")), "Change summary: 1 files, 🟢 `+2`\n- `a` (🟢 `+2`)");
    assert!(format_change_summary(&json!({"fileCount": 1, "added": 1, "removed": 0, "files": [{"path": "a", "added": 1, "removed": 0}]}), None).contains("1 个文件"));
}

fn mention(id: &str, name: &str, target: &str) -> Value { json!({"type": "channelMention", "refId": id, "name": name, "channel": "feishu", "targetId": target, "idType": "open_id", "entityType": "user"}) }

#[test]
fn mention_names() {
    let mut members = Map::new();
    members.insert("ou_alice1".into(), json!("Alice Wang"));
    members.insert("ou_alice2".into(), json!("Alice Li"));
    members.insert("ou_bob".into(), json!("Bob"));
    let trusted = vec![mention("r1", "Carol", "ou_carol")];
    let parts = vec![json!({"type": "text", "text": "hi "}), json!({"type": "mentionName", "name": "bob"}), json!({"type": "mention", "refId": "r1"})];
    let r = resolve_channel_mention_names(&parts, &trusted, Some(&members), "chat1", "feishu", &[]).unwrap().unwrap();
    assert_eq!(channel_content_text(&r), "hi @Bob@Carol");
    assert!(r[1]["refId"].as_str().unwrap().starts_with("name:") && r[1]["refId"].as_str().unwrap().len() == 69);
    // ambiguous -> clarification with candidates sorted by target id
    let amb = resolve_channel_mention_names(&[json!({"type": "mentionName", "name": "alice"})], &[], Some(&members), "chat1", "feishu", &[]).unwrap().unwrap_err();
    assert_eq!(amb["unresolved"][0]["reason"], "ambiguous");
    assert_eq!(amb["unresolved"][0]["candidates"][0]["label"], "Alice Wang (user, …alice1)");
    // choosing a ref resolves; stale ref reports selection_expired
    let rf = amb["unresolved"][0]["candidates"][1]["ref"].as_str().unwrap().to_string();
    let ok = resolve_channel_mention_names(&[json!({"type": "mentionName", "name": "alice", "candidateRef": rf})], &[], Some(&members), "chat1", "feishu", &[]).unwrap().unwrap();
    assert_eq!(ok[0]["name"], "Alice Li");
    let stale = resolve_channel_mention_names(&[json!({"type": "mentionName", "name": "alice", "candidateRef": "name:dead"})], &[], Some(&members), "chat1", "feishu", &[]).unwrap().unwrap_err();
    assert_eq!(stale["unresolved"][0]["reason"], "selection_expired");
    // refs are scoped: a different chat yields different refs
    let other = resolve_channel_mention_names(&[json!({"type": "mentionName", "name": "bob"})], &[], Some(&members), "chat2", "feishu", &[]).unwrap().unwrap();
    assert_ne!(other[0]["refId"], r[1]["refId"]);
    // directory failure: never a unique match, even with trusted nodes; all failures collected
    let un = resolve_channel_mention_names(&[json!({"type": "mentionName", "name": "carol"}), json!({"type": "mentionName", "name": "x"})], &trusted, None, "chat1", "feishu", &[]).unwrap().unwrap_err();
    assert_eq!(un["unresolved"].as_array().unwrap().len(), 2);
    assert_eq!(un["unresolved"][0]["reason"], "unavailable");
    let nf = resolve_channel_mention_names(&[json!({"type": "mentionName", "name": "zed"})], &[], Some(&members), "c", "feishu", &[]).unwrap().unwrap_err();
    assert_eq!(nf["unresolved"][0]["reason"], "not_found");
    // unknown / conflicting refs are hard errors
    assert!(resolve_channel_mention_names(&[json!({"type": "mention", "refId": "nope"})], &trusted, Some(&members), "c", "feishu", &[]).is_err());
    let conflict = vec![mention("r", "A", "ou_a"), mention("r", "B", "ou_b")];
    assert!(resolve_channel_mention_names(&[json!({"type": "mention", "refId": "r"})], &conflict, Some(&members), "c", "feishu", &[]).is_err());
}
