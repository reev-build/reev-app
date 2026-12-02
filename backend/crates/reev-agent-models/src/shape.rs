//! Cache-aware request shaping. Provider prompt caches match on an exact prefix (tools, then system, then messages),
//! so anything that makes the prefix differ between two calls of the same conversation costs a full re-read.
//! This module makes the parts this crate controls deterministic.
use reev_agent_core::types::ToolSpec;
use serde_json::Value;

/// Recursively sort object keys. Tool schemas that come from hash maps otherwise serialize in a different order per run.
pub fn canonicalize(v: &Value) -> Value {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            let mut o = serde_json::Map::new();
            for k in keys { o.insert(k.clone(), canonicalize(&m[k])); }
            Value::Object(o)
        }
        Value::Array(a) => Value::Array(a.iter().map(canonicalize).collect()),
        o => o.clone(),
    }
}

/// Tools sorted by name with canonical schemas: MCP servers connecting in a different order, or tools registered
/// lazily, no longer change the cached prefix.
pub fn stable_tools(tools: &[ToolSpec]) -> Vec<ToolSpec> {
    let mut t: Vec<ToolSpec> = tools.iter().map(|s| ToolSpec { name: s.name.clone(), description: s.description.clone(), input_schema: canonicalize(&s.input_schema) }).collect();
    t.sort_by(|a, b| a.name.cmp(&b.name));
    t
}

pub fn hash_value(v: &Value) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    reev_context::canonical(v).hash(&mut h);
    h.finish()
}
pub fn hash_str(s: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn tools_order_and_key_order_do_not_matter() {
        let a = vec![
            ToolSpec { name: "b".into(), description: "d".into(), input_schema: json!({"type":"object","properties":{"y":{"type":"string"},"x":{"type":"number"}}}) },
            ToolSpec { name: "a".into(), description: "d".into(), input_schema: json!({"properties":{},"type":"object"}) },
        ];
        let b = vec![a[1].clone(), ToolSpec { input_schema: json!({"properties":{"x":{"type":"number"},"y":{"type":"string"}},"type":"object"}), ..a[0].clone() }];
        let (sa, sb) = (stable_tools(&a), stable_tools(&b));
        assert_eq!(sa, sb);
        assert_eq!(serde_json::to_string(&sa).unwrap(), serde_json::to_string(&sb).unwrap());
        assert_eq!(sa[0].name, "a");
    }
}
