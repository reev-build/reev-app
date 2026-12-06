//! Built-in scripted provider for demos, QA and widget tests. No key, no network.
//! Provider id `mock`; the model id picks the script. Scripts are stateless: the step is derived from how many tool
//! results follow the last user message, so they work with the real engine loop (permissions, tools, compaction).
//!
//! | model id             | behavior |
//! |----------------------|----------|
//! | hello-stream         | streams a short bilingual greeting in small chunks |
//! | edit-file-with-diff  | Read `hello.py`, Edit it (diff card), then a closing message |
//! | permission-prompt    | Bash `touch` in the repo (asks for permission), then a closing message |
//! | subagent-fan-out     | three parallel `Task` calls, then a summary |
//! | long-terminal-command| Bash loop printing 20 lines over ~4 s, then a closing message |
//! | 429-then-retry       | reasoning notes a 429, waits (cancel-aware), then answers; reports retries in the text |
//! | long-stream          | streams about 3000 characters of mixed Arabic/English in small chunks (scroll, RTL, cancel tests) |
//! | quota-error          | fails with a non-retryable plan-limit `rate_limited` error carrying a reset time (quota banner) |
//! | network-drop         | streams part of an answer, then drops the connection (retryable `network`); the next call for the same turn completes |
//! | context-overflow     | fails with `context_overflow` until the history holds a compaction summary, then answers |
use reev_agent_core::traits::{ModelClient, ModelError, ModelEvent, ModelRequest, StopReason};
use reev_agent_core::types::{Cancel, Part, Role, ToolCall, Usage};
use serde_json::json;
use std::sync::atomic::Ordering;
use std::time::Duration;

pub const PROVIDER_ID: &str = "mock";
pub const SCRIPTS: [&str; 10] = ["hello-stream", "edit-file-with-diff", "permission-prompt", "subagent-fan-out", "long-terminal-command", "429-then-retry", "context-overflow",
    "long-stream", "quota-error", "network-drop"];

/// Provider rule for the registry (hidden from normal pickers; the demo flow selects it explicitly).
/// Merge it into `builtin_providers.json -> providerRules`; `ProviderDirectory` ships it by default.
pub fn provider_rule() -> serde_json::Value {
    json!({"providerId":PROVIDER_ID,"providerName":"Demo (no key)","config":{
        "visibility":"hidden","builtinModelIds":SCRIPTS,
        "access":{"type":"api-key","apiKey":"mock"},
        "api":{"type":"openai-chat-completions","baseUrl":"https://mock.invalid/v1"}}})
}
pub fn is_mock(provider_id: &str) -> bool { provider_id == PROVIDER_ID }

/// Files the demo's sample repo needs (path relative to the repo root).
pub fn sample_repo_files() -> Vec<(&'static str, &'static str)> {
    vec![("hello.py", "def greet(name):\n    print(\"hello\", name)\n\ngreet(\"world\")\n"),
         ("README.md", "# Demo repo\n\nA tiny project for trying REEV.\n")]
}

pub struct MockModelClient {
    /// Absolute path of the demo repo (tools need absolute paths).
    pub root: String,
    pub chunk_delay: Duration,
    pub retry_delay: Duration,
    /// Turns whose `network-drop` already dropped once.
    dropped: std::sync::Mutex<std::collections::HashSet<String>>,
}
impl MockModelClient {
    pub fn new(root: &str) -> Self { Self { root: root.trim_end_matches('/').into(), chunk_delay: Duration::from_millis(40), retry_delay: Duration::from_millis(1200), dropped: Default::default() } }
    pub fn fast(root: &str) -> Self { Self { chunk_delay: Duration::ZERO, retry_delay: Duration::from_millis(5), ..Self::new(root) } }
}

fn call(id: &str, name: &str, input: serde_json::Value) -> ModelEvent { ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input }) }

/// Tool-result messages after the last user message (the step of the current turn) and the last user text.
fn step_of(req: &ModelRequest) -> (usize, String) {
    let last_user = req.messages.iter().rposition(|m| m.role == Role::User && m.kind.is_none() && m.parts.iter().any(|p| matches!(p, Part::Text { .. })));
    let from = last_user.map_or(0, |i| i + 1);
    let n = req.messages[from..].iter().filter(|m| m.parts.iter().any(|p| matches!(p, Part::ToolResult { .. }))).count();
    (n, last_user.map(|i| req.messages[i].text()).unwrap_or_default())
}

impl MockModelClient {
    fn say(&self, text: &str, cancel: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> bool {
        let chars: Vec<char> = text.chars().collect();
        for c in chars.chunks(6) {
            if cancel.load(Ordering::SeqCst) { return false; }
            emit(ModelEvent::Text(c.iter().collect()));
            if !self.chunk_delay.is_zero() { std::thread::sleep(self.chunk_delay); }
        }
        true
    }
    fn nap(&self, d: Duration, cancel: &Cancel) -> bool {
        let end = std::time::Instant::now() + d;
        while std::time::Instant::now() < end { if cancel.load(Ordering::SeqCst) { return false; } std::thread::sleep(Duration::from_millis(10).min(d)); }
        true
    }
}

impl ModelClient for MockModelClient {
        fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, req: &ModelRequest, cancel: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        if cancel.load(Ordering::SeqCst) { return Ok(StopReason::Cancelled); }
        let model = req.model_selection.as_ref().and_then(|s| s["modelId"].as_str()).map(String::from).or_else(|| req.model.clone()).unwrap_or_default();
        let model = model.rsplit(['/', ':']).next().unwrap_or("").to_string();
        let (step, _user) = step_of(req);
        let root = &self.root;
        let usage = |emit: &mut dyn FnMut(ModelEvent), i: u64, o: u64, c: u64| emit(ModelEvent::Usage(Usage { input_tokens: i, output_tokens: o, cache_read_tokens: c, reasoning_tokens: 0, cache_creation: 0 }));
        let tool_turn = |emit: &mut dyn FnMut(ModelEvent), intro: &str, calls: Vec<ModelEvent>| -> StopReason {
            if !intro.is_empty() { emit(ModelEvent::Text(intro.into())); }
            for c in calls { emit(c); }
            usage(emit, 400, 60, 300);
            StopReason::ToolUse
        };
        let done = |this: &Self, emit: &mut dyn FnMut(ModelEvent), text: &str| -> Result<StopReason, ModelError> {
            if !this.say(text, cancel, emit) { return Ok(StopReason::Cancelled); }
            usage(emit, 120, 40, 500);
            Ok(StopReason::EndTurn)
        };
        match (model.as_str(), step) {
            ("hello-stream", _) => done(self, emit, "أهلاً بيك في REEV! ده رد تجريبي من الـ mock provider. Hello from the demo model, no key needed."),
            ("edit-file-with-diff", 0) => Ok(tool_turn(emit, "هقرا الملف الأول. ", vec![call("mock-read", "Read", json!({"file_path":format!("{root}/hello.py")}))])),
            ("edit-file-with-diff", 1) => Ok(tool_turn(emit, "هعدّل التحية. ", vec![call("mock-edit", "Edit", json!({"file_path":format!("{root}/hello.py"),
                "old_string":"print(\"hello\", name)","new_string":"print(\"مرحبا\", name)"}))])),
            ("edit-file-with-diff", _) => done(self, emit, "تمام، عدّلت hello.py وغيّرت التحية. Edited hello.py."),
            ("permission-prompt", 0) => Ok(tool_turn(emit, "محتاج أنشئ ملف في المشروع. ", vec![call("mock-bash", "Bash", json!({"command":format!("touch '{root}/demo-permission.txt'"),"description":"Create a marker file"}))])),
            ("permission-prompt", _) => done(self, emit, "تم. Created demo-permission.txt."),
            ("subagent-fan-out", 0) => Ok(tool_turn(emit, "هقسّم الشغل على ٣ مساعدين. ", (1..=3).map(|i| call(&format!("mock-task-{i}"), "Task",
                json!({"description":format!("Subtask {i}"),"prompt":format!("Inspect part {i} of the demo repo and report in one line."),"subagent_type":"general-purpose"}))).collect())),
            ("subagent-fan-out", _) => done(self, emit, "المساعدين الثلاثة خلصوا. All three subagents finished."),
            ("long-terminal-command", 0) => Ok(tool_turn(emit, "هشغّل أمر طويل. ", vec![call("mock-long", "Bash", json!({"command":"for i in $(seq 1 20); do echo \"line $i\"; sleep 0.2; done","description":"Print 20 lines slowly","timeout":30000}))])),
            ("long-terminal-command", _) => done(self, emit, "الأمر خلص. The command finished."),
            ("429-then-retry", _) => {
                emit(ModelEvent::Reasoning("Provider answered 429 (rate limited). Retrying in a moment.".into()));
                if !self.nap(self.retry_delay, cancel) { return Ok(StopReason::Cancelled); }
                done(self, emit, "رجعت تاني بعد ما الـ provider رد 429. Recovered after 1 retry.")
            }
            ("long-stream", _) => {
                let para = "ده فقرة طويلة بتتبعت على دفعات صغيرة عشان نجرب التمرير والعرض من اليمين للشمال. This paragraph keeps streaming so the UI can be tested while text arrives. ";
                let text: String = (1..=18).map(|i| format!("{i}. {para}")).collect();
                if !self.say(&text, cancel, emit) { return Ok(StopReason::Cancelled); }
                usage(emit, 150, 900, 600);
                Ok(StopReason::EndTurn)
            }
            ("quota-error", _) => Err(ModelError { kind: "rate_limited".into(), retryable: false,
                message: "Usage limit reached for 5 hour. Your limit will reset at 2999-01-01 00:00:00".into() }),
            ("network-drop", _) => {
                let key = format!("{}:{}:{}", req.messages.len(), _user, step);
                let first = self.dropped.lock().unwrap_or_else(|e| e.into_inner()).insert(key);
                if first {
                    if !self.say("بدأت أرد، بس الاتصال هيقطع دلوقتي. Starting to answer, then the connection will drop", cancel, emit) { return Ok(StopReason::Cancelled); }
                    return Err(ModelError { kind: "network".into(), retryable: true, message: "connection reset by peer (mock)".into() });
                }
                done(self, emit, "رجع الاتصال وكملت الرد كامل. Connection is back and the answer is complete.")
            }
            ("context-overflow", _) => {
                if req.messages.iter().any(|m| m.kind.as_deref() == Some("compactSummary")) { return done(self, emit, "بعد الضغط دخل السياق. Fits after compaction."); }
                Err(ModelError { kind: "context_overflow".into(), message: "prompt is too long (mock)".into(), retryable: false })
            }
            (m, _) => Err(ModelError { kind: "config".into(), message: format!("unknown mock script {m:?}; use one of {}", SCRIPTS.join(", ")), retryable: false }),
        }
    }
}

/// Scenario pack for the emulator and QA: what each script does and what the UI should show. Machine readable.
pub fn scenario_pack() -> serde_json::Value {
    json!({"provider":PROVIDER_ID,"scenarios":[
        {"model":"hello-stream","turns":1,"expect":{"stop":"end_turn","text":"bilingual greeting","toolCalls":[]}},
        {"model":"edit-file-with-diff","turns":3,"expect":{"toolCalls":["Read","Edit"],"ui":"diff card","stop":"end_turn"}},
        {"model":"permission-prompt","turns":2,"expect":{"toolCalls":["Bash"],"ui":"permission prompt","stop":"end_turn"}},
        {"model":"subagent-fan-out","turns":2,"expect":{"toolCalls":["Task","Task","Task"],"ui":"3 parallel subagents"}},
        {"model":"long-terminal-command","turns":2,"expect":{"toolCalls":["Bash"],"ui":"streaming terminal output for about 4 s"}},
        {"model":"long-stream","turns":1,"expect":{"stop":"end_turn","minChars":2500,"ui":"long RTL/LTR stream, cancel mid-way gives stop cancelled"}},
        {"model":"429-then-retry","turns":1,"expect":{"stop":"end_turn","ui":"reasoning note about 429, then answer"}},
        {"model":"quota-error","turns":1,"expect":{"error":{"kind":"rate_limited","retryable":false},"ui":"plan limit banner (usage.quota)"}},
        {"model":"network-drop","turns":1,"expect":{"firstCall":{"error":{"kind":"network","retryable":true},"partialText":true},"secondCall":{"stop":"end_turn"},"ui":"partial text kept, error row, retry completes"}},
        {"model":"context-overflow","turns":1,"expect":{"error":{"kind":"context_overflow"},"afterCompaction":"answers","ui":"compaction card then answer"}}]})
}
