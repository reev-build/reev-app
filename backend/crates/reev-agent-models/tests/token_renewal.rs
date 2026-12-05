//! A 401/403 in the middle of a turn: one renewal, one more send, and an error that says which of the three
//! things actually happened.
//!
//! The account case is the one that bites: the stored access token still looks valid locally, so nothing refreshes
//! it, the provider refuses it, and without this the turn dies as "authentication failed" and the host's
//! unauthorized path may sign the user out - an hour into a session, looking like the model broke. A refresh
//! endpoint that cannot be reached must not cost the sign-in either.
#![cfg(feature = "auth")]
use reev_agent_auth::error::AuthError;
use reev_agent_auth::manager::{AuthManager, Refresher};
use reev_agent_auth::token::{AccountInfo, MemoryTokenStore, TokenSet};
use reev_agent_core::traits::{ModelClient, ModelEvent, ModelRequest};
use reev_agent_core::types::Message;
use reev_agent_models::auth::{Renewal, TokenSource};
use reev_agent_models::core_adapter::CoreModelClient;
use reev_agent_models::registry_bridge::AuthTokenSource;
use reev_agent_models::directory::ProviderDirectory;
use reev_agent_models::transport::UreqTransport;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

struct Resp { status: u16, body: String }
fn ok(body: String) -> Resp { Resp { status: 200, body } }
fn err(status: u16, body: &str) -> Resp { Resp { status, body: body.into() } }

/// Scripted local server: one response per accepted connection; records (headers, body).
fn serve(resps: Vec<Resp>) -> (String, Arc<Mutex<Vec<(String, Value)>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(vec![]));
    let s2 = seen.clone();
    std::thread::spawn(move || {
        for r in resps {
            let Ok((mut c, _)) = l.accept() else { return };
            let mut buf = vec![];
            let mut tmp = [0u8; 4096];
            let (head_end, clen) = loop {
                let n = match c.read(&mut tmp) { Ok(0) | Err(_) => return, Ok(n) => n };
                buf.extend_from_slice(&tmp[..n]);
                if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    let h = String::from_utf8_lossy(&buf[..p]).to_lowercase();
                    let cl = h.lines().find_map(|l| l.strip_prefix("content-length: ")).and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(0);
                    break (p + 4, cl);
                }
            };
            while buf.len() < head_end + clen {
                match c.read(&mut tmp) { Ok(0) | Err(_) => break, Ok(n) => buf.extend_from_slice(&tmp[..n]) }
            }
            let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
            let body: Value = serde_json::from_slice(&buf[head_end..head_end + clen]).unwrap_or(Value::Null);
            s2.lock().unwrap().push((head, body));
            let out = format!("HTTP/1.1 {} X\r\nConnection: close\r\nContent-Type: text/event-stream\r\n\r\n{}", r.status, r.body);
            let _ = c.write_all(out.as_bytes());
            let _ = c.flush();
        }
    });
    (url, seen)
}

fn openai_stream(text: &str) -> String {
    let ev = |v: Value| format!("data: {v}\n\n");
    format!(
        "{}{}{}",
        ev(json!({"choices":[{"delta":{"content": text},"finish_reason":null}]})),
        ev(json!({"choices":[{"delta":{},"finish_reason":"stop"}],"usage":{"prompt_tokens":5,"completion_tokens":2}})),
        "data: [DONE]\n\n"
    )
}

/// The signed-in account, with the renewal outcome the test chooses. A successful renewal rotates the access token
/// the way a real refresh does, so the retry can be checked for using the new one.
struct SignIn { token: Mutex<String>, outcome: Renewal, renewals: AtomicUsize }
impl SignIn {
    fn new(outcome: Renewal) -> Arc<Self> { Arc::new(Self { token: Mutex::new("at-old".into()), outcome, renewals: AtomicUsize::new(0) }) }
}
impl TokenSource for SignIn {
    fn access_token(&self, _: &str) -> Result<Option<String>, String> { Ok(Some(self.token.lock().unwrap().clone())) }
    fn refresh(&self, _: &str) -> bool { false }
    fn renew(&self, _: &str) -> Renewal {
        self.renewals.fetch_add(1, Ordering::SeqCst);
        if self.outcome == Renewal::Renewed { *self.token.lock().unwrap() = "at-new".into(); }
        self.outcome
    }
}

fn client(url: &str, sign_in: Arc<SignIn>, hook: Arc<AtomicUsize>) -> CoreModelClient {
    client_with(url, sign_in, hook)
}

/// Same client over any token source, so a test can drive the real `AuthTokenSource` end to end.
fn client_with(url: &str, sign_in: Arc<dyn TokenSource>, hook: Arc<AtomicUsize>) -> CoreModelClient {
    // The ChatGPT plan provider, as the directory publishes it for a signed-in account.
    let rule = json!({"providerId":"account:chatgpt-plan","providerName":"ChatGPT plan","config":{
        "builtinModelIds":["gpt-5-codex"],
        "api":{"type":"openai-chat-completions","baseUrl":url},
        "access":{"type":"chatgpt-account","accountType":"chatgpt","entitled":true}}});
    let dir = Arc::new(ProviderDirectory::fixed(vec![rule], None));
    let cm = CoreModelClient::new(dir, Some(sign_in), Arc::new(UreqTransport::new()));
    cm.set_unauthorized_hook(move |_, _| { hook.fetch_add(1, Ordering::SeqCst); });
    cm
}

fn send(cm: &CoreModelClient) -> Result<String, reev_agent_core::traits::ModelError> {
    let mr = ModelRequest {
        session_id: None,
        model: None,
        model_selection: Some(json!({"providerId": "account:chatgpt-plan", "modelId": "gpt-5-codex"})),
        thought_level: Some("enabled".into()),
        system: Some("s".into()),
        messages: vec![Message::user("hi", None)].into(),
        tools: vec![],
    };
    let mut out = String::new();
    cm.stream(&mr, &Arc::new(AtomicBool::new(false)), &mut |e| {
        if let ModelEvent::Text(t) = e { out.push_str(&t) }
    })
    .map(|_| out)
}

/// 401, a renewal that works, and the turn finishes - on the new token, without the host's unauthorized path
/// being touched.
#[test]
fn a_401_is_renewed_once_and_the_turn_succeeds() {
    let (url, seen) = serve(vec![err(401, r#"{"error":{"message":"expired"}}"#), ok(openai_stream("ok"))]);
    let sign_in = SignIn::new(Renewal::Renewed);
    let hook = Arc::new(AtomicUsize::new(0));
    let cm = client(&url, sign_in.clone(), hook.clone());

    assert_eq!(send(&cm).unwrap(), "ok");
    assert_eq!(sign_in.renewals.load(Ordering::SeqCst), 1, "one renewal");
    let s = seen.lock().unwrap();
    assert_eq!(s.len(), 2, "one retry, not a loop");
    assert!(s[0].0.to_lowercase().contains("authorization: bearer at-old"), "{}", s[0].0);
    assert!(s[1].0.to_lowercase().contains("authorization: bearer at-new"), "the retry carries the renewed token: {}", s[1].0);
    drop(s);
    assert_eq!(hook.load(Ordering::SeqCst), 0, "a renewal that worked is not a lost entitlement");
}

/// A 401 again after a renewal that worked is the real thing: the turn ends unauthorized, the host's hook fires
/// once, and there is no third attempt.
#[test]
fn a_second_401_ends_as_unauthorized_without_a_third_try() {
    let (url, seen) = serve(vec![err(401, r#"{"error":{"message":"expired"}}"#), err(401, r#"{"error":{"message":"invalid token"}}"#)]);
    let sign_in = SignIn::new(Renewal::Renewed);
    let hook = Arc::new(AtomicUsize::new(0));
    let cm = client(&url, sign_in.clone(), hook.clone());

    let e = send(&cm).unwrap_err();
    assert_eq!(e.kind, "auth", "the turn ends as an authentication failure");
    assert_eq!(sign_in.renewals.load(Ordering::SeqCst), 1, "still one renewal");
    assert_eq!(seen.lock().unwrap().len(), 2, "two sends, never three");
    assert_eq!(hook.load(Ordering::SeqCst), 1, "the unauthorized path is right to fire here");
}

/// A refresh endpoint that cannot be reached is not the account losing its sign-in: no unauthorized hook, and the
/// error says which of the two happened.
#[test]
fn an_unreachable_refresh_endpoint_does_not_sign_the_account_out() {
    let (url, seen) = serve(vec![err(401, r#"{"error":{"message":"expired"}}"#)]);
    let sign_in = SignIn::new(Renewal::Unreachable);
    let hook = Arc::new(AtomicUsize::new(0));
    let cm = client(&url, sign_in.clone(), hook.clone());

    let e = send(&cm).unwrap_err();
    assert_eq!(e.kind, "auth_renewal", "not the same error as a lost sign-in");
    assert!(e.message.contains("still signed in"), "{}", e.message);
    assert_eq!(sign_in.renewals.load(Ordering::SeqCst), 1);
    assert_eq!(seen.lock().unwrap().len(), 1, "nothing to retry with");
    assert_eq!(hook.load(Ordering::SeqCst), 0, "a network blip must not sign him out");
}

// ---- the real source behind the ChatGPT account: the auth manager, forced to renew ----

/// What the provider's refresh endpoint does, per test.
struct Endpoint(Result<TokenSet, AuthError>);
impl Refresher for Endpoint {
    fn refresh(&self, _old: &TokenSet) -> Result<TokenSet, AuthError> { self.0.clone() }
}

fn session(expires_in: i64) -> TokenSet {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    TokenSet {
        provider: "chatgpt".into(),
        client_id: Some("client-1".into()),
        access_token: "at-old".into(),
        refresh_token: Some("rt-old".into()),
        id_token: None,
        expires_at: (now + expires_in) as u64,
        scopes: vec!["openid".into()],
        account: AccountInfo { email: Some("a@b.c".into()), subject: None, account_id: Some("acct".into()) },
        extra: Default::default(),
    }
}

fn source(outcome: Result<TokenSet, AuthError>) -> (AuthTokenSource, Arc<AuthManager>) {
    let auth = Arc::new(AuthManager::new(Arc::new(MemoryTokenStore::default())));
    // A token that is nowhere near expiry: the local clock says it is fine, which is exactly the case that used to
    // be left alone (load_token_set only refreshes near expiry) while the provider refused it.
    auth.save("chatgpt", &session(3600)).unwrap();
    auth.register("chatgpt", Arc::new(Endpoint(outcome)));
    struct NoSecrets;
    impl reev_agent_auth::registry::SecretResolver for NoSecrets { fn secret(&self, _: &str) -> Option<String> { None } }
    let src = AuthTokenSource { auth: auth.clone(), secrets: Arc::new(NoSecrets) };
    (src, auth)
}

/// The forced renewal: it must happen even though the stored token is not expired, the rotated refresh token must
/// be stored, and the three outcomes must stay apart.
#[test]
fn a_valid_looking_token_is_still_forced_to_renew_and_the_outcomes_stay_apart() {
    let mut next = session(3600);
    next.access_token = "at-new".into();
    next.refresh_token = Some("rt-new".into());

    let (src, auth) = source(Ok(next.clone()));
    assert_eq!(src.renew("chatgpt"), Renewal::Renewed);
    assert_eq!(auth.access_token("chatgpt").unwrap(), "at-new", "the new access token is in place");
    assert_eq!(auth.token_set("chatgpt").unwrap().unwrap().refresh_token.as_deref(), Some("rt-new"), "and the rotated refresh token was persisted");

    let (src, _) = source(Err(AuthError::Network("dns".into())));
    assert_eq!(src.renew("chatgpt"), Renewal::Unreachable, "never reached the endpoint: not a lost sign-in");

    let (src, _) = source(Err(AuthError::SignInExpired("invalid_grant".into())));
    assert_eq!(src.renew("chatgpt"), Renewal::Refused, "the provider said no: the sign-in really is gone");

    let (src, _) = source(Ok(next));
    assert_eq!(src.renew("secret:openai-key"), Renewal::None, "a vault secret has nothing to renew");
}

/// A token endpoint that answers 5xx, or throttles us with 429, is not the account losing its sign-in.
/// `classify_refresh_failure` (chatgpt.rs) hands both over as `Http{status}` so credentials are never erased; the
/// classification here has to read them as "try again later" and keep the turn's error out of the unauthorized path.
#[test]
fn a_broken_refresh_endpoint_is_not_a_lost_sign_in() {
    let (url, seen) = serve(vec![err(401, r#"{"error":{"message":"expired"}}"#)]);
    let (src, auth) = source(Err(AuthError::Http { status: 503, body: "upstream".into() }));
    let hook = Arc::new(AtomicUsize::new(0));
    let cm = client_with(&url, Arc::new(src), hook.clone());

    let e = send(&cm).unwrap_err();
    assert_eq!(e.kind, "auth_renewal", "a 503 is not an entitlement failure");
    assert!(e.message.contains("still signed in"), "{}", e.message);
    assert_eq!(seen.lock().unwrap().len(), 1, "nothing to retry with");
    assert_eq!(hook.load(Ordering::SeqCst), 0, "a bad minute at the token endpoint must not sign him out");
    assert_eq!(auth.access_token("chatgpt").unwrap(), "at-old", "the stored sign-in is untouched");
}

#[test]
fn a_throttled_refresh_endpoint_is_not_a_lost_sign_in() {
    let (url, _seen) = serve(vec![err(401, r#"{"error":{"message":"expired"}}"#)]);
    let (src, _auth) = source(Err(AuthError::Http { status: 429, body: "slow down".into() }));
    let hook = Arc::new(AtomicUsize::new(0));
    let cm = client_with(&url, Arc::new(src), hook.clone());

    let e = send(&cm).unwrap_err();
    assert_eq!(e.kind, "auth_renewal", "throttled says nothing about the account");
    assert_eq!(hook.load(Ordering::SeqCst), 0);
}

#[test]
fn a_rejected_client_is_a_refusal_and_ends_as_unauthorized() {
    let (url, _seen) = serve(vec![err(401, r#"{"error":{"message":"expired"}}"#)]);
    let (src, _auth) = source(Err(AuthError::Http { status: 400, body: r#"{"error":"invalid_client"}"#.into() }));
    let hook = Arc::new(AtomicUsize::new(0));
    let cm = client_with(&url, Arc::new(src), hook.clone());

    let e = send(&cm).unwrap_err();
    assert_eq!(e.kind, "auth", "invalid_client is the provider refusing: the unauthorized path is right");
    assert_eq!(hook.load(Ordering::SeqCst), 1);
}

/// A 200 from the token endpoint with nothing usable in it: the answer arrived, so this is not an entitlement
/// failure either - it is the same mistake as the 503, one layer further in.
#[test]
fn a_200_with_no_access_token_is_not_a_lost_sign_in() {
    let (url, _seen) = serve(vec![err(401, r#"{"error":{"message":"expired"}}"#)]);
    let (src, _auth) = source(Err(AuthError::Protocol("no access_token".into())));
    let hook = Arc::new(AtomicUsize::new(0));
    let cm = client_with(&url, Arc::new(src), hook.clone());

    let e = send(&cm).unwrap_err();
    assert_eq!(e.kind, "auth_renewal", "an unreadable 200 is not a refusal");
    assert!(e.message.contains("still signed in"), "{}", e.message);
    assert_eq!(hook.load(Ordering::SeqCst), 0);
}
