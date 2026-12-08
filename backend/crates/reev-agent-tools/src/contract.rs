//! Verbatim zcode CLI tool contracts (names, descriptions, modelInstructions, input/output JSON
//! schemas, permission specs, result budgets, timeouts, capability lines), dumped from the original
//! `zcode.cjs` `builtInTools` table into `contract/tools.json` by a Node dump hook (tooling only;
//! nothing Node ships). Tool handlers use these instead of hand-copied schemas so the provider-
//! visible contract stays letter-for-letter identical to the reference.
//!
//! This file is not a closed enumeration of what the model is offered: the registry is, and
//! `reev-android`'s `APP_NATIVE_TOOLS` declares the tools Reev owns that have no row here. So a row in
//! this file does not by itself mean a tool is reachable, and a missing row does not by itself mean a
//! tool is missing. The drift guard below and the app's advertised-surface guard are what keep the two
//! descriptions of the surface honest, and neither is complete without the other.
//!
//! Also home of the strict JSON-schema subset validator that replaces the zod `.strict()` parse
//! each original handler started with.

use serde_json::Value;
use std::sync::OnceLock;

/// One tool's contract, exactly as dumped.
#[derive(Debug, Clone)]
pub struct Contract {
    pub name: String,
    pub capability: String,
    /// Raw `meta` object: description, modelInstructions, and the flags
    /// (readOnly/destructive/concurrentSafe/allowedInPlanMode/shouldDefer/needsApproval/
    /// requiresUserInteraction/timeoutMs/maxOutputBytes/sideEffectScope/riskLevel/stopTurnOnSuccess).
    pub meta: Value,
    pub input_schema: Value,
    pub output_schema: Value,
    pub permission: Value,
    pub result_budget: Value,
    pub timeout: Value,
}

impl Contract {
    pub fn flag(&self, key: &str) -> bool {
        self.meta.get(key).and_then(Value::as_bool).unwrap_or(false)
    }
    /// `meta.maxOutputBytes` (the model-face byte budget), when declared.
    ///
    /// This is a BYTE ceiling, and it is not the same number as a character cap. WebFetch's row
    /// declares 200000 here while its own description caps the reply at 100,000 characters, because
    /// a two-byte script fills 200,000 bytes at that cap (`web::DECLARED_MAX_OUTPUT_BYTES` is
    /// `2 * web::MAX_FETCH_CHARS` on purpose). The row's `resultBudget` (100000) is the executor's
    /// trim, a second and separate bound. Neither number is a typo for the other: do not "fix" one
    /// to match the other. `web::tests::the_declared_ceiling_covers_the_worst_case` holds the
    /// declared ceiling to the code, and `a_hundred_thousand_arabic_characters_come_back_whole`
    /// holds it to the bytes an Arabic page actually returns.
    pub fn max_output_bytes(&self) -> Option<usize> {
        self.meta.get("maxOutputBytes").and_then(Value::as_u64).map(|n| n as usize)
    }
    /// Provider-visible description, composed exactly like the reference registry's
    /// `toolDescriptionForProvider`: description + "\n\nUsage:\n- <instruction line>...".
    pub fn provider_description(&self) -> String {
        let description = self.meta.get("description").and_then(Value::as_str).unwrap_or("");
        let instructions: Vec<&str> = self
            .meta
            .get("modelInstructions")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).collect())
            .unwrap_or_default();
        if instructions.is_empty() {
            return description.to_string();
        }
        let mut usage = String::from("Usage:");
        for line in instructions {
            usage.push_str("\n- ");
            usage.push_str(line);
        }
        if description.is_empty() {
            usage
        } else {
            format!("{description}\n\n{usage}")
        }
    }
}

/// Fill in the property descriptions a hand-written schema left out, from the contract row of the
/// same tool. A handler that writes its own `json!` schema is stating the shape, which is its
/// business; the sentence on each property is the contract's, and copying fifteen of them by hand
/// makes a second source for text that must not drift, which is the defect this file is about. A
/// description the schema already carries is left alone, so a handler that wants its own sentence
/// writes one. Returns how many were filled.
pub fn fill_property_descriptions(schema: &mut Value, contract_name: &str) -> usize {
    fn walk(node: &mut Value, want: &Value) -> usize {
        let mut filled = 0;
        match node {
            Value::Object(map) => {
                let want_map = want.as_object();
                for (key, child) in map.iter_mut() {
                    let want_child = want_map.and_then(|m| m.get(key));
                    if key == "properties" {
                        if let (Some(props), Some(want_props)) =
                            (child.as_object_mut(), want_child.and_then(Value::as_object))
                        {
                            for (name, prop) in props.iter_mut() {
                                let Some(want_prop) = want_props.get(name) else { continue };
                                if prop.get("description").is_some() {
                                    continue;
                                }
                                if let Some(text) = want_prop.get("description").and_then(Value::as_str) {
                                    if let Some(obj) = prop.as_object_mut() {
                                        obj.insert("description".to_string(), Value::String(text.to_string()));
                                        filled += 1;
                                    }
                                }
                            }
                        }
                    }
                    if let Some(want_child) = want_child {
                        filled += walk(child, want_child);
                    }
                }
            }
            Value::Array(items) => {
                if let Some(want_items) = want.as_array() {
                    for (i, item) in items.iter_mut().enumerate() {
                        if let Some(want_item) = want_items.get(i) {
                            filled += walk(item, want_item);
                        }
                    }
                }
            }
            _ => {}
        }
        filled
    }
    let Some(contract) = get(contract_name) else { return 0 };
    let want = contract.input_schema.clone();
    walk(schema, &want)
}

impl Contract {
    /// One dumped row, field for field.
    ///
    /// Public because a row can be parked outside `tools.json` and still be built the same way:
    /// `RespondToCoordinator`'s row lives in `contract/parked/` until a host provides a real
    /// `CoordinatorResponsePort` to serve it against.
    pub fn from_json(v: &Value) -> Contract {
        Contract {
            name: v["name"].as_str().unwrap_or_default().to_string(),
            capability: v["capability"].as_str().unwrap_or_default().to_string(),
            meta: v["meta"].clone(),
            input_schema: v["inputSchema"].clone(),
            output_schema: v["outputSchema"].clone(),
            permission: v["permission"].clone(),
            result_budget: v["resultBudget"].clone(),
            timeout: v["timeout"].clone(),
        }
    }
}

static CONTRACTS: OnceLock<Vec<Contract>> = OnceLock::new();

/// Every dumped built-in tool contract.
pub fn all() -> &'static [Contract] {
    CONTRACTS.get_or_init(|| {
        let raw: Vec<Value> = serde_json::from_str(include_str!("contract/tools.json")).expect("contract/tools.json is valid JSON");
        raw.into_iter().map(|v| Contract::from_json(&v)).collect()
    })
}

pub fn get(name: &str) -> Option<&'static Contract> {
    all().iter().find(|c| c.name == name)
}

/// One schema violation, shaped like the workflow submit violations (`<path>: expected <expected>, got <got>`).
#[derive(Debug, Clone, PartialEq)]
pub struct Violation {
    pub path: String,
    pub expected: String,
    pub got: String,
}

impl std::fmt::Display for Violation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.path.is_empty() {
            write!(f, "expected {}, got {}", self.expected, self.got)
        } else {
            write!(f, "{}: expected {}, got {}", self.path, self.expected, self.got)
        }
    }
}

pub fn format_violations(header: &str, violations: &[Violation]) -> String {
    if violations.is_empty() {
        return format!("{header}\n(no details provided)");
    }
    let mut out = String::from(header);
    for v in violations {
        out.push('\n');
        out.push_str(&v.to_string());
    }
    out
}

/// Validate `value` against the (subset of) JSON Schema the zcode contracts use.
/// Mirrors zod semantics where they differ from draft 2020-12:
/// - string lengths count UTF-16 code units (JS `String.length`), so Arabic BMP text counts one
///   per character and astral characters count two;
/// - `.strict()` objects reject unknown keys (additionalProperties: false).
pub fn validate(schema: &Value, value: &Value) -> Result<(), Vec<Violation>> {
    let mut out = Vec::new();
    validate_into(schema, value, "", &mut out);
    if out.is_empty() {
        Ok(())
    } else {
        Err(out)
    }
}

fn json_type(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(n) => {
            if n.as_f64().map(|f| f.fract() == 0.0).unwrap_or(false) {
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

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

fn type_matches(want: &str, v: &Value) -> bool {
    match want {
        "integer" => matches!(v, Value::Number(n) if n.as_f64().map(|f| f.fract() == 0.0).unwrap_or(false)),
        "number" => v.is_number(),
        "string" => v.is_string(),
        "boolean" => v.is_boolean(),
        "object" => v.is_object(),
        "array" => v.is_array(),
        "null" => v.is_null(),
        _ => true,
    }
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64()
}

fn push(out: &mut Vec<Violation>, path: &str, expected: impl Into<String>, got: impl Into<String>) {
    out.push(Violation { path: path.to_string(), expected: expected.into(), got: got.into() });
}

fn join_path(base: &str, key: &str) -> String {
    if base.is_empty() {
        key.to_string()
    } else {
        format!("{base}.{key}")
    }
}

fn validate_into(schema: &Value, value: &Value, path: &str, out: &mut Vec<Violation>) {
    let Some(obj) = schema.as_object() else { return };

    // combinators first (they wrap their own type checks)
    if let Some(one_of) = obj.get("oneOf").and_then(Value::as_array) {
        let matches = one_of.iter().filter(|s| validate(s, value).is_ok()).count();
        if matches != 1 {
            push(out, path, "exactly one matching variant", format!("{matches} matches"));
            return;
        }
        // fall through to any sibling keywords, as JSON Schema does
    }
    if let Some(any_of) = obj.get("anyOf").and_then(Value::as_array) {
        if !any_of.iter().any(|s| validate(s, value).is_ok()) {
            push(out, path, "at least one matching variant", "0 matches");
            return;
        }
    }
    if let Some(all_of) = obj.get("allOf").and_then(Value::as_array) {
        for s in all_of {
            validate_into(s, value, path, out);
        }
    }
    if let Some(not) = obj.get("not") {
        if validate(not, value).is_ok() {
            push(out, path, "value not matching the `not` schema", "a match");
        }
    }

    if let Some(c) = obj.get("const") {
        if c != value {
            push(out, path, format!("{}", c), format!("{value}"));
            return;
        }
    }
    if let Some(variants) = obj.get("enum").and_then(Value::as_array) {
        if !variants.iter().any(|v| v == value) {
            let list = variants.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", ");
            push(out, path, format!("one of {list}"), value.to_string());
            return;
        }
    }

    if let Some(t) = obj.get("type") {
        let ok = match t {
            Value::String(s) => type_matches(s, value),
            Value::Array(kinds) => kinds.iter().filter_map(Value::as_str).any(|k| type_matches(k, value)),
            _ => true,
        };
        if !ok {
            let want = match t {
                Value::String(s) => s.clone(),
                Value::Array(kinds) => kinds.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" | "),
                _ => "unknown".to_string(),
            };
            push(out, path, want, json_type(value));
            return; // deeper checks assume the type
        }
    }

    match value {
        Value::String(s) => {
            let len = utf16_len(s);
            if let Some(min) = obj.get("minLength").and_then(Value::as_u64) {
                if (len as u64) < min {
                    push(out, path, format!("string with at least {min} character(s)"), format!("{len} character(s)"));
                }
            }
            if let Some(max) = obj.get("maxLength").and_then(Value::as_u64) {
                if (len as u64) > max {
                    push(out, path, format!("string with at most {max} character(s)"), format!("{len} character(s)"));
                }
            }
            if let Some(pattern) = obj.get("pattern").and_then(Value::as_str) {
                if let Ok(re) = regex::Regex::new(pattern) {
                    if !re.is_match(s) {
                        let got: String = s.chars().take(80).collect();
                        push(out, path, format!("string matching /{pattern}/"), format!("{got:?}"));
                    }
                }
            }
        }
        Value::Number(_) => {
            let n = num(value).unwrap();
            if let Some(min) = obj.get("minimum").and_then(Value::as_f64) {
                if n < min {
                    push(out, path, format!("number >= {min}"), format!("{n}"));
                }
            }
            if let Some(max) = obj.get("maximum").and_then(Value::as_f64) {
                if n > max {
                    push(out, path, format!("number <= {max}"), format!("{n}"));
                }
            }
            if let Some(min) = obj.get("exclusiveMinimum").and_then(Value::as_f64) {
                if n <= min {
                    push(out, path, format!("number > {min}"), format!("{n}"));
                }
            }
            if let Some(max) = obj.get("exclusiveMaximum").and_then(Value::as_f64) {
                if n >= max {
                    push(out, path, format!("number < {max}"), format!("{n}"));
                }
            }
        }
        Value::Array(items) => {
            if let Some(min) = obj.get("minItems").and_then(Value::as_u64) {
                if (items.len() as u64) < min {
                    push(out, path, format!("array with at least {min} item(s)"), format!("{} item(s)", items.len()));
                }
            }
            if let Some(max) = obj.get("maxItems").and_then(Value::as_u64) {
                if (items.len() as u64) > max {
                    push(out, path, format!("array with at most {max} item(s)"), format!("{} item(s)", items.len()));
                }
            }
            match obj.get("items") {
                Some(item_schema @ Value::Object(_)) => {
                    for (i, item) in items.iter().enumerate() {
                        validate_into(item_schema, item, &join_path(path, &i.to_string()), out);
                    }
                }
                Some(Value::Array(tuple)) => {
                    for (i, (s, item)) in tuple.iter().zip(items.iter()).enumerate() {
                        validate_into(s, item, &join_path(path, &i.to_string()), out);
                    }
                }
                _ => {}
            }
        }
        Value::Object(map) => {
            let properties = obj.get("properties").and_then(Value::as_object);
            if let Some(required) = obj.get("required").and_then(Value::as_array) {
                for key in required.iter().filter_map(Value::as_str) {
                    if !map.contains_key(key) {
                        push(out, &join_path(path, key), "required", "missing");
                    }
                }
            }
            if let Some(pn) = obj.get("propertyNames") {
                for key in map.keys() {
                    validate_into(pn, &Value::String(key.clone()), &join_path(path, key), out);
                }
            }
            if let Some(properties) = properties {
                for (key, sub) in properties {
                    if let Some(v) = map.get(key) {
                        validate_into(sub, v, &join_path(path, key), out);
                    }
                }
                match obj.get("additionalProperties") {
                    Some(Value::Bool(false)) => {
                        for key in map.keys() {
                            if !properties.contains_key(key) {
                                push(out, &join_path(path, key), "recognized property", "unrecognized");
                            }
                        }
                    }
                    Some(extra @ Value::Object(_)) => {
                        for (key, v) in map {
                            if !properties.contains_key(key) {
                                validate_into(extra, v, &join_path(path, key), out);
                            }
                        }
                    }
                    _ => {}
                }
            } else if let Some(extra @ Value::Object(_)) = obj.get("additionalProperties") {
                for (key, v) in map {
                    validate_into(extra, v, &join_path(path, key), out);
                }
            }
        }
        _ => {}
    }
}

/// Behaviour divergences from the reference that this build made on purpose.
///
/// `KNOWN_DRIFT` below is about the schema. This list is about what a handler does with a field the
/// contract declares: the dump and the registered schema can agree with the reference letter for
/// letter and the behaviour still differ, and a divergence that lives only in a comment inside one
/// handler gets rediscovered as an oversight by the next reader.
///
/// Each line: `<Tool>: <field or behaviour> - <why this build does not follow the reference>`.
pub const KNOWN_BEHAVIOUR_DIVERGENCES: &[&str] = &[
    "Bash: dangerouslyDisableSandbox - declared in the contract and accepted, and nothing reads it. A \
     sandbox-disable is not a feature this build will add on the strength of a schema field: the \
     command still runs sandboxed, which is why the schema this runtime registers says the field is \
     ignored (bash.rs:619) rather than pretending otherwise.",
    "TodoWrite: priority - the reference requires it (apps/zcode-cli/packages/contracts/src/tools/todo.ts:28-32: \
     a strict zod object of content/status/priority with no default, and the handler parses \
     with that schema), and the contract here requires it too, but the model-facing adapter fills a \
     missing priority with \"medium\" (simple.rs:371, adapt_todo) before the schema check runs \
     (lib.rs:822), so a call that omits it is accepted as medium instead of refused.",
    "TodoWrite: status - the reference requires it too (the same object, todo.ts:28-32) and the \
     contract requires it, but the adapter fills a missing status with \"pending\" (simple.rs:367) \
     before the same check, so the call that gets a defaulted priority also gets a defaulted status.",
    "CreateWorkflow: flat saved_* spellings - the contract declares `saved: {name, args?, scope?}` and \
     closes the object, while the model-facing schema declares saved_name, saved_args and saved_scope \
     and the adapter builds that object from them (simple.rs:437-482, adapt_create_wf). Kept on \
     purpose: the leniency costs a model nothing and removing it would break one that learned the \
     flat form.",
    "SaveWorkflow: args as a string list - the contract declares args as an object of {type, \
     description?, required?, default?} per name, while the model-facing schema declares a list of \
     \"name:type[?][=default]\" strings and the adapter expands it (simple.rs:554-578), and it accepts \
     snake when_to_use for whenToUse (simple.rs:533). The shown description states the string form \
     (shown_description in saved_workflow_tools.rs); the declared type stays unenforceable.",
    "CronCreate: max_runs - the contract declares maxRuns; the model-facing schema declares the snake \
     max_runs and the adapter maps it, with 0 meaning unlimited and therefore omitted \
     (simple.rs:719-723).",
    "CronUpdate: max_runs - the same leniency as CronCreate, except that 0 clears the limit instead of \
     omitting it (simple.rs:755-759).",
    "ReadSessionContext: snake field spellings - the contract declares sessionId, maxTokens and \
     attachment{messageId, inputId?, index?}; the adapter also accepts session_id, max_tokens, \
     attachment_message_id, attachment_input_id and attachment_index and builds the nested object \
     from them (simple.rs:792-820).",
    "ListWorkflowRuns: status - the contract declares statuses and limit only; the adapter also \
     accepts a single `status` and folds it into statuses, with \"all\" meaning no filter \
     (simple.rs:402-420, adapt_list_runs).",
    "DeferredToolCall: input as a JSON string - the contract requires an object; the adapter parses a \
     string that holds one (simple.rs:846-851, adapt_deferred).",
    "WebFetch: maxOutputBytes 200000 against the reference's 100000 - the reference declares its \
     model budget in BYTES, MAX_WEBFETCH_MODEL_BYTES = 100_000 \
     (apps/zcode-cli/packages/core/src/tool/handlers/webfetch-constants.ts:6, wired as maxOutputBytes \
     and resultBudget.maxInlineBytes/maxModelBytes/preview.maxBytes at webfetch.ts:208,230-234), beside \
     MAX_MODEL_INPUT_CHARS = 100_000 CHARACTERS (:5). Ours keeps the character cap identical - \
     web.rs:75, 100_000 - and declares the byte ceiling at twice that (web.rs:81), because a character \
     is two bytes in Arabic: a byte ceiling equal to the character cap silently halves an Arabic page \
     while leaving an English one whole, and Arabic is a shipped locale rather than a corner case. \
     Deliberate, with the numbers held by tests on both sides - \
     web::tests::the_declared_ceiling_covers_the_worst_case (web.rs:1134) holds the declared ceiling \
     to the contract, and web::tests::a_hundred_thousand_arabic_characters_come_back_whole \
     (web.rs:1146) holds it to the bytes an Arabic page actually returns.",
];

#[cfg(test)]
/// Disagreements between the contract file and the registered schema, found by this guard on its
/// first run and not yet fixed. Each entry is the pattern the guard reports, plus one line saying
/// what the drift is and why it is tolerated. The reason is not decoration: an entry that cannot
/// say why it is tolerated is a decision nobody has taken, and a list without reasons is where such
/// a decision hides. Fixing one deletes its entry.
const KNOWN_DRIFT: &[(&str, &str)] = &[
];

mod tests {
    /// A line in the behaviour ledger is a claim about a tool this tree really has. One that names a
    /// tool nobody declares is a note about nothing, and it would send the next reader looking for a
    /// handler that does not exist.
    #[test]
    fn every_behaviour_divergence_names_a_declared_tool() {
        for line in super::KNOWN_BEHAVIOUR_DIVERGENCES {
            let tool = line.split(':').next().unwrap_or("").trim();
            assert!(!tool.is_empty(), "a ledger line must start with the tool name: {line}");
            assert!(super::get(tool).is_some(), "no contract entry for `{tool}` in: {line}");
        }
    }

    /// The contract file and the registered schema are two descriptions of one tool, and nothing
    /// compared them until ExitPlanMode was found with `additionalProperties: {}` in the file and
    /// nothing at all in the registered schema. This compares every tool this crate registers
    /// against its contract entry, and names the tool and the differing path.
    /// True when some `Tool` impl in this crate returns `name` from `name()`: the impls write the
    /// body either on the same line or on the next one, and both shapes are checked.
    fn implemented_anywhere(name: &str) -> bool {
        fn rs(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            let Ok(entries) = std::fs::read_dir(dir) else { return };
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() {
                    rs(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        let mut files = vec![];
        rs(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
        let needle = format!("\"{name}\"");
        files.iter().any(|f| {
            let Ok(text) = std::fs::read_to_string(f) else { return false };
            let lines: Vec<&str> = text.lines().collect();
            lines.iter().enumerate().any(|(i, line)| {
                line.contains("fn name(&self) -> &str")
                    && lines[i..lines.len().min(i + 4)].iter().any(|l| l.contains(&needle))
            })
        })
    }

    #[test]
    fn every_registered_tool_matches_its_contract_schema() {
        use std::collections::BTreeMap;
        fn flatten(v: &Value, prefix: &str, out: &mut BTreeMap<String, String>) {
            match v {
                Value::Object(m) if !m.is_empty() => {
                    for (k, x) in m {
                        flatten(x, &format!("{prefix}/{k}"), out);
                    }
                }
                Value::Array(a) if !a.is_empty() => {
                    for (i, x) in a.iter().enumerate() {
                        flatten(x, &format!("{prefix}/{i}"), out);
                    }
                }
                other => {
                    out.insert(if prefix.is_empty() { "<root>".to_string() } else { prefix.to_string() }, other.to_string());
                }
            }
        }
        // The registry the hosts build, not the bare one: `with_builtin` registers 13 of the 50
        // contract tools (18 tools in all - the other five have no row and are named in the app's
        // APP_NATIVE_TOOLS), and the other 37 are implemented but need a port. The testkit supplies
        // one refusing double per port, so this compares the tools the tree actually implements
        // instead of the handful a bare registry happens to reach.
        let r = reev_agent_tools_testkit::registry();
        let mut drift: Vec<String> = vec![];
        let mut skipped: Vec<String> = vec![];
        let mut compared = 0usize;
        for c in all() {
            let Some(tool) = r.get(&c.name) else {
                skipped.push(c.name.clone());
                continue;
            };
            compared += 1;
            let mut want = BTreeMap::new();
            flatten(&c.input_schema, "", &mut want);
            let mut got = BTreeMap::new();
            flatten(&tool.input_schema(), "", &mut got);
            let mut keys: Vec<&String> = want.keys().chain(got.keys()).collect();
            keys.sort();
            keys.dedup();
            for k in keys {
                // Descriptions are prose the handler writes for the model, and the reference text and
                // the port's wording differ on most tools by design; `$schema` is the contract file's
                // own header. Everything else is structure, and structure is what this guards.
                if k.ends_with("/description") || k.ends_with("$schema") {
                    continue;
                }
                let (a, b) = (want.get(k), got.get(k));
                if a != b {
                    let show = |x: Option<&String>| x.cloned().unwrap_or_else(|| "absent".to_string());
                    drift.push(format!("{}: {}: contract {}, registered {}", c.name, k, show(a), show(b)));
                }
            }
        }
        // Known, not accepted: every line here is a disagreement this guard found on its first run
        // and that is not fixed yet. Fixing one deletes its line; a new one fails the test. The list
        // is the work, and it is here rather than in a comment so it cannot go stale.
        assert_eq!(
            drift,
            KNOWN_DRIFT.iter().map(|(p, _)| p.to_string()).collect::<Vec<_>>(),
            "the registered schema and the contract entry disagree"
        );
        // Three categories, each checked rather than declared:
        //   reachable       - served by the testkit registry; that is what `compared` counts.
        //   feature-gated   - registered only under a cargo feature (`js`), gated on the same cfg as
        //                     the registration, so both branches are real lists.
        //   not implemented - no `Tool` impl in this crate returns the name; asserted below, so an
        //                     entry cannot become a place to park a name.
        let mut expected: Vec<&str> = reev_agent_tools_testkit::NOT_IMPLEMENTED.iter().map(|(n, _)| *n).collect();
        expected.extend_from_slice(reev_agent_tools_testkit::FEATURE_GATED);
        expected.sort_unstable();
        let mut skipped = skipped;
        skipped.sort_unstable();
        assert_eq!(skipped, expected, "the set of contract tools this registry does not reach changed");
        for (name, why) in reev_agent_tools_testkit::NOT_IMPLEMENTED {
            assert!(
                !implemented_anywhere(name),
                "{name} is listed as not implemented ({why}) but this crate now has a Tool impl that \
                 returns it - remove it from NOT_IMPLEMENTED"
            );
        }
        // 48, not 49: `RespondToCoordinator` was compared, and its contract row and its testkit
        // registration left together, so the reachable count dropped by one without the testkit
        // losing reach. A floor rather than an equality, so the entries this file gains stay out of it.
        assert!(compared >= 48, "the comparison reached only {compared} contract tools; the testkit reaches every implemented one");
        assert!(compared + skipped.len() == all().len(), "every contract tool is either compared or named as out of reach");
    }


    use super::*;
    use serde_json::json;

    /// One source: these handlers used to write their own prose while the contract held a second,
    /// unreachable copy - EnterPlanMode's was 3,997 characters the app never showed. Each now
    /// composes exactly what the contract holds, so the two cannot disagree, and an edit in the
    /// wrong place shows up here instead of in a device build.
    #[test]
    fn the_converted_handlers_read_their_description_from_the_contract() {
        let r = reev_agent_tools_testkit::registry();
        // Bash is not here: it reads the contract text and appends one sentence naming this runtime's
        // working-directory confinement, so it is a declared deviation in the guard below.
        let names = ["TodoRead", "EnterPlanMode", "Glob", "TaskStop", "DbSchema", "DbQuery",
            "DbRelation", "DbRules", "DbStatus", "DbLookup", "DbProfile", "TaskOutput",
            "Edit", "Read", "Grep", "TodoWrite", "ExitPlanMode"];
        let mut checked = 0;
        for name in names {
            let Some(tool) = r.get(name) else { continue };
            let want = get(name).expect("contract row").provider_description();
            assert_eq!(tool.description(), want, "{name} writes its own description instead of reading the contract");
            checked += 1;
        }
        assert!(checked >= 8, "only {checked} of the converted tools are reachable through the testkit");

        // WebSearch is the one converted handler that deviates, and it deviates by exactly one named
        // clause: the contract's index claim is about the host's search backend, which this crate
        // cannot keep true. Everything else in its text is the contract's, so a second edit smuggled
        // into that handler fails here.
        let ws = r.get("WebSearch").expect("WebSearch is registered");
        let want = get("WebSearch").expect("contract row").provider_description();
        assert_eq!(ws.description(), want.replace(crate::web::WEBSEARCH_CONTRACT_CLAUSE, crate::web::WEBSEARCH_LOCAL_CLAUSE),
            "WebSearch's only deviation from the contract text is the index clause");
        assert_ne!(ws.description(), want, "the clause is actually replaced, not left as the contract has it");
    }

    /// The model reads one description per tool, and it comes from one of two places: the contract
    /// row, or a handler that writes its own. The guard above compares schemas, so it never looks at
    /// the tool-level text at all, and the hand-written check below names 18 tools plus WebSearch.
    /// Walking every tool the testkit serves found five that serve text the contract does not hold,
    /// and nothing said so - a sixth could have been added with no test to notice.
    ///
    /// `Write` was the one with no reason at all: a paraphrase of the contract's own sentence, with
    /// no port-specific fact behind it, so the model read a second copy of one claim that could
    /// drift from the first. It now serves the contract text, the way Read and Edit already did.
    ///
    /// The list below is exact in both directions. A divergence that is not named fails and prints
    /// the tool and both strings; a named tool that has been fixed also fails, so an entry cannot rot
    /// into a permit for the next divergence.
    const DECLARED_DESCRIPTION_DEVIATIONS: &[(&str, &str)] = &[
        (
            "Bash",
            "this runtime confines the working directory to the workspace and resets a cwd that ends \
             outside it (bash.rs resets the tracked cwd and says so in the reply); the contract's text says nothing about any \
             confinement, so the handler appends one sentence saying what the model will hit",
        ),
        (
            "GetWorkflowRun",
            "the contract promises progress, token usage and the tail of the run's log narration; this \
             app tracks none of those, so workflow_runs::GET_DESCRIPTION names what it does answer",
        ),
        (
            "js",
            "this build embeds QuickJS, which has no module loader, and every call gets a fresh kernel \
             because a wedged or poisoned one cannot be interrupted from outside and the crate forbids \
             unsafe (jsrepl/tool.rs, the no-Node ruling); the handler rewrites the three sentences that \
             promise a persistent Node REPL, declarations that persist across calls and importModule, so \
             the model is told what it has instead of looking for a module system that is not there",
        ),
        (
            "ListWorkflowRuns",
            "the contract describes a per-project journal that keeps every run; this app keeps the most \
             recent ones, so the handler serves the bounded text from simple.rs",
        ),
        (
            "SaveWorkflow",
            "the contract text is kept and one paragraph appended: this port also accepts `args` as a \
             list of \"name:type\" strings (saved_workflow_tools::shown_description), held by \
             shown_description_documents_the_string_args_form",
        ),
        (
            "Skill",
            "the reference lists the available skills in system-reminder messages, which this app does \
             not send; the handler carries the list in its description instead",
        ),
        (
            "WebSearch",
            "the contract's index claim is about the host's search backend; the handler names the \
             configured one (web::WEBSEARCH_LOCAL_CLAUSE), held by \
             the_converted_handlers_read_their_description_from_the_contract",
        ),
    ];

    fn one_line(s: &str) -> String {
        s.replace('\n', "\\n")
    }

    /// Whether this build serves the tool at all. `js` ships only under `quickjs`, and a
    /// declaration for a tool the build does not serve is dormant rather than stale: the text it
    /// describes cannot be compared because there is no handler to compare it with. Both guards
    /// ask this one question, so the next feature-gated tool needs no new line in either of them.
    ///
    /// A macro because the guards hold the testkit's `Registry`, which is a different crate
    /// instance from this one whenever the features differ, so no single type name fits both.
    macro_rules! served_in_this_build {
        ($registry:expr, $name:expr) => {
            $registry.get($name).is_some()
        };
    }

    #[test]
    fn every_description_the_model_reads_is_the_contracts_or_a_declared_deviation() {
        let r = reev_agent_tools_testkit::registry();
        let mut equal = 0usize;
        let mut deviating: Vec<String> = vec![];
        for c in all() {
            let Some(tool) = r.get(&c.name) else { continue };
            if tool.description() == c.provider_description() {
                equal += 1;
                continue;
            }
            assert!(!tool.description().trim().is_empty(), "{} serves an empty description", c.name);
            deviating.push(c.name.clone());
        }
        deviating.sort();
        let declared: Vec<String> = DECLARED_DESCRIPTION_DEVIATIONS.iter().map(|(n, _)| n.to_string()).collect();
        // Undeclared divergences first, with both strings: that failure is read by a person, and the
        // person should not have to go looking for what the two sides say.
        let mut report = String::new();
        for name in &deviating {
            if declared.contains(name) {
                continue;
            }
            let want = get(name).expect("contract row").provider_description();
            let got = r.get(name).expect("served by the testkit").description();
            report.push_str(&format!("\n{name}:\n  contract: {}\n  handler:  {}\n", one_line(&want), one_line(&got)));
        }
        assert!(report.is_empty(), "these handlers write a description the contract does not hold:{report}");
        for name in &declared {
            if !served_in_this_build!(r, name) {
                continue;
            }
            assert!(
                deviating.contains(name),
                "{name} is declared as a deviation but serves the contract text now - delete its entry"
            );
        }
        for (name, reason) in DECLARED_DESCRIPTION_DEVIATIONS {
            assert!(!reason.trim().is_empty(), "{name} deviates for no stated reason");
            assert!(get(name).is_some(), "{name} is declared as a deviation but has no contract row");
        }
        // 43 of the 49 the testkit serves: 44 until Bash appended the sentence naming this runtime's
        // working-directory confinement and joined the declared list. A floor, so a tool this crate
        // gains does not move it; a handler that stops reading the contract fails above instead.
        assert!(equal >= 43, "only {equal} served tools read their description out of the contract");
    }

    /// The list above is asserted to exist, not to say anything in particular: a handler could drop
    /// the very sentence its deviation exists for and still pass as "different from the contract".
    /// This pins one claim per entry - the list Skill carries, the cap ListWorkflowRuns names, the
    /// error GetWorkflowRun reports, the contract text SaveWorkflow builds on, the one clause
    /// WebSearch swaps - so a deviation that stops deviating for its stated reason fails here.
    #[test]
    fn each_declared_deviation_still_says_what_its_reason_claims() {
        let r = reev_agent_tools_testkit::registry();
        let served = |n: &str| r.get(n).expect("served by the testkit").description();

        let skill = served("Skill");
        assert!(skill.contains("Available skills:"), "Skill no longer carries the list its deviation exists for: {skill}");
        let runs = served("ListWorkflowRuns");
        assert!(runs.contains("8 most recent"), "ListWorkflowRuns no longer names the cap its deviation exists for: {runs}");
        let one = served("GetWorkflowRun");
        assert!(one.contains("run_not_found"), "GetWorkflowRun no longer names the error its deviation exists for: {one}");

        let save = served("SaveWorkflow");
        let save_base = get("SaveWorkflow").expect("contract row").provider_description();
        assert!(save.starts_with(&save_base), "SaveWorkflow no longer keeps the contract text as its base: {save}");

        let web = served("WebSearch");
        let web_want = get("WebSearch").expect("contract row").provider_description();
        assert_eq!(
            web,
            web_want.replace(crate::web::WEBSEARCH_CONTRACT_CLAUSE, crate::web::WEBSEARCH_LOCAL_CLAUSE),
            "WebSearch's deviation is still exactly the one index clause"
        );
    }

    /// With the simple surface on the model reads `SIMPLE_TOOLS[..].description`; with it off it
    /// reads the handler's. Two texts on purpose - the simple one is the bounded form - so this does
    /// not compare them. What it holds is the set: every simple entry carries a non-empty
    /// description that is not a copy of the contract's (a copy means the short form was dropped and
    /// the surface quietly became the deep one), and no handler serves the simple text in the deep
    /// surface unless it is a declared deviation above - ListWorkflowRuns is. The exact count is
    /// asserted rather than floored, because the point is that this set is visible: a tool joining
    /// the simple surface is a change to what the model reads and should be looked at once.
    #[test]
    fn every_simple_surface_description_is_the_short_form_it_declares_to_be() {
        let r = reev_agent_tools_testkit::registry();
        let mut checked = 0usize;
        for st in crate::simple::SIMPLE_TOOLS {
            assert!(!st.description.trim().is_empty(), "{} has no simple description", st.name);
            let Some(contract) = get(st.name) else { continue };
            let long = contract.provider_description();
            assert_ne!(
                st.description, long,
                "{}'s simple description is a copy of the contract's, not the short form",
                st.name
            );
            if let Some(tool) = r.get(st.name) {
                if tool.description() != long {
                    assert!(
                        DECLARED_DESCRIPTION_DEVIATIONS.iter().any(|(n, _)| *n == st.name),
                        "{} serves the simple text in the deep surface without being a declared deviation",
                        st.name
                    );
                }
            }
            checked += 1;
        }
        assert_eq!(checked, 12, "the simple surface changed size - check what the model reads now");
    }

    /// A property the contract gives a sentence to, served with none, leaves the model reading a bare
    /// name where the reference gave it a line - and on a tool argument that is where a wrong call
    /// comes from. The schema guard skips every key ending `/description`, so 21 of these were
    /// invisible; TaskOutput's three are back and the other eighteen are named here.
    ///
    /// Only a property the served schema actually has counts: a property missing from the schema is
    /// the structural guard's business, not this one's. The list is exact in both directions, like the
    /// one above - an unnamed dropped sentence fails with the contract's text, and a named one that
    /// has been put back fails too.
    const MISSING_PROPERTY_DESCRIPTIONS: &[(&str, &str)] = &[
    ];

    #[test]
    fn every_property_the_contract_describes_is_described_in_the_served_schema() {
        use std::collections::BTreeMap;
        fn flat(v: &Value, prefix: &str, out: &mut BTreeMap<String, String>) {
            match v {
                Value::Object(m) if !m.is_empty() => {
                    for (k, x) in m {
                        flat(x, &format!("{prefix}/{k}"), out);
                    }
                }
                Value::Array(a) if !a.is_empty() => {
                    for (i, x) in a.iter().enumerate() {
                        flat(x, &format!("{prefix}/{i}"), out);
                    }
                }
                other => {
                    out.insert(prefix.to_string(), other.to_string());
                }
            }
        }
        let r = reev_agent_tools_testkit::registry();
        let mut missing: Vec<(String, String, String)> = vec![];
        for c in all() {
            let Some(tool) = r.get(&c.name) else { continue };
            let mut want = BTreeMap::new();
            flat(&c.input_schema, "", &mut want);
            let mut got = BTreeMap::new();
            flat(&tool.input_schema(), "", &mut got);
            for (k, text) in &want {
                if !k.ends_with("/description") || got.contains_key(k) {
                    continue;
                }
                let prop = k.strip_suffix("/description").unwrap_or(k).to_string();
                if !got.keys().any(|g| g == &prop || g.starts_with(&format!("{prop}/"))) {
                    continue;
                }
                missing.push((c.name.clone(), prop, text.clone()));
            }
        }
        missing.sort();
        let found: Vec<(String, String)> = missing.iter().map(|(t, p, _)| (t.clone(), p.clone())).collect();
        let declared: Vec<(String, String)> =
            MISSING_PROPERTY_DESCRIPTIONS.iter().map(|(t, p)| (t.to_string(), p.to_string())).collect();
        let mut report = String::new();
        for (t, p, text) in &missing {
            if declared.contains(&(t.clone(), p.clone())) {
                continue;
            }
            report.push_str(&format!("\n{t} {p}: the contract says {}\n", one_line(text)));
        }
        assert!(report.is_empty(), "these served properties have no description where the contract has one:{report}");
        for (t, p) in &declared {
            assert!(
                found.contains(&(t.clone(), p.clone())),
                "{t} {p} is declared as missing its description but has one now - delete its entry"
            );
        }
    }

    /// A property description that both sides carry and that says something different is the third
    /// shape in this family: the model reads our sentence, the reference's is in the file, and no
    /// test compares the two. Fifteen did when this landed, in three kinds that are not the same
    /// defect - a paraphrase, a paraphrase that drops a fact the model needed, and a sentence about
    /// this port that the reference's does not make. They are named here with their tool and path so
    /// the set is visible and each one is a decision rather than a drift.
    const DIFFERING_PROPERTY_DESCRIPTIONS: &[(&str, &str, &str)] = &[
        ("Bash", "/properties/dangerouslyDisableSandbox", "port truth: this runtime has a workspace sandbox and no way to disable it, so the flag is refused by name"),
        ("DbQuery", "/properties/sql", "port truth: states the contract's own maxLength (100000) in the sentence"),
        ("DbSchema", "/properties/scope", "port truth: the enum is enforced here, the rest is the host's decision (db_tools.rs:114)"),
        ("DbSearch", "/properties/query", "port truth: states the contract's own maxLength (300), enforced at db_tools.rs:234"),
        ("DbStatus", "/properties/entityIds", "port truth: names the cap the contract declares as maxItems 100 and the code enforces at db_tools.rs:601"),
        ("Grep", "/properties/-n", "the same claim without naming rg -n, a flag this handler never passes"),
        ("Grep", "/properties/-o", "the reference's facts with the rg spelling left out, which this handler never passes"),
        ("Grep", "/properties/glob", "the same claim without the rg --glob clause, a flag this handler never passes"),
        ("Grep", "/properties/path", "the same claim without the rg PATH spelling, which this handler never passes"),
        ("Grep", "/properties/type", "port truth: names the known set, the long spellings and the any-other-name glob (search_tools::type_globs)"),
        ("js", "/properties/code", "port truth: names the embedded session, not the Node REPL the contract's parameter text names (jsrepl/tool.rs::quickjs_input_schema)"),
    ];

    #[test]
    fn a_property_description_that_differs_is_a_declared_decision() {
        use std::collections::BTreeMap;
        fn flat(v: &Value, prefix: &str, out: &mut BTreeMap<String, String>) {
            match v {
                Value::Object(m) if !m.is_empty() => {
                    for (k, x) in m {
                        flat(x, &format!("{prefix}/{k}"), out);
                    }
                }
                Value::Array(a) if !a.is_empty() => {
                    for (i, x) in a.iter().enumerate() {
                        flat(x, &format!("{prefix}/{i}"), out);
                    }
                }
                other => {
                    out.insert(prefix.to_string(), other.to_string());
                }
            }
        }
        let r = reev_agent_tools_testkit::registry();
        let mut differing: Vec<(String, String, String, String)> = vec![];
        for c in all() {
            let Some(tool) = r.get(&c.name) else { continue };
            let mut want = BTreeMap::new();
            flat(&c.input_schema, "", &mut want);
            let mut got = BTreeMap::new();
            flat(&tool.input_schema(), "", &mut got);
            for (k, ours) in &want {
                if !k.ends_with("/description") {
                    continue;
                }
                let Some(theirs) = got.get(k) else { continue };
                if theirs == ours {
                    continue;
                }
                differing.push((
                    c.name.clone(),
                    k.strip_suffix("/description").unwrap_or(k).to_string(),
                    ours.clone(),
                    theirs.clone(),
                ));
            }
        }
        differing.sort();
        let declared: Vec<(String, String)> =
            DIFFERING_PROPERTY_DESCRIPTIONS.iter().map(|(t, p, _)| (t.to_string(), p.to_string())).collect();
        let found: Vec<(String, String)> = differing.iter().map(|(t, p, _, _)| (t.clone(), p.clone())).collect();
        let mut report = String::new();
        for (t, p, ours, theirs) in &differing {
            if declared.contains(&(t.clone(), p.clone())) {
                continue;
            }
            report.push_str(&format!(
                "\n{t} {p}:\n  contract: {}\n  served:   {}\n",
                one_line(ours),
                one_line(theirs)
            ));
        }
        assert!(report.is_empty(), "these property descriptions differ and are not declared:{report}");
        for (t, p, reason) in DIFFERING_PROPERTY_DESCRIPTIONS {
            assert!(!reason.trim().is_empty(), "{t} {p} differs for no stated reason");
            if !served_in_this_build!(r, t) {
                continue;
            }
            assert!(
                found.contains(&(t.to_string(), p.to_string())),
                "{t} {p} is declared as differing but says the same thing now - delete its entry"
            );
        }
    }

    /// A contract claim that contradicts the tree is worse than a thin description, because it
    /// ships. Two did: Read promised video input this port cannot produce, and Bash promised a
    /// login shell initialised from the profile plus a `gh` CLI that the device does not have.
    /// This is the narrow check the broad one would have been - the specific claims that were
    /// false, asserted absent from what a model now reads.
    #[test]
    fn no_shipped_description_promises_what_the_tree_cannot_do() {
        let r = reev_agent_tools_testkit::registry();
        let read = r.get("Read").expect("Read is registered").description();
        assert!(!read.contains("video"), "Read promises video input; fs_tools.rs reads images only: {read}");
        let bash = r.get("Bash").expect("Bash is registered").description();
        for claim in ["gh CLI", "user's profile", "git rebase -i"] {
            assert!(!bash.contains(claim), "Bash promises {claim}, which this device does not have: {bash}");
        }
        let web = r.get("WebSearch").expect("WebSearch is registered").description();
        assert!(!web.contains("December 2026"), "WebSearch carries a hardcoded month that is wrong after it: {web}");
    }

    /// A description that tells the model to pass an argument the tool refuses is the same defect as
    /// DbRules inviting a `category`: the model spends a turn, the call comes back rejected, and the
    /// text read perfectly plausibly on the way in. `ResolveWorkflowQuestion` said to continue a run
    /// "via CreateWorkflow's `resume_from`"; CreateWorkflow has no such field, `workflow_create.rs`
    /// refuses it by name, and the working route is AmendWorkflow with the run_id and the corrected
    /// script.
    ///
    /// So: every backticked word in a row's description and modelInstructions has to be something
    /// that row's own schema declares (a property or an accepted value, at any depth, in the input or
    /// output schema). The comparison is against the schema and not against the sentence, because the
    /// sentence was the part that looked right. The list below is the exceptions - backticked words
    /// that are not arguments at all (a sibling tool's name, a shell command, a JS keyword, a state a
    /// status field takes). It is exact in both directions: a new pair fails, and a pair that no
    /// longer occurs fails too, so the list cannot quietly rot into a permit.
    ///
    /// What this does not cover: a plain-prose argument name with no backticks, an argument that
    /// exists but is described with the wrong effect, and handlers, which are outside this file.
    /// `("ListWorkflowRuns", "resumed_from")` is the one baseline pair that is a real field name
    /// rather than prose, so a description that started telling the model to *pass* it would not be
    /// caught here.
    const NON_ARGUMENT_BACKTICKS: &[(&str, &str)] = &[
        ("Agent", "Explore"),
        ("Bash", "cd"),
        ("Grep", "grep"),
        ("Grep", "rg"),
        ("ListModels", "disabled"),
        ("ListModels", "subagent_model"),
        ("ListWorkflowRuns", "resumed_from"),
        ("ListWorkflowRuns", "stop_reason"),
        ("ListWorkflowRuns", "superseded_by"),
        ("ResumeWorkflowRun", "errored"),
        ("ResumeWorkflowRun", "interrupted"),
        ("ResumeWorkflowRun", "model"),
        ("ResumeWorkflowRun", "provider"),
        ("ResumeWorkflowRun", "stopped"),
        ("ResumeWorkflowRun", "superseded"),
        ("ResumeWorkflowRun", "user"),
        ("SaveWorkflow", "saved"),
        ("SendMessage", "agentId"),
        ("Task", "Explore"),
        ("js", "class"),
        ("js", "command"),
        ("js", "const"),
        ("js", "function"),
        ("js", "let"),
        ("js", "var"),
    ];

    #[test]
    fn a_description_does_not_name_an_argument_its_tool_refuses() {
        use std::collections::BTreeSet;

        fn declared_words(v: &Value, out: &mut BTreeSet<String>) {
            match v {
                Value::Object(m) => {
                    for (k, x) in m {
                        out.insert(k.clone());
                        declared_words(x, out);
                    }
                }
                Value::Array(a) => {
                    for x in a {
                        declared_words(x, out);
                    }
                }
                Value::String(s) => {
                    out.insert(s.clone());
                }
                _ => {}
            }
        }

        fn backticked(text: &str) -> Vec<&str> {
            text.split('`').skip(1).step_by(2).map(str::trim).collect()
        }

        let tool_names: BTreeSet<&str> = all().iter().map(|c| c.name.as_str()).collect();
        let mut found: BTreeSet<(String, String)> = BTreeSet::new();
        for c in all() {
            let mut declared = BTreeSet::new();
            declared_words(&c.input_schema, &mut declared);
            declared_words(&c.output_schema, &mut declared);

            let mut texts: Vec<&str> = vec![c.meta.get("description").and_then(Value::as_str).unwrap_or("")];
            if let Some(lines) = c.meta.get("modelInstructions").and_then(Value::as_array) {
                texts.extend(lines.iter().filter_map(Value::as_str));
            }
            for text in texts {
                for word in backticked(text) {
                    let identifier = (2..=40).contains(&word.len())
                        && word.starts_with(|ch: char| ch.is_ascii_alphabetic() || ch == '_')
                        && word.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_');
                    if !identifier || tool_names.contains(word) || declared.contains(word) {
                        continue;
                    }
                    found.insert((c.name.clone(), word.to_string()));
                }
            }
        }

        let known: BTreeSet<(String, String)> =
            NON_ARGUMENT_BACKTICKS.iter().map(|(t, w)| (t.to_string(), w.to_string())).collect();
        let new: Vec<_> = found.difference(&known).collect();
        let gone: Vec<_> = known.difference(&found).collect();
        assert!(
            new.is_empty() && gone.is_empty(),
            "a backticked word is not an argument its own tool accepts.\n  new (the text now names \
             something the schema does not have): {new:?}\n  gone (no longer occurs - delete it from \
             NON_ARGUMENT_BACKTICKS): {gone:?}"
        );
    }

    // ------------------------------------------------------------------ the reference snapshot
    //
    // Everything else in this file compares two things we wrote: the contract to the handler, the
    // model's input to the contract. A contract wrong the same way on both sides passed all of it.
    // This compares our contract to the REFERENCE's own provider-facing JSON Schema, from a
    // committed snapshot so the check runs on every `cargo test` with no node, no tsx and no
    // reference checkout.
    //
    // The snapshot is a COPY and can lag. The lag is visible: `provenance.generated_at` in the file,
    // and the regeneration command recorded beside it. Regenerate when the reference moves:
    //   tsx scripts/ref-schemas.ts <ref>/apps/zcode-cli/packages/contracts/src/tools \
    //       <ref>/apps/zcode-cli/packages/core/src/tool/handlers > /tmp/ref.json
    //   node scripts/ref-snapshot.mjs /tmp/ref.json \
    //       backend/crates/reev-agent-tools/src/contract/tools.json \
    //       backend/crates/reev-agent-tools/src/contract/reference-schemas.json
    //
    // The comparison is three-way, because the two lists do not line up and pretending they do is
    // how a guard turns into a red list: tools in both are compared property by property, tools only
    // we have and tools only the reference has are named with a reason each, and all three tables are
    // checked in both directions. An entry that no longer describes anything is a failure, so the
    // lists cannot rot into permits.
    //
    // A declared-and-ignored field is invisible to this check by construction: both sides can declare
    // it identically, and only a handler that reads the argument can tell you it does nothing, so a
    // green run here does NOT mean every contract is correct. DbQuery's `includeDeparted` was exactly
    // that case: the reference declares it and forwards it to a server that filters departed rows, we
    // declared it and db_tools.rs never read it, and this test stayed green through all of it. It is
    // removed now rather than caught - its entry below says why. Three of the four defects from
    // 2026-12-07 are in reach; the fourth needs a check that reads the handler, and this test says so
    // rather than implying otherwise.
    //
    // The parity authority is his app, not upstream ZCode. This dump was taken from his app's
    // builtInTools table and the snapshot above was generated from his app's contracts, so the
    // comparison in this test is parity against the app he ran. Upstream zai-org/ZCode is only how
    // we tell what he inherited from what he added: a difference from upstream is not a defect, it
    // is a place his app diverged, and this tree follows his app.
    //
    // Comparing our contract against upstream 3.16.2 itself (package.json 3.16.2, commit 3c5b227)
    // turns up exactly four such divergences. Each one is his app's own contract, read off the
    // snapshot's `export` field above rather than inferred from it:
    //   AskUserQuestion  answers, annotations and metadata are absent. Upstream declares all three
    //                    (packages/contracts/src/tools/ask-user-question.ts:123,127,133); his app's
    //                    AskUserQuestionInputJsonSchema does not. They are client-injected fields,
    //                    and this tree answers through the interaction response instead
    //                    (app/lib/screens/state_session_controller.dart:2542), so nothing here
    //                    reads them. 993 bytes smaller at the model face than upstream.
    //   TaskOutput       block and timeout are not required. Upstream requires both and says why in
    //                    a comment (upstream zai-org/ZCode 3.16.2, at the same path); his app gives
    //                    both a default and requires only task_id
    //                    (apps/zcode-cli/packages/contracts/src/tools/task-output.ts:25-32), and
    //                    bash.rs:835-836 applies those same defaults.
    //   ToolSearch       max_results is not required. Upstream 3.16.2 required it (upstream
    //                    zai-org/ZCode 3.16.2, at the same path); the copy makes it optional with a
    //                    default of 5
    //                    (apps/zcode-cli/packages/contracts/src/tools/tool-search.ts:42-47), and its
    //                    own note at :53-55 records that requiring it made strict providers reject
    //                    valid calls, so this row is a deviation from 3.16.2 only. His app gives it
    //                    a default and requires only query, and catalog.rs:218-224 defaults it to 5
    //                    on both the NaN branch and the branch for an omitted value.
    //   TodoWrite        todos' description says multiple in_progress items are allowed. Upstream's
    //                    text says at most one (upstream zai-org/ZCode 3.16.2, at the same path) and
    //                    its handler does not enforce that either, while his app's own text allows
    //                    several (apps/zcode-cli/packages/contracts/src/tools/todo.ts:59-61), which
    //                    is the accurate wording.
    // Regenerating the snapshot from upstream instead of from his app would turn these four into
    // diffs. That is a change of authority, not a regression.
    const REFERENCE_DEVIATIONS: &[(&str, &str, &str)] = &[
        ("DbLookup", "/properties/limit", "we bound limit to 1-50, the range the description states; the reference leaves it unbounded (db_tools.rs)"),
        ("DbLookup", "/required", "entityType is required here: every lookup path in db_tools.rs reads it first. The reference does not require it, so ours is stricter on purpose"),
        ("DbQuery", "/properties/sql", "the statement is capped at 100,000 characters; the reference has no bound"),
        ("DbQuery", "/properties/includeDeparted", "removed here, not ported: the reference's contract declares the flag and the automatic departure filter it skips (apps/zcode-cli/packages/core/src/tool/handlers/db-query.ts:15-24, whose tool entry description at :237-241 says the automatic departure filter is skipped when it is set; contract/reference-schemas.json:729 records the same flag from the generated copy of 2026-12-06), but the server that applies that filter (db-query-broker.ts, apps/zcode-cli/packages/bootstrap/src/zcode-protocol/db-query-broker.ts:43-53) is a server this build does not have, so what we depart from is that server's behaviour and not a schema nobody can see. This build queries the customer's database directly, so there is no server-side filter for a flag to skip and DbQueryPort::query carries only sql (ports.rs:570). twop.rs rule 2 now says DbQuery is unfiltered and DbStatus excludes departed rows"),
        ("DbSearch", "/properties/limit", "bounded to 1-50, matching the description; the reference has no bound"),
        ("DbSearch", "/properties/query", "capped at 300 characters; the reference has no bound"),
        ("ExitPlanMode", "/additionalProperties", "deliberate and documented: the handler reads plan and allowedPrompts only, so the schema it advertises must not tell the model that anything goes - todo.rs asserts this strictness (exit_plan_mode_declares_that_it_accepts_only_what_it_reads). Stricter than the reference on purpose"),
        ("ReadSessionContext", "/anyOf", "the attachment branch: a call may name an attachment instead of a query (session_context.rs, the attachment branch)"),
        ("ReadSessionContext", "/required", "no top-level required field: either query or attachment satisfies the call, which is what the anyOf above says"),
        ("SendMessage", "/properties/act", "local extension: the speech act that decides whether a reply is routed back (messaging.rs). The reference has no equivalent - not a different vocabulary, none at all - so this is an addition of this tree rather than a divergence to align"),
        ("SendMessage", "/properties/conversation", "local extension: the conversation key a reply is routed by (messaging.rs:76)"),
        ("SendMessage", "/properties/inReplyTo", "local extension: the message this one answers (messaging.rs:77)"),
        ("WebFetch", "/required", "prompt is optional here: this tree does not answer it, and the description says so (web.rs:361-365). The reference requires it"),
        ("DeferredToolCall", "/properties/name/description", "we describe the property and the reference leaves it bare. The model-facing schema has described it since the simple schema existed, and the contract is what ToolSearch shows, so what a model reads should not depend on which of the two paths it came through"),
        ("DeferredToolCall", "/properties/input/description", "described here, bare in the reference. The wording is the contract's rather than the model's: it says the input has to match the named tool's schema, and leaves the JSON-string leniency to the adapter that accepts it (simple.rs, flex_obj)"),
        ("SaveWorkflow", "/properties/overwrite/description", "described here, bare in the reference. The text states what the handler does when the name already exists - it reports that the target exists instead of writing (saved_workflow_store.rs:430) - which is what a model needs in order to decide whether to pass it"),
        ("SaveWorkflow", "/properties/path/description", "described here, bare in the reference: path and script_path are the same input under two names, and the contract has to say so where the model reads it"),
        ("SaveWorkflow", "/properties/shadowing", "removed here, not ported as an input: the reference declares it, but nothing in this tree reads it off a call. Shadowing is an outcome the save result reports - the store works it out from the other archive after the write (saved_workflow_store.rs:447-461) and SaveWorkflow's text explains it (saved_workflow_tools.rs:181-187); SavedWorkflowDraft has no field for it, so a caller's value was accepted and then dropped. simple.rs's model-facing schema drops it too, so the model is not shown a knob that does nothing"),
        ("CreateWorkflow", "/properties/saved/properties/path", "removed here, not ported: the reference's saved source carries a path alongside the name, but this tree resolves a saved workflow by name and scope only (SavedWorkflowFiles::resolve(cwd, name, scope); workflow_create.rs:274-278), so a path passed here was accepted and then ignored - a model pointing at a file got whichever file that name resolved to, or \"No saved workflow named ...\" for a file that exists. simple.rs's model-facing schema drops saved_path too"),
        ("CreateWorkflow", "/properties/saved/description", "ours says `path` is the resolved location and cannot be passed; the reference's text does not, and its schema comment says the same thing in Chinese (apps/zcode-cli/packages/contracts/src/tools/create-workflow.ts:67-68: the model does not fill it)"),
    ];

    /// Tools we ship that the snapshot has no schema for. Each reason says which kind of gap it is:
    /// a reference tool the snapshot could not cover, or a tool the reference does not have.
    const REFERENCE_SNAPSHOT_GAPS: &[(&str, &str)] = &[
        ("Read", "snapshot gap, not a deviation: the reference defines Read at apps/zcode-cli/packages/contracts/src/tools/read.ts:100-102, but its module imports @zcode/shared at :7 and the archive carries that workspace package as source only (packages/shared/src, no node_modules), so the bare specifier does not resolve and the generator could not import it"),
        ("Task", "the reference has no separate Task entry in the snapshot; our Task composes Agent's description and schema (agent.rs:147-152)"),
        ("submit_result", "snapshot gap: the reference's SubmitResult handler schema is not zod v3, so the generator skipped it (its skip list records that)"),
    ];

    /// Tools the reference has that we do not serve.
    const REFERENCE_ONLY: &[(&str, &str)] = &[(
        "RespondToCoordinator",
        "removed on purpose: no host in this tree provides a CoordinatorResponsePort, so the entry promised a tool the model could not reach. Its row is parked in messaging::parked_contract",
    )];

    fn flatten_schema(v: &Value, prefix: &str, out: &mut std::collections::BTreeMap<String, String>) {
        // $schema and $id are provenance, and an empty additionalProperties object says nothing.
        const SKIP: [&str; 5] = ["$schema", "$id", "$ref", "$defs", "definitions"];
        match v {
            Value::Object(m) => {
                let kept: Vec<(&String, &Value)> = m
                    .iter()
                    .filter(|(k, x)| !SKIP.contains(&k.as_str()) && !(k.as_str() == "additionalProperties" && x.as_object().map(|o| o.is_empty()).unwrap_or(false)))
                    .collect();
                if kept.is_empty() {
                    out.insert(if prefix.is_empty() { "<root>".to_string() } else { prefix.to_string() }, "{}".to_string());
                    return;
                }
                for (k, x) in kept {
                    flatten_schema(x, &format!("{prefix}/{k}"), out);
                }
            }
            Value::Array(a) if !a.is_empty() => {
                for (i, x) in a.iter().enumerate() {
                    flatten_schema(x, &format!("{prefix}/{i}"), out);
                }
            }
            other => {
                out.insert(if prefix.is_empty() { "<root>".to_string() } else { prefix.to_string() }, other.to_string());
            }
        }
    }

    /// What a call must contain, in the schema the model is actually sent, against the contract.
    ///
    /// A strict comparison of the two cannot be an equality: the `simple` schemas rename properties
    /// (Grep's `-A` is `after`), shorten every description and write `integer` where the contract
    /// writes `number`. That is 286 field paths across 15 tools, and none of it is wrong. What is not
    /// a wording choice is what a call has to contain: a required field the model is never told about
    /// is a field it leaves out, and one it is told to send that the contract does not require is a
    /// field the handler may refuse. That is what this compares, and it is the check that would have
    /// caught TodoWrite's optional priority with its invented "Default medium" - the one defect in
    /// this tree that no check saw.
    ///
    /// An entry here is a difference we accept; an entry that no longer describes a difference fails,
    /// so the list cannot rot into a permit.
    const MODEL_FACING_REQUIRED_DEVIATIONS: &[(&str, &str, &str)] = &[
        ("TodoWrite", "/properties/todos/items/required/1", "the model-facing schema requires only `content`; adapt_todo fills a missing status with pending (simple.rs:320) before the contract's check runs, and the canonical handler requires all three (todo.rs:34). Declared, not fixed: the default predates the contract and removing it would reject calls models already make"),
        ("TodoWrite", "/properties/todos/items/required/2", "the same for priority, filled with medium (simple.rs:324); schema_todo's description says Default medium, which is where the invented default reaches the model"),
        ("ExitPlanMode", "/properties/allowedPrompts/items/required/0", "the model sends plain strings and adapt_exit_plan builds {tool: Bash, prompt} from each (simple.rs:206), so the item's two required fields are the adapter's, not the model's"),
        ("ExitPlanMode", "/properties/allowedPrompts/items/required/1", "as above: the prompt the model writes is the only part of the item it supplies"),
        ("ReadSessionContext", "/required/0", "the model-facing schema takes the flat snake_case form and adapt_session_ctx maps it into the contract's query/attachment union (simple.rs:738)"),
        ("ReadSessionContext", "/anyOf/0/required/0", "the union is the adapter's; the model never writes a query wrapper"),
        ("ReadSessionContext", "/anyOf/1/required/0", "as above: the attachment branch of the union is built by the adapter from attachment_message_id"),
        ("ReadSessionContext", "/properties/attachment/required/0", "the model writes attachment_message_id and the adapter builds attachment{messageId} (simple.rs:738)"),
        ("CreateWorkflow", "/properties/saved/required/0", "the model writes flat saved_name and adapt_create_wf builds saved{name} (simple.rs:390)"),
        ("SaveWorkflow", "/properties/args/additionalProperties/required/0", "the model writes \"name:type[?][=default]\" strings and adapt_save_wf expands them into the contract's object (simple.rs:461)"),
        ("SaveWorkflow", "/properties/args/additionalProperties/properties/required/type", "the per-argument required flag exists only in the expanded object; the model states it with a ? in the string (simple.rs:461)"),
        ("SaveWorkflow", "/properties/args/additionalProperties/properties/required/description", "as above: ? is the model's spelling of the flag, and the expanded object explains it to whoever reads it"),
    ];

    /// Every enum the schema declares, as its sorted value set per property path.
    fn enum_sets(schema: &Value) -> std::collections::BTreeMap<String, Vec<String>> {
        let mut flat = std::collections::BTreeMap::new();
        flatten_schema(schema, "", &mut flat);
        let mut sets: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
        for (k, v) in flat {
            if let Some(i) = k.find("/enum/") {
                sets.entry(k[..i].to_string()).or_default().push(v);
            }
        }
        for v in sets.values_mut() {
            v.sort();
        }
        sets
    }

    fn show_set(x: Option<&Vec<String>>) -> String {
        match x {
            Some(v) => format!("[{}]", v.join(",")),
            None => "absent".to_string(),
        }
    }

    fn model_facing_enum_drift() -> (usize, Vec<String>) {
        let mut compared = 0usize;
        let mut drift = vec![];
        for c in all() {
            let Some(st) = crate::simple::find(&c.name) else { continue };
            let want = enum_sets(&c.input_schema);
            let got = enum_sets(&(st.schema)());
            let mut paths: Vec<&String> = want.keys().chain(got.keys()).collect();
            paths.sort();
            paths.dedup();
            for p in paths {
                compared += 1;
                if want.get(p) != got.get(p) {
                    drift.push(format!("{}{}: model {} | contract {}", c.name, p, show_set(got.get(p)), show_set(want.get(p))));
                }
            }
        }
        (compared, drift)
    }

    fn model_facing_object_drift() -> (usize, Vec<String>) {
        let mut compared = 0usize;
        let mut drift = vec![];
        for c in all() {
            let Some(st) = crate::simple::find(&c.name) else { continue };
            let mut want = std::collections::BTreeMap::new();
            flatten_schema(&c.input_schema, "", &mut want);
            let mut got = std::collections::BTreeMap::new();
            flatten_schema(&(st.schema)(), "", &mut got);
            let mut keys: Vec<&String> = want.keys().chain(got.keys()).filter(|k| k.contains("additionalProperties")).collect();
            keys.sort();
            keys.dedup();
            for k in keys {
                compared += 1;
                let (a, b) = (want.get(k), got.get(k));
                if a != b {
                    let show = |x: Option<&String>| x.cloned().unwrap_or_else(|| "absent".to_string());
                    drift.push(format!("{}{}: model {} | contract {}", c.name, k, show(b), show(a)));
                }
            }
        }
        (compared, drift)
    }

    /// Whether a table row covers a drift line. A row whose path ends in `*` covers every path with
    /// that prefix, which is how one fact that spans a whole object stays one row instead of fourteen.
    fn covers(tool: &str, path: &str, line: &str) -> bool {
        let full = format!("{tool}{path}");
        match full.strip_suffix('*') {
            Some(prefix) => line.starts_with(prefix),
            None => line.starts_with(&format!("{full}:")),
        }
    }

    fn assert_covered(table: &[(&str, &str, &str)], drift: &[String], what: &str) {
        for (_, _, reason) in table {
            assert!(reason.len() > 40, "a deviation needs a reason someone can check: {reason}");
        }
        let uncovered: Vec<&String> = drift.iter().filter(|l| !table.iter().any(|(t, p, _)| covers(t, p, l))).collect();
        assert!(
            uncovered.is_empty(),
            "{what} differs from the contract with nothing declared: {}",
            uncovered.iter().map(|l| l.as_str()).collect::<Vec<_>>().join("; ")
        );
        let stale: Vec<String> = table
            .iter()
            .filter(|(t, p, _)| !drift.iter().any(|l| covers(t, p, l)))
            .map(|(t, p, _)| format!("{t}{p}"))
            .collect();
        assert!(stale.is_empty(), "a declared deviation no longer describes a difference, so it has become a permit: {}", stale.join(", "));
    }

    /// The enum the model is shown, against the one the contract enforces, both directions: a value
    /// the model is never told about, and a value it is told that the handler refuses. A wrong enum
    /// is a refused call, so this is the class that costs a turn every time it is wrong.
    ///
    /// Each row carries the difference itself, not only the path: for an enum the values are the
    /// fact, so a value that moves on either side has to fail here rather than slide under a row that
    /// still says "these two differ". the_model_facing_schema_closes_the_objects_the_contract_closes
    /// is the other shape: there the fact is whether an object is closed at all, so its rows cover
    /// paths and one of them covers a whole object.
    const MODEL_FACING_ENUM_DEVIATIONS: &[(&str, &str, &str, &str)] = &[
        ("CronCreate", "/properties/intervalUnit", "model absent | contract [\"daily\",\"hourly\",\"minute\",\"monthly\",\"weekly\",\"yearly\"]", "the model spells the interval unit `unit`, with the same six values; the contract calls it intervalUnit and adapt_cron maps one to the other"),
        ("CronCreate", "/properties/unit", "model [\"daily\",\"hourly\",\"minute\",\"monthly\",\"weekly\",\"yearly\"] | contract absent", "as above from the model's side: the same six values under the name the model writes"),
        ("CronUpdate", "/properties/intervalUnit", "model absent | contract [\"daily\",\"hourly\",\"minute\",\"monthly\",\"weekly\",\"yearly\"]", "as CronCreate: the model spells it `unit` with the same six values, and adapt_cron maps it"),
        ("CronUpdate", "/properties/unit", "model [\"daily\",\"hourly\",\"minute\",\"monthly\",\"weekly\",\"yearly\"] | contract absent", "as above from the model's side: the same six values under the model's name"),
        ("ExitPlanMode", "/properties/allowedPrompts/items/properties/tool", "model absent | contract [\"Bash\"]", "the model writes allowed_prompts as plain strings and adapt_exit_plan builds {tool: Bash, prompt} from each, so the enum exists only in the object the adapter makes"),
        ("CreateWorkflow", "/properties/saved/properties/scope", "model absent | contract [\"global\",\"project\"]", "the model writes saved_scope and adapt_create_wf builds saved{name, scope}; the contract's object has no model-side counterpart"),
        ("CreateWorkflow", "/properties/saved_scope", "model [\"global\",\"project\"] | contract absent", "as above from the model's side: the same two values under the name the model writes"),
        ("SaveWorkflow", "/properties/args/additionalProperties/properties/type", "model absent | contract [\"boolean\",\"json\",\"number\",\"string\"]", "the model declares an argument's type inside its name:type[?][=default] string, so the vocabulary lives in the description and in adapt_save_wf's ARG_TYPES check rather than in an enum"),
        ("ListWorkflowRuns", "/properties/status", "model [\"all\",\"completed\",\"errored\",\"pending\",\"running\",\"stopped\"] | contract absent", "the model filters with one status string; the contract takes a statuses array. Same vocabulary on both sides, which is what the enum on this property pins (see the_model_is_told_which_run_statuses_exist)"),
        ("ListWorkflowRuns", "/properties/statuses/items", "model absent | contract [\"completed\",\"errored\",\"pending\",\"running\",\"stopped\"]", "the contract's array shape, which the model never writes: adapt_list_runs wraps the single status into it"),
    ];

    /// Which objects each side closes to unknown keys. A model that sends a key the handler refuses
    /// loses the turn, so a closed object the model does not know about is the same defect as an enum
    /// with the wrong values.
    const MODEL_FACING_OBJECT_DEVIATIONS: &[(&str, &str, &str)] = &[
        ("ExitPlanMode", "/properties/allowedPrompts/items/additionalProperties", "the object is built by adapt_exit_plan from the strings the model writes, so there is nothing on the model side to close"),
        ("ReadSessionContext", "/properties/attachment/additionalProperties", "adapt_session_ctx builds attachment from attachment_message_id, attachment_input_id and attachment_index; the model has no attachment object"),
        ("CreateWorkflow", "/properties/saved/additionalProperties", "adapt_create_wf builds saved from saved_name, saved_scope and saved_args; the model has no saved object"),
        ("SaveWorkflow", "/properties/args/additionalProperties*", "one fact in fourteen paths: the model writes args as an array of name:type[?][=default] strings and adapt_save_wf expands the per-argument object, so neither the map nor anything inside it is something the model writes"),
    ];

    #[test]
    fn the_model_facing_schema_offers_the_enums_the_contract_offers() {
        let (compared, drift) = model_facing_enum_drift();
        assert!(compared >= 12, "the model-facing surface is where these defects hide; {compared} enum sets compared is too few to mean anything");
        for (_, _, _, reason) in MODEL_FACING_ENUM_DEVIATIONS {
            assert!(reason.len() > 40, "a deviation needs a reason someone can check: {reason}");
        }
        let mut expected: Vec<String> = MODEL_FACING_ENUM_DEVIATIONS.iter().map(|(t, p, e, _)| format!("{t}{p}: {e}")).collect();
        expected.sort();
        let mut got = drift;
        got.sort();
        assert_eq!(
            got, expected,
            "the enums the model is shown disagree with the contract. Every line here is a fix or a row in MODEL_FACING_ENUM_DEVIATIONS carrying the difference itself"
        );
    }

    #[test]
    fn the_model_facing_schema_closes_the_objects_the_contract_closes() {
        let (compared, drift) = model_facing_object_drift();
        assert!(compared >= 25, "the model-facing surface is where these defects hide; {compared} additionalProperties keys compared is too few to mean anything");
        assert_covered(MODEL_FACING_OBJECT_DEVIATIONS, &drift, "an object closure the model is shown");
    }

    /// Which contract property is the same thing as which model-facing property.
    ///
    /// Every rename in this tree is a top-level one: the model spells a property differently and an
    /// adapter maps it back. Nested properties are compared by the guards above, so this looks at the
    /// top level only and says so rather than pretending to be a general diff.
    ///
    /// A row here is a claim that the two are the same thing. The test refuses a row whose model
    /// property does not exist, and one that renames a property to its own name.
    const MODEL_FACING_RENAMES: &[(&str, &str, &[&str])] = &[
        ("Grep", "-A", &["after"]),
        ("Grep", "-B", &["before"]),
        ("Grep", "-C", &["context"]),
        ("Grep", "-i", &["ignore_case"]),
        ("Grep", "-n", &["line_numbers"]),
        ("Grep", "-o", &["only_matching"]),
        ("CronCreate", "interval", &["every"]),
        ("CronCreate", "intervalUnit", &["unit"]),
        ("CronUpdate", "interval", &["every"]),
        ("CronUpdate", "intervalUnit", &["unit"]),
        ("CreateWorkflow", "saved", &["saved_name", "saved_scope", "saved_args"]),
        ("ListWorkflowRuns", "statuses", &["status"]),
        ("ReadSessionContext", "attachment", &["attachment_message_id", "attachment_input_id", "attachment_index"]),
    ];

    /// Property pairs where only one side carries a description.
    ///
    /// Empty, and the point of the test is to keep it that way. It held four rows - DeferredToolCall's
    /// name and input, SaveWorkflow's overwrite and path - which were the model saying more than the
    /// contract did; the contract now says all four too, so there is nothing left to declare.
    const MODEL_FACING_DESCRIPTION_GAPS: &[(&str, &str, &str, &str)] = &[];

    fn normalised(name: &str) -> String {
        name.chars().filter(|c| *c != '_' && *c != '-').flat_map(|c| c.to_lowercase()).collect()
    }

    /// The contract's top-level properties paired with the model-facing property carrying the same
    /// thing: by name, by case and underscores alone, or by a declared rename. What is left over is
    /// returned unpaired, so a property that appears on one side only has to be declared rather than
    /// pass unnoticed.
    fn property_pairs(tool: &str, contract: &Value, model: &Value) -> (Vec<(String, String)>, Vec<String>, Vec<String>) {
        let empty = serde_json::Map::new();
        let cp = contract.get("properties").and_then(Value::as_object).unwrap_or(&empty);
        let mp = model.get("properties").and_then(Value::as_object).unwrap_or(&empty);
        let by_norm: std::collections::BTreeMap<String, String> = mp.keys().map(|k| (normalised(k), k.clone())).collect();
        let mut pairs: Vec<(String, String)> = vec![];
        let mut used: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        let mut unpaired_contract: Vec<String> = vec![];
        for name in cp.keys() {
            let targets: Vec<String> = match MODEL_FACING_RENAMES.iter().find(|(t, c, _)| *t == tool && *c == name) {
                Some((_, _, names)) => names.iter().map(|s| s.to_string()).collect(),
                None => {
                    if mp.contains_key(name) {
                        vec![name.clone()]
                    } else {
                        by_norm.get(&normalised(name)).cloned().into_iter().collect()
                    }
                }
            };
            if targets.is_empty() {
                unpaired_contract.push(name.clone());
                continue;
            }
            for t in targets {
                used.insert(t.clone());
                pairs.push((name.clone(), t));
            }
        }
        let unpaired_model: Vec<String> = mp.keys().filter(|k| !used.contains(*k)).cloned().collect();
        (pairs, unpaired_contract, unpaired_model)
    }

    #[test]
    fn the_model_facing_schema_names_the_same_properties_as_the_contract() {
        let mut problems: Vec<String> = vec![];
        let mut compared = 0usize;
        for c in all() {
            let Some(st) = crate::simple::find(&c.name) else { continue };
            let (pairs, unpaired_contract, unpaired_model) = property_pairs(&c.name, &c.input_schema, &(st.schema)());
            compared += pairs.len();
            for p in unpaired_contract {
                problems.push(format!("{}: the contract has `{p}` and the model is shown nothing for it", c.name));
            }
            for p in unpaired_model {
                problems.push(format!("{}: the model is shown `{p}` and the contract has nothing for it", c.name));
            }
        }
        assert!(compared >= 60, "the model-facing surface is where these defects hide; {compared} property pairs compared is too few to mean anything");
        assert!(
            problems.is_empty(),
            "the two schemas do not name the same properties: {}. A property under two names belongs in MODEL_FACING_RENAMES",
            problems.join("; ")
        );
        for (tool, contract_name, model_names) in MODEL_FACING_RENAMES {
            let Some(c) = get(tool) else { panic!("MODEL_FACING_RENAMES names {tool}, which is not a contract tool") };
            let model = (crate::simple::find(tool).unwrap().schema)();
            assert!(
                c.input_schema["properties"].get(contract_name).is_some(),
                "MODEL_FACING_RENAMES says {tool}.{contract_name} is renamed, and the contract has no such property"
            );
            for n in *model_names {
                assert!(
                    model["properties"].get(n).is_some(),
                    "MODEL_FACING_RENAMES says {tool}.{contract_name} is shown as `{n}`, and the model schema has no such property"
                );
                assert!(
                    normalised(n) != normalised(contract_name),
                    "MODEL_FACING_RENAMES carries a row for {tool}.{contract_name} that renames it to its own name"
                );
            }
        }
    }

    #[test]
    fn the_model_facing_schema_describes_what_the_contract_describes() {
        let mut gaps: Vec<(String, String)> = vec![];
        let mut compared = 0usize;
        for c in all() {
            let Some(st) = crate::simple::find(&c.name) else { continue };
            let model = (st.schema)();
            let (pairs, _, _) = property_pairs(&c.name, &c.input_schema, &model);
            for (cp, mp) in pairs {
                compared += 1;
                let described = |v: &Value, p: &str| v["properties"][p].get("description").is_some();
                let in_contract = described(&c.input_schema, &cp);
                let in_model = described(&model, &mp);
                if in_contract != in_model {
                    let line = if in_contract {
                        "the contract describes it and the model does not".to_string()
                    } else {
                        "the model describes it and the contract does not".to_string()
                    };
                    gaps.push((format!("{}: {} -> {}", c.name, cp, mp), line));
                }
            }
        }
        assert!(compared >= 60, "the model-facing surface is where these defects hide; {compared} property pairs compared is too few to mean anything");
        for (_, _, _, reason) in MODEL_FACING_DESCRIPTION_GAPS {
            assert!(reason.len() > 40, "a deviation needs a reason someone can check: {reason}");
        }
        let mut expected: Vec<String> = MODEL_FACING_DESCRIPTION_GAPS.iter().map(|(t, c, m, _)| format!("{t}: {c} -> {m}")).collect();
        expected.sort();
        let mut got: Vec<String> = gaps.iter().map(|(k, _)| k.clone()).collect();
        got.sort();
        let lines: Vec<String> = gaps.iter().map(|(k, l)| format!("{k}: {l}")).collect();
        assert_eq!(
            got,
            expected,
            "the description the model reads and the one the contract carries do not match up: {}. Every line is a fix or a row in MODEL_FACING_DESCRIPTION_GAPS",
            lines.join("; ")
        );
    }

    #[test]
    fn the_model_facing_schema_requires_what_the_contract_requires() {
        use std::collections::BTreeMap;
        let mut drift: Vec<(String, String)> = vec![];
        let mut compared = 0usize;
        for c in all() {
            let Some(st) = crate::simple::find(&c.name) else { continue };
            compared += 1;
            let mut want = BTreeMap::new();
            flatten_schema(&c.input_schema, "", &mut want);
            let mut got = BTreeMap::new();
            flatten_schema(&(st.schema)(), "", &mut got);
            let mut keys: Vec<&String> = want.keys().chain(got.keys()).collect();
            keys.sort();
            keys.dedup();
            for k in keys {
                if !k.contains("/required/") {
                    continue;
                }
                let (a, b) = (want.get(k), got.get(k));
                if a != b {
                    let show = |x: Option<&String>| x.cloned().unwrap_or_else(|| "absent".to_string());
                    drift.push((
                        format!("{}{}", c.name, k),
                        format!("{}{}: model {}, contract {}", c.name, k, show(b), show(a)),
                    ));
                }
            }
        }
        assert!(compared >= 12, "the model-facing surface is where these defects hide; {compared} tools compared is too few to mean anything");
        for (_, _, reason) in MODEL_FACING_REQUIRED_DEVIATIONS {
            assert!(reason.len() > 40, "a deviation needs a reason someone can check: {reason}");
        }
        let mut declared: Vec<String> = MODEL_FACING_REQUIRED_DEVIATIONS
            .iter()
            .map(|(t, p, _)| format!("{t}{p}"))
            .collect();
        declared.sort();
        let mut got: Vec<String> = drift.iter().map(|(k, _)| k.clone()).collect();
        got.sort();
        let lines: Vec<&str> = drift.iter().map(|(_, l)| l.as_str()).collect();
        assert_eq!(
            got,
            declared,
            "the required fields the model is sent disagree with the contract: {}. Every line here is a fix or an entry in MODEL_FACING_REQUIRED_DEVIATIONS with a reason",
            lines.join("; ")
        );
    }

    #[test]
    fn our_contract_matches_the_reference_snapshot() {
        use std::collections::BTreeSet;
        let raw: Value = serde_json::from_str(include_str!("contract/reference-schemas.json")).expect("the reference snapshot is valid JSON");
        let reference = raw["tools"].as_object().expect("the snapshot has a tools object");

        let mut ours: Vec<&str> = all().iter().map(|c| c.name.as_str()).collect();
        ours.sort_unstable();
        let mut ref_names: Vec<&str> = reference.keys().map(String::as_str).collect();
        ref_names.sort_unstable();

        // three-way, first direction: the names, checked against the declared tables exactly
        let ours_only: Vec<&str> = ours.iter().copied().filter(|n| !reference.contains_key(*n)).collect();
        let declared_gaps: Vec<&str> = REFERENCE_SNAPSHOT_GAPS.iter().map(|(t, _)| *t).collect();
        assert_eq!(
            ours_only, declared_gaps,
            "the set of tools with no reference schema changed. Ours with no snapshot entry: {ours_only:?}; declared in REFERENCE_SNAPSHOT_GAPS: {declared_gaps:?}. A new name here is a tool the reference does not have (say why) or a snapshot that needs regenerating"
        );
        let ref_only: Vec<&str> = ref_names.iter().copied().filter(|n| !ours.contains(n)).collect();
        let declared_ref_only: Vec<&str> = REFERENCE_ONLY.iter().map(|(t, _)| *t).collect();
        assert_eq!(
            ref_only, declared_ref_only,
            "the set of reference tools we do not serve changed. Reference-only: {ref_only:?}; declared in REFERENCE_ONLY: {declared_ref_only:?}"
        );

        // property by property, for the tools in both
        let mut diffs: Vec<(String, String, String, String)> = vec![];
        let mut compared = 0usize;
        for c in all() {
            let Some(entry) = reference.get(&c.name) else { continue };
            compared += 1;
            let mut want = std::collections::BTreeMap::new();
            flatten_schema(&entry["schema"], "", &mut want);
            let mut got = std::collections::BTreeMap::new();
            flatten_schema(&c.input_schema, "", &mut got);
            let mut keys: Vec<&String> = want.keys().chain(got.keys()).collect();
            keys.sort();
            keys.dedup();
            for k in keys {
                if want.get(k) == got.get(k) {
                    continue;
                }
                let show = |x: Option<&String>| x.cloned().unwrap_or_else(|| "absent".to_string());
                diffs.push((c.name.clone(), k.clone(), show(got.get(k)), show(want.get(k))));
            }
        }

        // every difference is declared, and every declaration still describes a difference
        let mut uncovered: Vec<String> = vec![];
        let mut covered: BTreeSet<usize> = BTreeSet::new();
        for (tool, path, got, want) in &diffs {
            let hit = REFERENCE_DEVIATIONS.iter().position(|(t, p, _)| t == tool && path.starts_with(p));
            match hit {
                Some(i) => {
                    covered.insert(i);
                }
                None => uncovered.push(format!("  {tool} {path}: ours {got}, reference {want}")),
            }
        }
        let stale: Vec<String> = REFERENCE_DEVIATIONS
            .iter()
            .enumerate()
            .filter(|(i, _)| !covered.contains(i))
            .map(|(_, (t, p, _))| format!("{t} {p}"))
            .collect();
        assert!(
            uncovered.is_empty(),
            "{} difference(s) from the reference are neither fixed nor declared:\n{}",
            uncovered.len(),
            uncovered.join("\n")
        );
        assert!(
            stale.is_empty(),
            "REFERENCE_DEVIATIONS lists deviations that no longer deviate: {stale:?}. Delete each one, or the list has stopped being a gate"
        );

        // a comparison that silently stopped comparing would pass every assertion above
        assert!(compared >= 45, "only {compared} tools were compared; the snapshot covers 48 and we serve 50, so this should be 47 - regenerate the snapshot if the contract grew");
        assert!(diffs.len() >= 20, "the comparison found only {} differing paths, which is fewer than the declared deviations; it is not reading the snapshot", diffs.len());
    }

    #[test]
    fn contracts_loaded_verbatim() {
        let c = get("SendMessage").expect("SendMessage contract");
        assert_eq!(c.capability, "Send a short message to a local agent");
        assert_eq!(c.input_schema["required"], json!(["to", "summary", "message"]));
        assert_eq!(c.input_schema["additionalProperties"], json!(false));
        assert_eq!(c.meta["timeoutMs"], json!(10000));
        assert!(c.flag("shouldDefer"));
        assert!(c.flag("concurrentSafe"));
        assert!(!c.flag("needsApproval"));
        assert_eq!(c.max_output_bytes(), Some(4096));
        assert!(get("ListModels").is_some());
        // 51, not the reference's 52: `ReplyToChannel` was removed from this file on purpose. The
        // reference implements it (a reply into the current Feishu/Lark conversation with native
        // mentions, through a topic-resource port), and this tree has no channel to reply into and no
        // such port, so the entry promised a tool nothing here can serve. The count stays exact so the
        // next removal is a decision someone has to make here rather than a number that drifts.
        // 51 -> 50: `RespondToCoordinator` left the same way. The reference backs it with a
        // coordinator-response port, and no host in this tree provides a real one - the only
        // registration is `AgentTools::with_coordinator_port`, which has no production caller - so the
        // entry promised a tool the model could not reach. Its row is parked in
        // `messaging::parked_contract`, so the handler keeps the reference contract and the entry goes
        // back the day a host wires the port. The count stays exact for the reason above.
        assert_eq!(all().len(), 50);
        assert!(get("Nope").is_none());
    }

    #[test]
    fn provider_description_appends_usage_block() {
        let c = get("ReadSessionContext").unwrap();
        let d = c.provider_description();
        assert!(d.starts_with("Read relevant or handoff context from a persisted ZCode session"));
        assert!(d.contains("\n\nUsage:\n- Use for context from a prior ZCode session"));
        // no modelInstructions -> bare description
        let c = get("SendMessage").unwrap();
        assert_eq!(c.provider_description(), c.meta["description"].as_str().unwrap());
    }

    #[test]
    fn validate_send_message_input() {
        let c = get("SendMessage").unwrap();
        let ok = json!({"to": "agent_1", "summary": "assign task 1", "message": "start"});
        assert!(validate(&c.input_schema, &ok).is_ok());

        let missing = json!({"to": "agent_1", "summary": "s"});
        let err = validate(&c.input_schema, &missing).unwrap_err();
        assert_eq!(err.len(), 1);
        assert_eq!(err[0].path, "message");

        let extra = json!({"to": "a", "summary": "s", "message": "m", "extra": 1});
        let err = validate(&c.input_schema, &extra).unwrap_err();
        assert_eq!(err.len(), 1);
        assert_eq!(err[0].path, "extra");

        let with_act = json!({"to": "a", "summary": "s", "message": "m", "act": "done", "conversation": "c1", "inReplyTo": "msg_1"});
        assert!(validate(&c.input_schema, &with_act).is_ok());
        let bad_act = json!({"to": "a", "summary": "s", "message": "m", "act": "shout"});
        assert!(validate(&c.input_schema, &bad_act).is_err());

        let wrong_type = json!({"to": 1, "summary": "s", "message": "m"});
        let err = validate(&c.input_schema, &wrong_type).unwrap_err();
        assert_eq!(err[0].to_string(), "to: expected string, got integer");

        let empty = json!({"to": "", "summary": "s", "message": "m"});
        let err = validate(&c.input_schema, &empty).unwrap_err();
        assert!(err[0].to_string().contains("at least 1"));
    }

    #[test]
    fn string_lengths_count_utf16_units_like_zod() {
        let c = get("SendMessage").unwrap();
        // Arabic BMP text: one unit per character, matching JS String.length.
        let arabic: String = std::iter::repeat_n('م', 200).collect();
        let v = json!({"to": arabic, "summary": "s", "message": "m"});
        assert!(validate(&c.input_schema, &v).is_ok());
        let arabic_long: String = std::iter::repeat_n('م', 201).collect();
        let v = json!({"to": arabic_long, "summary": "s", "message": "m"});
        assert!(validate(&c.input_schema, &v).is_err());
        // Astral char counts 2 (JS semantics): 101 emoji = 202 units > 200.
        let emoji: String = std::iter::repeat_n('😀', 101).collect();
        let v = json!({"to": emoji, "summary": "s", "message": "m"});
        assert!(validate(&c.input_schema, &v).is_err());
    }

    #[test]
    fn nested_and_combinator_validation() {
        let c = get("TodoWrite").unwrap();
        let ok = json!({"todos": [{"content": "x", "status": "pending", "priority": "high"}]});
        assert!(validate(&c.input_schema, &ok).is_ok());
        let bad_status = json!({"todos": [{"content": "x", "status": "nope", "priority": "high"}]});
        let err = validate(&c.input_schema, &bad_status).unwrap_err();
        assert!(err.iter().any(|v| v.path == "todos.0.status"));
        let bad_nested_extra = json!({"todos": [{"content": "x", "status": "pending", "priority": "high", "zzz": 1}]});
        let err = validate(&c.input_schema, &bad_nested_extra).unwrap_err();
        assert!(err.iter().any(|v| v.path == "todos.0.zzz"));
    }

    /// The reason field is the point of the list: an entry that cannot say why its drift is
    /// tolerated is a decision nobody has taken, and the list would be the place it hides. An empty
    /// list is not a claim that there is no drift - the guard above is what proves that, because it
    /// asserts the list equals what it found; this test only says that whatever is listed explains
    /// itself, so the next entry added has to arrive with its reason.
    #[test]
    fn every_known_drift_entry_says_why_it_is_tolerated() {
        for (pattern, reason) in KNOWN_DRIFT {
            assert!(!reason.trim().is_empty(), "{pattern} is tolerated for no stated reason");
        }
    }
}
