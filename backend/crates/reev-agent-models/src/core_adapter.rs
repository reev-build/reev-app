//! Adapter: `reev_agent_core::traits::ModelClient` backed by this crate. Resolves `ModelRequest.model` through the
//! provider directory, converts core messages to wire messages, streams, maps events/errors back.
use crate::auth::{self, TokenSource};
use crate::client::HttpModelClient;
use crate::directory::ProviderDirectory;
use crate::retry::RetryPolicy;
use crate::transport::HttpTransport;
use crate::types as t;
use reev_agent_core::traits as c;
use reev_agent_core::types::{Cancel, Message, Part, Role, ToolSpec};
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use std::sync::Arc;

pub struct CoreModelClient {
    pub directory: Arc<ProviderDirectory>,
    pub oauth: Option<Arc<dyn TokenSource>>,
    pub transport: Arc<dyn HttpTransport>,
    pub retry: RetryPolicy,
    /// Upper bound for a single reply when the model declares no cap.
    pub default_max_output: u64,
    pub max_tokens: Arc<crate::max_tokens::MaxTokensAdvisor>,
    pub cache_policy: std::sync::Mutex<crate::cache_policy::CachePolicy>,
    /// Demo repo root for the built-in `mock` provider (absolute path).
    /// Called before every retry backoff: (attempt, delay, reason). The host shows it as an early provider error.
    #[allow(clippy::type_complexity)] // retry listener callback
    /// Gzip request bodies of at least this many bytes (opt-in, gateways that accept it).
    pub gzip_min: std::sync::Mutex<Option<usize>>,
    pub mock_root: std::sync::Mutex<String>,
    /// Once-per-host TCP connect probe; its result is charged to the first request to that host.
    pub connect_probe: crate::timing::ConnectProbe,
    /// Timings of the last real (non-mock) call, for the request recorder.
    pub last_timings: std::sync::Mutex<crate::timing::Timings>,
    /// Tool-call schema health per provider+model (instrumentation only; RPC `provider.schemaStats`).
    pub schema_stats: Arc<crate::schema_stats::SchemaStats>,
    /// Probe connect time once per host (adds one TCP connect to the first request of a host). Off by default.
    pub probe_enabled: std::sync::atomic::AtomicBool,
    /// Host resolver for attachment refs beyond `data:` URIs and absolute paths (e.g. `artifact://`).
    pub media_resolver: std::sync::Mutex<Option<Arc<dyn crate::media::MediaResolver>>>,
    /// Host hook fired on 401/403: (request base_url, authorization header used). d47: routes to oauth logout_if_current_credential_request.
    pub unauthorized_hook: std::sync::Mutex<Option<Arc<dyn Fn(&str, Option<&str>) + Send + Sync>>>,
    /// Gemini Live: sockets parked between the steps of one reply, so a reply holds one WebSocket instead of one per
    /// tool call. Shared by every client this adapter builds, keyed per engine session.
    pub live_sessions: Arc<crate::live_ws::LiveSessions>,
    /// Effective read timeout (ms) recorded when the current request resolved its endpoint; 0 = the
    /// transport cannot state one. Read back by `stream_timeout_ms` so the engine can report the number
    /// that was in force rather than a configured default.
    /// Private on purpose: the stored zero means "the transport cannot state one", and the only reader
    /// allowed to see that encoding is `stream_timeout_ms`, which turns it into `None`.
    stream_timeout_ms_at: std::sync::atomic::AtomicU64,
}
impl CoreModelClient {
    pub fn new(directory: Arc<ProviderDirectory>, oauth: Option<Arc<dyn TokenSource>>, transport: Arc<dyn HttpTransport>) -> Self {
        Self { directory, oauth, transport, retry: RetryPolicy::default(), default_max_output: 32_000, cache_policy: std::sync::Mutex::new(crate::cache_policy::CachePolicy::standard()), gzip_min: Default::default(), mock_root: std::sync::Mutex::new(std::env::var("REEV_DEMO_ROOT").unwrap_or_else(|_| "/data/local/tmp/reev-demo".into())), connect_probe: Default::default(), last_timings: Default::default(), schema_stats: Default::default(), max_tokens: Default::default(), probe_enabled: Default::default(), media_resolver: Default::default(), unauthorized_hook: Default::default(), live_sessions: Default::default(), stream_timeout_ms_at: Default::default() }
    }
    #[cfg(feature = "net")]
    pub fn with_defaults(directory: Arc<ProviderDirectory>, oauth: Option<Arc<dyn TokenSource>>) -> Self {
        Self::new(directory, oauth, Arc::new(crate::transport::UreqTransport::new()))
    }
}

/// Core history -> Anthropic-shaped messages. Reasoning is replayed only in the provider's own form, and the
/// signature is what makes it the provider's own: a signed block goes back byte for byte, and a provider that
/// signs nothing has given us nothing to replay, so an unsigned block is dropped rather than replayed as text.
/// Consecutive tool-result messages are merged into one user turn.
pub fn to_wire_messages(msgs: &[Message]) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for m in msgs {
        let mut blocks: Vec<Value> = vec![];
        for p in &m.parts {
            match p {
                Part::Text { text } => if !text.is_empty() { blocks.push(json!({"type":"text","text":text})) },
                // Reasoning is replayed only in the provider's own form, and the signature is what makes it the
                // provider's own: a signed block goes back byte for byte, and a provider that signs nothing has given
                // us nothing to replay, so an unsigned block stays dropped rather than being replayed as assistant
                // text - which the model would read as something it said out loud, and the user would see as thinking
                // that was never shown to them. Anthropic's rejection of an unsigned thinking block is one example of
                // that rule, not the rule itself.
                Part::Reasoning { text, signature: Some(sig) } if !text.is_empty() => blocks.push(json!({"type":"thinking","thinking":text,"signature":sig})),
                Part::Reasoning { .. } => {}
                // tool images: the matching tool_result becomes [image blocks..., text] (images first, like formatModelContent);
                // media_parts::project_wire then keeps them native or textifies them per the model's capabilities
                Part::ToolMedia { id, images } => {
                    if images.is_empty() { continue; }
                    if let Some(b) = blocks.iter_mut().rev().find(|b| b["type"] == "tool_result" && b["tool_use_id"] == id.as_str()) {
                        let text = b["content"].as_str().unwrap_or("").to_string();
                        let mut c: Vec<Value> = images.iter().map(|i| crate::media_parts::image_wire(&i.media_type, &i.base64)).collect();
                        if !text.is_empty() { c.push(json!({"type":"text","text":text})); }
                        b["content"] = json!(c);
                    }
                }
                Part::ToolCall { id, name, input } => blocks.push(json!({"type":"tool_use","id":id,"name":name,"input":input})),
                Part::ToolResult { id, output, is_error, .. } => {
                    let mut b = json!({"type":"tool_result","tool_use_id":id,"content":output});
                    if *is_error { b["is_error"] = json!(true); }
                    blocks.push(b);
                }
            }
        }
        if blocks.is_empty() { continue; }
        let has_result = blocks.iter().any(|b| b["type"] == "tool_result");
        let role = if m.role == Role::Assistant { "assistant" } else { "user" };
        if let Some(last) = out.last_mut() {
            let last_results = last["content"].as_array().is_some_and(|a| a.iter().all(|b| b["type"] == "tool_result"));
            if role == "user" && last["role"] == "user" && last_results && (has_result || m.role == Role::Tool) {
                last["content"].as_array_mut().unwrap().extend(blocks);
                continue;
            }
        }
        out.push(json!({"role": role, "content": blocks}));
    }
    out
}

/// For tool-less requests (compaction summarizer): providers reject tool_use/tool_result blocks without tool
/// definitions, so render them as plain text.
pub fn flatten_tool_blocks(msgs: Vec<Value>) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for mut m in msgs {
        let role = m["role"].clone();
        let blocks: Vec<Value> = m["content"].as_array().cloned().unwrap_or_default().into_iter().map(|b| match b["type"].as_str() {
            Some("tool_use") => json!({"type":"text","text":format!("[tool call {}: {}]", b["name"].as_str().unwrap_or(""), b["input"])}),
            Some("tool_result") => json!({"type":"text","text":format!("[tool result{}: {}]", if b["is_error"] == true { " (error)" } else { "" }, b["content"].as_str().unwrap_or(""))}),
            _ => b,
        }).collect();
        if let Some(last) = out.last_mut().filter(|l| l["role"] == role) {
            last["content"].as_array_mut().unwrap().extend(blocks);
        } else {
            m["content"] = json!(blocks);
            out.push(m);
        }
    }
    out
}

/// The effective reasoning level for a turn: the per-request override, else the saved selection's. Mirrors the
/// reference's `validateModelSelectionOptions` codes so the UI can react (`reasoning-level-missing` /
/// `reasoning-level-not-supported`).
///
/// `None` means "this model has no level to send" and no adapter may write an effort field for it. A model
/// that declares no levels used to get the invented literal `enabled`, which the openai-responses catch-all
/// rule wrote straight through as `reasoning.effort: "enabled"`, a value that API does not accept.
fn resolve_reasoning_level(model_id: &str, levels: &[String], requested: Option<String>) -> Result<Option<String>, t::ModelError> {
    if levels.is_empty() { return Ok(requested); }
    match requested {
        None => Err(t::ModelError::InvalidOption { code: "reasoning-level-missing", message: format!("{model_id} requires a reasoning level (allowed: {}); pick one in the model settings", levels.join(", ")) }),
        Some(l) if levels.contains(&l) => Ok(Some(l)),
        Some(l) => Err(t::ModelError::InvalidOption { code: "reasoning-level-not-supported", message: format!("reasoning level {l:?} is not supported by {model_id} (allowed: {})", levels.join(", ")) }),
    }
}

/// The level this request uses: the selection the send carried wins, the session's stored level is only the
/// fallback. Reference parity: the reference has one source, `selection.options.reasoningLevel`, so a stored
/// level can never outrank an explicit pick (the device symptom was an effort that never moved).
fn pick_level(selection: Option<&String>, stored: Option<&String>) -> Option<String> {
    selection.or(stored).cloned()
}

fn tools_to_wire(tools: &[ToolSpec]) -> Vec<Value> {
    crate::shape::stable_tools(tools).iter().map(|s| json!({"name":s.name,"description":s.description,"input_schema":s.input_schema})).collect()
}

fn map_err(e: t::ModelError) -> c::ModelError {
    let mut message = e.to_string();
    // The core error has no retry-after field: carry the provider's wait in the text so the breaker and the UI can read it.
    if let Some(ra) = e.retry_after() { message += &format!(" (retry after {}s)", ra.as_secs_f64().ceil() as u64); }
    c::ModelError { kind: e.code().into(), retryable: e.is_retryable(), message }
}

impl CoreModelClient {
    /// Model catalog for `settings.model.available` (see `ProviderDirectory::catalog`).
    pub fn catalog(&self) -> Vec<Value> { self.directory.catalog(&self.directory.rules()) }
    /// Selection-time entitlement check for the engine's model_gate: same fail-closed rule the
    /// request path uses (account providers must be connected + entitled).
    pub fn check_model_allowed(&self, model: Option<&str>, selection: Option<&serde_json::Value>) -> Result<(), String> {
        let r = match selection {
            Some(sel) => self.directory.find_selection(sel),
            None => self.directory.find(model),
        };
        r.map(|_| ()).map_err(|e| e.to_string())
    }
    /// Context window (tokens) of the model a request would use; feed it to `EngineConfig.context_window`.
    pub fn context_window(&self, model: Option<&str>, selection: Option<&Value>) -> Option<u64> {
        Some(self.model_info(model, selection).ok()?.context_window)
    }
    pub fn model_info(&self, model: Option<&str>, selection: Option<&Value>) -> Result<t::ModelInfo, t::ModelError> {
        let found = match selection.filter(|v| v.is_object()) { Some(s) => self.directory.find_selection(s), None => self.directory.find(model) }?;
        let (ep, _) = auth::from_provider_rule(&found.rule, &found.model_id, self.oauth.clone())?;
        Ok(self.directory.rules().resolve(&ep.model_id, ep.api_type, &ep.base_url)?.info)
    }
}

impl c::ModelClient for CoreModelClient {
    fn last_call_timings(&self) -> Option<(u64, u64)> { let t = self.last_timings(); Some((t.connect_ms, t.ttfb_ms)) }
    fn context_window(&self, model: Option<&str>, selection: Option<&Value>) -> Option<u64> { CoreModelClient::context_window(self, model, selection) }
    fn output_limit(&self, model: Option<&str>, selection: Option<&Value>) -> Option<u64> { self.model_info(model, selection).ok()?.max_output_tokens }
    fn stream(&self, req: &c::ModelRequest, cancel: &Cancel, emit: &mut dyn FnMut(c::ModelEvent)) -> Result<c::StopReason, c::ModelError> {
        self.stream_limited(req, cancel, emit, None)
    }
    fn stream_timeout_ms(&self) -> Option<u64> {
        match self.stream_timeout_ms_at.load(Ordering::Relaxed) { 0 => None, n => Some(n) }
    }
}
/// The prompt-cache key: the session, not the prefix.
///
/// It used to be the first message's id. That is stable only until something rewrites early history, and
/// compaction does exactly that - so the key changed at the moment a conversation got long enough for the
/// cache to matter, and every turn after the compaction paid full price for a prompt that was almost the
/// same one it had just sent. A session id survives any rewrite of the prefix, and still differs between
/// sessions, which is what `prompt_cache_key` is for (cache_policy.rs routes on it).
pub fn cache_key(session_id: &str) -> Option<String> {
    if session_id.is_empty() { None } else { Some(session_id.to_string()) }
}

fn lock_policy(m: &std::sync::Mutex<crate::cache_policy::CachePolicy>) -> crate::cache_policy::CachePolicy { m.lock().unwrap_or_else(|e| e.into_inner()).clone() }

impl CoreModelClient {
    /// Enable the once-per-host connect probe (`Timings::connect_ms`).
    pub fn set_connect_probe(&self, on: bool) { self.probe_enabled.store(on, Ordering::SeqCst); }
    /// Timings of the last real call (ttfb of the winning attempt, connect cost if this was the first request to its host).
    pub fn last_timings(&self) -> crate::timing::Timings { *self.last_timings.lock().unwrap_or_else(|e| e.into_inner()) }
    pub fn set_media_resolver(&self, r: Option<Arc<dyn crate::media::MediaResolver>>) { *self.media_resolver.lock().unwrap_or_else(|e| e.into_inner()) = r; }
    pub fn set_unauthorized_hook(&self, f: impl Fn(&str, Option<&str>) + Send + Sync + 'static) { *self.unauthorized_hook.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(f)); }
    pub fn set_gzip(&self, min_bytes: Option<usize>) { *self.gzip_min.lock().unwrap_or_else(|e| e.into_inner()) = min_bytes; }
    pub fn set_mock_root(&self, root: &str) { *self.mock_root.lock().unwrap_or_else(|e| e.into_inner()) = root.into(); }
    pub fn set_cache_policy(&self, p: crate::cache_policy::CachePolicy) { *self.cache_policy.lock().unwrap_or_else(|e| e.into_inner()) = p; }
    /// `stream` with an output-token cap (cache keepalive pings use a tiny cap; the prompt prefix stays identical).
    pub fn stream_limited(&self, req: &c::ModelRequest, cancel: &Cancel, emit: &mut dyn FnMut(c::ModelEvent), max_out: Option<u64>) -> Result<c::StopReason, c::ModelError> {
        if cancel.load(Ordering::SeqCst) { return Ok(c::StopReason::Cancelled); }
        // `requestAuth` is per-request credential material: take it out of the selection first so nothing else sees it.
        let mut sel_clean = req.model_selection.clone();
        let request_auth = sel_clean.as_mut().and_then(crate::auth::RequestAuth::take);
        let found = match sel_clean.as_ref().filter(|v| v.is_object()) {
            Some(sel) => self.directory.find_selection(sel),
            None => self.directory.find(req.model.as_deref()),
        }
        .map_err(map_err)?;
        if crate::mock::is_mock(found.rule["providerId"].as_str().unwrap_or("")) {
            let root = self.mock_root.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let mut r2 = req.clone();
            r2.model_selection = Some(json!({"providerId":"mock","modelId":found.model_id}));
            return c::ModelClient::stream(&crate::mock::MockModelClient::new(&root), &r2, cancel, emit);
        }
        // User-configured reasoning levels (Settings model editor) win over the resolved rule/provider
        // levels — same precedence as the catalog (directory.rs), so a level the composer offered validates.
        let level_override = self.directory.model_level_override(found.rule["providerId"].as_str().unwrap_or(""), &found.model_id);
        let mapping_override = self.directory.model_mapping_override(found.rule["providerId"].as_str().unwrap_or(""), &found.model_id);
        let (endpoint, mut auth) = auth::from_provider_rule(&found.rule, &found.model_id, self.oauth.clone()).map_err(map_err)?;
        let mut secrets: Vec<String> = vec![];
        if let Some(spec) = &request_auth {
            let ra = auth::RequestAuth::new(spec, auth.clone()).map_err(map_err)?;
            secrets = ra.secrets();
            auth = Arc::new(ra);
        }
        // d47: remember the URL + authorization header used, so a 401 can be routed to the oauth logout check.
        let hook_url = endpoint.base_url.clone();
        // The effective read timeout for this request, recorded at the only moment it is knowable: the
        // endpoint is resolved and the transport can answer for its host (adaptive advice included).
        self.stream_timeout_ms_at.store(self.transport.read_timeout_ms(&endpoint.base_url).unwrap_or(0), Ordering::Relaxed);
        let hook_auth = auth.headers(endpoint.api_type).ok()
            .and_then(|h| h.into_iter().find(|(k, _)| k.eq_ignore_ascii_case("authorization")).map(|(_, v)| v));
        let connect_ms = if self.probe_enabled.load(Ordering::SeqCst) { self.connect_probe.probe_connect(&endpoint.base_url) } else { 0 };
        let client = HttpModelClient::new(endpoint, auth, self.transport.clone(), &self.directory.rules()).map_err(map_err)?.with_retry(self.retry.clone()).with_connect_ms(connect_ms)
            .with_reasoning_levels(level_override.clone())
            .with_live_sessions(self.live_sessions.clone())
            .with_session(req.session_id.clone())
            .with_cache_policy(lock_policy(&self.cache_policy), cache_key(req.session_id.as_deref().unwrap_or("")));
        let mut client = client;
        if let Some(m) = mapping_override { client = client.with_reasoning_mapping(Some(m)).map_err(map_err)?; }
        if let Some(m) = *self.gzip_min.lock().unwrap_or_else(|e| e.into_inner()) { client = client.with_gzip(m); }
        let mut info = t::ModelProvider::model_info(&client);
        // Same precedence as the catalog (directory.rs): user-configured levels from the Settings model
        // editor win over the resolved rule/provider levels, so a level the composer offered validates here.
        if let Some(lv) = level_override { info.reasoning_levels = lv; }
        // Reference parity (validateModelSelectionOptions): no silent substitution of the reasoning level. A model
        // that declares levels requires the selection's level to be one of them; a model with no levels needs none.
        // Legacy rename recovery (reference legacy-reasoning-level.ts): a level saved before the values were
        // renamed ("off"/"nothink") normalizes to "disabled" when the model historically offered it and still
        // offers "disabled". Everything else goes through strict validation with no substitution.
        // The selection the send carried is the user's explicit pick for this send; the session's stored level
        // is only the fallback when the send names none. (The reference has one source, the selection, so an
        // explicit pick is never outranked by stored state.)
        let requested = pick_level(found.reasoning_level.as_ref(), req.thought_level.as_ref()).map(|l| {
            if info.reasoning_levels.iter().any(|x| *x == l) { l } else {
                crate::legacy_reasoning::recover(&found.model_id, &l, &info.reasoning_levels).unwrap_or(l)
            }
        });
        let level = resolve_reasoning_level(&found.model_id, &info.reasoning_levels, requested).map_err(map_err)?;
        let mut treq = t::TurnRequest::new(req.system.as_deref().unwrap_or(reev_context::SYSTEM_PROMPT), {
            let mut w = to_wire_messages(&req.messages);
            {
                let host = self.media_resolver.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let resolver = crate::media::LocalResolver { inner: host };
                crate::media::resolve_attachments(&mut w, client.endpoint.api_type, crate::media::caps_for_model(client.endpoint.api_type, &client.endpoint.base_url, info.supports_image, info.supports_pdf), &resolver);
                // typed tool-result media (native parts or textify + deferred user message); no-op for string / text-only results
                crate::media_parts::project_wire(&mut w, &crate::media_parts::MediaPolicy::for_endpoint(client.endpoint.api_type, &client.endpoint.base_url, info.supports_image, info.supports_pdf, info.supports_video));
                // one 40 MiB request budget for all media: oldest dropped first, latest user message protected (no-op under budget)
                reev_agent_core::media_budget::apply_to_wire(&mut w, reev_agent_core::media_budget::DEFAULT_MODEL_REQUEST_MEDIA_BUDGET_BYTES)
                    .map_err(|e| c::ModelError { kind: e.code().into(), retryable: false, message: e.message().into() })?;
            }
            if req.tools.is_empty() { flatten_tool_blocks(w) } else { w }
        });
        treq.tools = tools_to_wire(&req.tools);
        // `modelSelection.options.toolChoice` ("none" keeps the tools in the prompt for a cache-friendly compaction call)
        if let Some(tc) = req.model_selection.as_ref().and_then(|s| s.pointer("/options/toolChoice")).and_then(t::ToolChoice::from_value) { treq.tool_choice = tc; }
        // Empty means "no level": client.rs then writes no effort field at all.
        treq.reasoning_level = level.unwrap_or_default();
        treq.max_output_tokens = info.max_output_tokens.unwrap_or(self.default_max_output).min(self.default_max_output.max(1));
        if let Some(m) = max_out { treq.max_output_tokens = m.max(1).min(treq.max_output_tokens); }
        let token = t::CancelToken::from_flag(cancel.clone());
        let stats = self.schema_stats.clone();
        let stat_provider = found.rule["providerId"].as_str().unwrap_or("").to_string();
        let stat_model = found.model_id.clone();
        let stat_tools: Vec<(String, serde_json::Value)> = req.tools.iter().map(|t| (t.name.clone(), t.input_schema.clone())).collect();
        let full_cap = treq.max_output_tokens;
        treq.max_output_tokens = self.max_tokens.advise(&stat_provider, &stat_model, full_cap, info.context_window);
        let mut emitted = false;
        let mut res;
        loop {
            res = t::ModelProvider::stream_turn(&client, &treq, &token, &mut |ev| match ev {
                t::StreamEvent::TextDelta(s) => { emitted = true; emit(c::ModelEvent::Text(s)) }
                t::StreamEvent::ThinkingDelta(s) => { emitted = true; emit(c::ModelEvent::Reasoning(s)) }
                t::StreamEvent::ThinkingSignature(sig) => emit(c::ModelEvent::ReasoningSignature(sig)),
                // Preview only: the engine turns these into tool_input_start / tool_input_delta so the UI can show the
                // arguments arriving. The assembled ToolCall below is still the truth that reaches history.
                t::StreamEvent::ToolCallStart { id, name } => emit(c::ModelEvent::ToolInput { id, name: Some(name), fragment: String::new() }),
                t::StreamEvent::ToolCallArgsDelta { id, json_fragment } => emit(c::ModelEvent::ToolInput { id, name: None, fragment: json_fragment }),
                t::StreamEvent::ToolCallDone { id, name, input } => {
                    emitted = true;
                    stats.observe(&stat_provider, &stat_model, &name, &input, &stat_tools.iter().map(|(n, s)| (n.as_str(), s)).collect::<Vec<_>>());
                    emit(c::ModelEvent::ToolCall(reev_agent_core::types::ToolCall { id, name, input }))
                }
                // Exhaustive on purpose: a new StreamEvent variant has to be decided here, not dropped.
                // These two arms used to be a catch-all, which is how ToolCallStart and
                // ToolCallArgsDelta stayed invisible to the UI until they were found by hand.
                // Usage is forwarded once, from the returned TurnResult below (which carries the sum
                // over retries), so the streamed copy is deliberately not emitted twice.
                t::StreamEvent::Stalled { idle_ms, timeout_ms } => emit(c::ModelEvent::Stalled { idle_ms, timeout_ms }),
                t::StreamEvent::Usage(_) => {}
                // The retry announcement, delivered before the sleep rather than after it. d305 dropped
                // this on purpose because core had no event to carry it; that event exists now, so this
                // replaces the drop instead of adding a second channel beside it.
                // status_code and retry_after_ms carry what the failure kept: a 429 keeps the hint and not the
                // code, a 503 keeps both. Absent means not retained, never zero.
                t::StreamEvent::Retrying { attempt, delay, reason, status, retry_after, max_attempts } => emit(c::ModelEvent::RetryScheduled {
                    delay_ms: delay.as_millis() as u64,
                    next_attempt: attempt.saturating_add(1),
                    reason,
                    status_code: status,
                    retry_after_ms: retry_after.map(|d| d.as_millis() as u64),
                    max_attempts,
                }),
            });
            if let Ok(r) = &res {
                let hit = matches!(r.stop_reason, t::StopReason::MaxTokens);
                self.max_tokens.observe(&stat_provider, &stat_model, r.usage.input_tokens, r.usage.output_tokens, hit, treq.max_output_tokens);
                // a clamped call that ran out of room before saying anything: retry once at the full cap
                if hit && !emitted && treq.max_output_tokens < full_cap { treq.max_output_tokens = full_cap; self.max_tokens.note_retry(); continue; }
            }
            break;
        }
        *self.last_timings.lock().unwrap_or_else(|e| e.into_inner()) = client.last_timings();
        let res = res.map_err(|e| if secrets.is_empty() { e } else { auth::redact_error(e, &secrets) });
        match res {
            Ok(r) => {
                emit(c::ModelEvent::Usage(reev_agent_core::types::Usage {
                    input_tokens: r.usage.input_tokens,
                    output_tokens: r.usage.output_tokens,
                    cache_read_tokens: r.usage.cache_read_tokens,
                    reasoning_tokens: 0,
                    cache_creation: r.usage.cache_creation_tokens,
                }));
                Ok(match r.stop_reason {
                    t::StopReason::ToolUse => c::StopReason::ToolUse,
                    t::StopReason::MaxTokens => c::StopReason::MaxTokens,
                    t::StopReason::Refusal => c::StopReason::Refusal,
                    _ => c::StopReason::EndTurn,
                })
            }
            Err(t::ModelError::Cancelled) => Ok(c::StopReason::Cancelled),
            Err(e) => {
                if let t::ModelError::Auth { status, .. } = &e {
                    if *status == 401 || *status == 403 {
                        if let Some(h) = self.unauthorized_hook.lock().unwrap_or_else(|e| e.into_inner()).clone() { h(&hook_url, hook_auth.as_deref()); }
                    }
                }
                Err(map_err(e))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    struct Noop;
    impl crate::transport::HttpTransport for Noop {
        fn read_timeout_ms(&self, _url: &str) -> Option<u64> { None }
        fn post_stream(&self, _req: &crate::transport::HttpRequest, _on_chunk: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), crate::transport::TransportError> {
            unreachable!("gate test must not hit the network")
        }
    }
    #[test]
    fn a_selection_level_beats_the_stored_session_level() {
        // Device report: the effort never moved after a pick. The selection the send carries is the user's
        // explicit pick for this send; the session's stored level is only the fallback.
        let (high, low) = ("high".to_string(), "low".to_string());
        assert_eq!(pick_level(Some(&high), Some(&low)).as_deref(), Some("high"), "the pick wins over stored state");
        assert_eq!(pick_level(Some(&low), Some(&high)).as_deref(), Some("low"));
        assert_eq!(pick_level(None, Some(&low)).as_deref(), Some("low"), "no selection: the stored level is used");
        assert_eq!(pick_level(Some(&high), None).as_deref(), Some("high"));
        assert_eq!(pick_level(None, None), None);
    }

    #[test]
    fn check_model_allowed_rejects_unentitled_account_provider() {
        let rules = vec![
            json!({"providerId":"account:zai","config":{"builtinModelIds":["GLM-5.3"],"api":{"type":"anthropic-messages","baseUrl":"https://a"},"access":{"type":"zhipu-account","accountType":"zai","entitled":false}}}),
            json!({"providerId":"or","config":{"personalModelIds":["z-ai/glm-4.6"],"api":{"type":"openai-chat-completions","baseUrl":"https://b"},"access":{"type":"api-key","apiKey":"k"}}}),
        ];
        let d = std::sync::Arc::new(crate::directory::ProviderDirectory::fixed(rules, None));
        let c = CoreModelClient::new(d, None, std::sync::Arc::new(Noop));
        // Unentitled account provider is fail-closed at selection time.
        assert!(c.check_model_allowed(Some("account:zai/GLM-5.3"), None).is_err());
        // Entitled api-key provider passes.
        assert!(c.check_model_allowed(Some("or::z-ai/glm-4.6"), None).is_ok());
        // Unknown model still errors (gate does not silently allow).
        assert!(c.check_model_allowed(Some("nope"), None).is_err());
    }
}
