//! Read / Write / Edit / MultiEdit. Atomic writes, read-before-edit + stale-file protection,
//! CRLF preservation, diff results via `reev_context::diff_edit_result`, read dedupe via `ReadCache`.
use crate::{bool_arg, hash64, num_arg, str_arg, Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Value};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

pub const READ_MAX_FILE_SIZE_BYTES: u64 = 256 * 1024;
pub const READ_DEFAULT_MAX_LINES: usize = 2000;
pub const MAX_LINE_CHARS: usize = 2000;
/// TS `READ_MAX_OUTPUT_TOKENS` (contracts/src/tools/read.ts:16): the provider-visible ceiling for
/// one Read result, in estimated tokens. Read bounds itself below this, so the registry's generic
/// trim never fires and the "[showing lines X-Y]" footer is the whole truth about what was cut.
pub const READ_MAX_OUTPUT_TOKENS: usize = 25_000;

/// Estimated tokens the way the reference counts them (`estimateTokens`, context/utils.ts): CJK
/// characters cost two, everything else one, over a divisor of 3 (`ESTIMATED_TOKEN_CHAR_DIVISOR`).
fn est_read_tokens(s: &str) -> usize {
    let cjk = s.chars().filter(|c| ('\u{4e00}'..='\u{9fff}').contains(c)).count();
    (cjk * 2 + (s.chars().count() - cjk)).div_ceil(3)
}
pub const IMAGE_MAX_BYTES: u64 = 3_750_000;

const BINARY_EXT: &[&str] = &[
    "7z", "a", "bin", "bz2", "class", "dll", "dmg", "dylib", "exe", "gz", "jar", "o", "pyc", "rar", "so", "tar", "tgz", "wasm", "zip",
];
const IMAGE_EXT: &[(&str, &str)] =
    &[("png", "image/png"), ("jpg", "image/jpeg"), ("jpeg", "image/jpeg"), ("gif", "image/gif"), ("webp", "image/webp")];

pub fn tools() -> Vec<Arc<dyn Tool>> {
    vec![Arc::new(Read), Arc::new(Write), Arc::new(Edit), Arc::new(MultiEdit)]
}

fn path_of(ctx: &ToolCtx, input: &Value) -> Option<PathBuf> {
    input.get("file_path").and_then(Value::as_str).map(|p| ctx.resolve(p))
}

/// Resolve a caller's path, and return the line that says so when the workspace remap moved it.
/// A tool may do what was asked or refuse and say why; it may not quietly do something else.
fn resolve_reported(ctx: &ToolCtx, raw: &str) -> Result<(PathBuf, String), ToolError> {
    let r = ctx.resolve_reported(raw).map_err(|e| ToolError::InvalidInput(e.to_string()))?;
    let note = match r.requested {
        Some(req) => format!("\n(requested {}, resolved {})", req.display(), r.path.display()),
        None => String::new(),
    };
    Ok((r.path, note))
}

/// Distinguishes the temp files of concurrent writes inside one process. A per-process name
/// (`.name.reev-tmp-PID`) is shared by every call, so two writes to one file - two sessions, or two
/// tools - collide on the same temp path and one of them renames the other's half-written file.
static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

pub(crate) fn write_atomic(path: &Path, content: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_file_name(format!(".{name}.reev-tmp-{}-{seq}", std::process::id()));
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(content.as_bytes())?;
        f.sync_all().ok();
    }
    if let Ok(meta) = fs::metadata(path) {
        fs::set_permissions(&tmp, meta.permissions()).ok();
    }
    if let Err(e) = fs::rename(&tmp, path) {
        fs::remove_file(&tmp).ok();
        return Err(e);
    }
    Ok(())
}

fn read_utf8(path: &Path) -> Result<String, ToolError> {
    let bytes = fs::read(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => ToolError::NotFound(format!("File does not exist: {}", path.display())),
        _ => ToolError::Io(format!("{}: {e}", path.display())),
    })?;
    String::from_utf8(bytes).map_err(|_| ToolError::InvalidInput(format!("{} is not valid UTF-8 text", path.display())))
}

/// Write/Edit/MultiEdit read the whole existing file into memory (freshness hash, matchers,
/// diff). An uncapped read of a huge file can OOM the app on device, so editing an existing
/// file is capped; creating a new file is unaffected.
pub const EDIT_MAX_FILE_SIZE_BYTES: u64 = 10 * 1024 * 1024;

fn read_utf8_for_edit(path: &Path) -> Result<String, ToolError> {
    let meta = fs::metadata(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => ToolError::NotFound(format!("File does not exist: {}", path.display())),
        _ => ToolError::Io(format!("{}: {e}", path.display())),
    })?;
    if meta.len() > EDIT_MAX_FILE_SIZE_BYTES {
        return Err(ToolError::InvalidInput(format!(
            "File is {} bytes (max {EDIT_MAX_FILE_SIZE_BYTES} for Write/Edit over an existing file). Grep to locate the section, Read the range, and rewrite it with a targeted command.",
            meta.len()
        )));
    }
    read_utf8(path)
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

fn truncate_chars(s: &str, n: usize) -> String {
    match s.char_indices().nth(n) {
        Some((i, _)) => format!("{}… [line truncated]", &s[..i]),
        None => s.to_string(),
    }
}

// ---------------------------------------------------------------- Read
pub struct Read;
impl Tool for Read {
    fn name(&self) -> &str {
        "Read"
    }
    fn description(&self) -> String {
        crate::contract::get("Read").unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{
            "file_path":{"type":"string","description":"The absolute path to the file to read"},
            // The reference (apps/zcode-cli/packages/contracts/src/tools/read.ts:73-89): offset is int
            // nonnegative max MAX_SAFE_INTEGER, limit is int positive max MAX_SAFE_INTEGER. The upper
            // bound is a JSON-safety limit rather than a
            // practical one - a limit of 10^15 is taken today and the output budget truncates the
            // result, so nothing crashes and nobody noticed - and `exclusiveMinimum: 0` is how
            // `.positive()` reaches a schema, so the contract and this handler now say it in the
            // same words instead of two ways.
            "offset":{"type":"integer","minimum":0,"maximum":9007199254740991i64,"description":"The line number to start reading from. Only provide if the file is too large to read at once"},
            "limit":{"type":"integer","exclusiveMinimum":0,"maximum":9007199254740991i64,"description":"The number of lines to read. Only provide if the file is too large to read at once."}
        },"required":["file_path"],"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    /// The reference's own ceiling, declared to the registry: the generic trim must not cut a Read
    /// below the budget Read already applied, or the middle would vanish while the footer still
    /// claimed a contiguous range (the defect `read_states_the_range_it_returned_...` guards).
    fn max_output_tokens(&self) -> Option<usize> {
        Some(READ_MAX_OUTPUT_TOKENS)
    }
    fn paths(&self, ctx: &ToolCtx, input: &Value) -> Vec<PathBuf> {
        path_of(ctx, input).into_iter().collect()
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let fp = str_arg(&input, "file_path")?;
        let (path, note) = resolve_reported(ctx, fp)?;
        let mut o = self.call_at(ctx, &input, path)?;
        o.text.push_str(&note);
        Ok(o)
    }
}

impl Read {
    /// `call` with the path resolved and reported: the body below never resolves a path itself.
    fn call_at(&self, ctx: &ToolCtx, input: &Value, path: PathBuf) -> ToolResult {
        let offset = num_arg(input, "offset").unwrap_or(0).max(0) as usize;
        let limit = num_arg(input, "limit").map(|l| l.max(1) as usize);
        let s = path.to_string_lossy().to_string();
        let meta = fs::metadata(&path).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => ToolError::NotFound(format!("File does not exist: {s}")),
            _ => ToolError::Io(format!("{s}: {e}")),
        })?;
        if meta.is_dir() {
            return Err(ToolError::InvalidInput(format!("{s} is a directory, not a file. Use LS or Glob.")));
        }
        if s.starts_with("/dev/") {
            return Err(ToolError::InvalidInput("device files cannot be read".into()));
        }
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if let Some((_, mime)) = IMAGE_EXT.iter().find(|(e, _)| *e == ext) {
            if meta.len() > IMAGE_MAX_BYTES {
                return Err(ToolError::InvalidInput(format!("image too large ({} bytes, max {IMAGE_MAX_BYTES})", meta.len())));
            }
            let bytes = fs::read(&path)?;
            return Ok(ToolOutput::ok(format!("[image {s}: {mime}, {} bytes]", bytes.len()))
                // The contract's image variant: type, base64, mimeType, originalSize - and nothing
                // else (additionalProperties is false). `mime`/`filePath` were our own invention and
                // are gone; nothing in the backend read them, and the path is in the text channel.
                .with_meta(json!({
                    "type": "image",
                    "base64": base64(&bytes),
                    "mimeType": mime,
                    "originalSize": bytes.len(),
                })));
        }
        if BINARY_EXT.contains(&ext.as_str()) {
            return Err(ToolError::InvalidInput(format!("cannot read binary .{ext} file")));
        }
        // TS read-text.ts `readTextFileForModel`: a whole-file read is bounded by
        // READ_MAX_FILE_SIZE_BYTES bytes, not refused. The reference reads that much and lets the
        // token budget decide what the model sees; refusing here cost the model a whole extra
        // request to learn what a partial view would have shown it.
        let byte_clamped =
            meta.len() > READ_MAX_FILE_SIZE_BYTES && offset == 0 && limit.is_none();
        // Prefetch cache (delta L): a validated entry (same length + mtime) replaces the disk
        // read; a miss reads from disk and warms the cache for the next read of this file.
        let mtime_ms = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let text = match ctx.prefetch.get_valid(&s, meta.len(), mtime_ms) {
            Some(t) => t,
            None => {
                let bytes = fs::read(&path)?;
                if bytes[..bytes.len().min(8000)].contains(&0) {
                    return Err(ToolError::InvalidInput("file looks binary (contains NUL bytes)".into()));
                }
                let t = String::from_utf8_lossy(&bytes).into_owned();
                ctx.prefetch.fill(&s, t.clone(), meta.len(), mtime_ms);
                t
            }
        };
        crate::lock_recover(&ctx.read_files).insert(s.clone(), hash64(&text));
        if text.is_empty() {
            return Ok(ToolOutput::ok("(the file exists but is empty)").with_meta(json!({
                "type": "text", "filePath": s, "content": "", "numLines": 0, "startLine": 0, "totalLines": 0,
            })));
        }
        // The view is what the model may see; `text` stays whole so the hash recorded below is the
        // file's own hash and a later Edit's stale check is still honest on a clamped read.
        let view: &str = if byte_clamped {
            let mut cut = READ_MAX_FILE_SIZE_BYTES as usize;
            while cut > 0 && !text.is_char_boundary(cut) {
                cut -= 1;
            }
            &text[..cut]
        } else {
            &text
        };
        let lines: Vec<&str> = view.split('\n').collect();
        let total = text.matches('\n').count() + usize::from(!text.ends_with('\n') && !text.is_empty());
        let start = offset.saturating_sub(1).min(total); // offset is 1-based
        let n = limit.unwrap_or(READ_DEFAULT_MAX_LINES).min(READ_DEFAULT_MAX_LINES.max(limit.unwrap_or(0)));
        let end = (start + n).min(total);
        // Read bounds itself, by whole lines, under the reference's READ_MAX_OUTPUT_TOKENS. Handing
        // the model more than the registry's generic trim budget used to make trim_tool_output cut
        // the middle out - keeping head and tail, dropping the lines between - while Read's own
        // footer still claimed a contiguous range. A range that is true beats a budget that is full.
        let mut body = String::new();
        let mut shown_end = start;
        let mut used = 0usize;
        for (i, l) in lines[start..end].iter().enumerate() {
            let l = l.strip_suffix('\r').unwrap_or(l);
            let line = format!("{:>6}\t{}\n", start + i + 1, truncate_chars(l, MAX_LINE_CHARS));
            let cost = est_read_tokens(&line);
            if !body.is_empty() && used + cost > READ_MAX_OUTPUT_TOKENS {
                break;
            }
            used += cost;
            body.push_str(&line);
            shown_end = start + i + 1;
        }
        let end = shown_end;
        let mut out = String::new();
        if start >= total {
            out = format!("(offset {offset} is past the end of the file; it has {total} lines)\n");
        } else {
            if end < total && (byte_clamped || used >= READ_MAX_OUTPUT_TOKENS) {
                // The reference's own notice for a read the budget cut (read-text.ts
                // `createTokenCapPartialView`): say why, what was shown, and where to continue.
                out.push_str(&format!(
                    "<system-reminder>The file is too large to display in full ({} estimated tokens, limit {READ_MAX_OUTPUT_TOKENS}). Showing a partial view of lines {}-{end} of {total}. Use Read with offset {} and limit {READ_DEFAULT_MAX_LINES} to continue, or use a search tool to find a specific section.</system-reminder>\n",
                    est_read_tokens(view),
                    start + 1,
                    end + 1
                ));
            }
            out.push_str(&body);
            if end < total {
                out.push_str(&format!("[showing lines {}-{} of {total}; pass offset={} to continue]\n", start + 1, end, end + 1));
            }
        }
        let turn = ctx.turn.load(std::sync::atomic::Ordering::SeqCst);
        let shown = crate::lock_recover(&ctx.read_cache).filter(&s, &out, turn, offset, limit);
        // The contract's text variant: `type` and `content` are required, and `content` is the same
        // string the model gets in the text channel. That is one copy in memory, not a second
        // payload to the model: `meta` never reaches the model (the engine builds the reply from
        // `text`), so this satisfies the schema without paying for the file twice.
        Ok(ToolOutput::ok(shown.clone()).with_meta(json!({
            "type": "text",
            "filePath": s,
            "content": shown,
            "startLine": start + 1,
            "numLines": end - start,
            "totalLines": total,
        })))
    }
}

// ---------------------------------------------------------------- edit core
#[derive(Debug)]
pub struct Applied {
    pub content: String,
    pub count: usize,
    pub strategy: &'static str,
}

pub fn apply_edit(content: &str, old: &str, new: &str, replace_all: bool) -> Result<Applied, ToolError> {
    if old == new {
        return Err(ToolError::InvalidInput("No changes: old_string and new_string are identical".into()));
    }
    if old.is_empty() {
        return Err(ToolError::InvalidInput("old_string is empty (only allowed when creating a new file)".into()));
    }
    let crlf = content.contains("\r\n") && !old.contains('\r');
    let (old_c, new_c) = if crlf { (old.replace('\n', "\r\n"), new.replace('\n', "\r\n")) } else { (old.to_string(), new.to_string()) };
    let n = content.matches(old_c.as_str()).count();
    if n == 1 || (n > 1 && replace_all) {
        let out = if replace_all { content.replace(old_c.as_str(), &new_c) } else { content.replacen(old_c.as_str(), &new_c, 1) };
        return Ok(Applied { content: out, count: n, strategy: "exact" });
    }
    if n > 1 {
        return Err(ToolError::InvalidInput(format!(
            "Found {n} matches of old_string. Add more surrounding context to make it unique, or set replace_all=true."
        )));
    }
    // Fallback chain, ported from the reference edit-matchers (apps/zcode-cli
    // packages/core/src/tool/edit-matchers.ts). First strategy with a single distinct
    // candidate wins; several distinct candidates in one strategy are ambiguous; broad
    // line matchers are skipped under replace_all.
    for strategy in fallback_strategies(content, &old_c, replace_all) {
        let candidates = fallback_candidates_for(strategy, content, &old_c);
        if candidates.is_empty() {
            continue;
        }
        // Several candidates mean the file has more than one place this could be, and a fallback
        // matcher has less information than exact matching, not more: it is ambiguous, exactly as
        // two exact matches are. This used to dedupe by value and take the first, which reported
        // "2 replacements" while making one.
        if candidates.len() > 1 {
            return Err(ToolError::InvalidInput(format!(
                "Found {} matches of old_string via {strategy} matching. Add more surrounding context to make it unique.",
                candidates.len()
            )));
        }
        let actual = &candidates[0];
        // Replace inside the matched window, never by a global substring search: if the matched text
        // also appears somewhere else, `replacen` would hit that other place instead.
        if content.matches(actual.as_str()).count() != 1 {
            return Err(ToolError::InvalidInput(format!(
                "old_string matched via {strategy} matching at text that is not unique in the file. Add more surrounding context."
            )));
        }
        // quote normalization matches the file's curly quotes against straight quotes in
        // old_string; the replacement keeps the file's quote style
        let replacement = if strategy == "quote-normalized" {
            preserve_quote_style(&old_c, actual, &new_c)
        } else if strategy == "escape-normalized" {
            unescape_visible(&new_c)
        } else if strategy == "line-trimmed" {
            // The file and old_string disagree about indentation, so the model's new_string carries
            // the model's indent. Written as-is it lands at the wrong depth and breaks Python, YAML
            // and Rust formatting; re-anchor it to the indent the file actually uses.
            reindent_to_match(&new_c, actual, &old_c)
        } else {
            new_c.clone()
        };
        let out = content.replacen(actual.as_str(), &replacement, 1);
        // One replacement happened, so the count is one - the number of candidates was never the
        // number of replacements made.
        return Ok(Applied { content: out, count: 1, strategy });
    }
    Err(ToolError::InvalidInput("String to replace not found in file. It must match exactly, including whitespace and indentation.".into()))
}

/// The fallback strategies that could apply to this pair, in reference order, decided without
/// touching the file. Every strategy costs a full scan of the content, and this used to build all of
/// their candidate lists before the caller looked at the first one: an edit the first fallback
/// answers paid for all six. The caller now evaluates one strategy at a time and stops at the first
/// single candidate.
fn fallback_strategies(content: &str, search: &str, replace_all: bool) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = vec![];
    // quote_normalized: curly quotes in the file match straight quotes in old_string.
    //
    // Only worth a scan when old_string carries a quote character at all. Normalization maps curly
    // quotes to straight ones and leaves every other character alone, and it is 1:1 per char, so a
    // needle with no quote in it matches the normalized content exactly where it matches the raw
    // content - and exact matching has already failed by the time we get here. Without this guard
    // every edit in a file holding one smart quote paid for the whole normalization, which builds a
    // copy of the file.
    if search.chars().any(is_quote_char) && (normalize_quotes(search) != search || has_curly_quote(content)) {
        out.push("quote-normalized");
    }
    // line_number_prefix_stripped: old_string pasted from Read output ("12: ..." / "12\t...")
    if let Some(stripped) = strip_line_number_prefixes(search) {
        if stripped != search {
            out.push("line-number-stripped");
        }
    }
    // escape_normalized: old_string carries literal \n / \t / \" sequences
    if unescape_visible(search) != search {
        out.push("escape-normalized");
    }
    // unicode_escape_normalized: old_string carries \uXXXX escapes
    if unescape_unicode(search) != search {
        out.push("unicode-escape-normalized");
    }
    if !replace_all {
        out.push("line-trimmed");
        // `indentation-flexible` is gone: it ran after `line-trimmed` and could never win. Trimming
        // each line removes all leading whitespace, so if removing the common indent makes two line
        // blocks equal then trimming them does too - line-trimmed is strictly more permissive and
        // always matched first. It cost one more full scan of the file on every miss and its name
        // could never appear in a result.
    }
    out
}

/// The candidate actual strings for one strategy. Empty means the strategy does not apply.
fn fallback_candidates_for(strategy: &str, content: &str, search: &str) -> Vec<String> {
    match strategy {
        "quote-normalized" => {
            let nc = normalize_quotes(content);
            let ns = normalize_quotes(search);
            normalized_substrings(content, &nc, &ns)
        }
        "line-number-stripped" => match strip_line_number_prefixes(search) {
            Some(stripped) => substring_matches(content, &stripped),
            None => vec![],
        },
        "escape-normalized" => substring_matches(content, &unescape_visible(search)),
        "unicode-escape-normalized" => substring_matches(content, &unescape_unicode(search)),
        "line-trimmed" => line_window_matches(content, search, |a, b| a.iter().zip(b).all(|(x, y)| x.trim() == y.trim())),
        _ => vec![],
    }
}

fn substring_matches(content: &str, needle: &str) -> Vec<String> {
    if needle.is_empty() {
        return vec![];
    }
    let mut v = vec![];
    let mut pos = 0;
    while let Some(i) = content[pos..].find(needle) {
        v.push(needle.to_string());
        pos += i + needle.len().max(1);
    }
    v
}

/// Find normalized-needle matches in normalized-content, returning the corresponding
/// substrings of the ORIGINAL content. Normalization is 1:1 per char, so char indices align.
///
/// This used to build a Vec of every char offset in the file first - one usize per char, eight
/// bytes, so a 16 MB file held 128 MB of offsets before a single match was looked at, on a stage
/// that ran for any file holding a smart quote. Both cursors here only move forward, so mapping a
/// match back to the original content costs no allocation beyond the matches themselves.
fn normalized_substrings(content: &str, norm_content: &str, norm_search: &str) -> Vec<String> {
    if norm_search.is_empty() {
        return vec![];
    }
    let want = norm_search.chars().count();
    let mut v = vec![];
    let mut pos = 0; // byte cursor in norm_content
    let mut chars_before = 0; // chars in norm_content[..pos]
    let mut src_chars = 0; // char cursor in content
    let mut src_bytes = 0; // byte offset of char `src_chars` in content
    while let Some(i) = norm_content[pos..].find(norm_search) {
        let start_char = chars_before + norm_content[pos..pos + i].chars().count();
        let end_char = start_char + want;
        while src_chars < start_char {
            let Some(ch) = content[src_bytes..].chars().next() else { break };
            src_bytes += ch.len_utf8();
            src_chars += 1;
        }
        let (mut b, mut c) = (src_bytes, src_chars);
        while c < end_char {
            let Some(ch) = content[b..].chars().next() else { break };
            b += ch.len_utf8();
            c += 1;
        }
        v.push(content[src_bytes..b].to_string());
        let next = pos + i + norm_search.len().max(1);
        chars_before += norm_content[pos..next].chars().count();
        pos = next;
    }
    v
}

fn is_quote_char(c: char) -> bool {
    matches!(c, '\'' | '"' | '\u{2018}' | '\u{2019}' | '\u{201C}' | '\u{201D}')
}

fn has_curly_quote(v: &str) -> bool {
    v.contains(['\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}'])
}

fn normalize_quotes(v: &str) -> String {
    v.replace(['\u{2018}', '\u{2019}'], "'").replace(['\u{201C}', '\u{201D}'], "\"")
}

fn preserve_quote_style(old: &str, actual: &str, new: &str) -> String {
    if old == actual {
        return new.to_string();
    }
    let mut r = new.to_string();
    if actual.contains('\u{201C}') || actual.contains('\u{201D}') {
        r = apply_curly_double(&r);
    }
    if actual.contains('\u{2018}') || actual.contains('\u{2019}') {
        r = apply_curly_single(&r);
    }
    r
}

fn opening_quote_context(chars: &[char], i: usize) -> bool {
    if i == 0 {
        return true;
    }
    matches!(chars[i - 1], ' ' | '\t' | '\n' | '\r' | '(' | '[' | '{' | '\u{2014}' | '\u{2013}')
}

fn apply_curly_double(v: &str) -> String {
    let chars: Vec<char> = v.chars().collect();
    chars
        .iter()
        .enumerate()
        .map(|(i, &c)| {
            if c != '"' {
                return c;
            }
            if opening_quote_context(&chars, i) {
                '\u{201C}'
            } else {
                '\u{201D}'
            }
        })
        .collect()
}

fn apply_curly_single(v: &str) -> String {
    let chars: Vec<char> = v.chars().collect();
    chars
        .iter()
        .enumerate()
        .map(|(i, &c)| {
            if c != '\'' {
                return c;
            }
            let prev = if i > 0 { Some(chars[i - 1]) } else { None };
            let next = chars.get(i + 1).copied();
            if prev.map(|p| p.is_alphabetic()).unwrap_or(false) && next.map(|n| n.is_alphabetic()).unwrap_or(false) {
                return '\u{2019}';
            }
            if opening_quote_context(&chars, i) {
                '\u{2018}'
            } else {
                '\u{2019}'
            }
        })
        .collect()
}

/// Strip Read-style line number prefixes ("12: text" or "12\ttext") from every line;
/// None unless ALL lines carry a prefix.
fn strip_line_number_prefixes(search: &str) -> Option<String> {
    let mut out = Vec::new();
    for line in search.split('\n') {
        let b = line.as_bytes();
        let mut i = 0;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == 0 {
            return None;
        }
        if b[i..].starts_with(b": ") {
            out.push(&line[i + 2..]);
        } else if b[i] == b'\t' {
            out.push(&line[i + 1..]);
        } else {
            return None;
        }
    }
    Some(out.join("\n"))
}

fn unescape_visible(search: &str) -> String {
    let b: Vec<char> = search.chars().collect();
    let mut out = String::with_capacity(search.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == '\\' && i + 1 < b.len() {
            let t = b[i + 1];
            let r = match t {
                'n' => Some('\n'),
                't' => Some('\t'),
                'r' => Some('\r'),
                '"' | '\'' | '`' | '\\' | '$' => Some(t),
                _ => None,
            };
            if let Some(r) = r {
                out.push(r);
                i += 2;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

fn unescape_unicode(search: &str) -> String {
    let b: Vec<char> = search.chars().collect();
    let mut out = String::with_capacity(search.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == '\\' && i + 1 < b.len() && b[i + 1] == '\\' {
            out.push('\\');
            out.push('\\');
            i += 2;
            continue;
        }
        if b[i] == '\\' && i + 5 < b.len() + 1 && b.get(i + 1) == Some(&'u') {
            let hex: String = b[i + 2..(i + 6).min(b.len())].iter().collect();
            if hex.len() == 4 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
                if let Some(c) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    out.push(c);
                    i += 6;
                    continue;
                }
            }
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

/// Sliding line-window matcher over the file; `eq` compares the file's window with the
/// search lines. Candidates are the file's actual matched blocks.
/// Leading whitespace of `s`.
fn leading_ws(s: &str) -> &str {
    &s[..s.len() - s.trim_start().len()]
}

/// The indentation every non-empty line of `s` shares.
fn common_indent(s: &str) -> &str {
    let mut it = s.lines().filter(|l| !l.trim().is_empty());
    let Some(first) = it.next() else { return "" };
    let mut c = leading_ws(first);
    for l in it {
        let w = leading_ws(l);
        let n = c.bytes().zip(w.bytes()).take_while(|(a, b)| a == b).count();
        c = &c[..n];
        if c.is_empty() {
            break;
        }
    }
    c
}

/// Write `new_text` at the indent the file uses, keeping its own relative shape.
///
/// The shift is measured from `old_text`, not from `new_text`: the model wrote old_string at its own
/// indent and the file holds the same lines at another, so that difference is what it failed to
/// reproduce, and the same difference applies to what it wants written.
fn reindent_to_match(new_text: &str, matched: &str, old_text: &str) -> String {
    let file_indent = leading_ws(matched.lines().next().unwrap_or(""));
    let model_indent = leading_ws(old_text.lines().next().unwrap_or(""));
    if file_indent == model_indent {
        return new_text.to_string();
    }
    let (extra, strip): (Option<&str>, Option<&str>) = if file_indent.starts_with(model_indent) {
        (Some(&file_indent[model_indent.len()..]), None)
    } else if model_indent.starts_with(file_indent) {
        (None, Some(&model_indent[file_indent.len()..]))
    } else {
        return new_text.to_string();
    };
    let mut out: Vec<String> = new_text
        .lines()
        .map(|l| {
            if l.trim().is_empty() {
                return l.to_string();
            }
            match (extra, strip) {
                (Some(e), _) => format!("{e}{l}"),
                (_, Some(st)) => l.strip_prefix(st).unwrap_or(l).to_string(),
                _ => l.to_string(),
            }
        })
        .collect();
    let mut s = out.join("\n");
    if new_text.ends_with('\n') {
        s.push('\n');
    }
    out.clear();
    s
}

fn line_window_matches(content: &str, search: &str, eq: impl Fn(&[&str], &[&str]) -> bool) -> Vec<String> {
    let slines: Vec<&str> = search.split('\n').collect();
    let slines: &[&str] = if slines.last() == Some(&"") { &slines[..slines.len() - 1] } else { &slines };
    let clines: Vec<&str> = content.split('\n').collect();
    let mut v = vec![];
    if slines.is_empty() || slines.len() > clines.len() {
        return v;
    }
    for i in 0..=clines.len() - slines.len() {
        let block = &clines[i..i + slines.len()];
        if eq(block, slines) {
            v.push(block.join("\n"));
        }
    }
    v
}


fn levenshtein(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = if ca == *cb { 0 } else { 1 };
            cur.push((prev[j + 1] + 1).min(cur[j] + 1).min(prev[j] + cost));
        }
        prev = cur;
    }
    prev[b.len()]
}

fn check_fresh(ctx: &ToolCtx, key: &str, current: &str) -> Result<(), ToolError> {
    if !ctx.require_read_before_edit {
        return Ok(());
    }
    match crate::lock_recover(&ctx.read_files).get(key) {
        None => Err(ToolError::InvalidInput("File has not been read yet. Read it first before writing to it.".into())),
        Some(h) if *h != hash64(current) => {
            Err(ToolError::InvalidInput("File has been modified since it was read. Read it again before editing.".into()))
        }
        _ => Ok(()),
    }
}

fn commit(ctx: &ToolCtx, path: &Path, key: &str, content: &str) -> Result<(), ToolError> {
    let one = [path.to_path_buf()];
    ctx.history_before(&one);
    write_atomic(path, content)?;
    ctx.history_after(&one);
    crate::lock_recover(&ctx.read_files).insert(key.to_string(), hash64(content));
    crate::lock_recover(&ctx.read_cache).invalidate(key);
    // Write-through prefetch (delta L): the post-edit re-read is served from this entry.
    let mtime_ms = fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    ctx.prefetch.fill(key, content.to_string(), content.len() as u64, mtime_ms);
    Ok(())
}

// ---------------------------------------------------------------- Write
pub struct Write;
impl Tool for Write {
    fn name(&self) -> &str {
        "Write"
    }
    fn description(&self) -> String {
        crate::contract::get("Write").unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{
            "file_path":{"type":"string","description":"The absolute path to the file to write (must be absolute, not relative)"},
            "content":{"type":"string","description":"The content to write to the file"}
        },"required":["file_path","content"],"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Edit
    }
    fn paths(&self, ctx: &ToolCtx, input: &Value) -> Vec<PathBuf> {
        path_of(ctx, input).into_iter().collect()
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let raw = str_arg(&input, "file_path")?;
        let (path, note) = resolve_reported(ctx, raw)?;
        // Device-debug marker: shows the real write target (post-remap) against the session cwd,
        // so an empty Files panel can be told apart from a write outside the workspace.
        log::info!(target: "REEV", "REEV_WRITE resolved={} cwd={} input={raw:?}", crate::canon_existing(&path).display(), ctx.cwd().display());
        let mut o = self.call_at(ctx, &input, path)?;
        o.text.push_str(&note);
        Ok(o)
    }
}

impl Write {
    /// `call` with the path resolved and reported: the body below never resolves a path itself.
    fn call_at(&self, ctx: &ToolCtx, input: &Value, path: PathBuf) -> ToolResult {
        let content = str_arg(input, "content")?;
        let key = path.to_string_lossy().to_string();
        if path.is_dir() {
            return Err(ToolError::InvalidInput(format!("{key} is a directory")));
        }
        if path.exists() {
            let old = read_utf8_for_edit(&path)?;
            check_fresh(ctx, &key, &old)?;
            commit(ctx, &path, &key, content)?;
            let diff = reev_context::edit_result(&key, &old, content, 3);
            // The contract's Write shape: what was written, what was there before, and a patch.
            Ok(ToolOutput::ok(format!("The file {key} has been updated.\n{diff}")).with_meta(json!({
                "type": "update",
                "filePath": key,
                "content": content,
                "originalFile": old,
                "structuredPatch": structured_patch(&old, content, 3),
                "userModified": false,
            })))
        } else {
            commit(ctx, &path, &key, content)?;
            Ok(ToolOutput::ok(format!("File created successfully at: {key} ({} lines)", content.lines().count()))
                .with_meta(json!({
                    "type": "create",
                    "filePath": key,
                    "content": content,
                    "originalFile": "",
                    "structuredPatch": structured_patch("", content, 3),
                    "userModified": false,
                })))
        }
    }
}

// ---------------------------------------------------------------- Edit
/// The contract's `structuredPatch`: hunks a caller can render or undo from.
///
/// One hunk spanning the first to the last change, with `ctx` lines of context on each side. It is
/// deliberately not a minimal diff - the model already wrote the new text, and splitting into
/// several hunks buys nothing a reader of one hunk cannot see - but every hunk carries real
/// old/new start lines and line counts, which is what the schema requires and what the text diff
/// (`reev_context::edit_result`) cannot express because it separates hunks with a bare `@@`.
fn structured_patch(old: &str, new: &str, ctx: usize) -> Value {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    if a == b {
        return json!([]);
    }
    let mut h = 0;
    while h < a.len() && h < b.len() && a[h] == b[h] {
        h += 1;
    }
    let mut t = 0;
    while t < a.len() - h && t < b.len() - h && a[a.len() - 1 - t] == b[b.len() - 1 - t] {
        t += 1;
    }
    let pre = h.saturating_sub(ctx);
    let post = ctx.min(t);
    let mut lines: Vec<String> = Vec::new();
    for l in &a[pre..h] {
        lines.push(format!(" {l}"));
    }
    for l in &a[h..a.len() - t] {
        lines.push(format!("-{l}"));
    }
    for l in &b[h..b.len() - t] {
        lines.push(format!("+{l}"));
    }
    for l in &a[a.len() - t..a.len() - t + post] {
        lines.push(format!(" {l}"));
    }
    json!([{
        "oldStart": pre + 1,
        "oldLines": (h - pre) + (a.len() - t - h) + post,
        "newStart": pre + 1,
        "newLines": (h - pre) + (b.len() - t - h) + post,
        "lines": lines,
    }])
}

pub struct Edit;
impl Tool for Edit {
    fn name(&self) -> &str {
        "Edit"
    }
    fn description(&self) -> String {
        crate::contract::get("Edit").unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{
            "file_path":{"type":"string","description":"The absolute path to the file to modify"},
            "old_string":{"type":"string","description":"The text to replace"},
            "new_string":{"type":"string","description":"The text to replace it with (must be different from old_string)"},
            "replace_all":{"type":"boolean","default":false,"description":"Replace all occurrences of old_string (default false)"}
        },"required":["file_path","old_string","new_string"],"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Edit
    }
    fn paths(&self, ctx: &ToolCtx, input: &Value) -> Vec<PathBuf> {
        path_of(ctx, input).into_iter().collect()
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let (path, note) = resolve_reported(ctx, str_arg(&input, "file_path")?)?;
        let mut o = self.call_at(ctx, &input, path)?;
        o.text.push_str(&note);
        Ok(o)
    }
}

impl Edit {
    /// `call` with the path resolved and reported: the body below never resolves a path itself.
    fn call_at(&self, ctx: &ToolCtx, input: &Value, path: PathBuf) -> ToolResult {
        let old = str_arg(input, "old_string")?;
        let new = str_arg(input, "new_string")?;
        let all = bool_arg(input, "replace_all").unwrap_or(false);
        let key = path.to_string_lossy().to_string();
        if !path.exists() {
            if old.is_empty() {
                commit(ctx, &path, &key, new)?;
                return Ok(ToolOutput::ok(format!("File created successfully at: {key}")).with_meta(json!({
                    "filePath": key,
                    "oldString": old,
                    "newString": new,
                    "originalFile": "",
                    "structuredPatch": structured_patch("", new, 3),
                    "userModified": false,
                    "replaceAll": all,
                    "matchStrategy": "created",
                })));
            }
            return Err(ToolError::NotFound(format!("File does not exist: {key}")));
        }
        let content = read_utf8_for_edit(&path)?;
        if old.is_empty() {
            if content.trim().is_empty() {
                commit(ctx, &path, &key, new)?;
                return Ok(ToolOutput::ok(format!("The file {key} has been updated.")));
            }
            return Err(ToolError::InvalidInput("Cannot create new file - file already exists.".into()));
        }
        check_fresh(ctx, &key, &content)?;
        let a = apply_edit(&content, old, new, all)?;
        commit(ctx, &path, &key, &a.content)?;
        let diff = reev_context::edit_result(&key, &content, &a.content, 3);
        // The contract's Edit shape: the strings it replaced, the file before the edit, and a
        // structured patch. `numReplacements` is gone on purpose - the schema does not allow it,
        // and the count is already in the text.
        // The strategy is not a detail the model can look up: `matchStrategy` lives in meta, which
        // never reaches it, so an exact match and a fuzzy one used to read identically. Say which.
        let how = if a.strategy == "exact" {
            String::new()
        } else {
            format!("\n[matched via {} matching: the file text differed from old_string, so check the diff]", a.strategy)
        };
        Ok(ToolOutput::ok(format!("The file {key} has been updated ({} replacement{}).{how}\n{diff}", a.count, if a.count == 1 { "" } else { "s" }))
            .with_meta(json!({
                "filePath": key,
                "oldString": old,
                "newString": new,
                "originalFile": content,
                "structuredPatch": structured_patch(&content, &a.content, 3),
                "userModified": false,
                "replaceAll": all,
                "matchStrategy": a.strategy,
            })))
    }
}

// ---------------------------------------------------------------- MultiEdit
pub struct MultiEdit;
impl Tool for MultiEdit {
    fn name(&self) -> &str {
        "MultiEdit"
    }
    fn description(&self) -> String {
        "Applies several Edit operations to one file atomically, in order. If any edit fails, none are applied.".into()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{
            "file_path":{"type":"string"},
            "edits":{"type":"array","minItems":1,"items":{"type":"object","properties":{
                "old_string":{"type":"string"},"new_string":{"type":"string"},"replace_all":{"type":"boolean","default":false}
            },"required":["old_string","new_string"]}}
        },"required":["file_path","edits"],"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Edit
    }
    fn paths(&self, ctx: &ToolCtx, input: &Value) -> Vec<PathBuf> {
        path_of(ctx, input).into_iter().collect()
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let (path, note) = resolve_reported(ctx, str_arg(&input, "file_path")?)?;
        let mut o = self.call_at(ctx, &input, path)?;
        o.text.push_str(&note);
        Ok(o)
    }
}

impl MultiEdit {
    /// `call` with the path resolved and reported: the body below never resolves a path itself.
    fn call_at(&self, ctx: &ToolCtx, input: &Value, path: PathBuf) -> ToolResult {
        let edits = input.get("edits").and_then(Value::as_array).ok_or_else(|| ToolError::InvalidInput("`edits` (array) is required".into()))?;
        if edits.is_empty() {
            return Err(ToolError::InvalidInput("`edits` must not be empty".into()));
        }
        let key = path.to_string_lossy().to_string();
        let content = read_utf8_for_edit(&path)?;
        check_fresh(ctx, &key, &content)?;
        let mut cur = content.clone();
        let mut strategies: Vec<String> = vec![];
        for (i, e) in edits.iter().enumerate() {
            let old = str_arg(e, "old_string")?;
            let new = str_arg(e, "new_string")?;
            let all = bool_arg(e, "replace_all").unwrap_or(false);
            let a = apply_edit(&cur, old, new, all).map_err(|er| ToolError::InvalidInput(format!("edit #{}: {er}", i + 1)))?;
            if a.strategy != "exact" {
                strategies.push(format!("edit #{} matched via {}", i + 1, a.strategy));
            }
            cur = a.content;
        }
        commit(ctx, &path, &key, &cur)?;
        let diff = reev_context::edit_result(&key, &content, &cur, 3);
        // Our own shape (the reference has no MultiEdit): the before, the after, the patch between
        // them, and one entry per requested edit so a caller can pair an edit with its outcome
        // instead of reading a count. The batch is atomic, so `applied` is true for every edit on
        // success - it stays in the shape so a caller can rely on it if partial application is ever
        // added, and so the pairing does not have to be re-derived from the input.
        let applied: Vec<Value> = edits
            .iter()
            .map(|e| {
                json!({
                    "oldString": e.get("old_string").and_then(Value::as_str).unwrap_or_default(),
                    "newString": e.get("new_string").and_then(Value::as_str).unwrap_or_default(),
                    "replaceAll": e.get("replace_all").and_then(Value::as_bool).unwrap_or(false),
                    "applied": true,
                })
            })
            .collect();
        // Same rule as Edit: a fuzzy match has to say so, or the model cannot tell its old_string was
        // approximate and has no reason to read the diff it was handed.
        let how = if strategies.is_empty() { String::new() } else { format!("\n[{}; the file text differed from old_string, so check the diff]", strategies.join(", ")) };
        Ok(ToolOutput::ok(format!("Applied {} edits to {key}.{how}\n{diff}", edits.len())).with_meta(json!({
            "filePath": key,
            "originalFile": content,
            "content": cur,
            "structuredPatch": structured_patch(&content, &cur, 3),
            "edits": applied,
            "numEdits": edits.len(),
            "userModified": false,
        })))
    }
}

#[cfg(test)]

    #[test]
    fn edit_returns_the_contract_shape_with_a_real_patch() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("a.rs"), "fn main() {}\n// TODO: أصلح هذا\nlet x = 1;\n").unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = crate::Registry::with_builtin();
        // Edit refuses a file that has not been read in this session, so read it first - the same
        // order a real turn takes.
        let read = r.execute(&ctx, "Read", serde_json::json!({"file_path":"a.rs"}));
        assert!(!read.is_error, "{}", read.text);
        let o = r.execute(&ctx, "Edit", serde_json::json!({"file_path":"a.rs","old_string":"fn main","new_string":"fn main2"}));
        assert!(!o.is_error, "{}", o.text);
        let c = crate::contract::get("Edit").expect("Edit contract");
        crate::contract::validate(&c.output_schema, &o.meta).unwrap_or_else(|v| {
            panic!("Edit meta {} violates the contract: {}", o.meta, crate::contract::format_violations("Edit", &v))
        });
        assert_eq!(o.meta["oldString"], serde_json::json!("fn main"));
        assert_eq!(o.meta["newString"], serde_json::json!("fn main2"));
        assert!(o.meta["originalFile"].as_str().unwrap().contains("fn main() {}"), "the pre-edit file must come back: {}", o.meta);
        let hunk = &o.meta["structuredPatch"][0];
        let lines: Vec<&str> = hunk["lines"].as_array().unwrap().iter().map(|l| l.as_str().unwrap()).collect();
        assert!(lines.contains(&"-fn main() {}"), "the removed line must be in the hunk: {lines:?}");
        assert!(lines.contains(&"+fn main2() {}"), "the added line must be in the hunk: {lines:?}");
        assert_eq!(hunk["oldStart"], serde_json::json!(1));
        // Arabic in the untouched context must survive byte-for-byte.
        assert!(lines.iter().any(|l| l.contains("أصلح هذا")), "context lines keep the Arabic: {lines:?}");
    }

    #[test]
    fn multiedit_returns_the_harness_shape_and_names_the_edit_that_fails() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("a.rs"), "fn main() {}\nlet x = 1;\n").unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = crate::Registry::with_builtin();
        let _ = r.execute(&ctx, "Read", serde_json::json!({"file_path":"a.rs"}));
        let schema = crate::output_schemas::get("MultiEdit").expect("harness schema");

        let ok = r.execute(&ctx, "MultiEdit", serde_json::json!({"file_path":"a.rs","edits":[
            {"old_string":"fn main","new_string":"fn main2"},
            {"old_string":"let x = 1;","new_string":"let x = 2;"}
        ]}));
        assert!(!ok.is_error, "{}", ok.text);
        crate::contract::validate(&schema, &ok.meta).unwrap_or_else(|v| {
            panic!("MultiEdit meta {} violates the harness schema: {}", ok.meta, crate::contract::format_violations("MultiEdit", &v))
        });
        assert_eq!(ok.meta["numEdits"], serde_json::json!(2));
        assert_eq!(ok.meta["edits"].as_array().map(|a| a.len()), Some(2));
        assert!(ok.meta["edits"][1]["applied"].as_bool().unwrap());
        assert_eq!(ok.meta["content"], serde_json::json!("fn main2() {}\nlet x = 2;\n"));
        assert!(ok.meta["originalFile"].as_str().unwrap().contains("let x = 1;"));
        assert!(!ok.meta["structuredPatch"].as_array().unwrap().is_empty());

        // The branch that matters: a batch where one edit does not match. The batch is atomic, so
        // nothing is applied and the error has to name which edit failed - otherwise the caller is
        // left with a file that did not change and no idea why.
        let bad = r.execute(&ctx, "MultiEdit", serde_json::json!({"file_path":"a.rs","edits":[
            {"old_string":"fn main2","new_string":"fn main3"},
            {"old_string":"this text is not in the file","new_string":"x"}
        ]}));
        assert!(bad.is_error, "the batch must not silently apply the first edit: {}", bad.text);
        assert!(bad.text.contains("edit #2"), "the error must name the failing edit: {}", bad.text);
        let after = std::fs::read_to_string(d.path().join("a.rs")).unwrap();
        assert_eq!(after, "fn main2() {}\nlet x = 2;\n", "atomic: the file must be untouched by the failed batch");
    }
mod tests {
    use super::*;
    use crate::{ctx_for_tests, Registry};

    /// The sentence above the cap promises the model need not read the file back, so the promise has
    /// to hold: after an Edit the same file can be edited again with no Read in between.
    #[test]
    fn a_second_edit_needs_no_read_in_between() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let p = d.path().join("a.txt");
        std::fs::write(&p, "line one\nline two\nline three\n").unwrap();
        let path = p.to_str().unwrap();
        let rd = r.execute(&ctx, "Read", serde_json::json!({"file_path": path}));
        assert!(rd.text.contains("line one"), "{}", rd.text);
        let e1 = r.execute(&ctx, "Edit", serde_json::json!({"file_path": path, "old_string": "line two", "new_string": "line 2"}));
        assert!(e1.text.contains("has been updated"), "{}", e1.text);
        let e2 = r.execute(&ctx, "Edit", serde_json::json!({"file_path": path, "old_string": "line three", "new_string": "line 3"}));
        assert!(e2.text.contains("has been updated"), "{}", e2.text);
        assert!(std::fs::read_to_string(&p).unwrap().contains("line 3"));
        // Control: the same edit on a file that was never read is refused, so the pass above is the
        // edit-before-read rule allowing it rather than the rule being absent.
        let q = d.path().join("b.txt");
        std::fs::write(&q, "line one\n").unwrap();
        let e3 = r.execute(&ctx, "Edit", serde_json::json!({"file_path": q.to_str().unwrap(), "old_string": "line one", "new_string": "line 1"}));
        assert!(!e3.text.contains("has been updated"), "{}", e3.text);
        assert!(e3.text.to_lowercase().contains("read"), "{}", e3.text);
    }

    #[test]
    fn root_remap_sends_files_dir_writes_into_workspace() {
        // Device 29d3c22: a relative Write ran under the app files dir (outside the workspace the
        // Files panel shows), so the panel stayed empty. The remap routes such paths into workspace.
        let d = tempfile::tempdir().unwrap();
        let files = d.path().join("files");
        let ws = files.join("workspace");
        fs::create_dir_all(&ws).unwrap();
        let ctx = ctx_for_tests(&files); // cwd = files dir (a persisted pre-workspace cwd)
        ctx.set_root_remap(files.clone(), ws.clone());
        let r = Registry::with_builtin();
        // relative path under the old cwd lands in the workspace
        let w = r.execute(&ctx, "Write", json!({"file_path":"a.txt","content":"hi"}));
        assert!(!w.is_error, "{}", w.text);
        assert!(
            ws.join("a.txt").is_file(),
            "relative write should land in workspace"
        );
        assert!(!files.join("a.txt").exists());
        assert!(
            w.text.contains("requested") && w.text.contains("resolved"),
            "a remapped relative path must say what it did: {}",
            w.text
        );
        // an absolute path under the files dir but outside the workspace is refused: the model
        // named one file, and the remap would have read or written a different one
        let abs = files.join("docs").join("b.txt");
        let w2 = r.execute(
            &ctx,
            "Write",
            json!({"file_path":abs.to_str().unwrap(),"content":"yo"}),
        );
        assert!(w2.is_error, "{}", w2.text);
        assert!(w2.text.contains("outside the workspace"), "{}", w2.text);
        assert!(
            w2.text
                .contains(&ws.join("docs").join("b.txt").to_string_lossy().to_string()),
            "the refusal must name the path it would have used: {}",
            w2.text
        );
        assert!(
            !ws.join("docs").join("b.txt").exists() && !abs.exists(),
            "a refused path must not be written on either side"
        );
        // gen-ui widget output is the exception: the directive path must stay where the model wrote it
        let g = files.join("gen-ui").join("widgets").join("w.html");
        let w5 = r.execute(
            &ctx,
            "Write",
            json!({"file_path":g.to_str().unwrap(),"content":"<p/>"}),
        );
        assert!(!w5.is_error, "{}", w5.text);
        assert!(
            g.is_file(),
            "gen-ui widget must land at the path it was written to"
        );
        assert!(
            !ws.join("gen-ui").exists(),
            "and must not be duplicated into the workspace"
        );
        // Read resolves through the same remap
        let rd = r.execute(&ctx, "Read", json!({"file_path":"a.txt"}));
        assert!(rd.text.contains("hi"), "{}", rd.text);
        // paths already inside the workspace stay put
        let c = ws.join("c.txt");
        let w3 = r.execute(
            &ctx,
            "Write",
            json!({"file_path":c.to_str().unwrap(),"content":"z"}),
        );
        assert!(!w3.is_error, "{}", w3.text);
        assert!(c.is_file());
        // a path outside the files dir is untouched by the remap (the sandbox still refuses it)
        let other = d.path().join("other.txt");
        let w4 = r.execute(
            &ctx,
            "Write",
            json!({"file_path":other.to_str().unwrap(),"content":"q"}),
        );
        assert!(
            w4.is_error && w4.text.contains("outside the workspace sandbox"),
            "{}",
            w4.text
        );
        assert!(!other.exists() && !ws.join("..").join("other.txt").exists());
    }

#[test]
    fn absolute_path_never_hits_a_same_named_workspace_file() {
        // The dangerous shape: <files>/agent/harness.json is live app data, and <workspace>/agent/
        // harness.json may exist with unrelated content. The old remap silently swapped them.
        let d = tempfile::tempdir().unwrap();
        let files = d.path().join("files");
        let ws = files.join("workspace");
        fs::create_dir_all(ws.join("agent")).unwrap();
        fs::create_dir_all(files.join("agent")).unwrap();
        fs::write(
            ws.join("agent").join("harness.json"),
            "{\"workspace\":true}",
        )
        .unwrap();
        fs::write(files.join("agent").join("harness.json"), "{\"live\":true}").unwrap();
        let ctx = ctx_for_tests(&files);
        ctx.set_root_remap(files.clone(), ws.clone());
        let r = Registry::with_builtin();
        let live = files.join("agent").join("harness.json");
        let rd = r.execute(&ctx, "Read", json!({"file_path": live.to_str().unwrap()}));
        assert!(
            rd.is_error,
            "the wrong file must never be read silently: {}",
            rd.text
        );
        assert!(!rd.text.contains("workspace\":true"), "{}", rd.text);
        let wr = r.execute(
            &ctx,
            "Write",
            json!({"file_path": live.to_str().unwrap(), "content":"{}"}),
        );
        assert!(wr.is_error, "{}", wr.text);
        let ed = r.execute(
            &ctx,
            "Edit",
            json!({"file_path": live.to_str().unwrap(), "old_string":"true", "new_string":"false"}),
        );
        assert!(ed.is_error, "{}", ed.text);
        let me = r.execute(&ctx, "MultiEdit", json!({"file_path": live.to_str().unwrap(), "edits":[{"old_string":"true","new_string":"false"}]}));
        assert!(me.is_error, "{}", me.text);
        assert_eq!(
            fs::read_to_string(ws.join("agent").join("harness.json")).unwrap(),
            "{\"workspace\":true}"
        );
        assert_eq!(fs::read_to_string(&live).unwrap(), "{\"live\":true}");
    }

    #[test]
    fn read_states_the_range_it_returned_and_the_generic_trim_never_fires() {
        // 4000 lines is well over the registry's trim budget. Read used to hand it all over, the
        // generic trim cut the middle out, and the model got head + "N lines omitted" + tail while
        // Read's own footer claimed a contiguous range it had not returned.
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = crate::Registry::with_builtin();
        let p = d.path().join("big.txt");
        let body: String = (1..=4000).map(|i| format!("line {i} of the file, some padding text\n")).collect();
        fs::write(&p, &body).unwrap();
        let o = r.execute(&ctx, "Read", json!({"file_path": p.to_str().unwrap()}));
        assert!(!o.is_error, "{}", o.text);
        assert!(!o.text.contains("lines omitted"), "the generic trim must not fire: {}", &o.text[..o.text.len().min(400)]);
        assert!(o.text.contains("[showing lines 1-"), "the footer must name the range: {}", &o.text[o.text.len().saturating_sub(300)..]);
        // Read declares READ_MAX_OUTPUT_TOKENS to the registry, so the generic trim (which cuts at
        // the tool's own budget) stays above Read's own budget and cannot cut the middle out. The
        // bound is Read's ceiling in the trim's own chars-per-token convention, plus the footer.
        assert!(
            o.text.len() <= READ_MAX_OUTPUT_TOKENS * 33 / 10 + 1_000,
            "and it must fit the budget: {} bytes",
            o.text.len()
        );
        let mut expect = 1usize;
        for l in o.text.lines() {
            if let Some(n) = l.split('\t').next().and_then(|n| n.trim().parse::<usize>().ok()) {
                assert_eq!(n, expect, "lines must be contiguous");
                expect += 1;
            }
        }
        assert!(expect > 100, "the range should be more than a handful of lines");
    }

    #[test]
    fn a_file_over_the_byte_ceiling_reads_a_partial_view_instead_of_refusing() {
        // TS read-text.ts `readTextFileForModel`: a whole-file read is clamped to
        // READ_MAX_FILE_SIZE_BYTES and then bounded by the token budget, and the model is shown a
        // partial view with a notice. Ours refused outright, so the model spent a whole extra
        // request to be told what the partial view would have shown it.
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = crate::Registry::with_builtin();
        let p = d.path().join("huge.txt");
        let body: String = (1..=40_000)
            .map(|i| format!("line {i} of a large file, some padding text\n"))
            .collect();
        fs::write(&p, &body).unwrap();
        let o = r.execute(&ctx, "Read", json!({"file_path": p.to_str().unwrap()}));
        assert!(
            !o.is_error,
            "a file over the byte ceiling must read, not refuse: {}",
            &o.text[..o.text.len().min(300)]
        );
        assert!(
            o.text.contains("too large to display in full"),
            "the reference's notice says why: {}",
            &o.text[..o.text.len().min(300)]
        );
        assert!(
            o.text.contains("[showing lines 1-"),
            "and the footer says where to continue: {}",
            &o.text[o.text.len().saturating_sub(300)..]
        );
    }

    #[test]
    fn a_read_page_stays_under_the_reference_token_ceiling_and_pages_to_the_end() {
        // The reference's Read budget is READ_MAX_OUTPUT_TOKENS (25,000), so a 3,000-line file is
        // four reads. At the old 24,000-character budget it took twelve, and every page rode every
        // later request: 683k tokens to read one 248 KB file.
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = crate::Registry::with_builtin();
        let p = d.path().join("mid.rs");
        let body: String = (1..=3_000)
            .map(|i| format!("    let value_{i:05} = compute(input, options).unwrap_or_default(); // row {i}\n"))
            .collect();
        fs::write(&p, &body).unwrap();
        let mut offset = 0usize;
        let mut reads = 0usize;
        loop {
            let input = if offset == 0 {
                json!({"file_path": p.to_str().unwrap()})
            } else {
                json!({"file_path": p.to_str().unwrap(), "offset": offset})
            };
            let o = r.execute(&ctx, "Read", input);
            reads += 1;
            assert!(!o.is_error, "{}", &o.text[..o.text.len().min(200)]);
            let tokens = est_read_tokens(&o.text);
            assert!(
                tokens <= READ_MAX_OUTPUT_TOKENS + 500,
                "one page must stay under the reference ceiling, got {tokens} tokens on read {reads}"
            );
            let next = o
                .text
                .lines()
                .rev()
                .find_map(|l| l.split("pass offset=").nth(1))
                .and_then(|t| t.split(|c: char| !c.is_ascii_digit()).next())
                .and_then(|t| t.parse::<usize>().ok());
            match next {
                Some(n) => offset = n,
                None => break,
            }
            assert!(reads < 20, "paging must terminate");
        }
        assert!(
            reads <= 5,
            "3,000 lines at the reference ceiling is four reads; took {reads}"
        );
    }

    #[test]
    fn concurrent_writes_to_one_file_do_not_collide() {
        // Two sessions writing one file in the same process used to share `.name.reev-tmp-PID`, so
        // one write renamed the other's temp file and the loser failed with ENOENT - or worse,
        // published a half-written file.
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("shared.txt");
        let body = |i: usize| format!("writer {i}\n").repeat(64);
        std::thread::scope(|s| {
            let mut hs = vec![];
            for i in 0..8 {
                let p = p.clone();
                let b = body(i);
                hs.push(s.spawn(move || super::write_atomic(&p, &b)));
            }
            for h in hs {
                h.join().unwrap().expect("every write must succeed");
            }
        });
        let got = fs::read_to_string(&p).unwrap();
        assert!(
            (0..8).any(|i| got == body(i)),
            "the file must hold one writer's whole content, not a mix"
        );
    }

    #[test]
    fn edit_over_huge_file_is_refused_before_reading() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let p = d.path().join("big.log");
        fs::write(&p, vec![b'a'; (EDIT_MAX_FILE_SIZE_BYTES + 1) as usize]).unwrap();
        let ps = p.to_str().unwrap();
        let e = r.execute(&ctx, "Edit", json!({"file_path":ps,"old_string":"a","new_string":"b"}));
        assert!(e.is_error && e.text.contains("max"), "{}", e.text);
        let w = r.execute(&ctx, "Write", json!({"file_path":ps,"content":"x"}));
        assert!(w.is_error && w.text.contains("max"), "{}", w.text);
        let m = r.execute(&ctx, "MultiEdit", json!({"file_path":ps,"edits":[{"old_string":"a","new_string":"b"}]}));
        assert!(m.is_error && m.text.contains("max"), "{}", m.text);
        // creating a new file is unaffected
        let np = d.path().join("new.txt");
        let w = r.execute(&ctx, "Write", json!({"file_path":np.to_str().unwrap(),"content":"x"}));
        assert!(!w.is_error, "{}", w.text);
    }

    #[test]
    fn read_write_edit_flow() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let p = d.path().join("a.txt");
        let ps = p.to_str().unwrap();
        let w = r.execute(&ctx, "Write", json!({"file_path":ps,"content":"مرحبا بالعالم\nline two\nline three\n"}));
        assert!(!w.is_error, "{}", w.text);
        // edit before read fails? we wrote it ourselves so tracked; simulate a new session
        let ctx2 = ctx_for_tests(d.path());
        let e = r.execute(&ctx2, "Edit", json!({"file_path":ps,"old_string":"line two","new_string":"LINE 2"}));
        assert!(e.is_error && e.text.contains("not been read"), "{}", e.text);
        let rd = r.execute(&ctx2, "Read", json!({"file_path":ps}));
        assert!(rd.text.contains("     1\tمرحبا بالعالم"), "{}", rd.text);
        let e = r.execute(&ctx2, "Edit", json!({"file_path":ps,"old_string":"line two","new_string":"LINE 2"}));
        assert!(!e.is_error, "{}", e.text);
        assert!(e.text.contains("-line two") && e.text.contains("+LINE 2"));
        assert_eq!(fs::read_to_string(&p).unwrap(), "مرحبا بالعالم\nLINE 2\nline three\n");
        // stale detection
        fs::write(&p, "changed\n").unwrap();
        let e = r.execute(&ctx2, "Edit", json!({"file_path":ps,"old_string":"changed","new_string":"x"}));
        assert!(e.is_error && e.text.contains("modified since"), "{}", e.text);
    }

    #[test]
    fn read_dedupe_offset_limit() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let p = d.path().join("b.txt");
        fs::write(&p, (1..=10).map(|i| format!("l{i}\n")).collect::<String>()).unwrap();
        let ps = p.to_str().unwrap();
        let a = r.execute(&ctx, "Read", json!({"file_path":ps,"offset":3,"limit":2}));
        assert!(a.text.contains("     3\tl3") && a.text.contains("     4\tl4") && !a.text.contains("l5"), "{}", a.text);
        assert!(a.text.contains("offset=5"));
        // A string offset used to be silently ignored and the whole file came back; the schema now
        // rejects it and names the argument. Models do send strings for numbers.
        let b = r.execute(&ctx, "Read", json!({"file_path":ps,"offset":"3","limit":"2"}));
        assert!(b.is_error && b.text.contains("`offset` must be a"), "{}", b.text);
    }

    #[test]
    fn edit_rules() {
        assert!(apply_edit("a a", "a", "b", false).is_err());
        assert_eq!(apply_edit("a a", "a", "b", true).unwrap().content, "b b");
        assert!(apply_edit("x", "x", "x", false).is_err());
        let r = apply_edit("  foo(1)   \nbar\n", "  foo(1)\nbar", "baz", false).unwrap();
        assert_eq!(r.strategy, "line-trimmed");
        assert_eq!(r.content, "baz\n");
        let r = apply_edit("a\r\nb\r\n", "a\nb", "c\nd", false).unwrap();
        assert_eq!(r.content, "c\r\nd\r\n");
    }

    #[test]
    fn multiedit_atomic() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let p = d.path().join("m.txt");
        fs::write(&p, "one two three").unwrap();
        let ps = p.to_str().unwrap();
        r.execute(&ctx, "Read", json!({"file_path":ps}));
        let bad = r.execute(&ctx, "MultiEdit", json!({"file_path":ps,"edits":[{"old_string":"one","new_string":"1"},{"old_string":"zzz","new_string":"3"}]}));
        assert!(bad.is_error);
        assert_eq!(fs::read_to_string(&p).unwrap(), "one two three");
        let ok = r.execute(&ctx, "MultiEdit", json!({"file_path":ps,"edits":[{"old_string":"one","new_string":"1"},{"old_string":"two","new_string":"2"}]}));
        assert!(!ok.is_error, "{}", ok.text);
        assert_eq!(fs::read_to_string(&p).unwrap(), "1 2 three");
    }

    #[test]
    fn sandbox_blocks_outside() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let o = r.execute(&ctx, "Read", json!({"file_path":"/etc/hostname"}));
        assert!(o.is_error && o.text.contains("sandbox"), "{}", o.text);
        let o = r.execute(&ctx, "Write", json!({"file_path":"../escape.txt","content":"x"}));
        assert!(o.is_error && o.text.contains("sandbox"), "{}", o.text);
    }

    #[test]
    fn write_through_prefetch_serves_post_edit_read() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let p = d.path().join("wt.txt");
        let ps = p.to_str().unwrap();
        r.execute(&ctx, "Write", json!({"file_path": ps, "content": "v1\n"}));
        let rd = r.execute(&ctx, "Read", json!({"file_path": ps}));
        assert!(!rd.is_error, "{}", rd.text);
        // the first read was served by the Write's write-through entry, no disk read
        assert!(ctx.prefetch.stats.hits.load(std::sync::atomic::Ordering::SeqCst) >= 1, "post-write read should hit the write-through entry");
        r.execute(&ctx, "Edit", json!({"file_path": ps, "old_string": "v1", "new_string": "v2"}));
        let rd = r.execute(&ctx, "Read", json!({"file_path": ps}));
        assert!(rd.text.contains("v2"), "{}", rd.text);
        assert!(ctx.prefetch.stats.stale.load(std::sync::atomic::Ordering::SeqCst) == 0, "no stale serves in this flow");
        // external modification invalidates the entry (mtime/len change) -> real disk read
        std::thread::sleep(std::time::Duration::from_millis(5));
        fs::write(&p, "external\n").unwrap();
        let rd = r.execute(&ctx, "Read", json!({"file_path": ps}));
        assert!(rd.text.contains("external"), "external edit must never be masked by the cache: {}", rd.text);
    }

    #[test]
    fn long_arabic_line_truncates_on_char_boundary() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let p = d.path().join("ar.txt");
        fs::write(&p, "ع".repeat(5000)).unwrap();
        let o = r.execute(&ctx, "Read", json!({"file_path":p.to_str().unwrap()}));
        assert!(!o.is_error && o.text.contains("[line truncated]"));
    }

    #[test]
    fn history_hook_wraps_edits() {
        use std::sync::{Arc, Mutex};
        struct H(Mutex<Vec<String>>);
        impl crate::ports::FileHistoryPort for H {
            fn before_edit(&self, s: &str, t: &str, _r: &std::path::Path, p: &[PathBuf]) -> Result<(), String> {
                self.0.lock().unwrap().push(format!("before {s} {t} {}", p.len()));
                Err("store down".into())
            }
            fn after_edit(&self, s: &str, t: &str, _r: &std::path::Path, p: &[PathBuf]) -> Result<(), String> {
                self.0.lock().unwrap().push(format!("after {s} {t} {}", p.len()));
                Ok(())
            }
        }
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let h = Arc::new(H(Mutex::new(vec![])));
        *ctx.history.lock().unwrap() = Some(h.clone());
        ctx.call.lock().unwrap().session_id = "s1".into();
        ctx.call.lock().unwrap().turn_id = "t1".into();
        let r = crate::Registry::with_builtin();
        let p = d.path().join("ع.txt");
        let o = r.execute(&ctx, "Write", json!({"file_path":p.to_str().unwrap(),"content":"مرحبا"}));
        assert!(!o.is_error);
        assert_eq!(*h.0.lock().unwrap(), vec!["before s1 t1 1", "after s1 t1 1"]);
    }
}

#[cfg(test)]
mod matcher_tests {
    use super::*;

    #[test]
    fn quote_normalized_matches_and_preserves_file_style() {
        // file uses curly quotes, model sent straight quotes
        let r = apply_edit("say \u{201C}hi\u{201D} loudly", "say \"hi\" loudly", "say \"bye\" loudly", false).unwrap();
        assert_eq!(r.strategy, "quote-normalized");
        assert_eq!(r.content, "say \u{201C}bye\u{201D} loudly");
    }

    /// The fallback chain changed shape: it is evaluated one strategy at a time instead of building
    /// every strategy's candidates up front, the quote stage is skipped when old_string carries no
    /// quote character, and `indentation-flexible` is gone because `line-trimmed` subsumes it. None
    /// of that may change which candidate the matcher chooses or what it writes, so this table pins
    /// both for every strategy, for the ambiguity cases, and for the two ways the quote stage can be
    /// skipped. A row that starts failing means the shape change altered a result, not a cost.
    #[test]
    fn matcher_equivalence_table() {
        struct Case {
            name: &'static str,
            content: &'static str,
            old: &'static str,
            new: &'static str,
            replace_all: bool,
            strategy: Option<&'static str>,
            expected: &'static str,
        }
        let cases = [
            Case { name: "exact", content: "alpha\nbeta\n", old: "beta", new: "B", replace_all: false, strategy: Some("exact"), expected: "alpha\nB\n" },
            Case { name: "exact ambiguous", content: "a a", old: "a", new: "b", replace_all: false, strategy: None, expected: "Found 2 matches" },
            Case { name: "exact replace_all", content: "a a", old: "a", new: "b", replace_all: true, strategy: Some("exact"), expected: "b b" },
            Case { name: "quote-normalized", content: "say \u{201C}hi\u{201D} loudly", old: "say \"hi\" loudly", new: "say \"bye\" loudly", replace_all: false, strategy: Some("quote-normalized"), expected: "say \u{201C}bye\u{201D} loudly" },
            Case { name: "quote-normalized after multi-byte text", content: "\u{645}\u{631}\u{62D}\u{628}\u{627} \u{201C}hi\u{201D} tail", old: "\"hi\" tail", new: "\"bye\" tail", replace_all: false, strategy: Some("quote-normalized"), expected: "\u{645}\u{631}\u{62D}\u{628}\u{627} \u{201C}bye\u{201D} tail" },
            Case { name: "line-number-stripped", content: "alpha\nbeta\ngamma\n", old: "2: beta", new: "BETA", replace_all: false, strategy: Some("line-number-stripped"), expected: "alpha\nBETA\ngamma\n" },
            Case { name: "line-number-stripped tab", content: "alpha\nbeta\n", old: "1\talpha", new: "A", replace_all: false, strategy: Some("line-number-stripped"), expected: "A\nbeta\n" },
            Case { name: "escape-normalized", content: "one\ntwo\n", old: "one\\ntwo", new: "1\n2", replace_all: false, strategy: Some("escape-normalized"), expected: "1\n2\n" },
            Case { name: "unicode-escape-normalized", content: "price: 5\u{20AC} total", old: "price: 5\\u20AC total", new: "price: 6\u{20AC} total", replace_all: false, strategy: Some("unicode-escape-normalized"), expected: "price: 6\u{20AC} total" },
            Case { name: "line-trimmed", content: "  fn a() {\n    body\n  }\n", old: "fn a() {\nbody\n}", new: "fn a() {\n  new_body\n}", replace_all: false, strategy: Some("line-trimmed"), expected: "  fn a() {\n    new_body\n  }\n" },
            // the needle that used to reach indentation-flexible: line-trimmed matches it first, and
            // must still match it now that indentation-flexible is gone
            Case { name: "indentation needle", content: "fn a() {\n    body\n}\n", old: "    fn a() {\n        body\n    }", new: "fn a() {\n    other\n}", replace_all: false, strategy: Some("line-trimmed"), expected: "fn a() {\nother\n}\n" },
            Case { name: "ambiguous via line-trimmed", content: "a\nx\nb\nx\n", old: " x ", new: "y", replace_all: false, strategy: None, expected: "via line-trimmed matching" },
            // a needle with no quote character in a file that has one: the quote stage is skipped
            // entirely now, and exact matching is what answers it
            Case { name: "quote-free needle, curly file", content: "say \u{2018}hi\u{2019} and 42", old: "42", new: "43", replace_all: false, strategy: Some("exact"), expected: "say \u{2018}hi\u{2019} and 43" },
            Case { name: "no match", content: "alpha\n", old: "zzz", new: "y", replace_all: false, strategy: None, expected: "String to replace not found" },
        ];
        for c in cases {
            match apply_edit(c.content, c.old, c.new, c.replace_all) {
                Ok(a) => {
                    let want = c.strategy.unwrap_or_else(|| panic!("{}: expected an error, got strategy {}", c.name, a.strategy));
                    assert_eq!(a.strategy, want, "{}: wrong strategy", c.name);
                    assert_eq!(a.content, c.expected, "{}: wrong content", c.name);
                }
                Err(e) => {
                    assert!(c.strategy.is_none(), "{}: expected strategy {:?}, got error {e}", c.name, c.strategy);
                    assert!(e.to_string().contains(c.expected), "{}: wrong error {e}", c.name);
                }
            }
        }
    }

    #[test]
    fn line_number_prefixes_stripped() {
        // model pasted Read output back as old_string
        let r = apply_edit("alpha\nbeta\ngamma\n", "2: beta", "BETA", false).unwrap();
        assert_eq!(r.strategy, "line-number-stripped");
        assert_eq!(r.content, "alpha\nBETA\ngamma\n");
        let r = apply_edit("alpha\nbeta\n", "1\talpha", "A", false).unwrap();
        assert_eq!(r.strategy, "line-number-stripped");
        assert_eq!(r.content, "A\nbeta\n");
    }

    #[test]
    fn escape_normalized_unescapes_newlines() {
        let r = apply_edit("one\ntwo\n", "one\\ntwo", "1\n2", false).unwrap();
        assert_eq!(r.strategy, "escape-normalized");
        assert_eq!(r.content, "1\n2\n");
    }

    #[test]
    fn unicode_escape_normalized() {
        let r = apply_edit("price: 5\u{20AC} total", "price: 5\\u20AC total", "price: 6\u{20AC} total", false).unwrap();
        assert_eq!(r.strategy, "unicode-escape-normalized");
        assert_eq!(r.content, "price: 6\u{20AC} total");
    }

    #[test]
    fn indentation_flexible_multiline() {
        let file = "fn f() {\n        let a = 1;\n        let b = 2;\n}\n";
        let r = apply_edit(file, "let a = 1;\n    let b = 2;", "let a = 9;\n    let b = 9;", false).unwrap();
        assert_eq!(r.strategy, "line-trimmed");
        assert!(r.content.contains("let a = 9;") && r.content.contains("let b = 9;"), "{}", r.content);
    }

    #[test]
    fn indentation_flexible_writes_at_the_files_indent() {
        // The model's new_string carries the model's indent; written as-is it lands at the wrong
        // depth. The file's indent wins, and the relative shape of new_string is kept.
        let file = "def f():\n    if x:\n        return 1\n";
        let r = apply_edit(file, "if x:\nreturn 1", "if x:\n    return 2", false).unwrap();
        assert_eq!(r.strategy, "line-trimmed");
        assert_eq!(r.content, "def f():\n    if x:\n        return 2\n");
    }

    #[test]
    fn fuzzy_match_reports_one_replacement_and_the_strategy() {
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = crate::Registry::with_builtin();
        let p = d.path().join("s.rs");
        fs::write(&p, "fn f() {\n        let a = 1;\n        let b = 2;\n}\n").unwrap();
        let ps = p.to_str().unwrap();
        r.execute(&ctx, "Read", json!({"file_path":ps}));
        let o = r.execute(&ctx, "Edit", json!({"file_path":ps,"old_string":"let a = 1;\nlet b = 2;","new_string":"let a = 9;\nlet b = 9;"}));
        assert!(!o.is_error, "{}", o.text);
        assert!(o.text.contains("(1 replacement)"), "one replacement happened, so say one: {}", o.text);
        assert!(o.text.contains("matched via line-trimmed"), "the model must be told the match was approximate: {}", o.text);
    }

    #[test]
    fn multiedit_reports_the_strategy() {
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = crate::Registry::with_builtin();
        let p = d.path().join("m.rs");
        fs::write(&p, "fn f() {\n        let a = 1;\n        let b = 2;\n}\n").unwrap();
        let ps = p.to_str().unwrap();
        r.execute(&ctx, "Read", json!({"file_path":ps}));
        let o = r.execute(&ctx, "MultiEdit", json!({"file_path":ps,"edits":[{"old_string":"let a = 1;\nlet b = 2;","new_string":"let a = 9;\nlet b = 9;"}]}));
        assert!(!o.is_error, "{}", o.text);
        assert!(o.text.contains("matched via"), "MultiEdit must name the strategy too: {}", o.text);
    }

    #[test]
    fn block_anchor_is_gone() {
        // A block whose first and last lines match but whose middle has drifted must now fail rather
        // than replace text the model never saw. The old matcher accepted >= 0.8 average similarity.
        let file = "START\nsomething slightly different here\nEND\n";
        let e = apply_edit(file, "START\nsomething slightly diffrent here\nEND", "START\nnew middle\nEND", false).unwrap_err();
        assert!(e.to_string().contains("not found"), "{e}");
    }

    #[test]
    fn identical_blocks_are_ambiguous_not_first_wins() {
        // BEHAVIOUR CHANGE: this used to dedupe candidates by value and replace the first, reporting
        // "2 replacements" while making one - the file still held the other. Two places the edit
        // could apply is ambiguity, exactly as two exact matches are, so it now refuses.
        let e = apply_edit("x = 1;\nx = 1;\n", " x = 1; ", "x = 2;", false).unwrap_err();
        assert!(e.to_string().contains("2 matches"), "{e}");
    }

    #[test]
    fn distinct_broad_matches_are_ambiguous() {
        let e = apply_edit("x = 1;\ny = 1;\n", "x = 1;", "x = 2;", false);
        // exact single match here, so use a trimmed variant that only a broad matcher finds twice
        let e2 = apply_edit("  a += 1;\n    a += 1;\n", "a += 1;", "a += 2;", false).unwrap_err();
        assert!(e2.to_string().contains("context"), "{e2}");
        let _ = e;
    }

    #[test]
    fn replace_all_skips_broad_matchers() {
        // under replace_all only exact/quote/escape families apply: a multi-line old_string
        // that exact search cannot find must not be fuzzy-matched
        assert!(apply_edit("  foo\n  foo\n", "foo\nfoo", "bar", true).is_err());
        assert_eq!(apply_edit("foo\nfoo\n", "foo", "bar", true).unwrap().content, "bar\nbar\n");
    }
}
