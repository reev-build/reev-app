//! Tool-call schema health per provider + model. Instrumentation only: it observes every tool call a provider returns,
//! checks the arguments against the tool's declared input schema, and counts what is wrong. Nothing is repaired or
//! blocked here (truncated JSON stays an `_arguments_error` for the runtime, see `decode::parse_args`). The point is
//! real rates, so the engine's own validation layer can be judged against them.
//!
//! Privacy: samples carry provider, model, tool, violation kind and the schema path of the first problem, never
//! argument values.
use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};
use std::io::Write;
use std::sync::Mutex;

#[derive(Debug, Clone, PartialEq)]
pub struct Violation { pub kind: &'static str, pub path: String }

/// JSON-Schema subset used by tool definitions: type (incl. unions), required, properties, items, enum, const,
/// additionalProperties:false, anyOf/oneOf (valid if any branch is). Unknown keywords are ignored (never a false alarm).
pub fn validate(schema: &Value, v: &Value) -> Vec<Violation> {
    let mut out = vec![];
    check(schema, v, "", &mut out);
    out
}
fn type_ok(t: &str, v: &Value) -> bool {
    match t { "object" => v.is_object(), "array" => v.is_array(), "string" => v.is_string(), "boolean" => v.is_boolean(), "null" => v.is_null(),
              "integer" => v.as_i64().is_some() || v.as_u64().is_some() || v.as_f64().is_some_and(|f| f.fract() == 0.0), "number" => v.is_number(), _ => true }
}
fn check(s: &Value, v: &Value, path: &str, out: &mut Vec<Violation>) {
    let Some(o) = s.as_object() else { return };
    for k in ["anyOf", "oneOf"] {
        if let Some(branches) = o.get(k).and_then(Value::as_array) {
            if !branches.is_empty() && !branches.iter().any(|b| validate(b, v).is_empty()) { out.push(Violation { kind: "no_branch_matches", path: path.into() }); return; }
        }
    }
    if let Some(t) = o.get("type") {
        let ok = match t { Value::String(t) => type_ok(t, v), Value::Array(ts) => ts.iter().filter_map(Value::as_str).any(|t| type_ok(t, v)), _ => true };
        if !ok { out.push(Violation { kind: "wrong_type", path: path.into() }); return; }
    }
    if let Some(e) = o.get("enum").and_then(Value::as_array) { if !e.contains(v) { out.push(Violation { kind: "enum_violation", path: path.into() }); } }
    if let Some(c) = o.get("const") { if c != v { out.push(Violation { kind: "enum_violation", path: path.into() }); } }
    if let (Some(obj), true) = (v.as_object(), true) {
        if let Some(req) = o.get("required").and_then(Value::as_array) {
            for r in req.iter().filter_map(Value::as_str) { if !obj.contains_key(r) { out.push(Violation { kind: "missing_required", path: format!("{path}/{r}") }); } }
        }
        let props = o.get("properties").and_then(Value::as_object);
        if let Some(p) = props { for (k, sub) in p { if let Some(x) = obj.get(k) { check(sub, x, &format!("{path}/{k}"), out); } } }
        if o.get("additionalProperties") == Some(&Value::Bool(false)) {
            for k in obj.keys() { if props.is_none_or(|p| !p.contains_key(k)) { out.push(Violation { kind: "extra_property", path: format!("{path}/{k}") }); } }
        }
    }
    if let (Some(arr), Some(items)) = (v.as_array(), o.get("items")) { for (i, x) in arr.iter().enumerate().take(50) { check(items, x, &format!("{path}/{i}"), out); } }
}

#[derive(Debug, Clone, Default)]
struct Counts { calls: u64, ok: u64, by_kind: BTreeMap<&'static str, u64> }
#[derive(Debug, Clone)]
pub struct Sample { pub ts_ms: i64, pub provider: String, pub model: String, pub tool: String, pub kind: &'static str, pub path: String }

#[derive(Default)]
struct Inner { counts: BTreeMap<(String, String), Counts>, samples: VecDeque<Sample>, log: Option<std::path::PathBuf> }
#[derive(Default)]
pub struct SchemaStats { inner: Mutex<Inner> }
fn now_ms() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) }
const MAX_SAMPLES: usize = 100;
const MAX_LOG_BYTES: u64 = 2_000_000;

impl SchemaStats {
    pub fn new() -> Self { Self::default() }
    /// Append every invalid call as one JSON line to `path` (rotated to `<path>.1` at 2 MB). `None` turns it off.
    pub fn set_log(&self, path: Option<std::path::PathBuf>) { self.inner.lock().unwrap_or_else(|e| e.into_inner()).log = path; }

    /// Record one tool call returned by `provider`/`model`. `tools` are the specs the request offered as (name, schema).
    /// Returns the violation kinds found (empty = valid).
    pub fn observe(&self, provider: &str, model: &str, tool: &str, input: &Value, tools: &[(&str, &Value)]) -> Vec<Violation> {
        let mut found: Vec<Violation> = vec![];
        if input.get(crate::decode::ARGS_ERROR_KEY).is_some() {
            let truncated = input[crate::decode::ARGS_ERROR_KEY].as_str().is_some_and(|m| m.contains("incomplete or not valid JSON"));
            found.push(Violation { kind: if truncated { "truncated_or_invalid_json" } else { "args_not_object" }, path: String::new() });
        } else {
            match tools.iter().find(|(n, _)| *n == tool) {
                None => found.push(Violation { kind: "unknown_tool", path: String::new() }),
                Some((_, schema)) => found = validate(schema, input),
            }
        }
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let c = g.counts.entry((provider.to_string(), model.to_string())).or_default();
        c.calls += 1;
        if found.is_empty() { c.ok += 1; return found; }
        // one call counts once per distinct kind
        let mut kinds: Vec<&'static str> = found.iter().map(|v| v.kind).collect();
        kinds.sort(); kinds.dedup();
        for k in kinds { *c.by_kind.entry(k).or_default() += 1; }
        let first = &found[0];
        let s = Sample { ts_ms: now_ms(), provider: provider.into(), model: model.into(), tool: tool.into(), kind: first.kind, path: first.path.clone() };
        if let Some(p) = g.log.clone() {
            if std::fs::metadata(&p).map(|m| m.len() > MAX_LOG_BYTES).unwrap_or(false) { let _ = std::fs::rename(&p, p.with_extension("jsonl.1")); }
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
                let _ = writeln!(f, "{}", json!({"ts": s.ts_ms, "provider": s.provider, "model": s.model, "tool": s.tool, "kind": s.kind, "path": s.path, "violations": found.len()}));
            }
        }
        if g.samples.len() >= MAX_SAMPLES { g.samples.pop_front(); }
        g.samples.push_back(s);
        found
    }

    /// `{providers:[{provider,model,calls,ok,invalid,invalidRate,byKind:{...}}], samples:[...], totals:{...}}`
    pub fn snapshot(&self) -> Value {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut calls = 0u64; let mut ok = 0u64;
        let rows: Vec<Value> = g.counts.iter().map(|((p, m), c)| {
            calls += c.calls; ok += c.ok;
            let invalid = c.calls - c.ok;
            json!({"provider": p, "model": m, "calls": c.calls, "ok": c.ok, "invalid": invalid,
                   "invalidRate": if c.calls == 0 { 0.0 } else { invalid as f64 / c.calls as f64 }, "byKind": c.by_kind})
        }).collect();
        let samples: Vec<Value> = g.samples.iter().rev().map(|s| json!({"ts": s.ts_ms, "provider": s.provider, "model": s.model, "tool": s.tool, "kind": s.kind, "path": s.path})).collect();
        json!({"providers": rows, "samples": samples, "totals": {"calls": calls, "invalid": calls - ok, "invalidRate": if calls == 0 { 0.0 } else { (calls - ok) as f64 / calls as f64 }}})
    }
    pub fn reset(&self) { let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner()); g.counts.clear(); g.samples.clear(); }
    pub fn call(&self, method: &str) -> Result<Value, String> {
        match method {
            "provider.schemaStats" => Ok(self.snapshot()),
            "provider.schemaStats.reset" => { self.reset(); Ok(json!({"ok": true})) }
            _ => Err(format!("unknown method {method}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn schema() -> Value { json!({"type":"object","required":["path"],"properties":{"path":{"type":"string"},"limit":{"type":"integer"},"mode":{"enum":["a","b"]},"opts":{"type":"object","additionalProperties":false,"properties":{"x":{"type":"boolean"}}},"tags":{"type":"array","items":{"type":"string"}}}}) }
    #[test]
    fn validator_finds_each_kind_with_paths() {
        let s = schema();
        assert!(validate(&s, &json!({"path":"a","limit":3,"mode":"a","opts":{"x":true},"tags":["t"]})).is_empty());
        assert_eq!(validate(&s, &json!({})), vec![Violation { kind: "missing_required", path: "/path".into() }]);
        assert_eq!(validate(&s, &json!({"path":1}))[0], Violation { kind: "wrong_type", path: "/path".into() });
        assert_eq!(validate(&s, &json!({"path":"a","limit":1.5}))[0].kind, "wrong_type");
        assert!(validate(&s, &json!({"path":"a","limit":2.0})).is_empty(), "2.0 is an integer");
        assert_eq!(validate(&s, &json!({"path":"a","mode":"z"}))[0].kind, "enum_violation");
        assert_eq!(validate(&s, &json!({"path":"a","opts":{"y":1}}))[0], Violation { kind: "extra_property", path: "/opts/y".into() });
        assert_eq!(validate(&s, &json!({"path":"a","tags":["x",2]}))[0], Violation { kind: "wrong_type", path: "/tags/1".into() });
        assert!(validate(&json!({"anyOf":[{"type":"string"},{"type":"integer"}]}), &json!(true))[0].kind == "no_branch_matches");
        assert!(validate(&json!({"weirdKeyword": 1}), &json!(5)).is_empty(), "unknown keywords never raise a false alarm");
    }
    #[test]
    fn counts_per_provider_and_model_and_never_logs_values() {
        let st = SchemaStats::new();
        let dir = std::env::temp_dir().join(format!("schema-stats-{}.jsonl", std::process::id()));
        let _ = std::fs::remove_file(&dir);
        st.set_log(Some(dir.clone()));
        let s = schema();
        let tools = [("read", &s)];
        assert!(st.observe("zai", "glm", "read", &json!({"path":"a"}), &tools).is_empty());
        assert_eq!(st.observe("zai", "glm", "read", &json!({"path":"SECRET-VALUE-1"}), &tools).len(), 0);
        assert_eq!(st.observe("zai", "glm", "read", &json!({"path": 7}), &tools)[0].kind, "wrong_type");
        assert_eq!(st.observe("zai", "glm", "nope", &json!({}), &tools)[0].kind, "unknown_tool");
        let cut = crate::decode::parse_args("{\"path\":\"SECRET-CUT");
        assert_eq!(st.observe("zai", "glm", "read", &cut, &tools)[0].kind, "truncated_or_invalid_json");
        assert!(st.observe("deepseek", "v4", "read", &json!({"path":"a"}), &tools).is_empty());
        let j = st.snapshot();
        let row = j["providers"].as_array().unwrap().iter().find(|r| r["provider"] == "zai").unwrap();
        assert_eq!((row["calls"].as_u64(), row["invalid"].as_u64()), (Some(5), Some(3)));
        assert_eq!(row["byKind"]["wrong_type"], 1);
        assert_eq!(j["totals"]["calls"], 6);
        let all = format!("{j}{}", std::fs::read_to_string(&dir).unwrap());
        assert!(!all.contains("SECRET"), "argument values are never recorded: {all}");
        assert_eq!(std::fs::read_to_string(&dir).unwrap().lines().count(), 3);
        st.reset();
        assert_eq!(st.snapshot()["totals"]["calls"], 0);
        let _ = std::fs::remove_file(dir);
    }
}
