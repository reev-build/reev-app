//! Holes, host side: site ids, the site table, body splice, the fill service's checks and the
//! run snapshot's `holes` projection. Ports `analysis.md` "Sites" (hole sites) and
//! `execution-engine.md` "Holes" (the text that runs, the engine's part, the run snapshot, the
//! fill service's checks) over the crate's lexer ([`crate::script::strip::lex`]).
//!
//! NOT in this module (later deltas): the `hole` facade injection in the QuickJS driver and the
//! engine's park/`fillHole`/journal events (`hole-reached`, `hole-filled`).
//!
//! Verified against `analysis/hole-id.ts`, `hole-sites.ts` and `hole-splice.ts`: id = FNV-1a 32 per
//! code point of the trimmed name; overloads `hole<T>(name, prompt?)`, `hole<T>(name, body)`,
//! `hole<T>(name, prompt, body)` (body = the second or third argument when it is a function
//! literal); splice = `, async () => {\n<body indented call indent + 2>\n<call indent>}` right
//! after the END of the last argument (no `undefined` inserted); stability check as
//! `checkSiteStability`.
//!
//! DOCUMENTED LIMITS: compile = [`TsFrontEnd::compile`] (lexer-level strip + diagnostics; it does
//! not report plain JavaScript syntax errors, see `script::strip`); the site table is recognised
//! lexically; `fan-out#N` is minted at the core; rule 9012 is covered for type argument, literal
//! name (empty / > 128 chars / duplicates among holes and `phase()` markers / id collision) and
//! await, NOT for fan-out callbacks, late bindings or non-inline bodies (those need the checker).

use crate::script::strip::{lex, Tok, Token};
use crate::script::TsFrontEnd;
use std::collections::{BTreeMap, HashMap, HashSet};

// ---------------------------------------------------------------------------
// ids
// ---------------------------------------------------------------------------

/// `hole#<8 hex>`: 32-bit FNV-1a of the trimmed name over its code points.
pub fn hole_site_id(name: &str) -> String {
    let mut h: u32 = 0x811c9dc5;
    for c in name.trim().chars() {
        h ^= c as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    format!("hole#{h:08x}")
}

// ---------------------------------------------------------------------------
// scanning
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct HoleCall {
    /// Site id; positional `hole#N` fallback when the name is not a literal.
    pub site_id: String,
    pub name: String,
    pub name_is_literal: bool,
    /// Type argument text as written (`Verdict`, `string[]`); empty when absent.
    pub type_text: String,
    pub has_type_arg: bool,
    /// The call is the operand of `await`.
    pub awaited: bool,
    /// Line/column of the name argument (the call's own when there is none).
    pub name_loc: (u32, u32),
    pub has_prompt: bool,
    pub has_body: bool,
    /// Byte offsets in the original source.
    pub call_start: usize,
    pub close_paren: usize,
    /// End byte of the last existing argument (None for a call with no arguments).
    pub last_arg_end: Option<usize>,
    /// Byte span of the body argument when present.
    pub body_span: Option<(usize, usize)>,
    pub line: u32,
    pub column: u32,
    /// Token index range of the call (`hole` ident ..= `)`).
    pub(crate) tok_range: (usize, usize),
    pub(crate) body_tok_range: Option<(usize, usize)>,
    /// Token index of the call's `(`, and the number of arguments.
    pub(crate) open_tok: usize,
    pub(crate) n_args: usize,
}

fn is_punct(t: &Token, p: &str) -> bool {
    matches!(&t.tok, Tok::Punct(x) if x == p)
}
fn is_ident(t: &Token, s: &str) -> bool {
    matches!(&t.tok, Tok::Ident(x) if x == s)
}

/// Index of the `)` matching the `(` at `open`, and the argument token ranges (inclusive).
fn call_args(tokens: &[Token], open: usize) -> Option<(usize, Vec<(usize, usize)>)> {
    let mut depth = 0i32;
    let mut args: Vec<(usize, usize)> = vec![];
    let mut arg_start: Option<usize> = None;
    let mut i = open;
    while i < tokens.len() {
        let t = &tokens[i];
        if let Tok::Punct(p) = &t.tok {
            match p.as_str() {
                "(" | "[" | "{" => {
                    depth += 1;
                    if depth > 1 && arg_start.is_none() {
                        arg_start = Some(i);
                    }
                    i += 1;
                    continue;
                }
                ")" | "]" | "}" => {
                    depth -= 1;
                    if depth == 0 {
                        if let Some(s) = arg_start {
                            args.push((s, i - 1));
                        }
                        return Some((i, args));
                    }
                    i += 1;
                    continue;
                }
                "," if depth == 1 => {
                    if let Some(s) = arg_start.take() {
                        args.push((s, i - 1));
                    }
                    i += 1;
                    continue;
                }
                _ => {}
            }
        }
        if depth >= 1 && arg_start.is_none() {
            arg_start = Some(i);
        }
        i += 1;
    }
    None
}

fn str_literal_value(raw: &str) -> Option<String> {
    let b = raw.as_bytes();
    if b.len() < 2 || (b[0] != b'"' && b[0] != b'\'') || b[b.len() - 1] != b[0] {
        return None;
    }
    let inner = &raw[1..raw.len() - 1];
    if inner.contains('\\') {
        let mut out = String::new();
        let mut it = inner.chars();
        while let Some(c) = it.next() {
            if c == '\\' {
                match it.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some(o) => out.push(o),
                    None => {}
                }
            } else {
                out.push(c);
            }
        }
        Some(out)
    } else {
        Some(inner.to_string())
    }
}

fn tok_src(t: &Token, src: &str) -> String {
    src[t.start..t.end].to_string()
}

/// All `hole<T>(...)` calls of `src` in source order (nested ones included).
pub fn scan_holes(src: &str) -> Result<Vec<HoleCall>, crate::service::Diagnostic> {
    let tokens = lex(src)?;
    Ok(scan_holes_tokens(&tokens, src))
}

pub(crate) fn scan_holes_tokens(tokens: &[Token], src: &str) -> Vec<HoleCall> {
    let mut out = vec![];
    let mut positional = 0u32;
    let mut i = 0;
    while i < tokens.len() {
        let t = &tokens[i];
        let after_dot = i > 0 && is_punct(&tokens[i - 1], ".");
        if is_ident(t, "hole") && !after_dot {
            let mut j = i + 1;
            let mut type_text = String::new();
            let mut has_type_arg = false;
            if j < tokens.len() && is_punct(&tokens[j], "<") {
                let mut depth = 0i32;
                let mut k = j;
                while k < tokens.len() {
                    if let Tok::Punct(p) = &tokens[k].tok {
                        match p.as_str() {
                            "<" => depth += 1,
                            ">" => depth -= 1,
                            ">>" => depth -= 2,
                            _ => {}
                        }
                    }
                    if depth <= 0 {
                        break;
                    }
                    k += 1;
                }
                if k >= tokens.len() {
                    i += 1;
                    continue;
                }
                has_type_arg = k > j + 1 || is_punct(&tokens[k], ">>");
                if has_type_arg {
                    // a closing `>>` token holds the last `>` of this list in its second half
                    let end = if is_punct(&tokens[k], ">>") { tokens[k].end - 1 } else { tokens[k - 1].end };
                    type_text = src[tokens[j + 1].start..end].trim().to_string();
                }
                j = k + 1;
            }
            if j < tokens.len() && is_punct(&tokens[j], "(") {
                if let Some((close, args)) = call_args(tokens, j) {
                    let name_tok = args.first().map(|a| a.0).filter(|&s| args[0].0 == args[0].1 && matches!(tokens[s].tok, Tok::Str(_)));
                    let literal = name_tok.and_then(|s| match &tokens[s].tok {
                        Tok::Str(raw) => str_literal_value(raw),
                        _ => None,
                    });
                    let (name, is_lit) = match &literal {
                        Some(n) => (n.clone(), true),
                        None => {
                            positional += 1;
                            (String::new(), false)
                        }
                    };
                    let site_id = if is_lit { hole_site_id(&name) } else { format!("hole#{positional}") };
                    let is_fn_lit = |a: &(usize, usize)| -> bool {
                        let first = &tokens[a.0];
                        let starts = is_ident(first, "function") || is_ident(first, "async");
                        let arrow = (a.0..=a.1).any(|k| is_punct(&tokens[k], "=>"));
                        starts || arrow
                    };
                    let body = [args.get(1), args.get(2)].into_iter().flatten().find(|a| is_fn_lit(a)).copied();
                    let has_prompt = args.get(1).map(|a| body != Some(*a)).unwrap_or(false);
                    out.push(HoleCall {
                        site_id,
                        name,
                        name_is_literal: is_lit,
                        type_text,
                        has_type_arg,
                        awaited: i > 0 && is_ident(&tokens[i - 1], "await"),
                        name_loc: args.first().map(|a| (tokens[a.0].line, tokens[a.0].col)).unwrap_or((t.line, t.col)),
                        has_prompt,
                        has_body: body.is_some(),
                        call_start: t.start,
                        close_paren: tokens[close].start,
                        last_arg_end: args.last().map(|a| tokens[a.1].end),
                        body_span: body.map(|b| (tokens[b.0].start, tokens[b.1].end)),
                        line: t.line,
                        column: t.col,
                        tok_range: (i, close),
                        body_tok_range: body,
                        open_tok: j,
                        n_args: args.len(),
                    });
                }
            }
        }
        i += 1;
    }
    out
}

// ---------------------------------------------------------------------------
// site table
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Site {
    pub id: String,
    pub kind: &'static str,
    pub line: u32,
    pub column: u32,
    /// For a hole: the filled hole whose body holds it (None at the top level).
    pub fill: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SiteTable {
    pub sites: Vec<Site>,
}

impl SiteTable {
    pub fn get(&self, id: &str) -> Option<&Site> {
        self.sites.iter().find(|s| s.id == id)
    }
}

fn site_kind(tokens: &[Token], i: usize) -> Option<&'static str> {
    let t = &tokens[i];
    let Tok::Ident(id) = &t.tok else { return None };
    let prev_dot = i > 0 && is_punct(&tokens[i - 1], ".");
    let next = |k: usize| tokens.get(i + k);
    let call_follows = |k: usize| {
        // optional generics then `(`
        let mut j = i + k;
        if tokens.get(j).map(|t| is_punct(t, "<")).unwrap_or(false) {
            let mut depth = 0i32;
            while j < tokens.len() {
                if let Tok::Punct(p) = &tokens[j].tok {
                    match p.as_str() {
                        "<" => depth += 1,
                        ">" => depth -= 1,
                        ">>" => depth -= 2,
                        _ => {}
                    }
                }
                if depth <= 0 {
                    break;
                }
                j += 1;
            }
            j += 1;
        }
        tokens.get(j).map(|t| is_punct(t, "(")).unwrap_or(false)
    };
    match id.as_str() {
        "ask" if prev_dot && call_follows(1) => Some("ask"),
        "agent" if !prev_dot && call_follows(1) => Some("actor"),
        "report" if !prev_dot && call_follows(1) => Some("report"),
        "files" | "git" if !prev_dot => {
            (next(1).map(|t| is_punct(t, ".")).unwrap_or(false) && matches!(next(2).map(|t| &t.tok), Some(Tok::Ident(_))) && next(3).map(|t| is_punct(t, "(")).unwrap_or(false)).then_some("world-read")
        }
        "world" if !prev_dot => {
            (next(1).map(|t| is_punct(t, ".")).unwrap_or(false) && next(2).map(|t| is_ident(t, "run")).unwrap_or(false) && next(3).map(|t| is_punct(t, "(")).unwrap_or(false)).then_some("world-read")
        }
        "Promise" if !prev_dot => (next(1).map(|t| is_punct(t, ".")).unwrap_or(false)
            && matches!(next(2).map(|t| &t.tok), Some(Tok::Ident(m)) if m == "all" || m == "allSettled")
            && next(3).map(|t| is_punct(t, "(")).unwrap_or(false))
        .then_some("join"),
        "artifact" if !prev_dot => {
            (next(1).map(|t| is_punct(t, ".")).unwrap_or(false) && matches!(next(2).map(|t| &t.tok), Some(Tok::Ident(_))) && next(3).map(|t| is_punct(t, "(")).unwrap_or(false)).then_some("artifact")
        }
        _ => None,
    }
}

/// `collectSites` over the lexer: per-kind positional ids in source order; a hole's id is its
/// name key; a hole's BODY opens fresh per-kind counters and prefixes every id minted inside with
/// the hole's own id (one level deep).
pub fn collect_sites(src: &str) -> Result<SiteTable, crate::service::Diagnostic> {
    let tokens = lex(src)?;
    let holes = scan_holes_tokens(&tokens, src);
    // innermost hole body containing token i
    let body_of = |i: usize| -> Option<usize> {
        holes
            .iter()
            .enumerate()
            .filter(|(_, h)| h.body_tok_range.map(|(s, e)| i >= s && i <= e).unwrap_or(false))
            .min_by_key(|(_, h)| h.body_tok_range.map(|(s, e)| e - s).unwrap_or(usize::MAX))
            .map(|(k, _)| k)
    };
    let mut counters: HashMap<Option<usize>, HashMap<&'static str, u32>> = HashMap::new();
    let mut sites = vec![];
    let hole_at: HashMap<usize, usize> = holes.iter().enumerate().map(|(k, h)| (h.tok_range.0, k)).collect();
    for i in 0..tokens.len() {
        if let Some(&k) = hole_at.get(&i) {
            let h = &holes[k];
            // the enclosing body (strictly outside this call)
            let enclosing = holes
                .iter()
                .enumerate()
                .filter(|(o, oh)| *o != k && oh.body_tok_range.map(|(s, e)| i >= s && i <= e).unwrap_or(false))
                .min_by_key(|(_, oh)| oh.body_tok_range.map(|(s, e)| e - s).unwrap_or(usize::MAX))
                .map(|(o, _)| holes[o].site_id.clone());
            sites.push(Site { id: h.site_id.clone(), kind: "hole", line: h.line, column: h.column, fill: enclosing });
            continue;
        }
        let Some(kind) = site_kind(&tokens, i) else { continue };
        let ctx = body_of(i);
        let n = {
            let c = counters.entry(ctx).or_default().entry(kind).or_insert(0);
            *c += 1;
            *c
        };
        let id = match ctx {
            Some(k) => format!("{}/{kind}#{n}", holes[k].site_id),
            None => format!("{kind}#{n}"),
        };
        sites.push(Site { id, kind, line: tokens[i].line, column: tokens[i].col, fill: None });
    }
    Ok(SiteTable { sites })
}

// ---------------------------------------------------------------------------
// splice + fill service checks
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Spliced {
    pub text: String,
    /// 1-based line, in the new script, of the first body line (`insertedAtLine`).
    pub inserted_at_line: u32,
    /// Newlines added (body lines + the closing-brace line).
    pub inserted_lines: u32,
    /// Number of body lines.
    pub body_lines: u32,
    /// Indent prepended to each non-blank body line (call indent + 2).
    pub body_indent: usize,
}

/// `spliceHoleBody`: insert `, async () => {\n<body>\n}` right after the END of the last
/// argument; body lines are indented by the call line's indent plus two, the closing brace takes
/// the call's indent. `None` when the hole is not in the script, already has a body, or has no
/// arguments.
pub fn splice_hole_body(src: &str, hole_site_id: &str, body: &str) -> Option<Spliced> {
    let holes = scan_holes(src).ok()?;
    let h = holes.iter().find(|h| h.site_id == hole_site_id)?;
    if h.has_body {
        return None;
    }
    let insert_at = h.last_arg_end?;
    let line_start = src[..h.call_start].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let indent: String = src[line_start..].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
    let body_indent = format!("{indent}  ");
    let trimmed = body.strip_suffix("\r\n").or_else(|| body.strip_suffix('\n')).unwrap_or(body);
    let body_lines: Vec<&str> = trimmed.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    let mut inserted = vec![", async () => {".to_string()];
    for l in &body_lines {
        inserted.push(if l.trim().is_empty() { String::new() } else { format!("{body_indent}{l}") });
    }
    inserted.push(format!("{indent}}}"));
    let before = &src[..insert_at];
    let text = format!("{before}{}{}", inserted.join("\n"), &src[insert_at..]);
    let call_line = before.matches('\n').count() as u32 + 1;
    Some(Spliced {
        text,
        inserted_at_line: call_line + 1,
        inserted_lines: inserted.len() as u32 - 1,
        body_lines: body_lines.len() as u32,
        body_indent: body_indent.chars().count(),
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct FillDiagnostic {
    pub line: u32,
    pub column: u32,
    pub message: String,
    /// Inside the spliced fill body: `line` is then the FILL FILE's line (1-based);
    /// otherwise the DRAFT's (recorded script's) line.
    pub in_fill: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FillRefusal {
    /// No such hole in the recorded script, or it already has a body.
    HoleNotFound,
    /// The effective script does not compile.
    Compile(Vec<FillDiagnostic>),
    /// A site-id invariant broke: a host fault, never the model's.
    IdsUnstable(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FillPlan {
    pub hole_id: String,
    pub effective_script: String,
    /// Script hash of the effective script (`TsFrontEnd::compile`).
    pub script_hash: String,
    pub new_sites: SiteTable,
    /// Names of the holes of the effective script that are still open, in source order.
    pub open_holes: Vec<String>,
}

/// The fill service's checks: locate, splice, compile, then the two id checks.
pub fn plan_fill(recorded_script: &str, hole_site_id: &str, body: &str) -> Result<FillPlan, FillRefusal> {
    let old_table = collect_sites(recorded_script).map_err(|_| FillRefusal::HoleNotFound)?;
    if old_table.get(hole_site_id).is_none() {
        return Err(FillRefusal::HoleNotFound);
    }
    let sp = splice_hole_body(recorded_script, hole_site_id, body).ok_or(FillRefusal::HoleNotFound)?;
    let (js, diags, hash) = TsFrontEnd::compile(&sp.text);
    if js.is_none() || !diags.is_empty() {
        let first = sp.inserted_at_line;
        let last = first + sp.body_lines - 1;
        let mapped = diags
            .into_iter()
            .map(|d| {
                if d.line >= first && d.line <= last {
                    // inside the spliced body: fill-file coordinates (indent removed)
                    FillDiagnostic { line: d.line - first + 1, column: d.column.saturating_sub(sp.body_indent as u32).max(1), message: d.message, in_fill: true }
                } else if d.line > last {
                    // after the splice (the closing-brace line included): the draft's line
                    FillDiagnostic { line: d.line.saturating_sub(sp.inserted_lines).max(1), column: d.column, message: d.message, in_fill: false }
                } else {
                    FillDiagnostic { line: d.line, column: d.column, message: d.message, in_fill: false }
                }
            })
            .collect();
        return Err(FillRefusal::Compile(mapped));
    }
    let new_table = collect_sites(&sp.text).map_err(|d| FillRefusal::IdsUnstable(d.message))?;
    check_site_stability(&old_table, &new_table, hole_site_id, sp.inserted_at_line, sp.inserted_lines)?;
    let open_holes = scan_holes(&sp.text).map(|hs| hs.into_iter().filter(|h| !h.has_body).map(|h| h.name).collect()).unwrap_or_default();
    Ok(FillPlan { hole_id: hole_site_id.to_string(), effective_script: sp.text, script_hash: hash, new_sites: new_table, open_holes })
}

/// `checkSiteStability`: every id of `old` exists in `new`, at the same position or, when at or
/// after the line the last argument ends on, shifted by `inserted_lines` (a site on that very line
/// keeps its line; only lines are compared there). Every new id was written by this fill: it
/// carries `<filled>/`, or its owner is a hole whose `fill` chain leads to `filled`.
pub fn check_site_stability(old: &SiteTable, new: &SiteTable, filled: &str, inserted_at_line: u32, inserted_lines: u32) -> Result<(), FillRefusal> {
    let paren_line = inserted_at_line.saturating_sub(1);
    for o in &old.sites {
        let Some(n) = new.get(&o.id) else {
            return Err(FillRefusal::IdsUnstable(format!("site {} vanished after the fill", o.id)));
        };
        let shifted = o.line >= paren_line;
        let expected = if shifted { o.line + inserted_lines } else { o.line };
        let same_line = n.line == expected || (o.line == paren_line && n.line == o.line);
        let same_col = o.line == paren_line || n.column == o.column;
        if !same_line || !same_col {
            return Err(FillRefusal::IdsUnstable(format!("site {} moved from {}:{} to {}:{} (expected line {})", o.id, o.line, o.column, n.line, n.column, expected)));
        }
    }
    let known: HashSet<&str> = old.sites.iter().map(|s| s.id.as_str()).collect();
    let fill_of: BTreeMap<&str, Option<&str>> = new.sites.iter().filter(|s| s.kind == "hole").map(|s| (s.id.as_str(), s.fill.as_deref())).collect();
    let written_by_fill = |hole_id: &str| -> bool {
        let mut cur: Option<&str> = Some(hole_id);
        let mut hops = 0;
        while let Some(c) = cur {
            if c == filled {
                return true;
            }
            hops += 1;
            if hops > 64 {
                return false;
            }
            cur = fill_of.get(c).copied().flatten();
        }
        false
    };
    for n in &new.sites {
        if known.contains(n.id.as_str()) {
            continue;
        }
        let owner = n.id.split('/').next().filter(|_| n.id.contains('/')).unwrap_or(n.id.as_str());
        if !written_by_fill(owner) {
            return Err(FillRefusal::IdsUnstable(format!("site {} appeared outside the fill of {}", n.id, filled)));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// rule 9012 (lexical subset)
// ---------------------------------------------------------------------------

pub const HOLE_CODE: i64 = 9012;
pub const HOLE_NAME_MAX_CHARS: usize = 128;

#[derive(Debug, Clone, PartialEq)]
pub struct HoleDiagnostic {
    pub code: i64,
    pub line: u32,
    pub column: u32,
    pub message: String,
}

const TYPE_MESSAGE: &str = "hole() needs an explicit type argument (hole<Plan>(...)): the type is the contract the fill is compiled against, and an inferred unknown is no contract. Write what the rest of the script needs from the hole.";
const NAME_LITERAL_MESSAGE: &str = "hole()'s name must be a compile-time string literal: it is the hole's phase name and the identity every surface shows (the station, the notification, the fill file). Write it inline.";
const NAME_EMPTY_MESSAGE: &str = "hole(\"\") has no name to show. Give the gap a word in the user's language (\"\u{51b3}\u{5b9a}\u{5206}\u{7ec4}\", \"choose the plan\"); it labels the station and the notification.";
const AWAIT_MESSAGE: &str = "hole() must be awaited where it is called (await hole<T>(...) or return await hole<T>(...)): the script must not run past a gap that has no value yet.";

/// Rule 9012 for what the lexer can see: explicit type argument, literal non-empty name of at
/// most 128 characters, unique among holes and `phase()` markers (id collisions included), awaited
/// call. Fan-out callbacks, late bindings and non-inline bodies need the checker and are not
/// covered.
pub fn hole_diagnostics(src: &str) -> Result<Vec<HoleDiagnostic>, crate::service::Diagnostic> {
    let tokens = lex(src)?;
    let holes = scan_holes_tokens(&tokens, src);
    let mut out = vec![];
    let mut push = |loc: (u32, u32), message: String| out.push(HoleDiagnostic { code: HOLE_CODE, line: loc.0, column: loc.1, message });
    // markers first: a hole sharing a marker's name is reported whatever the order
    let mut seen: HashMap<String, &'static str> = HashMap::new();
    for i in 0..tokens.len().saturating_sub(2) {
        if is_ident(&tokens[i], "phase") && is_punct(&tokens[i + 1], "(") && !(i > 0 && is_punct(&tokens[i - 1], ".")) {
            if let Tok::Str(raw) = &tokens[i + 2].tok {
                if let Some(n) = str_literal_value(raw) {
                    let n = n.trim().to_string();
                    if !n.is_empty() {
                        seen.insert(n, "marker");
                    }
                }
            }
        }
    }
    let mut id_owner: HashMap<String, String> = HashMap::new();
    for h in &holes {
        if !h.has_type_arg {
            push((h.line, h.column), TYPE_MESSAGE.to_string());
        }
        if !h.name_is_literal {
            push(h.name_loc, NAME_LITERAL_MESSAGE.to_string());
        } else if h.name.trim().is_empty() {
            push(h.name_loc, NAME_EMPTY_MESSAGE.to_string());
        } else if h.name.chars().count() > HOLE_NAME_MAX_CHARS {
            push(h.name_loc, format!("hole()'s name is longer than {HOLE_NAME_MAX_CHARS} characters; a phase name is a label, not a paragraph."));
        } else {
            let name = h.name.trim().to_string();
            if let Some(other) = seen.get(&name) {
                let m = if *other == "hole" {
                    format!("two holes are named \"{name}\"; a hole's name is its identity and must be unique among the script's holes and phase markers.")
                } else {
                    format!("hole \"{name}\" shares its name with a phase(\"{name}\") marker; a hole is a phase of its own, so the name must be unique among holes and markers.")
                };
                push(h.name_loc, m);
            } else {
                seen.insert(name.clone(), "hole");
                match id_owner.get(&h.site_id) {
                    Some(owner) if *owner != name => push(h.name_loc, format!("hole \"{name}\" and hole \"{owner}\" hash to the same site id; rename one of them (any change to the name gives it a new id).")),
                    _ => {
                        id_owner.insert(h.site_id.clone(), name);
                    }
                }
            }
        }
        if !h.awaited {
            push((h.line, h.column), AWAIT_MESSAGE.to_string());
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// run snapshot projection
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum HoleEvent {
    Reached { site_id: String, name: String, at: u64 },
    Filled { site_id: String, filled_at: u64, filled_by: Option<String> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct HoleEntry {
    pub site_id: String,
    /// The n-th time this site was reached (1-based).
    pub ordinal: u32,
    pub name: String,
    pub type_text: String,
    /// `"waiting"` | `"filled"`.
    pub state: &'static str,
    pub since: Option<u64>,
    pub filled_at: Option<u64>,
    pub filled_by: Option<String>,
    /// Draft line of the hole call, and the phase names before / after it (notification copy).
    pub line: Option<u32>,
    pub before: Option<String>,
    pub after: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct HoleMeta {
    pub line: Option<u32>,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// `holes` of the run snapshot, projected from `hole-reached` / `hole-filled` events plus the
/// engine's parked set: after a process death nothing is parked, so an unfilled hole is NOT
/// reported waiting. `types` maps site id to its type text (from the script scan).
pub fn project_holes(events: &[HoleEvent], parked: &HashSet<String>, types: &HashMap<String, String>, meta: &HashMap<String, HoleMeta>) -> Vec<HoleEntry> {
    let mut order: Vec<String> = vec![];
    let mut by: HashMap<String, HoleEntry> = HashMap::new();
    for e in events {
        match e {
            HoleEvent::Reached { site_id, name, at } => {
                if let Some(en) = by.get_mut(site_id) {
                    en.ordinal += 1;
                    if en.state == "waiting" {
                        en.since = Some(*at);
                    }
                } else {
                    order.push(site_id.clone());
                    by.insert(
                        site_id.clone(),
                        HoleEntry { site_id: site_id.clone(), ordinal: 1, name: name.clone(), type_text: types.get(site_id).cloned().unwrap_or_default(), state: "waiting", since: Some(*at), filled_at: None, filled_by: None, line: meta.get(site_id).and_then(|m| m.line), before: meta.get(site_id).and_then(|m| m.before.clone()), after: meta.get(site_id).and_then(|m| m.after.clone()) },
                    );
                }
            }
            HoleEvent::Filled { site_id, filled_at, filled_by } => {
                if let Some(en) = by.get_mut(site_id) {
                    en.state = "filled";
                    en.filled_at = Some(*filled_at);
                    en.filled_by = filled_by.clone();
                }
            }
        }
    }
    order
        .into_iter()
        .filter_map(|id| by.remove(&id))
        .filter(|e| e.state == "filled" || parked.contains(&e.site_id))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: &str = "const a = agent(\"x\");\nconst v = await hole<string>(\"decide groups\", \"how to group\");\nawait a.ask(\"go\");\n";

    #[test]
    fn hole_id_is_name_keyed_fnv1a() {
        // FNV-1a 32 of "a" is e40c292c
        assert_eq!(hole_site_id("a"), "hole#e40c292c");
        assert_eq!(hole_site_id("  a  "), "hole#e40c292c");
        assert_eq!(hole_site_id("decide groups").len(), "hole#".len() + 8);
    }

    #[test]
    fn scan_reads_name_type_prompt_and_spans() {
        let hs = scan_holes(S).unwrap();
        assert_eq!(hs.len(), 1);
        let h = &hs[0];
        assert_eq!(h.name, "decide groups");
        assert_eq!(h.type_text, "string");
        assert!(h.has_prompt && !h.has_body);
        assert_eq!(h.site_id, hole_site_id("decide groups"));
        assert_eq!(&S[h.last_arg_end.unwrap() - 14..h.last_arg_end.unwrap()], "\"how to group\"");
        let g = scan_holes("await hole<Record<string, number[]>>(\"n\")").unwrap();
        assert_eq!(g[0].type_text, "Record<string, number[]>");
        assert!(!g[0].has_prompt);
    }

    #[test]
    fn splice_appends_body_after_last_arg_with_call_indent() {
        let id = hole_site_id("decide groups");
        let sp = splice_hole_body(S, &id, "return \"g\";").unwrap();
        // inserted right after the END of the last argument, closing brace at the call's indent
        assert!(sp.text.contains("\"how to group\", async () => {\n  return \"g\";\n});\nawait a.ask"));
        assert_eq!(sp.inserted_at_line, 3);
        assert_eq!(sp.inserted_lines, 2);
        assert_eq!(sp.text.lines().nth(2).unwrap(), "  return \"g\";");
        // indented call: body +2, brace at the call indent; blank body lines stay empty; trailing newline dropped
        let src = "async function f() {\n    const v = await hole<number>(\"n\");\n}\n";
        let sp = splice_hole_body(src, &hole_site_id("n"), "const a = 1;\n\nreturn a;\n").unwrap();
        assert_eq!(sp.text, "async function f() {\n    const v = await hole<number>(\"n\", async () => {\n      const a = 1;\n\n      return a;\n    });\n}\n");
        assert_eq!((sp.inserted_at_line, sp.inserted_lines, sp.body_lines), (3, 4, 3));
        // a trailing comma after the last arg stays as a comma gap; comments before `)` stay
        let t = "await hole<T>(\n  \"n\",\n  `p`,\n);";
        let sp = splice_hole_body(t, &hole_site_id("n"), "return 1;").unwrap();
        assert!(sp.text.contains("`p`, async () => {\n  return 1;\n},\n);"));
        let c = "await hole<T>(\"n\" /* why */);";
        assert!(splice_hole_body(c, &hole_site_id("n"), "return 1;").unwrap().text.contains("\"n\", async () => {\n  return 1;\n} /* why */);"));
        // unknown hole / already filled / no arguments
        assert!(splice_hole_body(S, "hole#00000000", "x").is_none());
        let filled = splice_hole_body(S, &id, "return 1;").unwrap().text;
        assert!(splice_hole_body(&filled, &id, "x").is_none());
        assert!(splice_hole_body("await hole<T>();", &hole_site_id(""), "x").is_none());
    }

    #[test]
    fn overloads_body_in_second_or_third_position() {
        let hs = scan_holes("await hole<T>(\"a\", async () => { return 1; });\nawait hole<T>(\"b\", `p`, async () => { return 2; });\nawait hole<T>(\"c\", `p`);").unwrap();
        assert_eq!(hs.iter().map(|h| (h.has_prompt, h.has_body)).collect::<Vec<_>>(), vec![(false, true), (true, true), (true, false)]);
    }

    #[test]
    fn rule_9012_lexical_subset() {
        let src = "await hole(\"a\");\nhole<T>(\"a\", `p`);\nawait hole<T>(\"\");\nphase(\"m\");\nawait hole<T>(\"m\");\nconst n = \"x\";\nawait hole<T>(n);";
        let d = hole_diagnostics(src).unwrap();
        let msgs: Vec<&str> = d.iter().map(|x| x.message.as_str()).collect();
        assert!(msgs.iter().any(|m| m.starts_with("hole() needs an explicit type argument")));
        assert!(msgs.iter().any(|m| m.starts_with("hole() must be awaited")));
        assert!(msgs.iter().any(|m| m.starts_with("two holes are named \"a\"")));
        assert!(msgs.iter().any(|m| m.starts_with("hole(\"\") has no name to show")));
        assert!(msgs.iter().any(|m| m.contains("shares its name with a phase(\"m\") marker")));
        assert!(msgs.iter().any(|m| m.starts_with("hole()'s name must be a compile-time string literal")));
        assert!(d.iter().all(|x| x.code == 9012));
        assert!(hole_diagnostics(S).unwrap().is_empty());
    }

    #[test]
    fn site_table_ids_per_kind_and_prefixed_inside_a_filled_body() {
        let t = collect_sites(S).unwrap();
        let ids: Vec<_> = t.sites.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids[0], "actor#1");
        assert_eq!(ids[1], hole_site_id("decide groups"));
        assert_eq!(ids[2], "ask#1");
        let sp = splice_hole_body(S, &hole_site_id("decide groups"), "const b = agent(\"y\");\nreturn await b.ask(\"q\");").unwrap();
        let t2 = collect_sites(&sp.text).unwrap();
        let ids2: Vec<_> = t2.sites.iter().map(|s| s.id.clone()).collect();
        let h = hole_site_id("decide groups");
        assert!(ids2.contains(&format!("{h}/actor#1")) && ids2.contains(&format!("{h}/ask#1")));
        // the outer counters never see the body: the later ask keeps ask#1
        assert!(ids2.contains(&"ask#1".to_string()));
        assert!(!ids2.contains(&"actor#2".to_string()));
    }

    #[test]
    fn plan_fill_clean_fill_passes_the_id_checks_and_lists_open_tail_holes() {
        let body = "const b = agent(\"y\");\nconst next = await hole<string>(\"next step\", \"what next\");\nreturn next;";
        let p = plan_fill(S, &hole_site_id("decide groups"), body).unwrap();
        assert_eq!(p.open_holes, vec!["next step".to_string()]);
        assert!(!p.script_hash.is_empty());
        let nested = p.new_sites.get(&hole_site_id("next step")).unwrap();
        assert_eq!(nested.fill.as_deref(), Some(hole_site_id("decide groups").as_str()));
    }

    #[test]
    fn plan_fill_refusals() {
        assert_eq!(plan_fill(S, "hole#00000000", "x"), Err(FillRefusal::HoleNotFound));
        // compile failure in the body maps to the fill file's line
        let r = plan_fill(S, &hole_site_id("decide groups"), "const ok = 1;\nconst r = await a.ask<Missing>(\"q\");");
        match r {
            Err(FillRefusal::Compile(ds)) => assert!(ds.iter().any(|d| d.in_fill)),
            other => panic!("expected compile refusal, got {other:?}"),
        }
    }

    #[test]
    fn stability_check_flags_vanished_moved_and_unwritten_ids() {
        let id = hole_site_id("decide groups");
        let old = collect_sites(S).unwrap();
        let sp = splice_hole_body(S, &id, "return \"g\";").unwrap();
        let new = collect_sites(&sp.text).unwrap();
        let chk = |n: &SiteTable| check_site_stability(&old, n, &id, sp.inserted_at_line, sp.inserted_lines);
        assert!(chk(&new).is_ok());
        let mut bad = new.clone();
        bad.sites.retain(|s| s.id != "ask#1");
        assert_eq!(chk(&bad), Err(FillRefusal::IdsUnstable("site ask#1 vanished after the fill".into())));
        let mut extra = new.clone();
        extra.sites.push(Site { id: "ask#9".into(), kind: "ask", line: 9, column: 1, fill: None });
        assert_eq!(chk(&extra), Err(FillRefusal::IdsUnstable(format!("site ask#9 appeared outside the fill of {id}"))));
        let mut moved = new.clone();
        moved.sites.iter_mut().find(|s| s.id == "ask#1").unwrap().line += 1;
        assert!(matches!(chk(&moved), Err(FillRefusal::IdsUnstable(m)) if m.starts_with("site ask#1 moved from 3:9 to ")));
    }

    #[test]
    fn projection_hides_unparked_unfilled_holes() {
        let ev = vec![
            HoleEvent::Reached { site_id: "hole#a".into(), name: "A".into(), at: 1 },
            HoleEvent::Reached { site_id: "hole#b".into(), name: "B".into(), at: 2 },
            HoleEvent::Reached { site_id: "hole#c".into(), name: "C".into(), at: 3 },
            HoleEvent::Filled { site_id: "hole#a".into(), filled_at: 5, filled_by: Some("s1".into()) },
            HoleEvent::Reached { site_id: "hole#b".into(), name: "B".into(), at: 6 },
        ];
        let parked: HashSet<String> = ["hole#b".to_string()].into();
        let types: HashMap<String, String> = [("hole#a".to_string(), "Verdict".to_string())].into();
        let out = project_holes(&ev, &parked, &types, &HashMap::new());
        assert_eq!(out.len(), 2); // c is neither parked nor filled
        assert_eq!((out[0].site_id.as_str(), out[0].state, out[0].type_text.as_str(), out[0].filled_by.as_deref()), ("hole#a", "filled", "Verdict", Some("s1")));
        assert_eq!((out[1].site_id.as_str(), out[1].state, out[1].ordinal, out[1].since), ("hole#b", "waiting", 2, Some(6)));
    }
}
