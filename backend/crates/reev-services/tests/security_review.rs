//! Security-review regression tests for the bots/providers/oauth lane.
use reev_services::bots_providers::{constant_time_secret_eq, redact_secret, BotProviderAdapter, WebhookBotProvider};
use reev_services::bots_types::BotConfig;
use reev_services::oauth_providers::{HttpClient, HttpRequest, HttpResponse};
use serde_json::json;
use std::sync::{Arc, Mutex};

#[test]
fn constant_time_compare_matches_only_exact_secrets() {
    assert!(constant_time_secret_eq("s3cret", "s3cret"));
    assert!(!constant_time_secret_eq("s3cret", "s3cre"));
    assert!(!constant_time_secret_eq("s3cret", "s3cret2"));
    assert!(!constant_time_secret_eq("", "x"));
    assert!(constant_time_secret_eq("", ""));
}

#[test]
fn redact_strips_tokens_from_transport_errors() {
    let err = "connection failed for https://api.telegram.org/bot123:ABC/sendMessage: timeout".to_string();
    let out = redact_secret(err, "123:ABC");
    assert!(!out.contains("123:ABC"));
    assert!(out.contains("***"));
    assert_eq!(redact_secret("unchanged".into(), ""), "unchanged");
}

struct MockHttp {
    requests: Mutex<Vec<HttpRequest>>,
    fail: Option<String>,
}

impl HttpClient for MockHttp {
    fn send(&self, req: HttpRequest) -> Result<HttpResponse, String> {
        self.requests.lock().unwrap().push(req);
        match &self.fail {
            Some(e) => Err(e.clone()),
            None => Ok(HttpResponse { status: 200, body: "{}".into() }),
        }
    }
}

fn webhook_bot(url: Option<&str>) -> BotConfig {
    let v = json!({
        "id": "b1", "name": "hook", "provider": "webhook", "enabled": true,
        "webhookSecretRef": "bot:b1:webhook-secret",
        "allowedWorkspaces": [],
        "allowedCommands": {"status": true, "new": true, "workspace": true, "model": true, "thoughtLevel": true, "reply": true},
        "currentOptions": {}, "replyMode": "assistant_changes",
        "webhookUrl": url,
    });
    serde_json::from_value(v).unwrap()
}

#[test]
fn webhook_url_guard_blocks_private_hosts_and_non_http_schemes() {
    let client = Arc::new(MockHttp { requests: Mutex::new(vec![]), fail: None });
    let p = WebhookBotProvider::new(client.clone(), Arc::new(|_| Ok(Some("sekrit".into()))));
    for url in [
        "http://169.254.169.254/latest/meta-data",
        "http://127.0.0.1:8080/hook",
        "https://localhost/hook",
        "https://printer.local/hook",
        "http://[::1]/hook",
        "http://user:pw@10.0.0.5/hook",
        "gopher://example.com/x",
        "file:///etc/passwd",
    ] {
        let bot = webhook_bot(Some(url));
        let e = p.test(&bot).expect_err(&format!("{url} must be rejected"));
        assert!(e.message.contains("http(s)"), "{url}: {}", e.message);
    }
    assert!(client.requests.lock().unwrap().is_empty(), "no request may leave for a blocked URL");
    let bot = webhook_bot(Some("https://hooks.example.com/in"));
    let r = p.test(&bot).unwrap();
    assert!(r.ok);
    let reqs = client.requests.lock().unwrap();
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0].headers.iter().find(|(k, _)| k == "x-zcode-bot-secret").unwrap().1, "sekrit");
}

#[test]
fn webhook_transport_errors_never_carry_the_secret() {
    let client = Arc::new(MockHttp { requests: Mutex::new(vec![]), fail: Some("dial sekrit failed".into()) });
    let p = WebhookBotProvider::new(client, Arc::new(|_| Ok(Some("sekrit".into()))));
    let bot = webhook_bot(Some("https://hooks.example.com/in"));
    let e = p.test(&bot).unwrap_err();
    assert!(!e.message.contains("sekrit"), "transport error must not leak the secret: {}", e.message);
}
