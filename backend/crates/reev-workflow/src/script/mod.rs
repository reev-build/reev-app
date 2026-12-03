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

/// o127: Array.map fanout regions (reference region kind "fanout") are not yet built by the
/// recording analyzer — sites inside the callback are recorded flat in the enclosing region.
/// Report that honestly instead of letting the graph look complete: one warning per `.map(`
/// call whose callback body text mentions a site primitive (`.ask(`, `agent(`, `world.`) is
/// flattened. Text heuristic: paren matching does not skip strings/comments, so a `.map(`
/// inside a string literal can false-positive; that is preferred over silently flattening.
fn fanout_warnings(script: &str) -> Vec<Diagnostic> {
    let bytes = script.as_bytes();
    let mut out = Vec::new();
    let mut search_from = 0usize;
    while let Some(off) = script[search_from..].find(".map(") {
        let at = search_from + off;
        let open = at + 4; // index of '('
        // scan to the matching close paren
        let mut depth = 0i32;
        let mut end = None;
        for (i, &b) in bytes.iter().enumerate().skip(open) {
            match b {
                b'(' | b'{' | b'[' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(i);
                        break;
                    }
                }
                b'}' | b']' => depth -= 1,
                _ => {}
            }
        }
        let inner = &script[open + 1..end.unwrap_or(script.len())];
        if inner.contains(".ask(") || inner.contains("agent(") || inner.contains("world.") {
            let line = script[..at].matches('\n').count() as u32 + 1;
            let col = at as u32 - script[..at].rfind('\n').map(|i| i as u32).unwrap_or(0);
            out.push(Diagnostic {
                line,
                column: col,
                message: "Array.map fanout is recorded flat: steps inside the callback are not grouped into a fanout region yet (code 9099)".to_string(),
            });
        }
        search_from = end.unwrap_or(script.len()).max(at + 5);
    }
    out
}

impl ScriptFrontEnd for TsFrontEnd {
    fn analyze(&self, script: &str, _inherited_bindings: Option<&serde_json::Value>) -> Analysis {
        let (js, diagnostics, script_hash) = Self::compile(script);
        let warnings = fanout_warnings(script);
        Analysis { ok: js.is_some() && diagnostics.is_empty(), diagnostics, script_hash, warnings, ..Default::default() }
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
    fn fanout_map_with_sites_warns_but_stays_ok() {
        let f = TsFrontEnd;
        let a = f.analyze(
            "const w = agent(\"w\");\nconst rs = await Promise.all(items.map(async (it) => w.ask(it)));\nreturn rs;",
            None,
        );
        assert!(a.ok, "{:?}", a.diagnostics);
        assert_eq!(a.warnings.len(), 1);
        assert_eq!(a.warnings[0].line, 2);
        assert!(a.warnings[0].message.contains("fanout"));
        // a .map whose callback has no site primitive does not warn
        let b = f.analyze("const ys = xs.map((x) => x + 1);\nreturn ys;", None);
        assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    }

}
