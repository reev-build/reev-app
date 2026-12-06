//! Provider model discovery and model ping, behind the Settings > model provider "fetch models" and "test"
//! buttons. Port of `packages/server/src/modelDiscovery.ts` (same request routing per provider flavor, same
//! response shapes, same error texts). Served over HTTP as `POST /api/v1/model-provider/models` and
//! `POST /api/v1/model-provider/test-model` (see `handle`).
//!
//! Request: `{baseUrl, apiKey, apiFormat?, modelId?}`.
//! * models   -> 200 `{models:[id], details:[{id, contextWindow?, maxOutputTokens?, inputModalities?, outputModalities?}]}`
//!               or 400 `{error}` (invalid URL, missing key, provider status/message, timeout, unreachable).
//! * test     -> 200 `{success:true}` or 200 `{success:false, error:{message}}` for anything the provider or the
//!               network did; 400 `{error}` only for bad input.
//! Blocking, no tokio. The API key is only used for the outgoing request and never logged or echoed.
use serde_json::{json, Map, Value};
use std::time::Duration;
use url::Url;

pub const DISCOVERY_TIMEOUT: Duration = Duration::from_secs(20);
pub const MODEL_TEST_TIMEOUT: Duration = Duration::from_secs(40);
const ANTHROPIC_VERSION: &str = "2023-06-01";
const GOOGLE_HOST: &str = "generativelanguage.googleapis.com";
const ANTHROPIC_HOST: &str = "api.anthropic.com";
const API_FORMATS: [&str; 4] = ["anthropic-messages", "openai-chat-completions", "openai-responses", "google-liveapi"];

pub struct DReq {
    pub method: &'static str,
    pub url: Url,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    pub timeout: Duration,
}
pub struct DResp {
    pub status: u16,
    pub body: Vec<u8>,
}
pub enum DErr {
    Timeout,
    Other(String),
}
pub trait DiscoveryHttp: Send + Sync {
    fn send(&self, req: DReq) -> Result<DResp, DErr>;
}

fn host_of(u: &Url) -> String {
    match (u.host_str(), u.port()) {
        (Some(h), Some(p)) => format!("{h}:{p}"),
        (Some(h), None) => h.to_string(),
        _ => String::new(),
    }
}
fn fetch(http: &dyn DiscoveryHttp, req: DReq) -> Result<DResp, String> {
    let host = host_of(&req.url);
    http.send(req).map_err(|e| match e {
        DErr::Timeout => format!("provider request to {host} timed out"),
        DErr::Other(d) => format!("failed to reach {host}: {d}"),
    })
}

fn normalize_base(base: &str) -> Option<Url> {
    let mut u = Url::parse(base.trim()).ok()?;
    if u.scheme() != "https" && u.scheme() != "http" { return None; }
    u.set_fragment(None);
    u.set_query(None);
    if !u.path().ends_with('/') { let p = format!("{}/", u.path()); u.set_path(&p); }
    Some(u)
}
fn href(u: &Url) -> String { u.as_str().to_string() }
fn origin(u: &Url) -> String { u.origin().ascii_serialization() }
fn join(base: &str, rest: &str) -> Option<Url> { Url::parse(&format!("{base}{rest}")).ok() }

/// `^v\d+[a-z]*$` (case-insensitive) on the last path segment.
fn has_version_segment(u: &Url) -> bool {
    let seg = u.path_segments().and_then(|s| s.filter(|x| !x.is_empty()).last()).unwrap_or("");
    let b = seg.as_bytes();
    if b.is_empty() || !(b[0] == b'v' || b[0] == b'V') { return false; }
    let digits = b[1..].iter().take_while(|c| c.is_ascii_digit()).count();
    digits > 0 && b[1 + digits..].iter().all(|c| c.is_ascii_alphabetic())
}

pub fn parse_api_format(v: &Value) -> Option<&'static str> {
    let s = v.as_str()?;
    API_FORMATS.iter().copied().find(|f| *f == s)
}

#[derive(PartialEq, Clone, Copy)]
enum Flavor { GoogleNative, GoogleOpenAi, Anthropic, OpenAi }

fn flavor(u: &Url, fmt: Option<&str>) -> Flavor {
    let path = u.path().to_lowercase();
    if fmt == Some("google-liveapi") { return Flavor::GoogleNative; }
    if u.host_str() == Some(GOOGLE_HOST) {
        return if path.contains("/openai/") { Flavor::GoogleOpenAi } else { Flavor::GoogleNative };
    }
    if fmt == Some("anthropic-messages") { return Flavor::Anthropic; }
    if u.host_str() == Some(ANTHROPIC_HOST) || path.contains("/anthropic") { return Flavor::Anthropic; }
    Flavor::OpenAi
}

struct Route { flavor: Flavor, endpoint: Url, headers: Vec<(String, String)>, fallback: Option<Url> }
fn h(k: &str, v: &str) -> (String, String) { (k.to_string(), v.to_string()) }

fn route(u: &Url, key: &str, fmt: Option<&str>) -> Option<Route> {
    let f = flavor(u, fmt);
    let base = href(u);
    let bearer = vec![h("Authorization", &format!("Bearer {key}")), h("Accept", "application/json")];
    Some(match f {
        Flavor::GoogleNative => Route {
            flavor: f,
            endpoint: if has_version_segment(u) { join(&base, "models")? } else { join(&origin(u), "/v1beta/models")? },
            headers: vec![h("x-goog-api-key", key), h("Accept", "application/json")],
            fallback: None,
        },
        Flavor::GoogleOpenAi => Route { flavor: f, endpoint: join(&base, "models")?, headers: bearer, fallback: None },
        Flavor::Anthropic => Route {
            flavor: f,
            endpoint: if has_version_segment(u) { join(&base, "models")? } else { join(&base, "v1/models")? },
            headers: vec![h("x-api-key", key), h("anthropic-version", ANTHROPIC_VERSION), h("Accept", "application/json")],
            fallback: None,
        },
        Flavor::OpenAi => Route {
            flavor: f,
            endpoint: join(&base, "models")?,
            headers: bearer,
            fallback: if has_version_segment(u) { None } else { join(&base, "v1/models") },
        },
    })
}

fn entries(payload: &Value) -> Vec<Value> {
    if let Some(a) = payload.as_array() { return a.clone(); }
    let d = payload.get("data").filter(|v| !v.is_null()).or_else(|| payload.get("models"));
    d.and_then(|v| v.as_array()).cloned().unwrap_or_default()
}
fn model_id(e: &Value) -> String {
    if let Some(s) = e.as_str() { return s.to_string(); }
    let Some(o) = e.as_object() else { return String::new() };
    let v = o.get("id").filter(|v| !v.is_null()).or_else(|| o.get("name").filter(|v| !v.is_null()));
    v.and_then(|v| v.as_str()).unwrap_or("").to_string()
}
fn strip_models(s: &str) -> String { s.strip_prefix("models/").unwrap_or(s).trim().to_string() }
fn number(v: Option<&Value>) -> Option<u64> {
    let f = v?.as_f64()?;
    (f.is_finite() && f > 0.0).then(|| f.floor() as u64)
}
fn modalities(v: Option<&Value>) -> Option<Vec<String>> {
    let items: Vec<String> = match v {
        Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        Some(Value::String(s)) => s.split(|c| c == '|' || c == ',' || c == '/').map(String::from).collect(),
        _ => vec![],
    };
    let mut out: Vec<String> = vec![];
    for m in items.iter().map(|m| m.trim().to_lowercase()) {
        if ["text", "image", "audio", "video", "pdf", "document"].contains(&m.as_str()) && !out.contains(&m) { out.push(m); }
    }
    (!out.is_empty()).then_some(out)
}
fn details(id: String, e: &Value) -> Value {
    let mut out = Map::new();
    out.insert("id".into(), json!(id));
    let Some(src) = e.as_object() else { return Value::Object(out) };
    let empty = Map::new();
    let arch = src.get("architecture").and_then(|v| v.as_object()).unwrap_or(&empty);
    let caps = src.get("capabilities").and_then(|v| v.as_object()).unwrap_or(&empty);
    let val = |k: &str| [src, arch, caps].iter().find_map(|m| m.get(k));
    let first = |ks: &[&str]| ks.iter().find_map(|k| val(k).filter(|v| !v.is_null()));
    let inm = modalities(first(&["input_modalities", "supported_input_modalities", "inputModalities", "supported_input_types"])).or_else(|| modalities(src.get("modalities")));
    let outm = modalities(first(&["output_modalities", "supported_output_modalities", "outputModalities", "supported_output_types"])).or_else(|| modalities(src.get("modalities")));
    if let Some(n) = number(first(&["context_length", "context_window", "contextWindow", "input_token_limit", "inputTokenLimit"])) { out.insert("contextWindow".into(), json!(n)); }
    if let Some(n) = number(first(&["max_output_tokens", "maxOutputTokens", "output_token_limit", "outputTokenLimit"])) { out.insert("maxOutputTokens".into(), json!(n)); }
    if let Some(m) = inm { out.insert("inputModalities".into(), json!(m)); }
    if let Some(m) = outm { out.insert("outputModalities".into(), json!(m)); }
    Value::Object(out)
}

fn provider_error(body: &[u8]) -> String {
    let v: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    let m = v["error"].as_str().or_else(|| v["error"]["message"].as_str()).or_else(|| v["message"].as_str()).or_else(|| v["detail"].as_str()).unwrap_or("");
    m.trim().to_string()
}

fn s<'a>(input: &'a Value, k: &str) -> &'a str { input.get(k).and_then(|v| v.as_str()).unwrap_or("") }

/// `{baseUrl, apiKey, apiFormat?}` -> `{models, details}`; `Err` is the user-visible message (HTTP 400).
pub fn discover(input: &Value, http: &dyn DiscoveryHttp) -> Result<Value, String> {
    let url = normalize_base(s(input, "baseUrl")).ok_or("invalid base URL")?;
    let key = s(input, "apiKey").trim();
    if key.is_empty() { return Err("API key required".into()); }
    let fmt = input.get("apiFormat").and_then(parse_api_format);
    let r = route(&url, key, fmt).ok_or("invalid base URL")?;
    let get = |u: &Url| fetch(http, DReq { method: "GET", url: u.clone(), headers: r.headers.clone(), body: None, timeout: DISCOVERY_TIMEOUT });
    let mut resp = get(&r.endpoint)?;
    if !(200..300).contains(&resp.status) && resp.status == 404 {
        if let Some(fb) = &r.fallback { resp = get(fb)?; }
    }
    if !(200..300).contains(&resp.status) {
        let m = provider_error(&resp.body);
        return Err(if m.is_empty() { format!("provider returned {}", resp.status) } else { format!("provider returned {}: {m}", resp.status) });
    }
    let payload: Value = serde_json::from_slice(&resp.body).unwrap_or(Value::Null);
    let mut list = entries(&payload);
    if r.flavor == Flavor::GoogleNative {
        list.retain(|e| match e.get("supportedGenerationMethods").and_then(|m| m.as_array()) {
            Some(ms) if e.is_object() => ms.iter().any(|m| m == "generateContent"),
            _ => true,
        });
    }
    let mut models: Vec<String> = vec![];
    for e in &list {
        let id = strip_models(&model_id(e));
        if !id.is_empty() && !models.contains(&id) { models.push(id); }
    }
    let det: Vec<Value> = list.iter().enumerate().map(|(i, e)| {
        let id = strip_models(&model_id(e));
        details(if id.is_empty() { format!("model-{i}") } else { id }, e)
    }).collect();
    Ok(json!({"models": models, "details": det}))
}

/// encodeURIComponent
fn enc(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) { o.push(b as char) } else { o.push_str(&format!("%{b:02X}")) }
    }
    o
}

/// `{baseUrl, apiKey, modelId, apiFormat?}` -> `{success:true}` / `{success:false,error:{message}}`.
/// `Err` is bad input (HTTP 400).
pub fn test_model(input: &Value, http: &dyn DiscoveryHttp) -> Result<Value, String> {
    let url = normalize_base(s(input, "baseUrl")).ok_or("invalid base URL")?;
    let key = s(input, "apiKey").trim();
    let model = s(input, "modelId").trim();
    if key.is_empty() || model.is_empty() { return Err("model test input required".into()); }
    let fmt = input.get("apiFormat").and_then(parse_api_format).unwrap_or("openai-chat-completions");
    let base = href(&url);
    let ping = json!([{"role":"user","content":"ping"}]);
    let json_h = h("content-type", "application/json");
    let (endpoint, headers, body) = match fmt {
        "anthropic-messages" => (
            if has_version_segment(&url) { join(&base, "messages") } else { join(&base, "v1/messages") },
            vec![json_h, h("x-api-key", key), h("anthropic-version", ANTHROPIC_VERSION)],
            json!({"model": model, "max_tokens": 1, "messages": ping}),
        ),
        "openai-chat-completions" => (
            join(&base, "chat/completions"),
            vec![h("authorization", &format!("Bearer {key}")), json_h],
            json!({"model": model, "max_tokens": 1, "messages": ping}),
        ),
        "openai-responses" => (
            join(&base, "responses"),
            vec![h("authorization", &format!("Bearer {key}")), json_h],
            json!({"model": model, "input": [{"role":"user","content":[{"type":"input_text","text":"ping"}]}], "max_output_tokens": 16}),
        ),
        _ => {
            let path = format!("models/{}:generateContent", enc(model));
            (
                if has_version_segment(&url) { join(&base, &path) } else { join(&origin(&url), &format!("/v1beta/{path}")) },
                vec![json_h, h("x-goog-api-key", key)],
                json!({"contents":[{"role":"user","parts":[{"text":"ping"}]}], "generationConfig":{"maxOutputTokens":1}}),
            )
        }
    };
    let endpoint = endpoint.ok_or("invalid base URL")?;
    let fail = |m: String| Ok(json!({"success": false, "error": {"message": m}}));
    let resp = match fetch(http, DReq { method: "POST", url: endpoint, headers, body: Some(body.to_string().into_bytes()), timeout: MODEL_TEST_TIMEOUT }) {
        Ok(r) => r,
        Err(m) => return fail(m),
    };
    if (200..300).contains(&resp.status) { return Ok(json!({"success": true})); }
    // 400 can just mean the ping does not fit this model (image/audio models): re-check with a no-generation model lookup.
    // Not for openai-responses: /responses takes the same shape for every model it serves, so a 400 there is a real
    // answer about this model, and reporting success from the lookup would green-light a model whose every turn fails.
    if resp.status == 400 && fmt == "openai-chat-completions" {
        if let Some(pu) = join(&base, &format!("models/{}", enc(model))) {
            match fetch(http, DReq { method: "GET", url: pu, headers: vec![h("authorization", &format!("Bearer {key}"))], body: None, timeout: MODEL_TEST_TIMEOUT }) {
                Ok(p) if (200..300).contains(&p.status) => return Ok(json!({"success": true})),
                Ok(_) => {}
                Err(m) => return fail(m),
            }
        }
    }
    let m = provider_error(&resp.body);
    fail(if m.is_empty() { format!("provider returned {}", resp.status) } else { m })
}

/// Route one request. `None` = not a model-provider route. The body is the raw request body.
pub fn handle(method: &str, path: &str, body: &[u8], http: &dyn DiscoveryHttp) -> Option<(u16, Value)> {
    let which = match path {
        "/api/v1/model-provider/models" => 0,
        "/api/v1/model-provider/test-model" => 1,
        _ => return None,
    };
    if method != "POST" { return Some((405, json!({"error": "method not allowed"}))); }
    let input: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(_) => return Some((400, json!({"error": "invalid JSON body"}))),
    };
    let input = if input.is_object() { input } else { json!({}) };
    let r = if which == 0 { discover(&input, http) } else { test_model(&input, http) };
    Some(match r {
        Ok(v) => (200, v),
        Err(e) => (400, json!({"error": e})),
    })
}

fn first_env(env: &dyn Fn(&str) -> Option<String>, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| env(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()))
}
fn normalize_proxy(v: &str) -> Option<String> {
    let cand = if v.contains("://") { v.to_string() } else { format!("http://{v}") };
    let u = Url::parse(&cand).ok()?;
    (u.host_str().is_some() && (u.scheme() == "http" || u.scheme() == "https")).then(|| u.to_string())
}
fn no_proxy_matches(u: &Url, rules: &str) -> bool {
    let host = u.host_str().unwrap_or("").to_lowercase();
    let port = u.port_or_known_default().map(|p| p.to_string()).unwrap_or_default();
    rules.split(|c: char| c.is_whitespace() || c == ',').any(|raw| {
        let rule = raw.trim().to_lowercase();
        if rule.is_empty() { return false; }
        if rule == "*" { return true; }
        let r = rule.split_once("://").map(|x| x.1).unwrap_or(&rule);
        let (rh, rp) = match r.split_once(':') { Some((a, b)) => (a, Some(b)), None => (r, None) };
        let nh = rh.trim_start_matches('*').trim_start_matches('.');
        if nh.is_empty() { return false; }
        (host == nh || host.ends_with(&format!(".{nh}"))) && rp.map_or(true, |p| p == port)
    })
}
/// Same order as the reference: NO_PROXY, then the Settings proxy (`ZCODE_HTTP_PROXY`), then the standard variables.
pub fn proxy_for(u: &Url, env: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    if no_proxy_matches(u, &first_env(env, &["NO_PROXY", "no_proxy"]).unwrap_or_default()) { return None; }
    if let Some(p) = env("ZCODE_HTTP_PROXY").map(|v| v.trim().to_string()).filter(|v| !v.is_empty()) { return normalize_proxy(&p); }
    let std = if u.scheme() == "https" { first_env(env, &["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"]) } else { first_env(env, &["HTTP_PROXY", "http_proxy"]) };
    std.and_then(|v| normalize_proxy(&v))
}

#[cfg(feature = "net")]
pub struct UreqDiscovery;
#[cfg(feature = "net")]
impl DiscoveryHttp for UreqDiscovery {
    fn send(&self, req: DReq) -> Result<DResp, DErr> {
        use std::io::Read;
        let mut ab = ureq::AgentBuilder::new().timeout(req.timeout).redirects(3).user_agent("reev-agent/0.1");
        if let Some(p) = proxy_for(&req.url, &|k| std::env::var(k).ok()) {
            if let Ok(px) = ureq::Proxy::new(&p) { ab = ab.proxy(px); }
        }
        let agent = ab.build();
        let mut r = agent.request(req.method, req.url.as_str());
        for (k, v) in &req.headers { r = r.set(k, v); }
        let out = match &req.body { Some(b) => r.send_bytes(b), None => r.call() };
        let read = |resp: ureq::Response| -> Result<DResp, DErr> {
            let status = resp.status();
            let mut body = Vec::new();
            resp.into_reader().take(4 * 1024 * 1024).read_to_end(&mut body).map_err(|e| io_err(&e))?;
            Ok(DResp { status, body })
        };
        match out {
            Ok(resp) => read(resp),
            Err(ureq::Error::Status(_, resp)) => read(resp),
            Err(ureq::Error::Transport(t)) => {
                let src: Option<&(dyn std::error::Error + 'static)> = std::error::Error::source(&t);
                let timed = src.and_then(|s| s.downcast_ref::<std::io::Error>()).is_some_and(|e| matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock))
                    || t.to_string().to_lowercase().contains("timed out");
                Err(if timed { DErr::Timeout } else { DErr::Other(t.to_string()) })
            }
        }
    }
}
#[cfg(feature = "net")]
fn io_err(e: &std::io::Error) -> DErr {
    if matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock) { DErr::Timeout } else { DErr::Other(e.to_string()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    type Handler = Box<dyn Fn(&DReq) -> Result<DResp, DErr> + Send + Sync>;
    struct Mock { seen: Mutex<Vec<(String, String, Vec<(String, String)>, String)>>, f: Handler }
    impl Mock {
        fn new(f: impl Fn(&DReq) -> Result<DResp, DErr> + Send + Sync + 'static) -> Self { Mock { seen: Mutex::new(vec![]), f: Box::new(f) } }
        fn urls(&self) -> Vec<String> { self.seen.lock().unwrap().iter().map(|s| format!("{} {}", s.0, s.1)).collect() }
    }
    impl DiscoveryHttp for Mock {
        fn send(&self, r: DReq) -> Result<DResp, DErr> {
            self.seen.lock().unwrap().push((r.method.into(), r.url.to_string(), r.headers.clone(), String::from_utf8_lossy(r.body.as_deref().unwrap_or(&[])).into()));
            (self.f)(&r)
        }
    }
    fn ok(v: Value) -> Result<DResp, DErr> { Ok(DResp { status: 200, body: v.to_string().into_bytes() }) }
    fn st(s: u16, v: Value) -> Result<DResp, DErr> { Ok(DResp { status: s, body: v.to_string().into_bytes() }) }
    fn hdr(m: &Mock, k: &str) -> Option<String> { m.seen.lock().unwrap()[0].2.iter().find(|(a, _)| a.eq_ignore_ascii_case(k)).map(|(_, v)| v.clone()) }

    #[test]
    fn openai_models_details_and_dedupe() {
        let m = Mock::new(|_| ok(json!({"data":[
            {"id":"a","context_length":128000.7,"architecture":{"input_modalities":["Text","image","bogus"],"output_modalities":["text"]},"max_output_tokens":4096},
            {"id":"a"}, {"name":"models/b"}, {"id":""}, "c"]})));
        let r = discover(&json!({"baseUrl":"https://x.example/v1","apiKey":" k "}), &m).unwrap();
        assert_eq!(m.urls(), ["GET https://x.example/v1/models"]);
        assert_eq!(hdr(&m, "authorization").as_deref(), Some("Bearer k"));
        assert_eq!(r["models"], json!(["a","b","c"]));
        assert_eq!(r["details"][0], json!({"id":"a","contextWindow":128000,"maxOutputTokens":4096,"inputModalities":["text","image"],"outputModalities":["text"]}));
        assert_eq!(r["details"][3]["id"], "model-3");
        assert_eq!(r["details"][4], json!({"id":"c"}));
    }
    #[test]
    fn flavors_route_and_auth() {
        let cases = [
            ("https://generativelanguage.googleapis.com", None, "https://generativelanguage.googleapis.com/v1beta/models", "x-goog-api-key"),
            ("https://generativelanguage.googleapis.com/v1beta/openai", None, "https://generativelanguage.googleapis.com/v1beta/openai/models", "authorization"),
            ("https://api.anthropic.com", None, "https://api.anthropic.com/v1/models", "x-api-key"),
            ("https://proxy.example/anthropic/v1", None, "https://proxy.example/anthropic/v1/models", "x-api-key"),
            ("https://x.example/api", Some("anthropic-messages"), "https://x.example/api/v1/models", "x-api-key"),
            ("https://x.example", Some("google-liveapi"), "https://x.example/v1beta/models", "x-goog-api-key"),
        ];
        for (base, fmt, want, auth) in cases {
            let m = Mock::new(|_| ok(json!({"models":[]})));
            let mut i = json!({"baseUrl":base,"apiKey":"k"});
            if let Some(f) = fmt { i["apiFormat"] = json!(f); }
            discover(&i, &m).unwrap();
            assert_eq!(m.urls(), [format!("GET {want}")], "{base}");
            assert!(hdr(&m, auth).is_some(), "{base} {auth}");
        }
    }
    #[test]
    fn openai_404_retries_v1_only_without_version_and_google_filters_embeddings() {
        let m = Mock::new(|r| if r.url.path() == "/api/models" { st(404, json!({})) } else { ok(json!({"data":["z"]})) });
        let r = discover(&json!({"baseUrl":"https://or.example/api","apiKey":"k"}), &m).unwrap();
        assert_eq!(m.urls(), ["GET https://or.example/api/models", "GET https://or.example/api/v1/models"]);
        assert_eq!(r["models"], json!(["z"]));
        let m = Mock::new(|_| st(404, json!({})));
        discover(&json!({"baseUrl":"https://or.example/v1","apiKey":"k"}), &m).unwrap_err();
        assert_eq!(m.urls().len(), 1);
        let m = Mock::new(|_| ok(json!({"models":[{"name":"models/gemini-2.5","supportedGenerationMethods":["generateContent"]},{"name":"models/embed","supportedGenerationMethods":["embedContent"]}]})));
        let r = discover(&json!({"baseUrl":"https://generativelanguage.googleapis.com","apiKey":"k"}), &m).unwrap();
        assert_eq!(r["models"], json!(["gemini-2.5"]));
    }
    #[test]
    fn discovery_errors_match_reference_texts() {
        let ok_m = Mock::new(|_| ok(json!({})));
        assert_eq!(discover(&json!({"baseUrl":"ftp://x","apiKey":"k"}), &ok_m).unwrap_err(), "invalid base URL");
        assert_eq!(discover(&json!({"baseUrl":"nope","apiKey":"k"}), &ok_m).unwrap_err(), "invalid base URL");
        assert_eq!(discover(&json!({"baseUrl":"https://x.example","apiKey":"  "}), &ok_m).unwrap_err(), "API key required");
        let m = Mock::new(|_| st(401, json!({"error":{"message":" Incorrect API key "}})));
        assert_eq!(discover(&json!({"baseUrl":"https://x.example/v1","apiKey":"k"}), &m).unwrap_err(), "provider returned 401: Incorrect API key");
        let m = Mock::new(|_| st(403, json!({"error":"nope"})));
        assert_eq!(discover(&json!({"baseUrl":"https://x.example/v1","apiKey":"k"}), &m).unwrap_err(), "provider returned 403: nope");
        let m = Mock::new(|_| Ok(DResp { status: 500, body: b"<html>".to_vec() }));
        assert_eq!(discover(&json!({"baseUrl":"https://x.example/v1","apiKey":"k"}), &m).unwrap_err(), "provider returned 500");
        let m = Mock::new(|_| Err(DErr::Timeout));
        assert_eq!(discover(&json!({"baseUrl":"https://x.example:8443/v1","apiKey":"k"}), &m).unwrap_err(), "provider request to x.example:8443 timed out");
        let m = Mock::new(|_| Err(DErr::Other("connection refused".into())));
        assert_eq!(discover(&json!({"baseUrl":"https://x.example/v1","apiKey":"k"}), &m).unwrap_err(), "failed to reach x.example: connection refused");
    }
    #[test]
    fn test_model_requests_and_results() {
        let m = Mock::new(|_| ok(json!({})));
        assert_eq!(test_model(&json!({"baseUrl":"https://x.example/v1","apiKey":"k","modelId":"m"}), &m).unwrap(), json!({"success":true}));
        {
            let s = m.seen.lock().unwrap();
            assert_eq!((s[0].0.as_str(), s[0].1.as_str()), ("POST", "https://x.example/v1/chat/completions"));
            let b: Value = serde_json::from_str(&s[0].3).unwrap();
            assert_eq!(b, json!({"model":"m","max_tokens":1,"messages":[{"role":"user","content":"ping"}]}));
        }
        for (fmt, base, want) in [
            ("anthropic-messages", "https://a.example", "https://a.example/v1/messages"),
            ("anthropic-messages", "https://a.example/v1", "https://a.example/v1/messages"),
            ("openai-responses", "https://x.example/v1", "https://x.example/v1/responses"),
            ("google-liveapi", "https://g.example", "https://g.example/v1beta/models/gem%2F1:generateContent"),
            ("google-liveapi", "https://g.example/v1beta", "https://g.example/v1beta/models/gem%2F1:generateContent"),
        ] {
            let m = Mock::new(|_| ok(json!({})));
            test_model(&json!({"baseUrl":base,"apiKey":"k","modelId":"gem/1","apiFormat":fmt}), &m).unwrap();
            assert_eq!(m.urls(), [format!("POST {want}")], "{fmt}");
        }
        // errors from the provider/network are 200 + success:false; bad input is an Err
        let m = Mock::new(|_| st(401, json!({"error":{"message":"bad key"}})));
        assert_eq!(test_model(&json!({"baseUrl":"https://x.example/v1","apiKey":"k","modelId":"m"}), &m).unwrap(), json!({"success":false,"error":{"message":"bad key"}}));
        let m = Mock::new(|_| st(429, json!({})));
        assert_eq!(test_model(&json!({"baseUrl":"https://x.example/v1","apiKey":"k","modelId":"m"}), &m).unwrap()["error"]["message"], "provider returned 429");
        let m = Mock::new(|_| Err(DErr::Timeout));
        assert_eq!(test_model(&json!({"baseUrl":"https://x.example/v1","apiKey":"k","modelId":"m"}), &m).unwrap()["error"]["message"], "provider request to x.example timed out");
        assert_eq!(test_model(&json!({"baseUrl":"https://x.example","apiKey":"k","modelId":" "}), &m).unwrap_err(), "model test input required");
        assert_eq!(test_model(&json!({"baseUrl":"x","apiKey":"k","modelId":"m"}), &m).unwrap_err(), "invalid base URL");
    }
    #[test]
    fn test_model_400_is_rechecked_with_model_lookup() {
        let m = Mock::new(|r| if r.method == "POST" { st(400, json!({"error":{"message":"unsupported"}})) } else { ok(json!({})) });
        assert_eq!(test_model(&json!({"baseUrl":"https://x.example/v1","apiKey":"k","modelId":"img model"}), &m).unwrap(), json!({"success":true}));
        assert_eq!(m.urls()[1], "GET https://x.example/v1/models/img%20model");
        let m = Mock::new(|r| if r.method == "POST" { st(400, json!({"error":{"message":"unsupported"}})) } else { st(404, json!({})) });
        assert_eq!(test_model(&json!({"baseUrl":"https://x.example/v1","apiKey":"k","modelId":"m"}), &m).unwrap()["error"]["message"], "unsupported");
        // anthropic format is not re-checked
        let m = Mock::new(|_| st(400, json!({"error":{"message":"x"}})));
        test_model(&json!({"baseUrl":"https://a.example","apiKey":"k","modelId":"m","apiFormat":"anthropic-messages"}), &m).unwrap();
        assert_eq!(m.urls().len(), 1);
    }
    #[test]
    fn responses_probe_sends_input_as_a_list_of_items() {
        let m = Mock::new(|_| ok(json!({})));
        let r = test_model(&json!({"baseUrl":"https://chatgpt.com/backend-api/codex","apiKey":"k","modelId":"gpt-6-luna","apiFormat":"openai-responses"}), &m).unwrap();
        assert_eq!(r, json!({"success":true}));
        let s = m.seen.lock().unwrap();
        assert_eq!((s[0].0.as_str(), s[0].1.as_str()), ("POST", "https://chatgpt.com/backend-api/codex/responses"));
        let b: Value = serde_json::from_str(&s[0].3).unwrap();
        assert!(b["input"].is_array(), "input must be a list of items, got {}", b["input"]);
        assert_eq!(b["input"], json!([{"role":"user","content":[{"type":"input_text","text":"ping"}]}]));
        assert_eq!(b["max_output_tokens"], json!(16));
    }
    #[test]
    fn responses_400_is_reported_instead_of_masked_by_the_model_lookup() {
        let m = Mock::new(|r| if r.method == "POST" { st(400, json!({"detail":"Input must be a list"})) } else { ok(json!({"id":"gpt-6-luna"})) });
        let v = test_model(&json!({"baseUrl":"https://chatgpt.com/backend-api/codex","apiKey":"k","modelId":"gpt-6-luna","apiFormat":"openai-responses"}), &m).unwrap();
        assert_eq!(v["success"], json!(false), "{v}");
        assert_eq!(v["error"]["message"], "Input must be a list");
        assert_eq!(m.urls(), ["POST https://chatgpt.com/backend-api/codex/responses"], "a 400 on /responses must not be re-checked as a model lookup");
    }
    #[test]
    fn proxy_resolution_matches_reference_order() {
        let env = |pairs: &'static [(&'static str, &'static str)]| move |k: &str| pairs.iter().find(|(a, _)| *a == k).map(|(_, v)| v.to_string());
        let u = Url::parse("https://api.example.com/v1/").unwrap();
        assert_eq!(proxy_for(&u, &env(&[])), None);
        assert_eq!(proxy_for(&u, &env(&[("HTTPS_PROXY", "p:3128")])).as_deref(), Some("http://p:3128/"));
        assert_eq!(proxy_for(&u, &env(&[("ZCODE_HTTP_PROXY", "s:1"), ("HTTPS_PROXY", "p:3128")])).as_deref(), Some("http://s:1/"));
        assert_eq!(proxy_for(&u, &env(&[("HTTPS_PROXY", "p:3128"), ("NO_PROXY", ".example.com")])), None);
        assert_eq!(proxy_for(&u, &env(&[("HTTPS_PROXY", "p:3128"), ("NO_PROXY", "example.com:8443")])).as_deref(), Some("http://p:3128/"));
        let h = Url::parse("http://api.example.com/").unwrap();
        assert_eq!(proxy_for(&h, &env(&[("HTTPS_PROXY", "p:3128")])), None);
        assert_eq!(proxy_for(&u, &env(&[("HTTPS_PROXY", "ftp://p")])), None);
    }
    #[test]
    fn handle_routes_status_codes() {
        let m = Mock::new(|_| ok(json!({"data":["a"]})));
        assert!(handle("POST", "/api/v1/other", b"{}", &m).is_none());
        assert_eq!(handle("GET", "/api/v1/model-provider/models", b"", &m).unwrap().0, 405);
        assert_eq!(handle("POST", "/api/v1/model-provider/models", b"nope", &m).unwrap(), (400, json!({"error":"invalid JSON body"})));
        assert_eq!(handle("POST", "/api/v1/model-provider/models", b"[]", &m).unwrap(), (400, json!({"error":"invalid base URL"})));
        let (c, v) = handle("POST", "/api/v1/model-provider/models", br#"{"baseUrl":"https://x.example/v1","apiKey":"k"}"#, &m).unwrap();
        assert_eq!((c, v["models"].clone()), (200, json!(["a"])));
        assert_eq!(handle("POST", "/api/v1/model-provider/test-model", br#"{"baseUrl":"https://x.example/v1","apiKey":"k","modelId":"a"}"#, &m).unwrap(), (200, json!({"success":true})));
    }
    #[cfg(feature = "net")]
    #[test]
    fn real_socket_round_trip_and_401() {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let t = std::thread::spawn(move || {
            for (i, c) in l.incoming().take(2).enumerate() {
                let mut c = c.unwrap();
                let mut buf = [0u8; 4096];
                let n = c.read(&mut buf).unwrap();
                let req = String::from_utf8_lossy(&buf[..n]).to_lowercase();
                assert!(req.contains("authorization: bearer k"));
                let (status, body) = if i == 0 { ("200 OK", r#"{"data":[{"id":"m1"}]}"#) } else { ("401 Unauthorized", r#"{"error":{"message":"bad"}}"#) };
                write!(c, "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).unwrap();
            }
        });
        let base = format!("http://127.0.0.1:{port}/v1");
        let r = discover(&json!({"baseUrl":base,"apiKey":"k"}), &UreqDiscovery).unwrap();
        assert_eq!(r["models"], json!(["m1"]));
        assert_eq!(discover(&json!({"baseUrl":base,"apiKey":"k"}), &UreqDiscovery).unwrap_err(), "provider returned 401: bad");
        t.join().unwrap();
    }
}
