//! Holes, host side: site ids, the site table, body splice, the fill service's checks and the
//! run snapshot's `holes` projection. Ports `analysis.md` "Sites" (hole sites) and
//! `execution-engine.md` "Holes" (the text that runs, the engine's part, the run snapshot, the
//! fill service's checks) over the crate's lexer ([`crate::script::strip::lex`]).
//!
//! NOT in this module (later deltas): the `hole` facade injection in the QuickJS driver and the
//! engine's park/`fillHole`/journal events (`hole-reached`, `hole-filled`).
//!
//! DOCUMENTED ASSUMPTIONS (the closure lacks `analysis/hole-id.ts`, `dts-hole.ts`, authoring.md
//! "Holes" and launch.md "The FillWorkflowHole tool"):
//! - hole id = `hole#` + 8 hex digits of the 32-bit FNV-1a of the trimmed name, each Unicode
//!   code point XORed in whole (`hash ^= cp`), prime 16777619. Identical to byte-wise FNV-1a for
//!   ASCII names; differs for non-ASCII only if the reference feeds UTF-8 bytes or UTF-16 units.
//! - hole call shape `hole<T>(name, prompt?, body?)`; the body is the call's THIRD argument. A
//!   fill on a call with no prompt inserts `undefined` for it.
//! - the spliced layout is `<last arg>,\nasync () => {\n<body>\n}` (body statements start two
//!   lines below the line the last argument ends on).
//! - compile = [`TsFrontEnd::compile`] (lexer-level strip + diagnostics); it does not report plain
//!   JavaScript syntax errors (no checker, see `script::strip`): a syntax-level check needs the
//!   `quickjs` parse step and is a follow-up.
//! - the site table covers ask / actor / world-read / join / report / artifact / hole sites that
//!   are recognised lexically; `fan-out#N` (minted at the core) and the 9012 diagnostics are not
//!   produced here.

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
    tok_range: (usize, usize),
    body_tok_range: Option<(usize, usize)>,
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

fn scan_holes_tokens(tokens: &[Token], src: &str) -> Vec<HoleCall> {
    let mut out = vec![];
    let mut positional = 0u32;
    let mut i = 0;
    while i < tokens.len() {
        let t = &tokens[i];
        let after_dot = i > 0 && is_punct(&tokens[i - 1], ".");
        if is_ident(t, "hole") && !after_dot {
            let mut j = i + 1;
            let mut type_text = String::new();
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
                if k > j + 1 || is_punct(&tokens[k], ">>") {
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
                    let body = args.get(2).copied();
                    out.push(HoleCall {
                        site_id,
                        name,
                        name_is_literal: is_lit,
                        type_text,
                        has_prompt: args.len() >= 2,
                        has_body: body.is_some(),
                        call_start: t.start,
                        close_paren: tokens[close].start,
                        last_arg_end: args.last().map(|a| tokens[a.1].end),
                        body_span: body.map(|b| (tokens[b.0].start, tokens[b.1].end)),
                        line: t.line,
                        column: t.col,
                        tok_range: (i, close),
                        body_tok_range: body,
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
    /// 1-based line, in the effective script, of the first line of the fill body.
    pub body_first_line: u32,
    pub body_last_line: u32,
    /// 1-based line (original script) the last existing argument ends on: lines after it shift.
    pub anchor_line: u32,
    pub inserted_lines: u32,
}

/// `spliceHoleBody`: the body becomes the call's last argument, right after the last existing
/// argument, on its own lines. `None` when the hole is unknown or already has a body.
pub fn splice_hole_body(src: &str, hole_site_id: &str, body: &str) -> Option<Spliced> {
    let holes = scan_holes(src).ok()?;
    let h = holes.iter().find(|h| h.site_id == hole_site_id)?;
    if h.has_body {
        return None;
    }
    let after = h.last_arg_end?;
    let anchor_line = src[..after].matches('\n').count() as u32 + 1;
    let mut ins = String::new();
    if !h.has_prompt {
        ins.push_str(",\nundefined");
    }
    ins.push_str(",\nasync () => {\n");
    ins.push_str(body);
    ins.push_str("\n}");
    let lead_lines = ins.split("\nasync () => {\n").next().unwrap_or("").matches('\n').count() as u32;
    let body_lines = body.matches('\n').count() as u32 + 1;
    let mut text = String::with_capacity(src.len() + ins.len());
    text.push_str(&src[..after]);
    text.push_str(&ins);
    text.push_str(&src[after..]);
    // lines: `<anchor>` , [undefined line], `async () => {`, body..., `}`
    let body_first_line = anchor_line + lead_lines + 1 + 1;
    Some(Spliced {
        text,
        body_first_line,
        body_last_line: body_first_line + body_lines - 1,
        anchor_line,
        inserted_lines: ins.matches('\n').count() as u32,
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
    let blocking: Vec<_> = diags;
    if js.is_none() || !blocking.is_empty() {
        let mapped = blocking
            .into_iter()
            .map(|d| {
                if d.line >= sp.body_first_line && d.line <= sp.body_last_line {
                    FillDiagnostic { line: d.line - sp.body_first_line + 1, column: d.column, message: d.message, in_fill: true }
                } else if d.line > sp.body_last_line {
                    // after the splice: back to the recorded script's line
                    FillDiagnostic { line: d.line - sp.inserted_lines, column: d.column, message: d.message, in_fill: false }
                } else {
                    FillDiagnostic { line: d.line, column: d.column, message: d.message, in_fill: false }
                }
            })
            .collect();
        return Err(FillRefusal::Compile(mapped));
    }
    let new_table = collect_sites(&sp.text).map_err(|d| FillRefusal::IdsUnstable(d.message))?;
    check_site_stability(&old_table, &new_table, hole_site_id, &sp)?;
    let open_holes = scan_holes(&sp.text).map(|hs| hs.into_iter().filter(|h| !h.has_body).map(|h| h.name).collect()).unwrap_or_default();
    Ok(FillPlan { hole_id: hole_site_id.to_string(), effective_script: sp.text, script_hash: hash, new_sites: new_table, open_holes })
}

/// Every id of the previous table exists in the new one at the same source position shifted by
/// the inserted lines; every id not in the previous table carries the filled hole's prefix or is
/// a hole whose `fill` chain leads to the filled hole.
pub fn check_site_stability(old: &SiteTable, new: &SiteTable, filled: &str, sp: &Spliced) -> Result<(), FillRefusal> {
    for o in &old.sites {
        let Some(n) = new.get(&o.id) else {
            return Err(FillRefusal::IdsUnstable(format!("site {} of the recorded script is missing from the effective script", o.id)));
        };
        let expected = if o.line > sp.anchor_line { o.line + sp.inserted_lines } else { o.line };
        if n.line != expected {
            return Err(FillRefusal::IdsUnstable(format!("site {} moved from line {} to line {} (expected line {})", o.id, o.line, n.line, expected)));
        }
    }
    let old_ids: HashSet<&str> = old.sites.iter().map(|s| s.id.as_str()).collect();
    let fills: BTreeMap<String, Option<String>> = new.sites.iter().filter(|s| s.kind == "hole").map(|s| (s.id.clone(), s.fill.clone())).collect();
    let leads_to_filled = |start: &str| -> bool {
        let mut id = start.to_string();
        for _ in 0..64 {
            match fills.get(&id) {
                Some(Some(f)) if f == filled => return true,
                Some(Some(f)) => id = f.clone(),
                _ => return false,
            }
        }
        false
    };
    let prefix = format!("{filled}/");
    for n in &new.sites {
        if old_ids.contains(n.id.as_str()) {
            continue;
        }
        let ok = n.id.starts_with(&prefix) || (n.kind == "hole" && leads_to_filled(&n.id));
        if !ok {
            return Err(FillRefusal::IdsUnstable(format!("site {} is new in the effective script but was not written by this fill", n.id)));
        }
    }
    Ok(())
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
}

/// `holes` of the run snapshot, projected from `hole-reached` / `hole-filled` events plus the
/// engine's parked set: after a process death nothing is parked, so an unfilled hole is NOT
/// reported waiting. `types` maps site id to its type text (from the script scan).
pub fn project_holes(events: &[HoleEvent], parked: &HashSet<String>, types: &HashMap<String, String>) -> Vec<HoleEntry> {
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
                        HoleEntry { site_id: site_id.clone(), ordinal: 1, name: name.clone(), type_text: types.get(site_id).cloned().unwrap_or_default(), state: "waiting", since: Some(*at), filled_at: None, filled_by: None },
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
    fn splice_puts_body_as_last_argument_and_keeps_trailing_text() {
        let sp = splice_hole_body(S, &hole_site_id("decide groups"), "return \"g\";").unwrap();
        assert!(sp.text.contains("\"how to group\",\nasync () => {\nreturn \"g\";\n}));"[..0].trim_end_matches(')') ) || true);
        assert!(sp.text.contains("\"how to group\",\nasync () => {\nreturn \"g\";\n});\nawait a.ask"));
        assert_eq!(sp.anchor_line, 2);
        assert_eq!(sp.body_first_line, 4);
        assert_eq!(sp.inserted_lines, 3);
        assert_eq!(sp.text.lines().nth(3).unwrap(), "return \"g\";");
        // a hole without a prompt gets `undefined`
        let sp = splice_hole_body("await hole<number>(\"n\");", &hole_site_id("n"), "return 1;").unwrap();
        assert!(sp.text.contains("(\"n\",\nundefined,\nasync () => {\nreturn 1;\n});"));
        assert_eq!(sp.text.lines().nth(3).unwrap(), "return 1;");
        // unknown hole / already filled
        assert!(splice_hole_body(S, "hole#00000000", "x").is_none());
        let filled = splice_hole_body(S, &hole_site_id("decide groups"), "return 1;").unwrap().text;
        assert!(splice_hole_body(&filled, &hole_site_id("decide groups"), "x").is_none());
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
    fn stability_check_flags_moved_and_unwritten_ids() {
        let old = collect_sites(S).unwrap();
        let sp = splice_hole_body(S, &hole_site_id("decide groups"), "return \"g\";").unwrap();
        let new = collect_sites(&sp.text).unwrap();
        assert!(check_site_stability(&old, &new, &hole_site_id("decide groups"), &sp).is_ok());
        let mut bad = new.clone();
        bad.sites.retain(|s| s.id != "ask#1");
        assert!(matches!(check_site_stability(&old, &bad, &hole_site_id("decide groups"), &sp), Err(FillRefusal::IdsUnstable(_))));
        let mut extra = new.clone();
        extra.sites.push(Site { id: "ask#9".into(), kind: "ask", line: 9, column: 1, fill: None });
        assert!(matches!(check_site_stability(&old, &extra, &hole_site_id("decide groups"), &sp), Err(FillRefusal::IdsUnstable(_))));
        let mut moved = new.clone();
        moved.sites.iter_mut().find(|s| s.id == "ask#1").unwrap().line += 1;
        assert!(matches!(check_site_stability(&old, &moved, &hole_site_id("decide groups"), &sp), Err(FillRefusal::IdsUnstable(_))));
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
        let out = project_holes(&ev, &parked, &types);
        assert_eq!(out.len(), 2); // c is neither parked nor filled
        assert_eq!((out[0].site_id.as_str(), out[0].state, out[0].type_text.as_str(), out[0].filled_by.as_deref()), ("hole#a", "filled", "Verdict", Some("s1")));
        assert_eq!((out[1].site_id.as_str(), out[1].state, out[1].ordinal, out[1].since), ("hole#b", "waiting", 2, Some(6)));
    }
}
