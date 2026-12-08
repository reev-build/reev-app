//! Google Live API (Gemini Live, `api.type = "google-liveapi"`): wire mapping for a text-in / text-out chat turn.
//!
//! One WebSocket per reply (see `live_ws`): `setup` -> wait `setupComplete` -> one `clientContent` carrying the whole
//! history with `turnComplete: true` -> read `serverContent` until `turnComplete`. A `toolCall` ends the step with
//! `ToolUse`; the engine runs the tool and the next step answers on the same socket with `toolResponse`
//! (`tool_response` below), so the history is sent once per reply. A step that has to reconnect replays the history with
//! the `functionResponse` in it, exactly as before.
//! Output is TEXT. Models that only answer in audio are served by AUDIO + `outputAudioTranscription` with the audio
//! dropped (never played, never stored). Source: https://ai.google.dev/api/live and /gemini-api/docs/live-guide.
use crate::decode::Assembler;
use crate::types::*;
use serde_json::{json, Map, Value};

/// Endpoint-header marker (stripped before the handshake): force the AUDIO + transcription path for every turn.
pub const FORCE_TRANSCRIBE_HEADER: &str = "x-reev-live-audio-transcription";
pub const DEFAULT_HOST: &str = "https://generativelanguage.googleapis.com";

/// `wss://…/ws/google.ai.generativelanguage.<ver>.GenerativeService.BidiGenerateContent`. `base` is http(s) (or ws(s) for
/// tests); a trailing `/v1alpha|/v1beta|/v1` picks the API version (default v1beta); a base that already has `/ws/` is kept.
pub fn ws_url(base: &str) -> String {
    let b = base.trim().trim_end_matches('/');
    let swap = |s: &str| if let Some(r) = s.strip_prefix("https://") { format!("wss://{r}") } else if let Some(r) = s.strip_prefix("http://") { format!("ws://{r}") } else { s.to_string() };
    if b.contains("/ws/") || b.contains("BidiGenerateContent") { return swap(b); }
    let mut root = b.to_string();
    let mut ver = "v1beta";
    for v in ["v1alpha", "v1beta", "v1"] {
        if let Some(r) = root.strip_suffix(&format!("/{v}")) { ver = v; root = r.to_string(); break; }
    }
    format!("{}/ws/google.ai.generativelanguage.{ver}.GenerativeService.BidiGenerateContent", swap(&root))
}

/// `models/<id>` as the setup message wants it.
pub fn model_resource(id: &str) -> String {
    let id = id.trim();
    if id.starts_with("models/") || id.starts_with("tunedModels/") { id.to_string() } else { format!("models/{id}") }
}

/// Request body for a turn: `{"setup": {...}, "clientContent": {...}}`. Both frames are sent as-is (the key is NOT in it).
pub fn build_body(model: &str, req: &TurnRequest, force_transcribe: bool) -> Value {
    let mut gen = Map::new();
    gen.insert("responseModalities".into(), json!(["TEXT"]));
    let mut setup = json!({"model": model_resource(model), "generationConfig": Value::Object(gen)});
    // Thinking: the Live setup carries it in generationConfig.thinkingConfig (ai.google.dev/gemini-api/docs/live-guide
    // #thinking: thinkingLevel minimal|low|medium|high on Gemini 4 Live and 3.1 Flash Live Preview; omitting it is the
    // fast default). Only a documented thinking level goes on the wire: a disabled/enabled pair is not one, and
    // sending thinkingLevel to a model that does not support it (3.8 Live, 2.5 Flash Live) is refused.
    if let Some(l) = thinking_level(&req.reasoning_level) {
        setup["generationConfig"]["thinkingConfig"] = json!({"thinkingLevel": l});
    }
    let sys = req.system.trim();
    if !sys.is_empty() { setup["systemInstruction"] = json!({"parts": [{"text": sys}]}); }
    if !req.tools.is_empty() && req.tool_choice != ToolChoice::None {
        let decls: Vec<Value> = req.tools.iter().filter_map(declaration).collect();
        if !decls.is_empty() { setup["tools"] = json!([{"functionDeclarations": decls}]); }
    }
    let mut turns = contents(&req.messages);
    sign_uncaptured_calls(&mut turns, model);
    if !req.dynamic_state.trim().is_empty() {
        let part = json!({"text": req.dynamic_state});
        match turns.last_mut().filter(|t| t["role"] == "user") {
            Some(t) => t["parts"].as_array_mut().unwrap().push(part),
            None => turns.push(json!({"role": "user", "parts": [part]})),
        }
    }
    let mut body = json!({"setup": setup, "clientContent": {"turns": turns, "turnComplete": true}});
    if force_transcribe { to_transcribe(&mut body["setup"]); }
    body
}

/// The Gemini thinking level for a reasoning level, when the level is one the Live API documents
/// (`thinkingLevel`: minimal | low | medium | high). Anything else sends no thinking config.
pub fn thinking_level(level: &str) -> Option<&'static str> {
    match level.trim().to_ascii_lowercase().as_str() {
        "minimal" => Some("MINIMAL"),
        "low" => Some("LOW"),
        "medium" => Some("MEDIUM"),
        "high" => Some("HIGH"),
        _ => None,
    }
}

/// Switch a setup message to AUDIO output with the model's speech transcribed to text (audio is discarded by the decoder).
pub fn to_transcribe(setup: &mut Value) {
    setup["generationConfig"]["responseModalities"] = json!(["AUDIO"]);
    setup["outputAudioTranscription"] = json!({});
}
/// True when the setup declares tools with an explicit `behavior`.
pub fn has_behavior(setup: &Value) -> bool {
    setup["tools"].as_array().is_some_and(|ts| ts.iter().any(|t| t["functionDeclarations"].as_array().is_some_and(|d| d.iter().any(|f| f.get("behavior").is_some()))))
}
/// Remove `behavior` from every function declaration (models that only know one calling mode).
pub fn strip_behavior(setup: &mut Value) {
    if let Some(ts) = setup["tools"].as_array_mut() {
        for t in ts { if let Some(ds) = t["functionDeclarations"].as_array_mut() { for f in ds { if let Some(o) = f.as_object_mut() { o.remove("behavior"); } } } }
    }
}
/// A setup refused because of the declared function `behavior` (close before `setupComplete`, reason naming it).
pub fn behavior_rejected(code: u16, reason: &str, setup_done: bool) -> bool {
    let l = reason.to_lowercase();
    !setup_done && matches!(code, 1007 | 1008 | 1003 | 1011) && (l.contains("behavior") || l.contains("blocking") || l.contains("function") || l.contains("tool"))
}
pub fn is_transcribe(setup: &Value) -> bool { setup["generationConfig"]["responseModalities"][0] == "AUDIO" }

/// Anthropic-shaped tool `{name, description, input_schema}` -> Gemini function declaration (OpenAPI-subset schema).
fn declaration(t: &Value) -> Option<Value> {
    let name = t["name"].as_str()?;
    // BLOCKING: the model waits for the tool result (the engine answers on the next turn). Not every model accepts the field;
    // `strip_behavior` removes it when the server refuses the setup.
    let mut d = json!({"name": name, "description": t["description"].as_str().unwrap_or(""), "behavior": "BLOCKING"});
    let schema = if t["input_schema"].is_object() { &t["input_schema"] } else { &t["parameters"] };
    if let Some(p) = schema.as_object() {
        let clean = clean_schema(&Value::Object(p.clone()));
        let has_props = clean["properties"].as_object().is_some_and(|o| !o.is_empty());
        if has_props { d["parameters"] = clean; }
    }
    Some(d)
}
/// JSON Schema -> the Gemini `Schema` message, keeping exactly what the reference adapter keeps
/// (`toGeminiSchema`, apps/zcode-cli/packages/adapters/src/model/google-live-language-model.ts:84-105):
/// type, description, enum, properties, items, required. That function ships in the Node app Ahmed used
/// before, against the same schemas, so this is the production-proven subset. Everything else is dropped
/// here, at the provider boundary, where a keyword Gemini does not know closes the socket (1007).
pub fn clean_schema(v: &Value) -> Value {
    let Some(o) = v.as_object() else { return Value::Object(Map::new()) };
    let mut out = Map::new();
    if let Some(t) = o.get("type").and_then(Value::as_str) { out.insert("type".into(), json!(t)); }
    if let Some(d) = o.get("description").and_then(Value::as_str) { out.insert("description".into(), json!(d)); }
    if let Some(e) = o.get("enum").and_then(Value::as_array) { out.insert("enum".into(), Value::Array(e.clone())); }
    if let Some(p) = o.get("properties").and_then(Value::as_object) {
        let mut m = Map::new();
        for (n, s) in p {
            // The reference drops a property that keeps nothing (a `type` under `oneOf`, `const` only).
            let c = clean_schema(s);
            if c.as_object().is_some_and(|c| !c.is_empty()) { m.insert(n.clone(), c); }
        }
        if !m.is_empty() { out.insert("properties".into(), Value::Object(m)); }
    }
    if let Some(i) = o.get("items").filter(|i| i.is_object()) {
        let c = clean_schema(i);
        if c.as_object().is_some_and(|c| !c.is_empty()) { out.insert("items".into(), c); }
    }
    if let Some(r) = o.get("required").and_then(Value::as_array) {
        // A required name the schema does not define is what Gemini answers with "schema at top-level
        // requires unspecified property ...": only names that survived as properties stay required.
        let have: std::collections::HashSet<&str> = out.get("properties").and_then(Value::as_object).map(|p| p.keys().map(String::as_str).collect()).unwrap_or_default();
        let kept: Vec<Value> = r.iter().filter(|n| n.as_str().is_some_and(|s| have.contains(s))).cloned().collect();
        if !kept.is_empty() { out.insert("required".into(), Value::Array(kept)); }
    }
    Value::Object(out)
}

/// True when a base URL is a Google Generative Language endpoint, including its OpenAI-compatible surface
/// (`/v1beta/openai/`): both go through Gemini's own Schema conversion.
pub fn is_google_endpoint(base_url: &str) -> bool { base_url.contains("generativelanguage.googleapis.com") }

/// Chat-Completions tool declarations -> Gemini's Schema subset, in place. Gemini's OpenAI-compatible endpoint converts
/// `function.parameters` into a Gemini `Schema` and refuses anything outside it, so the chat path needs the same boundary
/// as the Live setup frame: the reference's `toGeminiSchema` (apps/zcode-cli/packages/adapters/src/model/google-live-language-model.ts:84-105) whitelists type,
/// description, enum, properties, items, required and never emits `title` at all, which is why it never hits
/// "schema at top-level requires unspecified property 'title'".
pub fn clean_chat_tools(body: &mut Value) {
    let Some(ts) = body.get_mut("tools").and_then(Value::as_array_mut) else { return };
    for t in ts.iter_mut() {
        if let Some(p) = t.get_mut("function").and_then(|f| f.get_mut("parameters")) { *p = clean_schema(p); }
    }
}

/// Gemini 3 and later enforce a `thoughtSignature` on replayed functionCall parts
/// (ai.google.dev/gemini-api/docs/thought-signatures): the part must go back exactly as the model returned it, or
/// the next turn fails 400 "Function call is missing a thought_signature in functionCall parts". The signature is
/// opaque, arrives per tool call on the `toolCall` frame (and on `modelTurn` parts that carry a functionCall), and
/// is scoped to the conversation, so the decoder stores it here keyed by the tool-call id it assigns and `contents`
/// echoes it on the history part. In-memory only: a call this process never captured (history from an older build,
/// a fork, a resumed session) has nothing stored, and only that case uses the documented skip value below.
const SKIP_THOUGHT_SIG: &str = "skip_thought_signature_validator";
const THOUGHT_SIG_CAP: usize = 512;
static THOUGHT_SIGS: std::sync::OnceLock<std::sync::Mutex<(std::collections::HashMap<String, String>, std::collections::VecDeque<String>)>> = std::sync::OnceLock::new();
fn thought_sigs() -> &'static std::sync::Mutex<(std::collections::HashMap<String, String>, std::collections::VecDeque<String>)> { THOUGHT_SIGS.get_or_init(Default::default) }
fn thought_sig_put(id: &str, sig: &str) {
    let mut g = thought_sigs().lock().unwrap_or_else(|e| e.into_inner());
    if g.0.insert(id.to_string(), sig.to_string()).is_none() {
        g.1.push_back(id.to_string());
        while g.1.len() > THOUGHT_SIG_CAP { if let Some(o) = g.1.pop_front() { g.0.remove(&o); } }
    }
}
fn thought_sig_get(id: &str) -> Option<String> { thought_sigs().lock().unwrap_or_else(|e| e.into_inner()).0.get(id).cloned() }

/// Thought-signature enforcement is documented as "always-on on Gemini 3 and later models": the major version in
/// the model id decides, so `gemini-2.5-flash-native-audio-latest` is out and `gemini-3.1-flash-live-preview` is in.
fn enforces_thought_signature(model: &str) -> bool {
    let m = model.trim().strip_prefix("models/").unwrap_or(model.trim());
    let Some(rest) = m.strip_prefix("gemini-") else { return false };
    let major: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    major.parse::<u32>().is_ok_and(|v| v >= 3)
}

/// Last-resort signature for replayed calls this process never captured (the docs' escape hatch for history that
/// has none). Only the enforcing models get it, only on a step whose no functionCall part carries a real signature -
/// a parallel group is signed on its first call only - and every use is logged: a skip on a call we did capture
/// means the registry lost it, which is a bug to see, not to paper over quietly.
fn sign_uncaptured_calls(turns: &mut [Value], model: &str) {
    if !enforces_thought_signature(model) { return; }
    for t in turns.iter_mut().filter(|t| t["role"] == "model") {
        let Some(parts) = t["parts"].as_array_mut() else { continue };
        if parts.iter().any(|p| p.get("functionCall").is_some() && p.get("thoughtSignature").is_some()) { continue; }
        if let Some(p) = parts.iter_mut().find(|p| p.get("functionCall").is_some()) {
            let id = p["functionCall"]["id"].as_str().unwrap_or("?").to_string();
            p.as_object_mut().unwrap().insert("thoughtSignature".into(), json!(SKIP_THOUGHT_SIG));
            log::warn!(target: "REEV", "REEV_LIVE no thought_signature captured for tool call {id} (history predates capture or a resumed session); sending {SKIP_THOUGHT_SIG}");
        }
    }
}

/// Anthropic-shaped history -> Gemini `Content[]` (`user` / `model`). Thinking blocks are dropped; `tool_use` becomes a
/// `functionCall`, `tool_result` a `functionResponse` (name looked up by id). Consecutive same-role turns are merged.
pub fn contents(messages: &[Value]) -> Vec<Value> {
    let mut names = std::collections::HashMap::new();
    for m in messages {
        if let Some(bs) = m["content"].as_array() {
            for b in bs { if b["type"] == "tool_use" { if let (Some(i), Some(n)) = (b["id"].as_str(), b["name"].as_str()) { names.insert(i.to_string(), n.to_string()); } } }
        }
    }
    let mut out: Vec<Value> = vec![];
    for m in messages {
        let role = if m["role"] == "assistant" { "model" } else { "user" };
        let mut parts: Vec<Value> = vec![];
        match &m["content"] {
            Value::String(s) => if !s.is_empty() { parts.push(json!({"text": s})) },
            Value::Array(bs) => for b in bs {
                match b["type"].as_str().unwrap_or("") {
                    "text" => if let Some(t) = b["text"].as_str().filter(|t| !t.is_empty()) { parts.push(json!({"text": t})) },
                    "image" => match (b["source"]["type"].as_str(), b["source"]["media_type"].as_str(), b["source"]["data"].as_str()) {
                        (Some("base64"), Some(mt), Some(d)) => parts.push(json!({"inlineData": {"mimeType": mt, "data": d}})),
                        _ => parts.push(json!({"text": "[image omitted]"})),
                    },
                    "tool_use" => {
                        let mut fc = json!({"name": b["name"], "args": if b["input"].is_object() { b["input"].clone() } else { json!({}) }});
                        if let Some(id) = b["id"].as_str() { fc["id"] = json!(id); }
                        let mut part = json!({"functionCall": fc});
                        // The signature rides the part, sibling of the functionCall, exactly as the model returned it.
                        if let Some(sig) = b["id"].as_str().and_then(thought_sig_get) { part["thoughtSignature"] = json!(sig); }
                        parts.push(part);
                    }
                    "tool_result" => {
                        let id = b["tool_use_id"].as_str().unwrap_or("");
                        let text = match &b["content"] {
                            Value::String(s) => s.clone(),
                            Value::Array(a) => a.iter().filter_map(|x| x["text"].as_str()).collect::<Vec<_>>().join("\n"),
                            _ => String::new(),
                        };
                        let key = if b["is_error"] == true { "error" } else { "output" };
                        let mut fr = json!({"name": names.get(id).cloned().unwrap_or_default(), "response": {key: text}});
                        if !id.is_empty() { fr["id"] = json!(id); }
                        parts.push(json!({"functionResponse": fr}));
                    }
                    _ => {}
                }
            },
            _ => {}
        }
        if parts.is_empty() { continue; }
        match out.last_mut().filter(|l| l["role"] == role) {
            Some(l) => l["parts"].as_array_mut().unwrap().extend(parts),
            None => out.push(json!({"role": role, "parts": parts})),
        }
    }
    out
}

/// The client frame that answers a `toolCall` on a socket that is already open:
/// `{"toolResponse":{"functionResponses":[...]}}`. The responses are the `functionResponse` parts the history path
/// would send (`contents`), so both paths hand the model the same thing; only the envelope differs. `None` when the
/// trailing turn answers nothing, which is the caller's cue to reconnect instead.
pub fn tool_response(turns: &[Value]) -> Option<Value> {
    let last = turns.last().filter(|t| t["role"] == "user")?;
    let responses: Vec<Value> = last["parts"].as_array()?.iter().filter_map(|p| p.get("functionResponse").filter(|r| r.is_object()).cloned()).collect();
    if responses.is_empty() { return None; }
    Some(json!({"toolResponse": {"functionResponses": responses}}))
}

/// Decodes server frames (JSON text) into stream events and the assembled turn.
pub struct LiveDecoder {
    a: Assembler,
    transcribe: bool,
    setup_done: bool,
    generation_complete: bool,
    got_usage: bool,
    calls: u32,
    /// `turnComplete` seen / model still reasoning (`interactionStatus` IN_PROGRESS) / quiet reads since the last frame.
    turn_complete: bool,
    busy: bool,
    quiet: u32,
    seen_ids: std::collections::HashSet<String>,
    /// `goAway` or `toolCallCancellation`: this session must not carry the next step.
    no_reuse: bool,
}
impl LiveDecoder {
    pub fn new(transcribe: bool) -> Self {
        Self { a: Assembler::default(), transcribe, setup_done: false, generation_complete: false, got_usage: false, calls: 0, turn_complete: false, busy: false, quiet: 0, seen_ids: Default::default(), no_reuse: false }
    }
    pub fn setup_done(&self) -> bool { self.setup_done }
    pub fn generation_complete(&self) -> bool { self.generation_complete }
    pub fn emitted(&self) -> bool { self.a.emitted }
    /// The server said the session is ending (`goAway`) or withdrew a call (`toolCallCancellation`): the next step must
    /// not go back on this socket.
    pub fn no_reuse(&self) -> bool { self.no_reuse }

    /// Feed one frame. `Ok(true)` once the turn is logically complete (`turnComplete` while not busy). After a bare
    /// `toolCall` with no `turnComplete`, `tick` ends the turn once the model goes quiet.
    pub fn feed(&mut self, frame: &str, sink: &mut dyn FnMut(StreamEvent)) -> Result<bool, ModelError> {
        self.quiet = 0;
        let v: Value = serde_json::from_str(frame).map_err(|e| ModelError::Stream(format!("Gemini Live: frame is not JSON ({e})")))?;
        if let Some(e) = v.get("error").filter(|e| !e.is_null()) {
            let msg = e["message"].as_str().map(String::from).unwrap_or_else(|| e.to_string());
            return Err(ModelError::Stream(format!("Gemini Live error: {msg}")));
        }
        if let Some(u) = v.get("usageMetadata") { self.usage(u); }
        if v.get("setupComplete").is_some() { self.setup_done = true; }
        if v.get("goAway").filter(|g| !g.is_null()).is_some() || v.get("toolCallCancellation").filter(|g| !g.is_null()).is_some() { self.no_reuse = true; }
        let done;
        if let Some(sc) = v.get("serverContent") {
            if let Some(parts) = sc["modelTurn"]["parts"].as_array() {
                for p in parts {
                    // A part carrying the functionCall may carry its signature as a sibling field; key it by call id.
                    if let (Some(sig), Some(fid)) = (p["thoughtSignature"].as_str().filter(|x| !x.is_empty()), p["functionCall"]["id"].as_str().filter(|x| !x.is_empty())) {
                        thought_sig_put(fid, sig);
                    }
                    let Some(t) = p["text"].as_str() else { continue }; // inlineData (audio) is dropped
                    if p["thought"] == true { self.a.thinking(t, sink); } else if !self.transcribe { self.a.text(t, sink); }
                }
            }
            if self.transcribe {
                if let Some(t) = sc["outputTranscription"]["text"].as_str() { self.a.text(t, sink); }
            }
            if sc["generationComplete"] == true { self.generation_complete = true; }
            // Models with background reasoning (thinkingLevel LOW/MEDIUM/HIGH) send turnComplete while still working:
            // `interactionStatus` IN_PROGRESS -> IDLE says when the session is really idle.
            match sc["interactionStatus"].as_str() { Some("IN_PROGRESS") => self.busy = true, Some("IDLE") => self.busy = false, _ => {} }
            if sc["turnComplete"] == true { self.turn_complete = true; }
        }
        if let Some(calls) = v["toolCall"]["functionCalls"].as_array() {
            for c in calls {
                let name = c["name"].as_str().unwrap_or("");
                if name.is_empty() { continue; }
                self.calls += 1;
                let mut id = c["id"].as_str().filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| format!("live_call_{}", self.calls));
                if !self.seen_ids.insert(id.clone()) { id = format!("{id}_{}", self.calls); self.seen_ids.insert(id.clone()); }
                // The signature is camelCase on the Live wire; accept the snake_case variant some proxies emit.
                if let Some(sig) = c["thoughtSignature"].as_str().or_else(|| c["thought_signature"].as_str()).filter(|x| !x.is_empty()) {
                    thought_sig_put(&id, sig);
                }
                let idx = self.a.tool_start(&id, name, sink);
                let args = if c["args"].is_null() { "{}".to_string() } else { c["args"].to_string() };
                self.a.tool_args(idx, &args, sink);
                self.a.tool_done(idx, sink);
            }
            // The turn ends at turnComplete (text after a call is kept). A model that waits for the tool result sends no
            // turnComplete: `tick` ends the turn after a quiet moment. The engine answers on the next turn.
        }
        done = self.turn_complete && !self.busy;
        Ok(done)
    }
    /// Called when a read timed out with no frame (about half a second each). After a `toolCall`, two quiet reads in a row
    /// mean the model is waiting for the result: the turn is complete.
    pub fn tick(&mut self) -> bool {
        if self.calls == 0 { return false; }
        self.quiet += 1;
        self.quiet >= 2
    }
    fn usage(&mut self, u: &Value) {
        let n = |k: &str| u[k].as_u64().unwrap_or(0);
        let cached = n("cachedContentTokenCount");
        let prompt = n("promptTokenCount");
        let out = n("responseTokenCount").max(n("candidatesTokenCount")) + n("thoughtsTokenCount");
        if prompt == 0 && out == 0 { return; }
        self.a.usage = Usage { input_tokens: prompt.saturating_sub(cached), output_tokens: out, cache_read_tokens: cached.min(prompt), cache_creation_tokens: 0 };
        self.got_usage = true;
    }
    /// Close the turn: exactly one `Usage` event (when the server reported any), then the assembled result.
    pub fn finish(mut self, sink: &mut dyn FnMut(StreamEvent)) -> TurnResult {
        self.a.finish_open_tools(sink);
        if self.got_usage { sink(StreamEvent::Usage(self.a.usage)); }
        self.a.into_result()
    }
}

/// Map a WebSocket close (code, reason) before the turn finished to a model error. In TEXT mode a rejection that looks like
/// "this model cannot answer in text" is flagged by the caller, which retries in transcription mode.
pub fn close_error(code: u16, reason: &str, transcribe: bool) -> ModelError {
    let r = if reason.trim().is_empty() { "no reason given".to_string() } else { reason.trim().to_string() };
    let lower = r.to_lowercase();
    let msg = format!("Gemini Live closed the connection ({code}): {r}");
    if lower.contains("quota") || lower.contains("resource exhausted") || lower.contains("rate limit") || lower.contains("429") {
        return ModelError::RateLimited { message: msg, retry_after: None };
    }
    if lower.contains("api key") || lower.contains("permission") || lower.contains("unauthenticated") || lower.contains("credential") {
        return ModelError::Auth { status: 401, message: msg };
    }
    if lower.contains("not found") || lower.contains("is not supported") && lower.contains("model") {
        return ModelError::BadRequest { status: 404, message: msg };
    }
    match code {
        1007 | 1008 | 1003 | 1009 => {
            let hint = if transcribe { "" } else { " (text output rejected: this model may only answer in audio)" };
            ModelError::BadRequest { status: 400, message: format!("{msg}{hint}") }
        }
        // The socket was opened and then closed: the handshake answered 101, so there is no HTTP status to report.
        // These used to map to `Unavailable { status: 503 }`, which the client renders as "HTTP 503" - a socket that
        // closed after `101 Switching Protocols` was being shown to the user as an HTTP error from the endpoint, and
        // every "every connection returns HTTP 503" report sent the reader at the URL instead of the close reason.
        // `Stream` keeps these retryable (see `ModelError::is_retryable`) and keeps the code and the reason visible.
        1011 | 1012 | 1013 | 1014 | 1001 => ModelError::Stream(msg),
        _ => ModelError::Stream(msg),
    }
}

#[cfg(test)]
mod close_error_tests {
    use super::*;
    /// A WebSocket close is not an HTTP status. The handshake answered 101 before the server closed, so reporting a
    /// 503 here is a number the transport never saw - and the client prints exactly that number to the user.
    #[test]
    fn a_websocket_close_is_never_reported_as_an_http_status() {
        for code in [1011u16, 1012, 1013, 1014, 1001] {
            let e = close_error(code, "Internal error encountered", false);
            assert_eq!(e.http_status(), None, "close {code} must not invent an HTTP status");
            assert!(e.is_retryable(), "close {code} stays retryable");
            assert!(e.to_string().contains(&code.to_string()), "the close code is in the message: {e}");
            assert!(e.to_string().contains("Internal error encountered"), "and so is the reason: {e}");
        }
        // A refusal that names the request keeps its own mapping: those are not transient.
        assert_eq!(close_error(1007, "invalid payload", false).http_status(), Some(400));
        assert_eq!(close_error(1008, "permission denied", false).http_status(), Some(401));
    }
}

/// True when a failed TEXT attempt should be retried as AUDIO + transcription: the server refused the setup (close before
/// `setupComplete`) with an invalid-payload / policy code, or named audio/voice/modality in the reason.
pub fn text_rejected(code: u16, reason: &str, setup_done: bool) -> bool {
    let l = reason.to_lowercase();
    let named = l.contains("audio") || l.contains("voice") || l.contains("modalit");
    (!setup_done && matches!(code, 1007 | 1008 | 1003 | 1011)) || (named && !l.contains("quota") && !l.contains("api key"))
}

/// Backs `provider-settings` Discover: keep models whose `supportedGenerationMethods` contains `bidiGenerateContent`.
/// `models/gemini-x` -> id `gemini-x`. Free choice stays: nothing is hardcoded and the id box accepts any text.
pub fn parse_models_list(body: &Value) -> Vec<Value> {
    body["models"].as_array().map(|a| a.iter().filter_map(|m| {
        let methods = m["supportedGenerationMethods"].as_array()?;
        if !methods.iter().any(|x| x == "bidiGenerateContent") { return None; }
        let full = m["name"].as_str()?;
        let id = full.strip_prefix("models/").unwrap_or(full);
        let name = m["displayName"].as_str().filter(|s| !s.is_empty()).unwrap_or(id);
        Some(json!({"id": id, "name": name}))
    }).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sink() -> (Vec<StreamEvent>, ) { (vec![],) }
    #[test]
    fn url_forms() {
        assert_eq!(ws_url("https://generativelanguage.googleapis.com"), "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent");
        assert!(ws_url("https://generativelanguage.googleapis.com/v1alpha/").contains(".v1alpha."));
        assert_eq!(ws_url("http://127.0.0.1:9/ws/x"), "ws://127.0.0.1:9/ws/x");
    }
    #[test]
    fn setup_is_text_only_and_key_free() {
        let mut r = TurnRequest::new("be brief", vec![json!({"role":"user","content":"hi"})]);
        r.tools = vec![json!({"name":"Read","description":"read","input_schema":{"$schema":"x","type":"object","additionalProperties":false,"properties":{"path":{"type":"string","description":"p"}}}})];
        let b = build_body("gemini-live-x", &r, false);
        assert_eq!(b["setup"]["model"], "models/gemini-live-x");
        assert_eq!(b["setup"]["generationConfig"]["responseModalities"], json!(["TEXT"]));
        assert!(b["setup"].get("outputAudioTranscription").is_none() && b["setup"].get("speechConfig").is_none());
        assert_eq!(b["setup"]["systemInstruction"]["parts"][0]["text"], "be brief");
        let p = &b["setup"]["tools"][0]["functionDeclarations"][0]["parameters"];
        assert!(p.get("$schema").is_none() && p.get("additionalProperties").is_none());
        assert_eq!(p["properties"]["path"], json!({"type":"string","description":"p"}));
        assert_eq!(b["clientContent"]["turnComplete"], true);
        assert!(!b.to_string().contains("key"));
    }
    #[test]
    fn gemini_schema_keeps_exactly_the_reference_fields() {
        // Every keyword the real tool contract carries, in one schema; the reference keeps type, description,
        // enum, properties, items, required and nothing else.
        let schema = json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "additionalProperties": false,
            "propertyNames": {"pattern": "^[a-z_]+$"},
            "required": ["pattern", "limit", "gone"],
            "properties": {
                "pattern": {"type": "string", "minLength": 1, "maxLength": 40, "pattern": "^x", "format": "regex", "default": "x", "title": "Pattern", "description": "d"},
                "limit": {"type": "integer", "minimum": 1, "maximum": 50, "exclusiveMinimum": 0},
                "delay": {"description": "minutes", "oneOf": [{"type": "integer", "exclusiveMinimum": 0}, {"type": "null"}]},
                "tags": {"type": "array", "items": {"type": "string", "minLength": 2}, "minItems": 1, "maxItems": 5},
                "flag": {"const": true},
                "mode": {"type": "string", "enum": ["a", "b"]}
            }
        });
        let clean = clean_schema(&schema);
        assert_eq!(clean, json!({
            "type": "object",
            "properties": {
                "pattern": {"type": "string", "description": "d"},
                "limit": {"type": "integer"},
                "delay": {"description": "minutes"},
                "tags": {"type": "array", "items": {"type": "string"}},
                "mode": {"type": "string", "enum": ["a", "b"]}
            },
            "required": ["pattern", "limit"]
        }));
    }

    #[test]
    fn setup_never_sends_keywords_that_close_the_socket() {
        // Device 400 at setup.tools[0].function_declarations[37].parameters: "Unknown name exclusiveMinimum".
        let mut r = TurnRequest::new("", vec![json!({"role":"user","content":"hi"})]);
        r.tools = vec![json!({"name":"CronCreate","description":"cron","input_schema":{
            "$schema":"x","type":"object","additionalProperties":false,
            "required":["title","prompt"],
            "properties":{
                "title":{"type":"string","minLength":1,"description":"name"},
                "prompt":{"type":"string"},
                "delayMinutes":{"description":"delay","oneOf":[{"type":"integer","exclusiveMinimum":0},{"type":"null"}]},
                "runs":{"type":"array","items":{"type":"string"},"minItems":1}
            }}})];
        let b = build_body("m", &r, false);
        let frame = b.to_string();
        for bad in ["exclusiveMinimum", "additionalProperties", "$schema", "propertyNames", "oneOf", "minItems", "maxItems", "minLength"] {
            assert!(!frame.contains(bad), "{bad} reached the Gemini setup frame: {frame}");
        }
        let p = &b["setup"]["tools"][0]["functionDeclarations"][0]["parameters"];
        assert_eq!(p, &json!({
            "type": "object",
            "properties": {
                "title": {"type": "string", "description": "name"},
                "prompt": {"type": "string"},
                "delayMinutes": {"description": "delay"},
                "runs": {"type": "array", "items": {"type": "string"}}
            },
            "required": ["title", "prompt"]
        }));
    }

    #[test]
    fn required_names_without_properties_are_dropped() {
        // Gemini: "schema at top-level requires unspecified property 'title'".
        let clean = clean_schema(&json!({"type":"object","required":["title"],"properties":{"prompt":{"type":"string"}}}));
        assert_eq!(clean, json!({"type":"object","properties":{"prompt":{"type":"string"}}}));
    }

    #[test]
    fn chat_tool_parameters_are_cleaned_for_google_endpoints() {
        // A tool whose `title` property is oneOf-only is exactly what Gemini answered with
        // "schema at top-level requires unspecified property 'title'": the reference drops the property and the
        // required name with it, so the OpenAI-compatible endpoint receives a schema it accepts.
        let mut body = json!({"tools":[{"type":"function","function":{"name":"CronCreate","parameters":{
            "type":"object","title":"CronCreate",
            "properties":{"prompt":{"type":"string"},"title":{"oneOf":[{"type":"string"},{"type":"null"}]},"when":{"type":"object","properties":{"cron":{"type":"string"}},"required":["cron","missing"]}},
            "required":["prompt","title"],"additionalProperties":false}}}]});
        clean_chat_tools(&mut body);
        let p = &body["tools"][0]["function"]["parameters"];
        assert_eq!(p, &json!({"type":"object","properties":{"prompt":{"type":"string"},"when":{"type":"object","properties":{"cron":{"type":"string"}},"required":["cron"]}},"required":["prompt"]}));
        assert!(is_google_endpoint("https://generativelanguage.googleapis.com/v1beta/openai/"));
        assert!(!is_google_endpoint("https://api.openai.com/v1"));
    }

    #[test]
    fn setup_carries_the_thinking_level_when_one_is_declared() {
        let mut r = TurnRequest::new("", vec![json!({"role":"user","content":"hi"})]);
        r.reasoning_level = "high".into();
        let b = build_body("gemini-4-live", &r, false);
        assert_eq!(b["setup"]["generationConfig"]["thinkingConfig"], json!({"thinkingLevel": "HIGH"}));
        // the default pair is not a Gemini thinking level: nothing goes on the wire
        let mut r2 = TurnRequest::new("", vec![json!({"role":"user","content":"hi"})]);
        r2.reasoning_level = "enabled".into();
        assert!(build_body("gemini-4-live", &r2, false)["setup"]["generationConfig"].get("thinkingConfig").is_none());
        r2.reasoning_level = "disabled".into();
        assert!(build_body("gemini-4-live", &r2, false)["setup"]["generationConfig"].get("thinkingConfig").is_none());
        r2.reasoning_level = "medium".into();
        assert_eq!(build_body("gemini-4-live", &r2, false)["setup"]["generationConfig"]["thinkingConfig"]["thinkingLevel"], "MEDIUM");
    }

    #[test]
    fn transcribe_mode_setup() {
        let r = TurnRequest::new("", vec![json!({"role":"user","content":"hi"})]);
        let b = build_body("m", &r, true);
        assert!(is_transcribe(&b["setup"]));
        assert_eq!(b["setup"]["outputAudioTranscription"], json!({}));
        assert!(b["setup"].get("systemInstruction").is_none());
    }
    #[test]
    fn history_maps_tools_and_merges_roles() {
        let m = vec![
            json!({"role":"user","content":"read a"}),
            json!({"role":"assistant","content":[{"type":"thinking","thinking":"x"},{"type":"text","text":"ok"},{"type":"tool_use","id":"c1","name":"Read","input":{"path":"a"}}]}),
            json!({"role":"user","content":[{"type":"tool_result","tool_use_id":"c1","content":"data"},{"type":"text","text":"and then?"}]}),
        ];
        let c = contents(&m);
        assert_eq!(c.len(), 3);
        assert_eq!(c[1]["role"], "model");
        assert_eq!(c[1]["parts"][1]["functionCall"], json!({"name":"Read","args":{"path":"a"},"id":"c1"}));
        assert_eq!(c[2]["parts"][0]["functionResponse"], json!({"name":"Read","response":{"output":"data"},"id":"c1"}));
        assert_eq!(c[2]["parts"][1]["text"], "and then?");
    }
    #[test]
    fn decodes_text_usage_and_turn_complete() {
        let mut d = LiveDecoder::new(false);
        let mut ev = vec![];
        let mut s = |e| ev.push(e);
        assert!(!d.feed(r#"{"setupComplete":{}}"#, &mut s).unwrap());
        assert!(d.setup_done());
        assert!(!d.feed(r#"{"serverContent":{"modelTurn":{"parts":[{"text":"Hel"},{"text":"lo"},{"inlineData":{"mimeType":"audio/pcm","data":"AA=="}}]}}}"#, &mut s).unwrap());
        assert!(!d.feed(r#"{"serverContent":{"generationComplete":true},"usageMetadata":{"promptTokenCount":10,"responseTokenCount":3}}"#, &mut s).unwrap());
        assert!(d.feed(r#"{"serverContent":{"turnComplete":true}}"#, &mut s).unwrap());
        let r = d.finish(&mut s);
        assert_eq!(r.text(), "Hello");
        assert_eq!(r.stop_reason, StopReason::EndTurn);
        assert_eq!(r.usage, Usage { input_tokens: 10, output_tokens: 3, ..Default::default() });
        assert_eq!(ev.iter().filter(|e| matches!(e, StreamEvent::Usage(_))).count(), 1);
        assert_eq!(ev.iter().filter(|e| matches!(e, StreamEvent::TextDelta(_))).count(), 2);
    }
    #[test]
    fn transcription_mode_uses_transcript_not_parts() {
        let mut d = LiveDecoder::new(true);
        let mut ev = vec![];
        let mut s = |e| ev.push(e);
        d.feed(r#"{"serverContent":{"modelTurn":{"parts":[{"inlineData":{"data":"AA=="}},{"text":"ignored duplicate"}]},"outputTranscription":{"text":"Hi "}}}"#, &mut s).unwrap();
        d.feed(r#"{"serverContent":{"outputTranscription":{"text":"there"},"turnComplete":true}}"#, &mut s).unwrap();
        assert_eq!(d.finish(&mut s).text(), "Hi there");
    }
    #[test]
    fn tool_call_ends_turn_with_tool_use() {
        let mut d = LiveDecoder::new(false);
        let mut ev = vec![];
        let mut s = |e| ev.push(e);
        let done = d.feed(r#"{"toolCall":{"functionCalls":[{"id":"f1","name":"Read","args":{"path":"a"}},{"name":"Ls","args":{}}]}}"#, &mut s).unwrap();
        assert!(!done, "a toolCall alone no longer ends the turn");
        assert!(!d.tick());
        assert!(d.tick(), "two quiet reads after the call mean the model waits for the result");
        let r = d.finish(&mut s);
        assert_eq!(r.stop_reason, StopReason::ToolUse);
        let calls = r.tool_calls();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0]["id"], "f1");
        assert_eq!(calls[0]["input"], json!({"path":"a"}));
        assert_eq!(calls[1]["id"], "live_call_2");
        assert!(ev.iter().any(|e| matches!(e, StreamEvent::ToolCallDone { name, .. } if name == "Read")));
    }
    #[test]
    fn bad_frames_and_errors() {
        let mut d = LiveDecoder::new(false);
        let mut s = |_e| {};
        assert!(matches!(d.feed("not json", &mut s), Err(ModelError::Stream(_))));
        assert!(matches!(d.feed(r#"{"error":{"message":"boom"}}"#, &mut s), Err(ModelError::Stream(m)) if m.contains("boom")));
        let _ = sink();
    }
    #[test]
    fn close_mapping_and_fallback_trigger() {
        assert!(matches!(close_error(1007, "invalid payload", false), ModelError::BadRequest { message, .. } if message.contains("audio")));
        assert!(matches!(close_error(1007, "invalid payload", true), ModelError::BadRequest { message, .. } if !message.contains("only answer")));
        assert!(matches!(close_error(1011, "Quota exceeded", false), ModelError::RateLimited { .. }));
        assert!(matches!(close_error(1008, "API key not valid", false), ModelError::Auth { .. }));
        // A transient close stays retryable, but it is not an HTTP status: the handshake already answered 101, so
        // reporting one made the client print "HTTP 503" for a socket the endpoint had opened.
        let later = close_error(1013, "try later", false);
        assert!(matches!(later, ModelError::Stream(_)));
        assert!(later.is_retryable());
        assert_eq!(later.http_status(), None);
        assert!(text_rejected(1007, "", false));
        assert!(text_rejected(1011, "Cannot extract voices from a non-audio request", true));
        assert!(!text_rejected(1011, "Quota exceeded", true));
        assert!(!text_rejected(1007, "bad", true));
    }
    #[test]
    fn behavior_helpers() {
        let mut setup = json!({"tools":[{"functionDeclarations":[{"name":"Read","behavior":"BLOCKING"},{"name":"Ls"}]}]});
        assert!(has_behavior(&setup));
        strip_behavior(&mut setup);
        assert!(!has_behavior(&setup));
        assert_eq!(setup["tools"][0]["functionDeclarations"][0]["name"], "Read");
        assert!(behavior_rejected(1007, "Unknown field behavior", false));
        assert!(behavior_rejected(1008, "BLOCKING is not supported for this model", false));
        assert!(!behavior_rejected(1007, "invalid payload", false));
        assert!(!behavior_rejected(1007, "Unknown field behavior", true), "after setupComplete it is a hard error");
        assert!(!behavior_rejected(1000, "behavior", false));
    }
    #[test]
    fn tool_call_then_text_is_kept_until_turn_complete() {
        let mut d = LiveDecoder::new(false);
        let mut ev = vec![];
        let mut s = |e| ev.push(e);
        assert!(!d.feed(r#"{"toolCall":{"functionCalls":[{"id":"f1","name":"Read","args":{"path":"a"}}]}}"#, &mut s).unwrap());
        assert!(!d.feed(r#"{"serverContent":{"modelTurn":{"parts":[{"text":"reading it"}]}}}"#, &mut s).unwrap());
        assert!(d.feed(r#"{"serverContent":{"turnComplete":true}}"#, &mut s).unwrap());
        let r = d.finish(&mut s);
        assert_eq!(r.text(), "reading it");
        assert_eq!(r.tool_calls().len(), 1);
    }
    #[test]
    fn turn_complete_while_busy_waits_for_idle() {
        let mut d = LiveDecoder::new(false);
        let mut s = |_e| {};
        assert!(!d.feed(r#"{"serverContent":{"turnComplete":true,"interactionStatus":"IN_PROGRESS"}}"#, &mut s).unwrap());
        assert!(d.feed(r#"{"serverContent":{"interactionStatus":"IDLE"}}"#, &mut s).unwrap());
    }
    #[test]
    fn tick_only_settles_after_a_tool_call_and_resets_on_frames() {
        let mut d = LiveDecoder::new(false);
        let mut s = |_e| {};
        assert!(!d.tick());
        assert!(!d.tick());
        d.feed(r#"{"toolCall":{"functionCalls":[{"name":"Read","args":{}}]}}"#, &mut s).unwrap();
        assert!(!d.tick());
        d.feed(r#"{"serverContent":{"modelTurn":{"parts":[{"text":"x"}]}}}"#, &mut s).unwrap();
        assert!(!d.tick(), "a frame resets the quiet counter");
        assert!(d.tick());
    }
    #[test]
    fn the_thought_signature_gate_is_gemini_3_and_later() {
        assert!(enforces_thought_signature("gemini-3.1-flash-live-preview"));
        assert!(enforces_thought_signature("gemini-4-live"));
        assert!(enforces_thought_signature("models/gemini-3.8-live"));
        assert!(!enforces_thought_signature("gemini-2.5-flash-native-audio-latest"));
        assert!(!enforces_thought_signature("gpt-5-codex"));
        assert!(!enforces_thought_signature("gemini-live-x"), "no major version, no enforcement assumed");
    }
    #[test]
    fn tool_call_thought_signature_is_captured_and_replayed_on_the_history_part() {
        let mut d = LiveDecoder::new(false);
        let mut ev = vec![];
        let mut s = |e| ev.push(e);
        d.feed(r#"{"toolCall":{"functionCalls":[{"id":"sig-fc-1","name":"Read","args":{"path":"a"},"thoughtSignature":"sig-aaa"},{"id":"sig-fc-2","name":"Ls","args":{}}]}}"#, &mut s).unwrap();
        let r = d.finish(&mut s);
        let m = vec![
            json!({"role":"user","content":"hi"}),
            r.as_message(),
            json!({"role":"user","content":[{"type":"tool_result","tool_use_id":"sig-fc-1","content":"x"},{"type":"tool_result","tool_use_id":"sig-fc-2","content":"y"}]}),
        ];
        let turns = contents(&m);
        let parts = turns[1]["parts"].as_array().unwrap();
        assert_eq!(parts[0]["functionCall"]["id"], json!("sig-fc-1"));
        assert_eq!(parts[0]["thoughtSignature"], json!("sig-aaa"), "echoed on the part, sibling of the functionCall");
        assert!(parts[1].get("thoughtSignature").is_none(), "a parallel group is signed on its first call only");
    }
    #[test]
    fn a_captured_signature_is_replayed_instead_of_the_skip() {
        let mut d = LiveDecoder::new(false);
        let mut s = |_e| {};
        d.feed(r#"{"toolCall":{"functionCalls":[{"id":"sig-fc-9","name":"Read","args":{},"thoughtSignature":"sig-real"}]}}"#, &mut s).unwrap();
        let r0 = d.finish(&mut s);
        let req = TurnRequest::new("", vec![
            json!({"role":"user","content":"hi"}),
            r0.as_message(),
            json!({"role":"user","content":[{"type":"tool_result","tool_use_id":"sig-fc-9","content":"x"}]}),
        ]);
        let b = build_body("gemini-4-live", &req, false);
        assert_eq!(b["clientContent"]["turns"][1]["parts"][0]["thoughtSignature"], json!("sig-real"), "exactly as returned, never the skip value");
    }
    #[test]
    fn a_model_turn_functionCall_part_signature_is_captured_too() {
        let mut d = LiveDecoder::new(false);
        let mut s = |_e| {};
        d.feed(r#"{"serverContent":{"modelTurn":{"parts":[{"functionCall":{"id":"sig-fc-7","name":"Read","args":{}},"thoughtSignature":"sig-mt"}]}}}"#, &mut s).unwrap();
        d.feed(r#"{"toolCall":{"functionCalls":[{"id":"sig-fc-7","name":"Read","args":{}}]}}"#, &mut s).unwrap();
        let r = d.finish(&mut s);
        let m = vec![json!({"role":"user","content":"hi"}), r.as_message(), json!({"role":"user","content":[{"type":"tool_result","tool_use_id":"sig-fc-7","content":"x"}]})];
        assert_eq!(contents(&m)[1]["parts"][0]["thoughtSignature"], json!("sig-mt"));
    }
    #[test]
    fn uncaptured_history_gets_the_skip_only_when_the_model_enforces_it() {
        let msgs = || vec![
            json!({"role":"user","content":"hi"}),
            json!({"role":"assistant","content":[{"type":"tool_use","id":"old-fc-1","name":"Read","input":{}}]}),
            json!({"role":"user","content":[{"type":"tool_result","tool_use_id":"old-fc-1","content":"x"}]}),
        ];
        let b = build_body("gemini-3.1-flash-live-preview", &TurnRequest::new("", msgs()), false);
        assert_eq!(b["clientContent"]["turns"][1]["parts"][0]["thoughtSignature"], json!(SKIP_THOUGHT_SIG), "nothing captured: the documented escape hatch");
        let b = build_body("gemini-2.5-flash-native-audio-latest", &TurnRequest::new("", msgs()), false);
        assert!(b["clientContent"]["turns"][1]["parts"][0].get("thoughtSignature").is_none(), "pre-Gemini-3 models do not enforce it: nothing added");
    }
    #[test]
    fn each_uncaptured_step_gets_the_skip_on_its_first_call() {
        let msgs = vec![
            json!({"role":"user","content":"hi"}),
            json!({"role":"assistant","content":[{"type":"tool_use","id":"old-a","name":"Read","input":{}},{"type":"tool_use","id":"old-a2","name":"Ls","input":{}}]}),
            json!({"role":"user","content":[{"type":"tool_result","tool_use_id":"old-a","content":"x"},{"type":"tool_result","tool_use_id":"old-a2","content":"x2"}]}),
            json!({"role":"assistant","content":[{"type":"tool_use","id":"old-b","name":"Read","input":{}}]}),
            json!({"role":"user","content":[{"type":"tool_result","tool_use_id":"old-b","content":"y"}]}),
        ];
        let b = build_body("gemini-3.1-flash-live-preview", &TurnRequest::new("", msgs), false);
        let turns = b["clientContent"]["turns"].as_array().unwrap();
        assert_eq!(turns[1]["parts"][0]["thoughtSignature"], json!(SKIP_THOUGHT_SIG), "first call of the step");
        assert!(turns[1]["parts"][1].get("thoughtSignature").is_none(), "not the rest of the parallel group");
        assert_eq!(turns[3]["parts"][0]["thoughtSignature"], json!(SKIP_THOUGHT_SIG), "validation is per step of the turn");
    }
    #[test]
    fn models_list_filters_bidi() {
        let b = json!({"models":[
            {"name":"models/a-live","displayName":"A Live","supportedGenerationMethods":["bidiGenerateContent"]},
            {"name":"models/b","displayName":"B","supportedGenerationMethods":["generateContent"]},
            {"name":"models/c","supportedGenerationMethods":["generateContent","bidiGenerateContent"]}]});
        let m = parse_models_list(&b);
        assert_eq!(m, vec![json!({"id":"a-live","name":"A Live"}), json!({"id":"c","name":"c"})]);
    }
}
