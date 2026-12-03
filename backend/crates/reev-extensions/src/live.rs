//! Live skills catalog: per-session snapshot + append-only delta announcements.
//! The engine calls `Tracker::poll` before each request; the system prefix is never edited,
//! only the returned announcement text is appended as a new message.
use crate::skills::Skill;
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Snapshot {
    pub version: u64,
    /// name -> (description, path)
    pub skills: BTreeMap<String, (String, String)>,
}

#[derive(Debug, PartialEq, Default)]
pub struct Delta {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<String>,
}
impl Delta {
    pub fn is_empty(&self) -> bool { self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty() }
}

pub fn snapshot_of(list: &[Skill], version: u64) -> Snapshot {
    let mut m = BTreeMap::new();
    for s in list.iter().filter(|s| s.enabled) {
        m.entry(s.name.clone()).or_insert((s.description.clone(), s.path.to_string_lossy().to_string()));
    }
    Snapshot { version, skills: m }
}

pub fn diff(old: &Snapshot, new: &Snapshot) -> Delta {
    let mut d = Delta::default();
    for (k, v) in &new.skills {
        match old.skills.get(k) { None => d.added.push(k.clone()), Some(o) if o != v => d.changed.push(k.clone()), _ => {} }
    }
    for k in old.skills.keys() { if !new.skills.contains_key(k) { d.removed.push(k.clone()); } }
    d
}

/// Announcement text to append (append-only; None when nothing changed).
pub fn announcement(d: &Delta, new: &Snapshot) -> Option<String> {
    if d.is_empty() { return None; }
    let mut out = String::from("<skills-update>\n");
    for k in d.added.iter().chain(d.changed.iter()) {
        let (desc, _) = &new.skills[k];
        let verb = if d.added.contains(k) { "added" } else { "updated" };
        out.push_str(&format!("- {verb}: {k}: {desc}\n"));
    }
    for k in &d.removed { out.push_str(&format!("- removed: {k}\n")); }
    out.push_str("</skills-update>");
    Some(out)
}

/// Per-session trackers. First poll for a key returns the full catalog as "added".
#[derive(Default)]
pub struct Tracker { inner: Mutex<BTreeMap<String, Snapshot>> }
impl Tracker {
    pub fn poll(&self, key: &str, list: &[Skill]) -> Option<(u64, String)> {
        let mut g = crate::lock_recover(&self.inner);
        let prev = g.get(key).cloned().unwrap_or_default();
        let cur = snapshot_of(list, prev.version + 1);
        let d = diff(&prev, &cur);
        let text = announcement(&d, &cur)?;
        let v = cur.version;
        g.insert(key.to_string(), cur);
        Some((v, text))
    }
    pub fn forget(&self, key: &str) { crate::lock_recover(&self.inner).remove(key); }
}
