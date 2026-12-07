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
    cache_policy: Option<(crate::cache_policy::CachePolicy, Option<String>)>,
    last: std::sync::Mutex<crate::timing::Timings>,
    connect_ms: u64,
    /// Documented alternate base URL, set after the configured one was refused as moved (see `gate::alternate_base`).
    switched_base: std::sync::Mutex<Option<String>>,
    /// Gemini Live: WebSocket transport, and whether this model was found to need AUDIO + transcription.
    live: Arc<dyn crate::live_ws::LiveTransport>,
    live_transcribe: std::sync::atomic::AtomicBool,
    /// Gemini Live: the last Live step was closed by the server before `setupComplete`. Set by `attempt_live`, read by
    /// the retry loop, which caps the attempts for exactly that case (PRE_SETUP_CLOSE_ATTEMPTS).
    live_pre_setup_close: std::sync::atomic::AtomicBool,
    /// Gemini Live: sockets parked between the steps of a reply, and the reply this client is serving.
    sessions: Option<Arc<crate::live_ws::LiveSessions>>,
    session: Option<String>,
}

/// How many attempts a Live socket gets when the server closes it before answering `setupComplete`. A setup that is
/// refused fails the same way every time - the frame is the problem, not the moment - so spending the full retry
/// budget on it only makes the user wait. Mid-session closes keep the full budget: those really can be transient.
const PRE_SETUP_CLOSE_ATTEMPTS: u32 = 3;

/// One Live step's outcome: the decoder, how the transport ended, and the socket when the step kept it open.
struct LiveStep {
    dec: crate::live::LiveDecoder,
    err: Option<crate::live_ws::RunError>,
    model_err: Option<ModelError>,
    kept: Option<Box<dyn crate::live_ws::LiveSession>>,
}

impl HttpModelClient {
    pub fn new(endpoint: ModelEndpoint, auth: Arc<dyn AuthSource>, transport: Arc<dyn HttpTransport>, rules: &ModelRules) -> Result<Self, ModelError> {
        let resolved = rules.resolve(&endpoint.model_id, endpoint.api_type, &endpoint.base_url)?;
        Ok(Self { endpoint, auth, transport, retry: RetryPolicy::default(), sleeper: Arc::new(RealSleeper), resolved, cache_policy: None, gzip_min: None, last: Default::default(), connect_ms: 0, switched_base: Default::default(), live: Arc::new(crate::live_ws::TungsteniteTransport::default()), live_transcribe: Default::default(), live_pre_setup_close: Default::default(), sessions: None, session: None })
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
    /// Connect cost to attribute to this client's first request (from `ConnectProbe::probe_connect`).
    pub fn with_connect_ms(mut self, ms: u64) -> Self { self.connect_ms = ms; self }
    /// Timings of the last `stream_turn`: ttfb of the attempt that produced the result, total including retries.
    pub fn last_timings(&self) -> crate::timing::Timings { *self.last.lock().unwrap_or_else(|e| e.into_inner()) }
    pub fn with_live_transport(mut self, t: Arc<dyn crate::live_ws::LiveTransport>) -> Self { self.live = t; self }
    /// Gemini Live: hold one socket for the whole reply. `sessions` holds the parked sockets, `session` names the reply
    /// they belong to (the engine's session id). Without both, every step opens its own socket.
    pub fn with_live_sessions(mut self, s: Arc<crate::live_ws::LiveSessions>) -> Self { self.sessions = Some(s); self }
    pub fn with_session(mut self, s: Option<String>) -> Self { self.session = s; self }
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
        // Signed thinking may only travel on a request that still declares thinking, and the level that decides that is
        // written by the maps above - so this runs here, after them, never in the protocol builder. Anthropic-only by
        // construction: Gemini's thoughtSignature is keyed to the model version, not to a declared level, and is
        // required on the replayed part whatever the request declares - stripping there would cause the 400 it
        // prevents here. Our Gemini builders also never write a disabled thinking config, so the case cannot arise.
        if self.endpoint.api_type == ApiType::AnthropicMessages {
            anthropic::strip_thinking_unless_declared(&mut body);
        }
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

    /// One Gemini Live step. A reply keeps one WebSocket (see `live_ws::LiveSessions`): the step that opens it sends the
    /// whole history, a step that ends in a tool call parks it, and the next step answers on it with `toolResponse`, so a
    /// reply sends its history once. TEXT output first; if the server refuses it (audio-only model), the same step
    /// repeats as AUDIO + output transcription (audio dropped) and the model is remembered as needing it.
    fn attempt_live(&self, body: &[u8], cancel: &CancelToken, sink: &mut dyn FnMut(StreamEvent)) -> (Result<TurnResult, ModelError>, bool) {
        use crate::live_ws::{LiveError, LiveRequest, RunError, Step};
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
        // The reply this step belongs to and the history it carries. A socket parked under this key may carry the step only
        // when this history is that socket's history plus the turns that came since.
        let turns = frames["clientContent"]["turns"].as_array().map(|a| a.as_slice()).unwrap_or(&[]);
        let reply = match (&self.sessions, crate::live_ws::LiveSessions::key(&url, &crate::live::model_resource(&self.endpoint.model_id), self.session.as_deref())) {
            (Some(_), Some(k)) => Some((k, crate::live_ws::LiveSessions::chain(turns))),
            _ => None,
        };
        let persistent = reply.is_some() && self.live.supports_sessions();
        if let (true, Some((key, chain)), Some(sessions)) = (persistent, &reply, &self.sessions) {
            if let (Some(mut parked), Some(answer)) = (sessions.take(key, chain), crate::live::tool_response(turns)) {
                let answer = answer.to_string();
                let out = self.live_step(cancel, sink, Step::Resume(&answer), Some(&mut *parked.session), parked.transcribe);
                let emitted = out.dec.emitted();
                if out.err.is_none() && emitted {
                    let no_reuse = out.dec.no_reuse();
                    let result = out.dec.finish(sink);
                    // A step that ends in a tool call keeps its socket for the rest of the reply.
                    if no_reuse || result.stop_reason != StopReason::ToolUse { parked.session.close(); }
                    else { sessions.park(key.clone(), crate::live_ws::Parked::new(parked.session, chain.clone(), parked.transcribe)); }
                    return (Ok(result), emitted);
                }
                let (gen_done, transcribe) = (out.dec.generation_complete(), parked.transcribe);
                parked.session.close();
                // Output already reached the caller: replaying the step would send it twice, so the failure stands, exactly
                // as it does for a one-shot step that dies mid-stream.
                if emitted {
                    match out.err {
                        None => return (Ok(out.dec.finish(sink)), true),
                        Some(e) => {
                            let e = self.live_fail(e, out.model_err, transcribe, gen_done);
                            return (Err(e), true);
                        }
                    }
                }
                // Nothing reached the caller: the socket the reply was holding is gone, refused the answer, or answered
                // nothing at all. The reply must still finish, so the step runs again on a fresh socket with the whole
                // history - the path below, which is the one that shipped.
                log::info!("gemini live: parked session did not carry the step ({}); reconnecting with the full history", out.err.map(|e| format!("{e:?}")).unwrap_or_else(|| "no frames".into()));
            }
        }
        let mut fell_back = false;
        loop {
            let transcribe = crate::live::is_transcribe(&frames["setup"]);
            let (setup, content) = (frames["setup"].clone(), frames["clientContent"].clone());
            let setup_s = serde_json::json!({"setup": setup}).to_string();
            let content_s = serde_json::json!({"clientContent": content}).to_string();
            let req = LiveRequest { url: &url, headers: &headers, setup: &setup_s, content: &content_s };
            let out = self.live_step(cancel, sink, Step::Fresh(&req, persistent), None, transcribe);
            let emitted = out.dec.emitted();
            let (setup_done, gen_done, no_reuse) = (out.dec.setup_done(), out.dec.generation_complete(), out.dec.no_reuse());
            let d = out.dec;
            match out.err {
                None => {
                    let result = d.finish(sink);
                    // A step that ends in a tool call keeps its socket for the rest of the reply.
                    match (persistent && !no_reuse && result.stop_reason == StopReason::ToolUse, &reply, &self.sessions, out.kept) {
                        (true, Some((key, chain)), Some(sessions), Some(kept)) => sessions.park(key.clone(), crate::live_ws::Parked::new(kept, chain.clone(), transcribe)),
                        (_, _, _, Some(mut kept)) => kept.close(),
                        _ => {}
                    }
                    return (Ok(result), emitted);
                }
                Some(RunError::Model(e)) => return (Err(out.model_err.unwrap_or(e)), emitted),
                Some(RunError::Live(LiveError::Cancelled)) => return (Err(ModelError::Cancelled), emitted),
                Some(RunError::Live(LiveError::Http { status, body })) => return (Err(crate::retry::classify_http(status, &body, None)), emitted),
                Some(RunError::Live(LiveError::Io(m))) => return (Err(ModelError::Network(m)), emitted),
                Some(RunError::Live(LiveError::NoSessions)) => return (Err(ModelError::Config("the Live transport cannot keep a session open".into())), emitted),
                Some(RunError::Live(LiveError::Closed { code, reason })) => {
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
                    // Closed before the server acknowledged the setup: the frame itself was refused, so the retry loop
                    // must not spend the whole budget re-sending it.
                    if !setup_done { self.live_pre_setup_close.store(true, std::sync::atomic::Ordering::Relaxed); }
                    return (Err(crate::live::close_error(code, &reason, transcribe)), emitted);
                }
            }
        }
    }

    /// Map a failed Live step to a model error.
    fn live_fail(&self, err: crate::live_ws::RunError, model_err: Option<ModelError>, transcribe: bool, gen_done: bool) -> ModelError {
        use crate::live_ws::{LiveError, RunError};
        match err {
            RunError::Model(e) => model_err.unwrap_or(e),
            RunError::Live(LiveError::Cancelled) => ModelError::Cancelled,
            RunError::Live(LiveError::Http { status, body }) => crate::retry::classify_http(status, &body, None),
            RunError::Live(LiveError::Io(m)) => ModelError::Network(m),
            RunError::Live(LiveError::NoSessions) => ModelError::Config("the Live transport cannot keep a session open".into()),
            RunError::Live(LiveError::Closed { code, reason }) => {
                if gen_done && matches!(code, 1000 | 1005 | 1006) { return ModelError::Stream("Gemini Live: closed after the step finished".into()); }
                crate::live::close_error(code, &reason, transcribe)
            }
        }
    }

    /// One step on the Live transport: a fresh socket (`Step::Fresh`) or the reply's parked one (`Step::Resume`). Records
    /// ttfb from the moment the step's first frame goes out, which for a resumed step is the `toolResponse`.
    fn live_step(&self, cancel: &CancelToken, sink: &mut dyn FnMut(StreamEvent), step: crate::live_ws::Step<'_>, sess: Option<&mut (dyn crate::live_ws::LiveSession + Send)>, transcribe: bool) -> LiveStep {
        use crate::live_ws::{LiveError, RunError};
        let dec = std::cell::RefCell::new(crate::live::LiveDecoder::new(transcribe));
        let sent = std::time::Instant::now();
        let mut ttfb: Option<u64> = None;
        let mut model_err: Option<ModelError> = None;
        let r = {
            // RefCell: the transport calls the frame callback and the quiet-read tick through two closures.
            let mut on_frame = |frame: &str| {
                if ttfb.is_none() { ttfb = Some(sent.elapsed().as_millis() as u64); }
                match dec.borrow_mut().feed(frame, sink) { Ok(d) => Ok(d), Err(e) => { model_err = Some(e.clone()); Err(e) } }
            };
            let mut on_tick = || dec.borrow_mut().tick();
            match step {
                crate::live_ws::Step::Fresh(req, true) => self.live.run_keep(req, cancel, &mut on_frame, &mut on_tick).map(Some),
                crate::live_ws::Step::Fresh(req, false) => self.live.run(req, cancel, &mut on_frame, &mut on_tick).map(|()| None),
                crate::live_ws::Step::Resume(frame) => match sess {
                    Some(s) => self.live.resume(s, frame, cancel, &mut on_frame, &mut on_tick).map(|()| None),
                    None => Err(RunError::Live(LiveError::NoSessions)),
                },
            }
        };
        self.last.lock().unwrap_or_else(|e| e.into_inner()).ttfb_ms = ttfb.unwrap_or(0);
        match r {
            Ok(kept) => LiveStep { dec: dec.into_inner(), err: None, model_err, kept },
            Err(e) => LiveStep { dec: dec.into_inner(), err: Some(e), model_err, kept: None },
        }
    }

    /// Put back the thinking and text a cut stream already showed, in front of the continuation
    /// that finished it, so the turn result is the whole answer once.
    fn prepend_resumed(t: TurnResult, resume: Option<&(String, String)>) -> TurnResult {
        let Some((thinking, text)) = resume else { return t };
        if thinking.is_empty() && text.is_empty() { return t; }
        let mut t = t;
        let put = |content: &mut Vec<Value>, ty: &str, field: &str, prefix: &str, after: usize| {
            if prefix.is_empty() { return; }
            let at = content.iter().position(|b| b["type"] == ty);
            match at {
                Some(i) => {
                    let rest = content[i][field].as_str().unwrap_or("").to_string();
                    content[i][field] = serde_json::json!(format!("{prefix}{rest}"));
                }
                None => content.insert(after.min(content.len()), serde_json::json!({"type": ty, field: prefix})),
            }
        };
        put(&mut t.content, "thinking", "thinking", thinking, 0);
        let after_thinking = t.content.iter().take_while(|b| b["type"] == "thinking").count();
        put(&mut t.content, "text", "text", text, after_thinking);
        t
    }

    /// One logical request with its retry/strip/renewal handling. Returns the turn result plus how
    /// the stream ended, so `stream_turn` can continue a length-truncated tool call.
    fn stream_once(&self, mut body: Vec<u8>, cancel: &CancelToken, sink: &mut dyn FnMut(StreamEvent), seed: Option<&TruncatedCall>) -> (Result<TurnResult, ModelError>, Tail) {
        let mut attempt = 0u32;
        let mut refreshed = false;
        let mut strips = 0u32;
        let mut moved = false;
        let mut waited = std::time::Duration::ZERO;
        let started = std::time::Instant::now();
        // What a cut stream already showed, kept across attempts so the retry continues the answer
        // instead of starting it over: (thinking, text) as it reached the sink.
        let mut resume: Option<(String, String)> = None;
        *self.last.lock().unwrap_or_else(|e| e.into_inner()) = crate::timing::Timings { connect_ms: self.connect_ms, ..Default::default() };
        self.live_pre_setup_close.store(false, std::sync::atomic::Ordering::Relaxed);
        loop {
            attempt += 1;
            // What THIS attempt was handed: only a resumed attempt needs its prefix put back in
            // front of the result. The prefix the attempt itself produced is already in it.
            let carried = resume.clone();
            let (r, emitted, tail, next) = self.attempt(&body, cancel, sink, seed, carried.as_ref().map(|(th, tx)| (th.as_str(), tx.as_str())));
            // A cut stream that showed only thinking and text can be continued, so keep what it
            // showed. One that already announced a tool call cannot (a replay could run it twice),
            // and an attempt that showed nothing keeps the prefix it was handed.
            resume = match next { Some(p) => Some(p), None if emitted => None, None => resume };
            { let mut l = self.last.lock().unwrap_or_else(|e| e.into_inner()); l.attempts = attempt; l.total_ms = started.elapsed().as_millis() as u64; }
            let e = match r { Ok(t) => return (Ok(Self::prepend_resumed(t, carried.as_ref())), tail), Err(e) => e };
            if matches!(e, ModelError::Cancelled) { return (Err(e), Tail::Clean); }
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
                            sink(StreamEvent::Retrying { attempt, delay: std::time::Duration::ZERO, reason: format!("removed a parameter the server refused: {message}"), status: Some(*status), retry_after: None, max_attempts: self.retry.max_attempts });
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
                    Renewal::Refused | Renewal::None => return (Err(e), Tail::Clean),
                    Renewal::Unreachable => {
                        return (Err(ModelError::RenewalUnreachable { message: format!("the provider refused the request ({e}) and the sign-in could not be renewed") }), Tail::Clean)
                    }
                }
            }
            // A close before `setupComplete` is a refused setup, not a mid-session fault: it gets a short budget and
            // then the close code and reason go up. Anything else keeps the configured budget.
            let max_attempts = if self.live_pre_setup_close.load(std::sync::atomic::Ordering::Relaxed) {
                self.retry.max_attempts.min(PRE_SETUP_CLOSE_ATTEMPTS)
            } else {
                self.retry.max_attempts
            };
            // `emitted` alone no longer ends the turn: a transport drop after the first token is
            // exactly what the retry budget is for, and the retry continues the answer rather than
            // restarting it. It still ends the turn when nothing can be continued (a tool call was
            // announced) - see `resume` above.
            if (emitted && resume.is_none()) || !e.is_retryable() || quota_wall(&e) || attempt >= max_attempts { return (Err(e), Tail::Clean); }
            let delay = self.retry.delay(attempt, &e, rand01());
            if waited + delay > self.retry.max_total_delay { return (Err(e), Tail::Clean); }
            waited += delay;
            sink(StreamEvent::Retrying { attempt, delay, reason: e.to_string(), status: e.http_status(), retry_after: e.retry_after(), max_attempts });
            if !self.sleeper.sleep(delay, cancel) { return (Err(ModelError::Cancelled), Tail::Clean); }
        }
    }

    fn attempt(&self, body: &[u8], cancel: &CancelToken, sink: &mut dyn FnMut(StreamEvent), seed: Option<&TruncatedCall>, resume: Option<(&str, &str)>) -> (Result<TurnResult, ModelError>, bool, Tail, Option<(String, String)>) {
        if self.endpoint.api_type == ApiType::GoogleLive { let (r, e) = self.attempt_live(body, cancel, sink); return (r, e, Tail::Clean, None); }
        let mut headers = match self.headers() { Ok(h) => h, Err(e) => return (Err(e), false, Tail::Clean, None) };
        let gz;
        let body: &[u8] = match self.gzip_min.filter(|m| body.len() >= *m).and_then(|_| gzip(body)) {
            Some(z) => { headers.push(("content-encoding".into(), "gzip".into())); gz = z; &gz }
            None => body,
        };
        let url = self.url();
        let mut dec: Box<dyn Decoder> = match (self.endpoint.api_type, seed) {
            (ApiType::OpenAiChat, Some(s)) => Box::new(ChatDecoder::with_seed(&s.id, &s.name, &s.partial_args)),
            _ => self.decoder(),
        };
        // A retry of a cut stream: the answer restarts, so the part already shown is matched
        // against it and only what follows reaches the sink.
        if let Some((th, tx)) = resume { dec.seed_resume(th, tx); }
        let mut sse = SseParser::new();
        let mut err: Option<ModelError> = None;
        let mut complete = false;
        let sent = std::time::Instant::now();
        // The last moment a byte arrived. A read that outlives the transport's timeout is the only stall
        // this client can see, and the clock is the only way to tell it from any other IO error.
        let mut last_chunk_at = sent;
        let mut ttfb: Option<u64> = None;
        // First bytes of the body and the count of SSE events, kept only to tell "200 with a JSON body" apart from a
        // stream that started and then died - the two need different answers (see wrong_shape).
        let mut events = 0usize;
        let mut head: Vec<u8> = Vec::new();
        let res = self.transport.post_stream(&HttpRequest { url: &url, headers: &headers, body }, &mut |chunk| {
            last_chunk_at = std::time::Instant::now();
            if ttfb.is_none() { ttfb = Some(sent.elapsed().as_millis() as u64); }
            if head.len() < 4096 { let n = (4096 - head.len()).min(chunk.len()); head.extend_from_slice(&chunk[..n]); }
            if cancel.is_cancelled() { err = Some(ModelError::Cancelled); return false; }
            for ev in sse.feed(chunk) {
                events += 1;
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
        let resume_next = dec.resume_prefix();
        if let Some(e) = err { return (Err(e), emitted, Tail::Clean, resume_next); }
        match res {
            Err(TransportError::Status { status, retry_after, body }) => {
                if let Some(g) = crate::gate::classify(status, &body) {
                    let detail = format!("{status} {}", extract_message(&body));
                    return (Err(ModelError::Gate { code: g.code().into(), message: crate::gate::tag(g, &detail) }), false, Tail::Clean, None);
                }
                return (Err(classify_http(status, &body, retry_after)), false, Tail::Clean, None);
            }
            Err(TransportError::Io(m)) => {
                // The transport gave up a read. When it can state the timeout it was running under and the
                // silence is at least that long, this was a stall and the caller gets to say so; when it
                // cannot state one nothing is reported, because an idle time with no threshold to compare it
                // to is not a finding. Either way the failure below is the same failure as before.
                if let Some(timeout_ms) = self.transport.read_timeout_ms(&url) {
                    let idle_ms = last_chunk_at.elapsed().as_millis() as u64;
                    if idle_ms >= timeout_ms { sink(StreamEvent::Stalled { idle_ms, timeout_ms }); }
                }
                return (Err(ModelError::Network(m)), emitted, Tail::Clean, resume_next);
            }
            Ok(()) => {}
        }
        if cancel.is_cancelled() { return (Err(ModelError::Cancelled), emitted, Tail::Clean, resume_next); }
        // A 200 that never produced a single event and whose body is a JSON object: the endpoint did not stream. That is
        // the server's answer, not a flake - the same request returns the same body - so it must fail once, saying what
        // came back, instead of burning every retry and then reporting "stream ended without a terminal event".
        if events == 0 && !complete {
            if let Some(message) = wrong_shape(&head) {
                return (Err(ModelError::BadRequest { status: 200, message }), emitted, Tail::Clean, resume_next);
            }
        }
        for ev in sse.finish() {
            if complete { break; }
            if let Err(e) = dec.feed(&ev, sink) { return (Err(e), dec.emitted(), Tail::Clean, resume_next); }
        }
        // A retry that answered from a different beginning cannot be continued: the two halves
        // would not be one answer. Fail it here, before the assembler is taken, rather than glue
        // them together.
        if dec.resume_mismatch() {
            return (Err(ModelError::Stream("the retry answered with a different beginning, so the cut answer cannot be continued".into())), dec.emitted(), Tail::Clean, None);
        }
        let out = dec.finish(sink);
        let emitted = dec.emitted();
        let tail = if dec.continuation_mismatch() {
            Tail::Mismatch
        } else if matches!(&out, Ok(t) if t.stop_reason == StopReason::MaxTokens) {
            match dec.truncated_tool() {
                Some((id, name, partial_args)) => Tail::Truncated(TruncatedCall { id, name, partial_args }),
                None => Tail::Clean,
            }
        } else {
            Tail::Clean
        };
        (out, emitted, tail, resume_next)
    }
}

/// A 200 whose body is a JSON object rather than an event stream. Returns the message for the error, naming what came
/// back, or None when the body is not JSON (then it is a genuinely broken stream and the decoder's error is the right one).
fn wrong_shape(raw: &[u8]) -> Option<String> {
    let start = raw.iter().position(|b| !b.is_ascii_whitespace())?;
    if raw[start] != b'{' { return None; }
    let v: Option<Value> = serde_json::from_slice(&raw[start..]).ok();
    let what = match &v {
        Some(v) if v["error"].is_object() || v["error"].is_string() => {
            let m = v["error"]["message"].as_str().or_else(|| v["error"].as_str()).unwrap_or("");
            if m.is_empty() { "an error object".to_string() } else { format!("an error object: {m}") }
        }
        Some(v) if v["choices"].is_array() => "a non-streaming chat completion (choices[].message)".to_string(),
        Some(v) if v["candidates"].is_array() => "a non-streaming Google response (candidates[])".to_string(),
        Some(v) if v["content"].is_array() => "a non-streaming Anthropic message (content[])".to_string(),
        Some(v) => match v.as_object() {
            Some(o) => format!("a JSON object with keys: {}", o.keys().cloned().collect::<Vec<_>>().join(", ")),
            None => "a JSON body".to_string(),
        },
        None => "a JSON object".to_string(),
    };
    Some(format!(
        "the endpoint answered 200 with {what} instead of an event stream (the request asked for stream: true); \
         this client does not replay a non-streamed answer, so nothing was read from it"
    ))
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

/// A tool call the output cap cut mid-argument: identity plus the partial arguments streamed so
/// far. The continuation request carries them verbatim and the seeded decoder appends the rest.
pub(crate) struct TruncatedCall {
    id: String,
    name: String,
    partial_args: String,
}

/// How a streamed attempt ended, for the continuation loop in `stream_turn`.
pub(crate) enum Tail {
    /// Nothing to continue (includes every error path).
    Clean,
    /// stop = max_tokens with a tool call still open.
    Truncated(TruncatedCall),
    /// A seeded continuation answered with a different or additional tool call.
    Mismatch,
}

/// The continuation request for a length-truncated chat call: the same body plus the partial call
/// as the trailing assistant message, arguments verbatim (they are a raw JSON prefix, not a value).
fn continue_chat_body(body: &[u8], tc: &TruncatedCall) -> Option<Vec<u8>> {
    let mut v: Value = serde_json::from_slice(body).ok()?;
    v["messages"].as_array_mut()?.push(serde_json::json!({"role": "assistant", "content": null, "tool_calls": [{"id": tc.id, "type": "function", "function": {"name": tc.name, "arguments": tc.partial_args}}]}));
    serde_json::to_vec(&v).ok()
}

/// Content blocks after a continuation: the truncated call's error block leaves, the
/// continuation's blocks (its completed call first) arrive.
fn merge_continued(first: &mut Vec<Value>, second: Vec<Value>) {
    first.retain(|b| !(b["type"] == "tool_use" && b["input"].get(crate::decode::ARGS_ERROR_KEY).is_some()));
    first.extend(second);
}

/// Turn an unfinishable call into a ToolCallDone the engine routes back to the model as an error
/// tool result (engine.rs's `_arguments_error` arm). Every variant names what actually happened;
/// none of them asks the model to re-send the same call blind.
fn fail_call(sink: &mut dyn FnMut(StreamEvent), id: &str, name: &str, raw_args: &str, msg: String) {
    sink(StreamEvent::ToolCallDone { id: id.into(), name: name.into(), input: serde_json::json!({crate::decode::ARGS_ERROR_KEY: msg, "_raw_arguments": raw_args}) });
}

impl ModelProvider for HttpModelClient {
    fn stream_turn(&self, req: &TurnRequest, cancel: &CancelToken, sink: &mut dyn FnMut(StreamEvent)) -> Result<TurnResult, ModelError> {
        let body = serde_json::to_vec(&self.build_body(req)?).map_err(|e| ModelError::Config(e.to_string()))?;
        let (r, tail) = self.stream_once(body, cancel, sink, None);
        let mut t = r?;
        let Tail::Truncated(tc) = tail else { return Ok(t) };
        // The output cap cut a tool call mid-argument. The cap is shared by reasoning, visible text
        // and arguments, so a reasoning-heavy turn can leave almost nothing for the call and the
        // cut lands at an arbitrary column of the JSON - no argument-buffer limit can fix that, the
        // call has to be CONTINUED. Exactly one continuation, never a loop: a second truncation
        // means the content is too big for the budget, not that we need another turn.
        const MAX_ARG_CONTINUATIONS: u32 = 1;
        if self.endpoint.api_type != ApiType::OpenAiChat {
            fail_call(sink, &tc.id, &tc.name, &tc.partial_args, format!("the model stopped mid-call at the per-request output cap of {} tokens and this provider transport cannot continue an interrupted tool call. The call was not executed - split the content into smaller calls and re-issue it.", req.max_output_tokens));
            t.stop_reason = StopReason::ToolUse;
            return Ok(t);
        }
        let Some(cont_body) = continue_chat_body(&serde_json::to_vec(&self.build_body(req)?).map_err(|e| ModelError::Config(e.to_string()))?, &tc) else {
            fail_call(sink, &tc.id, &tc.name, &tc.partial_args, "the continuation request could not be built; the call was not executed - re-issue it.".into());
            t.stop_reason = StopReason::ToolUse;
            return Ok(t);
        };
        let continuations = 1u32; // this is the one continuation MAX_ARG_CONTINUATIONS allows
        let _ = continuations;
        let (r2, tail2) = self.stream_once(cont_body, cancel, sink, Some(&tc));
        let t2 = match r2 {
            Ok(t2) => t2,
            Err(e) => {
                fail_call(sink, &tc.id, &tc.name, &tc.partial_args, format!("the provider rejected the continuation request needed to finish this tool call ({e}). This is a provider limitation, not a size limit. The call was not executed - re-issue it, or split the content into smaller calls."));
                t.stop_reason = StopReason::ToolUse;
                return Ok(t);
            }
        };
        t.usage.add_assign(&t2.usage);
        match tail2 {
            Tail::Clean => {
                merge_continued(&mut t.content, t2.content);
                t.stop_reason = t2.stop_reason;
            }
            Tail::Truncated(tc2) => {
                debug_assert_eq!(continuations, MAX_ARG_CONTINUATIONS);
                let c = req.max_output_tokens;
                fail_call(sink, &tc2.id, &tc2.name, &tc2.partial_args, format!("tool arguments are still incomplete after one continuation: the call needs more than {} tokens of output with a per-request cap of {}. The content is too large for a single call - split it into smaller pieces and make several calls. Re-sending the same call unchanged will fail the same way.", c.saturating_mul(2), c));
                t.stop_reason = StopReason::ToolUse;
            }
            Tail::Mismatch => {
                fail_call(sink, &tc.id, &tc.name, &tc.partial_args, "the provider did not continue the interrupted tool call (it answered with something other than the rest of the arguments). This is a provider limitation, not a size limit. The call was not executed - re-issue it with smaller content.".into());
                t.stop_reason = StopReason::ToolUse;
            }
        }
        Ok(t)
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

#[cfg(test)]
mod thinking_strip_tests {
    use super::*;
    use crate::auth::StaticKey;
    use serde_json::json;

    fn client() -> HttpModelClient {
        let ep = ModelEndpoint { api_type: ApiType::AnthropicMessages, base_url: "https://api.z.ai/api/anthropic".into(), model_id: "GLM-5.3".into(), headers: vec![] };
        HttpModelClient::new(ep, Arc::new(StaticKey("sk".into())), Arc::new(UreqTransport::new()), &ModelRules::builtin()).unwrap()
    }

    fn req(level: &str) -> TurnRequest {
        let mut r = TurnRequest::new("sys", vec![
            json!({"role":"user","content":"فكر"}),
            json!({"role":"assistant","content":[{"type":"thinking","thinking":"أفكر","signature":"sig1"},{"type":"text","text":"مرحبا"}]}),
            json!({"role":"user","content":"كمل"}),
        ]);
        r.reasoning_level = level.into();
        r.max_output_tokens = 2048;
        r
    }

    // The ordering is the whole point: the option maps write `thinking`, and the strip has to run after them. Inside
    // the protocol builder it would have seen no `thinking` on every request and dropped every signature.
    #[test]
    fn the_level_written_by_the_maps_decides_whether_the_signed_block_travels() {
        let c = client();
        let high = c.build_body(&req("high")).unwrap();
        assert!(high["thinking"].is_object(), "the maps enabled thinking: {high}");
        assert!(high["messages"].to_string().contains("sig1"), "so the signed block travels: {high}");
        // No level at all: the maps write nothing, so the request does not declare thinking and the block must not travel.
        let off = c.build_body(&req("")).unwrap();
        assert!(off.get("thinking").is_none(), "the maps wrote no thinking at this level: {off}");
        assert!(!off["messages"].to_string().contains("sig1"), "and the signed block does not travel without it: {off}");
        assert!(off["messages"].to_string().contains("مرحبا"), "the visible text stays: {off}");
    }
}
