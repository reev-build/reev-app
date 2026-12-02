use reev_services::bots_providers::*;
use reev_services::bots_types::*;
use reev_services::oauth_providers::{FullHttpResponse, HttpClient, HttpRequest, HttpResponse};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

// ---------- mock transport ----------
struct MockHttp {
    /// Queued responses; each send pops the front (or repeats the last one).
    responses: Mutex<Vec<Result<FullHttpResponse, String>>>,
    requests: Mutex<Vec<(String, String, Option<String>)>>, // (method, url, body)
}
impl MockHttp {
    fn new(responses: Vec<Result<FullHttpResponse, String>>) -> Self {
        Self { responses: Mutex::new(responses), requests: Mutex::new(vec![]) }
    }
    fn ok_json(status: u16, body: Value) -> Result<FullHttpResponse, String> {
        Ok(FullHttpResponse { status, headers: vec![], body: body.to_string().into_bytes() })
    }
}
impl HttpClient for MockHttp {
    fn send(&self, _: HttpRequest) -> Result<HttpResponse, String> {
        unimplemented!("providers use send_full")
    }
    fn send_full(&self, req: HttpRequest) -> Result<FullHttpResponse, String> {
        self.requests.lock().unwrap().push((req.method.to_string(), req.url.clone(), req.body.clone()));
        let mut g = self.responses.lock().unwrap();
        if g.len() > 1 {
            g.remove(0)
        } else {
            match g.first() {
                Some(Ok(r)) => Ok(FullHttpResponse { status: r.status, headers: r.headers.clone(), body: r.body.clone() }),
                Some(Err(e)) => Err(e.clone()),
                None => Err("no mock response".into()),
            }
        }
    }
}

fn creds(map: &[(&str, &str)]) -> CredentialLoader {
    let map: std::collections::HashMap<String, String> = map.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    Arc::new(move |key: &str| Ok(map.get(key).cloned()))
}

fn bot(provider: &str) -> BotConfig {
    serde_json::from_value(json!({
        "id": "b1", "name": "Bot", "provider": provider, "enabled": true,
        "credentialRef": "cred1",
        "allowedWorkspaces": [],
        "allowedCommands": {"status": true, "new": true, "workspace": true, "model": true, "thoughtLevel": true, "reply": true},
        "currentOptions": {}, "replyMode": "assistant_changes"
    }))
    .unwrap()
}

fn outbound(text: &str) -> BotOutboundMessage {
    serde_json::from_value(json!({"botId": "b1", "provider": "telegram", "providerUserId": "42", "text": text})).unwrap()
}

// ---------- telegram ----------
#[test]
fn telegram_parse_callback_messages() {
    let http = Arc::new(MockHttp::new(vec![]));
    let tg = TelegramBotProvider::new(http, creds(&[]));

    // private text message
    let payload = json!({"botId": "b1", "update": {"message": {
        "message_id": 7, "text": "hi", "chat": {"id": 99, "type": "private"},
        "from": {"id": 42, "username": "ahmed"}
    }}});
    let out = tg.parse_callback(&payload);
    assert_eq!(out.len(), 1);
    let m = &out[0];
    assert_eq!((m.text.as_str(), m.actor.chat_type.as_str()), ("hi", "private"));
    assert_eq!((m.actor.provider_user_id.as_str(), m.actor.chat_id.as_deref(), m.actor.provider_message_id.as_deref()), ("42", Some("99"), Some("7")));
    assert_eq!(m.actor.display_name.as_deref(), Some("ahmed"));

    // caption + photo (largest size wins) + document
    let payload = json!({"botId": "b1", "update": {"message": {
        "message_id": 8, "caption": "look", "chat": {"id": 5, "type": "group"}, "from": {"id": 42},
        "photo": [{"file_id": "small", "file_size": 10}, {"file_id": "big", "file_size": 20}],
        "document": {"file_id": "doc1", "file_name": "a.pdf", "mime_type": "application/pdf"}
    }}});
    let out = tg.parse_callback(&payload);
    let atts = out[0].attachments.as_ref().unwrap();
    assert_eq!(atts.iter().map(|a| (a.id.as_str(), a.kind.as_str())).collect::<Vec<_>>(), [("big", "image"), ("doc1", "file")]);
    assert_eq!(atts[0].mime_type, "image/jpeg", "default mime by kind");

    // empty text without attachments is dropped
    let payload = json!({"botId": "b1", "update": {"message": {"message_id": 1, "chat": {"id": 5}, "from": {"id": 42}}}});
    assert!(tg.parse_callback(&payload).is_empty());

    // callback query decodes to a command; callback id wins as providerMessageId
    let payload = json!({"botId": "b1", "update": {"callback_query": {
        "id": "cbq1", "data": "zc:permission:2", "from": {"id": 42, "first_name": "A"},
        "message": {"message_id": 66, "chat": {"id": 99, "type": "private"}}
    }}});
    let out = tg.parse_callback(&payload);
    assert_eq!(out[0].text, "/permission 2");
    assert_eq!(out[0].actor.provider_message_id.as_deref(), Some("cbq1"));

    // missing botId or non-record payload
    assert!(tg.parse_callback(&json!({"update": {}})).is_empty());
    assert!(tg.parse_callback(&json!("x")).is_empty());
}

#[test]
fn telegram_callback_data_codec() {
    assert_eq!(decode_telegram_callback_data("zc:cancel"), "/cancel");
    assert_eq!(decode_telegram_callback_data("zc:e:tok123:3"), "/elicitation tok123 3");
    assert_eq!(decode_telegram_callback_data("zc:e::"), "/elicitation");
    assert_eq!(decode_telegram_callback_data("zc:cmd:/model provider 2"), "/model provider 2");
    assert_eq!(decode_telegram_callback_data("zc:workspace:4"), "/workspace 4");
    assert_eq!(decode_telegram_callback_data("raw"), "raw");

    let sel = |action: &str, token: Option<&str>| SelectionPrompt {
        id: "s".into(), token: token.map(str::to_string), title: "t".into(), current_id: None,
        cancel_label: None, show_cancel: None, action: action.into(),
        options: vec![SelectionOption { id: "o1".into(), label: "One".into(), description: None }],
    };
    assert_eq!(build_selection_callback_data(&sel("permission.respond", None), "o1", 1), "zc:permission:2");
    assert_eq!(build_selection_callback_data(&sel("elicitation.respond", Some("tok")), "o1", 0), "zc:e:tok:1");
    assert_eq!(build_selection_callback_data(&sel("elicitation.respond", None), "o1", 0), "zc:elicitation:1");
    assert_eq!(build_selection_callback_data(&sel("model.provider.set", None), "o1", 2), "zc:cmd:/model provider 3");
    assert_eq!(build_selection_callback_data(&sel("model.set", None), "o1", 0), "zc:cmd:/model model 1");
    assert_eq!(build_selection_callback_data(&sel("workspace.set", None), "o1", 0), "zc:workspace:1");

    let markup = build_selection_reply_markup(&sel("mode.set", None));
    assert_eq!(markup["inline_keyboard"][0][0]["callback_data"], "zc:mode:1");
    assert_eq!(markup["inline_keyboard"][1][0]["callback_data"], "zc:cancel", "cancel row appended by default");

    // text splitting is by UTF-16 units at 3900
    assert_eq!(split_telegram_text(""), vec!["".to_string()]);
    let long = "x".repeat(4000);
    let parts = split_telegram_text(&long);
    assert_eq!((parts.len(), parts[0].len(), parts[1].len()), (2, 3900, 100));
    assert_eq!(truncate_callback_toast(&"a".repeat(200)).len(), 180);
    assert_eq!(truncate_callback_toast("  a\n b  "), "a b");
}

#[test]
fn telegram_send_flows() {
    // markdown rejected with a parse error -> plain-text retry succeeds
    let http = Arc::new(MockHttp::new(vec![
        MockHttp::ok_json(400, json!({"ok": false, "description": "can't parse entities"})),
        MockHttp::ok_json(200, json!({"ok": true})),
    ]));
    let tg = TelegramBotProvider::new(http.clone(), creds(&[("cred1", "tok")]));
    tg.send(&bot("telegram"), &outbound("hello")).unwrap();
    let reqs = http.requests.lock().unwrap();
    assert_eq!(reqs.len(), 2);
    assert!(reqs[0].2.as_ref().unwrap().contains("\"parse_mode\":\"Markdown\""));
    assert!(!reqs[1].2.as_ref().unwrap().contains("parse_mode"));
    drop(reqs);

    // delivery rejection carries code + retryAfter
    let http = Arc::new(MockHttp::new(vec![MockHttp::ok_json(200, json!({"ok": false, "error_code": 429, "description": "Too Many Requests", "parameters": {"retry_after": 7}}))]));
    let tg = TelegramBotProvider::new(http, creds(&[("cred1", "tok")]));
    let err = tg.send(&bot("telegram"), &outbound("x")).unwrap_err();
    assert_eq!(err.message, "Telegram send failed (429): Too Many Requests");
    assert!(err.delivery_rejected && err.retry_after == Some(7.0));

    // missing token
    let tg = TelegramBotProvider::new(Arc::new(MockHttp::new(vec![])), creds(&[]));
    assert_eq!(tg.send(&bot("telegram"), &outbound("x")).unwrap_err().message, "Telegram bot token is missing");

    // selection buttons attach only to the final chunk
    let http = Arc::new(MockHttp::new(vec![MockHttp::ok_json(200, json!({"ok": true}))]));
    let tg = TelegramBotProvider::new(http.clone(), creds(&[("cred1", "tok")]));
    let mut m = outbound(&"x".repeat(4000));
    m.selection = Some(json!({"id": "s", "title": "t", "action": "mode.set", "options": [{"id": "a", "label": "A"}]}));
    tg.send(&bot("telegram"), &m).unwrap();
    let reqs = http.requests.lock().unwrap();
    assert_eq!(reqs.len(), 2);
    assert!(!reqs[0].2.as_ref().unwrap().contains("reply_markup"));
    assert!(reqs[1].2.as_ref().unwrap().contains("inline_keyboard"));
}

#[test]
fn telegram_test_name_sync_typing_ack_download() {
    // test + resolveName
    let http = Arc::new(MockHttp::new(vec![MockHttp::ok_json(200, json!({"ok": true, "result": {"username": "reev_bot", "first_name": "Reev"}}))]));
    let tg = TelegramBotProvider::new(http, creds(&[("cred1", "tok")]));
    let r = tg.test(&bot("telegram")).unwrap();
    assert_eq!((r.ok, r.name.as_deref(), r.message.as_str()), (true, Some("Reev"), "Telegram bot is reachable."));
    let tg = TelegramBotProvider::new(Arc::new(MockHttp::new(vec![MockHttp::ok_json(200, json!({"ok": false, "description": "unauthorized"}))])), creds(&[("cred1", "tok")]));
    let r = tg.test(&bot("telegram")).unwrap();
    assert_eq!((r.ok, r.message.as_str()), (false, "unauthorized"));
    let mut b = bot("telegram");
    b.credential_ref = None;
    let tg = TelegramBotProvider::new(Arc::new(MockHttp::new(vec![])), creds(&[]));
    assert_eq!(tg.test(&b).unwrap().message, "Telegram bot token is missing.");

    // syncCommands posts the allowed menu (workspace -> project, thoughtLevel -> think)
    let http = Arc::new(MockHttp::new(vec![MockHttp::ok_json(200, json!({"ok": true}))]));
    let tg = TelegramBotProvider::new(http.clone(), creds(&[("cred1", "tok")]));
    tg.sync_commands(&bot("telegram")).unwrap();
    let body = http.requests.lock().unwrap()[0].2.clone().unwrap();
    for cmd in ["help", "status", "new", "project", "model", "mode", "think", "reply", "bind"] {
        assert!(body.contains(&format!("\"command\":\"{cmd}\"")), "missing {cmd}");
    }
    // disabled bot deletes commands instead
    let http = Arc::new(MockHttp::new(vec![MockHttp::ok_json(200, json!({"ok": true}))]));
    let tg = TelegramBotProvider::new(http.clone(), creds(&[("cred1", "tok")]));
    let mut b = bot("telegram");
    b.enabled = false;
    tg.sync_commands(&b).unwrap();
    assert!(http.requests.lock().unwrap()[0].1.ends_with("/deleteMyCommands"));

    // typing + acknowledge (answer + keyboard cleanup)
    let http = Arc::new(MockHttp::new(vec![MockHttp::ok_json(200, json!({"ok": true}))]));
    let tg = TelegramBotProvider::new(http.clone(), creds(&[("cred1", "tok")]));
    tg.send_typing(&bot("telegram"), &BotTypingTarget { provider_user_id: "42".into(), ..Default::default() }).unwrap();
    let payload = json!({"update": {"callback_query": {"id": "cbq1", "message": {"message_id": 66, "chat": {"id": 99}}}}});
    tg.acknowledge_callback(&bot("telegram"), &payload, Some("  done  "), None).unwrap();
    let reqs = http.requests.lock().unwrap();
    assert!(reqs[1].1.ends_with("/answerCallbackQuery") && reqs[1].2.as_ref().unwrap().contains("\"text\":\"done\""));
    assert!(reqs[2].1.ends_with("/editMessageReplyMarkup"));
    drop(reqs);

    // download: getFile then file fetch; sizeBytes refreshed
    let http = Arc::new(MockHttp::new(vec![
        MockHttp::ok_json(200, json!({"ok": true, "result": {"file_path": "docs/a.pdf", "file_size": 3}})),
        Ok(FullHttpResponse { status: 200, headers: vec![], body: b"pdf".to_vec() }),
    ]));
    let tg = TelegramBotProvider::new(http.clone(), creds(&[("cred1", "tok")]));
    let mut a = BotInboundAttachment {
        id: "f1".into(), kind: "file".into(), filename: "a.pdf".into(), mime_type: "application/pdf".into(),
        size_bytes: None, provider_file_id: Some("f1".into()), download_url: None, data_base64: None, local_path: None, provider_metadata: None,
    };
    let (att, data) = tg.download_attachment(&bot("telegram"), &a, None).unwrap().unwrap();
    assert_eq!((att.size_bytes, data.as_slice()), (Some(3.0), b"pdf".as_slice()));
    assert!(http.requests.lock().unwrap()[1].1.contains("https://api.telegram.org/file/bottok/docs/a.pdf"));
    a.provider_file_id = None;
    assert!(tg.download_attachment(&bot("telegram"), &a, None).unwrap().is_none());
}

// ---------- webhook ----------
#[test]
fn webhook_parse_callback_and_elicitation() {
    let wh = WebhookBotProvider::new(Arc::new(MockHttp::new(vec![])), creds(&[]));
    let payload = json!({"botId": "b1", "userId": "u1", "text": "hi", "displayName": "A", "chatType": "group", "chatId": "c1", "messageId": "m1",
        "attachments": [{"kind": "file", "filename": "a.txt", "mimeType": "text/plain", "sizeBytes": 5}, {"kind": "bogus"}]});
    let out = wh.parse_callback(&payload);
    assert_eq!(out.len(), 1);
    assert_eq!((out[0].actor.chat_type.as_str(), out[0].actor.provider_message_id.as_deref()), ("group", Some("m1")));
    let atts = out[0].attachments.as_ref().unwrap();
    assert_eq!(atts.len(), 1, "unknown kinds are dropped");
    assert_eq!((atts[0].filename.as_str(), atts[0].size_bytes), ("a.txt", Some(5.0)));

    // id fallback + generated attachment id
    let payload = json!({"botId": "b1", "userId": "u1", "id": "fallback-id", "attachments": [{"kind": "image"}]});
    let out = wh.parse_callback(&payload);
    assert_eq!(out[0].actor.provider_message_id.as_deref(), Some("fallback-id"));
    assert_eq!(out[0].attachments.as_ref().unwrap()[0].id, "webhook-1");

    // elicitation response
    let payload = json!({"botId": "b1", "userId": "u1", "type": "zcode.bot.elicitation_response", "requestId": "r1", "action": "accept", "content": {"x": 1}});
    let out = wh.parse_callback(&payload);
    assert_eq!(out[0].elicitation_response.as_ref().unwrap()["action"], "accept");

    // nothing to deliver
    assert!(wh.parse_callback(&json!({"botId": "b1", "userId": "u1"})).is_empty());
    assert!(wh.parse_callback(&json!({"userId": "u1", "text": "hi"})).is_empty());
}

#[test]
fn webhook_send_test_and_retry() {
    // selection text lines with commands
    let mut m = outbound("Pick one");
    m.selection = Some(json!({"id": "s", "title": "t", "action": "workspace.set", "options": [{"id": "w1", "label": "Ws One", "description": "main"}]}));
    let text = build_selection_text(&m);
    assert_eq!(text, "Pick one\n1. Ws One - main\n/workspace w1");

    // send posts message body with secret header; elicitation flips the type
    let http = Arc::new(MockHttp::new(vec![Ok(FullHttpResponse { status: 200, headers: vec![], body: vec![] })]));
    let wh = WebhookBotProvider::new(http.clone(), creds(&[("sec1", "s3cret")]));
    let mut b = bot("webhook");
    b.webhook_url = Some("https://hook.example/in".into());
    b.webhook_secret_ref = Some("sec1".into());
    let mut m = outbound("hi");
    m.elicitation = Some(json!({"requestId": "r1"}));
    wh.send(&b, &m).unwrap();
    let (method, url, body) = &http.requests.lock().unwrap()[0];
    assert_eq!((method.as_str(), url.as_str()), ("POST", "https://hook.example/in"));
    let body = body.as_ref().unwrap();
    assert!(body.contains("\"type\":\"zcode.bot.elicitation_request\"") && body.contains("\"userId\":\"42\""));
    drop(m);

    // no webhookUrl is a no-op
    let wh = WebhookBotProvider::new(Arc::new(MockHttp::new(vec![])), creds(&[]));
    assert!(wh.send(&bot("webhook"), &outbound("x")).unwrap().is_none());

    // 5xx retries twice (3 attempts), 4xx does not
    let http = Arc::new(MockHttp::new(vec![
        Ok(FullHttpResponse { status: 500, headers: vec![], body: vec![] }),
        Ok(FullHttpResponse { status: 502, headers: vec![], body: vec![] }),
        Ok(FullHttpResponse { status: 503, headers: vec![], body: vec![] }),
    ]));
    let wh = WebhookBotProvider::new(http.clone(), creds(&[("sec1", "s3cret")]));
    let err = wh.send(&b, &outbound("x")).unwrap_err();
    assert_eq!(err.message, "Webhook outbound endpoint returned HTTP 503");
    assert_eq!(http.requests.lock().unwrap().len(), 3);

    // test: disabled / missing secret / reachable / inbound-only
    let wh = WebhookBotProvider::new(Arc::new(MockHttp::new(vec![])), creds(&[]));
    let mut disabled = b.clone();
    disabled.enabled = false;
    assert_eq!(wh.test(&disabled).unwrap().message, "Webhook bot is disabled.");
    let mut no_secret = b.clone();
    no_secret.webhook_secret_ref = None;
    assert!(wh.test(&no_secret).unwrap().message.starts_with("Webhook secret is missing."));
    let mut inbound_only = b.clone();
    inbound_only.webhook_url = None;
    assert_eq!(wh.test(&inbound_only).unwrap().message, "Webhook bot is enabled for inbound callbacks.");
    let http = Arc::new(MockHttp::new(vec![Ok(FullHttpResponse { status: 200, headers: vec![], body: vec![] })]));
    let wh = WebhookBotProvider::new(http, creds(&[("sec1", "s3cret")]));
    let r = wh.test(&b).unwrap();
    assert_eq!((r.ok, r.message.as_str()), (true, "Webhook outbound endpoint is reachable."));
}

// ---------- groupInputReaction ----------
#[test]
fn reaction_updater_no_regression() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let calls2 = calls.clone();
    let u = GroupInputReactionUpdater::new(move |k: &str, s: &str| {
        calls2.lock().unwrap().push((k.to_string(), s.to_string()));
        Ok(())
    });
    u.update("m1", "working").unwrap();
    u.update("m1", "waiting").unwrap(); // regression, skipped
    u.update("m1", "working").unwrap(); // already applied, skipped
    u.update("m1", "done").unwrap();
    u.update("m1", "failed").unwrap(); // terminal state must not change
    u.update("m2", "waiting").unwrap();
    assert_eq!(
        *calls.lock().unwrap(),
        vec![
            ("m1".to_string(), "working".to_string()),
            ("m1".to_string(), "done".to_string()),
            ("m2".to_string(), "waiting".to_string())
        ]
    );
}

// ---------- groupMemberDirectory ----------
#[test]
fn member_directory_paging_cache_and_validation() {
    let now = Arc::new(Mutex::new(1000i64));
    let now2 = now.clone();
    let dir = GroupMemberDirectory::new(Arc::new(move || *now2.lock().unwrap()));
    let calls = Arc::new(Mutex::new(0));
    let calls2 = calls.clone();
    let read = move |cursor: Option<&str>| {
        *calls2.lock().unwrap() += 1;
        match cursor {
            None => Ok(GroupMemberPage {
                items: Some(vec![
                    GroupMemberItem { member_id: Some("ou_a".into()), name: Some(" Alice ".into()) },
                    GroupMemberItem { member_id: Some("x_b".into()), name: Some("Bob".into()) }, // not ou_
                    GroupMemberItem { member_id: Some("ou_c".into()), name: Some("  ".into()) }, // blank name
                ]),
                has_more: Some(true),
                page_token: Some("p2".into()),
            }),
            Some("p2") => Ok(GroupMemberPage { items: Some(vec![GroupMemberItem { member_id: Some("ou_d".into()), name: Some("Dee".into()) }]), has_more: Some(false), page_token: None }),
            _ => Err("bad cursor".into()),
        }
    };
    let names = dir.read("chat1", &read).unwrap();
    let expect: BTreeMap<String, String> = [("ou_a".to_string(), "Alice".to_string()), ("ou_d".to_string(), "Dee".to_string())].into_iter().collect();
    assert_eq!(names, expect);
    assert_eq!(*calls.lock().unwrap(), 2);

    // cached within 60s
    let again = dir.read("chat1", |_| Err("should not be called".into())).unwrap();
    assert_eq!(again, expect);
    *now.lock().unwrap() += 61_000;
    assert!(dir.read("chat1", |_| Err("expired".into())).is_err());

    // failure is cached for 30s
    assert!(dir.read("chat1", |_| Err("still failing".into())).is_err());
    *now.lock().unwrap() += 31_000;
    assert_eq!(dir.read("chat1", &read).unwrap(), expect);

    // looping page tokens are rejected
    let dir2 = GroupMemberDirectory::new(Arc::new(|| 0));
    let looping = |_: Option<&str>| Ok(GroupMemberPage { items: None, has_more: Some(true), page_token: Some("same".into()) });
    assert_eq!(dir2.read("k", looping).unwrap_err(), "Invalid group member pagination");
}
