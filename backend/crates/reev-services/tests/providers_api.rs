#![allow(clippy::type_complexity)]
use reev_services::providers_api::*;
use reev_services::oauth_providers::{FullHttpResponse, HttpClient, HttpRequest};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

fn env(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

#[test]
fn endpoint_origin_resolution_matches_env_rules() {
    assert_eq!(resolve_runtime_zcode_env(&env(&[])), "production");
    assert_eq!(resolve_runtime_zcode_env(&env(&[("ZCODE_ENV", " test ")])), "test");
    assert_eq!(resolve_runtime_zcode_endpoint_origin(&env(&[]), None).unwrap(), "https://zcode.z.ai");
    let e = env(&[("ZCODE_BASE_URL", "https://staging.example.com/path?x=1")]);
    assert_eq!(resolve_runtime_zcode_endpoint_origin(&e, None).unwrap(), "https://staging.example.com");
    assert!(normalize_zcode_endpoint_origin("ftp://x").is_err());
    assert!(normalize_zcode_endpoint_origin("  ").is_err());
    assert_eq!(normalize_zcode_endpoint_origin("http://LOCAL:8080/a").unwrap(), "http://local:8080");
}

#[test]
fn scoped_origins_fall_back_per_env() {
    let prod = env(&[]);
    assert_eq!(resolve_zai_business_base_url(&prod).unwrap(), "https://api.z.ai");
    assert_eq!(resolve_bigmodel_api_origin(&prod).unwrap(), "https://bigmodel.cn");
    assert_eq!(resolve_zai_oauth_client_id(&prod), "client_P8X5CMWmlaRO9gyO-KSqtg");
    let test = env(&[("ZCODE_ENV", "test"), ("ZAI_TEST_BUSINESS_BASE_URL", "https://biz.test")]);
    assert_eq!(resolve_zai_business_base_url(&test).unwrap(), "https://biz.test");
    assert_eq!(build_runtime_zai_business_url(&test, "v1/x").unwrap(), "https://biz.test/v1/x");
    assert_eq!(zcode_client_scenes_url(&env(&[])).unwrap(), "https://zcode.z.ai/api/v1/client/scenes");
}

#[test]
fn v4_version_gate_is_strict_semver() {
    assert!(is_web_remote_control_v4_app_version(Some("3.4.0")));
    assert!(is_web_remote_control_v4_app_version(Some("v3.4.1")));
    assert!(is_web_remote_control_v4_app_version(Some("4.0.0-beta.1")));
    assert!(!is_web_remote_control_v4_app_version(Some("3.4.0-beta.1")));
    assert!(!is_web_remote_control_v4_app_version(Some("3.3.9")));
    assert!(!is_web_remote_control_v4_app_version(Some("3.4.0-01")));
    assert!(!is_web_remote_control_v4_app_version(Some("nightly")));
    assert!(!is_web_remote_control_v4_app_version(None));
}

#[test]
fn endpoint_urls_and_rewrite() {
    let urls = build_zcode_endpoint_urls("https://zcode.z.ai", Some("3.4.0")).unwrap();
    assert_eq!(urls.remote_url, "https://zcode.z.ai/remote/v4");
    assert_eq!(urls.relay_ws_url, "wss://zcode.z.ai/api/v1/remote/ws2");
    let urls = build_zcode_endpoint_urls("http://localhost:8080", Some("3.0.0")).unwrap();
    assert_eq!(urls.remote_url, "http://localhost:8080/remote/v3");
    assert_eq!(urls.relay_ws_url, "ws://localhost:8080/api/v1/remote/ws2");
    assert_eq!(
        rewrite_zcode_endpoint_url("https://zcode.z.ai/api/v1/x?a=1#f", "https://alt.example.com"),
        "https://alt.example.com/api/v1/x?a=1#f"
    );
    assert_eq!(rewrite_zcode_endpoint_url("https://other.com/x", "https://alt.example.com"), "https://other.com/x");
    assert_eq!(rewrite_zcode_endpoint_url("not a url", "https://alt.example.com"), "not a url");
    assert_eq!(resolve_web_remote_control_relay_ws_url(None, None), "wss://zcode.z.ai/api/v1/remote/ws2");
    assert_eq!(resolve_web_remote_control_relay_ws_url(None, Some("wss://override/x")), "wss://override/x");
}

#[test]
fn coding_plan_webview_trust() {
    assert!(is_trusted_coding_plan_webview_origin(Some("https://zcode.z.ai"), false));
    assert!(is_trusted_coding_plan_webview_origin(Some("http://localhost:3000"), false));
    assert!(!is_trusted_coding_plan_webview_origin(Some("http://127.0.0.1:9000"), false));
    assert!(is_trusted_coding_plan_webview_origin(Some("http://127.0.0.1:9000"), true));
    assert!(!is_trusted_coding_plan_webview_origin(Some("https://evil.com"), true));
    assert!(!is_trusted_coding_plan_webview_origin(None, true));
}

#[test]
fn source_headers_context_builds_full_set() {
    let h = build_zcode_source_headers_from_context(&SourceHeaderContext {
        app_version: Some("3.4.0".into()),
        arch: Some("arm64".into()),
        platform: Some("darwin".into()),
        client_language: Some("ar-EG".into()),
        client_timezone: Some("Africa/Cairo".into()),
        release_channel: Some("production".into()),
        device_mid: Some("mid-1".into()),
        ..Default::default()
    });
    let get = |k: &str| h.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone());
    assert_eq!(get("User-Agent").as_deref(), Some("ZCode/3.4.0"));
    assert_eq!(get("X-Platform").as_deref(), Some("darwin-arm64"));
    assert_eq!(get("X-Os-Category").as_deref(), Some("macos"));
    assert_eq!(get("X-Client-Language").as_deref(), Some("ar-EG"));
    assert_eq!(get("X-Device-Mid").as_deref(), Some("mid-1"));
    let bare = build_zcode_source_headers_from_context(&SourceHeaderContext::default());
    let getb = |k: &str| bare.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone());
    assert_eq!(getb("User-Agent").as_deref(), Some("ZCode/unknown"));
    assert_eq!(getb("X-Client-Language").as_deref(), Some("unknown"));
    assert_eq!(getb("X-Platform"), None);
    assert_eq!(normalize_zcode_source_header_value(Some("bad\nvalue")), None);
}

#[test]
fn request_id_and_api_key_normalization() {
    let h = with_request_id_header_record(&[("X-Request-Id".into(), "keep".into())]);
    assert_eq!(h.len(), 1);
    let h = with_request_id_header_record(&[]);
    assert_eq!(h[0].0, "x-request-id");
    assert_eq!(h[0].1.len(), 36);
    assert_eq!(normalize_api_key_for_header("  Bearer abc.def  "), "abc.def");
    assert_eq!(normalize_api_key_for_header("Bearer sk-12345678.abcdefgh"), "sk-12345678.abcdefgh");
    assert_eq!(normalize_api_key_for_header("plainkey备注"), "plainkey");
    assert_eq!(normalize_api_key_for_header("备注"), "");
    assert_eq!(normalize_api_key_for_header("x apikey12345.secret998877 tail"), "apikey12345.secret998877");
}

#[test]
fn network_error_classifier_walks_cause_chains() {
    let node = |code: &str, msg: &str| NetworkErrorNode { code: Some(code.into()), message: Some(msg.into()), ..Default::default() };
    let agg = NetworkErrorNode { errors: vec![node("ENOTFOUND", "dns"), node("ECONNREFUSED", "refused")], ..Default::default() };
    assert_eq!(get_network_error_codes(&agg), vec!["ECONNREFUSED", "ENOTFOUND"]);
    assert!(is_network_failure(&agg));
    assert!(is_retryable_connection_establishment_error(&node("ETIMEDOUT", "connect ETIMEDOUT")));
    assert!(!is_retryable_connection_establishment_error(&node("ETIMEDOUT", "read timed out")));
    assert!(is_retryable_connection_establishment_error(&node("ECONNRESET", "before secure TLS connection was established")));
    assert!(!is_retryable_connection_establishment_error(&node("ECONNRESET", "mid-response reset")));
    let chained = NetworkErrorNode { message: Some("top".into()), cause: Some(Box::new(node("UND_ERR_CONNECT_TIMEOUT", "t"))), ..Default::default() };
    assert!(is_network_failure(&chained));
}

#[test]
fn proxy_routing_honors_no_proxy_and_validates_url() {
    let opts = HostApiNetworkOptions { http_proxy: Some("proxy.local:3128".into()), no_proxy: None, ca_cert_path: None };
    assert_eq!(resolve_host_proxy_for_url("https://api.example.com/x", &opts), HostProxyRoute::Proxy { proxy_url: "http://proxy.local:3128/".into() });
    let opts = HostApiNetworkOptions { http_proxy: Some("http://proxy.local:3128".into()), no_proxy: Some("*.example.com, localhost:8080".into()), ca_cert_path: None };
    assert_eq!(resolve_host_proxy_for_url("https://api.example.com/x", &opts), HostProxyRoute::Direct { no_proxy_matched: true });
    assert_eq!(resolve_host_proxy_for_url("http://localhost:8080/x", &opts), HostProxyRoute::Direct { no_proxy_matched: true });
    assert!(matches!(resolve_host_proxy_for_url("https://other.com/", &opts), HostProxyRoute::Proxy { .. }));
    let bad = HostApiNetworkOptions { http_proxy: Some("::nope::".into()), no_proxy: None, ca_cert_path: None };
    assert!(matches!(resolve_host_proxy_for_url("https://x.com/", &bad), HostProxyRoute::Invalid { .. }));
    assert_eq!(resolve_host_proxy_for_url("ftp://x/", &opts), HostProxyRoute::Direct { no_proxy_matched: false });
    assert_eq!(merge_host_api_ca_certificates("CUSTOM", &["A".into(), "B".into()]).len(), 3);
}

struct MockApi {
    responses: Mutex<Vec<(u16, Vec<(String, String)>, String)>>,
    requests: Mutex<Vec<HttpRequest>>,
}

impl HttpClient for MockApi {
    fn send(&self, r: HttpRequest) -> Result<reev_services::oauth_providers::HttpResponse, String> {
        let full = self.send_full(r)?;
        Ok(reev_services::oauth_providers::HttpResponse { status: full.status, body: String::from_utf8_lossy(&full.body).into_owned() })
    }
    fn send_full(&self, r: HttpRequest) -> Result<FullHttpResponse, String> {
        self.requests.lock().unwrap().push(r);
        let (status, headers, body) = self.responses.lock().unwrap().remove(0);
        Ok(FullHttpResponse { status, headers, body: body.into_bytes() })
    }
}

#[test]
fn read_api_json_extracts_error_messages() {
    let api = Arc::new(MockApi { responses: Mutex::new(vec![(400, vec![("X-Request-Id".into(), " rid ".into())], r#"{"msg":"bad input"}"#.into())]), requests: Mutex::new(vec![]) });
    let e = read_api_json(&*api, "https://x/", "POST", vec![], None, 1000).unwrap_err();
    assert_eq!(e.message, "bad input");
    assert_eq!(e.status, Some(400));
    assert_eq!(e.response_headers.unwrap()[0].1, "rid");
    let api = Arc::new(MockApi { responses: Mutex::new(vec![(500, vec![], "  ".into())]), requests: Mutex::new(vec![]) });
    assert_eq!(read_api_json(&*api, "https://x/", "GET", vec![], None, 1000).unwrap_err().message, "HTTP 500");
    let api = Arc::new(MockApi { responses: Mutex::new(vec![(200, vec![], r#"{"ok":1}"#.into())]), requests: Mutex::new(vec![]) });
    assert_eq!(read_api_json(&*api, "https://x/", "GET", vec![], None, 1000).unwrap(), json!({"ok": 1}));
}

#[test]
fn business_auth_response_reading() {
    assert_eq!(read_business_authentication_response(Some("text/event-stream"), b""), None);
    assert_eq!(read_business_authentication_response(Some("application/json"), b""), Some("empty"));
    assert_eq!(read_business_authentication_response(None, br#"{"code":401}"#), Some("unauthorized"));
    assert_eq!(read_business_authentication_response(None, br#"{"code":0}"#), None);
    assert_eq!(read_business_authentication_response(None, b"<html>"), None);
    assert_eq!(read_business_authentication_response(None, &vec![b'x'; 65 * 1024]), None);
}

#[test]
fn zai_business_token_resolver_caches_and_normalizes_failures() {
    let api = Arc::new(MockApi {
        responses: Mutex::new(vec![(200, vec![], r#"{"code":0,"data":{"access_token":"biz","expires_in":3600}}"#.into())]),
        requests: Mutex::new(vec![]),
    });
    let r = ZaiBusinessTokenResolver::new(api.clone(), "https://biz/login".into(), 1000);
    assert_eq!(r.resolve("  tok ").unwrap(), "biz");
    assert_eq!(r.resolve("tok").unwrap(), "biz", "second resolve hits the cache");
    assert_eq!(api.requests.lock().unwrap().len(), 1);
    assert_eq!(r.resolve(""), Err(ZAI_OAUTH_REQUIRED.into()));
    let failing = Arc::new(MockApi { responses: Mutex::new(vec![(200, vec![], r#"{"code":500}"#.into()), (500, vec![], "x".into())]), requests: Mutex::new(vec![]) });
    let r2 = ZaiBusinessTokenResolver::new(failing, "https://biz/login".into(), 1000);
    assert_eq!(r2.resolve("tok"), Err(ZAI_OAUTH_REQUIRED.into()));
    assert_eq!(r2.resolve("tok"), Err(ZAI_OAUTH_REQUIRED.into()));
}

#[test]
fn codex_toml_stringify_and_http_headers_rewrite() {
    let mut headers = Map::new();
    headers.insert("Authorization".into(), json!("Bearer x"));
    let mut provider = Map::new();
    provider.insert("name".into(), json!("p1"));
    provider.insert("http_headers".into(), Value::Object(headers));
    provider.insert("query_params".into(), json!({"http_headers": {"X-Bad": "1"}, "q": "v"}));
    let mut providers = Map::new();
    providers.insert("my provider".into(), Value::Object(provider));
    let mut config = Map::new();
    config.insert("model".into(), json!("gpt"));
    config.insert("model_providers".into(), Value::Object(providers));
    let out = stringify_codex_config_toml(&config).unwrap();
    assert!(out.contains("model = \"gpt\""), "{out}");
    assert!(out.contains("[model_providers.\"my provider\"]"), "{out}");
    assert!(out.contains("http_headers = { Authorization = \"Bearer x\" }"), "{out}");
    assert!(!out.contains("X-Bad"), "query_params.http_headers is stripped: {out}");
    assert!(out.contains("q = \"v\""), "other query params survive: {out}");
    // idempotent: no http_headers table header remains to rewrite
    let again = stringify_codex_config_toml(&crate_parse(&out)).unwrap_or(out.clone());
    assert!(again.contains("http_headers = {"));
}

fn crate_parse(toml: &str) -> Map<String, Value> {
    match reev_services::settings_sync::parse_toml(toml) {
        Some(Value::Object(m)) => m,
        _ => Map::new(),
    }
}

#[test]
fn hub_api_client_injects_headers_and_observes_business_401() {
    let api = Arc::new(MockApi {
        responses: Mutex::new(vec![
            (200, vec![("content-type".into(), "application/json".into())], r#"{"code":401,"msg":"expired"}"#.into()),
        ]),
        requests: Mutex::new(vec![]),
    });
    let invalidated = Arc::new(Mutex::new(0usize));
    let inv = invalidated.clone();
    let mut client = HubApiClient::new(api.clone(), "https://zcode.z.ai".into());
    client.is_zcode_jwt_request = Some(Box::new(|_, _| true));
    client.is_business_unauthorized_request = Some(Box::new(|_, _| true));
    client.on_zcode_jwt_invalid = Some(Box::new(move |_, _| *inv.lock().unwrap() += 1));
    let resp = client.request("https://zcode.z.ai/api/v1/me", "GET", vec![], None, 1000).unwrap();
    assert_eq!(resp.status, 200);
    assert_eq!(*invalidated.lock().unwrap(), 1, "wrapped 401 must fire the invalidation callback");
    let sent = &api.requests.lock().unwrap()[0];
    assert!(sent.headers.iter().any(|(k, _)| k == "x-request-id"));
    assert!(sent.headers.iter().any(|(k, v)| k == "X-Title" && v == "Z Code@electron"));

    // a non-jwt request is left alone
    let api2 = Arc::new(MockApi { responses: Mutex::new(vec![(401, vec![], "".into())]), requests: Mutex::new(vec![]) });
    let mut client2 = HubApiClient::new(api2, "https://zcode.z.ai".into());
    client2.is_zcode_jwt_request = Some(Box::new(|_, _| false));
    client2.on_zcode_jwt_invalid = Some(Box::new(|_, _| panic!("must not fire")));
    client2.request("https://zcode.z.ai/api/v1/me", "GET", vec![], None, 1000).unwrap();
}
