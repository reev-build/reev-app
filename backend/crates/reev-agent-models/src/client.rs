//! `HttpModelClient`: the concrete `ModelProvider`. Builds the wire request, applies the model's option maps,
//! streams over the transport, decodes, and retries with backoff when nothing was delivered yet.
use crate::anthropic::{self, AnthropicDecoder};
use crate::auth::{AuthSource, Renewal};
use crate::decode::Decoder;
use crate::openai::{self, ChatDecoder, ResponsesDecoder};
use crate::retry::*;
use crate::rules::{ModelRules, ResolvedModel};
use crate::sse::SseParser;
use crate::transport::*;
use crate::types::*;
use serde_json::Value;
use std::sync::Arc;

pub struct HttpModelClient {
    pub endpoint: ModelEndpoint,
    auth: Arc<dyn AuthSource>,
    transport: Arc<dyn HttpTransport>,
    retry: RetryPolicy,
    sleeper: Arc<dyn Sleeper>,
    resolved: ResolvedModel,
    gzip_min: Option<usize>,
    on_retry: Option<Arc<dyn Fn(u32, std::time::Duration, &str) + Send + Sync>>,
    cache_policy: Option<(crate::cache_policy::CachePolicy, Option<String>)>,
    last: std::sync::Mutex<crate::timing::Timings>,
    connect_ms: u64,
    /// Documented alternate base URL, set after the configured one was refused as moved (see `gate::alternate_base`).
    switched_base: std::sync::Mutex<Option<String>>,
    /// Gemini Live: WebSocket transport, and whether this model was found to need AUDIO + transcription.
    live: Arc<dyn crate::live_ws::LiveTransport>,
    live_transcribe: std::sync::atomic::AtomicBool,
}

impl HttpModelClient {
    pub fn new(endpoint: ModelEndpoint, auth: Arc<dyn AuthSource>, transport: Arc<dyn HttpTransport>, rules: &ModelRules) -> Result<Self, ModelError> {
        let resolved = rules.resolve(&endpoint.model_id, endpoint.api_type, &endpoint.base_url)?;
        Ok(Self { endpoint, auth, transport, retry: RetryPolicy::default(), sleeper: Arc::new(RealSleeper), resolved, cache_policy: None, gzip_min: None, on_retry: None, last: Default::default(), connect_ms: 0, switched_base: Default::default(), live: Arc::new(crate::live_ws::TungsteniteTransport::default()), live_transcribe: Default::default() })
    }
    /// Default HTTPS transport (ureq + rustls/ring) and the built-in rules.
    #[cfg(feature = "net")]
    pub fn with_defaults(endpoint: ModelEndpoint, auth: Arc<dyn AuthSource>) -> Result<Self, ModelError> {
        Self::new(endpoint, auth, Arc::new(UreqTransport::new()), &ModelRules::builtin())
    }
    pub fn with_retry(mut self, p: RetryPolicy) -> Self { self.retry = p; self }
    /// Provider-specific cache shaping; `session_key` routes OpenAI requests of one conversation together.
    pub fn with_cache_policy(mut self, p: crate::cache_policy::CachePolicy, session_key: Option<String>) -> Self { self.cache_policy = Some((p, session_key)); self }
    /// Gzip request bodies of at least `min_bytes` (`content-encoding: gzip`). Opt-in: only for gateways known to accept it
    /// (first-party APIs do not document request compression). Saves upload bytes on cellular for long histories.
    pub fn with_gzip(mut self, min_bytes: usize) -> Self { self.gzip_min = Some(min_bytes); self }
    /// Called before each backoff sleep: (attempt, delay, reason). Early provider error reporting for the UI.
    pub fn on_retry(mut self, f: impl Fn(u32, std::time::Duration, &str) + Send + Sync + 'static) -> Self { self.on_retry = Some(Arc::new(f)); self }
    /// Connect cost to attribute to this client's first request (from `ConnectProbe::probe_connect`).
    pub fn with_connect_ms(mut self, ms: u64) -> Self { self.connect_ms = ms; self }
    /// Timings of the last `stream_turn`: ttfb of the attempt that produced the result, total including retries.
    pub fn last_timings(&self) -> crate::timing::Timings { *self.last.lock().unwrap_or_else(|e| e.into_inner()) }
    pub fn with_live_transport(mut self, t: Arc<dyn crate::live_ws::LiveTransport>) -> Self { self.live = t; self }
    pub fn with_sleeper(mut self, s: Arc<dyn Sleeper>) -> Self { self.sleeper = s; self }
    /// Effective reasoning levels decided by the caller: user-configured levels (Settings model editor)
    /// win over the resolved rule spec, so build_body validates and maps against what the composer offered.
    pub fn with_reasoning_levels(mut self, levels: Option<Vec<String>>) -> Self {
        if let Some(l) = levels { self.resolved.info.reasoning_levels = l; }
        self
    }
    /// User-configured reasoning map (Settings model editor) recompiled over the resolved one; the
    /// max-output map is kept. Same precedence as with_reasoning_levels.
    pub fn with_reasoning_mapping(mut self, map: Option<String>) -> Result<Self, ModelError> {
        if let Some(m) = map {
            self.resolved.maps = self.resolved.maps.with_reasoning_map(&m).map_err(|e| ModelError::Config(format!("option map for {}: {e}", self.endpoint.model_id)))?;
        }
        Ok(self)
    }

    /// Full request body for a turn (public for tests / debugging / token accounting).
    pub fn build_body(&self, req: &TurnRequest) -> Result<Value, ModelError> {
        let m = &self.endpoint.model_id;
        let base = match self.endpoint.api_type {
            ApiType::AnthropicMessages => anthropic::build_body(m, req),
            ApiType::OpenAiChat => openai::build_chat_body(m, req),
            ApiType::OpenAiResponses => openai::build_responses_body(m, req),
            ApiType::GoogleLive => crate::live::build_body(m, req, self.live_forced()),
        };
        let levels = &self.resolved.info.reasoning_levels;
        // An empty level is "this model has no level": nothing to validate and nothing to write.
        let level = if req.reasoning_level.is_empty() || levels.is_empty() || levels.contains(&req.reasoning_level) { Some(req.reasoning_level.clone()).filter(|l| !l.is_empty()) } else {
            return Err(ModelError::InvalidOption { code: "reasoning-level-not-supported", message: format!("reasoning level {:?} is not supported by {} (allowed: {})", req.reasoning_level, m, levels.join(", ")) });
        };
        let max = self.resolved.info.max_output_tokens.map_or(req.max_output_tokens, |c| req.max_output_tokens.min(c)).max(1);
        let mut body = self.resolved.maps.apply(&base, level.as_deref(), max).map_err(|e| ModelError::Config(e.to_string()))?;
        // Gemini's OpenAI-compatible endpoint is Gemini's own Schema parser: tool parameters go through the same
        // whitelist as the Live setup frame, or the first send dies on a field the reference never sends.
        if self.endpoint.api_type == ApiType::OpenAiChat && crate::live::is_google_endpoint(&self.endpoint.base_url) {
            crate::live::clean_chat_tools(&mut body);
        }
        if let Some((p, k)) = &self.cache_policy { crate::cache_policy::apply(self.endpoint.api_type, &self.endpoint.base_url, &mut body, p, k.as_deref()); }
        if self.endpoint.api_type == ApiType::OpenAiResponses && self.endpoint.base_url.contains("chatgpt.com/backend-api/codex") {
            // Codex backend requirements: stateless, encrypted reasoning carried back, parallel tool calls.
            body["store"] = serde_json::json!(false);
            body["include"] = serde_json::json!(["reasoning.encrypted_content"]);
            body["parallel_tool_calls"] = serde_json::json!(true);
        }
        Ok(body)
    }
    fn url(&self) -> String {
        let sw = self.switched_base.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let b = sw.as_ref().unwrap_or(&self.endpoint.base_url);
        match self.endpoint.api_type {
            ApiType::AnthropicMessages => anthropic::messages_url(b),
            ApiType::OpenAiChat => openai::chat_url(b),
            ApiType::OpenAiResponses => openai::responses_url(b),
            ApiType::GoogleLive => crate::live::ws_url(b),
        }
    }
    fn decoder(&self) -> Box<dyn Decoder> {
        match self.endpoint.api_type {
            ApiType::AnthropicMessages => Box::new(AnthropicDecoder::new()),
            ApiType::OpenAiChat => Box::new(ChatDecoder::new()),
            ApiType::OpenAiResponses => Box::new(ResponsesDecoder::new()),
            // Gemini Live never goes through the SSE path (`attempt_live`).
            ApiType::GoogleLive => Box::new(ChatDecoder::new()),
        }
    }
    fn headers(&self) -> Result<Vec<(String, String)>, ModelError> {
        let mut h = vec![("content-type".to_string(), "application/json".to_string()), ("accept".into(), "text/event-stream".into())];
        h.extend(self.auth.headers(self.endpoint.api_type)?);
        for (k, v) in &self.endpoint.headers {
            h.retain(|(x, _)| !x.eq_ignore_ascii_case(k));
            h.push((k.clone(), v.clone()));
        }
        Ok(h)
    }

    fn live_forced(&self) -> bool { self.endpoint.headers.iter().any(|(k, _)| k.eq_ignore_ascii_case(crate::live::FORCE_TRANSCRIBE_HEADER)) }

    /// One Gemini Live turn over a WebSocket. TEXT output first; if the server refuses it (audio-only model), the same attempt
    /// repeats as AUDIO + output transcription (audio dropped) and the model is remembered as needing it.
    fn attempt_live(&self, body: &[u8], cancel: &CancelToken, sink: &mut dyn FnMut(StreamEvent)) -> (Result<TurnResult, ModelError>, bool) {
        use crate::live_ws::{LiveError, LiveRequest, RunError};
        let mut frames: Value = match serde_json::from_slice(body) { Ok(v) => v, Err(e) => return (Err(ModelError::Config(e.to_string())), false) };
        let mut headers = match self.auth.headers(self.endpoint.api_type) { Ok(h) => h, Err(e) => return (Err(e), false) };
        for (k, v) in &self.endpoint.headers {
            if k.to_ascii_lowercase().starts_with("x-reev-") { continue; }
            headers.retain(|(x, _)| !x.eq_ignore_ascii_case(k));
            headers.push((k.clone(), v.clone()));
        }
        let url = self.url();
        let forced = self.live_forced();
        if !forced && self.live_transcribe.load(std::sync::atomic::Ordering::Relaxed) { crate::live::to_transcribe(&mut frames["setup"]); }
        let mut fell_back = false;
        loop {
            let transcribe = crate::live::is_transcribe(&frames["setup"]);
            let (setup, content) = (frames["setup"].clone(), frames["clientContent"].clone());
            let setup_s = serde_json::json!({"setup": setup}).to_string();
            let content_s = serde_json::json!({"clientContent": content}).to_string();
            // RefCell: the transport calls the frame callback and the quiet-read tick through two closures.
            let dec = std::cell::RefCell::new(crate::live::LiveDecoder::new(transcribe));
            let sent = std::time::Instant::now();
            let mut ttfb: Option<u64> = None;
            let mut model_err: Option<ModelError> = None;
            let r = self.live.run(&LiveRequest { url: &url, headers: &headers, setup: &setup_s, content: &content_s }, cancel, &mut |frame| {
                if ttfb.is_none() { ttfb = Some(sent.elapsed().as_millis() as u64); }
                match dec.borrow_mut().feed(frame, sink) { Ok(d) => Ok(d), Err(e) => { model_err = Some(e.clone()); Err(e) } }
            }, &mut || dec.borrow_mut().tick());
            self.last.lock().unwrap_or_else(|e| e.into_inner()).ttfb_ms = ttfb.unwrap_or(0);
            let d = dec.into_inner();
            let emitted = d.emitted();
            let (setup_done, gen_done) = (d.setup_done(), d.generation_complete());
            let err = match r {
                Ok(()) => return (Ok(d.finish(sink)), emitted),
                Err(RunError::Model(e)) => return (Err(model_err.unwrap_or(e)), emitted),
                Err(RunError::Live(LiveError::Cancelled)) => return (Err(ModelError::Cancelled), emitted),
                Err(RunError::Live(LiveError::Http { status, body })) => return (Err(crate::retry::classify_http(status, &body, None)), emitted),
                Err(RunError::Live(LiveError::Io(m))) => return (Err(ModelError::Network(m)), emitted),
                Err(RunError::Live(LiveError::Closed { code, reason })) => {
                    // Normal close after the model finished generating: the turn is complete.
                    if gen_done && matches!(code, 1000 | 1005 | 1006) { return (Ok(d.finish(sink)), emitted); }
                    // A refusal that names the declared BLOCKING tool behavior: drop the behavior and retry (each retry
                    // removes one capability, so the loop terminates). Other refusals keep the modality fallback.
                    if crate::live::behavior_rejected(code, &reason, setup_done) && crate::live::has_behavior(&frames["setup"]) {
                        crate::live::strip_behavior(&mut frames["setup"]);
                        continue;
                    }
                    if !transcribe && !forced && !emitted && !fell_back && crate::live::text_rejected(code, &reason, setup_done) {
                        fell_back = true;
                        crate::live::to_transcribe(&mut frames["setup"]);
                        self.live_transcribe.store(true, std::sync::atomic::Ordering::Relaxed);
                        continue;
                    }
                    crate::live::close_error(code, &reason, transcribe)
                }
            };
            return (Err(err), emitted);
        }
    }

    fn attempt(&self, body: &[u8], cancel: &CancelToken, sink: &mut dyn FnMut(StreamEvent)) -> (Result<TurnResult, ModelError>, bool) {
        if self.endpoint.api_type == ApiType::GoogleLive { return self.attempt_live(body, cancel, sink); }
        let mut headers = match self.headers() { Ok(h) => h, Err(e) => return (Err(e), false) };
        let gz;
        let body: &[u8] = match self.gzip_min.filter(|m| body.len() >= *m).and_then(|_| gzip(body)) {
            Some(z) => { headers.push(("content-encoding".into(), "gzip".into())); gz = z; &gz }
            None => body,
        };
        let url = self.url();
        let mut dec = self.decoder();
        let mut sse = SseParser::new();
        let mut err: Option<ModelError> = None;
        let mut complete = false;
        let sent = std::time::Instant::now();
        let mut ttfb: Option<u64> = None;
        let res = self.transport.post_stream(&HttpRequest { url: &url, headers: &headers, body }, &mut |chunk| {
            if ttfb.is_none() { ttfb = Some(sent.elapsed().as_millis() as u64); }
            if cancel.is_cancelled() { err = Some(ModelError::Cancelled); return false; }
            for ev in sse.feed(chunk) {
                if complete { continue; } // terminal event already seen: anything after it (duplicate [DONE], junk) is ignored
                match dec.feed(&ev, sink) {
                    Ok(done) => if done { complete = true; },
                    Err(e) => { err = Some(e); return false; }
                }
            }
            // Always keep draining the response body, whether or not the terminal
            // event arrived: a truncated SSE stream still counts as received, and
            // the partial result is finalized by dec.finish() after the stream ends.
            true
        });
        self.last.lock().unwrap_or_else(|e| e.into_inner()).ttfb_ms = ttfb.unwrap_or(0);
        let emitted = dec.emitted();
        if let Some(e) = err { return (Err(e), emitted); }
        match res {
            Err(TransportError::Status { status, retry_after, body }) => {
                if let Some(g) = crate::gate::classify(status, &body) {
                    let detail = format!("{status} {}", extract_message(&body));
                    return (Err(ModelError::Gate { code: g.code().into(), message: crate::gate::tag(g, &detail) }), false);
                }
                return (Err(classify_http(status, &body, retry_after)), false);
            }
            Err(TransportError::Io(m)) => return (Err(ModelError::Network(m)), emitted),
            Ok(()) => {}
        }
        if cancel.is_cancelled() { return (Err(ModelError::Cancelled), emitted); }
        for ev in sse.finish() {
            if complete { break; }
            if let Err(e) = dec.feed(&ev, sink) { return (Err(e), dec.emitted()); }
        }
        (dec.finish(sink), dec.emitted())
    }
}

/// Gzip with the pure-Rust backend. None on failure (the plain body is sent instead).
pub fn gzip(data: &[u8]) -> Option<Vec<u8>> {
    use std::io::Write;
    let mut e = flate2::write::GzEncoder::new(Vec::with_capacity(data.len() / 4 + 32), flate2::Compression::new(6));
    e.write_all(data).ok()?;
    e.finish().ok()
}

/// A rate-limit error that will not clear within a retry budget: plan window used up, no balance, or a reset hours away.
/// Retrying only burns time; the error goes up so the quota banner can show it.
fn quota_wall(e: &ModelError) -> bool {
    let ModelError::RateLimited { message, .. } = e else { return false };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    crate::quota::classify("", "rate_limited", message, now).is_some()
}

fn rand01() -> f64 {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(1) as u64;
    let mut x = n.wrapping_mul(0x9E3779B97F4A7C15) | 1;
    x ^= x >> 12; x ^= x << 25; x ^= x >> 27;
    ((x.wrapping_mul(0x2545F4914F6CDD1D) >> 11) as f64) / ((1u64 << 53) as f64)
}

impl ModelProvider for HttpModelClient {
    fn stream_turn(&self, req: &TurnRequest, cancel: &CancelToken, sink: &mut dyn FnMut(StreamEvent)) -> Result<TurnResult, ModelError> {
        let mut body = serde_json::to_vec(&self.build_body(req)?).map_err(|e| ModelError::Config(e.to_string()))?;
        let mut attempt = 0u32;
        let mut refreshed = false;
        let mut strips = 0u32;
        let mut moved = false;
        let mut waited = std::time::Duration::ZERO;
        let started = std::time::Instant::now();
        *self.last.lock().unwrap_or_else(|e| e.into_inner()) = crate::timing::Timings { connect_ms: self.connect_ms, ..Default::default() };
        loop {
            attempt += 1;
            let (r, emitted) = self.attempt(&body, cancel, sink);
            { let mut l = self.last.lock().unwrap_or_else(|e| e.into_inner()); l.attempts = attempt; l.total_ms = started.elapsed().as_millis() as u64; }
            let e = match r { Ok(t) => return Ok(t), Err(e) => e };
            if matches!(e, ModelError::Cancelled) { return Err(e); }
            // A server that names a param we injected: drop that one and send once more, up to MAX_STRIP_RETRIES times
            // (a server that complains one field at a time needs one attempt per field). Only for
            // openai-chat-completions, only before anything streamed, and only a rejection that names a param the body
            // carries - a blind strip on every 400 would turn one clear error into a pile of vaguer ones.
            if !emitted && strips < openai::MAX_STRIP_RETRIES {
                if let ModelError::BadRequest { status, message } = &e {
                    if self.endpoint.api_type == ApiType::OpenAiChat {
                        if let Some(next) = openai::strip_rejected_param(&body, *status, message) {
                            strips += 1;
                            body = next;
                            sink(StreamEvent::Retrying { attempt, delay: std::time::Duration::ZERO, reason: format!("removed a parameter the server refused: {message}") });
                            continue;
                        }
                    }
                }
            }
            // A vendor whose base URL moved (documented alternate): one retry on the new base. Never a change of client identity.
            if !emitted && !moved {
                let refused = matches!(&e, ModelError::Gate { code, .. } if code == "free-tier") || matches!(&e, ModelError::BadRequest { status, .. } if *status == 404 || *status == 410);
                if refused {
                    if let Some(alt) = crate::gate::alternate_base(&self.endpoint.base_url, self.endpoint.api_type) {
                        moved = true;
                        *self.switched_base.lock().unwrap_or_else(|x| x.into_inner()) = Some(alt);
                        continue;
                    }
                }
            }
            // One renewal, one more send, never a loop. What happens next depends on why the renewal failed: a
            // refusal is a real loss of entitlement and the caller's unauthorized path is right to treat it as one,
            // while an unreachable refresh endpoint is a network blip that must not sign anyone out - and the error
            // has to say which of the two it was.
            if matches!(e, ModelError::Auth { .. }) && !refreshed && !emitted {
                refreshed = true;
                match self.auth.renew() {
                    Renewal::Renewed => continue,
                    Renewal::Refused | Renewal::None => return Err(e),
                    Renewal::Unreachable => {
                        return Err(ModelError::RenewalUnreachable { message: format!("the provider refused the request ({e}) and the sign-in could not be renewed") })
                    }
                }
            }
            if emitted || !e.is_retryable() || quota_wall(&e) || attempt >= self.retry.max_attempts { return Err(e); }
            let delay = self.retry.delay(attempt, &e, rand01());
            if waited + delay > self.retry.max_total_delay { return Err(e); }
            waited += delay;
            if let Some(f) = &self.on_retry { f(attempt, delay, &e.to_string()); }
            sink(StreamEvent::Retrying { attempt, delay, reason: e.to_string() });
            if !self.sleeper.sleep(delay, cancel) { return Err(ModelError::Cancelled); }
        }
    }
    fn model_info(&self) -> ModelInfo { self.resolved.info.clone() }
}

#[cfg(test)]
mod gzip_tests {
    #[test]
    fn gzip_roundtrip_shrinks_repetitive_json() {
        use std::io::Read;
        let body = serde_json::to_vec(&serde_json::json!({"m": "مرحبا ".repeat(2000)})).unwrap();
        let z = super::gzip(&body).unwrap();
        assert!(z.len() < body.len() / 5);
        let mut out = vec![];
        flate2::read::GzDecoder::new(&z[..]).read_to_end(&mut out).unwrap();
        assert_eq!(out, body);
    }
}
