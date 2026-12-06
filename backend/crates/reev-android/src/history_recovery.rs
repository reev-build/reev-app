//! What the boot-time recovery paths did to the user's history, so the app can say it once.
//!
//! Two stores can be damaged by a kill mid-write and both have a tested recovery routine: the snapshot
//! index (rewind + review windows) and the FTS index (earlier-history retrieval). Opening them plainly
//! meant a torn file silently disabled the feature for the life of the install. This module records what
//! recovery did at boot; `describe()` is the one sentence the shell can show.
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    /// "snapshots" or "fts".
    pub store: &'static str,
    /// "none" | "restoredBackup" | "recreated".
    pub action: &'static str,
    /// Objects the store could no longer account for (marked lost).
    pub entries_lost: usize,
    pub reason: Option<String>,
}

fn notes() -> &'static Mutex<Vec<Note>> {
    static N: OnceLock<Mutex<Vec<Note>>> = OnceLock::new();
    N.get_or_init(|| Mutex::new(Vec::new()))
}

pub fn record(n: Note) {
    if n.action != "none" || n.entries_lost > 0 {
        log::warn!(
            "REEV_HISTORY_RECOVERY store={} action={} entriesLost={} reason={}",
            n.store,
            n.action,
            n.entries_lost,
            n.reason.as_deref().unwrap_or("")
        );
    } else {
        log::info!("REEV_HISTORY_RECOVERY store={} action=none", n.store);
    }
    notes().lock().unwrap_or_else(|e| e.into_inner()).push(n);
}

pub fn snapshot() -> Vec<Note> {
    notes().lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The sentence the shell can show, or None when nothing was repaired or lost.
///
/// One per process by design: a boot recovers once and the shell says it once. What that sentence
/// says is `describe_notes`, which takes the notes it is describing - so a reader (or a test) asks
/// about the notes it holds, not about whatever else this process happened to record.
pub fn describe() -> Option<String> {
    describe_notes(&snapshot())
}

/// The sentence for a set of notes, or None when none of them repaired or lost anything.
pub fn describe_notes(all: &[Note]) -> Option<String> {
    let lost: usize = all.iter().map(|n| n.entries_lost).sum();
    let recreated = all.iter().any(|n| n.action == "recreated");
    let restored = all.iter().any(|n| n.action == "restoredBackup");
    if !recreated && !restored && lost == 0 {
        return None;
    }
    Some(if recreated {
        format!("Some history could not be recovered after an unclean shutdown and was reset ({lost} items lost). Rewind may be unavailable for older points.")
    } else if lost > 0 {
        format!("Some history was repaired after an unclean shutdown ({lost} items could not be restored).")
    } else {
        "History was repaired after an unclean shutdown; rewind is available.".to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_when_nothing_happened_and_a_sentence_when_something_did() {
        // The sentence is computed from the notes the caller holds. It used to be computed from the
        // process-wide set, so a repair recorded by another test's boot could turn this red, and the
        // "recreated" note below could turn someone else's assertion red in turn.
        let mut notes: Vec<Note> = Vec::new();
        assert_eq!(describe_notes(&notes), None, "no notes at all describes nothing");
        // a healthy boot records "none" and describes nothing
        notes.push(Note { store: "snapshots", action: "none", entries_lost: 0, reason: None });
        assert_eq!(describe_notes(&notes), None);
        // a restored backup is worth one sentence, a recreation is worth a stronger one
        notes.push(Note { store: "snapshots", action: "restoredBackup", entries_lost: 0, reason: Some("quick_check: malformed".into()) });
        assert!(describe_notes(&notes).unwrap().contains("repaired"));
        notes.push(Note { store: "fts", action: "recreated", entries_lost: 7, reason: Some("damaged".into()) });
        let s = describe_notes(&notes).unwrap();
        assert!(s.contains("reset") && s.contains("7"), "{s}");
    }
}
