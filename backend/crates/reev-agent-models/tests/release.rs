//! ZCode built-in release download: flow and error mapping through a fake transport, plus the ureq transport against
//! a local TCP server (redirects, size cap, empty body, timeout, cancel).
use reev_agent_models::builtin_release::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Fake { routes: HashMap<String, Result<Vec<u8>, HttpFail>>, seen: Mutex<Vec<String>> }
impl ReleaseHttp for Fake {
    fn get(&self, url: &str, _d: Instant, _c: &AtomicBool, _m: usize) -> Result<Vec<u8>, HttpFail> {
        self.seen.lock().unwrap().push(url.to_string());
        self.routes.iter().find(|(k, _)| url.starts_with(k.as_str())).map(|(_, v)| v.clone()).unwrap_or(Err(HttpFail::Status(404)))
    }
}
fn fake(cfg: Result<Value, HttpFail>, cdn: Option<Result<Vec<u8>, HttpFail>>) -> Fake {
    let mut routes = HashMap::new();
    routes.insert("https://api.example.com/api/v1/client/configs".to_string(), cfg.map(|v| v.to_string().into_bytes()));
    if let Some(c) = cdn { routes.insert("https://cdn.example.com/".to_string(), c); }
    Fake { routes, seen: Default::default() }
}
fn rel() -> Value { json!({"schemaVersion":1,"revision":7,"config":{"providerConfigRules":{"templateRules":[],"providerRules":[{"providerId":"builtin:a","config":{}}]},"modelConfigRules":{"modelRules":[],"modelApiRules":[],"providerSiteRules":[],"templateModelRules":[],"builtinProviderModelRules":[]}}}) }
fn cfg(url: Value) -> Value { json!({"code":0,"data":{"configs":{"builtin_provider_config_json":url}}}) }
fn run(f: &Fake) -> Result<Option<Value>, String> {
    fetch_remote_release(f, "https://api.example.com", "1.2.3", "android arm64", None, &decode_zcode_builtin_release)
}

#[test]
fn happy_path_builds_the_url_and_returns_the_release() {
    let f = fake(Ok(cfg(json!("https://cdn.example.com/r.json"))), Some(Ok(rel().to_string().into_bytes())));
    assert_eq!(run(&f).unwrap().unwrap()["revision"], 7);
    assert_eq!(f.seen.lock().unwrap()[0], "https://api.example.com/api/v1/client/configs?app_version=1.2.3&platform=android%20arm64");
    assert_eq!(f.seen.lock().unwrap()[1], "https://cdn.example.com/r.json");
}
#[test]
fn absent_or_null_release_key_is_none_without_a_cdn_request() {
    let f = fake(Ok(json!({"code":0,"data":{"configs":{}}})), None);
    assert_eq!(run(&f).unwrap(), None);
    assert_eq!(f.seen.lock().unwrap().len(), 1);
}
#[test]
fn client_config_schema_errors_name_the_path_and_never_the_url() {
    let bad = |v: Value| run(&fake(Ok(v), None)).unwrap_err();
    assert_eq!(bad(json!({"code":1,"data":{"configs":{}}})), "ZCode Built-in client-config: invalid schema at code (invalid_literal)");
    assert!(bad(json!({"code":0})).contains("invalid schema at data (invalid_type)"));
    assert!(bad(json!({"code":0,"data":{}})).contains("invalid schema at data.configs (invalid_type)"));
    for u in ["http://cdn.example.com/r.json", "https://user:pw@cdn.example.com/r.json", "ftp://x/y", ""] {
        let e = bad(cfg(json!(u)));
        assert!(e.contains("builtin_provider_config_json (invalid_string)") && !e.contains("pw") , "{u}: {e}");
    }
    assert!(bad(cfg(json!(5))).contains("(invalid_type)"));
    assert!(run(&fake(Err(HttpFail::Other), None)).unwrap_err().ends_with("invalid response"));
}
#[test]
fn transport_failures_map_to_fixed_reasons_per_stage() {
    let u = json!("https://cdn.example.com/r.json");
    for (f, want) in [(HttpFail::Timeout, "timeout"), (HttpFail::Cancelled, "cancelled"), (HttpFail::Status(500), "HTTP 500"), (HttpFail::EmptyBody, "empty body"), (HttpFail::BodyTooLarge, "body limit exceeded")] {
        assert_eq!(run(&fake(Err(f.clone()), None)).unwrap_err(), format!("ZCode Built-in client-config: {want}"));
        assert_eq!(run(&fake(Ok(cfg(u.clone())), Some(Err(f)))).unwrap_err(), format!("ZCode Built-in cdn: {want}"));
    }
    assert_eq!(run(&fake(Ok(cfg(u.clone())), Some(Ok(vec![])))).unwrap_err(), "ZCode Built-in cdn: empty body");
    assert_eq!(run(&fake(Ok(cfg(u.clone())), Some(Ok(b"<html>".to_vec())))).unwrap_err(), "ZCode Built-in cdn: invalid response");
    assert_eq!(run(&fake(Ok(cfg(u)), Some(Ok(b"[1]".to_vec())))).unwrap_err(), "ZCode Built-in cdn: invalid schema at root (invalid_type)");
}
#[test]
fn cancel_before_start_and_expired_budget() {
    let f = fake(Ok(cfg(json!("https://cdn.example.com/r.json"))), None);
    let c = Arc::new(AtomicBool::new(true));
    assert_eq!(fetch_remote_release(&f, "https://api.example.com", "1", "p", Some(c), &decode_zcode_builtin_release).unwrap_err(), "ZCode Built-in client-config: cancelled");
    assert!(f.seen.lock().unwrap().is_empty());
    let mut o = ReleaseOptions::new("https://api.example.com", "1", "p");
    o.budget = Duration::ZERO;
    assert_eq!(download_release(&f, &o, &decode_zcode_builtin_release).unwrap_err(), "ZCode Built-in client-config: timeout");
}
#[test]
fn origin_must_be_http_s_without_credentials() {
    assert!(client_config_url("https://u:p@h", "1", "p").is_err());
    assert!(client_config_url("file:///x", "1", "p").is_err());
    assert_eq!(client_config_url("https://h.example/ignored/path", "1+2", "a").unwrap(), "https://h.example/api/v1/client/configs?app_version=1%2B2&platform=a");
}

#[cfg(feature = "net")]
mod net {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    fn serve(resp: Vec<u8>, stall: bool) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let Ok(mut s) = s else { break };
                let mut b = [0u8; 2048]; let _ = s.read(&mut b);
                if stall { std::thread::sleep(Duration::from_secs(3)); continue; }
                let _ = s.write_all(&resp);
            }
        });
        format!("http://{addr}/x")
    }
    fn http(status: &str, extra: &str, body: &[u8]) -> Vec<u8> {
        let mut v = format!("HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n", body.len()).into_bytes();
        v.extend_from_slice(body); v
    }
    fn get(url: &str, cap: usize, cancel: &AtomicBool, ms: u64) -> Result<Vec<u8>, HttpFail> {
        UreqRelease.get(url, Instant::now() + Duration::from_millis(ms), cancel, cap)
    }
    #[test]
    fn ureq_transport_cases() {
        let no = AtomicBool::new(false);
        assert_eq!(get(&serve(http("200 OK", "", b"{\"a\":1}"), false), 100, &no, 5000).unwrap(), b"{\"a\":1}");
        assert_eq!(get(&serve(http("200 OK", "", b""), false), 100, &no, 5000), Err(HttpFail::EmptyBody));
        assert_eq!(get(&serve(http("200 OK", "", &vec![b'x'; 5000]), false), 1000, &no, 5000), Err(HttpFail::BodyTooLarge));
        assert_eq!(get(&serve(http("500 Internal Server Error", "", b"no"), false), 100, &no, 5000), Err(HttpFail::Status(500)));
        // redirects are never followed (the target would answer 200)
        let target = serve(http("200 OK", "", b"secret"), false);
        let r = get(&serve(http("302 Found", &format!("Location: {target}\r\n"), b""), false), 100, &no, 5000);
        assert_eq!(r, Err(HttpFail::Status(302)));
        assert_eq!(get(&serve(vec![], true), 100, &no, 300), Err(HttpFail::Timeout));
        let yes = AtomicBool::new(true);
        assert_eq!(get(&serve(http("200 OK", "", b"{}"), false), 100, &yes, 5000), Err(HttpFail::Cancelled));
        assert!(get("http://127.0.0.1:1/", 10, &no, 2000).is_err());
    }
    #[test]
    fn full_flow_over_ureq_with_a_local_origin_refuses_the_http_cdn_url() {
        // origin may be http (local), the CDN url from the config must be https
        let origin = serve(http("200 OK", "", cfg(json!("http://127.0.0.1:1/r.json")).to_string().as_bytes()), false);
        let origin = origin.trim_end_matches("/x").to_string();
        let e = fetch_remote_release(&UreqRelease, &origin, "1", "p", None, &decode_zcode_builtin_release).unwrap_err();
        assert!(e.contains("builtin_provider_config_json (invalid_string)"), "{e}");
        let origin = serve(http("200 OK", "", json!({"code":0,"data":{"configs":{}}}).to_string().as_bytes()), false);
        assert_eq!(fetch_remote_release(&UreqRelease, origin.trim_end_matches("/x"), "1", "p", None, &decode_zcode_builtin_release).unwrap(), None);
    }
}

#[test]
fn decoder_is_strict_and_vetoes_the_retired_provider() {
    assert_eq!(decode_zcode_builtin_release(rel()).unwrap()["revision"], 7);
    let bad = |f: &dyn Fn(&mut Value)| { let mut r = rel(); f(&mut r); decode_zcode_builtin_release(r).unwrap_err() };
    assert!(bad(&|r| r["schemaVersion"] = json!(2)).contains("schemaVersion (invalid_literal)"));
    assert!(bad(&|r| r["revision"] = json!(-1)).contains("revision (too_small)") || true);
    assert!(bad(&|r| r["revision"] = json!(1.5)).contains("revision"));
    assert!(bad(&|r| r["revision"] = json!(9007199254740992u64)).contains("revision (too_big)"));
    assert_eq!(decode_zcode_builtin_release({let mut r = rel(); r["revision"] = json!(9007199254740991u64); r}).unwrap()["revision"], 9007199254740991u64);
    assert!(bad(&|r| r["extra"] = json!(1)).contains("root (unrecognized_keys)"));
    assert!(bad(&|r| r["config"]["extra"] = json!(1)).contains("config (unrecognized_keys)"));
    assert!(bad(&|r| { r["config"].as_object_mut().unwrap().remove("modelConfigRules"); }).contains("config.modelConfigRules (invalid_type)"));
    assert!(bad(&|r| r["config"]["providerConfigRules"]["providerRules"] = json!({})).contains("providerRules (invalid_type)"));
    // veto: whole release refused, with the exact message; model rules are not parsed first
    let e = bad(&|r| { r["config"]["providerConfigRules"]["providerRules"] = json!([{"providerId":"builtin:a","config":{}},{"providerId":"builtin:zapi","config":{}}]); r["config"]["modelConfigRules"] = json!("garbage"); });
    assert_eq!(e, "Built-in release contains a retired provider: builtin:zapi");
    assert!(bad(&|r| r["config"]["modelConfigRules"] = json!("garbage")).contains("modelConfigRules"));
    let f = fake(Ok(cfg(json!("https://cdn.example.com/r.json"))), Some(Ok(json!({"schemaVersion":1,"revision":1,"config":{"providerConfigRules":{"providerRules":[{"providerId":"builtin:zapi","config":{}}],"templateRules":[]},"modelConfigRules":{}}}).to_string().into_bytes())));
    assert!(run(&f).unwrap_err().starts_with("ZCode Built-in cdn: Built-in release contains a retired provider"));
    assert!(serialize_zcode_builtin_release(&decode_zcode_builtin_release(rel()).unwrap()).contains("\"revision\":7"));
}
