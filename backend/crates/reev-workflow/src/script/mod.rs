//! QuickJS phase 2: the TypeScript script front end.
//!
//! - [`strip`]: hand-written TS type-stripper + interface-schema synthesis (no TS checker).
//! - [`TsFrontEnd`]: `ScriptFrontEnd` over scripts: analyze = strip + diagnostics + hash.
//! - `qjs` (cargo feature `quickjs`): the embedded-QuickJS driver that runs the stripped script
//!   against a recording facade (strict sandbox: no std/os modules, memory + stack + step limits).
//!
//! The stripper's supported subset and its limits are documented on [`strip`].

pub mod graphs;
pub mod display;
pub mod strip;

#[cfg(feature = "quickjs")]
pub mod driver;
#[cfg(feature = "quickjs")]
pub mod qjs;

use crate::hash::fnv1a;
use crate::service::{Analysis, Diagnostic, ScriptFrontEnd};
use std::collections::{HashMap, HashSet};

/// `ScriptFrontEnd` for TypeScript facade scripts (QuickJS phase 2).
pub struct TsFrontEnd;

impl TsFrontEnd {
    /// Strip + synthesize: runnable JS, diagnostics, and the script hash.
    pub fn compile(script: &str) -> (Option<String>, Vec<Diagnostic>, String) {
        let (js, diags, hash, _bodies) = Self::compile_with_holes(script);
        (js, diags, hash)
    }

    /// Like [`compile`](Self::compile), plus `holeBodies`: site id -> printed, type-erased body
    /// arrow of each `hole(...)` call that carries one (the text a fill delivers as `code`).
    pub fn compile_with_holes(script: &str) -> (Option<String>, Vec<Diagnostic>, String, Vec<(String, String)>) {
        let tokens = match strip::lex(script) {
            Ok(t) => t,
            Err(d) => return (None, vec![d], String::new(), vec![]),
        };
        let (interfaces, mut diags) = strip::parse_interfaces(&tokens);
        // duplicate interface names: the checker would flag them; the analyzer must too
        let mut seen = HashSet::new();
        for it in &interfaces {
            if !seen.insert(it.name.clone()) {
                diags.push(Diagnostic { line: it.line, column: it.col, message: format!("duplicate interface '{}'", it.name) });
            }
        }
        // schemas for every interface; rejections become diagnostics at the interface site
        let mut schemas: HashMap<String, serde_json::Value> = HashMap::new();
        for it in &interfaces {
            match strip::interface_schema(&it.name, &interfaces) {
                Ok(s) => {
                    schemas.insert(it.name.clone(), s);
                }
                Err(e) => diags.push(Diagnostic { line: it.line, column: it.col, message: format!("unsupported ask result type: {e}") }),
            }
        }
        // duplicate agent("name") literals: a literal duplicate is a compile error in the reference
        diags.extend(duplicate_agent_names(&tokens));
        match strip::strip(script, &schemas) {
            Ok(r) => {
                diags.extend(r.diagnostics);
                let hash = fnv1a(&r.js);
                (Some(r.js), diags, hash, r.hole_bodies)
            }
            Err(d) => (None, d, String::new(), vec![]),
        }
    }
}

impl TsFrontEnd {
    /// o121: production graph analysis by bounded recording. Runs the stripped script against a
    /// stub world (approve / deny / mixed arms, 3 runs), unions the journals and projects the
    /// reference wire shapes. `stub_decided` on the result tells the display when any branch was
    /// settled by policy rather than evidence.
    #[cfg(feature = "quickjs")]
    pub fn analyze_graphs(script: &str) -> Result<graphs::AnalysisGraphs, crate::errors::WorkflowError> {
        graphs::project::analyze_recorded(script)
    }

    /// o123: the ScriptFrontEnd port form (Some on a successful recording, None otherwise).
    #[cfg(feature = "quickjs")]
    pub fn analyze_graphs_opt(script: &str) -> Option<graphs::AnalysisGraphs> {
        graphs::project::analyze_recorded(script).ok()
    }
}

/// Literal `agent("name")` duplicates (the reference reports them as compile errors).
fn duplicate_agent_names(tokens: &[strip::Token]) -> Vec<Diagnostic> {
    let mut seen: HashMap<String, (u32, u32)> = HashMap::new();
    let mut out = vec![];
    let mut i = 0;
    while i + 3 < tokens.len() {
        let is_call = matches!(&tokens[i].tok, strip::Tok::Ident(id) if id == "agent")
            && matches!(&tokens[i + 1].tok, strip::Tok::Punct(p) if p == "(")
            && matches!(&tokens[i + 2].tok, strip::Tok::Str(_));
        if is_call {
            if let strip::Tok::Str(raw) = &tokens[i + 2].tok {
                let name = raw.trim_matches(|c| c == '"' || c == '\'').to_string();
                if !name.is_empty() {
                    if let Some(_) = seen.get(&name) {
                        out.push(Diagnostic {
                            line: tokens[i].line,
                            column: tokens[i].col,
                            message: format!("duplicate agent name \"{name}\": a literal duplicate is a compile error"),
                        });
                    } else {
                        seen.insert(name, (tokens[i].line, tokens[i].col));
                    }
                }
            }
            i += 3;
        } else {
            i += 1;
        }
    }
    out
}

const EACH_METHODS: [&str; 13] = [
    "map", "flatMap", "forEach", "filter", "some", "every", "find", "findIndex", "findLast",
    "findLastIndex", "reduce", "reduceRight", "sort",
];

pub(crate) fn match_close(bytes: &[u8], open: usize) -> Option<usize> {
    let (mut depth, mut i) = (0i32, open);
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' {
                i += 1;
            } else if b == q {
                quote = None;
            }
        } else {
            match b {
                b'"' | b'\'' | b'`' => quote = Some(b),
                b'(' | b'{' | b'[' => depth += 1,
                b')' | b'}' | b']' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(i);
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    None
}

pub(crate) fn line_col(script: &str, at: usize) -> (u32, u32) {
    let line = script[..at].matches('\n').count() as u32 + 1;
    let start = script[..at].rfind('\n').map(|i| i + 1).unwrap_or(0);
    (line, (at - start) as u32 + 1)
}

/// Byte ranges of fan-out bodies, mirroring the reference's IterationCandidate set: inline
/// callbacks of the each-methods (`xs.map(fn)` and friends) plus `for...of` bodies. Plain
/// `for`/`while` are NOT fan-outs there either. Text heuristic (strings are skipped, comments
/// are not); a miss only drops a diagnostic, matching the reference's under-report stance.
fn fanout_bodies(script: &str) -> Vec<(usize, usize)> {
    let bytes = script.as_bytes();
    let mut out = vec![];
    for m in EACH_METHODS {
        let pat = format!(".{m}(");
        let mut from = 0;
        while let Some(off) = script[from..].find(&pat) {
            let open = from + off + pat.len() - 1;
            if let Some(close) = match_close(bytes, open) {
                out.push((open + 1, close));
            }
            from = open + 1;
        }
    }
    let mut from = 0;
    while let Some(off) = script[from..].find("for") {
        let at = from + off;
        from = at + 3;
        let word_start = at == 0 || !(bytes[at - 1].is_ascii_alphanumeric() || bytes[at - 1] == b'_' || bytes[at - 1] == b'$');
        if !word_start {
            continue;
        }
        let rest = script[at + 3..].trim_start();
        if !rest.starts_with('(') {
            continue;
        }
        let open = script.len() - rest.len();
        let Some(close) = match_close(bytes, open) else { continue };
        if !script[open..close].contains(" of ") {
            continue;
        }
        let after = script[close + 1..].trim_start();
        let body_start = script.len() - after.len();
        if after.starts_with('{') {
            if let Some(e) = match_close(bytes, body_start) {
                out.push((body_start, e));
            }
        } else {
            let e = script[body_start..].find('\n').map(|n| body_start + n).unwrap_or(script.len());
            out.push((body_start, e));
        }
    }
    out
}

/// `agent(` call starts inside the given bodies: (byte offset, static literal name if any).
fn agent_calls_in(script: &str, bodies: &[(usize, usize)]) -> Vec<(usize, Option<String>)> {
    let bytes = script.as_bytes();
    let mut out = vec![];
    let mut from = 0;
    while let Some(off) = script[from..].find("agent(") {
        let at = from + off;
        from = at + 6;
        let ident = at > 0 && (bytes[at - 1].is_ascii_alphanumeric() || matches!(bytes[at - 1], b'_' | b'$' | b'.'));
        if ident || !bodies.iter().any(|&(a, b)| a <= at && at < b) {
            continue;
        }
        let arg = script[at + 6..].trim_start();
        let name = match arg.chars().next() {
            Some(q @ ('"' | '\'' | '`')) => {
                let inner = &arg[1..];
                inner.find(q).map(|e| inner[..e].to_string()).filter(|n| !n.is_empty() && !(q == '`' && n.contains("${")) && !n.contains('\\'))
            }
            _ => None,
        };
        out.push((at, name));
    }
    out
}

/// o129: reference clause 2 (code 9006): a fixed-string `agent("x")` inside a fan-out body
/// creates N actors under one name, so the run fails with DuplicateActorName. Errors: `ok`
/// goes false (submit blocked) but the graph is KEPT, exactly like the reference.
fn fanout_name_errors(script: &str) -> Vec<Diagnostic> {
    let bodies = fanout_bodies(script);
    agent_calls_in(script, &bodies)
        .into_iter()
        .filter_map(|(at, name)| {
            let name = name?;
            let (line, column) = line_col(script, at);
            Some(Diagnostic {
                line,
                column,
                message: format!(
                    "this agent(...) runs once per element of a fan-out but its name \"{name}\" is a fixed string, so every element creates a different actor under the same name — the run fails with DuplicateActorName as soon as the collection holds more than one item. An actor name must be unique within a run: it is the identity key an amended re-run matches its imported cache against. Build a per-element name (`{name}-${{item}}`), or drop the name — anonymous actors are legal (they just never reuse cached work)."
                ),
            })
        })
        .collect()
}

/// o127/o129: a 9099 notice for what the recording still flattens: an agent with a DYNAMIC
/// name (or none) created inside a fan-out callback (the reference accepts those; we record
/// one lane for all elements). Fixed names are 9006 errors above, never double-reported.
fn fanout_warnings(script: &str) -> Vec<Diagnostic> {
    let bodies = fanout_bodies(script);
    agent_calls_in(script, &bodies)
        .into_iter()
        .filter(|(_, n)| n.is_none())
        .map(|(at, _)| {
            let (line, column) = line_col(script, at);
            Diagnostic {
                line,
                column,
                message: "agent created inside a fan-out callback: the fanout region is recorded, but the per-element agents are shown as one lane (code 9099)".to_string(),
            }
        })
        .collect()
}

impl ScriptFrontEnd for TsFrontEnd {
    fn analyze(&self, script: &str, _inherited_bindings: Option<&serde_json::Value>) -> Analysis {
        let (js, diagnostics, script_hash) = Self::compile(script);
        let warnings = fanout_warnings(script);
        let fanout_names = fanout_name_errors(script);
        Analysis { ok: js.is_some() && diagnostics.is_empty() && fanout_names.is_empty(), diagnostics, script_hash, warnings, fanout_names, ..Default::default() }
    }

    #[cfg(feature = "quickjs")]
    fn analyze_graphs(&self, script: &str) -> Option<graphs::AnalysisGraphs> {
        graphs::project::analyze_recorded(script).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn compile_ok(src: &str) -> String {
        let (js, diags, hash) = TsFrontEnd::compile(src);
        assert!(diags.is_empty(), "{diags:?}");
        assert!(js.is_some());
        assert!(!hash.is_empty());
        js.unwrap()
    }

    #[test]
    fn strips_var_param_and_return_annotations() {
        let js = compile_ok(
            "const x: number = 1;\nfunction f(a: string, b?: number): string { return a; }\nlet y: Array<string> = [];\n",
        );
        assert!(js.contains("const x = 1"), "{js}");
        assert!(js.contains("function f(a, b) { return a; }"), "{js}");
        assert!(js.contains("let y = []"), "{js}");
    }

    #[test]
    fn strips_comments_and_casts_and_non_null() {
        let js = compile_ok("// hello\nconst a = foo() as string;\n/* multi\nline */\nconst b = a!;\nlog(a);\n");
        assert!(!js.contains("hello"), "{js}");
        assert!(js.contains("const a = foo()"), "{js}");
        assert!(!js.contains("as string"), "{js}");
        assert!(js.contains("const b = a;"), "{js}");
        assert!(js.contains("line */").not(), "{js}");
    }

    #[test]
    fn interfaces_feed_typed_ask_schemas() {
        let src = "interface Review { ok: boolean; note?: string; score: number }\nconst r = agent(\"rev\");\nconst v = await r.ask<Review>(\"check\");\n";
        let (js, diags, _) = TsFrontEnd::compile(src);
        assert!(diags.is_empty(), "{diags:?}");
        let js = js.unwrap();
        assert!(js.contains("const v = await r.ask({\"$schema\":"), "{js}");
        assert!(js.contains("\"type\":\"object\""), "{js}");
        assert!(js.contains("\"required\":[\"ok\",\"score\"]"), "{js}");
        assert!(js.contains("\"check\""), "{js}");
        assert!(!js.contains("interface"), "{js}");
    }

    #[test]
    fn untyped_and_string_asks_stay_untouched() {
        let js = compile_ok("const r = agent();\nconst a = await r.ask(\"hi\");\nconst b = await r.ask<string>(\"hi\");\n");
        assert!(js.contains("r.ask(\"hi\")"), "{js}");
        assert!(js.contains("r.ask<string>(\"hi\")").not() && js.contains("r.ask(\"hi\")"), "{js}");
    }

    #[test]
    fn unknown_ask_type_is_a_diagnostic() {
        let (_, diags, _) = TsFrontEnd::compile("const r = agent();\nawait r.ask<Missing>(\"x\");\n");
        assert!(diags.iter().any(|d| d.message.contains("unsupported ask result type") && d.message.contains("Missing")), "{diags:?}");
    }

    #[test]
    fn duplicate_interface_and_agent_names_are_diagnostics() {
        let (_, diags, _) = TsFrontEnd::compile("interface A { x: string }\ninterface A { y: string }\nagent(\"d\");\nagent(\"d\");\n");
        assert!(diags.iter().any(|d| d.message.contains("duplicate interface 'A'")), "{diags:?}");
        assert!(diags.iter().any(|d| d.message.contains("duplicate agent name \"d\"")), "{diags:?}");
    }

    #[test]
    fn schema_rejections_use_reference_wordings() {
        let (_, diags, _) = TsFrontEnd::compile("interface Bad { f: bigint }\n");
        assert!(diags.iter().any(|d| d.message.contains("'bigint' is not JSON-serializable")), "{diags:?}");
        let (_, diags, _) = TsFrontEnd::compile("interface Bad { f: Date }\n");
        assert!(diags.iter().any(|d| d.message.contains("'Date' is not JSON-serializable")), "{diags:?}");
        let (_, diags, _) = TsFrontEnd::compile("interface Bad { f: any }\n");
        assert!(diags.iter().any(|d| d.message.contains("type 'any' is not allowed")), "{diags:?}");
    }

    #[test]
    fn nested_arrays_unions_and_refs() {
        let src = "interface Inner { id: string }\ninterface Outer { tags: string[]; in: Inner; mode: \"a\" | \"b\"; count?: number | undefined }\nconst r = agent(\"x\");\nawait r.ask<Outer>(\"go\");\n";
        let js = compile_ok(src);
        assert!(js.contains("\"type\":\"array\""), "{js}");
        assert!(js.contains("\"enum\":[\"a\",\"b\"]"), "{js}");
        assert!(js.contains("\"required\":[\"tags\",\"in\",\"mode\"]"), "{js}");
    }

    #[test]
    fn object_literals_and_ternaries_survive() {
        let js = compile_ok("const o = { note: \"x\", n: 1 };\nconst m = flag ? { a: 1 } : { b: 2 };\nlog(`v=${o.n}`);\n");
        assert!(js.contains("{ note: \"x\", n: 1 }"), "{js}");
        assert!(js.contains("flag ? { a: 1 } : { b: 2 }"), "{js}");
        assert!(js.contains("`v=${o.n}`"), "{js}");
    }

    #[test]
    fn arabic_strings_and_templates_pass_through_byte_identical() {
        let js = compile_ok("const r = agent(\"معلق\");\nawait r.ask(\"راجع الكود\");\nlog(`تم ${1 + 1}`);\n");
        assert!(js.contains("\"معلق\"") && js.contains("\"راجع الكود\"") && js.contains("`تم ${1 + 1}`"), "{js}");
    }

    #[test]
    fn foreach_over_asks_keeps_single_schema() {
        let src = "interface R { ok: boolean }\nconst r = agent(\"a\");\nfor (const f of files) { await r.ask<R>(`check ${f}`); }\n";
        let js = compile_ok(src);
        assert_eq!(js.matches("$schema").count(), 1, "{js}");
    }

    #[test]
    fn analyze_reports_failure_cleanly() {
        let fe = TsFrontEnd;
        let a = fe.analyze("interface A { x: bigint }\nagent(\"d\"); agent(\"d\");", None);
        assert!(!a.ok);
        assert!(a.diagnostics.len() >= 2);
        let a = fe.analyze("const x: number = 1;\nlog(x);", None);
        assert!(a.ok, "{:?}", a.diagnostics);
        assert!(!a.script_hash.is_empty());
    }

    #[test]
    fn stripped_js_is_deterministic_and_hash_stable() {
        let src = "interface A { x: string }\nconst r = agent(\"a\");\nawait r.ask<A>(\"x\");\n";
        let (j1, _, h1) = TsFrontEnd::compile(src);
        let (j2, _, h2) = TsFrontEnd::compile(src);
        assert_eq!(j1, j2);
        assert_eq!(h1, h2);
    }

    trait Not {
        fn not(self) -> bool;
    }
    impl Not for bool {
        fn not(self) -> bool {
            !self
        }
    }

    #[test]
    fn fixed_name_agent_in_fanout_is_9006_dynamic_is_9099() {
        let f = TsFrontEnd;
        let plain = f.analyze("const w = agent(\"w\");\nconst items: string[] = [\"a\"];\nconst rs = await Promise.all(items.map(async (it: string) => w.ask(it)));\nreturn rs;", None);
        assert!(plain.ok && plain.warnings.is_empty() && plain.fanout_names.is_empty());
        let fixed = f.analyze("const items: string[] = [\"a\"];\nconst rs = await Promise.all(items.map(async (it: string) => { const w = agent(\"w\"); return w.ask(it); }));\nreturn rs;", None);
        assert!(!fixed.ok);
        assert_eq!(fixed.fanout_names.len(), 1);
        assert_eq!((fixed.fanout_names[0].line, fixed.fanout_names[0].column), (2, 74));
        assert!(fixed.warnings.is_empty());
        let forof = f.analyze("const items: string[] = [\"a\"];\nfor (const it of items) {\n  const w = agent(\"w\");\n  await w.ask(it);\n}\nreturn 1;", None);
        assert_eq!(forof.fanout_names.len(), 1);
        let plainfor = f.analyze("const w0 = 1;\nfor (let i = 0; i < 2; i++) {\n  const w = agent(\"w\");\n  await w.ask(\"x\");\n}\nreturn w0;", None);
        assert!(plainfor.fanout_names.is_empty(), "plain for is not a fan-out in the reference");
        let dynamic = f.analyze("const items: string[] = [\"a\"];\nconst rs = await Promise.all(items.map(async (it: string) => { const w = agent(`w-${it}`); return w.ask(it); }));\nreturn rs;", None);
        assert!(dynamic.ok && dynamic.fanout_names.is_empty());
        assert_eq!(dynamic.warnings.len(), 1);
        let c = f.analyze("const ys = xs.map((x) => x + 1);\nreturn ys;", None);
        assert!(c.warnings.is_empty() && c.fanout_names.is_empty());
    }

}
