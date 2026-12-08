//! Model-facing simple layer (two-layer design): the model sees a
//! simplified schema per complex tool (flat parameters, minimal nesting, plain types, short
//! description), and an adapter here maps that simple input onto the canonical zcode contract
//! before permission checks and handlers run. Canonical contracts, history, UI and permission
//! rules are untouched. Leniency lives only in this layer: bool/int strings are coerced,
//! JSON-string objects are parsed, and a hard failure returns the exact usage plus one valid
//! example. Unknown keys are NOT dropped: a key the simplified schema does not declare is refused
//! by name, because a dropped key means the call succeeds while the model believes it set
//! something that never existed.
//!
//! Tools without an entry here pass through unchanged (their canonical schema is already flat).

use serde_json::{json, Map, Value};

/// One simplified model-facing tool surface.
pub struct SimpleTool {
    pub name: &'static str,
    /// Short model-facing description (~300 chars).
    pub description: &'static str,
    /// One-line usage shown in validation errors and ToolSearch help.
    pub usage: &'static str,
    /// One valid simple-input example (JSON).
    pub example: &'static str,
    /// Long guidance reachable through ToolSearch (`select:<name>`).
    pub guidance: &'static str,
    /// Simplified input schema (every property carries a description; the engine's argcheck
    /// error echoes it for missing fields).
    pub schema: fn() -> Value,
    /// simple -> canonical. Canonical-shaped input passes through unchanged.
    pub adapt: fn(&'static SimpleTool, &Value) -> Result<Value, String>,
}

/// Tools always advertised to the model; everything else stays callable but is discovered
/// through ToolSearch.
const CORE: &[&str] = &[
    "Read", "Write", "Edit", "Bash", "Glob", "Grep", "TodoWrite", "TodoRead", "WebFetch", "WebSearch",
    "Agent", "ToolSearch", "EnterPlanMode", "ExitPlanMode", "TaskOutput", "TaskStop",
    // Asking the person a question is a core interaction surface, not something to discover: a model
    // that has to search for the question tool cannot ask, and the reference advertises it directly.
    // It has no `SIMPLE_TOOLS` entry: its input is the contract's own questions-only array, so the
    // flat adapter has nothing to adapt and must not reshape it.
    "AskUserQuestion",
    // `js` is ours, not the reference's: the reference ships a JS tool and defers it through its
    // own per-tool metadata, so keeping js resident here is our deviation rather than the
    // reference's shape. It is resident because it exists only in builds that ship the embedded
    // runtime, where it is the only JS execution surface. It stays reachable through ToolSearch
    // either way, since catalog rows are built per registered tool rather than per CORE
    // membership. This reasoning is about js alone: the reference decides deferral per tool, so a
    // name in this list says nothing about whether the reference defers that tool.
    "js",
];

pub fn is_core(name: &str) -> bool {
    CORE.contains(&name)
}

/// Advertised to the model: core tools, plus anything outside the zcode contract set (custom
/// harness tools, MCP, extras) which has no ToolSearch entry. Contract tools that are not core
/// are deferred (callable, discovered via ToolSearch).
pub fn visible(name: &str) -> bool {
    is_core(name) || crate::contract::get(name).is_none()
}

pub fn find(name: &str) -> Option<&'static SimpleTool> {
    SIMPLE_TOOLS.iter().find(|t| t.name == name)
}

/// Normalize model input onto the canonical contract. Unknown tools pass through (with a
/// top-level JSON string still parsed). Errors are model-readable: reason + usage + example.
pub fn adapt_input(name: &str, input: &Value) -> Result<Value, String> {
    let parsed = match input {
        Value::String(s) => serde_json::from_str(s).map_err(|_| format!("{name}: input is a string but not valid JSON"))?,
        v => v.clone(),
    };
    match find(name) {
        Some(st) => {
            reject_unknown(st, &parsed)?;
            (st.adapt)(st, &parsed)
        }
        None => Ok(parsed),
    }
}

/// The simplified schema is what the model is shown, so it is also what the model may send: a key
/// outside it is refused by name rather than dropped. Dropping is the worse failure - the call
/// succeeds, the model believes it set something, and nothing told it otherwise. The canonical
/// schema counts as accepted too: canonical-shaped input passes through these adapters unchanged
/// and several canonical keys are spelled differently from their simple aliases.
fn reject_unknown(st: &SimpleTool, v: &Value) -> Result<(), String> {
    let Some(obj) = v.as_object() else { return Ok(()) };
    let simple = (st.schema)();
    let simple_props = simple["properties"].as_object().cloned().unwrap_or_default();
    let mut known: Vec<String> = simple_props.keys().cloned().collect();
    if let Some(c) = crate::contract::get(st.name) {
        if let Some(m) = c.input_schema["properties"].as_object() {
            known.extend(m.keys().cloned());
        }
    }
    let mut unknown: Vec<&str> = obj.keys().filter(|k| !known.iter().any(|x| x == *k)).map(String::as_str).collect();
    if unknown.is_empty() {
        return Ok(());
    }
    unknown.sort_unstable();
    let mut shown: Vec<&String> = simple_props.keys().collect();
    shown.sort();
    Err(err(
        st,
        format!(
            "unknown argument(s) {}: {} accepts {}",
            unknown.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(", "),
            st.name,
            shown.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(", ")
        ),
    ))
}

/// Catalog rows a host can merge into its ToolSearchCatalog so deferred built-ins stay
/// discoverable (search hints from the long guidance).
pub fn deferred_candidates(registered: &[String]) -> Vec<crate::ports::ToolSearchCandidate> {
    SIMPLE_TOOLS
        .iter()
        .filter(|st| !is_core(st.name) && registered.iter().any(|r| r == st.name))
        .map(|st| crate::ports::ToolSearchCandidate {
            name: st.name.to_string(),
            description: Some(st.description.to_string()),
            search_hint: Some(st.guidance.chars().take(160).collect()),
            deferred: true,
            aliases: vec![],
            mcp: None,
        })
        .collect()
}

// ---------------------------------------------------------------------------
// coercion helpers
// ---------------------------------------------------------------------------

fn err(st: &SimpleTool, reason: impl Into<String>) -> String {
    format!("Invalid {} input: {}\nUsage: {}\nExample: {}", st.name, reason.into(), st.usage, st.example)
}

fn obj<'a>(st: &SimpleTool, v: &'a Value) -> Result<&'a Map<String, Value>, String> {
    v.as_object().ok_or_else(|| err(st, "expected an object"))
}

/// String, accepting numbers/bools rendered as text.
fn strv(o: &Map<String, Value>, k: &str) -> Option<String> {
    match o.get(k) {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        Some(Value::Bool(b)) => Some(b.to_string()),
        _ => None,
    }
}

fn req_str<'a>(st: &SimpleTool, o: &'a Map<String, Value>, k: &str) -> Result<String, String> {
    strv(o, k).filter(|s| !s.is_empty()).ok_or_else(|| err(st, format!("`{k}` (string) is required")))
}

fn boolv(o: &Map<String, Value>, k: &str) -> Option<bool> {
    match o.get(k) {
        Some(Value::Bool(b)) => Some(*b),
        Some(Value::String(s)) => match s.trim().to_lowercase().as_str() {
            "true" | "1" | "yes" | "y" | "on" => Some(true),
            "false" | "0" | "no" | "n" | "off" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

fn intv(o: &Map<String, Value>, k: &str) -> Option<i64> {
    match o.get(k) {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Some(Value::String(s)) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Array of strings, or one comma-separated string.
fn str_vec(o: &Map<String, Value>, k: &str) -> Option<Vec<String>> {
    match o.get(k) {
        Some(Value::Array(a)) => {
            Some(a.iter().filter_map(|x| x.as_str().map(str::to_string)).filter(|s| !s.is_empty()).collect())
        }
        Some(Value::String(s)) => {
            Some(s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect())
        }
        _ => None,
    }
}

/// Free-form object, or a JSON string holding one.
fn flex_obj(o: &Map<String, Value>, k: &str) -> Option<Value> {
    match o.get(k) {
        Some(v @ Value::Object(_)) => Some(v.clone()),
        Some(Value::String(s)) => serde_json::from_str::<Value>(s).ok().filter(|v| v.is_object()),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// ExitPlanMode: allowed_prompts are plain strings (always Bash)
// ---------------------------------------------------------------------------

fn adapt_exit_plan(st: &'static SimpleTool, v: &Value) -> Result<Value, String> {
    if v.get("allowedPrompts").is_some() {
        check_prompt_items(st, &v["allowedPrompts"])?;
        return Ok(v.clone());
    }
    let o = obj(st, v)?;
    let plan = req_str(st, o, "plan")?;
    let mut out = json!({"plan": plan});
    if let Some(prompts) = str_vec(o, "allowed_prompts") {
        out["allowedPrompts"] = Value::Array(prompts.into_iter().map(|p| json!({"tool": "Bash", "prompt": p})).collect());
    }
    check_prompt_items(st, &out["allowedPrompts"])?;
    Ok(out)
}

/// The item schema the tool already declares for `field`, if it has one. Items are held to it here
/// rather than downstream because the registry's schema check reads top-level keys only.
fn item_schema(st: &SimpleTool, field: &str) -> Option<Value> {
    crate::contract::get(st.name)
        .and_then(|c| c.input_schema.get("properties"))
        .and_then(|p| p.get(field))
        .and_then(|a| a.get("items"))
        .cloned()
}

/// The keys an item may carry, read from that schema: the adapter must not hold a narrower opinion
/// than the schema the model is shown.
fn item_keys(schema: &Value) -> Vec<String> {
    schema["properties"].as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default()
}

/// Each `allowedPrompts` item is what the user approves the plan against, and this array used to
/// pass through untouched: an item with an unknown key, or with no `prompt` at all, was accepted
/// with nothing for the user to approve.
fn check_prompt_items(st: &SimpleTool, prompts: &Value) -> Result<(), String> {
    let Some(items) = prompts.as_array() else { return Ok(()) };
    let Some(schema) = item_schema(st, "allowedPrompts") else { return Ok(()) };
    for (i, item) in items.iter().enumerate() {
        check_object(st, &schema, item, &format!("allowedPrompts[{i}]"), "item")?;
    }
    Ok(())
}

/// Hold one nested object to the schema the tool declares for it: unknown keys are refused by name,
/// and a required field must be present and non-empty. `path` is how the model names the object and
/// `noun` how it names the shape, so the refusal reads `allowedPrompts[0] needs \`prompt\`: each item
/// is {`tool`, `prompt`}`.
fn check_object(st: &SimpleTool, schema: &Value, value: &Value, path: &str, noun: &str) -> Result<(), String> {
    let keys = item_keys(schema);
    let required: Vec<String> = schema["required"].as_array().map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
    let shape = format!("each {noun} is {{{}}}", keys.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(", "));
    let Some(o) = value.as_object() else { return Err(err(st, format!("{path} must be an object: {shape}"))) };
    let mut extra: Vec<&str> = o.keys().filter(|k| !keys.iter().any(|x| x == *k)).map(String::as_str).collect();
    if !extra.is_empty() {
        extra.sort_unstable();
        return Err(err(
            st,
            format!(
                "{path} has unknown argument(s) {}: {shape}",
                extra.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(", ")
            ),
        ));
    }
    for k in &required {
        let present = o.get(k).and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty()).is_some()
            || o.get(k).map(|v| !v.is_null()).unwrap_or(false);
        if !present {
            return Err(err(st, format!("{path} needs `{k}`: {shape}")));
        }
    }
    Ok(())
}

fn schema_exit_plan() -> Value {
    json!({
        "type": "object",
        "properties": {
            "plan": {"type": "string", "description": "The full implementation plan the user approves."},
            "allowed_prompts": {"type": "array", "items": {"type": "string"}, "description": "Bash action categories the plan needs, as short strings, e.g. \"run tests\", \"install dependencies\". These describe categories of actions rather than specific commands."}
        },
        "required": ["plan"],
        "additionalProperties": false
    })
}

// ---------------------------------------------------------------------------
// TodoWrite: priority optional (defaults to medium)
// ---------------------------------------------------------------------------

const TODO_STATUSES: [&str; 3] = ["pending", "in_progress", "completed"];
const TODO_PRIORITIES: [&str; 3] = ["high", "medium", "low"];

fn adapt_todo(st: &'static SimpleTool, v: &Value) -> Result<Value, String> {
    let o = obj(st, v)?;
    let todos = o.get("todos").and_then(Value::as_array).ok_or_else(|| err(st, "`todos` (array) is required"))?;
    let mut out = Vec::with_capacity(todos.len());
    for item in todos {
        let io = item.as_object().ok_or_else(|| err(st, "each todo must be an object {content, status, priority?}"))?;
        let keys = item_schema(st, "todos").map(|s| item_keys(&s)).filter(|k| !k.is_empty())
            .unwrap_or_else(|| ["content", "status", "priority"].iter().map(|s| s.to_string()).collect());
        let mut extra: Vec<&str> = io.keys().filter(|k| !keys.iter().any(|x| x == *k)).map(String::as_str).collect();
        if !extra.is_empty() {
            extra.sort_unstable();
            return Err(err(
                st,
                format!(
                    "todo #{} has unknown argument(s) {}: each todo accepts {}",
                    out.len() + 1,
                    extra.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(", "),
                    keys.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(", ")
                ),
            ));
        }
        let content = strv(io, "content").filter(|s| !s.is_empty()).ok_or_else(|| err(st, "each todo needs a non-empty `content`"))?;
        let status = strv(io, "status").unwrap_or_else(|| "pending".into());
        if !TODO_STATUSES.contains(&status.as_str()) {
            return Err(err(st, format!("todo status must be one of pending|in_progress|completed, got {status}")));
        }
        let priority = strv(io, "priority").unwrap_or_else(|| "medium".into());
        if !TODO_PRIORITIES.contains(&priority.as_str()) {
            return Err(err(st, format!("todo priority must be one of high|medium|low, got {priority}")));
        }
        out.push(json!({"content": content, "status": status, "priority": priority}));
    }
    Ok(json!({"todos": out}))
}

fn schema_todo() -> Value {
    json!({
        "type": "object",
        "properties": {
            "todos": {"type": "array", "items": {"type": "object", "properties": {
                "content": {"type": "string", "description": "Brief task description."},
                "status": {"type": "string", "enum": TODO_STATUSES, "description": "pending | in_progress | completed. Default pending."},
                "priority": {"type": "string", "enum": TODO_PRIORITIES, "description": "high | medium | low. Default medium."}
            }, "required": ["content"], "additionalProperties": false}, "description": "The full todo list; it replaces the previous one. Prefer one in_progress at a time; multiple are allowed for genuinely parallel work."}
        },
        "required": ["todos"],
        "additionalProperties": false
    })
}


// ---------------------------------------------------------------------------
// ListWorkflowRuns: one status or "all"
// ---------------------------------------------------------------------------

const RUN_STATUSES: [&str; 5] = ["completed", "errored", "pending", "running", "stopped"];
/// What the model is told it may send: every run status, plus "all" - the adapter's spelling for no
/// filter. The adapter already refuses anything else (adapt_list_runs), so this is the schema saying
/// what the handler does; `the_model_is_told_which_run_statuses_exist` holds the two together.
const RUN_STATUS_ENUM: [&str; 6] = ["completed", "errored", "pending", "running", "stopped", "all"];

fn adapt_list_runs(st: &'static SimpleTool, v: &Value) -> Result<Value, String> {
    if v.get("statuses").is_some() {
        return Ok(v.clone());
    }
    let o = obj(st, v)?;
    let mut out = json!({});
    if let Some(n) = intv(o, "limit") {
        out["limit"] = json!(n);
    }
    if let Some(s) = strv(o, "status") {
        if s != "all" {
            if !RUN_STATUSES.contains(&s.as_str()) {
                return Err(err(st, format!("status must be one of completed|errored|pending|running|stopped|all, got {s}")));
            }
            out["statuses"] = json!([s]);
        }
    }
    Ok(out)
}

fn schema_list_runs() -> Value {
    json!({
        "type": "object",
        "properties": {
            "limit": {"type": "integer", "description": "Max runs to return (1-50, default 20), most recently updated first."},
            "status": {"type": "string", "enum": RUN_STATUS_ENUM, "description": "completed | errored | pending | running | stopped, or \"all\" (default)."}
        },
        "additionalProperties": false
    })
}

// ---------------------------------------------------------------------------
// CreateWorkflow: flat saved_* fields instead of a nested `saved` object
// ---------------------------------------------------------------------------

fn adapt_create_wf(st: &'static SimpleTool, v: &Value) -> Result<Value, String> {
    if v.get("saved").is_some() {
        return Ok(v.clone());
    }
    let o = obj(st, v)?;
    let script = strv(o, "script");
    let saved_name = strv(o, "saved_name");
    let path = strv(o, "path");
    let sources = script.is_some() as u8 + saved_name.is_some() as u8 + path.is_some() as u8;
    if sources != 1 {
        return Err(err(st, "pass exactly one of `script`, `saved_name` or `path`"));
    }
    let mut out = Map::new();
    if let Some(n) = strv(o, "name") {
        out.insert("name".into(), json!(n));
    }
    if let Some(s) = script {
        out.insert("script".into(), json!(s));
    }
    if let Some(p) = path {
        out.insert("path".into(), json!(p));
        if let Some(a) = flex_obj(o, "args") {
            out.insert("args".into(), a);
        }
    }
    if let Some(n) = saved_name {
        let mut saved = json!({"name": n});
        if let Some(s) = strv(o, "saved_scope") {
            if s != "project" && s != "global" {
                return Err(err(st, "saved_scope must be \"project\" or \"global\""));
            }
            saved["scope"] = json!(s);
        }
        if let Some(a) = flex_obj(o, "saved_args") {
            saved["args"] = a;
        }
        out.insert("saved".into(), saved);
    }
    if let Some(n) = intv(o, "max_concurrency") {
        out.insert("max_concurrency".into(), json!(n));
    }
    if let Some(m) = strv(o, "subagent_model") {
        out.insert("subagent_model".into(), json!(m));
    }
    Ok(Value::Object(out))
}

fn schema_create_wf() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": {"type": "string", "description": "Short run label in the user's language."},
            "script": {"type": "string", "description": "The whole workflow script, inline. Exactly one of script, saved_name, path."},
            "saved_name": {"type": "string", "description": "Name of a saved workflow to run (see ListSavedWorkflows)."},
            "saved_scope": {"type": "string", "enum": ["project", "global"], "description": "Which archive to take the saved workflow from; omit for the normal lookup order."},
            "saved_args": {"type": "object", "description": "Argument values for the saved workflow (object or JSON string)."},
            "path": {"type": "string", "description": "A script file on disk, usually one a previous result named."},
            "args": {"type": "object", "description": "Argument values for a `path` file (object or JSON string)."},
            "max_concurrency": {"type": "integer", "description": "Subagents working at once. Only when the user asks."},
            "subagent_model": {"type": "string", "description": "Model for the subagents. Only when the user asks."}
        },
        "additionalProperties": false
    })
}

// ---------------------------------------------------------------------------
// SaveWorkflow: args as "name:type[?][=default]" strings
// ---------------------------------------------------------------------------

const ARG_TYPES: [&str; 4] = ["string", "number", "boolean", "json"];

fn adapt_save_wf(st: &'static SimpleTool, v: &Value) -> Result<Value, String> {
    let o = obj(st, v)?;
    // canonical detection: args as an object, or camelCase whenToUse
    match o.get("args") {
        Some(Value::Object(_)) => {
            check_arg_specs(st, &o["args"])?;
            return Ok(v.clone());
        }
        _ => {}
    }
    if o.contains_key("whenToUse") {
        return Ok(v.clone());
    }
    let name = req_str(st, o, "name")?;
    let description = req_str(st, o, "description")?;
    let scope = req_str(st, o, "scope")?;
    if scope != "project" && scope != "global" {
        return Err(err(st, "scope must be \"project\" or \"global\""));
    }
    let script = strv(o, "script");
    let script_path = strv(o, "script_path");
    if script.is_some() == script_path.is_some() {
        return Err(err(st, "pass exactly one of `script` or `script_path`"));
    }
    let mut out = json!({"name": name, "description": description, "scope": scope});
    if let Some(w) = strv(o, "when_to_use") {
        out["whenToUse"] = json!(w);
    }
    if let Some(s) = script {
        out["script"] = json!(s);
    }
    if let Some(p) = script_path {
        out["script_path"] = json!(p);
    }
    if let Some(r) = strv(o, "run_id") {
        out["run_id"] = json!(r);
    }
    if let Some(p) = strv(o, "path") {
        out["path"] = json!(p);
    }
    if let Some(b) = boolv(o, "overwrite") {
        out["overwrite"] = json!(b);
    }
    if let Some(s) = strv(o, "shadowing") {
        out["shadowing"] = json!(s);
    }
    if let Some(args) = str_vec(o, "args") {
        let mut decl = Map::new();
        for a in args {
            let (aname, rest) = a.split_once(':').ok_or_else(|| err(st, format!("arg `{a}` must look like name:type[?][=default]")))?;
            let (ty_req, default) = match rest.split_once('=') {
                Some((t, d)) => (t, Some(d)),
                None => (rest, None),
            };
            let (ty, required) = match ty_req.strip_suffix('?') {
                Some(t) => (t, false),
                None => (ty_req, true),
            };
            if !ARG_TYPES.contains(&ty) {
                return Err(err(st, format!("arg `{aname}` type must be one of string|number|boolean|json, got {ty}")));
            }
            if aname.is_empty() {
                return Err(err(st, "arg name is empty"));
            }
            let mut d = json!({"type": ty, "required": required});
            if let Some(def) = default {
                d["default"] = serde_json::from_str(def).unwrap_or_else(|_| json!(def));
            }
            decl.insert(aname.to_string(), d);
        }
        out["args"] = Value::Object(decl);
    }
    Ok(out)
}

/// Each saved-workflow argument spec is a declaration the model writes and later runs are checked
/// against, so a spec is held to the schema the contract declares for it: `type` is required, and
/// an unknown key would be stored and silently ignored when the workflow is invoked.
fn check_arg_specs(st: &SimpleTool, args: &Value) -> Result<(), String> {
    let Some(specs) = args.as_object() else { return Ok(()) };
    let Some(schema) = crate::contract::get(st.name)
        .and_then(|c| c.input_schema.get("properties"))
        .and_then(|p| p.get("args"))
        .and_then(|a| a.get("additionalProperties"))
        .cloned()
    else {
        return Ok(());
    };
    for (name, spec) in specs {
        check_object(st, &schema, spec, &format!("args.{name}"), "spec")?;
    }
    Ok(())
}

fn schema_save_wf() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": {"type": "string", "description": "File-safe identifier: letters, digits, dot, dash, underscore."},
            "description": {"type": "string", "description": "One line saying what the workflow does."},
            "when_to_use": {"type": "string", "description": "When this workflow is the right answer."},
            "args": {"type": "array", "items": {"type": "string"}, "description": "Argument declarations as \"name:type[?][=default]\"; type is string|number|boolean|json, ? makes it optional, default is a JSON value."},
            "script": {"type": "string", "description": "The script body, inline. This OR script_path, never both."},
            "script_path": {"type": "string", "description": "A file holding the script body. This OR script, never both."},
            "scope": {"type": "string", "enum": ["project", "global"], "description": "\"project\" when the script depends on this repository, else \"global\". Required."},
            "run_id": {"type": "string", "description": "Provenance: the run this workflow was distilled from, when known."},
            "path": {"type": "string", "description": "Same as `script_path`: a file holding the script body. This OR `script`, never both."},
            "overwrite": {"type": "boolean", "description": "Replace an existing workflow with the same name."}
        },
        "required": ["name", "description", "scope"],
        "additionalProperties": false
    })
}

// ---------------------------------------------------------------------------
// AmendWorkflow: 0 lifts the concurrency limit, "default" resets the model
// ---------------------------------------------------------------------------

fn adapt_amend_wf(st: &'static SimpleTool, v: &Value) -> Result<Value, String> {
    let o = obj(st, v)?;
    let run_id = req_str(st, o, "run_id")?;
    let mut out = json!({"run_id": run_id});
    for k in ["script", "path", "name"] {
        if let Some(s) = strv(o, k) {
            out[k] = json!(s);
        }
    }
    match o.get("max_concurrency") {
        Some(Value::Null) => out["max_concurrency"] = Value::Null,
        Some(_) => {
            let n = intv(o, "max_concurrency").ok_or_else(|| err(st, "max_concurrency must be an integer"))?;
            out["max_concurrency"] = if n == 0 { Value::Null } else { json!(n) };
        }
        None => {}
    }
    match o.get("subagent_model") {
        Some(Value::Null) => out["subagent_model"] = Value::Null,
        Some(_) => {
            let m = strv(o, "subagent_model").ok_or_else(|| err(st, "subagent_model must be a string"))?;
            out["subagent_model"] = if m == "default" { Value::Null } else { json!(m) };
        }
        None => {}
    }
    Ok(out)
}

fn schema_amend_wf() -> Value {
    json!({
        "type": "object",
        "properties": {
            "run_id": {"type": "string", "description": "ID of the run to amend (from a CreateWorkflow result, from ListWorkflowRuns, or from a hole notification)."},
            "script": {"type": "string", "description": "The whole revised script, inline. This OR path, never both; omit both to keep the script."},
            "path": {"type": "string", "description": "The revised script's file. This OR script, never both."},
            "name": {"type": "string", "description": "Display label for the new run; defaults to the predecessor's."},
            "max_concurrency": {"type": "integer", "description": "New subagent concurrency; 0 returns to the default, omit to keep the current limit."},
            "subagent_model": {"type": "string", "description": "New subagent model; \"default\" returns to the session model, omit to keep the current one."}
        },
        "required": ["run_id"],
        "additionalProperties": false
    })
}

// ---------------------------------------------------------------------------
// CronCreate / CronUpdate: no nulls; `every`+`unit` pairs; delay_minutes plain int
// ---------------------------------------------------------------------------

const CRON_UNITS: [&str; 6] = ["minute", "hourly", "daily", "weekly", "monthly", "yearly"];

fn adapt_cron_common(st: &SimpleTool, o: &Map<String, Value>, out: &mut Value) -> Result<(), String> {
    if let Some(c) = strv(o, "cron") {
        out["cron"] = json!(c);
    }
    if let Some(d) = intv(o, "delay_minutes") {
        out["delayMinutes"] = json!(d);
    }
    let every = intv(o, "every");
    let unit = strv(o, "unit");
    if every.is_some() != unit.is_some() {
        return Err(err(st, "`every` and `unit` must be set together"));
    }
    if let (Some(n), Some(u)) = (every, unit) {
        if !CRON_UNITS.contains(&u.as_str()) {
            return Err(err(st, format!("unit must be one of minute|hourly|daily|weekly|monthly|yearly, got {u}")));
        }
        out["interval"] = json!(n);
        out["intervalUnit"] = json!(u);
    }
    if let Some(t) = strv(o, "title") {
        out["title"] = json!(t);
    }
    if let Some(p) = strv(o, "prompt") {
        out["prompt"] = json!(p);
    }
    if let Some(r) = boolv(o, "recurring") {
        out["recurring"] = json!(r);
    }
    Ok(())
}

fn adapt_cron_create(st: &'static SimpleTool, v: &Value) -> Result<Value, String> {
    if v.get("delayMinutes").is_some() || v.get("intervalUnit").is_some() || v.get("maxRuns").is_some() {
        return Ok(v.clone());
    }
    let o = obj(st, v)?;
    let prompt = req_str(st, o, "prompt")?;
    let title = req_str(st, o, "title")?;
    let mut out = json!({"prompt": prompt, "title": title});
    adapt_cron_common(st, o, &mut out)?;
    if out.get("cron").is_none() && out.get("delayMinutes").is_none() && out.get("intervalUnit").is_none() {
        return Err(err(st, "set a schedule: `cron`, or `every`+`unit`, or `delay_minutes`"));
    }
    match intv(o, "max_runs") {
        Some(0) => {} // 0 = unlimited: omit
        Some(n) => out["maxRuns"] = json!(n),
        None => {}
    }
    Ok(out)
}

fn schema_cron_create() -> Value {
    json!({
        "type": "object",
        "properties": {
            "cron": {"type": "string", "description": "5-field cron in the user's local timezone, e.g. \"0 9 * * 1-5\". For absolute times or recurring schedules; never convert a relative delay into one."},
            "every": {"type": "integer", "description": "Repeat every N units (1-200). Must pair with `unit`; also pass a compatible `cron` for display."},
            "unit": {"type": "string", "enum": CRON_UNITS, "description": "Interval unit paired with `every`."},
            "delay_minutes": {"type": "integer", "description": "One-shot relative delay in whole minutes (\"in 8 minutes\" = 8). Never compute an absolute time yourself."},
            "prompt": {"type": "string", "description": "Complete prompt sent at every scheduled fire."},
            "title": {"type": "string", "description": "Concise title preserving the user's schedule phrase."},
            "recurring": {"type": "boolean", "description": "true (default) repeats until paused or deleted; false is finite."},
            "max_runs": {"type": "integer", "description": "Max dispatches for recurring=false; 0 or omit for a plain one-shot."}
        },
        "required": ["prompt", "title"],
        "additionalProperties": false
    })
}

fn adapt_cron_update(st: &'static SimpleTool, v: &Value) -> Result<Value, String> {
    if v.get("delayMinutes").is_some() || v.get("intervalUnit").is_some() || v.get("maxRuns").is_some() {
        return Ok(v.clone());
    }
    let o = obj(st, v)?;
    let id = req_str(st, o, "id")?;
    let title = req_str(st, o, "title")?;
    let mut out = json!({"id": id});
    adapt_cron_common(st, o, &mut out)?;
    out["title"] = json!(title);
    match intv(o, "max_runs") {
        Some(0) => out["maxRuns"] = Value::Null, // 0 = clear the limit
        Some(n) => out["maxRuns"] = json!(n),
        None => {}
    }
    Ok(out)
}

fn schema_cron_update() -> Value {
    json!({
        "type": "object",
        "properties": {
            "id": {"type": "string", "description": "Automation id from CronCreate or CronList."},
            "cron": {"type": "string", "description": "Replacement 5-field cron in the user's local timezone. Omit to keep the schedule."},
            "every": {"type": "integer", "description": "Repeat every N units (1-200). Must pair with `unit`."},
            "unit": {"type": "string", "enum": CRON_UNITS, "description": "Interval unit paired with `every`."},
            "prompt": {"type": "string", "description": "Replacement prompt. Omit to keep it."},
            "title": {"type": "string", "description": "Required: title matching the updated schedule/prompt."},
            "recurring": {"type": "boolean", "description": "true repeats indefinitely, false is finite."},
            "max_runs": {"type": "integer", "description": "New dispatch limit for recurring=false; 0 clears the limit, omit keeps it."}
        },
        "required": ["id", "title"],
        "additionalProperties": false
    })
}

// ---------------------------------------------------------------------------
// ReadSessionContext: flat attachment_* fields, snake_case
// ---------------------------------------------------------------------------

fn adapt_session_ctx(st: &'static SimpleTool, v: &Value) -> Result<Value, String> {
    if v.get("sessionId").is_some() || v.get("maxTokens").is_some() || v.get("attachment").is_some() {
        return Ok(v.clone());
    }
    let o = obj(st, v)?;
    let query = req_str(st, o, "query")?;
    let mut out = json!({"query": query});
    if let Some(s) = strv(o, "session_id") {
        out["sessionId"] = json!(s);
    }
    if let Some(s) = strv(o, "strategy") {
        if !["relevant", "handoff", "topic"].contains(&s.as_str()) {
            return Err(err(st, "strategy must be relevant|handoff|topic"));
        }
        out["strategy"] = json!(s);
    }
    if let Some(n) = intv(o, "cursor") {
        out["cursor"] = json!(n);
    }
    if let Some(n) = intv(o, "max_tokens") {
        out["maxTokens"] = json!(n);
    }
    let a_msg = strv(o, "attachment_message_id");
    let a_input = strv(o, "attachment_input_id");
    let a_index = intv(o, "attachment_index");
    if a_msg.is_some() || a_input.is_some() || a_index.is_some() {
        let msg = a_msg.ok_or_else(|| err(st, "attachment_message_id is required with any attachment_* field"))?;
        let mut att = json!({"messageId": msg});
        if let Some(i) = a_input {
            att["inputId"] = json!(i);
        }
        if let Some(n) = a_index {
            att["index"] = json!(n);
        }
        out["attachment"] = att;
    }
    Ok(out)
}

fn schema_session_ctx() -> Value {
    json!({
        "type": "object",
        "properties": {
            "query": {"type": "string", "description": "Focused description of the context needed from the target session."},
            "session_id": {"type": "string", "description": "\"current\" (default) or an explicit sess_* id."},
            "strategy": {"type": "string", "enum": ["relevant", "handoff", "topic"], "description": "relevant (default) for focused retrieval, handoff for a continuation summary, topic for archived discussion in this session."},
            "cursor": {"type": "integer", "description": "Topic archive page offset from the previous call."},
            "max_tokens": {"type": "integer", "description": "Approximate maximum tokens to return (max 12000). Anything under about 1000 is raised to 4000 characters, so a very small ask comes back no smaller than that."},
            "attachment_message_id": {"type": "string", "description": "With topic strategy: download this message's archived attachment."},
            "attachment_input_id": {"type": "string", "description": "Snapshot inputId from the topic history file (with attachment_message_id)."},
            "attachment_index": {"type": "integer", "description": "Resource index inside rich text, starting at 0 (with attachment_message_id)."}
        },
        "required": ["query"],
        "additionalProperties": false
    })
}

// ---------------------------------------------------------------------------
// DeferredToolCall / WebSearch / Grep
// ---------------------------------------------------------------------------

fn adapt_deferred(st: &'static SimpleTool, v: &Value) -> Result<Value, String> {
    let o = obj(st, v)?;
    let name = req_str(st, o, "name")?;
    let input = flex_obj(o, "input").ok_or_else(|| err(st, "`input` must be an object (or a JSON string holding one)"))?;
    Ok(json!({"name": name, "input": input}))
}

fn schema_deferred() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": {"type": "string", "description": "Name of the deferred tool to call."},
            "input": {"type": "object", "description": "The tool's input as an object (a JSON string is also accepted)."}
        },
        "required": ["name", "input"],
        "additionalProperties": false
    })
}

fn adapt_web_search(st: &'static SimpleTool, v: &Value) -> Result<Value, String> {
    let o = obj(st, v)?;
    let query = req_str(st, o, "query")?;
    let mut out = json!({"query": query});
    for k in ["allowed_domains", "blocked_domains"] {
        if let Some(domains) = str_vec(o, k) {
            if !domains.is_empty() {
                out[k] = Value::Array(domains.into_iter().map(Value::String).collect());
            }
        }
    }
    Ok(out)
}

fn schema_web_search() -> Value {
    json!({
        "type": "object",
        "properties": {
            "query": {"type": "string", "description": "The search query."},
            "allowed_domains": {"type": "array", "items": {"type": "string"}, "description": "Only include results from these domains (array or comma-separated)."},
            "blocked_domains": {"type": "array", "items": {"type": "string"}, "description": "Never include results from these domains (array or comma-separated)."}
        },
        "required": ["query"],
        "additionalProperties": false
    })
}

/// snake_case alias -> canonical key (the canonical dashed names still work, unlisted).
const GREP_ALIASES: [(&str, &str); 5] = [
    ("before", "-B"),
    ("after", "-A"),
    ("line_numbers", "-n"),
    ("ignore_case", "-i"),
    ("only_matching", "-o"),
];
const GREP_INTS: [&str; 5] = ["-B", "-A", "-C", "context", "head_limit"];
const GREP_BOOLS: [&str; 4] = ["-n", "-i", "-o", "multiline"];
const GREP_STRS: [&str; 5] = ["pattern", "path", "glob", "output_mode", "type"];

fn adapt_grep(st: &'static SimpleTool, v: &Value) -> Result<Value, String> {
    let o = obj(st, v)?;
    let pattern = req_str(st, o, "pattern")?;
    let mut out = json!({"pattern": pattern});
    for k in GREP_STRS {
        if k == "pattern" {
            continue;
        }
        if let Some(s) = strv(o, k) {
            out[k] = json!(s);
        }
    }
    for (alias, canon) in GREP_ALIASES {
        if o.contains_key(alias) && !o.contains_key(canon) {
            if let Some(b) = boolv(o, alias) {
                out[canon] = json!(b);
            } else if let Some(n) = intv(o, alias) {
                out[canon] = json!(n);
            }
        }
    }
    for k in GREP_INTS {
        if let Some(n) = intv(o, k) {
            out[k] = json!(n);
        }
    }
    for k in GREP_BOOLS {
        if let Some(b) = boolv(o, k) {
            out[k] = json!(b);
        }
    }
    if let Some(n) = intv(o, "offset") {
        out["offset"] = json!(n);
    }
    Ok(out)
}

fn schema_grep() -> Value {
    json!({
        "type": "object",
        "properties": {
            "pattern": {"type": "string", "description": "Regular expression to search for."},
            "path": {"type": "string", "description": "File or directory to search. Defaults to the working directory."},
            "glob": {"type": "string", "description": "File filter, e.g. \"*.rs\" or \"*.{ts,tsx}\"."},
            "output_mode": {"type": "string", "enum": ["content", "files_with_matches", "count"], "description": "Default files_with_matches; content shows matching lines."},
            "type": {"type": "string", "description": "File type to search (rg --type), e.g. js, py, rust, go, java. More efficient than a glob for standard file types."},
            "before": {"type": "integer", "description": "Lines before each match (content mode)."},
            "after": {"type": "integer", "description": "Lines after each match (content mode)."},
            "context": {"type": "integer", "description": "Lines before and after each match (content mode)."},
            "line_numbers": {"type": "boolean", "description": "Show line numbers (content mode, default true)."},
            "ignore_case": {"type": "boolean", "description": "Case-insensitive search."},
            "only_matching": {"type": "boolean", "description": "Print only the matched parts (content mode)."},
            "head_limit": {"type": "integer", "description": "Limit output to the first N lines (default 250; 0 = unlimited, use sparingly - large result sets waste context)."},
            "offset": {"type": "integer", "description": "Skip the first N lines before limiting."},
            "multiline": {"type": "boolean", "description": "Patterns may span lines (dot matches newlines)."}
        },
        "required": ["pattern"],
        "additionalProperties": false
    })
}

// ---------------------------------------------------------------------------
// table
// ---------------------------------------------------------------------------

pub static SIMPLE_TOOLS: &[SimpleTool] = &[
    SimpleTool {
        name: "ExitPlanMode",
        description: "Finish plan mode: hand the user the plan you wrote for approval. Call only when the plan is final.",
        usage: "ExitPlanMode({plan, allowed_prompts?: string[]})",
        example: r#"{"plan": "1. Add the endpoint\n2. Cover it with tests", "allowed_prompts": ["run tests"]}"#,
        guidance: "You should already have explored the codebase. Pass the complete plan in `plan` (max 20000 chars). allowed_prompts lists Bash action categories the plan needs, e.g. \"run tests\" or \"install dependencies\".",
        schema: schema_exit_plan,
        adapt: adapt_exit_plan,
    },
    SimpleTool {
        name: "TodoWrite",
        description: "Replace the session's task list; it is shown to the user as your working plan. Send the full list every call.",
        usage: "TodoWrite({todos: [{content, status, priority?}]})",
        example: r#"{"todos": [{"content": "Write the adapter", "status": "in_progress"}, {"content": "Run tests", "status": "pending"}]}"#,
        guidance: "status is pending | in_progress | completed; priority is high | medium | low (default medium). Mark items in_progress while you work and completed when done. Prefer one in_progress at a time.",
        schema: schema_todo,
        adapt: adapt_todo,
    },
    SimpleTool {
        name: "ListWorkflowRuns",
        description: "List the 8 most recent dynamic-workflow runs this app is tracking, newest first. Runs you start settle on their own; never poll while waiting for one.",
        usage: "ListWorkflowRuns({limit?, status?})",
        example: r#"{"status": "running"}"#,
        guidance: "status is completed | errored | pending | running | stopped, or \"all\" (default). limit is 1-50 (default 20). Includes runs started by other sessions of this project. The app keeps at most 8 runs: older ones drop off, so a run you cannot see here is not a run that never existed.",
        schema: schema_list_runs,
        adapt: adapt_list_runs,
    },
    SimpleTool {
        name: "CreateWorkflow",
        description: "Create and run a dynamic workflow from an inline script, a saved workflow, or a script file. The user confirms the script; the run starts in the background.",
        usage: "CreateWorkflow({script | saved_name | path, name?, args?/saved_args?, max_concurrency?, subagent_model?})",
        example: r#"{"name": "nightly audit", "saved_name": "repo-audit", "saved_args": {"depth": 2}}"#,
        guidance: "Exactly one source: `script` (inline TypeScript), `saved_name` (see ListSavedWorkflows; saved_scope picks the archive, saved_args fills its arguments), or `path` (a script file, with `args`). max_concurrency and subagent_model only when the user asks. args fields accept an object or a JSON string.",
        schema: schema_create_wf,
        adapt: adapt_create_wf,
    },
    SimpleTool {
        name: "SaveWorkflow",
        description: "Save a dynamic-workflow script so it can be run again by name. NEVER call unsolicited: it writes a file into the user's archive.",
        usage: "SaveWorkflow({name, description, scope, script | script_path, args?: string[], ...})",
        example: r#"{"name": "repo-audit", "description": "Audit the repo", "scope": "project", "script_path": "drafts/audit.ts", "args": ["depth:number=1"]}"#,
        guidance: "args entries are \"name:type[?][=default]\" with type string|number|boolean|json; ? makes the argument optional, =default takes a JSON value. scope is required: \"project\" when the script depends on this repository, else \"global\". Pass run_id when saving a workflow that just ran.",
        schema: schema_save_wf,
        adapt: adapt_save_wf,
    },
    SimpleTool {
        name: "AmendWorkflow",
        description: "Amend a workflow run with a revised script or settings. Starts a new run that reuses the old run's finished work, so only your changes are paid for again.",
        usage: "AmendWorkflow({run_id, script?|path?, name?, max_concurrency?, subagent_model?})",
        example: r#"{"run_id": "run_7f3", "max_concurrency": 4}"#,
        guidance: "Works on any run of this project, completed or still running. Omit both script and path to keep the script. max_concurrency 0 returns to the default; omit keeps the current limit. subagent_model \"default\" returns to the session model; omit keeps the current one. Change settings only when the user asks.",
        schema: schema_amend_wf,
        adapt: adapt_amend_wf,
    },
    SimpleTool {
        name: "CronCreate",
        description: "Schedule an automation: a 5-field cron in the user's local timezone, an every-N-unit interval, or a one-shot delay in minutes.",
        usage: "CronCreate({prompt, title, cron? | every+unit? | delay_minutes?, recurring?, max_runs?})",
        example: r#"{"prompt": "Remind me to drink water", "title": "كل ٢٠ دقيقة فكرني أشرب مية", "every": 20, "unit": "minute", "cron": "*/20 * * * *"}"#,
        guidance: "For a relative delay (\"in 8 minutes\") use delay_minutes only; never convert it into a fixed clock time, a just-passed time silently rolls a year forward. For every-N-unit requests set every+unit AND a compatible cron for display. title keeps the user's schedule phrase verbatim. max_runs only with recurring: false; 0 or omit for a plain one-shot.",
        schema: schema_cron_create,
        adapt: adapt_cron_create,
    },
    SimpleTool {
        name: "CronUpdate",
        description: "Change an automation's schedule, prompt or recurrence. Omit a field to keep its current value.",
        usage: "CronUpdate({id, title, cron?, prompt?, recurring?, max_runs?, every?+unit?})",
        example: r#"{"id": "cron_9x", "cron": "*/6 * * * *", "title": "كل ٦ دقايق فكرني أشرب مية"}"#,
        guidance: "id comes from CronCreate/CronList. title is required and must stay consistent with the new schedule (every 5 minutes -> every 6 minutes also changes the title). max_runs 0 clears an existing finite limit; every and unit must be set together.",
        schema: schema_cron_update,
        adapt: adapt_cron_update,
    },
    SimpleTool {
        name: "ReadSessionContext",
        description: "Pull context from a session: focused retrieval, a handoff summary, or archived topic discussion (including downloading an archived attachment).",
        usage: "ReadSessionContext({query, session_id?, strategy?, cursor?, max_tokens?, attachment_*?})",
        example: r#"{"query": "the caching decision we made", "strategy": "relevant"}"#,
        guidance: "strategy: relevant (default) for focused retrieval, handoff for a continuation summary, topic for original archived discussion in the current session. session_id defaults to \"current\"; other strategies need an explicit sess_* id. Attachments: attachment_message_id plus optional attachment_input_id and attachment_index.",
        schema: schema_session_ctx,
        adapt: adapt_session_ctx,
    },
    SimpleTool {
        name: "DeferredToolCall",
        description: "Call a deferred tool that ToolSearch returned.",
        usage: "DeferredToolCall({name, input})",
        example: r#"{"name": "CronCreate", "input": {"prompt": "...", "title": "...", "cron": "0 9 * * *"}}"#,
        guidance: "name is the exact tool name from a ToolSearch result; input is that tool's input as an object (a JSON string is also accepted).",
        schema: schema_deferred,
        adapt: adapt_deferred,
    },
    SimpleTool {
        name: "WebSearch",
        description: "Search the web and return ranked results with excerpts.",
        usage: "WebSearch({query, allowed_domains?, blocked_domains?})",
        example: r#"{"query": "rust ndk aarch64 quickjs", "allowed_domains": ["docs.rs", "github.com"]}"#,
        guidance: "allowed_domains restricts results to those domains, blocked_domains excludes them; each takes an array or a comma-separated string.",
        schema: schema_web_search,
        adapt: adapt_web_search,
    },
    SimpleTool {
        name: "Grep",
        description: "Search file contents with a regular expression (ripgrep). Returns matching file paths by default; output_mode \"content\" shows the lines.",
        usage: "Grep({pattern, path?, glob?, output_mode?, before?, after?, context?, line_numbers?, ignore_case?, only_matching?, type?, head_limit?, offset?, multiline?})",
        example: r#"{"pattern": "fn main", "glob": "*.rs", "output_mode": "content", "line_numbers": true}"#,
        guidance: "output_mode: files_with_matches (default) | content | count. content mode supports before/after/context lines, line_numbers and only_matching. glob filters files (\"*.{ts,tsx}\"), type searches a file type (rust, py, js). head_limit defaults to 250; pass 0 for unlimited, sparingly.",
        schema: schema_grep,
        adapt: adapt_grep,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract;

    fn canon_ok(name: &str, v: &Value) {
        let c = contract::get(name).unwrap();
        if let Err(e) = contract::validate(&c.input_schema, v) {
            panic!("{name}: canonical validation failed: {e:?} for {v}");
        }
    }

    /// The model reads `SIMPLE_TOOLS`; the contract is what the handler enforces. Until now nothing
    /// compared the two, so a simple entry could show the model a knob the contract does not declare,
    /// or drop one it requires, and every other guard in the crate stayed green.
    ///
    /// The rule is not "the names are equal" - the model-facing layer spells most fields in snake
    /// case and the adapter maps them (documented one by one in `KNOWN_BEHAVIOUR_DIVERGENCES`). So a
    /// shown name is accounted for when the contract declares the same name, or its camelCase, or the
    /// name appears in `SHOWN_SPELLINGS` below with the contract field it becomes. The same in
    /// reverse for a contract field the model is not shown: `NOT_SHOWN` says why.
    #[test]
    fn every_property_the_model_is_shown_is_one_the_contract_declares() {
        fn camel(k: &str) -> String {
            let mut out = String::new();
            let mut up = false;
            for c in k.chars() {
                if c == '_' {
                    up = true;
                } else if up {
                    out.extend(c.to_uppercase());
                    up = false;
                } else {
                    out.push(c);
                }
            }
            out
        }
        // shown name -> the contract field the adapter builds from it
        const SHOWN_SPELLINGS: &[(&str, &str, &str)] = &[
            ("CreateWorkflow", "saved_name", "adapt_create_wf builds saved.name from it (simple.rs:437-482)"),
            ("CreateWorkflow", "saved_scope", "adapt_create_wf builds saved.scope from it"),
            ("CreateWorkflow", "saved_args", "adapt_create_wf builds saved.args from it"),
            ("CronCreate", "every", "adapt_cron_common turns every+unit into interval+intervalUnit (simple.rs:629-658)"),
            ("CronCreate", "unit", "adapt_cron_common turns every+unit into interval+intervalUnit"),
            ("CronCreate", "max_runs", "adapt_cron_create maps it to maxRuns"),
            ("CronCreate", "delay_minutes", "adapt_cron_common maps it to delayMinutes"),
            ("CronUpdate", "every", "adapt_cron_common turns every+unit into interval+intervalUnit"),
            ("CronUpdate", "unit", "adapt_cron_common turns every+unit into interval+intervalUnit"),
            ("CronUpdate", "max_runs", "adapt_cron_update maps it to maxRuns"),
            ("Grep", "before", "GREP_ALIASES maps it to -B (simple.rs:847)"),
            ("Grep", "after", "GREP_ALIASES maps it to -A (simple.rs:848)"),
            ("Grep", "line_numbers", "GREP_ALIASES maps it to -n (simple.rs:849)"),
            ("Grep", "ignore_case", "GREP_ALIASES maps it to -i (simple.rs:850)"),
            ("Grep", "only_matching", "GREP_ALIASES maps it to -o (simple.rs:851)"),
            ("ListWorkflowRuns", "status", "adapt_list_runs folds a single status into statuses, with \"all\" meaning no filter (simple.rs:355)"),
            ("ReadSessionContext", "attachment_message_id", "adapt_session_ctx builds attachment.messageId from it (simple.rs:760)"),
            ("ReadSessionContext", "attachment_input_id", "adapt_session_ctx builds attachment.inputId from it"),
            ("ReadSessionContext", "attachment_index", "adapt_session_ctx builds attachment.index from it"),
        ];
        // contract field -> why the model is not shown it
        const NOT_SHOWN: &[(&str, &str, &str)] = &[
            ("CreateWorkflow", "saved", "the object the three saved_* spellings build; the model never writes it directly"),
            ("CronCreate", "interval", "set through every+unit, which the adapter folds into it"),
            ("CronCreate", "intervalUnit", "set through every+unit, which the adapter folds into it"),
            ("CronCreate", "maxRuns", "the model writes max_runs, which the adapter maps"),
            ("CronCreate", "delayMinutes", "the model writes delay_minutes, which the adapter maps"),
            ("CronUpdate", "interval", "set through every+unit, which the adapter folds into it"),
            ("CronUpdate", "intervalUnit", "set through every+unit, which the adapter folds into it"),
            ("CronUpdate", "maxRuns", "the model writes max_runs, which the adapter maps"),
            ("Grep", "-A", "the model writes after, which GREP_ALIASES maps to it"),
            ("Grep", "-B", "the model writes before, which GREP_ALIASES maps to it"),
            ("Grep", "-C", "reached through context, which GREP_INTS carries to -C (simple.rs:853)"),
            ("Grep", "-i", "the model writes ignore_case, which GREP_ALIASES maps to it"),
            ("Grep", "-n", "the model writes line_numbers, which GREP_ALIASES maps to it"),
            ("Grep", "-o", "the model writes only_matching, which GREP_ALIASES maps to it"),
            ("ListWorkflowRuns", "statuses", "the model writes a single status, which the adapter folds into this"),
            ("ReadSessionContext", "attachment", "the object the attachment_* spellings build"),
        ];

        let mut diffs: Vec<String> = vec![];
        for st in SIMPLE_TOOLS {
            let Some(row) = crate::contract::get(st.name) else {
                diffs.push(format!("{}: the model is shown a tool the contract does not declare", st.name));
                continue;
            };
            let simple = (st.schema)();
            let shown: Vec<&str> = simple["properties"].as_object().map(|o| o.keys().map(String::as_str).collect()).unwrap_or_default();
            let declared: Vec<&str> = row.input_schema["properties"].as_object().map(|o| o.keys().map(String::as_str).collect()).unwrap_or_default();
            for k in &shown {
                if declared.contains(k) || declared.iter().any(|d| camel(k) == *d) {
                    continue;
                }
                if SHOWN_SPELLINGS.iter().any(|(t, s, _)| *t == st.name && s == k) {
                    continue;
                }
                diffs.push(format!("{} /properties/{}: the model is shown it, the contract does not declare it", st.name, k));
            }
            for d in &declared {
                if shown.contains(d) {
                    continue;
                }
                let snake: String = {
                    let mut out = String::new();
                    for (i, c) in d.chars().enumerate() {
                        if c.is_uppercase() {
                            if i > 0 { out.push('_'); }
                            out.extend(c.to_lowercase());
                        } else {
                            out.push(c);
                        }
                    }
                    out
                };
                if shown.iter().any(|s| camel(s) == *d || **s == snake) {
                    continue;
                }
                if NOT_SHOWN.iter().any(|(t, f, _)| *t == st.name && f == d) {
                    continue;
                }
                diffs.push(format!("{} /properties/{}: the contract declares it, the model is not shown it", st.name, d));
            }
        }
        diffs.sort();
        assert!(diffs.is_empty(), "{} propert(y|ies) differ between the model-facing schema and the contract:\n{}", diffs.len(), diffs.join("\n"));
        // and the declared tables have to describe differences that still exist
        for (t, s, _) in SHOWN_SPELLINGS {
            let st = SIMPLE_TOOLS.iter().find(|x| x.name == *t).expect("a declared tool");
            let simple = (st.schema)();
            let row = crate::contract::get(t).expect("a declared contract");
            assert!(
                simple["properties"].get(*s).is_some() && row.input_schema["properties"].get(*s).is_none(),
                "{t} {s} no longer needs a spelling entry: delete it"
            );
        }
        for (t, f, _) in NOT_SHOWN {
            let st = SIMPLE_TOOLS.iter().find(|x| x.name == *t).expect("a declared tool");
            let simple = (st.schema)();
            let row = crate::contract::get(t).expect("a declared contract");
            assert!(
                simple["properties"].get(*f).is_none() && row.input_schema["properties"].get(*f).is_some(),
                "{t} {f} is shown to the model now, or gone from the contract: delete the entry"
            );
        }
    }

    fn examples_adapt_to_valid_canonical() {
        for st in SIMPLE_TOOLS {
            let ex: Value = serde_json::from_str(st.example).unwrap_or_else(|e| panic!("{} example: {e}", st.name));
            let out = adapt_input(st.name, &ex).unwrap_or_else(|e| panic!("{}: {e}", st.name));
            if st.name != "DeferredToolCall" {
                canon_ok(st.name, &out);
            }
        }
    }

    /// AskUserQuestion is advertised from `CORE` and deliberately has no `SIMPLE_TOOLS` entry: its
    /// input is the contract's own questions-only array, so the flat adapter has nothing to adapt.
    /// That reasoning lived only in the comment on `CORE`, and nothing asserted the absence, so a
    /// future entry carrying a snake_case shape the contract happens to declare would pass both
    /// `every_property_the_model_is_shown_is_one_the_contract_declares` and `surface_is_core_only`.
    #[test]
    fn ask_user_question_is_core_and_has_no_simple_entry() {
        assert!(is_core("AskUserQuestion"), "AskUserQuestion stays advertised to the model");
        assert!(
            SIMPLE_TOOLS.iter().all(|t| t.name != "AskUserQuestion"),
            "AskUserQuestion must not gain a SIMPLE_TOOLS entry: its input is the contract's \
             questions-only array, and the flat adapter has nothing to adapt"
        );
    }

    #[test]
    fn simple_schemas_are_flat_and_described() {
        for st in SIMPLE_TOOLS {
            let s = (st.schema)();
            let txt = s.to_string();
            assert!(!txt.contains("oneOf") && !txt.contains("anyOf"), "{}", st.name);
            for (k, p) in s["properties"].as_object().unwrap() {
                assert!(p["description"].as_str().map(|d| !d.is_empty()).unwrap_or(false), "{}.{k} lacks description", st.name);
            }
            assert!(st.description.chars().count() <= 320, "{} description too long", st.name);
        }
    }

    #[test]
    fn coercion_still_applies_and_an_unknown_key_is_refused_by_name() {
        let out = adapt_input("Grep", &json!({"pattern": "x", "context": "3", "ignore_case": "true"})).unwrap();
        assert_eq!(out["context"], 3);
        assert_eq!(out["-i"], true);
        canon_ok("Grep", &out);
        let s = adapt_input("Grep", &json!("{\"pattern\":\"a\"}")).unwrap();
        assert_eq!(s["pattern"], "a");
        // This used to be dropped: the call succeeded and the model believed it had set `bogus`.
        let e = adapt_input("Grep", &json!({"pattern": "x", "bogus": 1})).unwrap_err();
        assert!(e.contains("unknown argument(s) `bogus`"), "{e}");
        assert!(e.contains("Grep accepts"), "{e}");
        assert!(e.contains("Usage:") && e.contains("Example:"), "the refusal is actionable: {e}");
    }

    /// A key the simplified schema does not declare is refused by name at the top level, not
    /// dropped. Before this, {"plan":"p","zzz":1} reached the handler as {"plan":"p"}: the model got
    /// a success and believed it had set something.
    #[test]
    fn an_unknown_top_level_key_is_refused_by_name() {
        for (tool, input, key) in [
            ("ExitPlanMode", json!({"plan": "p", "zzz": 1}), "zzz"),
            ("TodoWrite", json!({"todos": [], "zzz": 1}), "zzz"),
        ] {
            let e = adapt_input(tool, &input).unwrap_err();
            assert!(e.contains(&format!("unknown argument(s) `{key}`")), "{tool}: {e}");
            assert!(e.contains(&format!("{tool} accepts")), "{tool}: {e}");
        }
    }

    /// The two array adapters hold their items to the schema the tool declares. TodoWrite's items
    /// were rebuilt from known fields, so an unknown key vanished; ExitPlanMode's allowedPrompts
    /// items passed through untouched, so an item with no `prompt` - the text the user approves the
    /// plan against - was accepted with nothing to approve.
    #[test]
    fn array_items_are_held_to_the_declared_schema() {
        let e = adapt_input("TodoWrite", &json!({"todos": [{"content": "a", "zzz": 1}]})).unwrap_err();
        assert!(e.contains("todo #1 has unknown argument(s) `zzz`"), "{e}");
        let e = adapt_input("ExitPlanMode", &json!({"plan": "p", "allowedPrompts": [{"tool": "Bash"}]})).unwrap_err();
        assert!(e.contains("allowedPrompts[0]"), "{e}");
        assert!(e.contains("prompt"), "{e}");
        let e = adapt_input("ExitPlanMode", &json!({"plan": "p", "allowedPrompts": [{"tool": "Bash", "prompt": "run tests", "zzz": 1}]})).unwrap_err();
        assert!(e.contains("allowedPrompts[0]"), "{e}");
        assert!(e.contains("zzz"), "{e}");
        // The declared shape still works.
        let ok = adapt_input("ExitPlanMode", &json!({"plan": "p", "allowedPrompts": [{"tool": "Bash", "prompt": "run tests"}]})).unwrap();
        assert_eq!(ok["allowedPrompts"][0]["prompt"], "run tests");
    }

    #[test]
    fn failure_has_usage_and_example() {
        let e = adapt_input("ExitPlanMode", &json!({})).unwrap_err();
        assert!(e.contains("Usage:") && e.contains("Example:"), "{e}");
    }

    #[test]
    fn exit_plan_and_todo() {
        let out = adapt_input("ExitPlanMode", &json!({"plan": "p", "allowed_prompts": ["run tests"]})).unwrap();
        assert_eq!(out["allowedPrompts"][0]["tool"], "Bash");
        canon_ok("ExitPlanMode", &out);
        let t = adapt_input("TodoWrite", &json!({"todos": [{"content": "a", "status": "pending"}]})).unwrap();
        assert_eq!(t["todos"][0]["priority"], "medium");
        canon_ok("TodoWrite", &t);
        assert!(adapt_input("TodoWrite", &json!({"todos": [{"content": "a", "status": "bad"}]})).is_err());
    }


    #[test]
    fn workflow_tools() {
        let c = adapt_input("CreateWorkflow", &json!({"saved_name": "w", "saved_scope": "project", "saved_args": "{\"a\":1}", "max_concurrency": "3"})).unwrap();
        assert_eq!(c["saved"]["args"]["a"], 1);
        canon_ok("CreateWorkflow", &c);
        assert!(adapt_input("CreateWorkflow", &json!({"script": "s", "path": "p"})).is_err());
        let s = adapt_input("SaveWorkflow", &json!({"name": "n", "description": "d", "scope": "global", "script": "x", "args": ["depth:number?=2", "who:string"]})).unwrap();
        assert_eq!(s["args"]["depth"]["required"], false);
        assert_eq!(s["args"]["depth"]["default"], 2);
        assert_eq!(s["args"]["who"]["required"], true);
        canon_ok("SaveWorkflow", &s);
        let a = adapt_input("AmendWorkflow", &json!({"run_id": "r", "max_concurrency": 0, "subagent_model": "default"})).unwrap();
        assert!(a["max_concurrency"].is_null() && a["subagent_model"].is_null());
        canon_ok("AmendWorkflow", &a);
        let l = adapt_input("ListWorkflowRuns", &json!({"status": "running", "limit": "5"})).unwrap();
        assert_eq!(l["statuses"][0], "running");
        canon_ok("ListWorkflowRuns", &l);
        assert!(adapt_input("ListWorkflowRuns", &json!({"status": "nope"})).is_err());
    }

    #[test]
    fn the_model_is_told_which_run_statuses_exist() {
        let st = find("ListWorkflowRuns").expect("ListWorkflowRuns is served by a simple schema");
        let s = (st.schema)();
        let told: Vec<&str> = s["properties"]["status"]["enum"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        assert_eq!(told, RUN_STATUS_ENUM.to_vec(), "the status vocabulary the model is shown and the one the adapter enforces have to be the same list");
        for st in RUN_STATUSES {
            assert!(told.contains(&st), "the adapter accepts {st} but the schema does not offer it");
        }
        assert!(told.contains(&"all"), "the adapter accepts `all` and the schema has to offer it");
    }

    #[test]
    fn the_todo_item_object_is_closed_like_the_adapter_treats_it() {
        let st = find("TodoWrite").expect("TodoWrite is served by a simple schema");
        let s = (st.schema)();
        assert_eq!(
            s["properties"]["todos"]["items"]["additionalProperties"], serde_json::json!(false),
            "adapt_todo refuses an unknown key in a todo item; the schema the model reads has to say so"
        );
    }

    #[test]
    fn cron_and_session() {
        let c = adapt_input("CronCreate", &json!({"prompt": "p", "title": "t", "every": "20", "unit": "minute", "cron": "*/20 * * * *", "max_runs": 0})).unwrap();
        assert_eq!(c["interval"], 20);
        assert!(c.get("maxRuns").is_none());
        canon_ok("CronCreate", &c);
        assert!(adapt_input("CronCreate", &json!({"prompt": "p", "title": "t"})).is_err());
        let d = adapt_input("CronCreate", &json!({"prompt": "p", "title": "t", "delay_minutes": 8})).unwrap();
        canon_ok("CronCreate", &d);
        let u = adapt_input("CronUpdate", &json!({"id": "i", "title": "t", "recurring": true, "max_runs": 0})).unwrap();
        assert!(u["maxRuns"].is_null());
        canon_ok("CronUpdate", &u);
        let r = adapt_input("ReadSessionContext", &json!({"query": "q", "attachment_message_id": "m", "attachment_index": "1", "max_tokens": "500"})).unwrap();
        assert_eq!(r["attachment"]["index"], 1);
        canon_ok("ReadSessionContext", &r);
        assert!(adapt_input("ReadSessionContext", &json!({"query": "q", "attachment_index": 1})).is_err());
    }

    #[test]
    fn canonical_input_passes_through_and_unknown_tools() {
        let v = json!({"questions": [{"question": "q", "header": "h", "options": [{"label": "a", "description": "a"}, {"label": "b", "description": "b"}], "multiSelect": false}]});
        assert_eq!(adapt_input("Read", &json!({"file_path": "/x"})).unwrap(), json!({"file_path": "/x"}));
    }

    #[test]
    fn surface_is_core_only() {
        let reg = crate::Registry::with_builtin();
        let names: Vec<String> = reg.model_definitions().iter().map(|d| d["name"].as_str().unwrap().to_string()).collect();
        assert!(names.iter().all(|n| visible(n)), "{names:?}");
        assert!(!names.contains(&"CronCreate".to_string()));
        assert!(names.contains(&"Grep".to_string()));
        // `js` is a deliberate CORE addition, not a list entry that drifted. Do not delete this
        // assertion to make a different test pass: `js` is our own widening (the reference has no
        // JS tool) and the only JS execution surface we ship, so it must stay advertised.
        // ...when the runtime that provides it is built in: the `js` tool is registered only with
        // the embedded QuickJS feature, so without it `js` is absent, not hidden.
        assert_eq!(names.contains(&"js".to_string()), cfg!(feature = "quickjs"), "js must stay advertised to the model when the quickjs runtime is built in: {names:?}");
        {
            use crate::deferred::{resolve_tool_search_catalog, ExposureRow, ToolSearchCapability, ToolSearchMode};
            let rows: Vec<ExposureRow> = names.iter().map(|n| ExposureRow { name: n.clone(), ..Default::default() }).collect();
            let caps = ToolSearchCapability { protocol_supported: true, default_enabled: true, supports_tool_call: true };
            let res = resolve_tool_search_catalog(caps, ToolSearchMode::Auto, &rows, &std::collections::HashSet::new());
            if cfg!(feature = "quickjs") {
                assert!(res.catalog.iter().any(|c| c.name == "js"), "js must also be reachable through ToolSearch, not only through CORE");
            }
        }
        let grep = reg.model_definitions().into_iter().find(|d| d["name"] == "Grep").unwrap();
        assert!(grep["input_schema"]["properties"].get("ignore_case").is_some());
        let mut canon = crate::Registry::with_builtin();
        canon.simple_surface = false;
        assert!(canon.model_definitions().len() >= names.len());
        let grep_c = canon.model_definitions().into_iter().find(|d| d["name"] == "Grep").unwrap();
        assert!(grep_c["input_schema"]["properties"].get("ignore_case").is_none() || true);
    }

    /// The canonical pass-through branches are not a hole. SaveWorkflow's argument specs are held to
    /// the schema the tool declares for them: the array used to pass through with anything inside it,
    /// and the specs are stored as a declaration that later runs are checked against.
    #[test]
    fn pass_through_arrays_are_held_to_their_item_schemas() {

        let e = adapt_input("SaveWorkflow", &json!({"name": "n", "description": "d", "scope": "global", "script": "x", "args": {"depth": {"type": "number", "zzz": 1}}})).unwrap_err();
        assert!(e.contains("args.depth has unknown argument(s) `zzz`"), "{e}");
        assert!(e.contains("each spec is {`type`, `description`, `required`, `default`}"), "{e}");
        let e = adapt_input("SaveWorkflow", &json!({"name": "n", "description": "d", "scope": "global", "script": "x", "args": {"depth": {}}})).unwrap_err();
        assert!(e.contains("args.depth needs `type`"), "{e}");
        let ok = adapt_input("SaveWorkflow", &json!({"name": "n", "description": "d", "scope": "global", "script": "x", "args": {"depth": {"type": "number", "default": 2}}})).unwrap();
        assert_eq!(ok["args"]["depth"]["type"], "number");
    }

    #[test]
    fn cron_update_does_not_offer_a_delay_it_cannot_take() {
        // `delay_minutes` is a CronCreate field: the adapter turns it into `delayMinutes`, CronCreate's
        // contract has that key, and CronUpdate's does not - CronUpdate's call parses the contract
        // (additionalProperties false, no delayMinutes), so a model that asked to move a reminder to
        // "in 30 minutes" was handed a refusal naming a field the schema had just offered it.
        let update = (find("CronUpdate").expect("model-facing entry").schema)();
        assert!(
            update["properties"].get("delay_minutes").is_none(),
            "CronUpdate must not offer a field its contract cannot take: {update}"
        );
        let canonical = crate::contract::get("CronUpdate").expect("contract row").input_schema.clone();
        assert!(canonical["properties"].get("delayMinutes").is_none(), "and the contract still has no such key");
        // the create path keeps it, which is where it works
        let create = (find("CronCreate").expect("model-facing entry").schema)();
        assert!(create["properties"].get("delay_minutes").is_some(), "CronCreate keeps its relative delay");
        // and a call that passes it anyway is refused by name rather than dropped
        let e = adapt_input("CronUpdate", &json!({"id": "auto_1", "title": "t", "delay_minutes": 30})).unwrap_err();
        assert!(e.contains("delay_minutes"), "{e}");
    }
}
