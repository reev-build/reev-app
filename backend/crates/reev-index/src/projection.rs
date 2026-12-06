use crate::types::*;
use std::collections::HashMap;

const MAX_PREVIEW_UNITS: usize = 120;

/// Kind of a pending interaction as the CLI snapshot reports it. `WorkspaceHookReview` never
/// reaches the sidebar (it is shown by Hooks Settings).
#[derive(Debug, Clone, PartialEq)]
pub enum PendingKind {
    Permission,
    UserInput,
    WorkspaceHookReview,
}
#[derive(Debug, Clone, PartialEq)]
pub struct PendingFact {
    pub interaction_id: String,
    pub kind: PendingKind,
    /// `payload.toolName` when the payload carries one. `None` also covers a trimmed snapshot with no payload.
    pub tool_name: Option<String>,
    /// False for trimmed snapshots whose pending interaction lacks its payload (TS: no head is emitted).
    pub has_payload: bool,
    pub auto_resolution: Option<AutoResolution>,
}

/// The ConversationSnapshot fields `deriveSessionSummary` reads (the CLI owns the snapshot).
#[derive(Debug, Clone, PartialEq)]
pub struct ConversationFacts {
    pub session_id: String,
    pub title: String,
    pub title_source: TitleSource,
    pub phase: SessionPhase,
    pub session_ended: bool,
    /// any backgroundWorks[].status == "running"
    pub has_background_work: bool,
    /// result of the CLI-side deriveSessionWorkflowActivity (None when absent)
    pub workflow_activity: Option<serde_json::Value>,
    pub pending: Vec<PendingFact>,
    pub goal_status: Option<GoalStatus>,
    /// Persisted file-change totals for this session (read by the host from the session's directory).
    pub change_summary: Option<ChangeSummary>,
    /// text of the LAST assistantText row whose text is non-blank (`trim().length > 0`)
    pub last_assistant_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SummaryExtra {
    pub created_at: Timestamp,
    pub last_activity_at: Timestamp,
    pub last_outcome: Option<LastOutcome>,
    pub parent_session_id: Option<String>,
    pub pinned: bool,
    pub archived: bool,
}
impl SummaryExtra {
    pub fn new(created_at: i64, last_activity_at: i64) -> Self {
        Self { created_at: created_at.into(), last_activity_at: last_activity_at.into(), last_outcome: None, parent_session_id: None, pinned: false, archived: false }
    }
}

/// `String.prototype.slice(0, 120)` counts UTF-16 units. A cut that would split a surrogate pair
/// keeps the whole pair out (JS would leave a lone surrogate, which JSON cannot carry faithfully).
fn slice_utf16(text: &str, max_units: usize) -> String {
    let mut units = 0usize;
    let mut out = String::new();
    for ch in text.chars() {
        let n = ch.len_utf16();
        if units + n > max_units {
            break;
        }
        units += n;
        out.push(ch);
    }
    out
}
fn js_trim_is_empty(s: &str) -> bool {
    s.trim().is_empty() // JS trim() and Rust trim() agree on Unicode White_Space for practical input
}

pub fn derive_session_summary(facts: &ConversationFacts, workspace_id: &str, extra: &SummaryExtra) -> SessionSummary {
    let preview = facts
        .last_assistant_text
        .as_ref()
        .filter(|t| !js_trim_is_empty(t))
        .map(|t| slice_utf16(t, MAX_PREVIEW_UNITS));
    let sidebar_pending = |k: &PendingKind| matches!(k, PendingKind::Permission | PendingKind::UserInput);
    let head = facts.pending.iter().find(|p| sidebar_pending(&p.kind));
    let permission_count = facts.pending.iter().filter(|p| p.kind == PendingKind::Permission).count() as u32;
    let user_input_count = facts.pending.iter().filter(|p| p.kind == PendingKind::UserInput).count() as u32;
    let pending_interaction = head.filter(|p| p.has_payload).map(|p| PendingInteractionHead {
        interaction_id: p.interaction_id.clone(),
        kind: if p.kind == PendingKind::Permission { InteractionKind::Permission } else { InteractionKind::UserInput },
        tool_name: p.tool_name.clone().filter(|n| !n.is_empty()),
        auto_resolution: p.auto_resolution.clone(),
    });
    SessionSummary {
        session_id: facts.session_id.clone(),
        workspace_id: workspace_id.to_string(),
        parent_session_id: extra.parent_session_id.clone().filter(|s| !s.is_empty()),
        title: facts.title.clone(),
        title_source: Some(facts.title_source),
        last_outcome: extra.last_outcome,
        phase: facts.phase,
        session_ended: facts.session_ended,
        has_background_work: facts.has_background_work,
        workflow_activity: facts.workflow_activity.clone(),
        pending_interaction,
        pending_interaction_summary: if permission_count > 0 || user_input_count > 0 {
            Some(PendingInteractionSummary { permission_count, user_input_count })
        } else {
            None
        },
        goal_status: facts.goal_status,
        change_summary: facts.change_summary.clone(),
        last_activity_at: extra.last_activity_at,
        last_assistant_preview: preview,
        created_at: extra.created_at,
        pinned: extra.pinned,
        archived: extra.archived,
        // Derived by whoever owns the sessions root; a projection built without one reports no paths rather than
        // guessing a directory.
        session_file_path: None,
        event_log_path: None,
    }
}

/// Reduction state of one workspace: Map<sessionId, SessionSummary> + upsert/remove deltas.
/// Insertion order is kept (JS Map semantics) so snapshots are stable.
#[derive(Debug)]
pub struct SessionsIndexProjection {
    pub workspace_id: String,
    pub log_epoch: String,
    order: Vec<String>,
    summaries: HashMap<String, SessionSummary>,
    /// The store root the two per-session paths are derived from. `None`: this projection reports no paths.
    sessions_root: Option<std::path::PathBuf>,
}

impl SessionsIndexProjection {
    pub fn new(workspace_id: impl Into<String>, log_epoch: impl Into<String>) -> Self {
        Self {
            workspace_id: workspace_id.into(),
            log_epoch: log_epoch.into(),
            order: vec![],
            summaries: HashMap::new(),
            sessions_root: None,
        }
    }

    /// Tell the projection where the session store lives, so every summary it emits carries that session's
    /// transcript and event-log paths. One place derives them; no summary stores them.
    pub fn set_sessions_root(&mut self, root: impl Into<std::path::PathBuf>) {
        self.sessions_root = Some(root.into());
    }

    fn put(&mut self, s: SessionSummary) {
        if !self.summaries.contains_key(&s.session_id) {
            self.order.push(s.session_id.clone());
        }
        self.summaries.insert(s.session_id.clone(), s);
    }

    pub fn upsert_from_conversation(&mut self, facts: &ConversationFacts, extra: &SummaryExtra) -> Vec<SessionsIndexDelta> {
        let mut summary = derive_session_summary(facts, &self.workspace_id, extra);
        if let Some(root) = self.sessions_root.as_ref() {
            let dir = root.join(&summary.session_id);
            summary.session_file_path = Some(dir.join("messages.jsonl").to_string_lossy().into_owned());
            summary.event_log_path = Some(dir.join("events.jsonl").to_string_lossy().into_owned());
        }
        if let Some(prev) = self.summaries.get(&summary.session_id) {
            // Downgrade defence (stored -> live window): stable fields of the store seed must
            // not be overwritten by cold-projection defaults.
            if prev.title_source == Some(TitleSource::Custom) && summary.title_source != Some(TitleSource::Custom) {
                summary.title = prev.title.clone();
                summary.title_source = prev.title_source;
            } else if summary.title.is_empty() && !prev.title.is_empty() {
                summary.title = prev.title.clone();
                summary.title_source = prev.title_source; // None keeps the "field absent" shape
            }
            if prev.created_at.0 > 0.0 && summary.created_at.0 > prev.created_at.0 {
                summary.created_at = prev.created_at;
            }
            if summary.last_assistant_preview.is_none() && prev.last_assistant_preview.is_some() {
                summary.last_assistant_preview = prev.last_assistant_preview.clone();
            }
            if summary.phase == SessionPhase::Draft && prev.phase != SessionPhase::Draft {
                summary.phase = prev.phase;
                summary.session_ended = prev.session_ended;
                if summary.goal_status.is_none() && prev.goal_status.is_some() {
                    summary.goal_status = prev.goal_status;
                }
            }
            if *prev == summary {
                return vec![];
            }
        }
        self.put(summary.clone());
        vec![SessionsIndexDelta::Upserted { session: summary }]
    }

    pub fn seed(&mut self, summary: SessionSummary) {
        self.put(summary);
    }

    /// Only fills a missing summary; never overwrites live/seed state.
    pub fn insert_seed_if_missing(&mut self, summary: SessionSummary) -> Vec<SessionsIndexDelta> {
        if self.summaries.contains_key(&summary.session_id) {
            return vec![];
        }
        self.put(summary.clone());
        vec![SessionsIndexDelta::Upserted { session: summary }]
    }

    pub fn remove(&mut self, session_id: &str) -> Vec<SessionsIndexDelta> {
        if self.summaries.remove(session_id).is_none() {
            return vec![];
        }
        self.order.retain(|s| s != session_id);
        vec![SessionsIndexDelta::Removed { session_id: session_id.to_string() }]
    }

    pub fn has(&self, session_id: &str) -> bool {
        self.summaries.contains_key(session_id)
    }

    pub fn get_snapshot(&self) -> SessionsIndexSnapshot {
        SessionsIndexSnapshot {
            protocol_version: 1,
            workspace_id: self.workspace_id.clone(),
            log_epoch: self.log_epoch.clone(),
            sessions: self.order.iter().filter_map(|id| self.summaries.get(id).cloned()).collect(),
        }
    }
}
