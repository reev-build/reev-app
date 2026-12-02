use reev_services::bots_feishu_provider::*;
use reev_services::bots_providers::{BotStreamingReplyCardBlock, BotStreamingReplyCardState};
use reev_services::bots_types::{BotAllowedCommands, BotConfig, BotCurrentOptions, BotOutboundMessage};
use serde_json::{json, Value};

fn outbound(text: &str) -> BotOutboundMessage {
    BotOutboundMessage {
        trace: None, content_parts: None, group_card: None, thread_id: None, conversation_thread_id: None,
        root_message_id: None, bot_id: "b1".into(), provider: "feishu".into(), provider_user_id: "ou_x".into(),
        text: text.into(), locale: None, selection: None, elicitation: None, provider_context_token: None,
        callback_toast_only: None, administrator_attention: None, reply_to_message_id: None,
        mentioned_user_ids: None, delivery_id: None, group_task_id: None, group_source_command_id: None,
    }
}

fn bot() -> BotConfig {
    BotConfig {
        id: "b1".into(), name: "fs".into(), provider: "feishu".into(), enabled: true,
        credential_ref: None, webhook_secret_ref: None, webhook_url: None, webhook_auth_header_name: None,
        feishu_app_id: None, provider_user_id: None, display_name: None, allowed_workspaces: vec![],
        allowed_commands: BotAllowedCommands {
            status: true, new: true, workspace: true, model: true, mode: None,
            thought_level: true, sandbox_mode: None, approval_policy: None, cli: None, reply: true,
        },
        current_options: BotCurrentOptions::default(), reply_mode: "auto".into(),
    }
}

fn state(blocks: Vec<BotStreamingReplyCardBlock>, status: &str) -> BotStreamingReplyCardState {
    BotStreamingReplyCardState { provider_user_id: "ou_x".into(), locale: None, blocks, status: status.into() }
}

#[test]
fn markdown_hard_breaks_and_rules() {
    // single newlines become hard breaks outside code fences
    assert_eq!(format_feishu_card_markdown_content("a\nb"), "a  \nb");
    // inside code fences, no hard breaks
    assert_eq!(format_feishu_card_markdown_content("```\nx\ny\n```"), "```\nx\ny\n```");
    // --- becomes an hr-style separation with blank lines
    let out = format_feishu_card_markdown_content("top\n---\nbottom");
    assert_eq!(out, "top\n\n---\n\nbottom");
    // last line never gets a trailing break
    assert!(!format_feishu_card_markdown_content("a\nb").ends_with("  "));
}

#[test]
fn split_text_utf16_and_streaming_budget() {
    let text = "x".repeat(4000);
    let chunks = split_feishu_text(&text);
    assert_eq!(chunks.len(), 3);
    assert_eq!(chunks[0].len(), 1900);
    assert_eq!(chunks[2].len(), 200);
    assert_eq!(split_feishu_text(""), vec!["".to_string()]);
    // emoji (surrogate pair) must not be split mid-pair beyond lossy tolerance; count chunks only
    let emoji = "🙂".repeat(950); // 1900 u16 units
    assert_eq!(split_feishu_text(&emoji).len(), 1);

    // streaming split seals all but the last group
    let blocks: Vec<BotStreamingReplyCardBlock> = (0..250)
        .map(|i| BotStreamingReplyCardBlock::Message { text: format!("paragraph {i} with some text to consume budget") })
        .collect();
    let split = split_feishu_streaming_card_states(&state(blocks, "running"));
    assert!(split.len() > 1);
    for s in &split[..split.len() - 1] {
        assert_eq!(s.status, "sealed");
        assert!(count_feishu_card_tagged_elements(s) <= FEISHU_STREAMING_CARD_TAGGED_ELEMENT_BUDGET + 40);
    }
    assert_eq!(split[split.len() - 1].status, "running");
}

#[test]
fn streaming_card_payload_shape() {
    let payload = build_feishu_streaming_card_payload(&state(
        vec![
            BotStreamingReplyCardBlock::Message { text: "hello".into() },
            BotStreamingReplyCardBlock::Tools { summaries: vec!["ran ls".into(), "  ".into()], title: None, expanded: None },
        ],
        "running",
    ));
    assert_eq!(payload["schema"], "2.0");
    let elements = payload["body"]["elements"].as_array().unwrap();
    assert_eq!(elements[0]["tag"], "markdown");
    assert_eq!(elements[0]["content"], "hello");
    assert_eq!(elements[1]["tag"], "collapsible_panel");
    assert_eq!(elements[1]["expanded"], true); // running default
    assert_eq!(elements[1]["header"]["title"]["content"], "🛠️ Tool summaries (1)");
    assert_eq!(elements[2]["content"], "Running");
    // sealed omits the status line
    let sealed = build_feishu_streaming_card_payload(&state(vec![BotStreamingReplyCardBlock::Message { text: "t".into() }], "sealed"));
    assert_eq!(sealed["body"]["elements"].as_array().unwrap().len(), 1);
    // empty state gets a placeholder space
    let empty = build_feishu_streaming_card_payload(&state(vec![], "completed"));
    assert_eq!(empty["body"]["elements"][0]["content"], " ");
}

#[test]
fn interactive_card_buttons_and_cancel() {
    let mut msg = outbound("pick one");
    msg.selection = Some(json!({
        "id": "s1", "title": "t", "action": "model.set",
        "options": [ { "id": "gpt", "label": "GPT" }, { "id": "glm", "label": "" } ],
    }));
    let card = build_feishu_interactive_card_payload(&msg);
    let elements = card["body"]["elements"].as_array().unwrap();
    assert_eq!(elements.len(), 4); // markdown + 2 options + cancel
    let b1 = &elements[1];
    assert_eq!(b1["tag"], "button");
    assert_eq!(b1["text"]["content"], "GPT");
    assert_eq!(b1["behaviors"][0]["value"]["command"], "/model model gpt");
    assert_eq!(b1["behaviors"][0]["value"]["zcodeCardText"], "pick one");
    assert_eq!(elements[2]["text"]["content"], "2"); // empty label -> index
    assert_eq!(elements[3]["text"]["content"], "Cancel");
    assert_eq!(elements[3]["behaviors"][0]["value"]["command"], "/cancel");

    // queue.cancel renders the column_set layout
    let mut q = outbound("queued task");
    q.selection = Some(json!({
        "id": "s2", "title": "t", "action": "queue.cancel",
        "options": [ { "id": "cancel-1", "label": "Cancel task" } ],
    }));
    let card2 = build_feishu_interactive_card_payload(&q);
    let col_set = &card2["body"]["elements"][0];
    assert_eq!(col_set["tag"], "column_set");
    let btn = &col_set["columns"][1]["elements"][0];
    assert_eq!(btn["behaviors"][0]["value"]["command"], "cancel-1");

    // showCancel false drops the cancel button
    let mut n = outbound("no cancel");
    n.selection = Some(json!({ "id": "s3", "title": "t", "action": "model.set", "showCancel": false,
        "options": [ { "id": "a", "label": "A" } ] }));
    let card3 = build_feishu_interactive_card_payload(&n);
    assert_eq!(card3["body"]["elements"].as_array().unwrap().len(), 2);
}

#[test]
fn elicitation_card_flow() {
    let mut msg = outbound("answer me");
    msg.selection = Some(json!({ "id": "s1", "token": "tok-1", "title": "t", "action": "elicitation.respond", "options": [] }));
    msg.elicitation = Some(json!({
        "status": "in_progress",
        "currentQuestionIndex": 0,
        "questions": [ {
            "question": "Choose", "header": "Pick", "multiSelect": false,
            "options": [ { "value": "a", "label": "Alpha" }, { "value": "b", "label": "Beta" } ]
        } ],
        "answers": {},
    }));
    let card = build_feishu_elicitation_card_payload(&msg);
    let elements = card["body"]["elements"].as_array().unwrap();
    // question title + question body + 2 option buttons + custom button
    // (single-select with options and no custom expansion shows no cancel, matching TS)
    let tags: Vec<&str> = elements.iter().map(|e| e["tag"].as_str().unwrap()).collect();
    assert_eq!(tags, ["markdown", "markdown", "button", "button", "button"]);
    assert_eq!(elements[0]["content"], "#### Question");
    assert_eq!(elements[1]["content"], "**Pick**\n\nChoose"); // blank next line: no hard break
    assert_eq!(elements[2]["text"]["content"], "○ Alpha");
    assert_eq!(elements[2]["behaviors"][0]["value"]["command"], "/elicitation tok-1 a");
    assert_eq!(elements[4]["text"]["content"], "○ Custom answer");
    assert_eq!(elements[4]["behaviors"][0]["value"]["command"], "/elicitation tok-1 __custom__");

    // multiSelect shows the form with submit button
    msg.elicitation = Some(json!({
        "status": "in_progress", "currentQuestionIndex": 0,
        "questions": [ { "question": "Q", "header": "Q", "multiSelect": true, "options": [ { "value": "a", "label": "A" } ] } ],
        "answers": { "0": ["a"] },
    }));
    let card2 = build_feishu_elicitation_card_payload(&msg);
    let elements2 = card2["body"]["elements"].as_array().unwrap();
    let form = elements2.iter().find(|e| e["tag"] == "form").expect("form present");
    assert_eq!(form["name"], "elicitation_form_0");
    let submit = form["elements"].as_array().unwrap().iter().find(|e| e["tag"] == "button").unwrap();
    assert_eq!(submit["behaviors"][0]["value"]["command"], "/elicitation tok-1 __form__:");
    // selected option renders checked
    let alpha = elements2.iter().find(|e| e["text"]["content"] == "☑ A").expect("checked option");
    assert_eq!(alpha["type"], "primary");

    // cancelled renders the cancelled card text
    msg.elicitation = Some(json!({ "status": "cancelled", "currentQuestionIndex": 0, "questions": [], "answers": {} }));
    let card3 = build_feishu_elicitation_card_payload(&msg);
    assert_eq!(card3["body"]["elements"][0]["content"], "✅ Questions cancelled");
}

#[test]
fn text_message_group_and_private() {
    // private message
    let payload = json!({
        "event": {
            "sender": { "sender_id": { "open_id": "ou_user" }, "sender_type": "user", "sender_name": "Ann" },
            "message": { "message_id": "om_1", "chat_id": "oc_1", "chat_type": "p2p", "message_type": "text",
                         "content": "{\"text\":\"hi bot\"}" }
        }
    });
    let m = read_feishu_text_message("b1", payload.as_object().unwrap()).unwrap();
    assert_eq!(m.text, "hi bot");
    assert_eq!(m.actor.chat_type, "private");
    assert_eq!(m.actor.provider_user_id, "ou_user");
    assert_eq!(m.actor.display_name.as_deref(), Some("Ann"));
    assert_eq!(m.actor.provider_message_id.as_deref(), Some("om_1"));

    // flattened (no event wrapper) works too
    let flat = json!({
        "sender": { "sender_id": { "open_id": "ou_user" }, "sender_type": "user" },
        "message": { "message_id": "om_2", "chat_id": "oc_1", "chat_type": "p2p", "message_type": "text", "content": "{\"text\":\"yo\"}" }
    });
    assert_eq!(read_feishu_text_message("b1", flat.as_object().unwrap()).unwrap().text, "yo");

    // bot sender in private chat is dropped
    let botmsg = json!({
        "sender": { "sender_id": { "open_id": "ou_bot" }, "sender_type": "app" },
        "message": { "message_id": "om_3", "chat_id": "oc_1", "chat_type": "p2p", "message_type": "text", "content": "{\"text\":\"x\"}" }
    });
    assert!(read_feishu_text_message("b1", botmsg.as_object().unwrap()).is_none());

    // topic_group is dropped
    let topic = json!({
        "sender": { "sender_id": { "open_id": "ou_u" }, "sender_type": "user" },
        "message": { "message_id": "om_4", "chat_id": "oc_1", "chat_type": "topic_group", "message_type": "text", "content": "{\"text\":\"x\"}" }
    });
    assert!(read_feishu_text_message("b1", topic.as_object().unwrap()).is_none());

    // image message builds an attachment
    let image = json!({
        "sender": { "sender_id": { "open_id": "ou_u" }, "sender_type": "user" },
        "message": { "message_id": "om_5", "chat_id": "oc_1", "chat_type": "p2p", "message_type": "image",
                     "content": "{\"image_key\":\"img_v2_abcdef123456\"}" }
    });
    let im = read_feishu_text_message("b1", image.as_object().unwrap()).unwrap();
    let at = &im.attachments.as_ref().unwrap()[0];
    assert_eq!((at.kind.as_str(), at.provider_file_id.as_deref()), ("image", Some("img_v2_abcdef123456")));
    assert_eq!(at.filename, "image-img_v2_a");
    assert_eq!(at.mime_type, "image/jpeg");

    // base url switches on lark
    let mut lark = bot();
    lark.provider = "lark".into();
    assert_eq!(get_feishu_base_url(&lark), "https://open.larksuite.com");
    assert_eq!(get_feishu_base_url(&bot()), "https://open.feishu.cn");
}

#[test]
fn card_action_reads_command_operator_and_tokens() {
    let payload = json!({
        "zcodeChatType": "p2p",
        "event": {
            "operator": { "operator_id": { "open_id": "ou_op" } },
            "action": { "value": { "command": "/model model gpt", "zcodeCardText": "orig text" } },
            "context": { "chat_type": "p2p", "open_chat_id": "oc_9" },
            "token": "upd-token"
        }
    });
    let p = payload.as_object().unwrap();
    let m = read_feishu_card_action("b1", p).unwrap();
    assert_eq!(m.text, "/model model gpt");
    // 私聊里的 open_chat_id 不升级为群聊
    assert_eq!(m.actor.chat_type, "private");
    assert!(m.actor.chat_id.is_none());
    assert!(m.group_card_action.is_none());
    assert_eq!(read_feishu_card_update_token(p), "upd-token");
    assert_eq!(read_feishu_card_update_open_ids(p), vec!["ou_op".to_string()]);
    assert_eq!(read_feishu_card_original_text(p).as_deref(), Some("orig text"));

    // form submit rebuilds the command with the encoded answer
    let form = json!({
        "event": {
            "operator": { "operator_id": { "open_id": "ou_op" } },
            "action": {
                "value": { "command": "/elicitation tok __form__:" },
                "form_value": { "answer": "my answer" },
                "behaviors": []
            },
            "context": { "chat_type": "p2p" }
        }
    });
    let m2 = read_feishu_card_action("b1", form.as_object().unwrap()).unwrap();
    assert_eq!(m2.text, "/elicitation tok __form__:%22my%20answer%22");

    // group card action marks groupCardAction and parses thread
    let group = json!({
        "zcodeChatType": "group",
        "event": {
            "operator": { "operator_id": { "open_id": "ou_op" } },
            "action": { "value": { "command": "go", "groupCard": { "chatId": "oc_1", "threadId": "omt_1", "authorizationId": "auth" } } },
            "context": { "chat_type": "group", "open_chat_id": "oc_1" }
        }
    });
    let m3 = read_feishu_card_action("b1", group.as_object().unwrap()).unwrap();
    assert_eq!(m3.group_card_action, Some(true));
    assert_eq!(m3.actor.thread_id.as_deref(), Some("omt_1"));

    // missing command or operator -> None
    let empty = json!({ "event": { "operator": { "operator_id": { "open_id": "ou" } }, "action": { "value": {} } } });
    assert!(read_feishu_card_action("b1", empty.as_object().unwrap()).is_none());
}

#[test]
fn mentions_and_post_text() {
    assert_eq!(strip_feishu_mentions("hi <at id=ou_x></at> there @someone"), "hi  there");
    // post content: title + lines, link tokens keep href
    let content = json!({
        "title": "Title",
        "content": [
            [ { "tag": "text", "text": "line one " }, { "tag": "a", "text": "link", "href": "https://x" } ],
            [ { "tag": "text", "text": "second" } ]
        ]
    });
    assert_eq!(read_feishu_post_text(content.as_object().unwrap(), None, None), "Title\nline one link https://x\nsecond");
}
