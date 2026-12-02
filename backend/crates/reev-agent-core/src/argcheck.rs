//! Tool-call argument validation against the tool's input schema, run before permission and execution.
//! Structural checks only (type, required, enum, const, nested properties/items, min/max, oneOf/anyOf);
//! unknown keys are allowed and nothing is coerced or repaired: a wrong call is refused with a corrective error.
use serde_json::Value;

fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(n) => {
            if n.is_i64() || n.is_u64() || n.as_f64().map_or(false, |f| f.fract() == 0.0) {
                "integer"
            } else {
                "number"
            }
        }
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn matches_type(want: &str, v: &Value) -> bool {
    match want {
        "integer" => type_name(v) == "integer",
        "number" => v.is_number(),
        "string" => v.is_string(),
        "boolean" => v.is_boolean(),
        "object" => v.is_object(),
        "array" => v.is_array(),
        "null" => v.is_null(),
        _ => true,
    }
}

fn short(v: &Value) -> String {
    let s = v.to_string();
    if s.chars().count() > 80 {
        format!("{}…", s.chars().take(80).collect::<String>())
    } else {
        s
    }
}

/// A minimal valid example built from the schema: required fields only, first enum value, placeholders by type.
pub fn example(schema: &Value) -> Value {
    let Some(o) = schema.as_object() else { return Value::Null };
    if let Some(c) = o.get("const") {
        return c.clone();
    }
    if let Some(e) = o.get("enum").and_then(Value::as_array).and_then(|a| a.first()) {
        return e.clone();
    }
    if let Some(a) = o.get("anyOf").or_else(|| o.get("oneOf")).and_then(Value::as_array).and_then(|a| a.first()) {
        return example(a);
    }
    let ty = match o.get("type") {
        Some(Value::String(s)) => s.as_str(),
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).find(|s| *s != "null").unwrap_or("string"),
        _ => if o.contains_key("properties") { "object" } else { "string" },
    };
    match ty {
        "object" => {
            let req: Vec<&str> = o.get("required").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
            let mut m = serde_json::Map::new();
            for k in req {
                m.insert(k.to_string(), example(o.get("properties").and_then(|p| p.get(k)).unwrap_or(&Value::Null)));
            }
            Value::Object(m)
        }
        "integer" => Value::from(o.get("minimum").and_then(Value::as_i64).unwrap_or(1)),
        "number" => Value::from(o.get("minimum").and_then(Value::as_f64).unwrap_or(1.0)),
        "boolean" => Value::Bool(true),
        "array" => Value::Array(vec![o.get("items").map(example).unwrap_or(Value::String("text".into()))]),
        _ => Value::String("text".into()),
    }
}

fn at(path: &str, key: &str) -> String {
    if path.is_empty() {
        key.to_string()
    } else {
        format!("{path}.{key}")
    }
}

pub fn check(schema: &Value, value: &Value) -> Vec<String> {
    let mut out = vec![];
    walk(schema, value, "", &mut out);
    out
}

fn walk(schema: &Value, v: &Value, path: &str, out: &mut Vec<String>) {
    let Some(o) = schema.as_object() else { return };
    let here = if path.is_empty() { "arguments" } else { path };
    for k in ["anyOf", "oneOf"] {
        if let Some(alts) = o.get(k).and_then(Value::as_array) {
            if !alts.is_empty() && !alts.iter().any(|a| check(a, v).is_empty()) {
                out.push(format!("field `{here}`: {} does not match any allowed shape; send one of the shapes in the schema", short(v)));
                return;
            }
        }
    }
    if let Some(t) = o.get("type") {
        let ok = match t {
            Value::String(s) => matches_type(s, v),
            Value::Array(a) => a.iter().filter_map(Value::as_str).any(|s| matches_type(s, v)),
            _ => true,
        };
        if !ok {
            let want = match t {
                Value::String(s) => s.clone(),
                Value::Array(a) => a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("|"),
                _ => String::new(),
            };
            let mut m = format!("field `{here}`: expected {want}, but you sent {} ({})", short(v), type_name(v));
            if let Some(s) = v.as_str() {
                if (want == "integer" || want == "number") && s.trim().parse::<f64>().is_ok() {
                    m.push_str(&format!(". Send the number without quotes: {}", s.trim()));
                } else if want == "boolean" && matches!(s, "true" | "false") {
                    m.push_str(&format!(". Send the boolean without quotes: {s}"));
                }
            } else if want == "string" && (v.is_number() || v.is_boolean()) {
                m.push_str(&format!(". Send it as a string: \"{v}\""));
            } else if want == "array" && !v.is_array() {
                m.push_str(&format!(". Wrap it in a list: [{v}]"));
            }
            if let Some(d) = o.get("description").and_then(Value::as_str) {
                m.push_str(&format!(". ({})", d.chars().take(160).collect::<String>()));
            }
            out.push(m);
            return;
        }
    }
    if let Some(e) = o.get("enum").and_then(Value::as_array) {
        if !e.contains(v) {
            out.push(format!("field `{here}`: must be exactly one of {} (you sent {})", Value::Array(e.clone()), short(v)));
        }
    }
    if let Some(c) = o.get("const") {
        if c != v {
            out.push(format!("field `{here}`: must equal {c} (you sent {})", short(v)));
        }
    }
    if let Some(n) = v.as_f64() {
        if let Some(m) = o.get("minimum").and_then(Value::as_f64) {
            if n < m {
                out.push(format!("field `{here}`: must be >= {m} (you sent {n})"));
            }
        }
        if let Some(m) = o.get("maximum").and_then(Value::as_f64) {
            if n > m {
                out.push(format!("field `{here}`: must be <= {m} (you sent {n})"));
            }
        }
    }
    if let Some(obj) = v.as_object() {
        if let Some(req) = o.get("required").and_then(Value::as_array) {
            for r in req.iter().filter_map(Value::as_str) {
                if !obj.contains_key(r) {
                    let sub = o.get("properties").and_then(|p| p.get(r));
                    let ty = sub.and_then(|s| s.get("type")).and_then(Value::as_str).unwrap_or("value");
                    let mut m = format!("field `{}`: required but missing (type {ty}", at(path, r));
                    if let Some(e) = sub.and_then(|s| s.get("enum")) {
                        m.push_str(&format!(", one of {e}"));
                    }
                    m.push(')');
                    if let Some(d) = sub.and_then(|s| s.get("description")).and_then(Value::as_str) {
                        m.push_str(&format!(". {}", d.chars().take(160).collect::<String>()));
                    }
                    out.push(m);
                }
            }
        }
        if let Some(props) = o.get("properties").and_then(Value::as_object) {
            for (k, sub) in props {
                if let Some(x) = obj.get(k) {
                    walk(sub, x, &at(path, k), out);
                }
            }
        }
    }
    if let (Some(arr), Some(items)) = (v.as_array(), o.get("items")) {
        for (i, x) in arr.iter().enumerate().take(50) {
            walk(items, x, &format!("{}[{i}]", if path.is_empty() { "arguments" } else { path }), out);
        }
    }
}

/// The corrective message the model receives. `attempt` is the count of invalid calls to this tool in the turn.
/// Written for weak models: what is wrong, field by field, what was sent, and a minimal valid call to copy.
pub fn corrective(tool: &str, schema: &Value, problems: &[String], attempt: u32, sent: &Value) -> String {
    let mut s = format!("ERROR: the call to `{tool}` had invalid arguments and was NOT executed. Nothing changed.\nProblems:\n");
    for p in problems.iter().take(8) {
        s.push_str(&format!("- {p}\n"));
    }
    if problems.len() > 8 {
        s.push_str(&format!("- (+{} more)\n", problems.len() - 8));
    }
    let cut = |x: String, n: usize| if x.chars().count() > n { format!("{}…", x.chars().take(n).collect::<String>()) } else { x };
    s.push_str(&format!("You sent: {}\n", cut(sent.to_string(), 400)));
    s.push_str(&format!("A valid call looks like: {}\n", cut(example(schema).to_string(), 400)));
    s.push_str(&format!("Full input schema: {}\n", cut(schema.to_string(), 1200)));
    s.push_str("Call the tool again now with corrected arguments (JSON object, correct types, no extra quotes around numbers or booleans).");
    if attempt >= 2 {
        s.push_str(&format!(" This is invalid call #{attempt} to `{tool}` in this turn; if you cannot satisfy the schema, tell the user instead of retrying."));
    }
    s
}
