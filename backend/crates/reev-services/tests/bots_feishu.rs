use reev_services::bots_feishu::*;
use reev_services::bots_types::ChannelContentPart;
use reev_services::oauth_providers::{FullHttpResponse, HttpClient, HttpRequest, HttpResponse};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

struct MockHttp {
    responses: Mutex<Vec<String>>,
    requests: Mutex<Vec<(String, Option<String>)>>,
}
impl MockHttp {
    fn new(bodies: Vec<Value>) -> Arc<Self> {
        Arc::new(Self { responses: Mutex::new(bodies.into_iter().map(|v| v.to_string()).collect()), requests: Mutex::new(vec![]) })
    }
}
impl HttpClient for MockHttp {
    fn send(&self, _: HttpRequest) -> Result<HttpResponse, String> {
        unimplemented!()
    }
    fn send_full(&self, req: HttpRequest) -> Result<FullHttpResponse, String> {
        self.requests.lock().unwrap().push((req.url.clone(), req.body.clone()));
        let mut g = self.responses.lock().unwrap();
        let body = if g.len() > 1 { g.remove(0) } else { g.first().cloned().unwrap_or_else(|| "null".into()) };
        Ok(FullHttpResponse { status: 200, headers: vec![], body: body.into_bytes() })
    }
}

fn mention(key: &str, open_id: Option<&str>, name: Option<&str>) -> Value {
    let mut m = json!({"key": key});
    if let Some(id) = open_id {
        m["id"] = json!({"open_id": id});
    }
    if let Some(n) = name {
        m["name"] = json!(n);
    }
    m
}

#[test]
fn group_message_sender_rules() {
    let none = json!([]);
    // unknown sender types are dropped; empty botOpenId too
    assert!(read_group_message("hi", &none, "ou_bot", "stranger", None).is_none());
    assert!(read_group_message("hi", &none, "", "user", None).is_none());
    // bot senders: own echo and missing identity are filtered, other bots pass
    assert!(read_group_message("hi", &none, "ou_bot", "app", Some("ou_bot")).is_none());
    assert!(read_group_message("hi", &none, "ou_bot", "bot", None).is_none());
    assert!(read_group_message("hi", &none, "ou_bot", "bot", Some("ou_other")).is_some());
    assert!(is_feishu_bot_sender("app") && is_feishu_bot_sender("bot") && !is_feishu_bot_sender("user"));
}

#[test]
fn group_message_mentions_and_command_text() {
    // mention tokenization preserves text order; text renders @name
    let mentions = json!([mention("@_user_1", Some("ou_alice"), Some("Alice")), mention("@_user_2", Some("ou_bot"), Some("Bot"))]);
    let m = read_group_message("@_user_2 please ask @_user_1 now", &mentions, "ou_bot", "user", None).unwrap();
    assert!(m.mentioned_bot);
    assert_eq!(m.text, "@Bot please ask @Alice now");
    // leading self wake mention is stripped only from the command copy
    assert_eq!(m.command_text, "please ask @Alice now");
    let parts = m.content_parts.as_ref().unwrap();
    assert_eq!(parts.len(), 4);
    match &parts[0] {
        ChannelContentPart::Mention(p) => assert_eq!((p.ref_id.as_str(), p.target_id.as_str(), p.channel.as_str()), ("m2", "ou_bot", "feishu")),
        _ => panic!("expected mention"),
    }
    match &parts[2] {
        ChannelContentPart::Mention(p) => assert_eq!((p.ref_id.as_str(), p.name.as_str()), ("m1", "Alice")),
        _ => panic!("expected mention"),
    }

    // non-open_id mention becomes a plain text token; no mention parts -> contentParts omitted
    let mentions = json!([mention("@_user_1", None, Some("Alice"))]);
    let m = read_group_message("hi @_user_1!", &mentions, "ou_bot", "user", None).unwrap();
    assert!(!m.mentioned_bot && m.content_parts.is_none());
    assert_eq!(m.text, "hi @Alice!");

    // no mentions at all
    let m = read_group_message("  plain  ", &json!([]), "ou_bot", "user", None).unwrap();
    assert_eq!((m.text.as_str(), m.command_text.as_str(), m.mentioned_bot), ("plain", "plain", false));

    // a nameless non-bot mention creates no token at all, so the raw key survives
    let mentions = json!([mention("@_user_1", Some("ou_alice"), None)]);
    let m = read_group_message("@_user_1 x", &mentions, "ou_bot", "user", None).unwrap();
    assert_eq!(m.text, "@_user_1 x");
}

#[test]
fn group_card_text_and_control_detection() {
    let card = json!({
        "header": {"title": {"text": "Title"}},
        "elements": [
            {"text": "line one"},
            {"content": "line two"},
            {"elements": [{"text": "nested"}]},
            {"tag": "button", "text": "Do not read me as speech", "value": {"approve": true}}
        ]
    });
    // button text is still card text (read), but control structure marks the card
    let text = read_group_card_text(&card);
    assert!(text.contains("Title") && text.contains("line one") && text.contains("line two") && text.contains("nested"));
    assert!(is_group_control_card(&card));
    assert!(!is_group_control_card(&json!({"elements": [{"text": "hi"}]})));
    // "value" subtrees never mark a control card
    assert!(!is_group_control_card(&json!({"value": {"tag": "button"}})));
    assert!(is_group_control_card(&json!({"tag": "select_person"})) && is_group_control_card(&json!({"tag": "multi_select_static"})));

    // conversation card text: at-nodes resolve by open_id, else positionally, else @unknown
    let card = json!({"text": "<at id=\"ou_alice\">Alice</at> and <at id='ou_bob'>Bob</at>"});
    let mentions = json!([mention("@_user_1", Some("ou_alice"), None), mention("@_user_2", Some("ou_bob"), None)]);
    assert_eq!(read_group_conversation_card_text(&card, &mentions), "@_user_1 and @_user_2");
    // positional fallback when counts align but ids differ
    let mentions = json!([mention("@_u1", Some("ou_x"), None), mention("@_u2", Some("ou_y"), None)]);
    assert_eq!(read_group_conversation_card_text(&card, &mentions), "@_u1 and @_u2");
    // count mismatch with unknown id -> @unknown
    let mentions = json!([mention("@_u1", Some("ou_x"), None)]);
    assert_eq!(read_group_conversation_card_text(&card, &mentions), "@unknown and @unknown");
}

#[test]
fn app_registration_begin_and_poll() {
    let http = MockHttp::new(vec![
        json!({"supported_auth_methods": ["client_secret"]}),
        json!({"device_code": "dc1", "verification_uri_complete": "https://accounts.feishu.cn/qr?code=abc&from=old", "user_code": "UC-1", "interval": 3, "expire_in": 120}),
    ]);
    let begin = begin_feishu_app_registration(&*http, "feishu").unwrap();
    assert_eq!(begin.device_code, "dc1");
    assert_eq!(begin.qr_url, "https://accounts.feishu.cn/qr?code=abc&from=sdk&source=node-sdk%2Fzcode&tp=sdk");
    assert_eq!((begin.user_code.as_str(), begin.interval, begin.poll_domain.as_deref()), ("UC-1", 3, Some("feishu")));
    let reqs = http.requests.lock().unwrap();
    assert!(reqs[0].0.starts_with("https://accounts.feishu.cn/oauth/v1/app/registration"));
    assert_eq!(reqs[0].1.as_deref(), Some("action=init"));
    assert_eq!(reqs[1].1.as_deref(), Some("action=begin&archetype=PersonalAgent&auth_method=client_secret&request_user_info=open_id"));
    drop(reqs);

    // unsupported environment
    let http = MockHttp::new(vec![json!({"supported_auth_methods": ["qr"]})]);
    assert_eq!(begin_feishu_app_registration(&*http, "feishu").unwrap_err(), "Current Feishu environment does not support client_secret registration.");
    // no device code
    let http = MockHttp::new(vec![json!({"supported_auth_methods": ["client_secret"]}), json!({})]);
    assert_eq!(begin_feishu_app_registration(&*http, "feishu").unwrap_err(), "Feishu app registration did not return a device code.");

    // poll: lark switch, success with app name fallbacks, slow_down, denied, expired, error
    let http = MockHttp::new(vec![json!({"user_info": {"tenant_brand": "lark"}})]);
    let p = poll_feishu_app_registration(&*http, "dc", None, None).unwrap();
    assert_eq!((p.status.as_str(), p.interval, p.domain.as_str(), p.poll_domain.as_deref()), ("pending", Some(0), "lark", Some("lark")));

    let http = MockHttp::new(vec![json!({"client_id": "cli_1", "client_secret": "s3cr3t", "client_name": "  Reev App ", "user_info": {"open_id": "ou_me", "tenant_brand": "feishu"}})]);
    let p = poll_feishu_app_registration(&*http, "dc", None, None).unwrap();
    assert_eq!((p.status.as_str(), p.app_id.as_deref(), p.app_secret.as_deref()), ("success", Some("cli_1"), Some("s3cr3t")));
    assert_eq!((p.app_name.as_deref(), p.open_id.as_deref(), p.domain.as_str()), (Some("Reev App"), Some("ou_me"), "feishu"));

    let http = MockHttp::new(vec![json!({"error": "slow_down"})]);
    assert_eq!(poll_feishu_app_registration(&*http, "dc", None, None).unwrap().interval, Some(10));
    let http = MockHttp::new(vec![json!({})]);
    assert_eq!(poll_feishu_app_registration(&*http, "dc", None, None).unwrap().interval, Some(5));
    let http = MockHttp::new(vec![json!({"error": "access_denied"})]);
    assert_eq!(poll_feishu_app_registration(&*http, "dc", None, None).unwrap().status, "access_denied");
    let http = MockHttp::new(vec![json!({"error": "expired_token"})]);
    assert_eq!(poll_feishu_app_registration(&*http, "dc", None, None).unwrap().status, "expired");
    let http = MockHttp::new(vec![json!({"error": "server_error", "error_description": "boom"})]);
    let p = poll_feishu_app_registration(&*http, "dc", None, None).unwrap();
    assert_eq!((p.status.as_str(), p.message.as_deref()), ("error", Some("server_error: boom")));
}
