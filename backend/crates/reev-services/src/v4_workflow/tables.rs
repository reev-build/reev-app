//! Port of workflow-runs-tables.ts: bounded upsert semantics.
use super::entries::InstanceRef;
use super::limits::get_str;
use serde_json::Value;

pub struct BoundedUpsert {
    pub list: Vec<Value>,
    /// The entry did NOT get in (not "already present, updated in place").
    pub truncated: bool,
}

pub fn entry_ref(v: &Value) -> Option<InstanceRef> {
    let site_id = get_str(v, "siteId")?.to_string();
    let ordinal = super::limits::as_num(super::limits::get(v, "ordinal")?)? as i64;
    Some(InstanceRef { site_id, ordinal })
}

/// upsertBoundedByInstance: dedupe key (siteId, ordinal); at the limit reject
/// new entries but keep updating existing ones. admit_new=false produces the
/// same rejection as hitting the limit.
pub fn upsert_bounded_by_instance(list: &[Value], entry: Value, limit: usize, admit_new: bool) -> BoundedUpsert {
    let key = entry_ref(&entry).expect("instance entry");
    if let Some(i) = list.iter().position(|item| entry_ref(item).as_ref() == Some(&key)) {
        let mut next = list.to_vec();
        next[i] = entry;
        return BoundedUpsert { list: next, truncated: false };
    }
    if !admit_new || list.len() >= limit {
        return BoundedUpsert { list: list.to_vec(), truncated: true };
    }
    let mut next = list.to_vec();
    next.push(entry);
    BoundedUpsert { list: next, truncated: false }
}

/// upsertBoundedByQid: pending questions keyed by qid.
pub fn upsert_bounded_by_qid(list: &[Value], entry: Value, limit: usize) -> BoundedUpsert {
    let qid = get_str(&entry, "qid").expect("qid").to_string();
    if let Some(i) = list.iter().position(|item| get_str(item, "qid") == Some(qid.as_str())) {
        let mut next = list.to_vec();
        next[i] = entry;
        return BoundedUpsert { list: next, truncated: false };
    }
    if list.len() >= limit {
        return BoundedUpsert { list: list.to_vec(), truncated: true };
    }
    let mut next = list.to_vec();
    next.push(entry);
    BoundedUpsert { list: next, truncated: false }
}
