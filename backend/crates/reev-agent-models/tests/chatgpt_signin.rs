#![cfg(feature = "auth")]
use reev_agent_auth::chatgpt::{ChatGpt, ChatGptConfig, PROVIDER_KEY};
use reev_agent_auth::manager::AuthManager;
use reev_agent_auth::token::{AccountInfo, MemoryTokenStore, TokenSet};
use reev_agent_models::chatgpt_signin::*;
use reev_agent_models::directory::ProviderDirectory;
use reev_agent_models::runtime::ProviderRuntime;
use serde_json::{json, Value};
use std::sync::Arc;

fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() }
fn tok(key: &str, scopes: &[&str], expires_in: i64) -> TokenSet {
    TokenSet { provider: key.into(), client_id: Some("client-1".into()), access_token: "at-secret".into(), refresh_token: Some("rt-secret".into()), id_token: None,
        expires_at: (now() as i64 + expires_in) as u64, scopes: scopes.iter().map(|s| s.to_string()).collect(), account: AccountInfo { email: Some("a@b.c".into()), subject: None, account_id: Some("acct".into()) }, extra: Default::default() }
}
struct Rig { auth: Arc<AuthManager>, dir: Arc<ProviderDirectory>, rt: Arc<ProviderRuntime>, si: ChatGptSignIn }
/// Stub live catalog (what the Codex models endpoint would answer); no network.
fn stub_catalog() -> CatalogFn { Arc::new(|_, _| Ok(vec![json!({"id": "gpt-5-codex"}), json!({"id": "gpt-5"})])) }
fn rig(target: Target) -> Rig { rig_with(target, stub_catalog()) }
fn rig_with(target: Target, catalog: CatalogFn) -> Rig {
    let d = std::env::temp_dir().join(format!("cgs-{}-{}", std::process::id(), now()));
    std::fs::create_dir_all(&d).unwrap();
    let dir = Arc::new(ProviderDirectory::from_file(d.join("p.json")));
    let auth = Arc::new(AuthManager::new(Arc::new(MemoryTokenStore::default())));
    let src = Arc::new(ChatGptAccountSource::new(auth.clone(), &dir, target).with_catalog(catalog));
    let rt = Arc::new(ProviderRuntime::new(dir.clone(), Some(src)));
    rt.start();
    let si = ChatGptSignIn::new(auth.clone(), Arc::new(ChatGpt::new(ChatGptConfig::new("REEV", "urn:uuid:00000000-0000-4000-8000-000000000000"))), Some(rt.clone()));
    Rig { auth, dir, rt, si }
}
fn listed(r: &Rig) -> Vec<String> { let mut v: Vec<String> = r.dir.catalog(&r.dir.rules()).iter().filter_map(|e| e["ref"]["providerId"].as_str().map(String::from)).collect(); v.dedup(); v.retain(|i| i == PLAN_PROVIDER_ID); v }
const PLAN: &str = "chatgpt.tokens.use.direct";

#[test]
fn the_plan_provider_is_entitled_only_with_a_valid_plan_scoped_token() {
    let r = rig(Target::Official);
    assert!(listed(&r).is_empty(), "signed out: fail closed");
    r.auth.save(PROVIDER_KEY, &tok("chatgpt", &["openid", "email"], 3600)).unwrap();
    r.rt.refresh("t");
    assert!(listed(&r).is_empty(), "no plan scope");
    r.auth.save(PROVIDER_KEY, &tok("chatgpt", &["openid", PLAN], 3600)).unwrap();
    r.rt.refresh("t");
    assert_eq!(listed(&r), [PLAN_PROVIDER_ID]);
    let sel = r.dir.find_selection(&json!({"providerId": PLAN_PROVIDER_ID, "modelId": "gpt-5"})).unwrap();
    let text = format!("{sel:?}");
    assert!(text.contains("api.openai.com/v1") && !text.contains("chatgpt.com/backend-api"), "official token goes to the public Responses API: {text}");
    // expired and no refresher reachable: refresh fails, access is withdrawn
    r.auth.save(PROVIDER_KEY, &tok("chatgpt", &["openid", PLAN], -10)).unwrap();
    let r2 = Rig { si: ChatGptSignIn::new(Arc::new(AuthManager::new(Arc::new(MemoryTokenStore::default()))), Arc::new(ChatGpt::new(ChatGptConfig::new("REEV", "urn:uuid:x"))), None), ..r };
    let _ = r2.si;
    let src = ChatGptAccountSource::new(Arc::new({ let a = AuthManager::new(Arc::new(MemoryTokenStore::default())); a.save(PROVIDER_KEY, &tok("chatgpt", &["openid", PLAN], -10)).unwrap(); a }), &r2.dir, Target::Official);
    use reev_agent_models::runtime::AccountSource;
    let rules = src.snapshot().unwrap();
    assert!(rules.iter().all(|x| x["config"]["access"]["entitled"] == false), "expired token that cannot refresh is not entitled");
}

#[test]
fn legacy_target_uses_the_codex_token_key_and_rule() {
    let r = rig(Target::CodexLegacy);
    r.auth.save("chatgpt", &tok("chatgpt", &["openid", PLAN], 3600)).unwrap();
    r.rt.refresh("t");
    assert!(listed(&r).is_empty(), "the official token does not entitle the legacy target");
    r.auth.save("chatgpt-codex", &tok("chatgpt-codex", &["openid"], 3600)).unwrap();
    r.rt.refresh("t");
    assert_eq!(listed(&r), [PLAN_PROVIDER_ID]);
    let sel = format!("{:?}", r.dir.find_selection(&json!({"providerId": PLAN_PROVIDER_ID, "modelId": "gpt-5"})).unwrap());
    assert!(sel.contains("chatgpt.com/backend-api/codex"), "{sel}");
}

#[test]
fn begin_returns_an_authorize_url_and_complete_rejects_bad_callbacks_without_saving() {
    let r = rig(Target::Official);
    assert!(r.si.call("provider.auth.chatgpt.begin", &json!({"redirectUri": "http://localhost:1/auth/callback"})).is_err());
    // no redirectUri: the engine hosts the loopback listener and finishes the sign-in itself
    let lb = r.si.call("provider.auth.chatgpt.begin", &json!({})).unwrap();
    assert_eq!(lb["loopback"], true);
    let redirect = lb["redirectUri"].as_str().unwrap().to_string();
    assert!(redirect.starts_with("http://127.0.0.1:") && redirect.ends_with("/auth/callback"), "{redirect}");
    let lstate = lb["state"].as_str().unwrap().to_string();
    assert_eq!(r.si.poll(&json!({"state": lstate})).unwrap()["status"], "pending");
    {
        use std::io::{Read, Write};
        let addr = redirect.trim_start_matches("http://").trim_end_matches("/auth/callback").to_string();
        // The ordering this depends on: `serve_callback` serves exactly one connection and the
        // listener is dropped when it returns, so the client has to get its request in while the
        // flow is still pending. The client cannot see that state, and a connect that lands in the
        // backlog as the listener goes away leaves a socket the engine has already closed - the
        // write then fails with BrokenPipe (code 32) and nothing reaches the engine. Retry the
        // whole request until a response comes back; a delivered request answers 200 and ends the
        // loop, so this cannot submit the callback twice.
        let mut resp = String::new();
        for attempt in 0..50 {
            match std::net::TcpStream::connect(&addr) {
                Ok(mut s) => {
                    if write!(s, "GET /auth/callback?error=access_denied&state={lstate} HTTP/1.1\r\nHost: x\r\n\r\n").is_ok() {
                        let _ = s.read_to_string(&mut resp);
                        if resp.starts_with("HTTP/1.1") { break; }
                        resp.clear();
                    }
                }
                // The listener is gone: it either served the request above or the flow already
                // ended. Nothing left to send.
                Err(_) => break,
            }
            assert!(attempt < 49, "the loopback listener never answered the callback");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        // The page is best-effort, the flow is not. `serve_callback` writes the response and
        // returns, and the listener is dropped with it, so a client that has not read yet can
        // lose the body to the reset that follows: measured at 5 of 150 runs, and in every one
        // of them the flow itself had already reached `chatgpt.denied`, which is what this test
        // is about. Assert the page when it arrives and let the flow carry the test.
        if !resp.is_empty() {
            assert!(resp.starts_with("HTTP/1.1 200"), "{resp}");
        }
    }
    let mut out = serde_json::Value::Null;
    for _ in 0..50 {
        out = r.si.poll(&json!({"state": lstate})).unwrap();
        if out["status"] != "pending" { break; }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert_eq!(out["status"], "error", "{out}");
    assert_eq!(out["code"], "chatgpt.denied", "{out}");
    assert_eq!(r.si.status()["signedIn"], false);
    let b = r.si.call("provider.auth.chatgpt.begin", &json!({"redirectUri": "http://127.0.0.1:0/auth/callback"})).unwrap();
    let url = b["authorizeUrl"].as_str().unwrap();
    let state = b["state"].as_str().unwrap().to_string();
    assert!(url.starts_with("https://auth.openai.com/") && url.contains("code_challenge_method=S256") && url.contains(&state), "{url}");
    assert!(!url.contains("code_verifier") && !b.to_string().contains("verifier"), "the PKCE verifier never leaves the hub");
    let st = r.si.status();
    // The reference hub hands a pending flow back whole so a restart can resume it; a count is
    // not enough to resume anything. See oauthService.ts `pendingState: PendingState | null`.
    assert_eq!(st["pending"]["state"], state, "{st}");
    assert_eq!(st["pending"]["authorizeUrl"], url, "{st}");
    assert_eq!(st["pending"]["redirectUri"], "http://127.0.0.1:0/auth/callback", "{st}");
    // explicit redirect on port 0: the engine binds an ephemeral port (a fixed port flakes on a busy runner)
    assert_eq!(b["loopback"], true);
    // unknown state
    assert!(r.si.complete(&json!({"state": "nope", "callback": "code=x&state=nope"})).unwrap_err().contains("unknown"));
    // user denied
    let e = r.si.call("provider.auth.chatgpt.complete", &json!({"state": state, "callback": format!("error=access_denied&state={state}")})).unwrap_err();
    assert!(e.contains("access_denied"), "{e}");
    // pending is single use even after a failure
    assert!(r.si.complete(&json!({"state": state, "callback": format!("code=x&state={state}")})).unwrap_err().contains("unknown"));
    // state mismatch inside the callback
    let b2 = r.si.begin(&json!({"redirectUri": "http://127.0.0.1:0/auth/callback"})).unwrap();
    let s2 = b2["state"].as_str().unwrap();
    let e = r.si.complete(&json!({"state": s2, "callback": "code=x&state=other"})).unwrap_err();
    assert!(e.to_lowercase().contains("state"), "{e}");
    assert_eq!(r.si.status()["signedIn"], false);
    assert!(listed(&r).is_empty());
}

#[test]
fn status_and_sign_out_never_expose_tokens() {
    let r = rig(Target::Official);
    r.auth.save(PROVIDER_KEY, &tok("chatgpt", &["openid", PLAN], 3600)).unwrap();
    let s: Value = r.si.call("provider.auth.chatgpt.status", &json!({})).unwrap();
    assert_eq!((s["signedIn"].as_bool(), s["planUsageGranted"].as_bool(), s["email"].as_str()), (Some(true), Some(true), Some("a@b.c")));
    assert!(!s.to_string().contains("secret"));
    // sign out clears the token even though the remote revoke cannot reach the network here
    let o = r.si.call("provider.auth.chatgpt.signOut", &json!({})).unwrap();
    assert_eq!(o["signedIn"], false);
    assert_eq!(r.si.status()["signedIn"], false);
    assert!(!o.to_string().contains("secret"));
    assert!(r.si.call("provider.auth.chatgpt.nope", &json!({})).is_err());
}

#[test]
fn too_many_open_sign_ins_are_refused() {
    let r = rig(Target::Official);
    for _ in 0..8 { r.si.begin(&json!({"redirectUri": "http://127.0.0.1:0/auth/callback"})).unwrap(); }
    assert!(r.si.begin(&json!({"redirectUri": "http://127.0.0.1:0/auth/callback"})).unwrap_err().contains("too many"));
}

fn rig_codex() -> Rig {
    let d = std::env::temp_dir().join(format!("cgs-codex-{}-{}", std::process::id(), now()));
    std::fs::create_dir_all(&d).unwrap();
    let dir = Arc::new(ProviderDirectory::from_file(d.join("p.json")));
    let auth = Arc::new(AuthManager::new(Arc::new(MemoryTokenStore::default())));
    let src = Arc::new(ChatGptAccountSource::new(auth.clone(), &dir, Target::CodexLegacy));
    let rt = Arc::new(ProviderRuntime::new(dir.clone(), Some(src)));
    rt.start();
    let si = ChatGptSignIn::new_codex(
        auth.clone(),
        Arc::new(reev_agent_auth::codex_legacy::CodexLegacy::default()),
        Arc::new(reev_agent_auth::http::Http::default()),
        Some(rt.clone()),
    );
    Rig { auth, dir, rt, si }
}

#[test]
fn codex_engine_begin_matches_9router_and_denied_callback_is_clean() {
    let r = rig_codex();
    let b = r.si.call("provider.auth.chatgpt.begin", &json!({})).unwrap();
    assert_eq!(b["loopback"], true);
    let url = b["authorizeUrl"].as_str().unwrap();
    assert!(url.starts_with("https://auth.openai.com/oauth/authorize?"), "{url}");
    for needle in [
        "client_id=app_EMoamEEZ73f0CkXaXp7hrann",
        "codex_cli_simplified_flow=true",
        "id_token_add_organizations=true",
        "originator=codex_cli_rs",
        "scope=openid%20profile%20email%20offline_access",
        "code_challenge_method=S256",
    ] {
        assert!(url.contains(needle), "missing {needle} in {url}");
    }
    assert!(!url.contains("dynamic_agent_client") && !url.contains("ext_agent_host_id") && !url.contains("resource=") && !url.contains("agent_name_hint"), "{url}");
    assert!(!b.to_string().contains("verifier"), "the PKCE verifier never leaves the hub");
    let redirect = b["redirectUri"].as_str().unwrap().to_string();
    // The hosted listener binds 127.0.0.1 only, so the redirect must use the numeric loopback:
    // a `localhost` redirect breaks on Android, where Chrome resolves localhost to ::1 first.
    assert!(redirect.starts_with("http://127.0.0.1:") && redirect.ends_with("/auth/callback"), "{redirect}");
    // Guard the regression at the wire level: the authorize URL the browser is sent to must carry
    // the numeric loopback redirect_uri, never `localhost` (Android resolves localhost to ::1 first).
    assert!(url.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A"), "{url}");
    assert!(!url.contains("localhost"), "{url}");
    let state = b["state"].as_str().unwrap().to_string();
    assert_eq!(r.si.poll(&json!({"state": state})).unwrap()["status"], "pending");
    // denied callback via the loopback listener ends the sign-in without saving anything
    {
        use std::io::{Read, Write};
        let port: u16 = redirect.trim_end_matches("/auth/callback").rsplit(':').next().unwrap().parse().unwrap();
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        // The listener can answer and close before this write lands; then the write gets EPIPE while the 200 is
        // already on its way. Tolerate BrokenPipe only - any other IO error still fails here.
        if let Err(e) = write!(s, "GET /auth/callback?error=access_denied&state={state} HTTP/1.1\r\nHost: x\r\n\r\n") { assert_eq!(e.kind(), std::io::ErrorKind::BrokenPipe, "{e}"); }
        let mut resp = String::new();
        let _ = s.read_to_string(&mut resp);
        assert!(resp.starts_with("HTTP/1.1 200"), "{resp}");
    }
    let mut out = serde_json::Value::Null;
    for _ in 0..50 {
        out = r.si.poll(&json!({"state": state})).unwrap();
        if out["status"] != "pending" { break; }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert_eq!(out["status"], "error", "{out}");
    assert_eq!(out["code"], "chatgpt.denied", "{out}");
    assert_eq!(r.si.status()["signedIn"], false);
    // explicit localhost redirect is accepted for this engine and the listener is hosted on its port
    let b2 = r.si.call("provider.auth.chatgpt.begin", &json!({"redirectUri": "http://localhost:49154/auth/callback"})).unwrap();
    assert_eq!(b2["redirectUri"], "http://localhost:49154/auth/callback");
    assert_eq!(b2["loopback"], true);
    // status reports a saved codex token as signed in (plan gating is server-side on the Codex backend)
    r.auth.save(PROVIDER_KEY, &tok("chatgpt", &["openid", "email"], 3600)).unwrap();
    let s: Value = r.si.call("provider.auth.chatgpt.status", &json!({})).unwrap();
    assert_eq!((s["signedIn"].as_bool(), s["planUsageGranted"].as_bool()), (Some(true), Some(true)));
    assert!(!s.to_string().contains("secret"));
    let o = r.si.call("provider.auth.chatgpt.signOut", &json!({})).unwrap();
    assert_eq!((o["signedIn"].as_bool(), o["remoteRevoked"].as_bool()), (Some(false), Some(false)), "codex client has no revocation endpoint");
    assert_eq!(r.si.status()["signedIn"], false);
}

#[test]
fn poll_reports_expired_instead_of_pending_forever() {
    // Regression: an aged-out pending used to report "pending" forever, and the app's poll loop
    // treats transport errors as transient - together that was an endless waiting spinner on device.
    let d = std::env::temp_dir().join(format!("cgs-ttl-{}-{}", std::process::id(), now()));
    std::fs::create_dir_all(&d).unwrap();
    let auth = Arc::new(AuthManager::new(Arc::new(MemoryTokenStore::default())));
    let si = ChatGptSignIn::new_codex(
        auth,
        Arc::new(reev_agent_auth::codex_legacy::CodexLegacy::default()),
        Arc::new(reev_agent_auth::http::Http::default()),
        None,
    )
    .with_pending_ttl(std::time::Duration::from_millis(50));
    let b = si.begin(&json!({"redirectUri": "http://127.0.0.1:49158/auth/callback"})).unwrap();
    assert_eq!(b["loopback"], true);
    let state = b["state"].as_str().unwrap().to_string();
    std::thread::sleep(std::time::Duration::from_millis(150));
    let v = si.poll(&json!({"state": state})).unwrap();
    assert_eq!(v["status"], "error", "{v}");
    assert_eq!(v["code"], "chatgpt.expired", "{v}");
    // terminal and stable: a later poll returns the same recorded result
    let v2 = si.poll(&json!({"state": state})).unwrap();
    assert_eq!(v2["code"], "chatgpt.expired", "{v2}");
}

#[test]
fn status_publishes_the_pending_flow_so_a_restart_can_resume_it() {
    // A count said "something is pending" and nothing else, so a flow that was in flight when the app restarted could
    // not be picked up again: no state to poll with and no address to show the user.
    let r = rig_codex();
    let b = r.si.call("provider.auth.chatgpt.begin", &json!({"redirectUri": "http://127.0.0.1:0/auth/callback"})).unwrap();
    let st = b["state"].as_str().unwrap().to_string();
    let s: Value = r.si.call("provider.auth.chatgpt.status", &json!({})).unwrap();
    assert_eq!(s["pending"]["state"], json!(st), "{s}");
    assert_eq!(s["pending"]["authorizeUrl"], b["authorizeUrl"], "{s}");
    assert_eq!(s["pending"]["redirectUri"], b["redirectUri"], "{s}");
    // Ended, it goes back to null rather than a count of zero.
    r.si.call("provider.auth.chatgpt.cancel", &json!({"state": st})).unwrap();
    assert_eq!(r.si.call("provider.auth.chatgpt.status", &json!({})).unwrap()["pending"], Value::Null);
}

#[test]
fn an_abandoned_sign_in_cannot_block_the_next_one() {
    // Abandoning a sign-in (the user closes the tab) left its pending attempt holding the Codex client's registered
    // loopback port for the full 600s TTL, and begin never cleared an older pending one: the next begin went to a
    // random port the browser is not allowed to redirect to, and at MAX_PENDING it was refused outright.
    let r = rig_codex();
    let mut redirects = vec![];
    let mut states = vec![];
    for i in 0..8 {
        let b = r.si.call("provider.auth.chatgpt.begin", &json!({})).unwrap_or_else(|e| panic!("begin {i} refused: {e}"));
        redirects.push(b["redirectUri"].as_str().unwrap().to_string());
        states.push(b["state"].as_str().unwrap().to_string());
    }
    // MAX_PENDING is 8: a ninth begin is where the old behaviour answered "too many sign-ins in progress".
    let ninth = r.si.call("provider.auth.chatgpt.begin", &json!({})).expect("a ninth begin is refused while eight abandoned attempts are pending");
    assert_eq!(ninth["loopback"], true);
    // Each superseded attempt is terminal rather than "pending" until its TTL: nothing polls it, but it must not sit
    // in the map holding a port either.
    for (i, st) in states.iter().enumerate() {
        let v = r.si.poll(&json!({"state": st})).unwrap();
        assert_eq!((v["status"].as_str(), v["code"].as_str()), (Some("error"), Some("chatgpt.superseded")), "attempt {i}: {v}");
    }
    // When the first attempt got the Codex port, every later one must get that same port: it is the only one the
    // OAuth client redirects to. (Skipped when something else on the machine already holds 1455, in which case every
    // attempt falls back to a free port.)
    if redirects[0].ends_with(":1455/auth/callback") {
        for (i, u) in redirects.iter().enumerate() {
            assert_eq!(u, &redirects[0], "attempt {i} was sent to a port the client will not redirect to");
        }
    }
}

#[test]
fn a_cancelled_sign_in_frees_its_slot_at_once() {
    // There was no way to give up on a pending sign-in: eight abandoned attempts (MAX_PENDING) locked sign-in out
    // with "too many sign-ins in progress" until the app was restarted.
    let r = rig_codex();
    let begin = || json!({"redirectUri": "http://127.0.0.1:0/auth/callback"});
    let mut states = vec![];
    for i in 0..8 {
        let b = r.si.call("provider.auth.chatgpt.begin", &begin()).unwrap_or_else(|e| panic!("begin {i} refused: {e}"));
        states.push(b["state"].as_str().unwrap().to_string());
    }
    assert!(r.si.call("provider.auth.chatgpt.begin", &begin()).is_err(), "eight pending attempts fill MAX_PENDING");
    let c = r.si.call("provider.auth.chatgpt.cancel", &json!({"state": states[0]})).unwrap();
    assert_eq!(c["cancelled"], true);
    // A poller reading the cancelled state stops instead of spinning to the TTL.
    let v = r.si.poll(&json!({"state": states[0]})).unwrap();
    assert_eq!((v["status"].as_str(), v["code"].as_str()), (Some("error"), Some("chatgpt.cancelled")), "{v}");
    // And the slot it freed takes a new attempt immediately.
    let b = r.si.call("provider.auth.chatgpt.begin", &begin()).expect("the slot a cancel freed is available");
    assert!(b["state"].as_str().is_some());
    // Cancelling the same state again changes nothing and is not an error.
    assert_eq!(r.si.call("provider.auth.chatgpt.cancel", &json!({"state": states[0]})).unwrap()["cancelled"], false);
}

#[test]
fn exchange_watchdog_turns_hangs_and_panics_into_terminal_errors() {
    use std::time::Duration;
    let hang: Result<i32, String> = run_with_timeout(Duration::from_millis(100), || {
        std::thread::sleep(Duration::from_secs(5));
        Ok(1)
    });
    assert!(hang.unwrap_err().contains("did not answer in time"));
    let boom: Result<i32, String> = run_with_timeout(Duration::from_millis(100), || panic!("boom"));
    assert!(boom.unwrap_err().contains("stopped unexpectedly"));
    let ok: Result<i32, String> = run_with_timeout(Duration::from_millis(500), || Ok(7));
    assert_eq!(ok.unwrap(), 7);
    let err: Result<i32, String> = run_with_timeout(Duration::from_millis(500), || Err("chatgpt.denied: no".into()));
    assert!(err.unwrap_err().contains("chatgpt.denied"));
}

#[test]
fn codex_plan_target_is_entitled_by_an_identity_scoped_token_under_chatgpt() {
    let r = rig(Target::CodexPlan);
    assert!(listed(&r).is_empty(), "signed out: fail closed");
    // The device Codex sign-in saves identity scopes only, under the "chatgpt" key.
    r.auth.save(PROVIDER_KEY, &tok("chatgpt", &["openid", "email", "offline_access"], 3600)).unwrap();
    r.rt.refresh("t");
    assert_eq!(listed(&r), [PLAN_PROVIDER_ID], "identity-scoped Codex token entitles the plan provider");
    let sel = format!("{:?}", r.dir.find_selection(&json!({"providerId": PLAN_PROVIDER_ID, "modelId": "gpt-5-codex"})).unwrap());
    assert!(sel.contains("chatgpt.com/backend-api/codex"), "Codex backend: {sel}");
    let plan = r.dir.find_selection(&json!({"providerId": PLAN_PROVIDER_ID, "modelId": "gpt-5-codex"})).unwrap().rule;
    assert_eq!(plan["config"]["access"]["accountType"], json!("chatgpt"), "token lookup key matches the sign-in storage");
    assert_eq!(plan["config"]["access"]["type"], json!("chatgpt-account"));
}

#[test]
fn quota_normalization_matches_the_codex_usage_body() {
    let v = normalize_quota_body(&json!({
        "plan_type": "plus",
        "rate_limit": {
            "limit_reached": false,
            "primary_window": {"used_percent": 37, "reset_at": 1_800_000_000, "limit_window_seconds": 18_000},
            "secondary_window": {"used_percent": 12, "reset_at": 1_800_604_800, "limit_window_seconds": 604_800}
        },
        "rate_limit_reset_credits": {"available_count": 2}
    }));
    assert_eq!(v["success"], json!(true));
    assert_eq!(v["plan"], json!("plus"));
    assert_eq!(v["quotas"]["session"]["usedPercent"], json!(37.0));
    assert_eq!(v["quotas"]["session"]["remainingPercent"], json!(63.0));
    assert_eq!(v["quotas"]["session"]["resetAt"], json!("2027-01-15T08:00:00Z"));
    assert_eq!(v["quotas"]["weekly"]["usedPercent"], json!(12.0));
    assert_eq!(v["resetCredits"]["availableCount"], json!(2));
    // empty / partial bodies stay well-formed
    let v = normalize_quota_body(&json!({}));
    assert_eq!(v["success"], json!(true));
    assert_eq!(v["quotas"], json!({}));
}

/// The same account answers `used_percent` as a number or as the string "1" depending on its
/// client version. Read as a number either way, or the window disappears and the card has no
/// percentage to show - which is one way a user ends up looking at a sentence instead of a number.
#[test]
fn quota_window_accepts_a_string_percent() {
    let v = normalize_quota_body(&json!({
        "rate_limit": {"primary_window": {"used_percent": "1", "reset_at": 1_800_000_000}}
    }));
    assert_eq!(v["quotas"]["session"]["usedPercent"], json!(1.0));
    assert_eq!(v["quotas"]["session"]["remainingPercent"], json!(99.0));
}

/// A window with no percent is a window we were not told about. Rendering it as 0 used would
/// claim "100% left" on no evidence, so it is left out and the card shows nothing for it.
#[test]
fn quota_window_without_a_percent_renders_nothing() {
    let v = normalize_quota_body(&json!({
        "rate_limit": {"primary_window": {"reset_at": 1_800_000_000}}
    }));
    assert!(v["quotas"]["session"].is_null(), "no percent, no window: {}", v["quotas"]);
}

/// Accounts that answer `rate_limits_by_limit_id.codex` wrap the same envelope one level deeper,
/// and the windows there can be named `primary`/`secondary`. Both shapes are the same snapshot
/// (9router open-sse/services/usage/codex.js:35-38,57-58,122), and a body we cannot read renders
/// no windows at all - no session, no weekly, no percentage.
#[test]
fn quota_body_falls_back_to_rate_limits_by_limit_id() {
    let v = normalize_quota_body(&json!({
        "rate_limits_by_limit_id": {"codex": {"rate_limit": {
            "limit_reached": false,
            "primary": {"used_percent": 37.0, "reset_at": 1_800_000_000}
        }}},
        "summary": {"plan": "pro"}
    }));
    assert_eq!(v["plan"], json!("pro"));
    assert_eq!(v["limitReached"], json!(false));
    assert_eq!(v["quotas"]["session"]["usedPercent"], json!(37.0));
}

#[test]
fn quota_requires_sign_in_and_reports_it() {
    let r = rig(Target::CodexPlan);
    let v = r.si.call("provider.auth.chatgpt.quota", &json!({})).unwrap();
    assert_eq!(v["success"], json!(false));
    assert!(v["error"]["message"].as_str().unwrap().starts_with("chatgpt.notSignedIn"), "{}", v["error"]["message"]);
}

#[test]
fn account_view_entries_list_only_entitled_plan_models() {
    let r = rig(Target::CodexPlan);
    assert!(reev_agent_models::runtime::account_provider_view_entries(&r.dir).is_empty(), "fail-closed: nothing listed");
    r.auth.save(PROVIDER_KEY, &tok("chatgpt", &["openid"], 3600)).unwrap();
    r.rt.refresh("t");
    let v = reev_agent_models::runtime::account_provider_view_entries(&r.dir);
    assert_eq!(v.len(), 1);
    assert_eq!(v[0]["providerId"], json!(PLAN_PROVIDER_ID));
    let ids: Vec<&str> = v[0]["models"].as_array().unwrap().iter().filter_map(|m| m["modelId"].as_str()).collect();
    assert_eq!(ids, ["gpt-5-codex", "gpt-5"], "the stub catalog's ids, in its order");
    assert_eq!(v[0]["discovery"], json!({"state": "ok"}), "a fetched catalog publishes its state on the entry");
}

/// d269: the settings view row for a model carries that model's `discovery` section, so the page can show the
/// account's own name and window without asking discovery again. A catalog entry that reports nothing but an id
/// publishes no section at all, and the row says so with a null.
/// d283: the row's own `config` is no longer a null - it is the nested shape the composer and the picker read
/// (`properties` / `optionSpecs`), folded from the same discovery section and, for the levels, from the bundled rule.
#[test]
fn account_view_entries_carry_the_model_discovery_section() {
    let cat: CatalogFn = Arc::new(|_, _| {
        Ok(vec![
            json!({"id": "gpt-5-codex", "displayName": "GPT-5-Codex", "contextWindow": 272000, "defaultReasoningLevel": "medium"}),
            json!({"id": "gpt-5"}),
        ])
    });
    let r = rig_with(Target::CodexPlan, cat);
    r.auth.save(PROVIDER_KEY, &tok("chatgpt", &["openid"], 3600)).unwrap();
    r.rt.refresh("t");
    let v = reev_agent_models::runtime::account_provider_view_entries(&r.dir);
    let models = v[0]["models"].as_array().unwrap();
    let full = models.iter().find(|m| m["modelId"] == json!("gpt-5-codex")).unwrap();
    assert_eq!(full["discovery"], json!({"displayName": "GPT-5-Codex", "contextWindow": 272000, "defaultReasoningLevel": "medium"}));
    assert_eq!(full["config"]["properties"]["displayName"], json!("GPT-5-Codex"), "the row carries the account's name where the picker reads it");
    assert_eq!(full["config"]["properties"]["contextWindow"], json!(272000), "and the window the composer shows");
    assert_eq!(full["config"]["optionSpecs"]["reasoningLevel"]["values"], json!(["low", "medium", "high"]), "a known id keeps the bundled rule's levels, so the reasoning pill has its list");
    let bare = models.iter().find(|m| m["modelId"] == json!("gpt-5")).unwrap();
    assert_eq!(bare["discovery"], json!(null), "an id-only entry has nothing to show");
}

#[test]
fn a_catalog_with_other_ids_is_published_as_is() {
    let cat: CatalogFn = Arc::new(|_, key| { assert_eq!(key, PROVIDER_KEY); Ok(vec![json!({"id": "acct-model-b"}), json!({"id": "acct-model-a"})]) });
    let r = rig_with(Target::CodexPlan, cat);
    r.auth.save(PROVIDER_KEY, &tok("chatgpt", &["openid"], 3600)).unwrap();
    r.rt.refresh("t");
    let v = reev_agent_models::runtime::account_provider_view_entries(&r.dir);
    let ids: Vec<&str> = v[0]["models"].as_array().unwrap().iter().filter_map(|m| m["modelId"].as_str()).collect();
    assert_eq!(ids, ["acct-model-b", "acct-model-a"], "nothing hardcoded is mixed in");
}

#[test]
fn a_failed_catalog_fetch_lists_no_models_but_the_provider_stays_entitled() {
    let r = rig_with(Target::CodexPlan, Arc::new(|_, _| Err("chatgpt.network: the models endpoint answered HTTP 403".into())));
    r.auth.save(PROVIDER_KEY, &tok("chatgpt", &["openid"], 3600)).unwrap();
    r.rt.refresh("t");
    assert!(listed(&r).is_empty(), "no hardcoded fallback: nothing to list");
    // The entitled account keeps its entry with an empty model list and the reason the fetch failed, so the
    // settings row exists and can say why instead of vanishing into the card's empty state.
    let v = reev_agent_models::runtime::account_provider_view_entries(&r.dir);
    assert_eq!(v.len(), 1, "an entitled provider keeps its entry even with an empty catalog");
    assert_eq!(v[0]["providerId"], json!(PLAN_PROVIDER_ID));
    assert_eq!(v[0]["models"], json!([]));
    assert_eq!(v[0]["discovery"], json!({"state": "failed", "code": "http_403", "message": "ChatGPT refused to list its models."}));
    // The provider itself is still entitled with an empty list, so Discover models can fill it later.
    let src = ChatGptAccountSource::new(r.auth.clone(), &r.dir, Target::CodexPlan).with_catalog(Arc::new(|_, _| Err("x".into())));
    use reev_agent_models::runtime::AccountSource;
    let rules = src.snapshot().unwrap();
    let plan = rules.iter().find(|x| x["providerId"] == PLAN_PROVIDER_ID).unwrap();
    assert_eq!(plan["config"]["access"]["entitled"], json!(true));
    assert_eq!(plan["config"]["builtinModelIds"], json!([]));
    // ...and it says why the list is empty, with a code the UI maps to its own strings.
    assert_eq!(plan["config"]["discovery"]["state"], json!("failed"));
    assert_eq!(plan["config"]["discovery"]["code"], json!("unknown"), "an unrecognised fetch error must not invent a code");
}

#[test]
fn a_successful_catalog_fetch_publishes_discovery_ok() {
    let r = rig(Target::CodexPlan);
    r.auth.save(PROVIDER_KEY, &tok("chatgpt", &["openid"], 3600)).unwrap();
    let src = ChatGptAccountSource::new(r.auth.clone(), &r.dir, Target::CodexPlan)
        .with_catalog(Arc::new(|_, _| Ok(vec![json!({"id": "acct-model-a"})])));
    use reev_agent_models::runtime::AccountSource;
    let rules = src.snapshot().unwrap();
    let plan = rules.iter().find(|x| x["providerId"] == PLAN_PROVIDER_ID).unwrap();
    assert_eq!(plan["config"]["builtinModelIds"], json!(["acct-model-a"]));
    assert_eq!(plan["config"]["discovery"], json!({"state": "ok"}), "a good fetch clears the failure, leaving no code or message");
}

#[test]
fn every_discovery_failure_carries_a_stable_code() {
    use reev_agent_models::chatgpt_signin::discovery_from_error;
    for (err, code) in [
        ("chatgpt.notSignedIn: sign in with ChatGPT first", "not_signed_in"),
        ("chatgpt.network: could not reach ChatGPT (timed out)", "network"),
        ("chatgpt.network: the models endpoint answered HTTP 403", "http_403"),
        ("chatgpt.failed: the models response was not JSON (eof)", "not_json"),
        ("chatgpt.failed: the account has no visible models (client_version may need a bump)", "empty_catalog"),
        ("chatgpt.failed: something new", "unknown"),
    ] {
        let d = discovery_from_error(err);
        assert_eq!(d["state"], json!("failed"), "{err}");
        assert_eq!(d["code"], json!(code), "{err}");
        let m = d["message"].as_str().unwrap_or("");
        assert!(m.len() > 8 && !m.contains("chatgpt."), "a short human line, never the raw backend string: {m}");
    }
}
