//! Engine-side holes (`engine-holes.ts`, docs/execution-engine.md "Holes").
//!
//! A hole is a Boundary A call: the script waits on it, so the engine owns it like an ask, minus the
//! driver. It has NO journal row: what a fill produced is already on the run row as the effective
//! script (`Journal::update_run_script`); resume replays that script, so no `hole-reached` recurs
//! for a filled hole. A run stopped while waiting re-reaches the same site and records a fresh
//! `hole-reached`; nothing remembers a fill that never arrived.

use crate::engine::Ticket;
use crate::types::{AskSpec, InstanceRef};
use serde_json::Value;
use std::collections::HashMap;

/// Cap (UTF-16 units) on the prompt in `hole-reached` and the notification.
pub const HOLE_PROMPT_MAX_CHARS: usize = 4000;

/// A fill, as the run service hands it over (all of it the EFFECTIVE script's).
#[derive(Debug, Clone)]
pub struct HoleFill {
    pub site_id: String,
    /// `holeBodies[siteId]` of the effective script.
    pub code: String,
    pub script_text: String,
    pub script_hash: String,
    /// The effective script's ask specs (a superset of the run's).
    pub ask_specs: HashMap<String, AskSpec>,
    /// The effective script's site -> lexical birth phase table.
    pub site_phases: HashMap<String, String>,
    /// The effective script's phase table, holes by name in their place.
    pub phase_names: Vec<String>,
    /// Indexes into `phase_names` still open.
    pub holes: Option<Vec<u32>>,
    /// The draft this fill minted, when the run had none.
    pub script_path: Option<String>,
    pub filled_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FillHoleResult {
    Ok,
    NotWaiting,
    Settled,
}

impl FillHoleResult {
    pub fn is_ok(&self) -> bool {
        matches!(self, FillHoleResult::Ok)
    }
    /// The reference's `{ok:true} | {ok:false, reason}` shape.
    pub fn to_json(&self) -> Value {
        match self {
            FillHoleResult::Ok => serde_json::json!({"ok": true}),
            FillHoleResult::NotWaiting => serde_json::json!({"ok": false, "reason": "not_waiting"}),
            FillHoleResult::Settled => serde_json::json!({"ok": false, "reason": "settled"}),
        }
    }
}

/// A hole still waiting (snapshot projection input).
#[derive(Debug, Clone, PartialEq)]
pub struct OpenHole {
    pub site_id: String,
    pub ordinal: u32,
    pub name: String,
    /// Park time, epoch ms.
    pub since: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilledHole {
    pub site_id: String,
    pub filled_at: i64,
    pub filled_by: Option<String>,
}

#[derive(Debug)]
pub(crate) struct Parked {
    pub instance: InstanceRef,
    pub name: String,
    pub since: i64,
    pub ticket: Ticket,
}

#[derive(Debug, Clone)]
struct Remembered {
    code: String,
    filled_at: i64,
    filled_by: Option<String>,
}

/// Parked branches per site plus this life's fill memory. In-memory, per engine instance: a resume
/// starts empty.
#[derive(Debug, Default)]
pub struct HoleRegistry {
    parked: HashMap<String, Vec<Parked>>,
    /// Insertion order of `filled` for stable listing.
    filled_order: Vec<String>,
    filled: HashMap<String, Remembered>,
}

impl HoleRegistry {
    pub fn remembered(&self, site_id: &str) -> Option<&str> {
        self.filled.get(site_id).map(|r| r.code.as_str())
    }
    pub(crate) fn park(&mut self, p: Parked) {
        self.parked.entry(p.instance.site_id.clone()).or_default().push(p);
    }
    pub fn is_waiting_or_filled(&self, site_id: &str) -> bool {
        self.parked.get(site_id).map(|l| !l.is_empty()).unwrap_or(false) || self.filled.contains_key(site_id)
    }
    /// Remember the fill and hand back the tickets of every branch parked under the site.
    pub(crate) fn release(&mut self, site_id: &str, code: &str, filled_at: i64, filled_by: Option<String>) -> Vec<Ticket> {
        if !self.filled.contains_key(site_id) {
            self.filled_order.push(site_id.to_string());
        }
        self.filled.insert(site_id.to_string(), Remembered { code: code.to_string(), filled_at, filled_by });
        self.parked.remove(site_id).unwrap_or_default().into_iter().map(|p| p.ticket).collect()
    }
    /// Analysis recording only: hand back the tickets parked under a site WITHOUT remembering a
    /// fill, so the hole stays open in the projected graph (no `hole-filled`, not `filled`).
    pub(crate) fn stub_release(&mut self, site_id: &str) -> Vec<Ticket> {
        self.parked.remove(site_id).unwrap_or_default().into_iter().map(|p| p.ticket).collect()
    }
    /// Run settled: every parked branch is rejected (the memory stays).
    pub(crate) fn drain_parked(&mut self) -> Vec<Ticket> {
        let mut t: Vec<Ticket> = self.parked.drain().flat_map(|(_, l)| l.into_iter().map(|p| p.ticket)).collect();
        t.sort_unstable();
        t
    }
    /// Open holes in park order (by ticket).
    pub fn open(&self) -> Vec<OpenHole> {
        let mut v: Vec<(Ticket, OpenHole)> = self
            .parked
            .values()
            .flat_map(|l| l.iter().map(|p| (p.ticket, OpenHole { site_id: p.instance.site_id.clone(), ordinal: p.instance.ordinal, name: p.name.clone(), since: p.since })))
            .collect();
        v.sort_by_key(|(t, _)| *t);
        v.into_iter().map(|(_, h)| h).collect()
    }
    pub fn filled_list(&self) -> Vec<FilledHole> {
        self.filled_order
            .iter()
            .filter_map(|id| self.filled.get(id).map(|r| FilledHole { site_id: id.clone(), filled_at: r.filled_at, filled_by: r.filled_by.clone() }))
            .collect()
    }
}

/// Bound a prompt before recording: over the cap it is cut to `MAX-1` UTF-16 units plus `…`.
pub fn bound_hole_prompt(prompt: &str) -> String {
    if prompt.encode_utf16().count() <= HOLE_PROMPT_MAX_CHARS {
        return prompt.to_string();
    }
    format!("{}…", crate::engine::truncate_utf16(prompt, HOLE_PROMPT_MAX_CHARS - 1))
}
