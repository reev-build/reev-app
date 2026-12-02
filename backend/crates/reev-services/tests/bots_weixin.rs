use std::sync::{Arc, Mutex};

use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use reev_services::bots_providers::{BotProviderAdapter, BotTypingTarget, CredentialLoader};
use reev_services::bots_types::{BotAllowedCommands, BotConfig, BotCurrentOptions, BotInboundAttachment, BotOutboundMessage};
use reev_services::bots_weixin::*;
use reev_services::oauth_providers::{FullHttpResponse, HttpClient, HttpRequest, HttpResponse};
use serde_json::{json, Value};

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

fn loader(token: &str) -> CredentialLoader {
    let token = token.to_string();
    Arc::new(move |_| Ok(Some(token.clone())))
}

fn bot(credential_ref: Option<&str>) -> BotConfig {
    BotConfig {
        id: "b1".into(),
        name: "wx".into(),
        provider: "weixin".into(),
        enabled: true,
        credential_ref: credential_ref.map(str::to_string),
        webhook_secret_ref: None,
        webhook_url: None,
        webhook_auth_header_name: None,
        feishu_app_id: None,
        provider_user_id: Some("bot-user".into()),
        display_name: None,
        allowed_workspaces: vec![],
        allowed_commands: BotAllowedCommands {
            status: true, new: true, workspace: true, model: true, mode: None,
            thought_level: true, sandbox_mode: None, approval_policy: None, cli: None, reply: true,
        },
        current_options: BotCurrentOptions::default(),
        reply_mode: "auto".into(),
    }
}

fn outbound(text: &str) -> BotOutboundMessage {
    BotOutboundMessage {
        trace: None, content_parts: None, group_card: None, thread_id: None, conversation_thread_id: None,
        root_message_id: None, bot_id: "b1".into(), provider: "weixin".into(), provider_user_id: "user-1".into(),
        text: text.into(), locale: None, selection: None, elicitation: None, provider_context_token: None,
        callback_toast_only: None, administrator_attention: None, reply_to_message_id: None,
        mentioned_user_ids: None, delivery_id: None, group_task_id: None, group_source_command_id: None,
    }
}

#[test]
fn aes_key_parsing_hex_base64_and_base64_of_hex() {
    let hex32 = "0123456789abcdef0123456789abcdef";
    let key = parse_weixin_aes_key(hex32).unwrap();
    assert_eq!(key[0], 0x01);
    let raw_b64 = B64.encode(key);
    assert_eq!(parse_weixin_aes_key(&raw_b64).unwrap(), key);
    let hex_b64 = B64.encode(hex32);
    assert_eq!(parse_weixin_aes_key(&hex_b64).unwrap(), key);
    assert!(parse_weixin_aes_key("not-a-key").is_none());
    assert!(parse_weixin_aes_key("0123").is_none());
}

#[test]
fn cdn_media_decrypt_round_trip_and_pkcs7() {
    use cipher::{generic_array::GenericArray, BlockEncrypt, KeyInit};
    let key_hex = "0123456789abcdef0123456789abcdef";
    let key = parse_weixin_aes_key(key_hex).unwrap();
    let plain = b"hello weixin cdn"; // 16 bytes
    assert_eq!(plain.len(), 16);
    // real CDN payloads are PKCS7-padded: one full block of 0x10 follows
    let mut padded = plain.to_vec();
    padded.extend([0x10u8; 16]);
    let cipher = aes::Aes128::new(GenericArray::from_slice(&key));
    let mut data = padded.clone();
    for chunk in data.chunks_exact_mut(16) {
        cipher.encrypt_block(GenericArray::from_mut_slice(chunk));
    }
    let decrypted = decrypt_weixin_cdn_media(&data, key_hex).unwrap();
    assert_eq!(decrypted, plain);
    // wrong length and bad padding are errors, not panics
    assert!(decrypt_weixin_cdn_media(&data[..8], key_hex).is_err());
    assert!(decrypt_weixin_cdn_media(&data, "bad-key").is_err());
}

#[test]
fn outbound_text_normalizes_to_crlf() {
    assert_eq!(build_weixin_text("a\nb\r\nc\rd"), "a\r\nb\r\nc\r\nd");
    assert_eq!(build_weixin_text("plain"), "plain");
}

#[test]
fn attachment_item_image_media_and_aes_metadata() {
    let item = json!({
        "image_item": {
            "media": { "full_url": "https://cdn/pic", "aes_key": "k", "mid_size": 1234 }
        }
    });
    let a = read_weixin_attachment_item(&item, 0).unwrap();
    assert_eq!(a.kind, "image");
    assert_eq!(a.filename, "weixin-image-1.jpg");
    assert_eq!(a.mime_type, "image/jpeg");
    assert_eq!(a.download_url.as_deref(), Some("https://cdn/pic"));
    // media 是对象，不能作为字符串资源标识；id 回落到 download_url
    assert_eq!(a.provider_file_id, None);
    assert_eq!(a.id, "https://cdn/pic");
    assert_eq!(a.size_bytes, Some(1234.0));
    assert_eq!(a.provider_metadata.as_ref().unwrap().get("weixinAesKey").map(String::as_str), Some("k"));

    // text-only items never become attachments
    let text_item = json!({ "type": 1, "text_item": { "text": "hi" } });
    assert!(read_weixin_attachment_item(&text_item, 0).is_none());

    // file_item with explicit ids
    let file_item = json!({ "file_item": { "file_id": "f1", "url": "https://cdn/f", "file_name": "doc.pdf", "size": 42 } });
    let f = read_weixin_attachment_item(&file_item, 1).unwrap();
    assert_eq!((f.kind.as_str(), f.filename.as_str(), f.mime_type.as_str()), ("file", "doc.pdf", "application/octet-stream"));
    assert_eq!(f.provider_file_id.as_deref(), Some("f1"));
    // items without any locator are dropped
    assert!(read_weixin_attachment_item(&json!({ "video_item": {} }), 0).is_none());
}

#[test]
fn text_reading_direct_item_list_and_inner() {
    let direct = json!({ "text": "hello" });
    assert_eq!(read_weixin_text(direct.as_object().unwrap()), "hello");
    let list = json!({ "item_list": [ { "text_item": { "text": "one" } }, { "text": "two" }, { "type": 9 } ] });
    assert_eq!(read_weixin_text(list.as_object().unwrap()), "one\ntwo");
    let inner = json!({ "msg": { "text": "inner-text" } });
    assert_eq!(read_weixin_text(inner.as_object().unwrap()), "inner-text");
}

#[test]
fn inbound_message_filters_and_actor_shape() {
    // bot echo (message_type=2) is dropped
    let echo = json!({ "message_type": 2, "text": "x", "from_user_id": "u" });
    assert!(build_weixin_inbound_message("b1", echo.as_object().unwrap()).is_none());
    // no text, no attachments -> dropped
    let empty = json!({ "from_user_id": "u" });
    assert!(build_weixin_inbound_message("b1", empty.as_object().unwrap()).is_none());
    // missing user -> dropped
    let nouser = json!({ "text": "hi" });
    assert!(build_weixin_inbound_message("b1", nouser.as_object().unwrap()).is_none());

    let group = json!({
        "from_user_id": "u1", "room": "room-9", "nickname": "Nick",
        "item_list": [ { "text_item": { "text": "hi there" } } ],
        "msgid": 12345, "context_token": "ctx"
    });
    let m = build_weixin_inbound_message("b1", group.as_object().unwrap()).unwrap();
    assert_eq!(m.text, "hi there");
    assert_eq!(m.actor.provider, "weixin");
    assert_eq!(m.actor.chat_type, "group");
    assert_eq!(m.actor.chat_id.as_deref(), Some("room-9"));
    assert_eq!(m.actor.display_name.as_deref(), Some("Nick"));
    assert_eq!(m.actor.provider_message_id.as_deref(), Some("12345"));
    assert_eq!(m.actor.provider_context_token.as_deref(), Some("ctx"));

    let private = json!({ "from_user_id": "u1", "text": "yo" });
    let p = build_weixin_inbound_message("b1", private.as_object().unwrap()).unwrap();
    assert_eq!(p.actor.chat_type, "private");
    assert!(p.actor.chat_id.is_none());
}

#[test]
fn get_updates_parses_and_keeps_buf() {
    let payload = json!({
        "ret": 0,
        "data": {
            "msgs": [
                { "from_user_id": "u1", "text": "hello", "msgid": "m1" },
                { "message_type": 2, "text": "echo", "from_user_id": "u2" }
            ]
        }
    });
    let http = MockHttp::new(vec![MockHttp::ok_json(200, payload)]);
    let result = get_weixin_updates(&http, &loader("tok"), &bot(Some("cred")), Some("old-buf")).unwrap();
    assert_eq!(result.raw_message_count, 2);
    assert_eq!(result.raw_message_diagnostics.len(), 2);
    assert_eq!(result.messages.len(), 1);
    assert_eq!(result.messages[0].text, "hello");
    assert_eq!(result.buf.as_deref(), Some("old-buf")); // no new buf -> previous kept
    let (method, url, body) = &http.requests.lock().unwrap()[0];
    assert_eq!(method, "POST");
    assert_eq!(url, "https://ilinkai.weixin.qq.com/ilink/bot/getupdates");
    let sent: Value = serde_json::from_str(body.as_deref().unwrap()).unwrap();
    assert_eq!(sent["base_info"]["channel_version"], "2.0.0");
    assert_eq!(sent["get_updates_buf"], "old-buf");
}

#[test]
fn request_json_error_shapes() {
    let http = MockHttp::new(vec![MockHttp::ok_json(200, json!({ "ret": 100, "errmsg": "bad token" }))]);
    let err = get_weixin_updates(&http, &loader("tok"), &bot(Some("cred")), None).unwrap_err();
    assert_eq!(err, "Weixin iLink /getupdates failed: bad token");

    let http2 = MockHttp::new(vec![MockHttp::ok_json(500, json!({}))]);
    let err2 = get_weixin_updates(&http2, &loader("tok"), &bot(Some("cred")), None).unwrap_err();
    assert_eq!(err2, "Weixin iLink /getupdates failed: HTTP 500");

    // missing token fails before any request
    let http3 = MockHttp::new(vec![MockHttp::ok_json(200, json!({ "ret": 0 }))]);
    let err3 = get_weixin_updates(&http3, &loader("tok"), &bot(None), None).unwrap_err();
    assert_eq!(err3, "Weixin iLink bot token is missing. Scan the Weixin login QR code first.");
    assert!(http3.requests.lock().unwrap().is_empty());
}

#[test]
fn provider_test_send_and_typing() {
    let provider = WeixinBotProvider::new(
        Arc::new(MockHttp::new(vec![MockHttp::ok_json(200, json!({ "ret": 0, "typing_ticket": "tt" }))])),
        loader("tok"),
    );
    let mut disabled = bot(Some("cred"));
    disabled.enabled = false;
    assert_eq!(provider.test(&disabled).unwrap().message, "Weixin bot is disabled.");
    let no_cred = bot(None);
    assert!(!provider.test(&no_cred).unwrap().ok);
    let ok = provider.test(&bot(Some("cred"))).unwrap();
    assert!(ok.ok && ok.message == "Weixin iLink API is reachable.");

    // send posts msg.item_list with CRLF text
    let send_http = Arc::new(MockHttp::new(vec![MockHttp::ok_json(200, json!({ "ret": 0 }))]));
    let sender = WeixinBotProvider::new(send_http.clone(), loader("tok"));
    let mut msg = outbound("line1\nline2");
    msg.provider_context_token = Some("ctx".into());
    sender.send(&bot(Some("cred")), &msg).unwrap();
    let (_, url, body) = &send_http.requests.lock().unwrap()[0];
    assert_eq!(url, "https://ilinkai.weixin.qq.com/ilink/bot/sendmessage");
    let sent: Value = serde_json::from_str(body.as_deref().unwrap()).unwrap();
    assert_eq!(sent["msg"]["to_user_id"], "user-1");
    assert_eq!(sent["msg"]["from_user_id"], "bot-user");
    assert_eq!(sent["msg"]["message_type"], 2);
    assert_eq!(sent["msg"]["message_state"], 2);
    assert_eq!(sent["msg"]["context_token"], "ctx");
    assert_eq!(sent["msg"]["item_list"][0]["text_item"]["text"], "line1\r\nline2");
    assert!(sent["msg"]["client_id"].as_str().unwrap().starts_with("zcode-weixin-"));

    // send_typing: getconfig returns ticket -> sendtyping fires
    let typing_http = Arc::new(MockHttp::new(vec![MockHttp::ok_json(200, json!({ "ret": 0, "typing_ticket": "tt" }))]));
    let typer = WeixinBotProvider::new(typing_http.clone(), loader("tok"));
    let target = BotTypingTarget { provider_user_id: "user-1".into(), provider_message_id: None, provider_context_token: None };
    typer.send_typing(&bot(Some("cred")), &target).unwrap();
    let requests = typing_http.requests.lock().unwrap();
    assert_eq!(requests.len(), 2);
    assert!(requests[0].1.ends_with("/getconfig"));
    assert!(requests[1].1.ends_with("/sendtyping"));
    let typing_body: Value = serde_json::from_str(requests[1].2.as_deref().unwrap()).unwrap();
    assert_eq!(typing_body["typing_ticket"], "tt");
    assert_eq!(typing_body["status"], 1);
    drop(requests);

    // no ticket -> only the getconfig call
    let quiet_http = Arc::new(MockHttp::new(vec![MockHttp::ok_json(200, json!({ "ret": 0 }))]));
    let quiet = WeixinBotProvider::new(quiet_http.clone(), loader("tok"));
    quiet.send_typing(&bot(Some("cred")), &target).unwrap();
    assert_eq!(quiet_http.requests.lock().unwrap().len(), 1);
}

#[test]
fn download_attachment_decrypts_cdn_bytes() {
    use cipher::{generic_array::GenericArray, BlockEncrypt, KeyInit};
    let key_hex = "0123456789abcdef0123456789abcdef";
    let key = parse_weixin_aes_key(key_hex).unwrap();
    let cipher = aes::Aes128::new(GenericArray::from_slice(&key));
    // two blocks of plaintext + one full PKCS7 padding block
    let mut data = b"0123456789abcdef0123456789abcdef".to_vec();
    data.extend([0x10u8; 16]);
    for chunk in data.chunks_exact_mut(16) {
        cipher.encrypt_block(GenericArray::from_mut_slice(chunk));
    }
    let http = Arc::new(MockHttp::new(vec![Ok(FullHttpResponse { status: 200, headers: vec![], body: data.to_vec() })]));
    let provider = WeixinBotProvider::new(http, loader("tok"));
    let mut metadata = std::collections::BTreeMap::new();
    metadata.insert("weixinAesKey".to_string(), key_hex.to_string());
    let attachment = BotInboundAttachment {
        id: "a1".into(), kind: "image".into(), filename: "p.jpg".into(), mime_type: "image/jpeg".into(),
        size_bytes: None, provider_file_id: None, download_url: Some("https://cdn/x".into()),
        data_base64: None, local_path: None, provider_metadata: Some(metadata),
    };
    let (_, bytes) = provider.download_attachment(&bot(Some("cred")), &attachment, None).unwrap().unwrap();
    assert_eq!(bytes, b"0123456789abcdef0123456789abcdef");

    // no AES key or no URL -> None without any request
    let mut bare = attachment.clone();
    bare.provider_metadata = None;
    assert!(provider.download_attachment(&bot(Some("cred")), &bare, None).unwrap().is_none());
}

#[test]
fn parse_callback_requires_bot_id() {
    let provider = WeixinBotProvider::new(Arc::new(MockHttp::new(vec![])), loader("tok"));
    let no_bot = json!({ "msgs": [ { "from_user_id": "u", "text": "hi" } ] });
    assert!(provider.parse_callback(&no_bot).is_empty());
    let with_bot = json!({ "botId": "b1", "msgs": [ { "from_user_id": "u", "text": "hi" } ] });
    let parsed = provider.parse_callback(&with_bot);
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].bot_id, "b1");
    assert!(provider.parse_callback(&json!("nope")).is_empty());
}

#[test]
fn registration_begin_poll_and_status_normalization() {
    // begin
    let begin_http = MockHttp::new(vec![MockHttp::ok_json(200, json!({
        "ret": 0, "qrcode": "qr-1", "qrcode_img_content": "https://qr/img", "expires_in": 60
    }))]);
    let begin = begin_weixin_registration(&begin_http).unwrap();
    assert_eq!((begin.qr_code.as_str(), begin.qr_url.as_str(), begin.interval), ("qr-1", "https://qr/img", 3));
    assert!(begin.expires_at > 0);
    let (method, url, _) = &begin_http.requests.lock().unwrap()[0];
    assert_eq!(method, "GET");
    assert_eq!(url, "https://ilinkai.weixin.qq.com/ilink/bot/get_bot_qrcode?bot_type=3");

    // missing qrcode -> error
    let bad_http = MockHttp::new(vec![MockHttp::ok_json(200, json!({ "ret": 0 }))]);
    assert_eq!(begin_weixin_registration(&bad_http).unwrap_err(), "Weixin login did not return a QR code.");

    // poll success with data wrapper merge
    let success_http = MockHttp::new(vec![MockHttp::ok_json(200, json!({
        "ret": 0, "data": { "status": 2, "bot_token": "bt", "ilink_bot_id": "ib" }
    }))]);
    match poll_weixin_registration(&success_http, "qr 1").unwrap() {
        WeixinRegistrationPoll::Success { bot_token, bot_id } => {
            assert_eq!((bot_token.as_str(), bot_id.as_deref()), ("bt", Some("ib")));
        }
        other => panic!("expected success, got {other:?}"),
    }
    // qr code is percent-encoded in the request path
    assert!(success_http.requests.lock().unwrap()[0].1.contains("qrcode=qr%201"));

    // numeric statuses: 1 scanned, 3 expired
    let scanned_http = MockHttp::new(vec![MockHttp::ok_json(200, json!({ "ret": 0, "status": 1 }))]);
    assert!(matches!(poll_weixin_registration(&scanned_http, "q").unwrap(), WeixinRegistrationPoll::Scanned { .. }));
    let expired_http = MockHttp::new(vec![MockHttp::ok_json(200, json!({ "ret": 0, "status": 3 }))]);
    assert!(matches!(poll_weixin_registration(&expired_http, "q").unwrap(), WeixinRegistrationPoll::Expired { .. }));

    // string status success without token -> error
    let notoken_http = MockHttp::new(vec![MockHttp::ok_json(200, json!({ "ret": 0, "status": "confirmed" }))]);
    match poll_weixin_registration(&notoken_http, "q").unwrap() {
        WeixinRegistrationPoll::Error { message } => {
            assert_eq!(message.as_deref(), Some("Weixin login succeeded but did not return bot_token."));
        }
        other => panic!("expected error, got {other:?}"),
    }

    // transport timeout reads as pending, never as failure
    let timeout_http = MockHttp::new(vec![Err("https://x: Network Error: timed out reading response".to_string())]);
    assert!(matches!(poll_weixin_registration(&timeout_http, "q").unwrap(), WeixinRegistrationPoll::Pending { .. }));

    // ret != 0 surfaces errmsg
    let fail_http = MockHttp::new(vec![MockHttp::ok_json(200, json!({ "ret": -1, "errmsg": "boom" }))]);
    assert_eq!(poll_weixin_registration(&fail_http, "q").unwrap_err(), "boom");
}
