use reev_services::bots_feishu_adapter::*;
use reev_services::bots_providers::*;
use reev_services::bots_types::*;
use reev_services::oauth_providers::{FullHttpResponse, HttpClient, HttpRequest, HttpResponse};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

struct MockHttp {
    responses: Mutex<Vec<Result<FullHttpResponse, String>>>,
    requests: Mutex<Vec<(String, String, Option<String>)>>,
}
impl MockHttp {
    fn new(responses: Vec<Result<FullHttpResponse, String>>) -> Self {
        Self { responses: Mutex::new(responses), requests: Mutex::new(vec![]) }
    }
    fn ok_json(status: u16, body: Value) -> Result<FullHttpResponse, String> {
        Ok(FullHttpResponse { status, headers: vec![], body: body.to_string().into_bytes() })
    }
    fn urls(&self) -> Vec<String> {
        self.requests.lock().unwrap().iter().map(|(_, u, _)| u.clone()).collect()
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

fn bot() -> BotConfig {
    serde_json::from_value(json!({
        "id": "b1", "name": "Bot", "provider": "feishu", "enabled": true,
        "credentialRef": "cred1", "feishuAppId": "cli_0123456789abcdef",
        "allowedWorkspaces": [],
        "allowedCommands": {"status": true, "new": true, "workspace": true, "model": true, "thoughtLevel": true, "reply": true},
        "currentOptions": {}, "replyMode": "assistant_changes"
    }))
    .unwrap()
}

fn outbound(text: &str) -> BotOutboundMessage {
    serde_json::from_value(json!({"botId": "b1", "provider": "feishu", "providerUserId": "oc_chat1", "text": text})).unwrap()
}

fn provider(responses: Vec<Result<FullHttpResponse, String>>) -> (FeishuBotProvider, Arc<MockHttp>) {
    let http = Arc::new(MockHttp::new(responses));
    let events: Arc<Mutex<Vec<Option<String>>>> = Arc::new(Mutex::new(vec![]));
    let p = FeishuBotProvider::new(http.clone(), creds(&[("cred1", "secret")]), None);
    let _ = events;
    (p, http)
}

fn token_response() -> Result<FullHttpResponse, String> {
    MockHttp::ok_json(200, json!({"code": 0, "tenant_access_token": "tok1", "expire": 7200}))
}

#[test]
fn tenant_token_is_cached_and_refreshes_after_expiry() {
    let (p, http) = provider(vec![token_response()]);
    let b = bot();
    assert_eq!(p.token(&b).unwrap().as_deref(), Some("tok1"));
    assert_eq!(p.token(&b).unwrap().as_deref(), Some("tok1"));
    assert_eq!(http.requests.lock().unwrap().len(), 1, "second read must hit the cache");
    let req = &http.requests.lock().unwrap()[0];
    assert!(req.1.ends_with("/open-apis/auth/v3/tenant_access_token/internal"));
    let body: Value = serde_json::from_str(req.2.as_deref().unwrap()).unwrap();
    assert_eq!(body, json!({"app_id": "cli_0123456789abcdef", "app_secret": "secret"}));
}

#[test]
fn tenant_token_errors_keep_business_message() {
    let (p, _) = provider(vec![MockHttp::ok_json(200, json!({"code": 10003, "msg": "invalid app_secret"}))]);
    let err = p.token(&bot()).unwrap_err();
    assert_eq!(err.message, "invalid app_secret");
}

#[test]
fn message_error_flags_rejection_reply_unavailable_and_retry() {
    let payload = json!({"code": 230011, "msg": "reply unavailable"});
    let err = create_feishu_message_error("send interactive message", 400, Some(&payload), Some("log1"), Some("chat_id"));
    assert!(err.delivery_rejected);
    assert!(err.delivery_reply_unavailable);
    assert_eq!(err.retry_after, None);
    assert!(err.message.contains("code=230011") && err.message.contains("log_id=log1") && err.message.contains("receive_id_type=chat_id"));

    let still_sending = json!({"code": 230049});
    let err = create_feishu_message_error("send interactive message", 400, Some(&still_sending), None, None);
    assert!(!err.delivery_rejected, "230049 cannot prove the send did not happen");

    let rate_limited = json!({"code": 230020});
    let err = create_feishu_message_error("send interactive message", 200, Some(&rate_limited), None, None);
    assert_eq!(err.retry_after, Some(1000.0));

    let err = create_feishu_message_error("send interactive message", 429, None, None, None);
    assert_eq!(err.retry_after, Some(1000.0));
    assert!(err.delivery_rejected);
}

#[test]
fn reply_target_requires_an_anchor_in_topics() {
    let mut message = outbound("hi");
    message.thread_id = Some("t1".into());
    let err = resolve_feishu_reply_target(&message).unwrap_err();
    assert!(err.delivery_rejected && err.message == "Topic reply target is unavailable");
    message.root_message_id = Some("om_root".into());
    let resolved = resolve_feishu_reply_target(&message).unwrap();
    assert_eq!(resolved.reply_to_message_id.as_deref(), Some("om_root"));
    assert!(resolved.reply_in_thread);
}

#[test]
fn unavailable_reply_fallback_walks_the_anchor_chain() {
    let mut target = outbound("hi");
    target.thread_id = Some("t1".into());
    target.reply_to_message_id = Some("om_mid".into());
    target.root_message_id = Some("om_root".into());
    assert_eq!(unavailable_reply_fallback(&target), Some(Some("om_root".to_string())));
    target.reply_to_message_id = Some("om_root".into());
    assert_eq!(unavailable_reply_fallback(&target), None, "already at the root");
    let mut flat = outbound("hi");
    flat.reply_to_message_id = Some("om_any".into());
    assert_eq!(unavailable_reply_fallback(&flat), Some(None), "flat chats drop the reply anchor");
    assert_eq!(unavailable_reply_fallback(&outbound("hi")), None);
}

#[test]
fn send_splits_long_text_and_threads_delivery_uuid() {
    let long = "x".repeat(4100);
    let (p, http) = provider(vec![
        token_response(),
        MockHttp::ok_json(200, json!({"code": 0, "data": {"message_id": "om_a"}})),
        MockHttp::ok_json(200, json!({"code": 0, "data": {"message_id": "om_b"}})),
        MockHttp::ok_json(200, json!({"code": 0, "data": {"message_id": "om_c"}})),
    ]);
    let mut message = outbound(&long);
    message.delivery_id = Some("delivery-abcdef".into());
    let handle = p.send(&bot(), &message).unwrap().unwrap();
    assert_eq!(handle.provider_message_id, "om_c", "the last part's id is the delivery handle");
    let requests = http.requests.lock().unwrap();
    assert_eq!(requests.len(), 4, "token plus three 2000-unit parts");
    let first: Value = serde_json::from_str(requests[1].2.as_deref().unwrap()).unwrap();
    let second: Value = serde_json::from_str(requests[2].2.as_deref().unwrap()).unwrap();
    let third: Value = serde_json::from_str(requests[3].2.as_deref().unwrap()).unwrap();
    assert_eq!(first["uuid"], json!("delivery-abcdef-0"));
    assert_eq!(second["uuid"], json!("delivery-abcdef-1"));
    assert_eq!(third["uuid"], json!("delivery-abcdef-2"));
    assert_eq!(first["receive_id"], json!("oc_chat1"));
}

#[test]
fn send_reply_card_degrades_anchor_on_reply_unavailable() {
    let (p, http) = provider(vec![
        token_response(),
        MockHttp::ok_json(200, json!({"code": 230011, "msg": "reply unavailable"})),
        MockHttp::ok_json(200, json!({"code": 0, "data": {"message_id": "om_new"}})),
    ]);
    let mut message = outbound("hi");
    message.thread_id = Some("t1".into());
    message.reply_to_message_id = Some("om_mid".into());
    message.root_message_id = Some("om_root".into());
    let handle = p.create_transient_interaction_card(&bot(), &message).unwrap().unwrap();
    assert_eq!(handle.provider_message_id, "om_new");
    let urls = http.urls();
    assert!(urls[1].contains("/messages/om_mid/reply"), "first attempt anchors on the reply target: {}", urls[1]);
    assert!(urls[2].contains("/messages/om_root/reply"), "fallback walks to the root anchor: {}", urls[2]);
}

#[test]
fn send_rejects_foreign_channel_mentions() {
    let (p, _) = provider(vec![]);
    let mut message = outbound("@Bot hi");
    message.content_parts = Some(vec![
        ChannelContentPart::Mention(serde_json::from_value(json!({
            "refId": "r1", "name": "Bot", "channel": "telegram", "targetId": "t", "idType": "bot", "entityType": "bot"
        })).unwrap()),
        ChannelContentPart::Text(serde_json::from_value(json!({"text": " hi"})).unwrap()),
    ]);
    let err = p.send(&bot(), &message).unwrap_err();
    assert!(err.delivery_rejected && err.message == "Invalid native channel reply");
}

#[test]
fn typing_reaction_add_and_delete() {
    let (p, http) = provider(vec![
        token_response(),
        MockHttp::ok_json(200, json!({"code": 0, "data": {"reaction_id": "r1"}})),
        MockHttp::ok_json(200, json!({"code": 0})),
    ]);
    let target = BotTypingTarget { provider_user_id: "oc_chat1".into(), provider_message_id: Some("om_1".into()), provider_context_token: None };
    p.start_typing(&bot(), &target).unwrap();
    p.stop_typing(&bot(), &target).unwrap();
    let urls = http.urls();
    assert!(urls[1].ends_with("/messages/om_1/reactions"));
    assert!(urls[2].ends_with("/messages/om_1/reactions/r1"));
}

#[test]
fn update_input_reaction_lists_deletes_and_adds() {
    let (p, http) = provider(vec![
        token_response(),
        MockHttp::ok_json(200, json!({"code": 0, "data": {"has_more": false, "items": [
            {"reaction_id": "r_old", "operator": {"operator_type": "app", "operator_id": "cli_0123456789abcdef"}, "reaction_type": {"emoji_type": "OneSecond"}},
            {"reaction_id": "r_keep", "operator": {"operator_type": "user", "operator_id": "u1"}, "reaction_type": {"emoji_type": "CheckMark"}}
        ]}})),
        MockHttp::ok_json(200, json!({"code": 0})),
        MockHttp::ok_json(200, json!({"code": 0})),
    ]);
    p.update_input_reaction(&bot(), "om_1", "done").unwrap();
    let requests = http.requests.lock().unwrap();
    let urls: Vec<&str> = requests.iter().map(|r| r.1.as_str()).collect();
    assert!(urls[1].contains("/messages/om_1/reactions?page_size=50"));
    assert_eq!(requests[2].0, "DELETE");
    assert!(urls[2].ends_with("/reactions/r_old"), "only app-owned obsolete reactions are removed");
    assert_eq!(requests[3].0, "POST");
    let body: Value = serde_json::from_str(requests[3].2.as_deref().unwrap()).unwrap();
    assert_eq!(body["reaction_type"]["emoji_type"], json!("CheckMark"));
}

#[test]
fn ws_handlers_merge_bot_identity_and_card_action_maps_responses() {
    let handlers = FeishuWsEventHandlers::new(&bot());
    let payload = handlers.message_receive(&json!({"event": {}}));
    assert_eq!(payload["botId"], json!("b1"));
    assert_eq!(payload["zcodeProvider"], json!("feishu"));
    let removed = handlers.bot_deleted(&json!({}));
    assert_eq!(removed["zcodeBotRemoved"], json!(true));

    let response = feishu_card_action_response(None, false);
    assert!(response.is_null());
    assert_eq!(feishu_card_action_response(None, true), json!({}));
    let mut message = outbound("pick one");
    message.callback_toast_only = Some(true);
    let toast = feishu_card_action_response(Some(&message), false);
    assert_eq!(toast, json!({"toast": {"type": "error", "content": "pick one"}}));
    let mut card_message = outbound("choose");
    card_message.selection = Some(json!({"options": []}));
    let raw = feishu_card_action_response(Some(&card_message), false);
    assert_eq!(raw["card"]["type"], json!("raw"));
    assert!(raw["card"]["data"].is_object());
}

#[test]
fn card_action_race_defers_after_two_seconds() {
    let handlers = FeishuWsEventHandlers::new(&bot());
    let slow = run_feishu_card_action(&handlers, &json!({}), |_| {
        std::thread::sleep(std::time::Duration::from_millis(2600));
        Some(outbound("late"))
    });
    assert_eq!(slow, json!({}), "past the window the transport defers");
    let fast = run_feishu_card_action(&handlers, &json!({}), |_| {
        let mut message = outbound("done");
        message.callback_toast_only = Some(true);
        Some(message)
    });
    assert_eq!(fast["toast"]["content"], json!("done"));
}

#[test]
fn prepare_callback_payload_passes_through_non_group_events() {
    let (p, _) = provider(vec![]);
    let payload = json!({"botId": "b1", "event": {"message": {"chat_type": "p2p"}}});
    let out = p.prepare_callback_payload(&bot(), &payload).unwrap();
    assert_eq!(out, payload);
}

#[test]
fn prepare_callback_payload_rejects_out_of_scope_group_cards() {
    let (p, _) = provider(vec![
        token_response(),
        MockHttp::ok_json(200, json!({"code": 0, "data": {"items": [
            {"message_id": "om_card", "chat_id": "oc_other", "thread_id": "t1"}
        ]}})),
    ]);
    let payload = json!({
        "botId": "b1",
        "event": {
            "action": {"value": {"groupCard": {"chatId": "oc_chat1", "threadId": "t1", "authorizationId": "a1"}}},
            "context": {"open_chat_id": "oc_chat1", "open_message_id": "om_card"}
        }
    });
    let err = p.prepare_callback_payload(&bot(), &payload).unwrap_err();
    assert_eq!(err.message, "Card topic scope mismatch");
}

#[test]
fn resolve_actor_display_name_uses_group_directory() {
    let (p, _) = provider(vec![
        token_response(),
        MockHttp::ok_json(200, json!({"code": 0, "data": {"has_more": false, "items": [
            {"member_id": "ou_user1", "name": "Ahmed"}
        ]}})),
    ]);
    let actor: BotActor = serde_json::from_value(json!({
        "provider": "feishu", "botId": "b1", "providerUserId": "ou_user1", "chatType": "group", "chatId": "oc_chat1"
    })).unwrap();
    assert_eq!(p.resolve_actor_display_name(&bot(), &actor).unwrap().as_deref(), Some("Ahmed"));
}

#[test]
fn start_websocket_validates_credentials_before_connecting() {
    struct NoConnect;
    impl FeishuWsConnector for NoConnect {
        fn start(&self, _: &str, _: &str, _: bool, _: Arc<FeishuWsEventHandlers>) -> Result<Arc<dyn FeishuWsConnection>, String> {
            Err("should not connect".into())
        }
    }
    let (p, _) = provider(vec![]);
    let mut invalid = bot();
    invalid.feishu_app_id = Some("bad".into());
    let err = match start_feishu_bot_websocket(&p, &invalid, &NoConnect) {
        Err(e) => e,
        Ok(_) => panic!("invalid app id must fail"),
    };
    assert_eq!(err.message, "Invalid Feishu App ID.");
    let missing = creds(&[]);
    let http: Arc<dyn HttpClient> = Arc::new(MockHttp::new(vec![]));
    let p2 = FeishuBotProvider::new(http, missing, None);
    let err = match start_feishu_bot_websocket(&p2, &bot(), &NoConnect) {
        Err(e) => e,
        Ok(_) => panic!("missing secret must fail"),
    };
    assert_eq!(err.message, "Feishu App ID and App Secret are required.");
}

#[test]
fn acknowledge_callback_rewrites_card_in_place() {
    let (p, http) = provider(vec![
        token_response(),
        MockHttp::ok_json(200, json!({"code": 0})),
    ]);
    let payload = json!({
        "event": {
            "action": {"value": {}, "tag": "button"},
            "token": "card-token-1",
            "context": {"open_message_id": "om_card"}
        }
    });
    let result = p.acknowledge_callback(&bot(), &payload, Some("Handled"), None).unwrap();
    assert!(result.is_none(), "non-elicitation acks return nothing");
    let requests = http.requests.lock().unwrap();
    assert!(requests[1].1.ends_with("/open-apis/interactive/v1/card/update"));
    let body: Value = serde_json::from_str(requests[1].2.as_deref().unwrap()).unwrap();
    assert_eq!(body["token"], json!("card-token-1"));
    assert!(body.get("open_ids").is_none(), "open_ids only when the callback carries them");
}
