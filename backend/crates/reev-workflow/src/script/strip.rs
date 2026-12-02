//! Hand-written TypeScript type-stripper (QuickJS phase 2, per the phase-2 decision: no full TS
//! checker). Turns a workflow facade script into runnable JavaScript for the embedded QuickJS
//! front end, and lowers typed asks `x.ask<T>(instructions)` into `x.ask(instructions, <schema>)`
//! with the JSON schema for `T` inlined as a literal (the runtime facade passes it to the engine).
//!
//! ## Analyzer limits (documented per the decision)
//!
//! This is a lexer-level stripper, not a TypeScript parser. It supports the shapes workflow
//! scripts are written in (see the facade .d.ts):
//! - `interface Name { ... }` declarations (plain interfaces; these feed schema synthesis);
//! - `type X = ...;` and `declare ...;` statements (removed);
//! - type annotations on `let/const/var`, parameters (incl. `?` optional markers) and return
//!   types;
//! - call generics `f<T>(...)` (removed; `.ask<T>(` is lowered, see above);
//! - `as T` / `satisfies T` casts and postfix non-null `!`;
//! - comments (removed, line count preserved).
//!
//! Known limits, all diagnosed or documented rather than silently wrong:
//! - `T` in `ask<T>` must be an interface declared in the same script (or `string`/`unknown`,
//!   which mean an untyped ask). Qualified or computed types are rejected with a diagnostic;
//! - schema synthesis covers the JSON-shaped subset mirrored from `schema/emit.ts`
//!   (string/number/boolean/literals/unions/arrays/nested interfaces/inline object types);
//!   anything else is rejected with the reference's wording where one exists;
//! - `enum`, `class`, decorators, generics on declarations, mapped/conditional types are not
//!   understood; `class` bodies keep their type annotations unstripped (avoid them);
//! - regex literals are detected heuristically (a `/` in expression position); pathological
//!   division-after-`return` layouts can confuse the lexer;
//! - the serializability of `report(item)` arguments is NOT checked (that needed the checker);
//!   non-JSON items fail at runtime instead of compile time.

use crate::hash::fnv1a;
use crate::service::Diagnostic;

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Ident(String),
    Num(String),
    Str(String),   // includes quotes, raw
    Tpl(String),   // full template literal, raw (interpolation NOT lexed inside)
    Punct(String),
    Regex(String), // raw literal
}

#[derive(Debug, Clone)]
pub struct Token {
    pub tok: Tok,
    pub line: u32,
    pub col: u32,
    /// Byte span in the ORIGINAL source.
    pub start: usize,
    pub end: usize,
}

fn is_ident_start(c: char) -> bool {
    c == '_' || c == '$' || c.is_alphabetic()
}
fn is_ident_char(c: char) -> bool {
    c == '_' || c == '$' || c.is_alphanumeric()
}

/// Tokenize TS source; comments are dropped (their newlines survive as whitespace positions).
pub fn lex(src: &str) -> Result<Vec<Token>, Diagnostic> {
    let b: Vec<char> = src.chars().collect();
    let byte_of: Vec<usize> = {
        let mut v = Vec::with_capacity(b.len() + 1);
        let mut off = 0usize;
        for c in src.chars() {
            v.push(off);
            off += c.len_utf8();
        }
        v.push(off);
        v
    };
    let mut out = Vec::new();
    let (mut i, mut line, mut col) = (0usize, 1u32, 1u32);
    // previous significant token, for the regex-literal heuristic
    let mut prev: Option<Tok> = None;
    macro_rules! adv {
        ($n:expr) => {{
            for _ in 0..$n {
                if i < b.len() {
                    if b[i] == '\n' {
                        line += 1;
                        col = 1;
                    } else {
                        col += 1;
                    }
                    i += 1;
                }
            }
        }};
    }
    while i < b.len() {
        let c = b[i];
        if c.is_whitespace() {
            adv!(1);
            continue;
        }
        let (l, cl, st) = (line, col, byte_of[i]);
        // comments
        if c == '/' && i + 1 < b.len() && b[i + 1] == '/' {
            while i < b.len() && b[i] != '\n' {
                adv!(1);
            }
            continue;
        }
        if c == '/' && i + 1 < b.len() && b[i + 1] == '*' {
            adv!(2);
            while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                adv!(1);
            }
            if i + 1 >= b.len() {
                return Err(Diagnostic { line: l, column: cl, message: "unterminated block comment".into() });
            }
            adv!(2);
            continue;
        }
        // strings
        if c == '"' || c == '\'' {
            let q = c;
            let mut s = String::from(q);
            adv!(1);
            loop {
                if i >= b.len() {
                    return Err(Diagnostic { line: l, column: cl, message: "unterminated string".into() });
                }
                if b[i] == '\\' && i + 1 < b.len() {
                    s.push(b[i]);
                    s.push(b[i + 1]);
                    adv!(2);
                    continue;
                }
                if b[i] == q {
                    s.push(q);
                    adv!(1);
                    break;
                }
                if b[i] == '\n' {
                    return Err(Diagnostic { line: l, column: cl, message: "unterminated string".into() });
                }
                s.push(b[i]);
                adv!(1);
            }
            out.push(Token { tok: Tok::Str(s), line: l, col: cl, start: st, end: byte_of[i] });
            prev = Some(Tok::Str(String::new()));
            continue;
        }
        // template literal: copy raw, honoring ${} nesting just enough to find the end
        if c == '`' {
            let mut s = String::from('`');
            adv!(1);
            let mut depth = 0usize;
            loop {
                if i >= b.len() {
                    return Err(Diagnostic { line: l, column: cl, message: "unterminated template literal".into() });
                }
                if b[i] == '\\' && i + 1 < b.len() {
                    s.push(b[i]);
                    s.push(b[i + 1]);
                    adv!(2);
                    continue;
                }
                if b[i] == '`' && depth == 0 {
                    s.push('`');
                    adv!(1);
                    break;
                }
                if b[i] == '$' && i + 1 < b.len() && b[i + 1] == '{' {
                    depth += 1;
                    s.push('$');
                    s.push('{');
                    adv!(2);
                    continue;
                }
                if b[i] == '{' && depth > 0 {
                    depth += 1;
                    s.push('{');
                    adv!(1);
                    continue;
                }
                if b[i] == '}' && depth > 0 {
                    depth -= 1;
                    s.push('}');
                    adv!(1);
                    continue;
                }
                s.push(b[i]);
                adv!(1);
            }
            out.push(Token { tok: Tok::Tpl(s), line: l, col: cl, start: st, end: byte_of[i] });
            prev = Some(Tok::Tpl(String::new()));
            continue;
        }
        // regex literal (heuristic): `/` after an operator/start, not after a value
        if c == '/' {
            let expr_pos = match &prev {
                None => true,
                Some(Tok::Ident(id)) => matches!(id.as_str(), "return" | "typeof" | "case" | "in" | "of" | "new" | "delete" | "void" | "throw" | "else" | "do"),
                Some(Tok::Punct(p)) => !matches!(p.as_str(), ")" | "]" | "}"),
                Some(_) => false,
            };
            if expr_pos {
                let mut s = String::from('/');
                adv!(1);
                let mut in_class = false;
                let mut ok = false;
                while i < b.len() {
                    let ch = b[i];
                    if ch == '\\' && i + 1 < b.len() {
                        s.push(ch);
                        s.push(b[i + 1]);
                        adv!(2);
                        continue;
                    }
                    if ch == '\n' {
                        break;
                    }
                    s.push(ch);
                    adv!(1);
                    if ch == '[' {
                        in_class = true;
                    } else if ch == ']' {
                        in_class = false;
                    } else if ch == '/' && !in_class {
                        // flags
                        while i < b.len() && is_ident_char(b[i]) {
                            s.push(b[i]);
                            adv!(1);
                        }
                        ok = true;
                        break;
                    }
                }
                if ok {
                    out.push(Token { tok: Tok::Regex(s), line: l, col: cl, start: st, end: byte_of[i] });
                    prev = Some(Tok::Regex(String::new()));
                    continue;
                }
                // not a regex after all: treat as division operators
                for ch in s.chars() {
                    out.push(Token { tok: Tok::Punct(ch.to_string()), line: l, col: cl, start: st, end: st + 1 });
                }
                prev = Some(Tok::Punct("/".into()));
                continue;
            }
            // division (or /=)
            if i + 1 < b.len() && b[i + 1] == '=' {
                adv!(2);
                out.push(Token { tok: Tok::Punct("/=".into()), line: l, col: cl, start: st, end: byte_of[i] });
            } else {
                adv!(1);
                out.push(Token { tok: Tok::Punct("/".into()), line: l, col: cl, start: st, end: byte_of[i] });
            }
            prev = Some(Tok::Punct("/".into()));
            continue;
        }
        if is_ident_start(c) {
            let mut s = String::new();
            while i < b.len() && is_ident_char(b[i]) {
                s.push(b[i]);
                adv!(1);
            }
            prev = Some(Tok::Ident(s.clone()));
            out.push(Token { tok: Tok::Ident(s), line: l, col: cl, start: st, end: byte_of[i] });
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && i + 1 < b.len() && b[i + 1].is_ascii_digit()) {
            let mut s = String::new();
            while i < b.len() && (is_ident_char(b[i]) || b[i] == '.') {
                s.push(b[i]);
                adv!(1);
            }
            out.push(Token { tok: Tok::Num(s), line: l, col: cl, start: st, end: byte_of[i] });
            prev = Some(Tok::Num(String::new()));
            continue;
        }
        // punctuation: longest-match over the 3/2-char operators we care about
        let rest: String = b[i..b.len().min(i + 3)].iter().collect();
        let three = ["===", "!==", "**=", ">>>"];
        let two = ["=>", "==", "!=", "<=", ">=", "&&", "||", "??", "?.", "++", "--", "+=", "-=", "*=", "%=", "**", "<<", ">>", "|=", "&=", "^=", "??"];
        if three.contains(&rest.as_str()) {
            adv!(3);
            out.push(Token { tok: Tok::Punct(rest.clone()), line: l, col: cl, start: st, end: byte_of[i] });
            prev = Some(Tok::Punct(rest));
            continue;
        }
        let rest2: String = b[i..b.len().min(i + 2)].iter().collect();
        if two.contains(&rest2.as_str()) {
            adv!(2);
            out.push(Token { tok: Tok::Punct(rest2.clone()), line: l, col: cl, start: st, end: byte_of[i] });
            prev = Some(Tok::Punct(rest2));
            continue;
        }
        adv!(1);
        out.push(Token { tok: Tok::Punct(c.to_string()), line: l, col: cl, start: st, end: byte_of[i] });
        prev = Some(Tok::Punct(c.to_string()));
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// interface declarations -> JSON schema (subset of schema/emit.ts)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Prop {
    pub name: String,
    pub optional: bool,
    pub ty: String, // raw type text
    pub line: u32,
    pub col: u32,
}

#[derive(Debug, Clone)]
pub struct Interface {
    pub name: String,
    pub props: Vec<Prop>,
    pub line: u32,
    pub col: u32,
}

/// Parse `interface Name { ... }` declarations out of the token stream.
pub fn parse_interfaces(tokens: &[Token]) -> (Vec<Interface>, Vec<Diagnostic>) {
    let mut out = vec![];
    let mut diags = vec![];
    let mut i = 0;
    while i < tokens.len() {
        let is_decl = matches!(&tokens[i].tok, Tok::Ident(id) if id == "interface")
            && i + 2 < tokens.len()
            && matches!(&tokens[i + 1].tok, Tok::Ident(_))
            && matches!(&tokens[i + 2].tok, Tok::Punct(p) if p == "{")
            && (i == 0 || matches!(&tokens[i - 1].tok, Tok::Punct(p) if p == ";" || p == "{" || p == "}"));
        if !is_decl {
            i += 1;
            continue;
        }
        let (line, col) = (tokens[i].line, tokens[i].col);
        let Tok::Ident(name) = tokens[i + 1].tok.clone() else { unreachable!() };
        i += 3;
        let mut props = vec![];
        // parse `name?: type ;` members until the matching close brace (no nesting except object types)
        while i < tokens.len() && !matches!(&tokens[i].tok, Tok::Punct(p) if p == "}") {
            let Tok::Ident(pname) = tokens[i].tok.clone() else {
                diags.push(Diagnostic { line: tokens[i].line, column: tokens[i].col, message: format!("interface {name}: unsupported member (methods and index signatures are not JSON-serializable)") });
                // skip to next ; or }
                while i < tokens.len() && !matches!(&tokens[i].tok, Tok::Punct(p) if p == ";" || p == "}") {
                    i += 1;
                }
                if matches!(tokens.get(i).map(|t| &t.tok), Some(Tok::Punct(p)) if p == ";") {
                    i += 1;
                }
                continue;
            };
            let (pl, pc) = (tokens[i].line, tokens[i].col);
            i += 1;
            let mut optional = false;
            if matches!(tokens.get(i).map(|t| &t.tok), Some(Tok::Punct(p)) if p == "?") {
                optional = true;
                i += 1;
            }
            if matches!(tokens.get(i).map(|t| &t.tok), Some(Tok::Punct(p)) if p == ":") {
                i += 1;
            } else {
                diags.push(Diagnostic { line: pl, column: pc, message: format!("interface {name}: member {pname} has no type annotation") });
            }
            // collect the type text up to ; or } at depth 0
            let mut ty = String::new();
            let mut depth = 0i32;
            while i < tokens.len() {
                if let Tok::Punct(p) = &tokens[i].tok {
                    match p.as_str() {
                        "{" | "<" | "(" | "[" => depth += 1,
                        "}" | ">" | ")" | "]" => {
                            if depth == 0 {
                                break;
                            }
                            depth -= 1;
                        }
                        ";" if depth == 0 => break,
                        _ => {}
                    }
                }
                if !ty.is_empty() {
                    ty.push(' ');
                }
                ty.push_str(&tok_text(&tokens[i].tok));
                i += 1;
            }
            if matches!(tokens.get(i).map(|t| &t.tok), Some(Tok::Punct(p)) if p == ";") {
                i += 1;
            }
            props.push(Prop { name: pname, optional, ty, line: pl, col: pc });
        }
        out.push(Interface { name, props, line, col });
        i += 1; // the closing }
    }
    (out, diags)
}

fn tok_text(t: &Tok) -> String {
    match t {
        Tok::Ident(s) | Tok::Num(s) | Tok::Str(s) | Tok::Tpl(s) | Tok::Punct(s) | Tok::Regex(s) => s.clone(),
    }
}

/// Emit the JSON schema for one interface, resolving nested interface references.
/// Rejection wordings mirror `schema/emit.ts`'s SchemaRejection reasons.
pub fn interface_schema(name: &str, all: &[Interface]) -> Result<serde_json::Value, String> {
    let mut seen = vec![name.to_string()];
    let iface = all.iter().find(|x| x.name == name).ok_or_else(|| format!("type '{name}' is not declared in this script"))?;
    emit_interface(iface, all, &mut seen, "$")
}

fn emit_type(ty: &str, all: &[Interface], seen: &mut Vec<String>, path: &str) -> Result<serde_json::Value, String> {
    use serde_json::json;
    // the type text comes from token joining, which spaces every token (`string [ ]`); collapse
    // whitespace outside string literals (`"a" | "b"` -> `"a"|"b"`)
    let mut norm = String::with_capacity(ty.len());
    let mut in_str: Option<char> = None;
    for c in ty.chars() {
        match in_str {
            Some(q) => {
                norm.push(c);
                if c == q {
                    in_str = None;
                }
            }
            None if c == '"' || c == '\'' => {
                in_str = Some(c);
                norm.push(c);
            }
            None if c.is_whitespace() => {}
            None => norm.push(c),
        }
    }
    let t = norm.trim();
    // union: split on | at depth 0
    let parts = split_union(t);
    if parts.len() > 1 {
        let mut lits = vec![];
        let mut all_lit = true;
        let mut nullable = false;
        for p in &parts {
            let p = p.trim();
            if p == "undefined" || p == "null" {
                nullable = true;
                continue;
            }
            if (p.starts_with('"') && p.ends_with('"') && p.len() >= 2)
                || (p.starts_with('\'') && p.ends_with('\'') && p.len() >= 2)
                || p == "true"
                || p == "false"
                || p.parse::<f64>().is_ok()
            {
                let v = if p.starts_with('"') || p.starts_with('\'') {
                    json!(p[1..p.len() - 1])
                } else if p == "true" {
                    json!(true)
                } else if p == "false" {
                    json!(false)
                } else {
                    serde_json::from_str(p).unwrap_or(json!(0))
                };
                lits.push(v);
            } else {
                all_lit = false;
            }
        }
        if all_lit && !lits.is_empty() {
            return Ok(if nullable { json!({"enum": lits, "nullable": true}) } else { json!({"enum": lits}) });
        }
        // general union: anyOf
        let mut subs = vec![];
        for p in &parts {
            let p = p.trim();
            if p == "undefined" || p == "null" {
                continue;
            }
            subs.push(emit_type(p, all, seen, path)?);
        }
        return Ok(json!({"anyOf": subs}));
    }
    // arrays
    if let Some(inner) = t.strip_suffix("[]") {
        return Ok(json!({"type": "array", "items": emit_type(inner, all, seen, path)?}));
    }
    if let Some(inner) = t.strip_prefix("Array<").and_then(|s| s.strip_suffix(">")) {
        return Ok(json!({"type": "array", "items": emit_type(inner, all, seen, path)?}));
    }
    if let Some(inner) = t.strip_prefix("Record<string,").and_then(|s| s.strip_suffix(">")) {
        return Ok(json!({"type": "object", "additionalProperties": emit_type(inner, all, seen, path)?}));
    }
    match t {
        "string" => return Ok(json!({"type": "string"})),
        "number" => return Ok(json!({"type": "number"})),
        "boolean" => return Ok(json!({"type": "boolean"})),
        "unknown" => return Ok(json!({})),
        "any" => return Err("type 'any' is not allowed; use 'unknown' or a concrete type".into()),
        "undefined" => return Err("'undefined' is only allowed on optional properties".into()),
        "never" => return Err("type 'never' cannot be represented".into()),
        "bigint" => return Err("'bigint' is not JSON-serializable".into()),
        "symbol" => return Err("'symbol' is not JSON-serializable".into()),
        "Date" => return Err("'Date' is not JSON-serializable".into()),
        "Map" | "Set" | "WeakMap" | "WeakSet" => return Err(format!("'{t}' is not JSON-serializable")),
        "Promise" | "Node" => return Err("Promise/thenable values are not JSON-serializable".into()),
        _ => {}
    }
    // literal
    if (t.starts_with('"') && t.ends_with('"') && t.len() >= 2) || (t.starts_with('\'') && t.ends_with('\'') && t.len() >= 2) {
        return Ok(json!({"const": t[1..t.len() - 1]}));
    }
    if t == "true" || t == "false" {
        return Ok(json!({"const": t == "true"}));
    }
    if let Ok(n) = t.parse::<f64>() {
        return Ok(json!({"const": n}));
    }
    // inline object type { a: string; ... }
    if t.starts_with('{') && t.ends_with('}') {
        let inner = &t[1..t.len() - 1];
        let pseudo = Interface { name: "<inline>".into(), props: parse_inline_object(inner, path)?, line: 0, col: 0 };
        return emit_interface(&pseudo, all, seen, path);
    }
    // function type (contains =>)
    if t.contains("=>") {
        return Err("function types are not JSON-serializable".into());
    }
    // interface reference
    let iname = t.split('<').next().unwrap_or(t).trim();
    if let Some(iface) = all.iter().find(|x| x.name == iname) {
        if seen.iter().any(|s| s == iname) {
            return Err(format!("recursive type '{iname}' is not JSON-serializable"));
        }
        seen.push(iname.to_string());
        let r = emit_interface(iface, all, seen, path);
        seen.pop();
        return r;
    }
    Err(format!("type is not JSON-serializable (at {path}): unsupported type '{t}'"))
}

fn split_union(t: &str) -> Vec<String> {
    let mut out = vec![];
    let mut depth = 0i32;
    let mut cur = String::new();
    for c in t.chars() {
        match c {
            '<' | '(' | '[' | '{' => depth += 1,
            '>' | ')' | ']' | '}' => depth -= 1,
            '|' if depth == 0 => {
                out.push(std::mem::take(&mut cur));
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    out.push(cur);
    out
}

fn parse_inline_object(inner: &str, path: &str) -> Result<Vec<Prop>, String> {
    // reuse the interface member parser on synthesized tokens
    let tokens = lex(&format!("interface __inline {{ {inner} }}")).map_err(|d| d.message)?;
    let (ifaces, diags) = parse_interfaces(&tokens);
    if !diags.is_empty() {
        return Err(format!("{} (at {path})", diags[0].message));
    }
    Ok(ifaces.into_iter().next().map(|i| i.props).unwrap_or_default())
}

fn emit_interface(iface: &Interface, all: &[Interface], seen: &mut Vec<String>, path: &str) -> Result<serde_json::Value, String> {
    use serde_json::json;
    let mut props = serde_json::Map::new();
    let mut required = vec![];
    for p in &iface.props {
        let ppath = format!("{path}.{}", p.name);
        let schema = emit_type(&p.ty, all, seen, &ppath).map_err(|e| if e.contains("(at ") { e } else { format!("{e} (at {ppath})") })?;
        props.insert(p.name.clone(), schema);
        if !p.optional {
            required.push(json!(p.name));
        }
    }
    Ok(json!({"type": "object", "properties": props, "required": required, "additionalProperties": false}))
}

// ---------------------------------------------------------------------------
// the stripper
// ---------------------------------------------------------------------------

pub struct StripResult {
    pub js: String,
    pub interfaces: Vec<Interface>,
    /// `(line, col, type name, injected schema json)` for each lowered `.ask<T>(` call.
    pub typed_asks: Vec<(u32, u32, String)>,
    /// `(site id, printed type-erased body arrow)` for each `hole(...)` call that carries a body.
    pub hole_bodies: Vec<(String, String)>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Strip types from a workflow script. `schemas` maps interface name -> JSON schema value for
/// typed-ask lowering (built by the analyzer in a first pass).
pub fn strip(src: &str, schemas: &std::collections::HashMap<String, serde_json::Value>) -> Result<StripResult, Vec<Diagnostic>> {
    let tokens = lex(src).map_err(|d| vec![d])?;
    let (interfaces, mut diagnostics) = parse_interfaces(&tokens);
    let mut typed_asks = vec![];
    // Hole lowering: `hole<T>(name, prompt?, body?)` -> `__host.hole(siteId, name, prompt, evaluate, body?)`.
    const HOLE_EVAL: &str = "(__src) => eval(__src)";
    let hole_calls = crate::hole::scan_holes_tokens(&tokens, src);
    let mut hole_start: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    let mut hole_body_at: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    let mut hole_close_at: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for (k, h) in hole_calls.iter().enumerate() {
        hole_start.insert(h.tok_range.0, k);
        hole_close_at.insert(h.tok_range.1, k);
        if let Some((b, _)) = h.body_tok_range {
            hole_body_at.insert(b, k);
        }
    }
    let mut hole_body_out: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    let mut hole_bodies: Vec<(String, String)> = vec![];

    // Rebuild the JS by walking tokens and deciding, per token, what to emit.
    // We emit from original spans so string/template contents stay byte-identical.
    let mut out = String::new();
    let mut pos = 0usize; // byte cursor into src
    let mut i = 0usize;
    macro_rules! emit_gap {
        ($until:expr) => {{
            // whitespace/comments between tokens: keep newlines only (layout neutrality)
            let gap = &src[pos..$until];
            for ch in gap.chars() {
                if ch == '\n' {
                    out.push('\n');
                } else if !out.ends_with(|c: char| c.is_whitespace()) && (ch == ' ' || ch == '\t') {
                    out.push(' ');
                }
            }
        }};
    }
    macro_rules! emit_span {
        ($s:expr, $e:expr) => {{
            out.push_str(&src[$s..$e]);
            pos = $e;
        }};
    }
    macro_rules! emit_str {
        ($s:expr) => {{
            out.push_str($s);
        }};
    }

    let stmt_start = |i: usize, tokens: &[Token]| -> bool {
        i == 0 || matches!(&tokens[i - 1].tok, Tok::Punct(p) if p == ";" || p == "{" || p == "}")
    };

    while i < tokens.len() {
        let t = tokens[i].clone();
        // --- hole lowering ---
        if let Some(&k) = hole_start.get(&i) {
            let h = &hole_calls[k];
            emit_gap!(t.start);
            emit_str!("__host.hole(");
            emit_str!(&serde_json::to_string(&h.site_id).unwrap_or_default());
            if h.n_args > 0 {
                emit_str!(", ");
            }
            pos = tokens[h.open_tok].end;
            i = h.open_tok + 1;
            continue;
        }
        if let Some(&k) = hole_body_at.get(&i) {
            let h = &hole_calls[k];
            emit_gap!(t.start);
            if h.has_prompt {
                emit_str!(&format!("{HOLE_EVAL}, "));
            } else {
                emit_str!(&format!("undefined, {HOLE_EVAL}, "));
            }
            hole_body_out.insert(k, out.len());
        }
        if let Some(&k) = hole_close_at.get(&i) {
            let h = &hole_calls[k];
            if let Some(start) = hole_body_out.get(&k) {
                let mut end = out.len();
                // drop a trailing comma / whitespace left before the `)`
                let raw = &out[*start..end];
                let trimmed = raw.trim_end().trim_end_matches(',').trim_end();
                end = start + trimmed.len();
                hole_bodies.push((h.site_id.clone(), out[*start..end].to_string()));
            } else {
                emit_gap!(t.start);
                let trailing_comma = i > 0 && matches!(&tokens[i - 1].tok, Tok::Punct(p) if p == ",");
                let sep = if trailing_comma || h.n_args == 0 { "" } else { ", " };
                let add = match h.n_args {
                    0 => format!("undefined, undefined, {HOLE_EVAL}"),
                    1 => format!("{sep}undefined, {HOLE_EVAL}"),
                    _ => format!("{sep}{HOLE_EVAL}"),
                };
                emit_str!(&add);
            }
        }
        // declarations removed entirely: interface / type X = ...; / declare ...
        let is_iface = matches!(&t.tok, Tok::Ident(id) if id == "interface")
            && tokens.get(i + 2).map(|t| &t.tok) == Some(&Tok::Punct("{".into()))
            && matches!(tokens.get(i + 1).map(|t| &t.tok), Some(Tok::Ident(_)))
            && stmt_start(i, &tokens);
        let is_type_alias = matches!(&t.tok, Tok::Ident(id) if id == "type")
            && matches!(tokens.get(i + 1).map(|t| &t.tok), Some(Tok::Ident(_)))
            && tokens.get(i + 2).map(|t| &t.tok) == Some(&Tok::Punct("=".into()))
            && stmt_start(i, &tokens);
        let is_declare = matches!(&t.tok, Tok::Ident(id) if id == "declare") && stmt_start(i, &tokens);
        if is_iface || is_type_alias || is_declare {
            emit_gap!(t.start);
            // skip to the end of the declaration
            let mut j = i;
            let mut depth = 0i32;
            let mut started = false;
            while j < tokens.len() {
                if let Tok::Punct(p) = &tokens[j].tok {
                    match p.as_str() {
                        "{" | "<" | "(" | "[" => {
                            depth += 1;
                            started = true;
                        }
                        "}" | ">" | ")" | "]" => {
                            depth -= 1;
                            if depth <= 0 && started && (p == "}" || (is_type_alias && depth < 0)) {
                                if is_iface || is_declare {
                                    j += 1;
                                    break;
                                }
                            }
                            if depth < 0 {
                                break;
                            }
                        }
                        ";" if depth == 0 => {
                            j += 1;
                            break;
                        }
                        _ => {}
                    }
                }
                j += 1;
                // interface/declare without a brace: stop at statement end
                if !started && j > i + 1 && matches!(&tokens[j - 1].tok, Tok::Punct(p) if p == ";") {
                    break;
                }
            }
            if j <= tokens.len() && j > i {
                pos = tokens[j - 1].end;
            }
            i = j;
            continue;
        }

        // `.ask<T>(` lowering (and generic-call stripping in general)
        if let Tok::Ident(name) = &t.tok {
            let dotted_receiver = i >= 2 && matches!(&tokens[i - 1].tok, Tok::Punct(p) if p == ".");
            if matches!(tokens.get(i + 1).map(|t| &t.tok), Some(Tok::Punct(p)) if p == "<") {
                // scan the balanced < ... >
                let mut j = i + 1;
                let mut depth = 0i32;
                let mut type_text = String::new();
                let mut ok = false;
                while j < tokens.len() {
                    if let Tok::Punct(p) = &tokens[j].tok {
                        if p == "<" {
                            depth += 1;
                            if depth > 1 {
                                if !type_text.is_empty() {
                                    type_text.push(' ');
                                }
                                type_text.push('<');
                            }
                            j += 1;
                            continue;
                        }
                        if p == ">" {
                            depth -= 1;
                            if depth == 0 {
                                ok = true;
                                j += 1;
                                break;
                            }
                            if !type_text.is_empty() {
                                type_text.push(' ');
                            }
                            type_text.push('>');
                            j += 1;
                            continue;
                        }
                    }
                    if depth >= 1 {
                        if !type_text.is_empty() {
                            type_text.push(' ');
                        }
                        type_text.push_str(&tok_text(&tokens[j].tok));
                    }
                    j += 1;
                }
                if ok && matches!(tokens.get(j).map(|t| &t.tok), Some(Tok::Punct(p)) if p == "(") {
                    // generic call: emit callee, drop the type args
                    emit_gap!(t.start);
                    emit_span!(t.start, t.end);
                    let is_ask = name == "ask" && dotted_receiver;
                    let tt = type_text.trim().to_string();
                    if is_ask && tt != "string" && tt != "unknown" && !tt.is_empty() {
                        if let Some(schema) = schemas.get(&tt) {
                            typed_asks.push((t.line, t.col, tt.clone()));
                            // `.ask<T>(args)` -> `.ask({"$schema":<json>}, args)`: the runtime
                            // facade recognizes the marker first arg and passes it to the engine.
                            emit_str!("({\"$schema\":");
                            emit_str!(&serde_json::to_string(schema).unwrap_or_default());
                            if matches!(tokens.get(j + 1).map(|t| &t.tok), Some(Tok::Punct(p)) if p == ")") {
                                emit_str!("}"); // zero-arg call: no trailing comma
                            } else {
                                emit_str!("}, ");
                            }
                            pos = tokens[j].end; // consume the `(` too
                            i = j + 1;
                            continue;
                        }
                        diagnostics.push(Diagnostic {
                            line: t.line,
                            column: t.col,
                            message: format!("unsupported ask result type: type '{tt}' is not declared in this script"),
                        });
                    }
                    pos = tokens[j - 1].end; // skip < ... >
                    i = j;
                    continue;
                }
                // not a call (e.g. generic declaration): keep the tokens verbatim
            }
        }

        // `as T` / `satisfies T` casts
        if matches!(&t.tok, Tok::Ident(id) if id == "as" || id == "satisfies") {
            // next token must look like a type start
            let looks_type = match tokens.get(i + 1).map(|t| &t.tok) {
                Some(Tok::Ident(_)) => true,
                Some(Tok::Str(_)) => true,
                Some(Tok::Punct(p)) => p == "{",
                _ => false,
            };
            if looks_type {
                emit_gap!(t.start);
                let mut j = i + 1;
                let mut depth = 0i32;
                while j < tokens.len() {
                    let stop = match &tokens[j].tok {
                        Tok::Punct(p) if depth == 0 => !matches!(p.as_str(), "<" | ">" | "." | "|" | "&" | "[" | "]"),
                        _ => false,
                    };
                    // consume `<...>` as a unit
                    if matches!(&tokens[j].tok, Tok::Punct(p) if p == "<") {
                        depth += 1;
                        j += 1;
                        continue;
                    }
                    if matches!(&tokens[j].tok, Tok::Punct(p) if p == ">") {
                        depth -= 1;
                        j += 1;
                        continue;
                    }
                    // `[]` array suffixes are part of the type
                    if matches!(&tokens[j].tok, Tok::Punct(p) if p == "[")
                        && matches!(tokens.get(j + 1).map(|t| &t.tok), Some(Tok::Punct(p2)) if p2 == "]")
                    {
                        j += 2;
                        continue;
                    }
                    if stop {
                        break;
                    }
                    // a newline at depth 0 ends the cast (TS ASI heuristic)
                    if tokens[j].line > t.line && depth == 0 {
                        break;
                    }
                    j += 1;
                }
                if j > i + 1 {
                    pos = tokens[j - 1].end;
                }
                i = j;
                continue;
            }
        }

        // postfix non-null `!`
        if matches!(&t.tok, Tok::Punct(p) if p == "!") {
            let prev_value = i > 0
                && matches!(&tokens[i - 1].tok, Tok::Ident(_) | Tok::Num(_) | Tok::Str(_) | Tok::Tpl(_))
                || (i > 0 && matches!(&tokens[i - 1].tok, Tok::Punct(p) if p == ")" || p == "]"));
            let next_ok = match tokens.get(i + 1).map(|t| &t.tok) {
                None => true,
                Some(Tok::Punct(p)) => matches!(p.as_str(), "." | "(" | "[" | "," | ")" | ";" | "?" | "}" | "&&" | "||"),
                Some(_) => false,
            };
            if prev_value && next_ok {
                emit_gap!(t.start);
                pos = t.end;
                i += 1;
                continue;
            }
        }

        // type annotations: `:` in var decls, params and return positions
        if matches!(&t.tok, Tok::Punct(p) if p == ":") {
            // optional marker: `name?: type` (the `?` directly after an identifier)
            let opt_marker = i >= 2
                && matches!(&tokens[i - 1].tok, Tok::Punct(p) if p == "?")
                && matches!(&tokens[i - 2].tok, Tok::Ident(_));
            // return type: `) :` (before `{` or `=>`)
            let ret_type = i > 0 && matches!(&tokens[i - 1].tok, Tok::Punct(p) if p == ")");
            // parameter: inside a paren group, after an identifier (or its `?`)
            let param = enclosing_paren(&tokens, i)
                && i > 0
                && (matches!(&tokens[i - 1].tok, Tok::Ident(_)) || opt_marker);
            // variable declaration: `let|const|var name :`
            let var_decl = i >= 2
                && matches!(&tokens[i - 1].tok, Tok::Ident(_))
                && matches!(&tokens[i - 2].tok, Tok::Ident(k) if k == "let" || k == "const" || k == "var");
            if ret_type || param || var_decl {
                // find where the type ends
                let mut j = i + 1;
                let mut depth = 0i32;
                while j < tokens.len() {
                    match &tokens[j].tok {
                        Tok::Punct(p) if depth == 0 => match p.as_str() {
                            "=" | "," | ")" | ";" | "=>" | "{" => break,
                            _ => {}
                        },
                        Tok::Punct(p) => match p.as_str() {
                            "<" | "(" | "[" | "{" => depth += 1,
                            ">" | ")" | "]" | "}" => depth -= 1,
                            _ => {}
                        },
                        Tok::Ident(id) if depth == 0 && (id == "as" || id == "const") => break,
                        _ => {}
                    }
                    // return type ends where the body opens; `{` handled above at depth 0
                    j += 1;
                }
                if j > i + 1 {
                    // looks like a real annotation: drop it (and the optional marker `?`, which
                    // was already emitted from src verbatim)
                    if opt_marker && out.ends_with('?') {
                        out.truncate(out.len() - 1);
                    }
                    pos = tokens[j - 1].end;
                    i = j;
                    continue;
                }
            }
        }

        // default: copy the token's original bytes
        emit_gap!(t.start);
        emit_span!(t.start, t.end);
        i += 1;
    }
    emit_gap!(src.len());

    Ok(StripResult { js: out, interfaces, typed_asks, hole_bodies, diagnostics })
}

/// Is token `upto` inside a `(...)` group (nearest unmatched opener is a paren)?
fn enclosing_paren(tokens: &[Token], upto: usize) -> bool {
    let mut stack: Vec<&str> = vec![];
    for t in &tokens[..upto] {
        if let Tok::Punct(p) = &t.tok {
            match p.as_str() {
                "(" | "[" | "{" => stack.push(p),
                ")" => {
                    if stack.last() == Some(&"(") {
                        stack.pop();
                    }
                }
                "]" => {
                    if stack.last() == Some(&"[") {
                        stack.pop();
                    }
                }
                "}" => {
                    if stack.last() == Some(&"{") {
                        stack.pop();
                    }
                }
                _ => {}
            }
        }
    }
    stack.last() == Some(&"(")
}

/// Hash of a stripped script: what `Analysis.script_hash` stores for the TS front end.
pub fn stripped_hash(js: &str) -> String {
    fnv1a(js)
}
