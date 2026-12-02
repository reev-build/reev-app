//! Live end-to-end helper (manual test). Never prints tokens.
//!   live_signin begin  <state_dir>            -> prints authorize URL; saves pending state
//!   live_signin finish <state_dir> <cb_file>  -> reads callback URL from file, completes, lists models, 1 test request
use reev_agent_auth::chatgpt::*;
use reev_agent_auth::http::Http;
use reev_agent_auth::responses::*;
use reev_agent_auth::token::*;
use reev_agent_auth::util::new_host_id;
use std::path::PathBuf;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dir = PathBuf::from(&a[2]);
    std::fs::create_dir_all(&dir).unwrap();
    let host_file = dir.join("host_id");
    let host_id = std::fs::read_to_string(&host_file).unwrap_or_else(|_| {
        let h = new_host_id();
        std::fs::write(&host_file, &h).unwrap();
        h
    });
    let c = ChatGpt::new(ChatGptConfig::new("REEV", &host_id));
    match a[1].as_str() {
        "begin" => {
            let p = c.begin(&Registration::New, "http://127.0.0.1:1455/auth/callback").unwrap();
            std::fs::write(dir.join("pending.json"), serde_json::to_vec(&p).unwrap()).unwrap();
            println!("{}", p.authorize_url);
        }
        "finish" => {
            let p: PendingAuth = serde_json::from_slice(&std::fs::read(dir.join("pending.json")).unwrap()).unwrap();
            let cb = std::fs::read_to_string(&a[3]).unwrap();
            let t = match c.complete(&p, cb.trim()) {
                Ok(t) => t,
                Err(e) => { println!("COMPLETE FAILED: {e}"); std::process::exit(2) }
            };
            let store = FileTokenStore::new(dir.join("tokens")).unwrap();
            store.save("chatgpt", &t).unwrap();
            println!("signed in: email={:?} client_id_issued={} plan_usage_granted={} expires_in={}s scopes={:?}",
                t.account.email, t.client_id.as_deref().map(|c| c.starts_with("oaiapp_")).unwrap_or(false),
                ChatGpt::plan_usage_granted(&t), t.expires_at.saturating_sub(reev_agent_auth::util::unix_now()), t.scopes);
            match c.list_models(&t.access_token) {
                Ok(m) => println!("models: {:?}", m.iter().map(|x| x.slug.as_str()).collect::<Vec<_>>()),
                Err(e) => println!("list_models failed: {e}"),
            }
            if let Ok(m) = c.list_models(&t.access_token) {
                if let Some(m) = m.first() {
                    let body = serde_json::json!({"model": m.slug, "instructions":"Reply with exactly: Token sharing works.", "input":[{"role":"user","content":"go"}]});
                    let auth = format!("Bearer {}", t.access_token);
                    let http = Http::default();
                    match stream_response(&http, "https://api.openai.com/v1", &[("Authorization", &auth)], body, &mut |_| {}) {
                        Ok(r) => println!("inference OK completed={} text={:?}", r.completed, r.text),
                        Err(StreamError::Sharing(e)) => println!("inference sharing error: {e:?} ({})", e.user_message()),
                        Err(e) => println!("inference error: {e:?}"),
                    }
                }
            }
            match c.refresh(&t) {
                Ok(n) => { store.save("chatgpt", &n).unwrap(); println!("refresh OK (rotated={})", n.refresh_token != t.refresh_token) }
                Err(e) => println!("refresh failed: {e}"),
            }
            if let Some(t) = store.load("chatgpt").unwrap() {
                println!("revoke: {:?}", c.revoke(&t).map_err(|e| e.to_string()));
            }
            std::fs::remove_dir_all(dir.join("tokens")).ok();
            println!("tokens discarded");
        }
        _ => {}
    }
}
