//! Port of `packages/ui/src/lib/assistantDirectiveParser.ts` and
//! `packages/ui/src/gen-ui/domain/references.ts`: projecting `::visualize` widget references
//! out of assistant reply text. Hub-side port so the projection runs once for every client.
//!
//! Accepted forms (all four, per references.ts):
//!   1. key=value directive:  ::visualize{path="/abs/x.html" title="..." mode="wide"}
//!   2. JSON directive:       ::visualize{"path":"/abs/x.html","title":"..."}
//!   3. bare path:            ::visualize /abs/x.html   (to end of line)
//!   4. Unicode marker:       \u{e200}visualize\u{e202}{"path":...}\u{e201}
//!
//! Code ranges (fenced, <code>/<pre>, inline backticks) are excluded; only complete
//! references in completed text render; partial streaming tails are suppressed.
//!
//! Offset semantics: internally all positions are UTF-8 byte offsets; the `offset` reported
//! on Ui parts is the UTF-16 code-unit index, matching the JS offsets the original client
//! computes (BMP-only texts are identical either way).

static TRAILING_NAME_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
fn trailing_name_re() -> &'static regex::Regex {
    TRAILING_NAME_RE.get_or_init(|| regex::Regex::new(r"(?:^|[\s,])[a-zA-Z_][a-zA-Z\d_-]*\s*(?:=\s*)?$").unwrap())
}

use crate::error::ServiceResult;
use crate::gen_ui::{is_valid_gen_ui_path, js_len};
use serde_json::{Map, Value};

// ---------- genUiReferenceSchema (shared/gen-ui/contract.ts) ----------

/// A validated `::visualize` reference: strict {path, title?, mode?}.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GenUiReference {
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
}

/// `genUiReferenceSchema.parse`: strict keys, genUiPathSchema path, title <= 250 (UTF-16),
/// mode in {"wide"}. Err(()) mirrors a zod throw.
#[allow(clippy::result_unit_err)] // Err(()) mirrors the zod throw; callers only need ok/fail
pub fn parse_gen_ui_reference(v: &Value) -> Result<GenUiReference, ()> {
    let obj = v.as_object().ok_or(())?;
    if obj.len() > 3 {
        return Err(());
    }
    for k in obj.keys() {
        if !matches!(k.as_str(), "path" | "title" | "mode") {
            return Err(());
        }
    }
    let path = obj.get("path").and_then(Value::as_str).ok_or(())?;
    if !is_valid_gen_ui_path(path) {
        return Err(());
    }
    let title = match obj.get("title") {
        None => None,
        Some(Value::String(s)) if js_len(s) <= 250 => Some(s.clone()),
        _ => return Err(()),
    };
    let mode = match obj.get("mode") {
        None => None,
        Some(Value::String(s)) if s == "wide" => Some(s.clone()),
        _ => return Err(()),
    };
    Ok(GenUiReference { path: path.to_string(), title, mode })
}

/// `GenUiReferenceResolutionContext`.
#[derive(Debug, Default, Clone)]
pub struct GenUiResolution {
    pub workspace_path: Option<String>,
    pub workspace_identity: Option<String>,
    pub remote_session_id: Option<String>,
}

/// `resolveGenUiCandidatePath`: relative paths join the workspace root; basenames are
/// normalized (lowercase, underscores/whitespace to dashes, `.html` appended) when the
/// normalized form matches the strict basename shape.
pub fn resolve_gen_ui_candidate_path(raw: Value, context: &GenUiResolution) -> Value {
    let Some(input) = raw.as_object() else { return raw };
    let path = input.get("path");
    let normalize_name = |name: &str| -> Option<String> {
        let mut n = name.to_lowercase().replace('_', "-");
        n = n.split_whitespace().collect::<Vec<_>>().join("-");
        if !n.ends_with(".html") {
            n = format!("{n}.html");
        }
        let stem = n.strip_suffix(".html")?;
        let mut parts = stem.split('-');
        let first = parts.next().unwrap_or("");
        if !first.is_empty()
            && first.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            && parts.all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
        {
            Some(n)
        } else {
            None
        }
    };
    match path.and_then(Value::as_str) {
        None => raw,
        Some(p) if p.starts_with('/') => {
            let mut segments: Vec<&str> = p.split('/').collect();
            let original = segments.last().copied().unwrap_or("");
            match normalize_name(original) {
                Some(name) => {
                    let last = segments.len() - 1;
                    segments[last] = &name;
                    let mut out = input.clone();
                    out.insert("path".into(), Value::String(segments.join("/")));
                    Value::Object(out)
                }
                None => raw,
            }
        }
        Some(p) => {
            let Some(base) = context.workspace_path.as_deref().map(str::trim).filter(|b| !b.is_empty()) else {
                return raw;
            };
            let joined = format!("{}/{}", base.trim_end_matches('/'), p.strip_prefix('/').unwrap_or(p));
            let mut segments: Vec<&str> = joined.split('/').collect();
            let original = segments.last().copied().unwrap_or("");
            match normalize_name(original) {
                Some(name) => {
                    let last = segments.len() - 1;
                    segments[last] = &name;
                    let mut out = input.clone();
                    out.insert("path".into(), Value::String(segments.join("/")));
                    Value::Object(out)
                }
                None => {
                    let mut out = input.clone();
                    out.insert("path".into(), Value::String(joined));
                    Value::Object(out)
                }
            }
        }
    }
}

// ---------- assistantDirectiveParser.ts ----------

pub type TextRange = (usize, usize);

#[derive(Debug, Clone)]
pub struct ParsedDirective {
    pub start: usize,
    pub end: usize,
    pub raw: String,
    pub parameters: Option<Map<String, Value>>,
}

/// `createDirectiveStartPattern` with default options: exactly two colons, not preceded
/// by a colon, optional whitespace, then `{`. Returns (start, open_brace_index, match_end).
fn find_directive_starts(content: &str, name: &str) -> Vec<(usize, usize, usize)> {
    let pat = format!("::{name}");
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = content[from..].find(&pat).map(|x| x + from) {
        // (?<!:) — reject when preceded by a colon (covers :::name and mid-colon-runs)
        let preceded = i > 0 && content[..i].ends_with(':');
        from = i + 1;
        if preceded {
            continue;
        }
        let mut j = i + pat.len();
        let rest = &content[j..];
        let ws = rest.len() - rest.trim_start().len();
        j += ws;
        if content[j..].starts_with('{') {
            out.push((i, j, j + 1));
        }
    }
    out
}

/// `getDirectiveQuoteState` without smart quotes (not opted in for visualize): " and ' only.
fn quote_state(c: char) -> Option<char> {
    (c == '"' || c == '\'').then_some(c)
}

/// `findDirectiveClosingBrace`.
fn find_closing_brace(content: &str, open_brace: usize) -> Option<usize> {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (off, c) in content[open_brace + 1..].char_indices() {
        let index = open_brace + 1 + off;
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
            continue;
        }
        if let Some(q) = quote_state(c) {
            quote = Some(q);
        } else if c == '}' {
            return Some(index);
        }
    }
    None
}

/// `parseDirectiveParameters`: key=value pairs separated by whitespace/commas; quoted values
/// keep unknown escapes verbatim (backslash preserved). Values are strings.
pub fn parse_directive_parameters(source: &str) -> Option<Map<String, Value>> {
    let chars: Vec<char> = source.chars().collect();
    let mut parameters = Map::new();
    let mut index = 0;
    while index < chars.len() {
        while index < chars.len() && (chars[index].is_whitespace() || chars[index] == ',') {
            index += 1;
        }
        if index >= chars.len() {
            return Some(parameters);
        }
        let name_start = index;
        if !(chars[index].is_ascii_alphabetic() || chars[index] == '_') {
            return None;
        }
        while index < chars.len() && (chars[index].is_ascii_alphanumeric() || matches!(chars[index], '_' | '-')) {
            index += 1;
        }
        let name: String = chars[name_start..index].iter().collect();
        while index < chars.len() && chars[index].is_whitespace() {
            index += 1;
        }
        if index >= chars.len() || chars[index] != '=' {
            return None;
        }
        index += 1;
        while index < chars.len() && chars[index].is_whitespace() {
            index += 1;
        }
        if index >= chars.len() {
            return None;
        }
        let value: String;
        if let Some(q) = quote_state(chars[index]) {
            // parseQuotedValue
            let mut v = String::new();
            let mut i = index + 1;
            let mut closed = false;
            while i < chars.len() {
                let c = chars[i];
                if c == q {
                    closed = true;
                    i += 1;
                    break;
                }
                if c != '\\' || i + 1 >= chars.len() {
                    v.push(c);
                } else {
                    let e = chars[i + 1];
                    if e == q || e == '\\' {
                        v.push(e);
                    } else {
                        v.push('\\');
                        v.push(e);
                    }
                    i += 1;
                }
                i += 1;
            }
            if !closed {
                return None;
            }
            value = v;
            index = i;
        } else {
            let value_start = index;
            while index < chars.len() && !(chars[index].is_whitespace() || chars[index] == ',') {
                index += 1;
            }
            value = chars[value_start..index].iter().collect();
            if value.is_empty() {
                return None;
            }
        }
        if index < chars.len() && !(chars[index].is_whitespace() || chars[index] == ',') {
            return None;
        }
        parameters.insert(name, Value::String(value));
    }
    Some(parameters)
}

/// `extractAssistantDirectives` with default options.
pub fn extract_assistant_directives(content: &str, name: &str) -> Vec<ParsedDirective> {
    if content.trim().is_empty() || name.trim().is_empty() {
        return vec![];
    }
    let mut directives = Vec::new();
    let mut consumed_until = 0;
    for (start, open_brace, _match_end) in find_directive_starts(content, name) {
        if start < consumed_until {
            continue;
        }
        let Some(close) = find_closing_brace(content, open_brace) else { continue };
        let end = close + 1;
        consumed_until = end;
        directives.push(ParsedDirective {
            start,
            end,
            raw: content[start..end].to_string(),
            parameters: parse_directive_parameters(&content[open_brace + 1..close]),
        });
    }
    directives
}

/// `findMarkdownCodeRanges`: fenced blocks, <code>/<pre> elements, inline backticks.
pub fn find_markdown_code_ranges(content: &str) -> Vec<TextRange> {
    let mut ranges: Vec<TextRange> = Vec::new();
    let mut fenced: Vec<TextRange> = Vec::new();
    let mut fence: Option<(char, usize, usize)> = None; // (character, length, start)
    let bytes = content.as_bytes();
    let mut line_start = 0;
    while line_start < content.len() {
        let newline = content[line_start..].find('\n').map(|x| x + line_start);
        let line_end = newline.map(|x| x + 1).unwrap_or(content.len());
        let line = &content[line_start..newline.unwrap_or(content.len())];
        // ^ {0,3}(`{3,}|~{3,})
        let mut i = 0;
        while i < line.len() && i < 3 && line.as_bytes()[i] == b' ' {
            i += 1;
        }
        let rest = &line[i..];
        let ch = rest.as_bytes().first().copied();
        if ch == Some(b'`') || ch == Some(b'~') {
            let len = rest.bytes().take_while(|b| *b == ch.unwrap()).count();
            if len >= 3 {
                let c = ch.unwrap() as char;
                match fence {
                    None => fence = Some((c, len, line_start)),
                    Some((fc, fl, fs)) if fc == c && len >= fl => {
                        fenced.push((fs, line_end));
                        fence = None;
                    }
                    _ => {}
                }
            }
        }
        line_start = line_end;
    }
    if let Some((_, _, fs)) = fence {
        fenced.push((fs, content.len()));
    }
    ranges.extend_from_slice(&fenced);

    // <(code|pre)(?:\s[^>]*)?>...</\1\s*> case-insensitive, hand-rolled (no backreferences
    // in the regex crate): scan for opening tags, then the first matching closing tag.
    {
        let lower = content.to_lowercase();
        let b = lower.as_bytes();
        let mut i = 0;
        while i + 4 < lower.len() {
            let tag = if b[i] == b'<' && lower[i + 1..].starts_with("code") {
                Some("code")
            } else if b[i] == b'<' && lower[i + 1..].starts_with("pre") {
                Some("pre")
            } else {
                None
            };
            let Some(tag) = tag else {
                i += 1;
                continue;
            };
            let after_name = i + 1 + tag.len();
            // (?:\s[^>]*)?>
            let rest = &lower[after_name..];
            let open_end = if rest.starts_with('>') {
                Some(after_name + 1)
            } else if rest.starts_with(char::is_whitespace) {
                rest.find('>').map(|x| after_name + x + 1)
            } else {
                None
            };
            let Some(open_end) = open_end else {
                i += 1;
                continue;
            };
            // first </tag\s*> after open_end
            let close_pat = format!("</{tag}");
            let mut search = open_end;
            let mut found = None;
            while let Some(c) = lower[search..].find(&close_pat).map(|x| x + search) {
                let mut j = c + close_pat.len();
                while j < lower.len() && b[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < lower.len() && b[j] == b'>' {
                    found = Some(j + 1);
                    break;
                }
                search = c + 1;
            }
            if let Some(close_end) = found {
                ranges.push((i, close_end));
                i = close_end;
            } else {
                i = open_end;
            }
        }
    }

    let is_fenced = |index: usize| fenced.iter().any(|(s, e)| index >= *s && index < *e);
    let mut index = 0;
    while index < content.len() {
        if bytes[index] != b'`' || is_fenced(index) {
            index += 1;
            continue;
        }
        let mut marker_len = 1;
        while index + marker_len < content.len() && bytes[index + marker_len] == b'`' {
            marker_len += 1;
        }
        let marker = "`".repeat(marker_len);
        match content[index + marker_len..].find(&marker).map(|x| x + index + marker_len) {
            Some(closing) if !is_fenced(closing) => {
                ranges.push((index, closing + marker_len));
                index = closing + marker_len;
            }
            _ => index += marker_len,
        }
    }

    ranges.sort_by_key(|r| r.0);
    // mergeRanges
    let mut merged: Vec<TextRange> = Vec::new();
    for (s, e) in ranges {
        if let Some(last) = merged.last_mut() {
            if s <= last.1 {
                last.1 = last.1.max(e);
                continue;
            }
        }
        merged.push((s, e));
    }
    merged
}

fn overlaps(ranges: &[TextRange], start: usize, end: usize) -> bool {
    ranges.iter().any(|(s, e)| start < *e && end > *s)
}

/// `findUnclosedAssistantDirectiveStart` with the gen-ui JSON parameter-prefix rule.
fn find_unclosed_directive_start(content: &str, name: &str, protected_ranges: &[TextRange]) -> Option<usize> {
    static JSON_PREFIX: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let json_prefix = JSON_PREFIX.get_or_init(|| {
        let string = r#""(?:[^"\\\r\n]|\\.)*""#;
        regex::Regex::new(&format!(
            r#"^\s*(?:{string}\s*:\s*{string}\s*,\s*)*(?:{string}(?:\s*:\s*(?:{string})?)?)?\s*$"#
        ))
        .unwrap()
    });
    let mut unclosed = None;
    for (start, open_brace, _e) in find_directive_starts(content, name) {
        if overlaps(protected_ranges, start, open_brace + 1) {
            continue;
        }
        if find_closing_brace(content, open_brace).is_none() {
            let prefix = &content[open_brace + 1..];
            let mut quote: Option<char> = None;
            let mut escaped = false;
            for c in prefix.chars() {
                if let Some(q) = quote {
                    if escaped {
                        escaped = false;
                    } else if c == '\\' {
                        escaped = true;
                    } else if c == q {
                        quote = None;
                    }
                } else {
                    quote = quote_state(c);
                }
            }
            let trailing_name = trailing_name_re().is_match(prefix);
            if json_prefix.is_match(prefix) || parse_directive_parameters(prefix).is_some() || quote.is_some() || trailing_name {
                unclosed = Some(start);
            }
        }
    }
    unclosed
}

/// `findAssistantDirectivePrefixStart` with default options (double-colon names only).
fn find_directive_prefix_start(content: &str, names: &[&str], protected_ranges: &[TextRange]) -> Option<usize> {
    let bytes = content.as_bytes();
    let mut index = content.len();
    while index > 0 {
        index -= 1;
        if bytes[index] != b':' {
            continue;
        }
        if index > 0 && bytes[index - 1] == b':' {
            continue;
        }
        if overlaps(protected_ranges, index, index + 1) {
            continue;
        }
        let suffix = &content[index..];
        let is_prefix = names.iter().any(|name| {
            let canonical = format!("::{name}");
            suffix.starts_with("::")
                && (canonical.starts_with(suffix)
                    || (suffix.starts_with(&canonical) && suffix[canonical.len()..].trim().is_empty()))
        });
        if is_prefix {
            return Some(index);
        }
    }
    None
}

// ---------- references.ts ----------

const MARKER_OPEN: &str = "\u{e200}visualize\u{e202}";
const MARKER_CLOSE: char = '\u{e201}';

#[derive(Debug, Clone, PartialEq)]
pub enum GenUiPart {
    Text(String),
    Ui { reference: GenUiReference, offset: usize },
    Pending,
    Invalid,
}

struct Candidate {
    start: usize,
    end: usize,
    decode: Option<Value>,
}

/// `projectGenUiReferences`.
pub fn project_gen_ui_references(text: &str, completed: bool, resolution: &GenUiResolution) -> Vec<GenUiPart> {
    let ranges = find_markdown_code_ranges(text);
    let mut candidates: Vec<Candidate> = Vec::new();

    for directive in extract_assistant_directives(text, "visualize") {
        let decode = match directive.parameters {
            Some(params) => Some(Value::Object(params)),
            None => directive
                .raw
                .find('{')
                .and_then(|i| serde_json::from_str::<Value>(&directive.raw[i..]).ok()),
        };
        candidates.push(Candidate { start: directive.start, end: directive.end, decode });
    }

    if let Some(unclosed) = find_unclosed_directive_start(text, "visualize", &ranges) {
        candidates.push(Candidate { start: unclosed, end: text.len(), decode: None });
    }

    // Bare form: (?<!:)::visualize\s+([^\n\r]+?)(?:\n|$)
    {
        let pat = "::visualize";
        let mut from = 0;
        while let Some(i) = text[from..].find(pat).map(|x| x + from) {
            from = i + pat.len();
            let preceded = i > 0 && text[..i].ends_with(':');
            if preceded {
                continue;
            }
            let rest = &text[i + pat.len()..];
            let ws = rest.len() - rest.trim_start().len();
            if ws == 0 {
                continue;
            }
            let after = &rest[ws..];
            // lazy ([^\n\r]+?)(?:\n|$): shortest run up to the first newline / end
            let line_end = after.find('\n').unwrap_or(after.len());
            let raw_path = after[..line_end].trim();
            if raw_path.is_empty() {
                continue;
            }
            let end = i + pat.len() + ws + if line_end < after.len() { line_end + 1 } else { line_end };
            candidates.push(Candidate {
                start: i,
                end,
                decode: Some(Value::Object(Map::from_iter([("path".to_string(), Value::String(raw_path.to_string()))]))),
            });
        }
    }

    // Unicode marker form
    {
        let mut from = 0;
        while let Some(i) = text[from..].find(MARKER_OPEN).map(|x| x + from) {
            from = i + MARKER_OPEN.len();
            let close = text[from..].find(MARKER_CLOSE).map(|x| x + from);
            let (end, decode) = match close {
                Some(c) => (c + MARKER_CLOSE.len_utf8(), serde_json::from_str::<Value>(&text[from..c]).ok()),
                None => (text.len(), None),
            };
            candidates.push(Candidate { start: i, end, decode });
        }
    }

    candidates.sort_by_key(|c| c.start);
    let mut parts: Vec<GenUiPart> = Vec::new();
    let mut cursor = 0;
    for candidate in candidates {
        let (start, end) = (candidate.start, candidate.end);
        if ranges.iter().any(|(s, e)| start >= *s && start < *e) || start < cursor {
            continue;
        }
        if start > cursor {
            parts.push(GenUiPart::Text(text[cursor..start].to_string()));
        }
        cursor = end;
        if !completed {
            parts.push(GenUiPart::Pending);
            continue;
        }
        let decoded = candidate
            .decode
            .map(|v| resolve_gen_ui_candidate_path(v, resolution))
            .and_then(|v| parse_gen_ui_reference(&v).ok());
        match decoded {
            Some(reference) => parts.push(GenUiPart::Ui { reference, offset: utf16_len(&text[..start]) }),
            None => parts.push(GenUiPart::Invalid),
        }
    }

    let mut tail_end = text.len();
    if !completed {
        if let Some(prefix) = find_directive_prefix_start(text, &["visualize"], &ranges) {
            if prefix >= cursor {
                tail_end = prefix;
            }
        }
        if let Some(index) = text.rfind('\u{e200}') {
            if index >= cursor
                && !ranges.iter().any(|(s, e)| index >= *s && index < *e)
                && MARKER_OPEN.starts_with(&text[index..])
            {
                tail_end = tail_end.min(index);
            }
        }
    }
    let tail = &text[cursor..tail_end];
    if !tail.is_empty() {
        parts.push(GenUiPart::Text(tail.to_string()));
    }
    parts
}

fn utf16_len(s: &str) -> usize {
    s.chars().map(|c| c.len_utf16()).sum()
}

/// Service-facing convenience: project a completed message and return only the validated
/// references in order. Err never happens (invalid references are skipped), the signature
/// mirrors the other gen-ui helpers.
pub fn collect_gen_ui_references(text: &str, resolution: &GenUiResolution) -> ServiceResult<Vec<GenUiReference>> {
    Ok(project_gen_ui_references(text, true, resolution)
        .into_iter()
        .filter_map(|p| match p {
            GenUiPart::Ui { reference, .. } => Some(reference),
            _ => None,
        })
        .collect())
}
