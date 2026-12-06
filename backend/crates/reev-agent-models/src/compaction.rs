//! Background compaction that protects the prompt cache.
//!
//! A compaction rewrites the head of the conversation, so it always costs one cache miss. The goal is to make that
//! miss rare, cheap and invisible:
//! * the summary is computed in the background once usage passes a soft threshold (no stall at the hard threshold);
//! * it is applied only when needed (hard threshold) or when the cache is cold anyway (idle longer than the cache TTL),
//!   so the miss is not paid twice;
//! * the summarizer sees the previous summary as part of the history, so summaries chain instead of piling up;
//! * the retained tail and everything appended later keeps a stable prefix.
//!
//! The produced message has the shape the core engine stores (`kind = compactSummary`, `keep_from`).
use reev_agent_core::traits::{ModelClient, ModelEvent, ModelRequest};
use reev_agent_core::types::{Cancel, Message, Role};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub const COMPACT_PROMPT: &str = "Summarize the conversation so far so work can continue from the summary alone. Keep: the user's goals, decisions, file paths, commands run, errors and open tasks. Reply in the language the user used (for example Arabic). Output only the summary.";

/// Which prompt the background summarizer sends. `true` is the reference `buildCompactPrompt`, the same prompt
/// the blocking path uses, because this is the path that runs for every user on the app: the one-line
/// `COMPACT_PROMPT` collapses the user's mid-session corrections into a single "goals" line and has no clause
/// for preserving constraints verbatim. Set to `false` for a one-line revert.
pub const SUMMARIZER_USES_REFERENCE_PROMPT: bool = true;

/// The summary instruction as a message. `kind` is set because the instruction is not something the user said:
/// anything that indexes user turns (history retrieval, the session index) must never see it as history.
fn compact_instruction() -> Message {
    let text = if SUMMARIZER_USES_REFERENCE_PROMPT { reev_agent_core::compact_prompt::compact_prompt(None) } else { COMPACT_PROMPT.to_string() };
    let mut m = Message::user(&text, None);
    m.kind = Some("compactPrompt".into());
    m
}

pub trait Summarizer: Send + Sync {
    /// Summarize `msgs` (which may start with an earlier compaction summary).
    fn summarize(&self, msgs: &[Message], cancel: &Cancel) -> Result<String, String>;
    /// Same, reusing the session's request shape (system, tools, selection, thinking level) so the call shares the
    /// cached prefix of the turn requests. Default: ignore the template.
    fn summarize_with(&self, _template: Option<&ModelRequest>, msgs: &[Message], cancel: &Cancel) -> Result<String, String> { self.summarize(msgs, cancel) }
}

/// Summarizes through a model client (use the cheap route: no tools, reasoning off).
pub struct ModelSummarizer {
    pub client: Arc<dyn ModelClient>,
    pub model: Option<String>,
    pub system: Option<String>,
}
impl Summarizer for ModelSummarizer {
    fn summarize(&self, msgs: &[Message], cancel: &Cancel) -> Result<String, String> {
        let mut m = msgs.to_vec();
        m.push(compact_instruction());
        let req = ModelRequest { session_id: None, model: self.model.clone(), model_selection: None, thought_level: Some("disabled".into()), system: self.system.clone(), messages: m.into(), tools: vec![] };
        let mut out = String::new();
        self.client.stream(&req, cancel, &mut |ev| if let ModelEvent::Text(t) = ev { out.push_str(&t) }).map_err(|e| e.to_string())?;
        let out = reev_agent_core::compact_prompt::format_compact_summary(&out);
        if out.is_empty() { Err("empty summary".into()) } else { Ok(out) }
    }
    fn summarize_with(&self, template: Option<&ModelRequest>, msgs: &[Message], cancel: &Cancel) -> Result<String, String> {
        let Some(t) = template else { return self.summarize(msgs, cancel) };
        let mut m = msgs.to_vec();
        m.push(compact_instruction());
        let mut sel = t.model_selection.clone().filter(|v| v.is_object());
        if let Some(v) = sel.as_mut() {
            if !v.get("options").is_some_and(|o| o.is_object()) { v["options"] = serde_json::json!({}); }
            v["options"]["toolChoice"] = serde_json::json!("none");
        }
        let req = ModelRequest { session_id: None, model: t.model.clone(), model_selection: sel, thought_level: t.thought_level.clone(), system: t.system.clone(), messages: m.into(), tools: t.tools.clone() };
        let mut out = String::new();
        self.client.stream(&req, cancel, &mut |ev| if let ModelEvent::Text(t) = ev { out.push_str(&t) }).map_err(|e| e.to_string())?;
        let out = reev_agent_core::compact_prompt::format_compact_summary(&out);
        if out.is_empty() { Err("empty summary".into()) } else { Ok(out) }
    }
}

#[derive(Debug, Clone)]
pub struct CompactionConfig {
    /// Start summarizing in the background at this percent of the context window.
    pub soft_pct: usize,
    /// Apply no later than this percent.
    pub hard_pct: usize,
    /// Apply early when the provider cache is already cold (idle >= `cache_ttl_ms`) and usage is at least this percent.
    pub idle_pct: usize,
    pub cache_ttl_ms: u64,
    /// Most recent user turns kept verbatim.
    pub keep_turns: usize,
}
impl Default for CompactionConfig {
    fn default() -> Self { Self { soft_pct: 60, hard_pct: 80, idle_pct: 35, cache_ttl_ms: 5 * 60_000, keep_turns: 1 } }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CompactionState { Idle, Running, Ready, Failed(String) }

struct Job {
    /// Ids of the messages the summary covers (a prefix of the model view).
    covered: Vec<String>,
    state: CompactionState,
    summary: String,
    cancel: Cancel,
}

pub struct BackgroundCompactor {
    summarizer: Arc<dyn Summarizer>,
    pub cfg: CompactionConfig,
    job: Arc<Mutex<Option<Job>>>,
    last_activity_ms: Mutex<u64>,
    template: Mutex<Option<ModelRequest>>,
}

/// Index of the user message that starts the kept tail (never splits a tool call from its result).
pub fn tail_cut(view: &[Message], keep_turns: usize) -> Option<usize> {
    let users: Vec<usize> = view.iter().enumerate().filter(|(_, m)| m.role == Role::User && m.kind.is_none() && !m.text().is_empty()).map(|(i, _)| i).collect();
    let k = keep_turns.max(1);
    (users.len() > k).then(|| users[users.len() - k])
}

impl BackgroundCompactor {
    pub fn new(summarizer: Arc<dyn Summarizer>, cfg: CompactionConfig) -> Self {
        Self { summarizer, cfg, job: Default::default(), last_activity_ms: Mutex::new(0), template: Default::default() }
    }
    /// Call whenever a model request is sent (resets the idle clock).
    #[cfg(test)]
    fn set_template_for_test(&self, t: ModelRequest) { *self.template.lock().unwrap() = Some(t); }
    pub fn note_activity(&self, now_ms: u64) { *self.last_activity_ms.lock().unwrap_or_else(|e| e.into_inner()) = now_ms; }
    pub fn state(&self) -> CompactionState { self.job.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|j| j.state.clone()).unwrap_or(CompactionState::Idle) }
    /// Cancel any running summarization and drop the result (session closed, user edited history).
    pub fn reset(&self) {
        if let Some(j) = self.job.lock().unwrap_or_else(|e| e.into_inner()).take() { j.cancel.store(true, Ordering::SeqCst); }
    }

    /// Drive the compactor with the current model view and the last measured prompt size.
    /// Returns the summary message to append when a compaction is due and ready.
    pub fn poll(&self, view: &[Message], prompt_tokens: u64, window: u64, now_ms: u64) -> Option<Message> {
        if window == 0 { return None; }
        let pct = (prompt_tokens.saturating_mul(100) / window) as usize;
        let idle = now_ms.saturating_sub(*self.last_activity_ms.lock().unwrap_or_else(|e| e.into_inner())) >= self.cfg.cache_ttl_ms;
        let cut = tail_cut(view, self.cfg.keep_turns);
        // validate / consume an existing job
        {
            let mut g = self.job.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(j) = g.as_ref() {
                let n = j.covered.len();
                let valid = n <= view.len() && view[..n].iter().zip(&j.covered).all(|(m, id)| &m.id == id);
                if !valid { if let Some(j) = g.take() { j.cancel.store(true, Ordering::SeqCst); } }
                else if j.state == CompactionState::Ready {
                    let due = pct >= self.cfg.hard_pct || (idle && pct >= self.cfg.idle_pct);
                    if due && n < view.len() {
                        let j = g.take().unwrap();
                        let mut m = Message::user(&format!("[Conversation summary]\n{}", j.summary), None);
                        m.kind = Some("compactSummary".into());
                        m.keep_from = Some(view[n].id.clone());
                        return Some(m);
                    }
                    return None;
                } else if matches!(j.state, CompactionState::Failed(_)) {
                    // retry later with fresh data
                    *g = None;
                } else { return None; } // running
            }
        }
        let cut = cut?;
        if pct < self.cfg.soft_pct && !(idle && pct >= self.cfg.idle_pct) { return None; }
        if cut == 0 { return None; }
        let covered: Vec<String> = view[..cut].iter().map(|m| m.id.clone()).collect();
        let msgs: Vec<Message> = view[..cut].to_vec();
        let cancel: Cancel = Arc::new(AtomicBool::new(false));
        *self.job.lock().unwrap_or_else(|e| e.into_inner()) = Some(Job { covered: covered.clone(), state: CompactionState::Running, summary: String::new(), cancel: cancel.clone() });
        let job = self.job.clone();
        let summ = self.summarizer.clone();
        let template = self.template.lock().unwrap_or_else(|e| e.into_inner()).clone();
        std::thread::spawn(move || {
            let r = summ.summarize_with(template.as_ref(), &msgs, &cancel);
            let mut g = job.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(j) = g.as_mut().filter(|j| j.covered == covered && !cancel.load(Ordering::SeqCst)) {
                match r { Ok(s) => { j.summary = s; j.state = CompactionState::Ready } Err(e) => j.state = CompactionState::Failed(e) }
            }
        });
        None
    }
    /// Test/host helper: block until the background job is no longer running.
    pub fn wait_idle(&self, timeout: std::time::Duration) -> bool {
        let t = std::time::Instant::now();
        while t.elapsed() < timeout {
            if self.state() != CompactionState::Running { return true; }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        false
    }
}

impl reev_agent_core::traits::TurnCompactor for BackgroundCompactor {
    fn note_activity(&self, now_ms: u64) {
        BackgroundCompactor::note_activity(self, now_ms)
    }
    fn poll(&self, view: &[Message], prompt_tokens: u64, window: u64, now_ms: u64) -> Option<Message> {
        BackgroundCompactor::poll(self, view, prompt_tokens, window, now_ms)
    }
    fn set_request_template(&self, t: ModelRequest) { *self.template.lock().unwrap_or_else(|e| e.into_inner()) = Some(t); }
    fn reset(&self) {
        BackgroundCompactor::reset(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reev_agent_core::types::Part;
    struct Fake(Mutex<usize>);
    impl Summarizer for Fake {
        fn summarize(&self, msgs: &[Message], _: &Cancel) -> Result<String, String> { *self.0.lock().unwrap() += 1; Ok(format!("summary of {} messages", msgs.len())) }
    }
    fn convo(n: usize) -> Vec<Message> {
        let mut v = vec![];
        for i in 0..n {
            v.push(Message::user(&format!("question {i}"), None));
            let mut a = Message::user("", None);
            a.role = Role::Assistant;
            a.parts = vec![Part::Text { text: format!("answer {i}") }];
            v.push(a);
        }
        v
    }
    struct Cap(Mutex<Vec<ModelRequest>>);
    impl ModelClient for Cap {
        fn stream_timeout_ms(&self) -> Option<u64> { None }
        fn stream(&self, req: &ModelRequest, _: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<reev_agent_core::traits::StopReason, reev_agent_core::traits::ModelError> {
            self.0.lock().unwrap().push(req.clone());
            emit(ModelEvent::Text("ملخص".into()));
            Ok(reev_agent_core::traits::StopReason::EndTurn)
        }
    }
    #[test]
    fn background_summary_reuses_the_turn_request_shape() {
        let cap = Arc::new(Cap(Mutex::new(vec![])));
        let c = BackgroundCompactor::new(Arc::new(ModelSummarizer { client: cap.clone(), model: None, system: None }), CompactionConfig::default());
        let spec = reev_agent_core::types::ToolSpec { name: "Read".into(), description: "d".into(), input_schema: serde_json::json!({"type":"object"}) };
        c.set_template_for_test(ModelRequest { session_id: None, model: Some("m".into()), model_selection: Some(serde_json::json!({"providerId":"p","modelId":"m","options":{"effort":"high"}})), thought_level: Some("high".into()), system: Some("SYS".into()), messages: vec![].into(), tools: vec![spec.clone()] });
        c.note_activity(1_000);
        let v = convo(6);
        c.poll(&v, 700, 1000, 1_500);
        assert!(c.wait_idle(std::time::Duration::from_secs(5)));
        let r = cap.0.lock().unwrap()[0].clone();
        assert_eq!((r.system.as_deref(), r.thought_level.as_deref(), r.tools.len()), (Some("SYS"), Some("high"), 1));
        assert_eq!(r.model_selection.as_ref().unwrap()["options"]["toolChoice"], "none");
        assert_eq!(r.model_selection.as_ref().unwrap()["options"]["effort"], "high");
        assert_eq!(r.messages[0].text(), "question 0");
    }
    #[test]
    fn precomputes_in_background_and_applies_only_when_due() {
        let f = Arc::new(Fake(Mutex::new(0)));
        let c = BackgroundCompactor::new(f.clone(), CompactionConfig::default());
        let v = convo(6);
        c.note_activity(1_000);
        // below soft: nothing
        assert!(c.poll(&v, 100, 1000, 1_500).is_none());
        assert_eq!(c.state(), CompactionState::Idle);
        // soft threshold: summarizing starts, nothing applied yet
        assert!(c.poll(&v, 650, 1000, 1_500).is_none());
        assert!(c.wait_idle(std::time::Duration::from_secs(2)));
        assert_eq!(c.state(), CompactionState::Ready);
        // still below hard and not idle: keep waiting (cache prefix untouched)
        assert!(c.poll(&v, 700, 1000, 2_000).is_none());
        assert_eq!(*f.0.lock().unwrap(), 1);
        // hard threshold: applied instantly from the precomputed summary
        let mut v2 = v.clone();
        v2.extend(convo(1));
        let m = c.poll(&v2, 850, 1000, 3_000).expect("due");
        assert_eq!(m.kind.as_deref(), Some("compactSummary"));
        assert!(m.text().contains("summary of 10 messages"), "{}", m.text());
        assert_eq!(m.keep_from.as_deref(), Some(v2[10].id.as_str()));
        assert_eq!(c.state(), CompactionState::Idle);
    }
    #[test]
    fn idle_cache_applies_early_and_stale_jobs_are_dropped() {
        let f = Arc::new(Fake(Mutex::new(0)));
        let c = BackgroundCompactor::new(f, CompactionConfig::default());
        let v = convo(6);
        c.note_activity(0);
        assert!(c.poll(&v, 650, 1000, 10).is_none());
        c.wait_idle(std::time::Duration::from_secs(2));
        // 6 minutes later the cache is cold anyway: compact at 40%
        let m = c.poll(&v, 400, 1000, 6 * 60_000).expect("idle compaction");
        assert!(m.kind.is_some());
        // a job whose covered messages changed is dropped, not applied
        assert!(c.poll(&v, 650, 1000, 6 * 60_000 + 1).is_none());
        c.wait_idle(std::time::Duration::from_secs(2));
        let mut other = convo(6);
        other[0].id = "different".into();
        assert!(c.poll(&other, 900, 1000, 6 * 60_000 + 2).is_none());
        // the stale summary was discarded and a fresh job started for the changed history
        assert!(c.wait_idle(std::time::Duration::from_secs(2)));
        assert_eq!(c.state(), CompactionState::Ready);
    }
    #[test]
    fn tail_cut_keeps_last_turns() {
        let v = convo(4);
        assert_eq!(tail_cut(&v, 1), Some(6));
        assert_eq!(tail_cut(&v, 2), Some(4));
        assert_eq!(tail_cut(&v, 4), None);
    }
}
