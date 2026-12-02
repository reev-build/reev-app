//! Port of `schema/validate.ts`: a pure validator for exactly the JSON Schema subset the ask-schema
//! synthesizer emits (not general JSON Schema). Violations are one-liners: path, expected, got.
//!
//! Differences from the reference, by construction: `pattern` uses the Rust `regex` engine (no
//! look-around or back-references; an unsupported pattern is reported as a violation instead of
//! throwing), and string lengths count UTF-16 code units like JS `String.length`.

use crate::errors::Violation;
use serde_json::Value;

pub fn validate(schema: &Value, value: &Value) -> Vec<Violation> {
    let mut out = vec![];
    check(schema, value, "$", schema, &mut out);
    out
}

pub fn format_violation(v: &Violation) -> String {
    format!("{}: expected {}, got {}", v.path, v.expected, v.got)
}
pub fn format_violations(vs: &[Violation]) -> String {
    vs.iter().map(format_violation).collect::<Vec<_>>().join("\n")
}

fn viol(out: &mut Vec<Violation>, path: &str, expected: impl Into<String>, got: impl Into<String>) {
    out.push(Violation { path: path.to_string(), expected: expected.into(), got: got.into() });
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

fn check(schema: &Value, value: &Value, path: &str, root: &Value, out: &mut Vec<Violation>) {
    let Some(s) = schema.as_object() else {
        // `true`/`{}`-like permissive schema
        return;
    };
    if let Some(r) = s.get("$ref").and_then(Value::as_str) {
        match resolve_ref(root, r) {
            Some(x) => check(x, value, path, root, out),
            None => viol(out, path, format!("schema {r}"), "unresolved $ref"),
        }
        return;
    }
    if let Some(c) = s.get("const") {
        if !deep_equal(value, c) {
            viol(out, path, describe(c), describe(value));
        }
        return;
    }
    if let Some(Value::Array(e)) = s.get("enum") {
        if !e.iter().any(|c| deep_equal(value, c)) {
            viol(out, path, format!("one of {}", e.iter().map(describe).collect::<Vec<_>>().join(", ")), describe(value));
        }
        return;
    }
    if let Some(Value::Array(branches)) = s.get("anyOf") {
        let matched = branches.iter().any(|b| {
            let mut t = vec![];
            check(b, value, path, root, &mut t);
            t.is_empty()
        });
        if !matched {
            viol(out, path, format!("one of {} variants", branches.len()), describe(value));
        }
        return;
    }
    let ty = s.get("type");
    if let Some(t) = ty {
        if !type_matches(t, value) {
            viol(out, path, type_name(t), describe(value));
            return;
        }
    }
    let is = |name: &str| ty.map(|t| t == &Value::String(name.into())).unwrap_or(false);
    if is("object") {
        if let Value::Object(o) = value {
            check_object(s, o, path, root, out);
        }
    }
    if is("array") {
        if let Value::Array(a) = value {
            check_array(s, a, path, root, out);
        }
    }
    if let Value::String(str_) = value {
        check_string(s, str_, path, out);
    }
    if let Value::Number(n) = value {
        check_number(s, n.as_f64().unwrap_or(f64::NAN), ty, path, out);
    }
}

fn check_object(s: &serde_json::Map<String, Value>, v: &serde_json::Map<String, Value>, path: &str, root: &Value, out: &mut Vec<Violation>) {
    if let Some(Value::Array(req)) = s.get("required") {
        for k in req.iter().filter_map(Value::as_str) {
            if !v.contains_key(k) {
                viol(out, &format!("{path}.{k}"), "present", "missing");
            }
        }
    }
    let props = s.get("properties").and_then(Value::as_object);
    for (k, pv) in v {
        let p = format!("{path}.{k}");
        if let Some(ps) = props.and_then(|m| m.get(k)) {
            check(ps, pv, &p, root, out);
            continue;
        }
        match s.get("additionalProperties") {
            Some(Value::Bool(false)) => viol(out, &p, "no additional property", describe(pv)),
            Some(Value::Bool(true)) | None => {}
            Some(other) => check(other, pv, &p, root, out),
        }
    }
}

fn check_array(s: &serde_json::Map<String, Value>, v: &[Value], path: &str, root: &Value, out: &mut Vec<Violation>) {
    if let Some(n) = s.get("minItems").and_then(Value::as_f64) {
        if (v.len() as f64) < n {
            viol(out, path, format!("at least {} items", num(n)), format!("array({})", v.len()));
        }
    }
    if let Some(n) = s.get("maxItems").and_then(Value::as_f64) {
        if (v.len() as f64) > n {
            viol(out, path, format!("at most {} items", num(n)), format!("array({})", v.len()));
        }
    }
    if let Some(Value::Array(prefix)) = s.get("prefixItems") {
        for (i, is) in prefix.iter().enumerate() {
            if i < v.len() {
                check(is, &v[i], &format!("{path}[{i}]"), root, out);
            }
        }
        if let Some(items) = s.get("items") {
            for i in prefix.len()..v.len() {
                check(items, &v[i], &format!("{path}[{i}]"), root, out);
            }
        }
        return;
    }
    if let Some(items) = s.get("items") {
        for (i, it) in v.iter().enumerate() {
            check(items, it, &format!("{path}[{i}]"), root, out);
        }
    }
}

fn check_string(s: &serde_json::Map<String, Value>, v: &str, path: &str, out: &mut Vec<Violation>) {
    let len = utf16_len(v);
    if let Some(n) = s.get("minLength").and_then(Value::as_f64) {
        if (len as f64) < n {
            viol(out, path, format!("string length >= {}", num(n)), format!("length {len}"));
        }
    }
    if let Some(n) = s.get("maxLength").and_then(Value::as_f64) {
        if (len as f64) > n {
            viol(out, path, format!("string length <= {}", num(n)), format!("length {len}"));
        }
    }
    if let Some(p) = s.get("pattern").and_then(Value::as_str) {
        let ok = regex::Regex::new(p).map(|r| r.is_match(v)).unwrap_or(false);
        if !ok {
            viol(out, path, format!("match /{p}/"), describe(&Value::String(v.into())));
        }
    }
}

fn check_number(s: &serde_json::Map<String, Value>, v: f64, ty: Option<&Value>, path: &str, out: &mut Vec<Violation>) {
    let got = format!("number {}", num(v));
    if ty == Some(&Value::String("integer".into())) && v.fract() != 0.0 {
        viol(out, path, "integer", got.clone());
    }
    let f = |k: &str| s.get(k).and_then(Value::as_f64);
    if let Some(m) = f("minimum") {
        if v < m {
            viol(out, path, format!(">= {}", num(m)), got.clone());
        }
    }
    if let Some(m) = f("maximum") {
        if v > m {
            viol(out, path, format!("<= {}", num(m)), got.clone());
        }
    }
    if let Some(m) = f("exclusiveMinimum") {
        if v <= m {
            viol(out, path, format!("> {}", num(m)), got.clone());
        }
    }
    if let Some(m) = f("exclusiveMaximum") {
        if v >= m {
            viol(out, path, format!("< {}", num(m)), got);
        }
    }
}

fn type_matches(t: &Value, v: &Value) -> bool {
    match t {
        Value::Array(a) => a.iter().any(|x| matches_one(x.as_str().unwrap_or(""), v)),
        Value::String(s) => matches_one(s, v),
        _ => false,
    }
}
fn matches_one(t: &str, v: &Value) -> bool {
    match t {
        "string" => v.is_string(),
        "number" | "integer" => v.is_number(),
        "boolean" => v.is_boolean(),
        "null" => v.is_null(),
        "array" => v.is_array(),
        "object" => v.is_object(),
        _ => false,
    }
}
fn type_name(t: &Value) -> String {
    match t {
        Value::Array(a) => a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" | "),
        Value::String(s) => s.clone(),
        _ => String::new(),
    }
}

fn resolve_ref<'a>(root: &'a Value, r: &str) -> Option<&'a Value> {
    let name = r.strip_prefix("#/$defs/")?;
    if name.is_empty() {
        return None;
    }
    root.get("$defs")?.get(name)
}

fn deep_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| deep_equal(p, q)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).map(|w| deep_equal(v, w)).unwrap_or(false)),
        _ => a == b,
    }
}

/// JS number to string for whole numbers and plain decimals.
fn num(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e21 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

fn describe(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Array(a) => format!("array({})", a.len()),
        Value::String(s) => {
            let shown = if utf16_len(s) > 20 { format!("{}…", crate::engine::truncate_utf16(s, 20)) } else { s.clone() };
            format!("string {}", serde_json::to_string(&shown).unwrap_or_default())
        }
        Value::Number(n) => format!("number {}", num(n.as_f64().unwrap_or(f64::NAN))),
        Value::Bool(b) => format!("boolean {b}"),
        Value::Object(_) => "object".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn v(schema: Value, value: Value) -> Vec<String> {
        validate(&schema, &value).iter().map(format_violation).collect()
    }

    #[test]
    fn object_required_additional_and_paths() {
        let s = json!({"type":"object","properties":{"a":{"type":"string"},"b":{"type":"array","items":{"type":"integer"}}},"required":["a","c"],"additionalProperties":false});
        let r = v(s, json!({"a": 1, "b": [1, 2.5], "z": null}));
        assert_eq!(
            r,
            vec![
                "$.c: expected present, got missing",
                "$.a: expected string, got number 1",
                "$.b[1]: expected integer, got number 2.5",
                "$.z: expected no additional property, got null",
            ]
        );
    }

    #[test]
    fn const_enum_anyof_ref() {
        assert_eq!(v(json!({"const": "x"}), json!("y")), vec!["$: expected string \"x\", got string \"y\""]);
        assert_eq!(v(json!({"enum": ["a", 1]}), json!(2)), vec!["$: expected one of string \"a\", number 1, got number 2"]);
        assert_eq!(v(json!({"anyOf": [{"type":"string"},{"type":"null"}]}), json!(3)), vec!["$: expected one of 2 variants, got number 3"]);
        let tree = json!({"$defs":{"n":{"type":"object","properties":{"k":{"$ref":"#/$defs/n"}},"required":[]}},"$ref":"#/$defs/n"});
        assert!(validate(&tree, &json!({"k":{"k":{}}})).is_empty());
        assert_eq!(v(json!({"$ref":"#/nope"}), json!(1)), vec!["$: expected schema #/nope, got unresolved $ref"]);
    }

    #[test]
    fn string_lengths_count_utf16_units_and_arabic_works() {
        // 😀 is 2 UTF-16 units
        assert_eq!(v(json!({"type":"string","maxLength":1}), json!("😀")), vec!["$: expected string length <= 1, got length 2"]);
        assert!(v(json!({"type":"string","minLength":4,"maxLength":4}), json!("مرحبا")).len() == 1);
        assert!(v(json!({"type":"string","pattern":"^[\\u0600-\\u06FF]+$"}), json!("مرحبا")).is_empty());
        let long = "ي".repeat(30);
        let r = v(json!({"const": 1}), json!(long));
        assert!(r[0].contains('…'));
    }

    #[test]
    fn numbers_tuples_and_empty_schema() {
        assert_eq!(v(json!({"type":"number","minimum":1,"exclusiveMaximum":5}), json!(5)), vec!["$: expected < 5, got number 5"]);
        let t = json!({"type":"array","prefixItems":[{"type":"string"},{"type":"number"}],"items":{"type":"boolean"},"minItems":2});
        assert_eq!(v(t.clone(), json!(["a", 1, true])), Vec::<String>::new());
        assert_eq!(v(t, json!(["a", 1, "x"])), vec!["$[2]: expected boolean, got string \"x\""]);
        assert!(v(json!({}), json!({"anything": [1, null]})).is_empty());
        assert_eq!(v(json!({"type":["string","null"]}), json!(1)), vec!["$: expected string | null, got number 1"]);
    }
}

/// The validator an `EngineConfig` takes.
pub fn validator() -> crate::engine::ValidateFn {
    Box::new(|schema, value| validate(schema, value))
}
