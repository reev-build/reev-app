//! Per-session file change tracker and task change summary
//! (ports of `fileChangeTracker.ts`, `taskChangeSummary.ts::buildTaskChangeSummary`, `lineChangeStat.ts`).
//!
//! Per turn, the first `before` and the last `after` of each file are kept (insertion order preserved).
//! Rewind computes what to restore; the summary aggregates first-before / last-after across turns.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileSnapshot {
    pub path: String,
    pub before_content: Option<String>,
    pub after_content: String,
    pub write_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileState {
    Applied,
    Reverted,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnFileChanges {
    pub turn_index: i64,
    pub snapshots: Vec<FileSnapshot>,
    #[serde(default = "applied")]
    pub file_state: FileState,
}
fn applied() -> FileState {
    FileState::Applied
}

#[derive(Debug, Clone, Default)]
pub struct FileChangeTracker {
    turns: Vec<TurnFileChanges>,
    current: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChangedFile {
    pub path: String,
    pub original: Option<String>,
    pub finalc: String,
}

impl FileChangeTracker {
    pub fn new() -> Self {
        Self { turns: vec![], current: -1 }
    }

    pub fn new_turn(&mut self) -> i64 {
        self.current += 1;
        self.turns.push(TurnFileChanges { turn_index: self.current, snapshots: vec![], file_state: FileState::Applied });
        self.current
    }

    pub fn record(&mut self, path: &str, before: Option<&str>, after: &str) {
        if self.current < 0 {
            self.new_turn();
        }
        let t = self.turns.last_mut().expect("turn exists");
        if let Some(e) = t.snapshots.iter_mut().find(|s| s.path == path) {
            e.after_content = after.to_string();
            e.write_count += 1;
        } else {
            t.snapshots.push(FileSnapshot { path: path.into(), before_content: before.map(String::from), after_content: after.into(), write_count: 1 });
        }
    }

    pub fn changes_for_turn(&self, turn: i64) -> Vec<FileSnapshot> {
        self.turns.iter().find(|t| t.turn_index == turn).map(|t| t.snapshots.clone()).unwrap_or_default()
    }
    pub fn file_state_for_turn(&self, turn: i64) -> FileState {
        self.turns.iter().find(|t| t.turn_index == turn).map(|t| t.file_state).unwrap_or(FileState::Applied)
    }
    pub fn set_file_state_for_turn(&mut self, turn: i64, st: FileState) {
        if let Some(t) = self.turns.iter_mut().find(|t| t.turn_index == turn) {
            t.file_state = st;
        }
    }
    /// Changes of turns strictly after `turn`, oldest turn first.
    pub fn changes_after_turn(&self, turn: i64) -> Vec<FileSnapshot> {
        self.turns.iter().filter(|t| t.turn_index > turn).flat_map(|t| t.snapshots.clone()).collect()
    }

    /// What each file must be restored to for a rewind to `to_turn` (None = delete the file). Ordered by
    /// first appearance walking from the newest turn back, as the original Map does.
    pub fn rewind_operations(&self, to_turn: i64) -> Vec<(String, Option<String>)> {
        let mut ops: Vec<(String, Option<String>)> = vec![];
        fn set(ops: &mut Vec<(String, Option<String>)>, p: &str, v: Option<String>) {
            if let Some(e) = ops.iter_mut().find(|e| e.0 == p) {
                e.1 = v;
            } else {
                ops.push((p.to_string(), v));
            }
        }
        for t in self.turns.iter().rev() {
            if t.turn_index <= to_turn {
                break;
            }
            for s in &t.snapshots {
                set(&mut ops, &s.path, s.before_content.clone());
            }
        }
        for t in &self.turns {
            if t.turn_index > to_turn {
                break;
            }
            for s in &t.snapshots {
                if let Some(e) = ops.iter_mut().find(|e| e.0 == s.path) {
                    e.1 = Some(s.after_content.clone());
                }
            }
        }
        ops
    }

    pub fn all_changed_files(&self) -> Vec<ChangedFile> {
        let mut r: Vec<ChangedFile> = vec![];
        for t in &self.turns {
            for s in &t.snapshots {
                match r.iter_mut().find(|c| c.path == s.path) {
                    Some(c) => c.finalc = s.after_content.clone(),
                    None => r.push(ChangedFile { path: s.path.clone(), original: s.before_content.clone(), finalc: s.after_content.clone() }),
                }
            }
        }
        r
    }

    pub fn current_turn_index(&self) -> i64 {
        self.current
    }
    /// For imported history without file changes: move the cursor up (never down).
    pub fn restore_current_turn_index(&mut self, turn: i64) {
        self.current = self.current.max(turn);
    }
    pub fn turn_count(&self) -> usize {
        self.turns.len()
    }
    pub fn serialize(&self) -> Vec<TurnFileChanges> {
        self.turns.clone()
    }
    pub fn deserialize(data: Vec<TurnFileChanges>) -> Self {
        let current = data.last().map(|t| t.turn_index).unwrap_or(-1);
        Self { turns: data, current }
    }
    pub fn to_json(&self) -> Value {
        serde_json::to_value(&self.turns).unwrap_or(json!([]))
    }
    pub fn from_json(v: &Value) -> Self {
        Self::deserialize(serde_json::from_value(v.clone()).unwrap_or_default())
    }
    pub fn truncate_after_turn(&mut self, turn: i64) {
        self.turns.retain(|t| t.turn_index <= turn);
        self.current = self.turns.last().map(|t| t.turn_index).unwrap_or(-1);
    }
}

// ---- line change stat (lineChangeStat.ts) ----

const MAX_LCS_CELLS: usize = 400_000;

fn logical_lines(c: Option<&str>) -> Vec<&str> {
    match c {
        None | Some("") => vec![],
        Some(c) => {
            let mut v: Vec<&str> = c.split('\n').collect();
            if v.last() == Some(&"") {
                v.pop();
            }
            v
        }
    }
}

/// (added, removed) real changed lines: common prefix/suffix trimmed, then line LCS; over 400k cells it falls
/// back to "everything changed" like the original.
pub fn line_change_stat(before: Option<&str>, after: &str) -> (usize, usize) {
    let b = logical_lines(before);
    let a = logical_lines(Some(after));
    let mut p = 0;
    while p < b.len() && p < a.len() && b[p] == a[p] {
        p += 1;
    }
    let (mut bt, mut at) = (b.len(), a.len());
    while bt > p && at > p && b[bt - 1] == a[at - 1] {
        bt -= 1;
        at -= 1;
    }
    let (tb, ta) = (&b[p..bt], &a[p..at]);
    if tb.is_empty() {
        return (ta.len(), 0);
    }
    if ta.is_empty() {
        return (0, tb.len());
    }
    if tb.len() * ta.len() > MAX_LCS_CELLS {
        return (ta.len(), tb.len());
    }
    let mut lcs = vec![0usize; ta.len() + 1];
    for i in 1..=tb.len() {
        let mut diag = 0;
        for j in 1..=ta.len() {
            let prev = lcs[j];
            lcs[j] = if tb[i - 1] == ta[j - 1] { diag + 1 } else { lcs[j].max(lcs[j - 1]) };
            diag = prev;
        }
    }
    let same = lcs[ta.len()];
    (ta.len() - same, tb.len() - same)
}

// ---- task change summary ----

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangedFileSummary {
    pub path: String,
    pub added: usize,
    pub removed: usize,
    pub write_count: u32,
    pub last_turn_index: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskChangeSummary {
    pub file_count: usize,
    pub added: usize,
    pub removed: usize,
    pub files: Vec<ChangedFileSummary>,
}

/// Aggregate across turns: first `before`, last `after`, summed writes, last turn index; files sorted by path.
/// None when nothing changed.
pub fn build_task_change_summary(turns: &[TurnFileChanges]) -> Option<TaskChangeSummary> {
    struct Agg {
        path: String,
        orig: Option<String>,
        fin: String,
        writes: u32,
        last: i64,
    }
    let mut m: Vec<Agg> = vec![];
    for t in turns {
        for s in &t.snapshots {
            match m.iter_mut().find(|a| a.path == s.path) {
                Some(a) => {
                    a.fin = s.after_content.clone();
                    a.writes += s.write_count;
                    a.last = t.turn_index;
                }
                None => m.push(Agg { path: s.path.clone(), orig: s.before_content.clone(), fin: s.after_content.clone(), writes: s.write_count, last: t.turn_index }),
            }
        }
    }
    if m.is_empty() {
        return None;
    }
    let (mut added, mut removed) = (0, 0);
    let mut files: Vec<ChangedFileSummary> = m
        .iter()
        .map(|a| {
            let (ad, rm) = line_change_stat(a.orig.as_deref(), &a.fin);
            added += ad;
            removed += rm;
            ChangedFileSummary { path: a.path.clone(), added: ad, removed: rm, write_count: a.writes, last_turn_index: a.last }
        })
        .collect();
    files.sort_by(|l, r| l.path.cmp(&r.path));
    Some(TaskChangeSummary { file_count: files.len(), added, removed, files })
}

/// Path relative to the workspace (slash-normalised, case-insensitive prefix fallback); absolute path if outside.
pub fn to_workspace_relative_path(workspace: &str, file: &str) -> String {
    let ws = workspace.replace('\\', "/");
    let ws = ws.trim_end_matches('/');
    let f = file.replace('\\', "/");
    let leaf = || f.trim_end_matches('/').rsplit('/').next().unwrap_or(&f).to_string();
    if f == ws {
        return leaf();
    }
    let prefix = format!("{ws}/");
    if let Some(r) = f.strip_prefix(&prefix) {
        return if r.is_empty() { leaf() } else { r.to_string() };
    }
    if f.to_lowercase().starts_with(&prefix.to_lowercase()) && f.is_char_boundary(prefix.len()) {
        let r = &f[prefix.len()..];
        return if r.is_empty() { leaf() } else { r.to_string() };
    }
    f
}

/// "src/a.rs +3 -1" (stat parts only when non-zero).
pub fn changed_file_label(workspace: &str, f: &ChangedFileSummary) -> String {
    let rel = to_workspace_relative_path(workspace, &f.path);
    let mut parts = vec![];
    if f.added > 0 {
        parts.push(format!("+{}", f.added));
    }
    if f.removed > 0 {
        parts.push(format!("-{}", f.removed));
    }
    if parts.is_empty() {
        rel
    } else {
        format!("{rel} {}", parts.join(" "))
    }
}

// ---- persisted per-session change summary ----

/// File name of the summary persisted inside a session's directory (`<sessions_root>/<session_id>/`).
pub const CHANGES_FILE: &str = "changes.json";

/// A file that changed but whose content was too large to diff. It is counted in `file_count` and left out of
/// `files`, so a reader can say why there is no diff instead of drawing an empty one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverCapFile {
    pub path: String,
    pub size: u64,
}

/// What one session's file edits amount to, as persisted next to its transcript.
///
/// Mirrors the legacy store's session columns `summary_additions` / `summary_deletions` / `summary_files`
/// (`reev-data/src/clistore.rs:51-54`) and adds the per-file detail and the over-cap list.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionChanges {
    pub file_count: usize,
    pub added: usize,
    pub removed: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<ChangedFileSummary>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub over_cap: Vec<OverCapFile>,
}

impl SessionChanges {
    /// Aggregate the tracker's turns. Over-cap files are counted, never diffed. `None` when nothing changed, so an
    /// absent record means "no edits" rather than "a summary of zeroes".
    pub fn from_turns(turns: &[TurnFileChanges], over_cap: Vec<OverCapFile>) -> Option<Self> {
        let mut s = match build_task_change_summary(turns) {
            Some(t) => Self { file_count: t.file_count, added: t.added, removed: t.removed, files: t.files, over_cap: vec![] },
            None => Self::default(),
        };
        if !over_cap.is_empty() {
            s.file_count += over_cap.len();
            s.over_cap = over_cap;
        }
        if s.file_count == 0 {
            return None;
        }
        Some(s)
    }

    /// Write atomically: a temp file renamed over the old one, so a kill mid-write leaves one summary or the other.
    pub fn write(&self, dir: &std::path::Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let body = serde_json::to_vec(self).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let tmp = dir.join(format!("{CHANGES_FILE}.tmp"));
        std::fs::write(&tmp, &body)?;
        std::fs::rename(&tmp, dir.join(CHANGES_FILE))
    }

    /// Read a persisted summary. `None` when the session recorded none.
    pub fn read(dir: &std::path::Path) -> Option<Self> {
        let body = std::fs::read(dir.join(CHANGES_FILE)).ok()?;
        serde_json::from_slice(&body).ok()
    }
}
