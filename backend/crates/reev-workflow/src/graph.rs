//! Graph-JSON script front end: a workflow written as JSON (no JS runtime) that drives the
//! [`Engine`](crate::engine::Engine) through the same calls a TypeScript script would make
//! (`phase`, `createActor`, `ask`, world reads, `report`, `complete`).
//!
//! ```json
//! {"version": 1, "name": "review",
//!  "steps": [
//!    {"phase": "Gather"},
//!    {"actor": "rev", "name": "reviewer", "persona": "You review code."},
//!    {"foreach": {"in": "{{args.files}}", "as": "f", "parallel": true, "do": [
//!        {"ask": {"id": "r1", "actor": "rev", "instructions": "Review {{f}}", "as": "note",
//!                 "schema": {"type": "object", "required": ["ok"]}}},
//!        {"report": {"id": "rep", "item": {"file": "{{f}}", "note": "{{note}}"}}}]}},
//!    {"read": {"id": "w1", "op": "read", "args": ["README.md"], "as": "readme"}}],
//!  "result": {"done": true}}
//! ```
//!
//! Step kinds: `phase`, `actor` (id + optional name/persona), `ask` (id, actor, instructions,
//! optional schema making it typed, `as`, `onError: "bind"`), `read` (id, op, args, `as`), `report`
//! (id, item), `log`, `parallel` (steps run as concurrent branches, all awaited), `foreach`
//! (in, as, do, parallel). Strings that are exactly `"{{path}}"` evaluate to the referenced JSON
//! value; embedded `{{path}}` interpolate (strings raw, other values as compact JSON). Paths
//! start at a variable or `args` and use `.key` / `.index`.
//!
//! Every `id` is a static call site, like the TS front end: loops and parallel branches produce
//! several ordinals of one site, which is what replay counts. Ids must be unique across the
//! program. Determinism for replay: branches are created and run in source order, and a thread's
//! tickets are issued in program order.

use crate::engine::{Engine, Ticket, WorldOutcome};
use crate::errors::{ErrorCode, WorkflowError};
use crate::hash::{canonical_json, fnv1a};
use crate::service::{Analysis, Diagnostic, ScriptFrontEnd};
use crate::types::{AskSpec, InstanceRef};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

#[derive(Debug, Clone)]
pub enum Step {
    Phase(String),
    Actor { id: String, name: Option<String>, persona: Option<Value> },
    Ask { id: String, actor: String, instructions: Value, schema: Option<Value>, bind: Option<String>, tolerate: bool },
    Read { id: String, op: String, args: Vec<Value>, bind: Option<String>, tolerate: bool },
    Report { id: String, item: Value },
    Log(Value),
    Parallel(Vec<Step>),
    Foreach { items: Value, var: String, body: Vec<Step>, parallel: bool },
}

#[derive(Debug, Clone)]
pub struct GraphProgram {
    pub name: Option<String>,
    pub steps: Vec<Step>,
    pub result: Option<Value>,
    canonical: String,
}

fn diag(path: &str, message: impl Into<String>) -> Diagnostic {
    Diagnostic { line: 1, column: 1, message: format!("{path}: {}", message.into()) }
}

fn s_field(o: &Map<String, Value>, k: &str) -> Option<String> {
    o.get(k).and_then(Value::as_str).map(str::to_string)
}

impl GraphProgram {
    pub fn parse(text: &str) -> Result<GraphProgram, Vec<Diagnostic>> {
        let v: Value = serde_json::from_str(text).map_err(|e| vec![Diagnostic { line: e.line() as u32, column: e.column() as u32, message: format!("invalid JSON: {e}") }])?;
        Self::from_value(&v)
    }

    pub fn from_value(v: &Value) -> Result<GraphProgram, Vec<Diagnostic>> {
        let mut d = vec![];
        let Some(o) = v.as_object() else { return Err(vec![diag("$", "a graph script must be a JSON object")]) };
        if o.get("version") != Some(&json!(1)) {
            d.push(diag("$.version", "must be 1"));
        }
        let mut ids = HashSet::new();
        let mut actors = HashSet::new();
        let steps = match o.get("steps").and_then(Value::as_array) {
            Some(a) => parse_steps(a, "$.steps", &mut ids, &mut actors, &mut d),
            None => {
                d.push(diag("$.steps", "must be an array"));
                vec![]
            }
        };
        if !d.is_empty() {
            return Err(d);
        }
        Ok(GraphProgram { name: s_field(o, "name"), steps, result: o.get("result").cloned(), canonical: canonical_json(v) })
    }

    pub fn script_hash(&self) -> String {
        fnv1a(&self.canonical)
    }

    /// Ask specs by site id (the engine's `askSpecs`).
    pub fn ask_specs(&self) -> HashMap<String, AskSpec> {
        let mut m = HashMap::new();
        fn walk(steps: &[Step], m: &mut HashMap<String, AskSpec>) {
            for s in steps {
                match s {
                    Step::Ask { id, schema, .. } => {
                        m.insert(id.clone(), AskSpec { typed: schema.is_some(), schema: schema.clone() });
                    }
                    Step::Parallel(b) => walk(b, m),
                    Step::Foreach { body, .. } => walk(body, m),
                    _ => {}
                }
            }
        }
        walk(&self.steps, &mut m);
        m
    }
}

fn parse_steps(a: &[Value], path: &str, ids: &mut HashSet<String>, actors: &mut HashSet<String>, d: &mut Vec<Diagnostic>) -> Vec<Step> {
    let mut out = vec![];
    for (i, sv) in a.iter().enumerate() {
        let p = format!("{path}[{i}]");
        let Some(so) = sv.as_object() else {
            d.push(diag(&p, "a step must be an object"));
            continue;
        };
        if so.len() != 1 {
            d.push(diag(&p, "a step has exactly one key (its kind)"));
            continue;
        }
        let (kind, body) = so.iter().next().unwrap();
        let mut take_id = |o: &Map<String, Value>, d: &mut Vec<Diagnostic>| -> String {
            match o.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                Some(id) => {
                    if !ids.insert(id.to_string()) {
                        d.push(diag(&format!("{p}.{kind}.id"), format!("site id \"{id}\" is used twice")));
                    }
                    id.to_string()
                }
                None => {
                    d.push(diag(&format!("{p}.{kind}.id"), "a non-empty string id is required"));
                    String::new()
                }
            }
        };
        match kind.as_str() {
            "phase" => match body.as_str() {
                Some(n) => out.push(Step::Phase(n.to_string())),
                None => d.push(diag(&p, "phase takes a string")),
            },
            "log" => out.push(Step::Log(body.clone())),
            "actor" => {
                // shorthand: {"actor": "id"} or {"actor": {id, name, persona}}
                let (id, name, persona) = match body {
                    Value::String(s) => {
                        if !ids.insert(s.clone()) {
                            d.push(diag(&p, format!("site id \"{s}\" is used twice")));
                        }
                        (s.clone(), None, None)
                    }
                    Value::Object(o) => (take_id(o, d), s_field(o, "name"), o.get("persona").cloned()),
                    _ => {
                        d.push(diag(&p, "actor takes an id or an object"));
                        continue;
                    }
                };
                actors.insert(id.clone());
                out.push(Step::Actor { id, name, persona });
            }
            "ask" => {
                let Some(o) = body.as_object() else {
                    d.push(diag(&p, "ask takes an object"));
                    continue;
                };
                let id = take_id(o, d);
                let actor = s_field(o, "actor").unwrap_or_default();
                if !actors.contains(&actor) {
                    d.push(diag(&format!("{p}.ask.actor"), format!("actor \"{actor}\" is not declared before this step")));
                }
                if o.get("instructions").is_none() {
                    d.push(diag(&format!("{p}.ask.instructions"), "required"));
                }
                out.push(Step::Ask {
                    id,
                    actor,
                    instructions: o.get("instructions").cloned().unwrap_or(Value::Null),
                    schema: o.get("schema").cloned(),
                    bind: s_field(o, "as"),
                    tolerate: o.get("onError") == Some(&json!("bind")),
                });
            }
            "read" => {
                let Some(o) = body.as_object() else {
                    d.push(diag(&p, "read takes an object"));
                    continue;
                };
                let id = take_id(o, d);
                let op = s_field(o, "op").unwrap_or_default();
                if op.is_empty() {
                    d.push(diag(&format!("{p}.read.op"), "required"));
                }
                out.push(Step::Read {
                    id,
                    op,
                    args: o.get("args").and_then(Value::as_array).cloned().unwrap_or_default(),
                    bind: s_field(o, "as"),
                    tolerate: o.get("onError") == Some(&json!("bind")),
                });
            }
            "report" => {
                let Some(o) = body.as_object() else {
                    d.push(diag(&p, "report takes an object"));
                    continue;
                };
                let id = take_id(o, d);
                out.push(Step::Report { id, item: o.get("item").cloned().unwrap_or(Value::Null) });
            }
            "parallel" => match body.as_array() {
                Some(b) => out.push(Step::Parallel(parse_steps(b, &format!("{p}.parallel"), ids, actors, d))),
                None => d.push(diag(&p, "parallel takes an array of steps")),
            },
            "foreach" => {
                let Some(o) = body.as_object() else {
                    d.push(diag(&p, "foreach takes an object"));
                    continue;
                };
                let var = s_field(o, "as").unwrap_or_default();
                if var.is_empty() {
                    d.push(diag(&format!("{p}.foreach.as"), "required"));
                }
                let b = o.get("do").and_then(Value::as_array);
                if b.is_none() {
                    d.push(diag(&format!("{p}.foreach.do"), "must be an array of steps"));
                }
                out.push(Step::Foreach {
                    items: o.get("in").cloned().unwrap_or(Value::Null),
                    var,
                    body: parse_steps(b.map(Vec::as_slice).unwrap_or(&[]), &format!("{p}.foreach.do"), ids, actors, d),
                    parallel: o.get("parallel") == Some(&json!(true)),
                });
            }
            other => d.push(diag(&p, format!("unknown step kind \"{other}\""))),
        }
    }
    out
}

/// `ScriptFrontEnd` for graph scripts.
pub struct GraphFrontEnd;
impl ScriptFrontEnd for GraphFrontEnd {
    fn analyze(&self, script: &str, _b: Option<&Value>) -> Analysis {
        match GraphProgram::parse(script) {
            Ok(p) => Analysis { ok: true, diagnostics: vec![], script_hash: p.script_hash(), warnings: vec![], fanout_names: vec![], unbound_models: vec![], model_bindings: None },
            Err(d) => Analysis { ok: false, diagnostics: d, ..Default::default() },
        }
    }
}

// ------------------------------------------------------------------------------ evaluation

fn lookup(scope: &HashMap<String, Value>, path: &str) -> Result<Value, String> {
    let mut parts = path.trim().split('.');
    let head = parts.next().unwrap_or("");
    let mut cur = scope.get(head).ok_or_else(|| format!("{head} is not defined"))?;
    for p in parts {
        cur = match cur {
            Value::Object(o) => o.get(p),
            Value::Array(a) => p.parse::<usize>().ok().and_then(|i| a.get(i)),
            _ => None,
        }
        .ok_or_else(|| format!("{path} is not defined"))?;
    }
    Ok(cur.clone())
}

fn interpolate(s: &str, scope: &HashMap<String, Value>) -> Result<Value, String> {
    let t = s.trim();
    if t.starts_with("{{") && t.ends_with("}}") && !t[2..t.len() - 2].contains("{{") && !t[2..t.len() - 2].contains("}}") && s.trim() == s {
        return lookup(scope, &t[2..t.len() - 2]);
    }
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("{{") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        let Some(j) = after.find("}}") else {
            out.push_str(&rest[i..]);
            rest = "";
            break;
        };
        match lookup(scope, &after[..j])? {
            Value::String(x) => out.push_str(&x),
            other => out.push_str(&serde_json::to_string(&other).unwrap_or_default()),
        }
        rest = &after[j + 2..];
    }
    out.push_str(rest);
    Ok(Value::String(out))
}

pub fn eval(v: &Value, scope: &HashMap<String, Value>) -> Result<Value, String> {
    match v {
        Value::String(s) => interpolate(s, scope),
        Value::Array(a) => a.iter().map(|x| eval(x, scope)).collect::<Result<Vec<_>, _>>().map(Value::Array),
        Value::Object(o) => {
            let mut m = Map::new();
            for (k, x) in o {
                m.insert(k.clone(), eval(x, scope)?);
            }
            Ok(Value::Object(m))
        }
        other => Ok(other.clone()),
    }
}

// ------------------------------------------------------------------------------ interpreter

enum Frame {
    Seq(Rc<Vec<Step>>, usize),
    Each { items: Vec<Value>, i: usize, var: String, body: Rc<Vec<Step>> },
}

enum Wait {
    None,
    Ticket { ticket: Ticket, bind: Option<String>, tolerate: bool },
    Join(usize),
}

struct Thread {
    frames: Vec<Frame>,
    wait: Wait,
    scope: HashMap<String, Value>,
    parent: Option<usize>,
    done: bool,
}

/// Runs a [`GraphProgram`] against an engine. Call [`Interpreter::pump`] after every batch of
/// driver callbacks; it advances every runnable thread and returns once all are waiting or done.
pub struct Interpreter {
    result_expr: Option<Value>,
    threads: Vec<Thread>,
    actors: HashMap<String, String>, // static actor id -> engine actor handle (per thread scope uses the same map)
    finished: bool,
}

impl Interpreter {
    pub fn new(program: &GraphProgram, args: Option<&Value>) -> Interpreter {
        let mut scope = HashMap::new();
        scope.insert("args".to_string(), args.cloned().unwrap_or_else(|| json!({})));
        Interpreter {
            result_expr: program.result.clone(),
            threads: vec![Thread { frames: vec![Frame::Seq(Rc::new(program.steps.clone()), 0)], wait: Wait::None, scope, parent: None, done: false }],
            actors: HashMap::new(),
            finished: false,
        }
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn pump(&mut self, engine: &mut Engine) {
        if self.finished {
            return;
        }
        loop {
            let mut progressed = false;
            // 1. deliver settled tickets
            for (t, r) in engine.drain_settled() {
                progressed = true;
                self.deliver(engine, t, r);
                if self.finished {
                    return;
                }
            }
            // 2. run runnable threads in creation order
            let mut i = 0;
            while i < self.threads.len() {
                if !self.threads[i].done && matches!(self.threads[i].wait, Wait::None) {
                    progressed = true;
                    self.run_thread(engine, i);
                    if self.finished {
                        return;
                    }
                }
                i += 1;
            }
            // 3. the replay gate releases at the slice end
            if !progressed {
                engine.end_slice();
                let any = engine.drain_settled_peek();
                if !any {
                    return;
                }
            }
        }
    }

    fn fail(&mut self, engine: &mut Engine, e: WorkflowError) {
        engine.fail(e);
        self.finished = true;
    }

    fn script_error(&mut self, engine: &mut Engine, msg: String) {
        self.fail(engine, WorkflowError::new(ErrorCode::DriverError, format!("Script error: {msg}")));
    }

    fn deliver(&mut self, engine: &mut Engine, t: Ticket, r: Result<Value, WorkflowError>) {
        let Some(idx) = self.threads.iter().position(|th| matches!(&th.wait, Wait::Ticket { ticket, .. } if *ticket == t)) else { return };
        let Wait::Ticket { bind, tolerate, .. } = std::mem::replace(&mut self.threads[idx].wait, Wait::None) else { return };
        match r {
            Ok(v) => {
                if let Some(b) = bind {
                    self.threads[idx].scope.insert(b, v);
                }
            }
            Err(e) => {
                if tolerate {
                    if let Some(b) = bind {
                        self.threads[idx].scope.insert(b, json!({"error": e.to_json()}));
                    }
                } else {
                    self.fail(engine, e);
                }
            }
        }
    }

    fn finish_thread(&mut self, engine: &mut Engine, i: usize) {
        self.threads[i].done = true;
        match self.threads[i].parent {
            Some(p) => {
                if let Wait::Join(n) = &mut self.threads[p].wait {
                    *n -= 1;
                    if *n == 0 {
                        self.threads[p].wait = Wait::None;
                    }
                }
            }
            None => {
                let scope = self.threads[i].scope.clone();
                let result = match &self.result_expr {
                    Some(e) => match eval(e, &scope) {
                        Ok(v) => v,
                        Err(m) => return self.script_error(engine, m),
                    },
                    None => Value::Null,
                };
                engine.complete(result);
                self.finished = true;
            }
        }
    }

    fn spawn(&mut self, parent: usize, frames: Vec<Frame>, scope: HashMap<String, Value>) {
        self.threads.push(Thread { frames, wait: Wait::None, scope, parent: Some(parent), done: false });
    }

    fn run_thread(&mut self, engine: &mut Engine, i: usize) {
        loop {
            if self.finished || !matches!(self.threads[i].wait, Wait::None) {
                return;
            }
            // next step
            let step: Step = {
                let th = &mut self.threads[i];
                let Some(top) = th.frames.last_mut() else { return self.finish_thread(engine, i) };
                match top {
                    Frame::Seq(steps, idx) => {
                        if *idx >= steps.len() {
                            th.frames.pop();
                            continue;
                        }
                        let s = steps[*idx].clone();
                        *idx += 1;
                        s
                    }
                    Frame::Each { items, i: n, var, body } => {
                        if *n >= items.len() {
                            th.frames.pop();
                            continue;
                        }
                        let item = items[*n].clone();
                        *n += 1;
                        let (v, b) = (var.clone(), body.clone());
                        th.scope.insert(v, item);
                        th.frames.push(Frame::Seq(b, 0));
                        continue;
                    }
                }
            };
            let scope = self.threads[i].scope.clone();
            match step {
                Step::Phase(n) => engine.enter_phase(&n),
                Step::Log(v) => match eval(&v, &scope) {
                    Ok(Value::String(s)) => engine.log(&s),
                    Ok(o) => engine.log(&serde_json::to_string(&o).unwrap_or_default()),
                    Err(m) => return self.script_error(engine, m),
                },
                Step::Actor { id, name, persona } => match engine.create_actor(&id, name.as_deref(), persona.as_ref()) {
                    Ok(handle) => {
                        // Each ordinal of a static actor site gets its own handle; `{{actor}}`
                        // references use the latest one created on this site.
                        self.actors.insert(id, handle);
                    }
                    Err(_) => {
                        self.finished = true;
                        return;
                    }
                },
                Step::Ask { id, actor, instructions, bind, tolerate, .. } => {
                    let text = match eval(&instructions, &scope) {
                        Ok(Value::String(s)) => s,
                        Ok(o) => serde_json::to_string(&o).unwrap_or_default(),
                        Err(m) => return self.script_error(engine, m),
                    };
                    let Some(handle) = self.actors.get(&actor).cloned() else { return self.script_error(engine, format!("actor {actor} was never created")) };
                    let t = engine.ask(&id, &handle, &text);
                    self.threads[i].wait = Wait::Ticket { ticket: t, bind, tolerate };
                }
                Step::Read { id, op, args, bind, tolerate } => {
                    let args = match args.iter().map(|a| eval(a, &scope)).collect::<Result<Vec<_>, _>>() {
                        Ok(a) => a,
                        Err(m) => return self.script_error(engine, m),
                    };
                    let t = engine.world_read(&id, &op, args);
                    self.threads[i].wait = Wait::Ticket { ticket: t, bind, tolerate };
                }
                Step::Report { id, item } => match eval(&item, &scope) {
                    Ok(v) => engine.report(&id, &v, None),
                    Err(m) => return self.script_error(engine, m),
                },
                Step::Parallel(branches) => {
                    // each top-level step of the block is its own branch
                    let n = branches.len();
                    for b in branches {
                        self.spawn(i, vec![Frame::Seq(Rc::new(vec![b]), 0)], scope.clone());
                    }
                    if n > 0 {
                        self.threads[i].wait = Wait::Join(n);
                    }
                }
                Step::Foreach { items, var, body, parallel } => {
                    let list = match eval(&items, &scope) {
                        Ok(Value::Array(a)) => a,
                        Ok(_) => return self.script_error(engine, "foreach `in` is not an array".into()),
                        Err(m) => return self.script_error(engine, m),
                    };
                    let body = Rc::new(body);
                    if parallel {
                        let n = list.len();
                        for item in list {
                            let mut sc = scope.clone();
                            sc.insert(var.clone(), item);
                            self.spawn(i, vec![Frame::Seq(body.clone(), 0)], sc);
                        }
                        if n > 0 {
                            self.threads[i].wait = Wait::Join(n);
                        }
                    } else {
                        self.threads[i].frames.push(Frame::Each { items: list, i: 0, var, body });
                    }
                }
            }
        }
    }
}

/// Convenience used by tests and hosts: feed a world-read result for an instance.
pub fn world_ok(engine: &mut Engine, instance: &InstanceRef, v: Value) {
    engine.world_read_done(instance, WorldOutcome::Ok(v));
}
