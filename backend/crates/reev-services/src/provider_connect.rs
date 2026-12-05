//! provider-settings `discoverModels` / `testModelConnectivity` backing (hub side).
//!
//! The settings page owns the form; the hub owns the network. A discover or test call resolves the
//! target (saved provider config, optionally overlaid with the unsaved draft), then issues ONE
//! bounded request: the api key never leaves the host and DNS resolution is bounded by a watchdog
//! (ureq times out on connect/read but NOT on getaddrinfo).
//!
//! Reference: 9router/Codex usage probes and the TS `providerSettingsConnectivity.ts` facade, whose
//! result shape (`{success, error?.message}`) is reused via
//! `model_provider::test_provider_settings_connectivity`.

use crate::oauth_providers::{HttpClient, HttpRequest};
use serde_json::{json, Value};
use std::time::Duration;

/// Whole-call budget for a discover/test probe, including DNS resolution.
pub const DISCOVER_TIMEOUT: Duration = Duration::from_secs(15);
pub const TEST_TIMEOUT: Duration = Duration::from_secs(20);
/// The account probe behind a settings button: one attempt, short enough that the button cannot hang.
pub const ACCOUNT_TEST_TIMEOUT: Duration = Duration::from_secs(12);

/// Resolved probe target: where to ask and how to authenticate.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub base_url: String,
    /// `openai-chat-completions` | `openai-responses` | `anthropic-messages` (api.type / draft.apiFormat).
    pub api_type: String,
    pub api_key: Option<String>,
    /// Extra request headers for providers that authenticate with more than a key (an account bearer plus its
    /// identity headers). Appended after the key headers, never duplicating one by name.
    pub headers: Vec<(String, String)>,
}

impl Target {
    /// Saved provider config (`{api:{type,baseUrl}, access:{apiKey}}`); missing pieces are reported, not guessed.
    pub fn from_config(config: &Value) -> Result<Self, String> {
        let base_url = config
            .get("api")
            .and_then(|a| a.get("baseUrl"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if base_url.is_empty() {
            return Err("provider has no baseUrl".into());
        }
        let api_type = config
            .get("api")
            .and_then(|a| a.get("type"))
            .and_then(Value::as_str)
            .unwrap_or("openai-chat-completions")
            .to_string();
        let api_key = config
            .get("access")
            .and_then(|a| a.get("apiKey"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|k| !k.is_empty())
            .map(String::from);
        Ok(Self { base_url, api_type, api_key, headers: vec![] })
    }

    /// Unsaved draft overlay (`{baseUrl?, apiFormat?, apiKey?}`); an empty apiKey keeps the stored one.
    pub fn overlay_draft(&mut self, draft: &Value) -> Result<(), String> {
        if let Some(b) = draft.get("baseUrl").and_then(Value::as_str).map(str::trim).filter(|b| !b.is_empty()) {
            self.base_url = b.to_string();
        }
        if let Some(f) = draft.get("apiFormat").and_then(Value::as_str).map(str::trim).filter(|f| !f.is_empty()) {
            self.api_type = f.to_string();
        }
        if let Some(k) = draft.get("apiKey").and_then(Value::as_str).map(str::trim).filter(|k| !k.is_empty()) {
            self.api_key = Some(k.to_string());
        }
        if self.base_url.trim().is_empty() {
            return Err("baseUrl must be non-empty".into());
        }
        Ok(())
    }

    /// Why this api format cannot be probed, if it cannot. None today: `google-liveapi` is spoken by the engine now
    /// (`live.rs`) and is probed through the REST `models` resource (see `is_live`). Keep the guard for the next api type.
    fn unsupported(&self) -> Option<String> {
        None
    }

    fn is_anthropic(&self) -> bool {
        self.api_type.contains("anthropic")
    }

    /// Google Live API (`google-liveapi`): the chat itself is a WebSocket, Discover/test use the REST `models` resource.
    fn is_live(&self) -> bool {
        self.api_type.contains("liveapi")
    }

    /// Versioned API root: Anthropic endpoints live under `/v1`; a base that already ends in `/v1`
    /// (OpenAI convention) is used as-is. Google: `{host}/v1beta` unless the base names a version.
    fn api_root(&self) -> String {
        let b = self.base_url.trim_end_matches('/');
        if self.is_live() {
            return if b.ends_with("/v1beta") || b.ends_with("/v1alpha") || b.ends_with("/v1") { b.to_string() } else { format!("{b}/v1beta") };
        }
        if self.is_anthropic() && !b.ends_with("/v1") {
            format!("{b}/v1")
        } else {
            b.to_string()
        }
    }

    fn auth_headers(&self) -> Vec<(String, String)> {
        let mut h = vec![];
        if let Some(k) = &self.api_key {
            if self.is_live() {
                h.push(("x-goog-api-key".into(), k.clone()));
            } else if self.is_anthropic() {
                h.push(("x-api-key".into(), k.clone()));
                h.push(("anthropic-version".into(), "2023-06-01".into()));
            } else {
                h.push(("Authorization".into(), format!("Bearer {k}")));
            }
        }
        for (k, v) in &self.headers {
            if !h.iter().any(|(x, _): &(String, String)| x.eq_ignore_ascii_case(k)) {
                h.push((k.clone(), v.clone()));
            }
        }
        h
    }

    fn models_request(&self) -> HttpRequest {
        HttpRequest {
            method: "GET",
            url: if self.is_live() { format!("{}/models?pageSize=1000", self.api_root()) } else { format!("{}/models", self.api_root()) },
            headers: self.auth_headers(),
            body: None,
            timeout_ms: DISCOVER_TIMEOUT.as_millis() as u64,
        }
    }

    /// Smallest billable probe the api format accepts (max_tokens 1; Responses floor is 16).
    fn test_request(&self, model_id: &str) -> HttpRequest {
        let root = self.api_root();
        if self.is_live() {
            // The chat is a WebSocket; this checks the key and that the model exists (see `live_model_ok` for the bidi check).
            let id = model_id.trim().trim_start_matches("models/");
            return HttpRequest { method: "GET", url: format!("{root}/models/{id}"), headers: self.auth_headers(), body: None, timeout_ms: TEST_TIMEOUT.as_millis() as u64 };
        }
        let (url, body) = if self.is_anthropic() {
            (
                format!("{root}/messages"),
                json!({"model": model_id, "max_tokens": 1, "messages": [{"role": "user", "content": "ping"}]}),
            )
        } else if self.api_type.contains("responses") {
            (
                format!("{root}/responses"),
                json!({"model": model_id, "input": "ping", "max_output_tokens": 16, "stream": false}),
            )
        } else {
            (
                format!("{root}/chat/completions"),
                json!({"model": model_id, "messages": [{"role": "user", "content": "ping"}], "max_tokens": 1, "stream": false}),
            )
        };
        let mut headers = self.auth_headers();
        headers.push(("Content-Type".into(), "application/json".into()));
        HttpRequest { method: "POST", url, headers, body: Some(body.to_string()), timeout_ms: TEST_TIMEOUT.as_millis() as u64 }
    }
}

/// Runs `f` on a worker thread and abandons it after `dur`: a DNS hang inside ureq must not pin the
/// hub, and a panic must surface as an error, not silence. Mirrors the sign-in exchange watchdog.
pub fn run_with_timeout<T, F>(dur: Duration, what: &str, f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    let (tx, rx) = std::sync::mpsc::channel();
    let label = what.to_string();
    let label2 = label.clone();
    std::thread::spawn(move || {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))
            .unwrap_or_else(|_| Err(format!("{label2}: the request worker stopped unexpectedly")));
        let _ = tx.send(r);
    });
    rx.recv_timeout(dur)
        .map_err(|_| format!("{label}: no answer within {}s (DNS, connect or read)", dur.as_secs()))?
}

fn status_error(prefix: &str, status: u16, body: &str) -> String {
    let snippet: String = body.chars().take(200).collect();
    if snippet.trim().is_empty() {
        format!("{prefix}: HTTP {status}")
    } else {
        format!("{prefix}: HTTP {status}: {}", snippet.trim())
    }
}

/// GET {base}/models per api format; returns the `{success, models|[{id,name}]|error}` envelope.
pub fn discover_models_with(client: std::sync::Arc<dyn HttpClient>, target: &Target) -> Value {
    if let Some(why) = target.unsupported() {
        log::info!("REEV_PROVIDER discover refused reason=unsupportedApi api={}", target.api_type);
        return json!({"success": false, "error": {"message": format!("discoverModels: {why}")}});
    }
    let req = target.models_request();
    match run_with_timeout(DISCOVER_TIMEOUT, "discoverModels", move || client.send(req).map_err(|e| e)) {
        Err(message) => return json!({"success": false, "error": {"message": message}}),
        Ok(resp) => {
            if !(200..300).contains(&resp.status) {
                return json!({"success": false, "error": {"message": status_error("discoverModels", resp.status, &resp.body)}});
            }
            let parsed: Value = match serde_json::from_str(&resp.body) {
                Ok(v) => v,
                Err(e) => return json!({"success": false, "error": {"message": format!("discoverModels: response is not JSON ({e})")}}),
            };
            if target.is_live() {
                // models.list: keep what can open a Live (bidiGenerateContent) session; `models/x` -> `x`.
                let models: Vec<Value> = parsed
                    .get("models")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter(|m| live_supports_bidi(m))
                            .filter_map(|m| {
                                let full = m.get("name").and_then(Value::as_str)?;
                                let id = full.strip_prefix("models/").unwrap_or(full);
                                let name = m.get("displayName").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(id);
                                let mut e = json!({"id": id, "name": name});
                                enrich(&mut e, m);
                                Some(e)
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                return json!({"success": true, "models": models});
            }
            let models: Vec<Value> = parsed
                .get("data")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|m| {
                            let id = m.get("id").and_then(Value::as_str)?;
                            let name = m.get("display_name").and_then(Value::as_str).or_else(|| m.get("name").and_then(Value::as_str)).unwrap_or(id);
                            let mut e = json!({"id": id, "name": name});
                            enrich(&mut e, m);
                            Some(e)
                        })
                        .collect()
                })
                .unwrap_or_default();
            json!({"success": true, "models": models})
        }
    }
}

/// Whatever the provider actually says about a model, added to `{id, name}` and left out when the body does
/// not carry it: the client keeps these instead of arriving empty on a real device. Names cover the OpenAI
/// (`context_window`, `max_output_tokens`, `input_modalities`), OpenRouter (`architecture.*`) and Gemini
/// (`inputTokenLimit`, `outputTokenLimit`, `supportedGenerationMethods`) spellings.
fn enrich(e: &mut Value, m: &Value) {
    let at = |path: &[&str]| path.iter().try_fold(m, |v, k| v.get(*k)).filter(|v| !v.is_null());
    let u64_of = |paths: &[&[&str]]| paths.iter().find_map(|p| at(p).and_then(Value::as_u64));
    let strs = |paths: &[&[&str]]| -> Option<Vec<String>> {
        let v = paths.iter().find_map(|p| at(p))?;
        let out: Vec<String> = match v {
            Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
            Value::String(s) if !s.trim().is_empty() => vec![s.trim().to_string()],
            _ => vec![],
        };
        (!out.is_empty()).then_some(out)
    };
    let flag = |paths: &[&[&str]]| paths.iter().find_map(|p| at(p).and_then(Value::as_bool));
    if let Some(n) = u64_of(&[&["context_window"], &["contextWindow"], &["context_length"], &["contextLength"], &["max_context_length"], &["maxContextLength"], &["inputTokenLimit"], &["input_token_limit"]]) {
        e["contextWindow"] = json!(n);
    }
    if let Some(n) = u64_of(&[&["max_output_tokens"], &["maxOutputTokens"], &["max_completion_tokens"], &["maxCompletionTokens"], &["outputTokenLimit"], &["output_token_limit"]]) {
        e["maxOutputTokens"] = json!(n);
    }
    if let Some(v) = strs(&[&["input_modalities"], &["inputModalities"], &["architecture", "input_modalities"]]) {
        e["inputModalities"] = json!(v);
    }
    if let Some(v) = strs(&[&["output_modalities"], &["outputModalities"], &["architecture", "output_modalities"]]) {
        e["outputModalities"] = json!(v);
    }
    if let Some(v) = flag(&[&["supports_tools"], &["supportsTools"], &["tool_call"], &["toolCall"], &["function_calling"], &["functionCalling"]]) {
        e["supportsTools"] = json!(v);
    }
    if let Some(v) = strs(&[&["supportedGenerationMethods"], &["supported_generation_methods"]]) {
        e["supportedGenerationMethods"] = json!(v);
    }
}

fn live_supports_bidi(m: &Value) -> bool {
    m.get("supportedGenerationMethods").and_then(Value::as_array).is_some_and(|a| a.iter().any(|x| x == "bidiGenerateContent"))
}

/// Tiny real completion; `Ok(())` only on a 2xx, every other outcome is a readable error.
pub fn test_connectivity_with(client: std::sync::Arc<dyn HttpClient>, target: &Target, model_id: &str) -> Result<(), String> {
    if let Some(why) = target.unsupported() {
        return Err(format!("testModelConnectivity: {why}"));
    }
    let req = target.test_request(model_id);
    let resp = run_with_timeout(TEST_TIMEOUT, "testModelConnectivity", move || client.send(req).map_err(|e| e))?;
    if (200..300).contains(&resp.status) {
        if target.is_live() {
            let m: Value = serde_json::from_str(&resp.body).unwrap_or(Value::Null);
            if !live_supports_bidi(&m) {
                return Err(format!("testModelConnectivity: {model_id} does not support bidiGenerateContent (Live API)"));
            }
        }
        Ok(())
    } else {
        Err(status_error("testModelConnectivity", resp.status, &resp.body))
    }
}

/// Hosts the user pointed a provider at on purpose (a home Ollama, a lab box): the net guard's
/// opt-in list, same policy as the model stack's. Exact hosts only, never suffixes.
pub fn allow_local_hosts(base_urls: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for url in base_urls {
        let Some(rest) = url.split("://").nth(1) else { continue };
        let authority = rest.split('/').next().unwrap_or("");
        let host = if let Some(h) = authority.strip_prefix('[').and_then(|a| a.split(']').next()) {
            h.to_string()
        } else {
            authority.split(':').next().unwrap_or("").to_string()
        };
        if host.is_empty() {
            continue;
        }
        let local = match host.parse::<std::net::IpAddr>() {
            Ok(std::net::IpAddr::V4(v)) => v.is_private() || v.is_loopback() || v.is_link_local(),
            Ok(std::net::IpAddr::V6(v)) => v.is_loopback() || v.is_unique_local() || v.is_unicast_link_local(),
            Err(_) => {
                let h = host.to_ascii_lowercase();
                h == "localhost" || h.ends_with(".lan") || h.ends_with(".local") || h.ends_with(".internal")
            }
        };
        if local && !out.iter().any(|x| x == &host) {
            out.push(host);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oauth_providers::HttpResponse;
    use std::sync::{Arc, Mutex};

    type Rec = Arc<Mutex<Option<(String, Vec<(String, String)>, Option<String>)>>>;

    struct Fake {
        resp: Result<HttpResponse, String>,
        rec: Rec,
    }
    fn fake(resp: Result<HttpResponse, String>) -> (Arc<dyn HttpClient>, Rec) {
        let rec: Rec = Arc::new(Mutex::new(None));
        (Arc::new(Fake { resp, rec: rec.clone() }), rec)
    }
    impl HttpClient for Fake {
        fn send(&self, r: HttpRequest) -> Result<HttpResponse, String> {
            *self.rec.lock().unwrap() = Some((r.url.clone(), r.headers.clone(), r.body.clone()));
            match &self.resp {
                Ok(r) => Ok(HttpResponse { status: r.status, body: r.body.clone() }),
                Err(e) => Err(e.clone()),
            }
        }
    }

    fn openai() -> Target {
        Target { base_url: "https://api.openai.com/v1".into(), api_type: "openai-chat-completions".into(), api_key: Some("sk-test".into()), headers: vec![] }
    }

    #[test]
    fn discover_openai_parses_ids() {
        let (f, rec) = fake(Ok(HttpResponse { status: 200, body: r#"{"data":[{"id":"gpt-5"},{"id":"gpt-5-codex"}]}"#.into() }));
        let v = discover_models_with(f, &openai());
        assert_eq!(v["success"], json!(true));
        let ids: Vec<&str> = v["models"].as_array().unwrap().iter().filter_map(|m| m["id"].as_str()).collect();
        assert_eq!(ids, ["gpt-5", "gpt-5-codex"]);
        let (url, headers, _) = rec.lock().unwrap().take().unwrap();
        assert_eq!(url, "https://api.openai.com/v1/models");
        assert!(headers.contains(&("Authorization".into(), "Bearer sk-test".into())));
    }

    #[test]
    fn discover_anthropic_uses_v1_and_x_api_key() {
        let (f, rec) = fake(Ok(HttpResponse { status: 200, body: r#"{"data":[{"id":"claude-opus-4-8","display_name":"Claude Opus 4.8"}]}"#.into() }));
        let t = Target { base_url: "https://api.anthropic.com".into(), api_type: "anthropic-messages".into(), api_key: Some("k".into()), headers: vec![] };
        let v = discover_models_with(f, &t);
        assert_eq!(v["success"], json!(true));
        assert_eq!(v["models"][0]["name"], json!("Claude Opus 4.8"));
        let (url, headers, _) = rec.lock().unwrap().take().unwrap();
        assert_eq!(url, "https://api.anthropic.com/v1/models");
        assert!(headers.contains(&("x-api-key".into(), "k".into())));
        assert!(headers.contains(&("anthropic-version".into(), "2023-06-01".into())));
    }

    #[test]
    fn discover_http_error_is_reported_not_thrown() {
        let (f, _) = fake(Ok(HttpResponse { status: 401, body: r#"{"error":{"message":"bad key"}}"#.into() }));
        let v = discover_models_with(f, &openai());
        assert_eq!(v["success"], json!(false));
        assert!(v["error"]["message"].as_str().unwrap().contains("401"), "{}", v["error"]["message"]);
    }

    #[test]
    fn discover_keeps_the_fields_an_openai_style_body_carries() {
        let body = r#"{"data":[{"id":"gpt-6","display_name":"GPT-6","context_window":400000,"max_output_tokens":128000,"input_modalities":["text","image"],"output_modalities":["text"],"supports_tools":true}]}"#;
        let (f, _) = fake(Ok(HttpResponse { status: 200, body: body.into() }));
        let v = discover_models_with(f, &openai());
        let m = &v["models"][0];
        assert_eq!((m["id"].clone(), m["name"].clone()), (json!("gpt-6"), json!("GPT-6")));
        assert_eq!(m["contextWindow"], json!(400000));
        assert_eq!(m["maxOutputTokens"], json!(128000));
        assert_eq!(m["inputModalities"], json!(["text", "image"]));
        assert_eq!(m["outputModalities"], json!(["text"]));
        assert_eq!(m["supportsTools"], json!(true));
    }

    #[test]
    fn discover_keeps_the_limits_a_gemini_live_body_carries() {
        let body = r#"{"models":[{"name":"models/gemini-3.1-flash-live-preview","displayName":"Gemini 3.1 Flash Live","inputTokenLimit":1048576,"outputTokenLimit":65536,"supportedGenerationMethods":["bidiGenerateContent"]}]}"#;
        let (f, _) = fake(Ok(HttpResponse { status: 200, body: body.into() }));
        let v = discover_models_with(f, &live());
        let m = &v["models"][0];
        assert_eq!(m["id"], json!("gemini-3.1-flash-live-preview"));
        assert_eq!(m["contextWindow"], json!(1048576));
        assert_eq!(m["maxOutputTokens"], json!(65536));
        assert_eq!(m["supportedGenerationMethods"], json!(["bidiGenerateContent"]));
        assert!(m.get("supportsTools").is_none(), "the provider did not say: {m}");
    }

    #[test]
    fn discover_degrades_to_id_and_name_when_the_body_omits_the_fields() {
        let (f, _) = fake(Ok(HttpResponse { status: 200, body: r#"{"data":[{"id":"m1"},{"id":"m2","display_name":"M2"}]}"#.into() }));
        let v = discover_models_with(f, &openai());
        assert_eq!(v["success"], json!(true));
        assert_eq!(v["models"], json!([{"id": "m1", "name": "m1"}, {"id": "m2", "name": "M2"}]));
    }

    #[test]
    fn target_from_config_and_draft_overlay() {
        let cfg = json!({"api": {"type": "anthropic-messages", "baseUrl": "https://api.anthropic.com"}, "access": {"apiKey": "saved"}});
        let mut t = Target::from_config(&cfg).unwrap();
        assert_eq!(t.api_key.as_deref(), Some("saved"));
        t.overlay_draft(&json!({"apiFormat": "openai-responses", "apiKey": "  "})).unwrap();
        // blank draft key keeps the stored one; apiFormat wins
        assert_eq!(t.api_type, "openai-responses");
        assert_eq!(t.api_key.as_deref(), Some("saved"));
        t.overlay_draft(&json!({"baseUrl": " https://x.example/v1/ ", "apiKey": "new"})).unwrap();
        assert_eq!(t.base_url, "https://x.example/v1/");
        assert_eq!(t.api_key.as_deref(), Some("new"));
        assert!(Target::from_config(&json!({})).is_err());
    }

    #[test]
    fn test_connectivity_chat_completions_body() {
        let (f, rec) = fake(Ok(HttpResponse { status: 200, body: "{}".into() }));
        test_connectivity_with(f, &openai(), "gpt-5").unwrap();
        let (url, _, body) = rec.lock().unwrap().take().unwrap();
        assert_eq!(url, "https://api.openai.com/v1/chat/completions");
        let body: Value = serde_json::from_str(body.as_deref().unwrap()).unwrap();
        assert_eq!(body["model"], json!("gpt-5"));
        assert_eq!(body["max_tokens"], json!(1));
    }

    #[test]
    fn test_connectivity_anthropic_message_body() {
        let (f, rec) = fake(Ok(HttpResponse { status: 200, body: "{}".into() }));
        let t = Target { base_url: "https://api.anthropic.com/".into(), api_type: "anthropic-messages".into(), api_key: None, headers: vec![] };
        test_connectivity_with(f, &t, "claude-opus-4-8").unwrap();
        let (url, headers, body) = rec.lock().unwrap().take().unwrap();
        assert_eq!(url, "https://api.anthropic.com/v1/messages");
        let body: Value = serde_json::from_str(body.as_deref().unwrap()).unwrap();
        assert_eq!(body["max_tokens"], json!(1));
        // no key -> no auth header
        assert!(!headers.iter().any(|(k, _)| k == "x-api-key"));
    }

    #[test]
    fn test_connectivity_error_carries_status_and_snippet() {
        let (f, _) = fake(Ok(HttpResponse { status: 404, body: "model not found".into() }));
        let e = test_connectivity_with(f, &openai(), "nope").unwrap_err();
        assert!(e.contains("404") && e.contains("model not found"), "{e}");
    }

    #[test]
    fn watchdog_bounds_dns_hangs_and_panics() {
        let e = run_with_timeout(Duration::from_millis(50), "probe", || {
            std::thread::sleep(Duration::from_secs(30));
            Ok(())
        })
        .unwrap_err();
        assert!(e.contains("no answer within"), "{e}");
        let e = run_with_timeout(Duration::from_secs(5), "probe", || -> Result<(), String> { panic!("boom") }).unwrap_err();
        assert!(e.contains("stopped unexpectedly"), "{e}");
    }

    #[test]
    fn allow_local_hosts_opts_in_only_literal_local_targets() {
        let hosts = allow_local_hosts(vec![
            "http://192.168.1.20:11434".into(),
            "http://localhost:1234/v1".into(),
            "https://api.openai.com/v1".into(),
            "http://nas.lan".into(),
        ]);
        assert_eq!(hosts, ["192.168.1.20", "localhost", "nas.lan"]);
    }

    fn live() -> Target {
        Target { base_url: "https://generativelanguage.googleapis.com".into(), api_type: "google-liveapi".into(), api_key: Some("gk".into()), headers: vec![] }
    }

    #[test]
    fn discover_google_live_keeps_bidi_models_and_uses_header_key() {
        let body = r#"{"models":[
            {"name":"models/live-a","displayName":"Live A","supportedGenerationMethods":["bidiGenerateContent"]},
            {"name":"models/chat-b","displayName":"Chat B","supportedGenerationMethods":["generateContent"]},
            {"name":"models/live-c","supportedGenerationMethods":["generateContent","bidiGenerateContent"]}]}"#;
        let (c, rec) = fake(Ok(HttpResponse { status: 200, body: body.into() }));
        let v = discover_models_with(c, &live());
        // The body's own fields ride along; nothing is invented for a model that omits them.
        assert_eq!(v["models"][0], json!({"id":"live-a","name":"Live A","supportedGenerationMethods":["bidiGenerateContent"]}));
        assert_eq!(v["models"][1]["id"], json!("live-c"), "{}", v["models"][1]);
        let (url, headers, _) = rec.lock().unwrap().clone().unwrap();
        assert_eq!(url, "https://generativelanguage.googleapis.com/v1beta/models?pageSize=1000");
        assert!(headers.iter().any(|(k, v)| k == "x-goog-api-key" && v == "gk"));
        assert!(!url.contains("gk"), "the key never goes in the URL");
    }

    #[test]
    fn test_google_live_checks_model_exists_and_supports_bidi() {
        let (c, rec) = fake(Ok(HttpResponse { status: 200, body: r#"{"name":"models/live-a","supportedGenerationMethods":["bidiGenerateContent"]}"#.into() }));
        assert!(test_connectivity_with(c, &live(), "live-a").is_ok());
        assert_eq!(rec.lock().unwrap().clone().unwrap().0, "https://generativelanguage.googleapis.com/v1beta/models/live-a");
        let (c, _) = fake(Ok(HttpResponse { status: 200, body: r#"{"name":"models/chat-b","supportedGenerationMethods":["generateContent"]}"#.into() }));
        assert!(test_connectivity_with(c, &live(), "models/chat-b").unwrap_err().contains("bidiGenerateContent"));
        let (c, _) = fake(Ok(HttpResponse { status: 404, body: r#"{"error":{"message":"not found"}}"#.into() }));
        assert!(test_connectivity_with(c, &live(), "nope").is_err());
    }
}

/// Minimal completion through an account provider (the Codex backend a ChatGPT sign-in points at): one short
/// prompt, a tiny max-output, one attempt, no retries. `Ok(())` on a 2xx answer; otherwise the provider's own
/// error text, so a failed test says why. `model_id` is the account's own model, never a hardcoded one.
pub fn test_account_completion(client: std::sync::Arc<dyn HttpClient>, base_url: &str, api_type: &str, bearer: &str, account_id: Option<&str>, model_id: &str) -> Result<(), String> {
    let mut headers = vec![
        ("Authorization".to_string(), format!("Bearer {bearer}")),
        ("originator".to_string(), "codex_cli_rs".to_string()),
        ("OpenAI-Beta".to_string(), "responses=experimental".to_string()),
    ];
    if let Some(id) = account_id {
        headers.push(("chatgpt-account-id".to_string(), id.to_string()));
    }
    let t = Target { base_url: base_url.trim().to_string(), api_type: api_type.to_string(), api_key: None, headers };
    if let Some(why) = t.unsupported() {
        return Err(format!("testModelConnectivity: {why}"));
    }
    let req = t.test_request(model_id);
    let resp = run_with_timeout(ACCOUNT_TEST_TIMEOUT, "testModelConnectivity", move || client.send(req).map_err(|e| e))?;
    if (200..300).contains(&resp.status) {
        Ok(())
    } else {
        Err(status_error("testModelConnectivity", resp.status, &resp.body))
    }
}

#[cfg(test)]
mod probe_tests {
    use super::*;
    use crate::oauth_providers::{HttpClient, HttpRequest, HttpResponse};
    use std::sync::Mutex;

    struct Fake { status: u16, body: String, seen: Mutex<Vec<HttpRequest>> }
    impl HttpClient for Fake {
        fn send(&self, req: HttpRequest) -> Result<HttpResponse, String> {
            self.seen.lock().unwrap().push(req);
            Ok(HttpResponse { status: self.status, body: self.body.clone() })
        }
    }
    fn fake(status: u16, body: &str) -> std::sync::Arc<Fake> {
        std::sync::Arc::new(Fake { status, body: body.to_string(), seen: Mutex::new(vec![]) })
    }

    #[test]
    fn an_account_probe_sends_one_tiny_completion_with_its_identity_headers() {
        let f = fake(200, "{}");
        let client: std::sync::Arc<dyn HttpClient> = f.clone();
        test_account_completion(client, "https://chatgpt.com/backend-api/codex", "openai-responses", "TOK", Some("acct-1"), "gpt-5.5").unwrap();
        let seen = f.seen.lock().unwrap();
        let req = &seen[0];
        assert_eq!(seen.len(), 1, "one attempt, no retries");
        assert_eq!(req.url, "https://chatgpt.com/backend-api/codex/responses");
        let h = |k: &str| req.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(k)).map(|(_, v)| v.clone());
        assert_eq!(h("Authorization").as_deref(), Some("Bearer TOK"));
        assert_eq!(h("originator").as_deref(), Some("codex_cli_rs"));
        assert_eq!(h("chatgpt-account-id").as_deref(), Some("acct-1"));
        assert_eq!(h("OpenAI-Beta").as_deref(), Some("responses=experimental"));
        let body: Value = serde_json::from_str(req.body.as_deref().unwrap()).unwrap();
        assert_eq!(body["model"], serde_json::json!("gpt-5.5"));
        assert_eq!(body["max_output_tokens"], serde_json::json!(16), "a tiny answer is enough");
        assert_eq!(body["stream"], serde_json::json!(false));
    }

    #[test]
    fn a_refused_account_probe_reports_the_provider_text_and_does_not_retry() {
        let f = fake(401, "{\"error\":\"token expired\"}");
        let client: std::sync::Arc<dyn HttpClient> = f.clone();
        let e = test_account_completion(client, "https://chatgpt.com/backend-api/codex", "openai-responses", "TOK", None, "gpt-5.5").unwrap_err();
        assert!(e.contains("401") && e.contains("token expired"), "{e}");
        assert_eq!(f.seen.lock().unwrap().len(), 1);
        assert!(f.seen.lock().unwrap()[0].headers.iter().all(|(k, _)| !k.eq_ignore_ascii_case("chatgpt-account-id")), "no account header when the token carries none");
    }

    #[test]
    fn an_extra_header_never_duplicates_one_the_key_already_set() {
        let t = Target { base_url: "https://x.example/v1".into(), api_type: "openai-chat-completions".into(), api_key: Some("sk-1".into()), headers: vec![("authorization".into(), "Bearer OTHER".into())] };
        let auth: Vec<_> = t.auth_headers().into_iter().filter(|(k, _)| k.eq_ignore_ascii_case("authorization")).collect();
        assert_eq!(auth.len(), 1);
        assert_eq!(auth[0].1, "Bearer sk-1");
    }
}
