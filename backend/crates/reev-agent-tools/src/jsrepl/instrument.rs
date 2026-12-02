//! Port of `core/src/repl/instrument.ts` (route B: top-level bindings persist across `js` calls).
//!
//! The session wraps each cell in `(async () => { ... })()` for top-level await, which would
//! capture top-level `const`/`let`/`var`/`function`/`class` in the IIFE's local scope. The
//! instrumenter appends `globalThis.<name>=<name>;` after every top-level declaration so the
//! bindings land on the persistent context, and converts a trailing top-level expression
//! statement into `return (...)` so the cell's completion value comes back.
//!
//! Deviation (forced, documented): the reference parses with meriyah; there is no JS parser in
//! this crate (Android, no-Node), so statements are split by a conservative hand-written
//! scanner. On ANY construct the scanner cannot classify confidently it reports failure and the
//! caller falls back to the un-instrumented code — the exact fallback the reference takes on a
//! parse error (top-level const/let then do not persist, but the cell still executes). Offsets
//! are internal only (slice + rejoin), so they are byte offsets; no UTF-16 conversion arises.

/// TS `rewriteDynamicImportsForRepl`: rewrite call-form dynamic `import(...)` to the injected
/// `importModule(...)`. Strings, comments, template literals, `import.meta`, member access
/// (`.import(`) and static `import` declarations are untouched. On scanner doubt the code is
/// returned unchanged (reference: parse failure → original code).
pub fn rewrite_dynamic_imports_for_repl(code: &str) -> String {
    let tokens = match scan_tokens(code) {
        Some(t) => t,
        None => return code.to_string(),
    };
    let mut out = String::with_capacity(code.len());
    let mut cursor = 0usize;
    for (i, tok) in tokens.iter().enumerate() {
        if tok.kind != TokKind::Ident || tok.text(code) != "import" {
            continue;
        }
        // import.meta is not a call.
        let next = tokens.get(i + 1);
        let is_call = matches!(next, Some(n) if n.kind == TokKind::Punct && n.text(code) == "(");
        if !is_call {
            continue;
        }
        // member access `.import(` is a plain method call.
        let prev = tokens.iter().take(i).next_back();
        if matches!(prev, Some(p) if p.kind == TokKind::Punct && p.text(code) == ".") {
            continue;
        }
        out.push_str(&code[cursor..tok.start]);
        out.push_str("importModule");
        cursor = tok.end;
    }
    out.push_str(&code[cursor..]);
    out
}

/// TS `instrumentForContextPersistence` (including the caller's parse-failure fallback):
/// returns the instrumented code, or the input unchanged when the scanner cannot classify it.
pub fn instrument_for_context_persistence(code: &str) -> String {
    match try_instrument(code) {
        Some(s) => s,
        None => code.to_string(),
    }
}

/// TS `collectTopLevelBindingNames`: unique names declared by top-level declaration statements.
pub fn collect_top_level_binding_names(code: &str) -> Option<Vec<String>> {
    let stmts = split_top_level(code)?;
    let mut names: Vec<String> = vec![];
    for st in &stmts {
        for n in statement_binding_names(code, st)? {
            if !names.contains(&n) {
                names.push(n);
            }
        }
    }
    Some(names)
}

fn try_instrument(code: &str) -> Option<String> {
    let stmts = split_top_level(code)?;
    if stmts.is_empty() {
        return Some(code.to_string());
    }
    let mut out = String::with_capacity(code.len() + 64);
    let mut cursor = 0usize;
    let last = stmts.len() - 1;
    for (i, st) in stmts.iter().enumerate() {
        if i == last && is_expression_statement(code, st) {
            // TS: code.slice(stmtStart, stmtEnd).replace(/;\s*$/, ""), then `return (expr);`,
            // preserving trivia before the statement.
            out.push_str(&code[cursor..st.start]);
            let mut expr = &code[st.start..st.end];
            // strip one trailing `;` plus trailing whitespace (reference regex /;\s*$/).
            let trimmed = expr.trim_end();
            if let Some(stripped) = trimmed.strip_suffix(';') {
                expr = stripped;
            }
            out.push_str("return (");
            out.push_str(expr);
            out.push_str(");");
            cursor = st.end;
            continue;
        }
        out.push_str(&code[cursor..st.end]);
        cursor = st.end;
        let names = statement_binding_names(code, st)?;
        if !names.is_empty() {
            out.push(';');
            for n in names {
                out.push_str("globalThis.");
                out.push_str(&n);
                out.push('=');
                out.push_str(&n);
                out.push(';');
            }
        }
    }
    out.push_str(&code[cursor..]);
    Some(out)
}

// ---------- scanner ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TokKind {
    Ident,
    Num,
    Str,
    Template,
    Regex,
    Punct,
    /// newline run (significant for ASI splitting)
    Newline,
}

#[derive(Debug, Clone, Copy)]
struct Tok {
    kind: TokKind,
    start: usize,
    end: usize,
}

impl Tok {
    fn text<'a>(&self, code: &'a str) -> &'a str {
        &code[self.start..self.end]
    }
}

/// Tokenize JS, skipping whitespace (except newline markers) and comments. Returns None on
/// unterminated string/template/comment or stray bytes (→ caller falls back to raw code).
fn scan_tokens(code: &str) -> Option<Vec<Tok>> {
    let b = code.as_bytes();
    let mut toks = vec![];
    let mut i = 0usize;
    let mut newline_start: Option<usize> = None;
    // template literal interpolation depth stack: brace depth at each `${`.
    let mut template_stack: Vec<usize> = vec![];
    let mut depth = 0usize; // {} () [] combined nesting for template tracking only
    while i < b.len() {
        let c = b[i];
        match c {
            b' ' | b'\t' | b'\r' | 0x0b | 0x0c => i += 1,
            b'\n' => {
                if newline_start.is_none() {
                    newline_start = Some(i);
                }
                i += 1;
            }
            0xe2 => {
                // U+2028/U+2029 line separators (3 bytes E2 80 A8/A9)
                if b.get(i + 1) == Some(&0x80) && matches!(b.get(i + 2), Some(&0xa8) | Some(&0xa9)) {
                    if newline_start.is_none() {
                        newline_start = Some(i);
                    }
                    i += 3;
                } else {
                    // other BMP punctuation: treat as part of an identifier-ish run
                    let s = i;
                    i += 3;
                    toks.push(Tok { kind: TokKind::Ident, start: s, end: i });
                }
            }
            b'/' if b.get(i + 1) == Some(&b'/') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                i += 2;
                let mut closed = false;
                while i + 1 < b.len() {
                    if b[i] == b'*' && b[i + 1] == b'/' {
                        i += 2;
                        closed = true;
                        break;
                    }
                    i += 1;
                }
                if !closed {
                    return None;
                }
            }
            b'\'' | b'"' => {
                let s = i;
                i = scan_string(b, i, c)?;
                toks.push(Tok { kind: TokKind::Str, start: s, end: i });
            }
            b'`' => {
                let s = i;
                i = scan_template(b, i)?;
                // A template token ending in `${` opens an interpolation: count its brace
                // and record the depth the matching `}` returns to.
                if i >= 2 && &code[i - 2..i] == "${" {
                    depth += 1;
                    template_stack.push(depth - 1);
                }
                toks.push(Tok { kind: TokKind::Template, start: s, end: i });
            }
            _ => {
                if let Some(ns) = newline_start.take() {
                    toks.push(Tok { kind: TokKind::Newline, start: ns, end: i });
                }
                if c == b'_' || c == b'$' || c.is_ascii_alphabetic() || c >= 0x80 {
                    // identifier (non-ASCII runs treated as identifier text; JS allows most
                    // Unicode letters, and mis-grouping only affects keyword matching, which
                    // non-ASCII never satisfies)
                    let s = i;
                    i += 1;
                    while i < b.len()
                        && (b[i] == b'_'
                            || b[i] == b'$'
                            || b[i].is_ascii_alphanumeric()
                            || b[i] >= 0x80)
                    {
                        i += 1;
                    }
                    toks.push(Tok { kind: TokKind::Ident, start: s, end: i });
                } else if c.is_ascii_digit() {
                    let s = i;
                    i += 1;
                    while i < b.len()
                        && (b[i].is_ascii_alphanumeric() || b[i] == b'.' || b[i] == b'_')
                    {
                        i += 1;
                    }
                    toks.push(Tok { kind: TokKind::Num, start: s, end: i });
                } else if c == b'/' && regex_position(&toks, code) {
                    let s = i;
                    i = scan_regex(b, i)?;
                    toks.push(Tok { kind: TokKind::Regex, start: s, end: i });
                } else if is_punct(c) {
                    if c == b'{' || c == b'(' || c == b'[' {
                        depth += 1;
                    } else if c == b'}' || c == b')' || c == b']' {
                        depth = depth.saturating_sub(1);
                        // template interpolation close: `}` that returns to a `${` depth
                        if template_stack.last() == Some(&depth) {
                            // resume template scanning right after this `}`
                            let s = i + 1;
                            let e = scan_template_tail(b, i)?;
                            toks.push(Tok { kind: TokKind::Punct, start: i, end: i + 1 });
                            template_stack.pop();
                            if e > s {
                                // the tail may itself open another interpolation
                                if e >= 2 && &code[e - 2..e] == "${" {
                                    depth += 1;
                                    template_stack.push(depth - 1);
                                }
                                toks.push(Tok { kind: TokKind::Template, start: s, end: e });
                            }
                            i = e;
                            continue;
                        }
                    }
                    // merge multi-char operators we peek at (=>, ===, ..., etc.) as single
                    // puncts; splitting is harmless for our use, keep single bytes except a
                    // few that matter for prev-token logic (`.` `(` `)` `;` `,` `=` `:` `{` `}`)
                    toks.push(Tok { kind: TokKind::Punct, start: i, end: i + 1 });
                    i += 1;
                } else {
                    return None;
                }
            }
        }
    }
    if let Some(ns) = newline_start.take() {
        toks.push(Tok { kind: TokKind::Newline, start: ns, end: code.len() });
    }
    let _ = template_stack;
    Some(toks)
}

fn scan_string(b: &[u8], mut i: usize, quote: u8) -> Option<usize> {
    i += 1;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            c if c == quote => return Some(i + 1),
            b'\n' => return None, // unterminated
            _ => i += 1,
        }
    }
    None
}

/// Scan a template literal starting at the backquote. Stops at the closing backquote; if it
/// hits `${`, returns just after the `${` and the caller switches to normal scanning until the
/// matching `}` (handled via template_stack in scan_tokens).
fn scan_template(b: &[u8], mut i: usize) -> Option<usize> {
    i += 1;
    scan_template_body(b, i)
}

/// Continue a template after an interpolation's closing `}` (i points AT that `}`).
fn scan_template_tail(b: &[u8], i: usize) -> Option<usize> {
    scan_template_body(b, i + 1)
}

fn scan_template_body(b: &[u8], mut i: usize) -> Option<usize> {
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            b'`' => return Some(i + 1),
            b'$' if b.get(i + 1) == Some(&b'{') => return Some(i + 2),
            _ => i += 1,
        }
    }
    None
}

fn scan_regex(b: &[u8], mut i: usize) -> Option<usize> {
    i += 1;
    let mut in_class = false;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            b'[' => {
                in_class = true;
                i += 1;
            }
            b']' => {
                in_class = false;
                i += 1;
            }
            b'/' if !in_class => {
                i += 1;
                while i < b.len() && b[i].is_ascii_alphabetic() {
                    i += 1; // flags
                }
                return Some(i);
            }
            b'\n' => return None,
            _ => i += 1,
        }
    }
    None
}

/// Standard regex-vs-division heuristic: `/` opens a regex unless the previous significant
/// token could end an expression (identifier, number, string, template, regex, `)`, `]`, or
/// `}` treated conservatively as expression end after a block is the ambiguous case — we treat
/// `}` as expression-end only when it does not follow statement keywords; on doubt, NOT regex,
/// which only risks mis-splitting exotic `x\n/ab/` code → rare and still syntactically valid).
fn regex_position(toks: &[Tok], code: &str) -> bool {
    let prev = toks.iter().rev().find(|t| t.kind != TokKind::Newline);
    match prev {
        None => true,
        Some(p) => match p.kind {
            TokKind::Str | TokKind::Template | TokKind::Regex | TokKind::Num => false,
            TokKind::Ident => matches!(
                p.text(code),
                "return" | "throw" | "case" | "delete" | "void" | "typeof" | "instanceof"
                    | "in" | "of" | "new" | "yield" | "await" | "else" | "do"
            ),
            TokKind::Punct => !matches!(p.text(code), ")" | "]" | "}"),
            TokKind::Newline => true,
        },
    }
}

fn is_punct(c: u8) -> bool {
    matches!(
        c,
        b'{' | b'}' | b'(' | b')' | b'[' | b']' | b';' | b',' | b'.' | b':' | b'?' | b'='
            | b'+' | b'-' | b'*' | b'%' | b'&' | b'|' | b'^' | b'!' | b'~' | b'<' | b'>'
            | b'/' | b'@'
    )
}

// ---------- statement splitting ----------

#[derive(Debug, Clone, Copy)]
struct Stmt {
    start: usize,
    end: usize,
    /// token index range [first, after-last) in the token vector
    first_tok: usize,
    last_tok: usize,
}

/// Split code into top-level statements with ASI at newlines. None → caller falls back.
fn split_top_level(code: &str) -> Option<Vec<Stmt>> {
    let toks = scan_tokens(code)?;
    let mut stmts = vec![];
    let mut i = 0usize; // token cursor
    let n = toks.len();
    while i < n {
        // skip leading newlines
        while i < n && toks[i].kind == TokKind::Newline {
            i += 1;
        }
        if i >= n {
            break;
        }
        let start_tok = i;
        let start = toks[i].start;
        // statement head: decides whether a depth-0 `}` can terminate the statement
        // (block-bodied statements only; a `}` in `const {..} = ..` or `x = {..}` is a
        // pattern/object close, not a statement end).
        let head_block_bodied = is_block_bodied_head(&toks, i, code);
        let mut stack: Vec<u8> = vec![];
        let mut last_sig = i;
        // the first token is processed by the loop too (it may itself open a bracket)
        loop {
            if i >= n {
                break;
            }
            let t = toks[i];
            if t.kind == TokKind::Newline {
                // ASI: split if the statement-so-far is complete and the next significant
                // token cannot continue it.
                let next = (i + 1..n).find(|&j| toks[j].kind != TokKind::Newline);
                match next {
                    Some(j) if stack.is_empty() && can_end_stmt(&toks[last_sig], code)
                        && starts_new_stmt(&toks[j], code) =>
                    {
                        break;
                    }
                    _ => {
                        i += 1;
                        continue;
                    }
                }
            }
            if t.kind == TokKind::Template && t.text(code).ends_with("${") {
                // the interpolation's `{` lives inside the Template token
                stack.push(b'{');
                last_sig = i;
                i += 1;
                continue;
            }
            if t.kind == TokKind::Punct {
                match t.text(code).as_bytes() {
                    [c @ (b'{' | b'(' | b'[')] => stack.push(*c),
                    [b'}'] | [b')'] | [b']'] => {
                        let want = match t.text(code) {
                            "}" => b'{',
                            ")" => b'(',
                            _ => b'[',
                        };
                        if stack.pop() != Some(want) {
                            return None; // unbalanced / mismatched
                        }
                        last_sig = i;
                        i += 1;
                        if stack.is_empty() && t.text(code) == "}" && head_block_bodied {
                            // block-terminated statement may continue with
                            // else/catch/finally/while (do-while)
                            let next = (i..n).find(|&j| toks[j].kind != TokKind::Newline);
                            if let Some(j) = next {
                                let w = toks[j].text(code);
                                if toks[j].kind == TokKind::Ident
                                    && matches!(w, "else" | "catch" | "finally" | "while")
                                {
                                    continue;
                                }
                            }
                            break;
                        }
                        continue;
                    }
                    [b';'] if stack.is_empty() => {
                        last_sig = i;
                        i += 1;
                        break;
                    }
                    _ => {}
                }
            }
            last_sig = i;
            i += 1;
        }
        if !stack.is_empty() {
            return None; // unbalanced
        }
        stmts.push(Stmt { start, end: toks[last_sig].end, first_tok: start_tok, last_tok: last_sig });
    }
    Some(stmts)
}

/// Statement heads whose body is a bare `{}` block that terminates the statement:
/// function/class declarations, if/for/while/try/switch, async function, and the bare block
/// itself (first token `{`). Everything else (const/let/var, expressions, object literals)
/// must not end at a depth-0 `}`.
fn is_block_bodied_head(toks: &[Tok], first: usize, code: &str) -> bool {
    let t = &toks[first];
    if t.kind == TokKind::Punct {
        return t.text(code) == "{";
    }
    if t.kind != TokKind::Ident {
        return false;
    }
    match t.text(code) {
        "function" | "class" | "if" | "for" | "while" | "try" | "switch" | "with" => true,
        "async" => toks
            .get(first + 1)
            .map(|n| n.kind == TokKind::Ident && n.text(code) == "function")
            .unwrap_or(false),
        _ => false,
    }
}

/// Can this significant token end a statement (for ASI)?
fn can_end_stmt(t: &Tok, code: &str) -> bool {
    match t.kind {
        TokKind::Num | TokKind::Str | TokKind::Template | TokKind::Regex => true,
        TokKind::Ident => !matches!(
            t.text(code),
            // keywords that demand a continuation
            "const" | "let" | "var" | "function" | "class" | "if" | "else" | "for" | "while"
                | "do" | "switch" | "try" | "catch" | "finally" | "return" | "throw" | "new"
                | "delete" | "typeof" | "void" | "in" | "of" | "instanceof" | "extends"
                | "case" | "default" | "yield" | "await" | "async" | "static" | "get" | "set"
                | "from" | "as" | "import" | "export" | "with" | "debugger"
        ),
        TokKind::Punct => matches!(t.text(code), ")" | "]" | "}" | ";" | "++" | "--")
            || !matches!(
                t.text(code),
                "(" | "[" | "{" | "." | "," | ":" | "=" | "=>" | "..." | "?" | "<" | ">" | "+"
                    | "-" | "*" | "/" | "%" | "&" | "|" | "^" | "!" | "~" | "@"
            ),
        TokKind::Newline => false,
    }
}

/// Can this significant token begin a new statement after a newline (ASI restricted set:
/// `(` `[` backtick template `+` `-` `/` regex `.` continue the previous statement in JS).
fn starts_new_stmt(t: &Tok, code: &str) -> bool {
    match t.kind {
        TokKind::Num | TokKind::Str | TokKind::Ident => true,
        TokKind::Template => false, // tagged template continuation
        TokKind::Regex => false,    // division continuation
        TokKind::Punct => !matches!(t.text(code), "(" | "[" | "." | "+" | "-" | "/" | "," | ":" | "=>" | ")" | "]" | ";" | "=" | "<" | ">" | "*" | "%" | "&" | "|" | "^" | "!" | "~" | "?" | "@"),
        TokKind::Newline => false,
    }
}

/// TS collectStatementBindingNames + the ExpressionStatement check need the statement head.
fn head_word<'a>(code: &'a str, st: &Stmt, toks: &[Tok]) -> Option<&'a str> {
    let t = toks.get(st.first_tok)?;
    if t.kind == TokKind::Ident {
        Some(t.text(code))
    } else {
        None
    }
}

fn is_expression_statement(code: &str, st: &Stmt) -> bool {
    let toks = match scan_tokens(code) {
        Some(t) => t,
        None => return false,
    };
    let first = match toks.get(st.first_tok) {
        Some(t) => t,
        None => return false,
    };
    if first.kind == TokKind::Punct {
        // `{` opens a Block, not an object literal, at statement position.
        return first.text(code) != "{";
    }
    if first.kind != TokKind::Ident {
        return true; // literal / template / regex starts an expression
    }
    !matches!(
        first.text(code),
        "const" | "let" | "var" | "function" | "class" | "if" | "for" | "while" | "do"
            | "switch" | "try" | "return" | "throw" | "break" | "continue" | "import"
            | "export" | "debugger" | "with"
    )
}

/// TS collectStatementBindingNames: names declared by this top-level statement.
/// Only VariableDeclaration / FunctionDeclaration / ClassDeclaration produce names (the
/// reference looks at the statement node itself; e.g. `var` inside a for-init is not
/// collected, and export-wrapped declarations are not either — mirrored).
fn statement_binding_names(code: &str, st: &Stmt) -> Option<Vec<String>> {
    let toks = scan_tokens(code)?;
    let head = head_word(code, st, &toks)?;
    let mut names = vec![];
    match head {
        "const" | "let" | "var" => {
            // declarators at depth 0 (relative to statement), split on top-level commas,
            // each `<pattern> = init` (init may contain anything; pattern ends at `=` at
            // pattern-depth 0 or at the comma/statement end).
            let mut i = st.first_tok + 1;
            let end_tok = st.last_tok;
            loop {
                while i <= end_tok && toks[i].kind == TokKind::Newline {
                    i += 1;
                }
                if i > end_tok {
                    break;
                }
                // parse one pattern starting at token i; returns names + token index where
                // the pattern ends (at `=`, `,` at base depth, or past end).
                let (mut ns, ni) = parse_binding_pattern(&toks, i, end_tok, code)?;
                names.append(&mut ns);
                i = ni;
                // skip the initializer: to the next top-level comma (relative to the
                // declarator list) or end of statement. The head keyword's `;` already
                // ended the statement, so `,` at depth 0 here is the declarator separator.
                let mut depth: i32 = 0;
                let mut in_init = false;
                while i <= end_tok {
                    let t = toks[i];
                    if t.kind == TokKind::Punct {
                        match t.text(code) {
                            "=" if depth == 0 && !in_init => in_init = true,
                            "{" | "(" | "[" => depth += 1,
                            "}" | ")" | "]" => depth -= 1,
                            "," if depth == 0 => {
                                i += 1;
                                break;
                            }
                            _ => {}
                        }
                    }
                    i += 1;
                }
                if i > end_tok {
                    break;
                }
            }
        }
        "function" => {
            // [async] function [*] name ( — head_word saw `function`; async precedes it, so
            // first_tok points at `function` itself. Skip an optional `*`, then the name.
            let mut i = st.first_tok + 1;
            if i <= st.last_tok && toks[i].kind == TokKind::Punct && toks[i].text(code) == "*" {
                i += 1;
            }
            if i <= st.last_tok && toks[i].kind == TokKind::Ident {
                names.push(toks[i].text(code).to_string());
            }
            // anonymous function expression at statement position is a syntax error in JS;
            // no name collected (matches reference's `if (node.id)`).
        }
        "class" => {
            let i = st.first_tok + 1;
            if i <= st.last_tok && toks[i].kind == TokKind::Ident {
                names.push(toks[i].text(code).to_string());
            }
        }
        "async" => {
            // async function name(...) — only a declaration when `function` follows.
            let i = st.first_tok + 1;
            if i <= st.last_tok && toks[i].kind == TokKind::Ident && toks[i].text(code) == "function" {
                let mut j = i + 1;
                if j <= st.last_tok && toks[j].kind == TokKind::Punct && toks[j].text(code) == "*" {
                    j += 1;
                }
                if j <= st.last_tok && toks[j].kind == TokKind::Ident {
                    names.push(toks[j].text(code).to_string());
                }
            }
        }
        _ => {}
    }
    Some(names)
}

/// Parse a binding pattern (identifier / object / array destructuring, with defaults and
/// rest) starting at token `i`, collecting bound names. Returns (names, index of the token
/// where the pattern ended: the top-level `=` or `,` or one past the last pattern token).
fn parse_binding_pattern(
    toks: &[Tok],
    mut i: usize,
    end_tok: usize,
    code: &str,
) -> Option<(Vec<String>, usize)> {
    while i <= end_tok && toks[i].kind == TokKind::Newline {
        i += 1;
    }
    if i > end_tok {
        return None;
    }
    let mut names = vec![];
    match toks[i].kind {
        TokKind::Ident => {
            names.push(toks[i].text(code).to_string());
            Some((names, i + 1))
        }
        TokKind::Punct if toks[i].text(code) == "{" || toks[i].text(code) == "[" => {
            let is_object = toks[i].text(code) == "{";
            let open = if is_object { "{" } else { "[" };
            let close = if is_object { "}" } else { "]" };
            let mut depth: i32 = 0;
            let mut expect_key = true; // object pattern: at item start
            i += 1;
            depth += 1;
            while i <= end_tok && depth > 0 {
                let t = toks[i];
                if t.kind == TokKind::Newline {
                    i += 1;
                    continue;
                }
                if t.kind == TokKind::Punct {
                    let w = t.text(code);
                    match w {
                        "{" | "[" if depth >= 1 => {
                            // nested pattern or computed key / default-value expression.
                            if is_object && expect_key && w == "[" {
                                // computed key [expr]: skip to matching `]` without collecting
                                let mut d = 1;
                                i += 1;
                                while i <= end_tok && d > 0 {
                                    if toks[i].kind == TokKind::Punct {
                                        match toks[i].text(code) {
                                            "[" => d += 1,
                                            "]" => d -= 1,
                                            _ => {}
                                        }
                                    }
                                    i += 1;
                                }
                                expect_key = false;
                                continue;
                            }
                            // nested destructuring pattern: recurse
                            let (mut ns, ni) = parse_binding_pattern(toks, i, end_tok, code)?;
                            names.append(&mut ns);
                            i = ni;
                            expect_key = false;
                            continue;
                        }
                        "}" | "]" => {
                            depth -= 1;
                            i += 1;
                            if depth == 0 {
                                return Some((names, i));
                            }
                            continue;
                        }
                        "(" => {
                            // default-value or expression inside pattern: skip to `)`
                            let mut d = 1;
                            i += 1;
                            while i <= end_tok && d > 0 {
                                if toks[i].kind == TokKind::Punct {
                                    match toks[i].text(code) {
                                        "(" => d += 1,
                                        ")" => d -= 1,
                                        _ => {}
                                    }
                                }
                                i += 1;
                            }
                            continue;
                        }
                        ":" if is_object && !expect_key => {
                            // after `key:` comes a fresh sub-pattern
                            expect_key = true;
                            i += 1;
                            continue;
                        }
                        "=" => {
                            // default value: skip expression until `,` or close at this depth
                            let mut d = 0;
                            i += 1;
                            while i <= end_tok {
                                if toks[i].kind == TokKind::Punct {
                                    match toks[i].text(code) {
                                        "{" | "[" | "(" => d += 1,
                                        "}" | "]" | ")" => {
                                            if d == 0 {
                                                break;
                                            }
                                            d -= 1;
                                        }
                                        "," if d == 0 => break,
                                        _ => {}
                                    }
                                }
                                i += 1;
                            }
                            expect_key = false;
                            continue;
                        }
                        "," => {
                            expect_key = true;
                            i += 1;
                            continue;
                        }
                        "." => {
                            // could be `...` rest (three single-byte dots) — collect next ident
                            if toks.get(i + 1).map(|t| t.text(code)) == Some(".")
                                && toks.get(i + 2).map(|t| t.text(code)) == Some(".")
                            {
                                i += 3;
                                if i <= end_tok && toks[i].kind == TokKind::Ident {
                                    names.push(toks[i].text(code).to_string());
                                    i += 1;
                                }
                                expect_key = false;
                                continue;
                            }
                            i += 1;
                        }
                        _ => {
                            i += 1;
                        }
                    }
                    continue;
                }
                if t.kind == TokKind::Ident {
                    if is_object && expect_key {
                        // key position: shorthand (binds) unless followed by `:`
                        let next = toks.get(i + 1);
                        if matches!(next, Some(n) if n.kind == TokKind::Punct && n.text(code) == ":") {
                            // key only; the value pattern follows after `:`
                            i += 1; // at `:`, handled next round
                            continue;
                        }
                        names.push(t.text(code).to_string());
                        expect_key = false;
                    } else {
                        names.push(t.text(code).to_string());
                        expect_key = false;
                    }
                    i += 1;
                    continue;
                }
                i += 1;
            }
            let _ = open;
            if depth != 0 {
                return None;
            }
            let _ = close;
            Some((names, i))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inst(code: &str) -> String {
        instrument_for_context_persistence(code)
    }

    #[test]
    fn const_declaration_persists_and_last_expression_returns() {
        let out = inst("const x = 1;\nx + 2;");
        assert_eq!(out, "const x = 1;;globalThis.x=x;\nreturn (x + 2);");
    }

    #[test]
    fn let_var_function_class_collect_names() {
        let out = inst("let a = 1, b = 2;\nvar c;\nfunction f(x) { return x; }\nclass K {}\nfoo();");
        assert!(out.contains("globalThis.a=a;globalThis.b=b;"), "{out}");
        assert!(out.contains("var c;;globalThis.c=c;"), "{out}");
        assert!(out.contains("}\n;globalThis.f=f;") || out.contains("};globalThis.f=f;"), "{out}");
        assert!(out.contains("globalThis.K=K;"), "{out}");
        assert!(out.ends_with("return (foo());"), "{out}");
    }

    #[test]
    fn async_function_declaration_collects_name() {
        let out = inst("async function g() {}\ng();");
        assert!(out.contains("globalThis.g=g;"), "{out}");
    }

    #[test]
    fn destructuring_patterns_collect_bound_names() {
        let out = inst("const {a, b: c, d = 1, ...rest} = obj;\nconst [e, , f = 2, ...tail] = arr;\nok();");
        for n in ["a", "c", "d", "rest", "e", "f", "tail"] {
            assert!(out.contains(&format!("globalThis.{n}={n};")), "missing {n} in {out}");
        }
        assert!(!out.contains("globalThis.b=b;"), "{out}");
    }

    #[test]
    fn declaration_ending_without_semicolon_asi_split() {
        let out = inst("const a = 1\nconst b = 2\na + b");
        assert!(out.contains("globalThis.a=a;"), "{out}");
        assert!(out.contains("globalThis.b=b;"), "{out}");
        assert!(out.ends_with("return (a + b);"), "{out}");
    }

    #[test]
    fn no_asi_before_continuation_tokens() {
        // `1\n+foo()` is one expression `1 + foo()` — must not split.
        let out = inst("const a = 1\n+2;");
        assert!(out.contains("const a = 1\n+2;"), "{out}");
    }

    #[test]
    fn if_else_is_one_statement_and_not_expression() {
        let out = inst("if (x) {\n  y();\n} else {\n  z();\n}");
        assert_eq!(out, "if (x) {\n  y();\n} else {\n  z();\n}");
    }

    #[test]
    fn import_call_rewritten_but_not_meta_or_member() {
        let out = rewrite_dynamic_imports_for_repl(
            "const m = await import('x');\nimport.meta.url;\nobj.import('y');\nconst s = \"import('z')\";",
        );
        assert!(out.contains("await importModule('x')"), "{out}");
        assert!(out.contains("import.meta.url"), "{out}");
        assert!(out.contains("obj.import('y')"), "{out}");
        assert!(out.contains("\"import('z')\""), "{out}");
    }

    #[test]
    fn object_literal_final_expression_parenthesized() {
        let out = inst("({ value: 1 })");
        assert_eq!(out, "return (({ value: 1 }));");
    }

    #[test]
    fn trailing_semicolon_stripped_from_return_wrap() {
        let out = inst("foo();   \n");
        assert!(out.starts_with("return (foo());"), "{out}");
    }

    #[test]
    fn arabic_identifiers_and_strings() {
        let out = inst("const عنوان = \"مرحبا\";\nعنوان");
        assert!(out.contains("globalThis.عنوان=عنوان;"), "{out}");
        assert!(out.ends_with("return (عنوان);"), "{out}");
    }

    #[test]
    fn template_literal_with_interpolation_not_split() {
        let out = inst("const s = `a${x + `n${y}`}b`;\ns");
        assert!(out.contains("globalThis.s=s;"), "{out}");
        assert!(out.ends_with("return (s);"), "{out}");
    }

    #[test]
    fn regex_literal_not_treated_as_division() {
        let out = inst("const re = /ab+c/gi;\nre.test(s)");
        assert!(out.contains("const re = /ab+c/gi;"), "{out}");
        assert!(out.ends_with("return (re.test(s));"), "{out}");
    }

    #[test]
    fn unterminated_string_falls_back_to_raw() {
        let code = "const s = \"unterminated";
        assert_eq!(inst(code), code);
    }

    #[test]
    fn unbalanced_parens_fall_back_to_raw() {
        let code = "foo(";
        assert_eq!(inst(code), code);
    }

    #[test]
    fn last_statement_declaration_not_returned() {
        let out = inst("x();\nconst y = 2;");
        assert!(out.contains("x();"), "{out}");
        assert!(out.contains("const y = 2;;globalThis.y=y;"), "{out}");
        assert!(!out.contains("return"), "{out}");
    }

    #[test]
    fn collect_names_dedupes() {
        let names = collect_top_level_binding_names("const a = 1;\nlet a = 2;").unwrap();
        assert_eq!(names, vec!["a"]);
    }

    #[test]
    fn block_statement_is_not_expression() {
        let out = inst("{ let z = 1; }");
        assert_eq!(out, "{ let z = 1; }");
    }

    #[test]
    fn try_catch_finally_one_statement() {
        let out = inst("try {\n f();\n} catch (e) {\n g(e);\n} finally {\n h();\n}\ndone();");
        assert!(out.ends_with("return (done());"), "{out}");
        assert!(!out.contains("return (try"), "{out}");
    }

    #[test]
    fn do_while_one_statement() {
        let out = inst("do {\n step();\n} while (cond);\nfinish();");
        assert!(out.ends_with("return (finish());"), "{out}");
        assert!(out.contains("} while (cond);"), "{out}");
    }
}

