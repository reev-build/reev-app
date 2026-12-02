//! Port of workflow-runs-artifacts.ts: user-facing artifact summary upsert + tagged counts.
use super::limits::*;
use serde_json::Value;

const ARTIFACT_KINDS: [&str; 6] = ["file", "markdown", "chart", "table", "metrics", "board"];
const MAX_ID: usize = 64;
const MAX_TITLE: usize = 120;
const MAX_VERSIONS: i64 = 16;

/// workflowArtifactSummary: payload ArtifactVersionRecord -> latest-version metadata.
/// Missing id/kind/version -> None (water mark still advances).
pub fn workflow_artifact_summary(value: &Value) -> Option<Value> {
    let o = value.as_object()?;
    let id = non_empty_str(o.get("id")?)?;
    let kind = non_empty_str(o.get("kind")?)?;
    if !ARTIFACT_KINDS.contains(&kind) { return None; }
    let version = as_int(o.get("version")?)?;
    if version < 1 { return None; }
    let mut out = serde_json::Map::new();
    out.insert("id".into(), Value::from(slice_chars(id, MAX_ID)));
    out.insert("kind".into(), Value::from(kind));
    if let Some(t) = o.get("title").and_then(|v| non_empty_str(v)) {
        out.insert("title".into(), Value::from(slice_chars(t, MAX_TITLE)));
    }
    out.insert("version".into(), Value::from(version.min(MAX_VERSIONS)));
    if let Some(c) = o.get("contentType").and_then(|v| non_empty_str(v)) {
        out.insert("contentType".into(), Value::from(slice_chars(c, 128)));
    }
    if let Some(b) = o.get("bytes").and_then(as_int).filter(|b| *b >= 0) {
        out.insert("bytes".into(), Value::from(b));
    }
    if o.get("primary") == Some(&Value::Bool(true)) { out.insert("primary".into(), Value::Bool(true)); }
    Some(Value::Object(out))
}

/// upsertBoundedByArtifactId: dedupe by artifact id, preserving the existing itemCount.
pub fn upsert_bounded_by_artifact_id(list: &[Value], entry: Value, limit: usize) -> (Vec<Value>, bool) {
    let id = get_str(&entry, "id").expect("artifact id").to_string();
    if let Some(i) = list.iter().position(|item| get_str(item, "id") == Some(id.as_str())) {
        let previous = &list[i];
        let mut e = entry;
        if let Some(c) = get(previous, "itemCount").cloned() { set(&mut e, "itemCount", c); } else { remove(&mut e, "itemCount"); }
        let mut next = list.to_vec();
        next[i] = e;
        return (next, false);
    }
    if list.len() >= limit { return (list.to_vec(), true); }
    let mut next = list.to_vec();
    next.push(entry);
    (next, false)
}

/// countTaggedReport: +1 itemCount on the tagged artifact. None = key untouched.
pub fn count_tagged_report(list: Option<&Vec<Value>>, artifact_id: &str) -> Option<Vec<Value>> {
    let list = list?;
    let index = list.iter().position(|item| get_str(item, "id") == Some(artifact_id))?;
    let previous = &list[index];
    let count = get(previous, "itemCount").and_then(as_int).unwrap_or(0) + 1;
    let mut next = list.clone();
    set(&mut next[index], "itemCount", Value::from(count));
    Some(next)
}
