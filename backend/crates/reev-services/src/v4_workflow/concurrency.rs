//! Port of workflow-runs-concurrency.ts: adaptive concurrency observation.
use super::limits::*;
use serde_json::{Map, Value};

const IDLE_RESET_REASON: &str = "idle_reset";

/// concurrency-changed -> run.concurrency.
pub fn reduce_concurrency_changed(run: Value, payload: &Map<String, Value>) -> Value {
    let Some(next) = payload.get("next").and_then(as_pos_int) else { return run };
    let previous = payload.get("previous").and_then(as_pos_int).unwrap_or(next);
    let existing = get(&run, "concurrency");
    let ceiling = get(&run, "concurrencyCeiling").and_then(as_int)
        .unwrap_or_else(|| {
            let c = existing.and_then(|c| get(c, "ceiling")).and_then(as_int).unwrap_or(0);
            c.max(previous).max(next)
        });
    let key = payload.get("key").and_then(|v| non_empty_str(v));
    let limit = existing.and_then(|c| get(c, "limit")).cloned();
    let cooldown = if payload.get("reason").and_then(Value::as_str) == Some(IDLE_RESET_REASON) { None }
        else { payload.get("cooldownMs").and_then(as_nonneg_int) };
    let mut concurrency = Map::new();
    if let Some(k) = key.filter(|k| k.chars().count() <= WORKFLOW_RUNS_LIMITS.max_concurrency_key_length) {
        concurrency.insert("key".into(), Value::from(k));
    }
    concurrency.insert("cap".into(), Value::from(next));
    concurrency.insert("ceiling".into(), Value::from(ceiling));
    if let Some(l) = limit { concurrency.insert("limit".into(), l); }
    if let Some(c) = cooldown { concurrency.insert("cooldownMs".into(), Value::from(c)); }
    let mut out = run;
    set(&mut out, "concurrency", Value::Object(concurrency));
    out
}

/// run-started -> run.concurrency.limit (+ run.concurrencyCeiling).
pub fn reduce_run_started_concurrency(run: Value, payload: &Map<String, Value>) -> Value {
    let limit = payload.get("caps").and_then(|c| as_obj(c)).and_then(|c| c.get("maxConcurrency")).and_then(as_pos_int);
    let ceiling = payload.get("concurrencyCeiling").and_then(as_pos_int)
        .filter(|c| *c <= WORKFLOW_RUNS_LIMITS.max_concurrency_ceiling);
    let mut with_ceiling = run;
    if let Some(c) = ceiling {
        if get(&with_ceiling, "concurrencyCeiling").and_then(as_int) != Some(c) {
            set(&mut with_ceiling, "concurrencyCeiling", Value::from(c));
        }
    }
    let (Some(limit), Some(ceiling)) = (limit, ceiling) else { return with_ceiling };
    if limit == ceiling { return with_ceiling; }
    let mut concurrency = match get(&with_ceiling, "concurrency").cloned() {
        Some(Value::Object(m)) => m,
        _ => { let mut m = Map::new(); m.insert("cap".into(), Value::from(ceiling)); m }
    };
    concurrency.insert("ceiling".into(), Value::from(ceiling));
    concurrency.insert("limit".into(), Value::from(limit));
    set(&mut with_ceiling, "concurrency", Value::Object(concurrency));
    with_ceiling
}

/// run-caps-changed -> run.concurrency.limit, retuned in flight.
pub fn reduce_run_caps_changed(run: Value, payload: &Map<String, Value>) -> Value {
    let max_concurrency = payload.get("caps").and_then(|c| as_obj(c)).and_then(|c| c.get("maxConcurrency")).and_then(as_pos_int);
    let payload_ceiling = payload.get("concurrencyCeiling").and_then(as_pos_int)
        .filter(|c| *c <= WORKFLOW_RUNS_LIMITS.max_concurrency_ceiling);
    let mut with_ceiling = run;
    if let Some(c) = payload_ceiling {
        if get(&with_ceiling, "concurrencyCeiling").and_then(as_int) != Some(c) {
            set(&mut with_ceiling, "concurrencyCeiling", Value::from(c));
        }
    }
    let ceiling = payload_ceiling.or_else(|| get(&with_ceiling, "concurrencyCeiling").and_then(as_int));
    let (Some(max_concurrency), Some(ceiling)) = (max_concurrency, ceiling) else { return with_ceiling };
    let existing = get(&with_ceiling, "concurrency").cloned();
    if max_concurrency != ceiling {
        let mut concurrency = match existing {
            Some(Value::Object(m)) => m,
            _ => { let mut m = Map::new(); m.insert("cap".into(), Value::from(ceiling)); m }
        };
        concurrency.insert("ceiling".into(), Value::from(ceiling));
        concurrency.insert("limit".into(), Value::from(max_concurrency));
        set(&mut with_ceiling, "concurrency", Value::Object(concurrency));
        return with_ceiling;
    }
    // Retuned back to D: remove `limit`; if the shared-bucket side has nothing to
    // say either (cap >= ceiling, no cooldown), remove the whole key.
    let Some(Value::Object(mut rest)) = existing else { return with_ceiling };
    if rest.shift_remove("limit").is_none() { return with_ceiling; }
    rest.insert("ceiling".into(), Value::from(ceiling));
    let no_cooldown = rest.get("cooldownMs").is_none();
    let cap = rest.get("cap").and_then(as_int).unwrap_or(0);
    if no_cooldown && cap >= ceiling {
        remove(&mut with_ceiling, "concurrency");
    } else {
        set(&mut with_ceiling, "concurrency", Value::Object(rest));
    }
    with_ceiling
}

/// withoutCooldown (terminal runs no longer dispatch).
pub fn without_cooldown(mut run: Value) -> Value {
    let has = get(&run, "concurrency").and_then(|c| get(c, "cooldownMs")).is_some();
    if !has { return run; }
    if let Some(Value::Object(mut m)) = get(&run, "concurrency").cloned() {
        m.shift_remove("cooldownMs");
        set(&mut run, "concurrency", Value::Object(m));
    }
    run
}
