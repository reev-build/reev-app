//! Opt-in retrieval of older history for sessions that outgrew the context window.
//!
//! The engine never depends on the index crate: the host implements `HistoryContextProvider`
//! (the real one wraps `FtsIndex::build_history_context`) and sets it in `EngineConfig`.
//! The block is request-only: it is never stored, never part of the cached prefix, and is added
//! after the history (volatile last), once per user turn.

/// What the engine asks for. Mirrors `HistoryContextRequest` of reev-fts.
#[derive(Debug, Clone)]
pub struct HistoryContextQuery {
    pub session_id: String,
    /// The user's newest message, verbatim.
    pub query: String,
    /// Bytes reserved for history in the prompt.
    pub max_bytes: usize,
    /// Tail candidates before the budget cut.
    pub recent: usize,
}

pub trait HistoryContextProvider: Send + Sync {
    /// The compact block (`## Recent` / `## Related history`), or None when there is nothing to add.
    /// Errors are the host's to log; the engine just runs the turn without the block.
    fn history_context(&self, q: &HistoryContextQuery) -> Option<String>;
    /// Do any of these identifier-like tokens (paths, symbols) from the user turn occur in the session's
    /// indexed history? Host: a cheap FTS lookup. Default `true` (a token alone then counts as a reference).
    fn knows(&self, _session_id: &str, _tokens: &[String]) -> bool {
        true
    }
}

/// When the block is injected. The block is billed fresh on every request it appears in (it sits after the
/// cached prefix), so by default it only appears when the user turn points back at earlier content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryTrigger {
    /// every user turn once the history outgrew the window (old behaviour)
    Always,
    /// only when `references_earlier` says so (default)
    OnReference,
}

const REF_EN: [&str; 16] = ["earlier", "before", "previous", "previously", "last time", "we discussed", "you said", "i said", "remember", "recall", "as mentioned", "back when", "go back", "that file", "we did", "we wrote"];
const REF_AR: [&str; 18] = ["قبل", "سابق", "اللي فات", "فاتت", "قلنا", "قلت", "قلتلك", "فاكر", "افتكر", "ذكرت", "زي ما", "من الأول", "كتبناه", "عملناه", "الملف اللي", "رجع", "كما ذكرت", "تحدثنا"];

/// Identifier-like tokens: paths, `a.ext` filenames, snake_case, camelCase/PascalCase, backticked words.
pub fn identifier_tokens(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for raw in text.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')' | '"' | '\'' | '؟' | '،')) {
        let t = raw.trim_matches(|c: char| matches!(c, '`' | '.' | ':' | '?' | '!'));
        if t.chars().count() < 3 || !t.is_ascii() {
            continue;
        }
        let ext = t.rsplit_once('.').map(|(a, b)| !a.is_empty() && (1..=5).contains(&b.len()) && b.chars().all(|c| c.is_ascii_alphanumeric())).unwrap_or(false);
        let snake = t.contains('_') && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        let camel = t.chars().next().map_or(false, |c| c.is_ascii_alphabetic()) && t.chars().skip(1).any(|c| c.is_ascii_uppercase()) && t.chars().any(|c| c.is_ascii_lowercase()) && t.chars().all(|c| c.is_ascii_alphanumeric());
        if (t.contains('/') || ext || snake || camel || raw.starts_with('`')) && !out.iter().any(|x| x == t) {
            out.push(t.to_string());
        }
    }
    out
}

/// Keyword heuristic (no embeddings): the user turn refers back to earlier content.
pub fn references_earlier(query: &str) -> bool {
    let q = query.to_lowercase();
    REF_EN.iter().any(|k| q.contains(k)) || REF_AR.iter().any(|k| query.contains(k))
}

/// Default share of the window for the block (was 10: measured 1.4x to 2.2x cost at the cap).
pub const DEFAULT_BUDGET_PCT: usize = 3;

#[derive(Clone)]
pub struct HistoryContextCfg {
    pub provider: std::sync::Arc<dyn HistoryContextProvider>,
    /// Share of the context window (percent) given to the block. Bytes = window * 4 * pct / 100.
    pub budget_pct: usize,
    pub recent: usize,
    pub trigger: HistoryTrigger,
}

impl HistoryContextCfg {
    pub fn new(provider: std::sync::Arc<dyn HistoryContextProvider>) -> Self {
        Self { provider, budget_pct: DEFAULT_BUDGET_PCT, recent: 20, trigger: HistoryTrigger::OnReference }
    }
    pub fn with_budget_pct(mut self, pct: usize) -> Self {
        self.budget_pct = pct;
        self
    }
    pub fn always(mut self) -> Self {
        self.trigger = HistoryTrigger::Always;
        self
    }
    /// Should this user turn get the block? (`Always`, a reference phrase, or an identifier the index knows.)
    pub fn wants(&self, session_id: &str, query: &str) -> bool {
        match self.trigger {
            HistoryTrigger::Always => true,
            HistoryTrigger::OnReference => {
                references_earlier(query) || {
                    let t = identifier_tokens(query);
                    !t.is_empty() && self.provider.knows(session_id, &t)
                }
            }
        }
    }
}
