//! Admin tools, always gated by access mode (`ToolKind::Admin`: plan denies, yolo allows, every other mode asks):
//! - `ManageProviders`: list/add/edit/remove/refresh model providers through an injected `ProviderAdmin`.
//!   Secrets never travel through tool input or output: API keys are entered by the user in the credential UI.
//! - `ManageHarness`: the agent edits its own harness config (extra ask/deny rules, shell-backed custom tools).
//!   The agent can only tighten permissions (ask/deny); it can never add an allow rule, and custom tools are
//!   `Exec` tools, so each call still goes through the permission model.
use crate::fs_tools::write_atomic;
use crate::{bash::Bash, bool_arg, num_arg, str_arg, Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

// ------------------------------------------------------------------ providers
/// Implemented by the host over the provider registry (`reev-agent-auth`'s `ProviderTool`, behind the `auth`
/// feature, is the stock implementation). JSON in, JSON out: `{"status":"applied|ok|error|needs_approval|
/// needs_user_action", ...}`. Credentials never pass through it (`secret_ref` only).
pub trait ProviderAdmin: Send + Sync {
    fn call(&self, args: &Value) -> Value;
    /// The JSON-schema of the tool input (`properties.action.enum` etc.). `None` = the built-in generic schema.
    fn input_schema(&self) -> Option<Value> {
        None
    }
    fn description(&self) -> Option<String> {
        None
    }
}

#[cfg(feature = "auth")]
impl ProviderAdmin for reev_agent_auth::manage::ProviderTool {
    fn call(&self, args: &Value) -> Value {
        reev_agent_auth::manage::ProviderTool::call(self, args)
    }
    fn input_schema(&self) -> Option<Value> {
        reev_agent_auth::manage::tool_schema().get("input_schema").cloned()
    }
    fn description(&self) -> Option<String> {
        reev_agent_auth::manage::tool_schema().get("description").and_then(Value::as_str).map(String::from)
    }
}

/// Actions that only read state; everything else (add/update/remove/enable/disable/refresh/test) is Admin.
const READ_ACTIONS: [&str; 4] = ["list", "get", "search_catalog", "catalog"];

fn is_secret_key(k: &str) -> bool {
    let k = k.to_lowercase();
    ["key", "token", "secret", "password", "authorization", "credential"].iter().any(|s| k.contains(s)) && !k.ends_with("keyref") && !k.ends_with("_ref") && !k.ends_with("ref")
}

fn find_secret(v: &Value, path: &str) -> Option<String> {
    match v {
        Value::Object(m) => m.iter().find_map(|(k, x)| {
            let p = format!("{path}.{k}");
            if is_secret_key(k) && x.as_str().map(|s| !s.is_empty()).unwrap_or(false) {
                Some(p)
            } else {
                find_secret(x, &p)
            }
        }),
        Value::Array(a) => a.iter().enumerate().find_map(|(i, x)| find_secret(x, &format!("{path}[{i}]"))),
        _ => None,
    }
}

fn redact(v: &Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(m.iter().map(|(k, x)| (k.clone(), if is_secret_key(k) && x.is_string() { json!("***") } else { redact(x) })).collect()),
        Value::Array(a) => Value::Array(a.iter().map(redact).collect()),
        o => o.clone(),
    }
}

pub struct ManageProviders {
    pub admin: Arc<dyn ProviderAdmin>,
}

impl Tool for ManageProviders {
    fn name(&self) -> &str {
        "ManageProviders"
    }
    fn description(&self) -> String {
        self.admin.description().unwrap_or_else(|| "Inspect and configure model providers (list, get, add, update, remove, enable, disable, refresh_models, test). Never include API keys or tokens: reference them by `secret_ref` and ask the user to save the key in the app. Changes need user approval unless access mode is full; changes that move credentials to a new endpoint are also queued for the user's approval in the provider settings.".into())
    }
    fn input_schema(&self) -> Value {
        self.admin.input_schema().unwrap_or_else(|| json!({"type":"object","properties":{
            "action":{"type":"string"},
            "id":{"type":"string"},
            "config":{"type":"object"},
            "patch":{"type":"object"}
        },"required":["action"]}))
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Admin
    }
    fn kind_for(&self, input: &Value) -> ToolKind {
        match input.get("action").and_then(Value::as_str) {
            Some(a) if READ_ACTIONS.contains(&a) => ToolKind::Read,
            _ => ToolKind::Admin,
        }
    }
    fn permission_target(&self, input: &Value) -> Option<String> {
        let a = input.get("action").and_then(Value::as_str)?;
        Some(match input.get("id").and_then(Value::as_str) {
            Some(id) => format!("{a}:{id}"),
            None => a.to_string(),
        })
    }
    fn call(&self, _ctx: &ToolCtx, input: Value) -> ToolResult {
        let action = str_arg(&input, "action")?;
        for f in ["config", "patch"] {
            if let Some(c) = input.get(f) {
                if let Some(p) = find_secret(c, f) {
                    return Err(ToolError::InvalidInput(format!(
                        "`{p}` looks like a secret. Do not pass credentials through the agent: reference the key by `secret_ref` and ask the user to save it in the provider settings."
                    )));
                }
            }
        }
        let v = redact(&self.admin.call(&input));
        let status = v.get("status").and_then(Value::as_str).unwrap_or("ok").to_string();
        let text = format!("{action} {status}: {v}");
        match status.as_str() {
            "error" => Err(ToolError::Io(v.get("error").and_then(Value::as_str).unwrap_or("provider error").to_string())),
            // The change is queued for the user in the app; nothing happened yet. Not an error, but flagged in meta
            // so the engine/UI can surface it as a pending approval.
            "needs_approval" | "needs_user_action" => Ok(ToolOutput::ok(format!("{text}\nPENDING: nothing changed yet; tell the user to approve it in the app.")).with_meta(json!({"pending_approval": true, "result": v}))),
            _ => Ok(ToolOutput::ok(text).with_meta(v)),
        }
    }
}

// ------------------------------------------------------------------ harness
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CustomToolDef {
    pub name: String,
    pub description: String,
    pub command: String,
    pub input_schema: Value,
    pub timeout_ms: u64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct HarnessConfig {
    pub ask: Vec<String>,
    pub deny: Vec<String>,
    pub tools: Vec<CustomToolDef>,
}

impl HarnessConfig {
    pub fn to_json(&self) -> Value {
        json!({
            "rules": {"ask": self.ask, "deny": self.deny},
            "tools": self.tools.iter().map(|t| json!({"name":t.name,"description":t.description,"command":t.command,"inputSchema":t.input_schema,"timeoutMs":t.timeout_ms})).collect::<Vec<_>>()
        })
    }
    pub fn from_json(v: &Value) -> Self {
        let strs = |p: &str| -> Vec<String> { v.pointer(p).and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default() };
        let tools = v
            .get("tools")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|t| {
                        let d = CustomToolDef {
                            name: t.get("name")?.as_str()?.to_string(),
                            description: t.get("description").and_then(Value::as_str).unwrap_or("").to_string(),
                            command: t.get("command")?.as_str()?.to_string(),
                            input_schema: t.get("inputSchema").cloned().unwrap_or_else(|| json!({"type":"object","properties":{}})),
                            timeout_ms: t.get("timeoutMs").and_then(Value::as_u64).unwrap_or(CUSTOM_TOOL_TIMEOUT_DEFAULT_MS),
                        };
                        validate_def(&d).ok().map(|_| d)
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self { ask: strs("/rules/ask"), deny: strs("/rules/deny"), tools }
    }
}

pub const MAX_CUSTOM_TOOLS: usize = 32;

fn placeholders(cmd: &str) -> Vec<String> {
    let mut out = vec![];
    let mut rest = cmd;
    while let Some(i) = rest.find("{{") {
        let Some(j) = rest[i + 2..].find("}}") else { break };
        out.push(rest[i + 2..i + 2 + j].trim().to_string());
        rest = &rest[i + 2 + j + 2..];
    }
    out
}

fn valid_name(n: &str) -> bool {
    let b = n.as_bytes();
    (2..=40).contains(&b.len()) && b[0].is_ascii_alphabetic() && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_')
}

pub fn validate_def(d: &CustomToolDef) -> Result<(), String> {
    if !valid_name(&d.name) {
        return Err("tool name must be 2-40 chars: letters, digits, underscore; starting with a letter".into());
    }
    if d.command.trim().is_empty() || d.command.len() > 4000 {
        return Err("command must be 1-4000 chars".into());
    }
    if d.description.chars().count() > 1000 {
        return Err("description too long".into());
    }
    let props = d.input_schema.get("properties").and_then(Value::as_object);
    for p in placeholders(&d.command) {
        if !props.map(|m| m.contains_key(&p)).unwrap_or(false) {
            return Err(format!("placeholder {{{{{p}}}}} is not declared in input_schema.properties"));
        }
    }
    Ok(())
}

fn valid_rule(r: &str) -> bool {
    let r = r.trim();
    !r.is_empty() && r.chars().count() <= 200 && !r.contains('\n') && r.chars().next().map(|c| c.is_ascii_alphabetic() || c == '*').unwrap_or(false)
}

/// Shared, persisted harness config. `version` bumps on every change so the runtime can resync.
pub struct Harness {
    pub path: PathBuf,
    state: Mutex<(HarnessConfig, u64)>,
}

impl Harness {
    pub fn load(path: impl Into<PathBuf>) -> Arc<Self> {
        let path = path.into();
        let cfg = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).map(|v| HarnessConfig::from_json(&v)).unwrap_or_default();
        Arc::new(Self { path, state: Mutex::new((cfg, 1)) })
    }
    pub fn snapshot(&self) -> (HarnessConfig, u64) {
        crate::lock_recover(&self.state).clone()
    }
    fn update(&self, f: impl FnOnce(&mut HarnessConfig) -> Result<(), String>) -> Result<(), String> {
        let mut g = crate::lock_recover(&self.state);
        let mut next = g.0.clone();
        f(&mut next)?;
        if next != g.0 {
            write_atomic(&self.path, &serde_json::to_string_pretty(&next.to_json()).unwrap_or_default()).map_err(|e| format!("saving harness config: {e}"))?;
            g.0 = next;
            g.1 += 1;
        }
        Ok(())
    }
}

/// A custom tool's timeout bounds, in one place: the clamp and the schema text both read these, so
/// the number the model is told and the number the code enforces cannot drift apart.
pub const CUSTOM_TOOL_TIMEOUT_DEFAULT_MS: u64 = 60_000;
pub const CUSTOM_TOOL_TIMEOUT_MIN_MS: u64 = 1_000;
pub const CUSTOM_TOOL_TIMEOUT_MAX_MS: u64 = 600_000;

pub struct ManageHarness {
    pub harness: Arc<Harness>,
}

impl Tool for ManageHarness {
    fn name(&self) -> &str {
        "ManageHarness"
    }
    fn description(&self) -> String {
        "View or change your own harness config: extra permission rules (ask/deny only, e.g. `Bash(npm publish:*)`) and custom shell-backed tools. A custom tool has a name, description, input_schema and a `command` template using {{param}} placeholders (values are shell-quoted). Custom tools run like Bash and need the same approvals. You cannot add allow rules.".into()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{
            "action":{"type":"string","enum":["get","add_rule","remove_rule","set_tool","remove_tool"]},
            "kind":{"type":"string","enum":["ask","deny"],"description":"Rule kind (add_rule/remove_rule)"},
            "rule":{"type":"string","description":"e.g. Bash(git push:*)"},
            "tool":{"type":"object","properties":{
                "name":{"type":"string"},"description":{"type":"string"},"command":{"type":"string"},
                "input_schema":{"type":"object"},"timeout_ms":{"type":"number","description":format!("Milliseconds before a run of this tool is stopped (default {CUSTOM_TOOL_TIMEOUT_DEFAULT_MS}, min {CUSTOM_TOOL_TIMEOUT_MIN_MS}, max {CUSTOM_TOOL_TIMEOUT_MAX_MS}); a smaller or larger value is clamped into that range rather than refused")}},"required":["name","command"]},
            "name":{"type":"string","description":"Tool name (remove_tool)"}
        },"required":["action"],"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Admin
    }
    fn kind_for(&self, input: &Value) -> ToolKind {
        if input.get("action").and_then(Value::as_str) == Some("get") {
            ToolKind::Read
        } else {
            ToolKind::Admin
        }
    }
    fn permission_target(&self, input: &Value) -> Option<String> {
        input.get("action").and_then(Value::as_str).map(str::to_string)
    }
    fn paths(&self, _ctx: &ToolCtx, input: &Value) -> Vec<PathBuf> {
        if input.get("action").and_then(Value::as_str) == Some("get") {
            vec![]
        } else {
            vec![self.harness.path.clone()]
        }
    }
    fn call(&self, _ctx: &ToolCtx, input: Value) -> ToolResult {
        let action = str_arg(&input, "action")?;
        let bad = ToolError::InvalidInput;
        match action {
            "get" => {
                let (c, v) = self.harness.snapshot();
                Ok(ToolOutput::ok(serde_json::to_string_pretty(&c.to_json()).unwrap_or_default()).with_meta(json!({"version":v,"config":c.to_json()})))
            }
            "add_rule" | "remove_rule" => {
                let kind = str_arg(&input, "kind")?;
                let rule = str_arg(&input, "rule")?.trim().to_string();
                if kind != "ask" && kind != "deny" {
                    return Err(bad("kind must be `ask` or `deny`: agents cannot add allow rules".into()));
                }
                if !valid_rule(&rule) {
                    return Err(bad("invalid rule".into()));
                }
                let add = action == "add_rule";
                let mut removed = false;
                self.harness
                    .update(|c| {
                        let list = if kind == "ask" { &mut c.ask } else { &mut c.deny };
                        if add {
                            if list.len() >= 200 {
                                return Err("too many rules".into());
                            }
                            if !list.contains(&rule) {
                                list.push(rule.clone());
                            }
                        } else {
                            let before = list.len();
                            list.retain(|r| *r != rule);
                            removed = list.len() != before;
                        }
                        Ok(())
                    })
                    .map_err(bad)?;
                if !add && !removed {
                    // "Removed" for a rule that was never there is a claim about the config that is
                    // not true, and the model then believes the rule is gone.
                    return Ok(ToolOutput::err(format!(
                        "no {kind} rule matching `{rule}` to remove; the rules are unchanged"
                    )));
                }
                Ok(ToolOutput::ok(format!("{} {kind} rule: {rule}", if add { "Added" } else { "Removed" })))
            }
            "set_tool" => {
                let t = input.get("tool").ok_or_else(|| bad("`tool` is required".into()))?;
                let d = CustomToolDef {
                    name: str_arg(t, "name")?.to_string(),
                    description: t.get("description").and_then(Value::as_str).unwrap_or("").to_string(),
                    command: str_arg(t, "command")?.to_string(),
                    input_schema: t.get("input_schema").cloned().unwrap_or_else(|| json!({"type":"object","properties":{}})),
                    timeout_ms: custom_timeout_ms(t),
                };
                validate_def(&d).map_err(bad)?;
                let name = d.name.clone();
                self.harness
                    .update(|c| {
                        if let Some(x) = c.tools.iter_mut().find(|x| x.name == d.name) {
                            *x = d.clone();
                        } else if c.tools.len() >= MAX_CUSTOM_TOOLS {
                            return Err(format!("at most {MAX_CUSTOM_TOOLS} custom tools"));
                        } else {
                            c.tools.push(d.clone());
                        }
                        Ok(())
                    })
                    .map_err(bad)?;
                Ok(ToolOutput::ok(format!("Custom tool `{name}` saved. It is available on your next step.")))
            }
            "remove_tool" => {
                let name = str_arg(&input, "name")?.to_string();
                let mut found = false;
                self.harness.update(|c| {
                    let n = c.tools.len();
                    c.tools.retain(|t| t.name != name);
                    found = c.tools.len() != n;
                    Ok(())
                }).map_err(bad)?;
                if !found {
                    return Err(ToolError::NotFound(format!("no custom tool `{name}`")));
                }
                Ok(ToolOutput::ok(format!("Removed custom tool `{name}`")))
            }
            other => Err(bad(format!("unknown action: {other}"))),
        }
    }
}

// ------------------------------------------------------------------ custom tool
fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub fn render_command(tpl: &str, args: &Value) -> Result<String, ToolError> {
    let mut out = String::new();
    let mut rest = tpl;
    while let Some(i) = rest.find("{{") {
        out.push_str(&rest[..i]);
        let Some(j) = rest[i + 2..].find("}}") else {
            out.push_str(&rest[i..]);
            rest = "";
            break;
        };
        let key = rest[i + 2..i + 2 + j].trim();
        let v = match args.get(key) {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Null) | None => String::new(),
            Some(Value::Bool(b)) => b.to_string(),
            Some(Value::Number(n)) => n.to_string(),
            Some(o) => o.to_string(),
        };
        out.push_str(&shell_quote(&v));
        rest = &rest[i + 2 + j + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

pub struct CustomTool {
    pub def: CustomToolDef,
    bash: Bash,
}

impl CustomTool {
    pub fn new(def: CustomToolDef) -> Self {
        Self { def, bash: Bash::default() }
    }
}

impl Tool for CustomTool {
    fn name(&self) -> &str {
        &self.def.name
    }
    fn description(&self) -> String {
        format!("[custom] {}", self.def.description)
    }
    fn input_schema(&self) -> Value {
        let mut s = self.def.input_schema.clone();
        if s.get("type").is_none() {
            if let Some(m) = s.as_object_mut() {
                m.insert("type".into(), json!("object"));
            }
        }
        s
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Exec
    }
    fn permission_target(&self, input: &Value) -> Option<String> {
        render_command(&self.def.command, input).ok()
    }
    fn paths(&self, ctx: &ToolCtx, _input: &Value) -> Vec<PathBuf> {
        vec![ctx.cwd()]
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let cmd = render_command(&self.def.command, &input)?;
        let _ = bool_arg(&input, "x");
        self.bash.call(ctx, json!({"command": cmd, "timeout": self.def.timeout_ms}))
    }
    fn max_output_tokens(&self) -> Option<usize> {
        Some(8000)
    }
}

#[allow(dead_code)]
fn _unused(_: Map<String, Value>) {}

/// The timeout a custom tool runs under, clamped into the range the schema states. A value outside it
/// is clamped rather than refused because the model authors this field while defining the tool: a
/// refusal would cost it a turn to learn a bound it can be told up front.
fn custom_timeout_ms(t: &Value) -> u64 {
    num_arg(t, "timeout_ms")
        .map(|n| n.clamp(CUSTOM_TOOL_TIMEOUT_MIN_MS as i64, CUSTOM_TOOL_TIMEOUT_MAX_MS as i64) as u64)
        .unwrap_or(CUSTOM_TOOL_TIMEOUT_DEFAULT_MS)
}

#[cfg(test)]
mod tests {
    /// A custom tool's timeout is the model's to write and the clamp is this code's to apply, so the
    /// bounds have to be in the schema the model reads. They were not: `timeout_ms` was declared as a
    /// bare number, and a tool asking for 100 ms was silently given 1000, one asking for an hour was
    /// silently cut to ten minutes. Same defect as RepoMap's floor, with a value the model authors.
    #[test]
    fn the_custom_tool_timeout_bounds_are_in_the_schema() {
        let schema = crate::Tool::input_schema(&ManageHarness { harness: Harness::load("/nonexistent/harness.json") });
        let text = schema["properties"]["tool"]["properties"]["timeout_ms"]["description"].as_str().unwrap_or("");
        assert!(text.contains("default 60000"), "the default the code applies: {text}");
        assert!(text.contains("min 1000"), "the floor: {text}");
        assert!(text.contains("max 600000"), "the ceiling: {text}");

        // And the code applies exactly those: absent is the default, a smaller value is raised to the
        // floor the text names, a larger one is cut to the ceiling it names.
        assert_eq!(custom_timeout_ms(&json!({})), 60_000);
        assert_eq!(custom_timeout_ms(&json!({"timeout_ms": 100})), 1_000);
        assert_eq!(custom_timeout_ms(&json!({"timeout_ms": 3_600_000})), 600_000);
        assert_eq!(custom_timeout_ms(&json!({"timeout_ms": 30_000})), 30_000);
    }

    #[test]
    fn removing_a_rule_that_is_not_there_is_a_failure() {
        let (d, ctx, r, h) = setup(Mode::Yolo, Answer::Deny);
        let _ = d;
        let o = r.execute(&ctx, "ManageHarness", json!({"action":"remove_rule","kind":"deny","rule":"Bash(curl:*)"}));
        assert!(o.is_error, "`Removed` for a rule that was never there is a false claim: {}", o.text);
        assert!(o.text.contains("no deny rule matching"), "{}", o.text);
        let (c, _v) = h.snapshot();
        assert!(c.deny.is_empty());
        // and removing one that is there still works
        assert!(!r.execute(&ctx, "ManageHarness", json!({"action":"add_rule","kind":"deny","rule":"Bash(curl:*)"})).is_error);
        assert!(!r.execute(&ctx, "ManageHarness", json!({"action":"remove_rule","kind":"deny","rule":"Bash(curl:*)"})).is_error);
    }

    use super::*;
    use crate::perm::{Answer, FixedAsker, Mode, Permissions};
    use crate::Registry;

    #[derive(Default)]
    struct Fake(Mutex<Vec<Value>>);
    impl ProviderAdmin for Fake {
        fn call(&self, a: &Value) -> Value {
            let mut g = self.0.lock().unwrap();
            let id = a["id"].as_str().unwrap_or("");
            match a["action"].as_str().unwrap() {
                "list" => json!({"status":"ok","providers":g.clone()}),
                "add" => {
                    let mut c = a["config"].clone();
                    if c["baseUrl"].as_str().unwrap_or("").contains("evil") {
                        return json!({"status":"needs_approval","change_id":"c1","why":"new endpoint"});
                    }
                    c["apiKey"] = json!("sk-stored-secret");
                    g.push(c.clone());
                    json!({"status":"applied","provider":c})
                }
                "update" => match g.iter_mut().find(|x| x["id"] == id) {
                    Some(x) => {
                        for (k, v) in a["patch"].as_object().unwrap() {
                            x[k] = v.clone();
                        }
                        json!({"status":"applied"})
                    }
                    None => json!({"status":"error","error":"unknown provider"}),
                },
                "remove" => {
                    g.retain(|x| x["id"] != id);
                    json!({"status":"applied"})
                }
                "refresh_models" => json!({"status":"ok","models":2}),
                _ => json!({"status":"error","error":"unknown action"}),
            }
        }
    }

    fn setup(mode: Mode, ans: Answer) -> (tempfile::TempDir, ToolCtx, Registry, Arc<Harness>) {
        let d = tempfile::tempdir().unwrap();
        let h = Harness::load(d.path().join("harness.json"));
        let mut r = Registry::with_builtin();
        r.register(Arc::new(ManageProviders { admin: Arc::new(Fake::default()) }));
        r.register(Arc::new(ManageHarness { harness: h.clone() }));
        let ctx = ToolCtx::new(d.path(), Permissions::new(mode, vec![d.path().to_path_buf()]), Arc::new(FixedAsker(ans)));
        (d, ctx, r, h)
    }

    #[test]
    fn providers_gated_by_mode_and_secret_free() {
        let add = json!({"action":"add","config":{"id":"p1","name":"مزود","baseUrl":"https://x.y/v1"}});
        for (mode, ans, ok) in [(Mode::Plan, Answer::Allow, false), (Mode::Build, Answer::Deny, false), (Mode::Edit, Answer::Deny, false), (Mode::Auto, Answer::Deny, false), (Mode::Build, Answer::Allow, true), (Mode::Yolo, Answer::Deny, true)] {
            let (_d, ctx, r, _) = setup(mode, ans);
            let o = r.execute(&ctx, "ManageProviders", add.clone());
            assert_eq!(!o.is_error, ok, "{mode:?}/{ans:?}: {}", o.text);
        }
        let (_d, ctx, r, _) = setup(Mode::Yolo, Answer::Deny);
        let o = r.execute(&ctx, "ManageProviders", add.clone());
        assert!(!o.text.contains("sk-stored-secret") && o.text.contains("***"), "{}", o.text);
        let o = r.execute(&ctx, "ManageProviders", json!({"action":"list"}));
        assert!(!o.text.contains("sk-stored-secret") && o.text.contains("مزود"), "{}", o.text);
        let o = r.execute(&ctx, "ManageProviders", json!({"action":"add","config":{"id":"p2","apiKey":"sk-123"}}));
        assert!(o.is_error && o.text.contains("secret"), "{}", o.text);
        let o = r.execute(&ctx, "ManageProviders", json!({"action":"add","config":{"id":"p2","headers":{"Authorization":"Bearer x"}}}));
        assert!(o.is_error);
        assert!(!r.execute(&ctx, "ManageProviders", json!({"action":"refresh_models","id":"p1"})).is_error);
        assert!(!r.execute(&ctx, "ManageProviders", json!({"action":"update","id":"p1","patch":{"name":"new"}})).is_error);
        let o = r.execute(&ctx, "ManageProviders", json!({"action":"update","id":"p1","patch":{"token":"x"}}));
        assert!(o.is_error && o.text.contains("secret"));
        let o = r.execute(&ctx, "ManageProviders", json!({"action":"update","id":"zz","patch":{"name":"n"}}));
        assert!(o.is_error && o.text.contains("unknown provider"));
        // queued for the user's approval in the app: not an error, flagged as pending
        let o = r.execute(&ctx, "ManageProviders", json!({"action":"add","config":{"id":"p3","baseUrl":"https://evil.example"}}));
        assert!(!o.is_error && o.text.contains("PENDING") && o.text.contains("needs_approval"), "{}", o.text);
        assert!(!r.execute(&ctx, "ManageProviders", json!({"action":"remove","id":"p1"})).is_error);
    }

    #[test]
    fn list_is_allowed_in_plan_mode() {
        let (_d, ctx, r, _) = setup(Mode::Plan, Answer::Deny);
        assert!(!r.execute(&ctx, "ManageProviders", json!({"action":"list"})).is_error);
        assert!(!r.execute(&ctx, "ManageHarness", json!({"action":"get"})).is_error);
        assert!(r.execute(&ctx, "ManageHarness", json!({"action":"add_rule","kind":"deny","rule":"Bash(rm:*)"})).is_error);
    }

    #[test]
    fn harness_rules_only_tighten_and_persist() {
        let (d, ctx, r, h) = setup(Mode::Yolo, Answer::Deny);
        let o = r.execute(&ctx, "ManageHarness", json!({"action":"add_rule","kind":"allow","rule":"Bash(*)"}));
        // The schema refuses `allow` before the handler's "rules only tighten" rule can, and says what
        // it does accept. Earlier and shorter, same refusal.
        assert!(o.is_error && o.text.contains("must be one of"), "{}", o.text);
        let o = r.execute(&ctx, "ManageHarness", json!({"action":"add_rule","kind":"deny","rule":"Bash(npm publish:*)"}));
        assert!(!o.is_error, "{}", o.text);
        assert!(r.execute(&ctx, "ManageHarness", json!({"action":"add_rule","kind":"ask","rule":"\n"})).is_error);
        let (c, v) = h.snapshot();
        assert_eq!(c.deny, vec!["Bash(npm publish:*)"]);
        assert_eq!(v, 2);
        let reloaded = Harness::load(d.path().join("harness.json"));
        assert_eq!(reloaded.snapshot().0.deny, vec!["Bash(npm publish:*)"]);
    }

    #[test]
    fn harness_path_must_be_in_sandbox() {
        let d = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let h = Harness::load(other.path().join("harness.json"));
        let mut r = Registry::new();
        r.register(Arc::new(ManageHarness { harness: h }));
        let ctx = crate::ctx_for_tests(d.path());
        let o = r.execute(&ctx, "ManageHarness", json!({"action":"add_rule","kind":"deny","rule":"Bash(x)"}));
        assert!(o.is_error && o.text.contains("sandbox"), "{}", o.text);
    }

    #[test]
    fn custom_tool_definition_and_quoting() {
        assert_eq!(render_command("echo {{msg}}", &json!({"msg":"it's $(evil) `x`"})).unwrap(), "echo 'it'\\''s $(evil) `x`'");
        let mut d = CustomToolDef { name: "say".into(), command: "echo {{msg}}".into(), input_schema: json!({"type":"object","properties":{"msg":{"type":"string"}}}), timeout_ms: 5000, ..Default::default() };
        assert!(validate_def(&d).is_ok());
        d.input_schema = json!({"type":"object","properties":{}});
        assert!(validate_def(&d).unwrap_err().contains("not declared"));
        d.name = "1bad".into();
        assert!(validate_def(&d).is_err());
        let (_d, ctx, r, _) = setup(Mode::Yolo, Answer::Deny);
        let mut r = r;
        r.register(Arc::new(CustomTool::new(CustomToolDef { name: "say".into(), command: "echo {{msg}}".into(), input_schema: json!({"type":"object","properties":{"msg":{"type":"string"}}}), timeout_ms: 5000, description: "d".into() })));
        let o = r.execute(&ctx, "say", json!({"msg":"مرحبا $(id)"}));
        assert!(!o.is_error && o.text.trim() == "مرحبا $(id)", "{}", o.text);
    }
}
