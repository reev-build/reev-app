//! Port of workflow-runs-unlisted.ts: unlistedByPhase bucket accounting.
use super::limits::*;
use serde_json::{json, Map, Value};

#[derive(Default, Clone, Copy)]
pub struct UnlistedDelta {
    pub actors: i64,
    pub actors_settled: i64,
    pub actors_failed: i64,
    pub settled: i64,
}

fn at_least_zero(v: i64) -> i64 { if v > 0 { v } else { 0 } }

fn bucket_get<'a>(b: &'a Value, k: &str) -> i64 {
    get(b, k).and_then(as_int).unwrap_or(0)
}

/// addToUnlistedBucket. Buckets full -> drop attribution (return list unchanged).
/// All-zero bucket disappears; last bucket gone -> None (key absent).
pub fn add_to_unlisted_bucket(
    buckets: Option<&Vec<Value>>,
    phase_name: Option<&str>,
    delta: UnlistedDelta,
    max_phases: usize,
) -> Option<Vec<Value>> {
    let current: Vec<Value> = buckets.cloned().unwrap_or_default();
    let index = current.iter().position(|b| get_str(b, "phaseName") == phase_name);
    if index.is_none() && current.len() >= max_phases + 1 {
        return buckets.cloned();
    }
    let base = index.map(|i| &current[i]);
    let actors = at_least_zero(base.map(|b| bucket_get(b, "actors")).unwrap_or(0) + delta.actors);
    let actors_settled = at_least_zero(base.map(|b| bucket_get(b, "actorsSettled")).unwrap_or(0) + delta.actors_settled).min(actors);
    let actors_failed = at_least_zero(base.map(|b| bucket_get(b, "actorsFailed")).unwrap_or(0) + delta.actors_failed).min(actors_settled);
    let settled = at_least_zero(base.map(|b| bucket_get(b, "settled")).unwrap_or(0) + delta.settled);
    if actors == 0 && actors_settled == 0 && actors_failed == 0 && settled == 0 {
        match index {
            None => return buckets.cloned(),
            Some(i) => {
                let remaining: Vec<Value> = current.into_iter().enumerate().filter(|(p, _)| *p != i).map(|(_, v)| v).collect();
                return if remaining.is_empty() { None } else { Some(remaining) };
            }
        }
    }
    // Key order = schema declaration order.
    let mut merged = Map::new();
    if let Some(p) = phase_name { merged.insert("phaseName".into(), json!(p)); }
    merged.insert("actors".into(), json!(actors));
    if actors_settled > 0 { merged.insert("actorsSettled".into(), json!(actors_settled)); }
    if actors_failed > 0 { merged.insert("actorsFailed".into(), json!(actors_failed)); }
    merged.insert("settled".into(), json!(settled));
    let merged = Value::Object(merged);
    match index {
        None => { let mut next = current; next.push(merged); Some(next) }
        Some(i) => { let mut next = current; next[i] = merged; Some(next) }
    }
}

/// withUnlistedBuckets: empty list removes the whole key.
pub fn with_unlisted_buckets(run: Value, buckets: Option<Vec<Value>>) -> Value {
    let mut run = run;
    match buckets {
        None => remove(&mut run, "unlistedByPhase"),
        Some(b) if b.is_empty() => remove(&mut run, "unlistedByPhase"),
        Some(b) => set(&mut run, "unlistedByPhase", Value::Array(b)),
    }
    run
}
