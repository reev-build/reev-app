//! Grep (ripgrep-compatible surface on the `regex` + `ignore` crates), Glob, LS.
use crate::{bool_arg, glob, num_arg, str_arg, Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use regex::RegexBuilder;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

pub fn tools() -> Vec<Arc<dyn Tool>> {
    vec![Arc::new(Grep), Arc::new(Glob), Arc::new(Ls), Arc::new(crate::semantic::CodeSearch::new())]
}

const MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;
const GLOB_LIMIT: usize = 100;
/// One emitted Grep content line never exceeds this; a minified single-line file must not
/// dump megabytes into the context before the result budget even sees it.
const MAX_LINE_CHARS: usize = 2000;

fn clip_line(line: &str) -> String {
    let n = line.chars().count();
    if n <= MAX_LINE_CHARS {
        return line.to_string();
    }
    let head: String = line.chars().take(MAX_LINE_CHARS).collect();
    format!("{head}… [line truncated, {n} chars total]")
}

/// The search root, refusing an absolute path the workspace remap would have moved and reporting a
/// moved relative one. `root_of` stays for the permission check, which only needs a path.
fn root_reported(ctx: &ToolCtx, input: &Value) -> Result<(PathBuf, String), ToolError> {
    let raw = input
        .get("path")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty() && *s != "undefined" && *s != "null");
    match raw {
        Some(p) => {
            let (root, note) = ctx.resolve_or_refuse(p).map_err(ToolError::InvalidInput)?;
            Ok((root, note.unwrap_or_default()))
        }
        None => Ok((root_of(ctx, input), String::new())),
    }
}

fn root_of(ctx: &ToolCtx, input: &Value) -> PathBuf {
    match input.get("path").and_then(Value::as_str).filter(|s| !s.is_empty() && *s != "undefined" && *s != "null") {
        Some(p) => ctx.resolve(p),
        None => ctx.cwd(),
    }
}

/// The path a model reads. Relative to the session's working directory when it lands inside it, absolute
/// when it does not - the same rule the reference formats Grep output by (`toDisplayPath`,
/// apps/zcode-cli/packages/core/src/tool/handlers/grep.ts:249-255). Absolute paths in every Grep result
/// cost the workspace prefix on every line the model reads, which is context paid for nothing.
fn display_path(ctx: &ToolCtx, p: &Path) -> String {
    let base = ctx.cwd();
    match p.strip_prefix(&base) {
        Ok(rel) if !rel.as_os_str().is_empty() => rel.to_string_lossy().replace('\\', "/"),
        _ => p.to_string_lossy().to_string(),
    }
}

pub(crate) fn walker(root: &Path) -> ignore::WalkBuilder {
    let mut b = ignore::WalkBuilder::new(root);
    b.require_git(false).sort_by_file_path(|a, b| a.cmp(b));
    b.filter_entry(|e| e.file_name() != ".git");
    b
}

/// Grep's walk, which is the reference's: rg searches hidden files (`--hidden`) and applies
/// .gitignore rules only inside a repo (its default). `.git` is excluded by name before the walk can
/// descend into it, which is the one exception rg makes too - showing dotfiles must not start
/// returning loose objects and refs. The other tools keep `walker()` above: RepoMap, LS and
/// CodeSearch have no reference counterpart and their tests pin the opposite selection.
fn grep_walker(root: &Path) -> ignore::WalkBuilder {
    let mut b = ignore::WalkBuilder::new(root);
    b.hidden(false).sort_by_file_path(|a, b| a.cmp(b));
    b.filter_entry(|e| e.file_name() != ".git");
    b
}

/// Every `type` name the tools accept, in the order the refusal lists them.
pub(crate) const TYPE_NAMES: &[&str] = &[
    "js", "ts", "py", "rust", "go", "java", "kotlin", "c", "cpp", "md", "json", "yaml", "toml",
    "html", "css", "sh", "swift", "ruby", "txt", "sql", "xml", "log", "dart", "php", "lua",
];

/// The globs a `type` filter turns into.
///
/// The reference passes one `--glob` per extension and accepts any name it can turn into one: a
/// name its own table does not know becomes `*.{name}`, so `vue` searches .vue files instead of
/// failing. Ours refused every name outside a fixed list, which cost the model every type we had
/// not enumerated - and an error the model can read is not worth more than the answer it asked for.
/// So: the table below when it knows the name (it carries the long spellings and the types that
/// span several extensions), `*.{name}` when it does not, and `None` only for a name that cannot
/// be a glob at all. Case is ignored and a leading dot is dropped, as the reference does.
pub(crate) fn type_globs(t: &str) -> Option<Vec<String>> {
    let t = t.trim().to_ascii_lowercase();
    let t = t.strip_prefix('.').unwrap_or(&t);
    if let Some(known) = known_type_globs(t) {
        return Some(known.iter().map(|g| (*g).to_string()).collect());
    }
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '+' | '-')) {
        return None;
    }
    Some(vec![format!("*.{t}"), format!("**/*.{t}")])
}

/// The names we know, and the extensions each stands for. Not rg's table: it is the set a model
/// actually types, and the fallback above covers everything else.
fn known_type_globs(t: &str) -> Option<&'static [&'static str]> {
    Some(match t {
        "js" | "javascript" => &["*.js", "*.jsx", "*.mjs", "*.cjs"],
        "ts" | "typescript" => &["*.ts", "*.tsx", "*.mts", "*.cts"],
        "py" | "python" => &["*.py", "*.pyi"],
        "rust" | "rs" => &["*.rs"],
        "go" | "golang" => &["*.go"],
        "java" => &["*.java"],
        "kotlin" | "kt" => &["*.kt", "*.kts"],
        "c" => &["*.c", "*.h"],
        "cpp" | "c++" | "cxx" => &["*.cpp", "*.cc", "*.cxx", "*.hpp", "*.hh", "*.h"],
        "md" | "markdown" => &["*.md", "*.markdown"],
        "json" => &["*.json"],
        "yaml" | "yml" => &["*.yaml", "*.yml"],
        "toml" => &["*.toml"],
        "html" | "htm" => &["*.html", "*.htm"],
        "css" | "scss" => &["*.css", "*.scss"],
        "sh" | "shell" | "bash" => &["*.sh", "*.bash", "*.zsh"],
        "swift" => &["*.swift"],
        "rb" | "ruby" => &["*.rb"],
        "txt" | "text" => &["*.txt"],
        "sql" => &["*.sql"],
        "xml" => &["*.xml"],
        "log" => &["*.log"],
        "dart" => &["*.dart"],
        "php" => &["*.php"],
        "lua" => &["*.lua"],
        _ => return None,
    })
}

/// The refusal for a `type` that cannot be a glob at all. Only the character set is refused now:
/// the reference would build a pattern that matches nothing, which reads to the model as an empty
/// tree rather than a mistake in the argument.
pub(crate) fn bad_type(t: &str) -> ToolError {
    ToolError::InvalidInput(format!(
        "invalid file type {t:?}: a type is letters, digits, '_', '+' or '-', as in \"vue\" or \"ts\". Known types: {}",
        TYPE_NAMES.join(", ")
    ))
}

/// The `type` filter from the input. An absent, empty or whitespace value means "no type filter",
/// not an error: an empty string used to be refused as an unknown file type.
pub(crate) fn type_filter(input: &Value) -> Result<Option<Vec<String>>, ToolError> {
    match input.get("type").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
        Some(t) => type_globs(t).map(Some).ok_or_else(|| bad_type(t)),
        None => Ok(None),
    }
}

// ---------------------------------------------------------------- Grep
pub struct Grep;
impl Tool for Grep {
    fn name(&self) -> &str {
        "Grep"
    }
    fn description(&self) -> String {
        crate::contract::get("Grep").unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        let mut schema = json!({"type":"object","properties":{
            "pattern":{"type":"string","description":"The regular expression pattern to search for in file contents"},
            "path":{"type":"string","description":"File or directory to search in. Defaults to current working directory."},
            "glob":{"type":"string","description":"Glob pattern to filter files (e.g. \"*.js\", \"*.{ts,tsx}\")"},
            "output_mode":{"type":"string","enum":["content","files_with_matches","count"]},
            "-B":{"type":"number"},"-A":{"type":"number"},"-C":{"type":"number"},"context":{"type":"number"},
            "-n":{"type":"boolean","description":"Show line numbers (content mode). Defaults to true."},
            "-i":{"type":"boolean"},"-o":{"type":"boolean","description":"Only matching parts (content mode). Requires output_mode: \"content\", ignored otherwise. Defaults to false."},
            "type":{"type":"string","description":"Only files of this type. Known names: js, ts, py, rust, go, java, kotlin, c, cpp, md, json, yaml, toml, html, css, sh, swift, ruby, txt, sql, xml, log, dart, php, lua, and the long spellings such as typescript, text and python. Any other name matches that extension, so vue searches *.vue. Omit it to search every file."},
            "head_limit":{"type":"number"},"offset":{"type":"number"},
            "multiline":{"type":"boolean"}
        },"required":["pattern"],"additionalProperties":false});
        crate::contract::fill_property_descriptions(&mut schema, "Grep");
        schema
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn permission_target(&self, input: &Value) -> Option<String> {
        input.get("path").and_then(Value::as_str).map(str::to_string)
    }
    fn paths(&self, ctx: &ToolCtx, input: &Value) -> Vec<PathBuf> {
        vec![root_of(ctx, input)]
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let started = std::time::Instant::now();
        let pat = str_arg(&input, "pattern")?;
        let multiline = bool_arg(&input, "multiline").unwrap_or(false);
        let re = RegexBuilder::new(pat)
            .case_insensitive(bool_arg(&input, "-i").unwrap_or(false))
            .multi_line(true)
            .dot_matches_new_line(multiline)
            .size_limit(20 << 20)
            .build()
            .map_err(|e| ToolError::InvalidInput(format!("invalid regex: {e}")))?;
        let mode = input.get("output_mode").and_then(Value::as_str).unwrap_or("files_with_matches").to_string();
        let ctx_n = num_arg(&input, "context").or_else(|| num_arg(&input, "-C"));
        let before = num_arg(&input, "-B").or(ctx_n).unwrap_or(0).max(0) as usize;
        let after = num_arg(&input, "-A").or(ctx_n).unwrap_or(0).max(0) as usize;
        let show_n = bool_arg(&input, "-n").unwrap_or(true);
        let only = bool_arg(&input, "-o").unwrap_or(false);
        let head = num_arg(&input, "head_limit").unwrap_or(250).max(0) as usize;
        let offset = num_arg(&input, "offset").unwrap_or(0).max(0) as usize;
        let gl = input.get("glob").and_then(Value::as_str).map(str::to_string);
        let ty = type_filter(&input)?;
        let (root, note) = root_reported(ctx, &input)?;
        if !root.exists() {
            return Err(ToolError::NotFound(format!("Path does not exist: {}", root.display())));
        }
        // The walk is consumed one entry at a time. Collecting it first cost ~74 bytes of peak
        // per file in the tree (~23 MB at 200k files) for a list that is only ever read in order
        // and then dropped; the output does not depend on the list existing.
        let one: Option<PathBuf> = if root.is_file() { Some(root.clone()) } else { None };
        let walked = if one.is_none() {
            Some(grep_walker(&root).build().filter_map(Result::ok).filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false)).map(|e| e.into_path()))
        } else {
            None
        };
        let mut entries: Vec<String> = vec![];
        // Totals for the contract-shaped meta: files with at least one match, and matches found.
        let mut matched_files: Vec<String> = vec![];
        let mut num_matches: usize = 0;
        let want = if head == 0 { usize::MAX } else { offset.saturating_add(head).saturating_add(1) };
        let files_iter: Box<dyn Iterator<Item = PathBuf>> = match one {
            Some(p) => Box::new(std::iter::once(p)),
            None => Box::new(walked.expect("walker built when root is not a file")),
        };
        for f in files_iter {
            if ctx.cancelled() {
                return Err(ToolError::Cancelled);
            }
            if entries.len() >= want {
                break;
            }
            let rel = f.strip_prefix(&root).unwrap_or(&f).to_string_lossy().replace('\\', "/");
            if root.is_dir() {
                if let Some(g) = &gl {
                    if !glob::matches_path(g, &rel) {
                        continue;
                    }
                }
                if let Some(tg) = ty.as_deref() {
                    if !tg.iter().any(|g| glob::matches_path(g, &rel)) {
                        continue;
                    }
                }
            }
            let Ok(meta) = fs::metadata(&f) else { continue };
            if meta.len() > MAX_FILE_BYTES {
                continue;
            }
            let Ok(bytes) = fs::read(&f) else { continue };
            if bytes[..bytes.len().min(8000)].contains(&0) {
                continue;
            }
            let text = String::from_utf8_lossy(&bytes);
            let shown = display_path(ctx, &f);
            match mode.as_str() {
                "files_with_matches" => {
                    if re.is_match(&text) {
                        entries.push(shown.clone());
                        matched_files.push(shown.clone());
                        num_matches += 1;
                    }
                }
                "count" => {
                    let n = if multiline { re.find_iter(&text).count() } else { text.lines().filter(|l| re.is_match(l)).count() };
                    if n > 0 {
                        entries.push(format!("{shown}:{n}"));
                        matched_files.push(shown.clone());
                        num_matches += n;
                    }
                }
                "content" => {
                    let lines: Vec<&str> = text.lines().collect();
                    // line numbers (0-based) that match
                    // (first matching line, last matching line, the matches themselves). The last line matters:
                    // a match that spans lines used to record only where it started, so content mode printed the
                    // first line and dropped the rest - half a match with no sign the rest existed.
                    let mut hits: Vec<(usize, usize, Vec<String>)> = vec![];
                    if multiline {
                        let mut starts = vec![0usize];
                        for (i, b) in text.bytes().enumerate() {
                            if b == b'\n' {
                                starts.push(i + 1);
                            }
                        }
                        for m in re.find_iter(&text) {
                            let ln = starts.partition_point(|s| *s <= m.start()) - 1;
                            // The line the match ends on: the last byte it consumed, not the byte after it, so a
                            // match ending in a newline does not claim the following line.
                            let last_byte = m.end().saturating_sub(1).max(m.start());
                            let end_ln = starts.partition_point(|s| *s <= last_byte).saturating_sub(1);
                            hits.push((ln, end_ln, vec![m.as_str().to_string()]));
                        }
                    } else {
                        for (i, l) in lines.iter().enumerate() {
                            if re.is_match(l) {
                                hits.push((i, i, re.find_iter(l).map(|m| m.as_str().to_string()).collect()));
                            }
                        }
                    }
                    if hits.is_empty() {
                        continue;
                    }
                    matched_files.push(shown.clone());
                    num_matches += hits.len();
                    if only {
                        for (ln, _, ms) in &hits {
                            for m in ms.iter().filter(|m| !m.is_empty()) {
                                let m = clip_line(m);
                                entries.push(if show_n { format!("{shown}:{}:{m}", ln + 1) } else { format!("{shown}:{m}") });
                            }
                        }
                        continue;
                    }
                    // merge context windows
                    let mut last_end: Option<usize> = None;
                    let hit_set: std::collections::HashSet<usize> =
                        hits.iter().flat_map(|(a, b, _)| *a..=*b).collect();
                    for (ln, end_ln, _) in &hits {
                        let s = ln.saturating_sub(before);
                        let e = (end_ln + after).min(lines.len().saturating_sub(1));
                        let from = match last_end {
                            Some(le) if s <= le + 1 => le + 1,
                            Some(_) => {
                                entries.push("--".into());
                                s
                            }
                            None => s,
                        };
                        if last_end.map(|le| e <= le).unwrap_or(false) {
                            continue;
                        }
                        for (i, line) in lines.iter().enumerate().take(e + 1).skip(from) {
                            let sep = if hit_set.contains(&i) { ':' } else { '-' };
                            let line = clip_line(line);
                            entries.push(if show_n { format!("{shown}{sep}{}{sep}{}", i + 1, line) } else { format!("{shown}{sep}{}", line) });
                        }
                        last_end = Some(e);
                    }
                }
                other => return Err(ToolError::InvalidInput(format!("unknown output_mode: {other}"))),
            }
        }
        let total = entries.len();
        let page: Vec<String> = entries.into_iter().skip(offset).take(if head == 0 { usize::MAX } else { head }).collect();
        // A content line from a credential-store file is masked value-side before the model sees it,
        // and the file decides, never the shape of the line: the registry hands Grep the file-content
        // policy, which carries no `key=value` rule because that rule cannot tell a secret from
        // `max_output_tokens: Option<usize>`. Read gets its own masking from its target path, which
        // says nothing about the files a search chose, so this is the only place the hit's own file
        // is known. The count is taken over the page, so it describes exactly what is shown.
        let secret_files: Vec<&String> = matched_files.iter().filter(|p| crate::scrub::is_secret_file(p)).collect();
        let mut redacted = 0usize;
        let page: Vec<String> = if secret_files.is_empty() {
            page
        } else {
            page.into_iter()
                .map(|line| {
                    if secret_files.iter().any(|p| line.starts_with(p.as_str())) {
                        let (masked, n) = crate::scrub::mask_env_assignment(&line);
                        redacted += n;
                        masked
                    } else {
                        line
                    }
                })
                .collect()
        };
        let truncated = head != 0 && total > offset + head;
        let mut text = if page.is_empty() {
            if offset > 0 && total > 0 {
                // matches exist but the page starts past them; "No matches found" would be wrong
                format!("[offset {offset} is past the {total} result(s); continue with a smaller offset]")
            } else {
                "No matches found".to_string()
            }
        } else {
            page.join("\n")
        };
        if page.is_empty() && offset == 0 && !bool_arg(&input, "-i").unwrap_or(false) {
            text.push_str(&ci_hint(&root, pat, multiline, gl.as_deref(), ty.as_deref()));
        }
        if truncated {
            text.push_str(&format!("\n[results truncated at head_limit={head}; use offset={} to continue]", offset + head));
        }
        // The result shape is the contract's, field for field: required mode/durationMs/numFiles/
        // filenames/truncated, optional numLines/numMatches/appliedLimit/appliedOffset, and
        // nothing outside that set (the schema is additionalProperties:false). `numFiles` and
        // `numMatches` count every match found, not just the returned page, so a truncated result
        // still tells the caller how much it is not seeing.
        if redacted > 0 {
            text.push_str(&format!("\n[scrub: {redacted} value(s) redacted]"));
        }
        text.push_str(&note);
        Ok(ToolOutput::ok(text).with_meta(json!({
            "mode": mode,
            "durationMs": started.elapsed().as_millis() as u64,
            "numFiles": matched_files.len(),
            "filenames": matched_files,
            "truncated": truncated,
            "numLines": page.len(),
            "numMatches": num_matches,
            "appliedLimit": if head == 0 { 0 } else { head },
            "appliedOffset": offset,
        })))
    }
}

/// Zero results with a case-sensitive pattern: say so when a case-insensitive search would have found something.
fn ci_hint(root: &Path, pat: &str, multiline: bool, gl: Option<&str>, ty: Option<&[String]>) -> String {
    let Ok(re) = RegexBuilder::new(pat).case_insensitive(true).multi_line(true).dot_matches_new_line(multiline).size_limit(20 << 20).build() else { return String::new() };
    let files: Vec<PathBuf> = if root.is_file() { vec![root.to_path_buf()] } else { grep_walker(root).build().filter_map(Result::ok).filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false)).map(|e| e.into_path()).collect() };
    let mut found = vec![];
    for f in files {
        let rel = f.strip_prefix(root).unwrap_or(&f).to_string_lossy().replace('\\', "/");
        if root.is_dir() && (gl.map(|g| !glob::matches_path(g, &rel)).unwrap_or(false) || ty.map(|tg| !tg.iter().any(|g| glob::matches_path(g, &rel))).unwrap_or(false)) {
            continue;
        }
        let Ok(meta) = fs::metadata(&f) else { continue };
        if meta.len() > MAX_FILE_BYTES {
            continue;
        }
        let Ok(bytes) = fs::read(&f) else { continue };
        if bytes[..bytes.len().min(8000)].contains(&0) {
            continue;
        }
        if re.is_match(&String::from_utf8_lossy(&bytes)) {
            found.push(rel);
            if found.len() >= 3 {
                break;
            }
        }
    }
    if found.is_empty() {
        String::new()
    } else {
        format!("\n[hint: no case-sensitive match, but {} case-insensitively (e.g. {}). Retry with -i, or try CodeSearch for a meaning-based search.]", if found.len() >= 3 { "3+ files match" } else { "some files match" }, found.join(", "))
    }
}

// ---------------------------------------------------------------- Glob
pub struct Glob;
impl Tool for Glob {
    fn name(&self) -> &str {
        "Glob"
    }
    fn description(&self) -> String {
        crate::contract::get("Glob").unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        let mut schema = json!({"type":"object","properties":{
            "pattern":{"type":"string","description":"The glob pattern to match files against"},
            "path":{"type":"string"}
        },"required":["pattern"],"additionalProperties":false});
        crate::contract::fill_property_descriptions(&mut schema, "Glob");
        schema
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn permission_target(&self, input: &Value) -> Option<String> {
        input.get("path").and_then(Value::as_str).map(str::to_string)
    }
    fn paths(&self, ctx: &ToolCtx, input: &Value) -> Vec<PathBuf> {
        vec![root_of(ctx, input)]
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let started = std::time::Instant::now();
        let mut pat = str_arg(&input, "pattern")?.to_string();
        let (mut root, note) = root_reported(ctx, &input)?;
        let mut anchored = false;
        let mut literal = false;
        if Path::new(&pat).is_absolute() {
            let pb = PathBuf::from(&pat);
            // split at the first glob metachar
            let comps: Vec<_> = pb.components().collect();
            let mut base = PathBuf::new();
            let mut rest = vec![];
            let mut found_meta = false;
            for (i, c) in comps.iter().enumerate() {
                let s = c.as_os_str().to_string_lossy();
                if s.contains(['*', '?', '[', '{']) {
                    rest = comps[i..].iter().map(|c| c.as_os_str().to_string_lossy().to_string()).collect();
                    found_meta = true;
                    break;
                }
                base.push(c.as_os_str());
            }
            literal = !found_meta;
            root = ctx.resolve(&base.to_string_lossy());
            anchored = true;
            pat = rest.join("/");
            if pat.is_empty() {
                pat = "*".into();
            }
        }
        if !root.is_dir() {
            // An absolute pattern naming one literal file (no metachars) returns that file
            // instead of a misleading "Directory does not exist".
            if literal && root.is_file() {
                let p = root.to_string_lossy().to_string();
                return Ok(ToolOutput::ok(p.clone()).with_meta(json!({"durationMs":started.elapsed().as_millis() as u64,"numFiles":1,"filenames":[p],"truncated":false})));
            }
            return Err(ToolError::NotFound(format!("Directory does not exist: {}", root.display())));
        }
        let re = glob::to_regex(&pat).ok_or_else(|| ToolError::InvalidInput("invalid glob pattern".into()))?;
        // Only the newest GLOB_LIMIT entries can ever be returned, so the candidate set is
        // bounded: past a small margin it is pruned back to the winners. Holding every match
        // cost ~114 bytes of peak per file in the tree (~23 MB at 200k files).
        let mut found: Vec<(SystemTime, String)> = vec![];
        let mut b = walker(&root);
        b.hidden(false);
        for e in b.build().filter_map(Result::ok) {
            if ctx.cancelled() {
                return Err(ToolError::Cancelled);
            }
            if !e.file_type().map(|t| t.is_file()).unwrap_or(false) {
                continue;
            }
            let rel = e.path().strip_prefix(&root).unwrap_or(e.path()).to_string_lossy().replace('\\', "/");
            let ok = if pat.contains('/') || anchored { re.is_match(&rel) } else { glob::matches(&pat, rel.rsplit('/').next().unwrap_or(&rel)) };
            if ok {
                let mt = e.metadata().ok().and_then(|m| m.modified().ok()).unwrap_or(SystemTime::UNIX_EPOCH);
                found.push((mt, e.path().to_string_lossy().to_string()));
                if found.len() >= GLOB_LIMIT.saturating_mul(4).max(GLOB_LIMIT + 1) {
                    prune_newest(&mut found, GLOB_LIMIT);
                }
            }
        }
        found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let truncated = found.len() > GLOB_LIMIT;
        let names: Vec<String> = found.into_iter().take(GLOB_LIMIT).map(|x| x.1).collect();
        let mut text = if names.is_empty() { "No files found".to_string() } else { names.join("\n") };
        if truncated {
            text.push_str("\n(Results are truncated. Consider using a more specific path or pattern.)");
        }
        text.push_str(&note);
        Ok(ToolOutput::ok(text).with_meta(json!({"durationMs":started.elapsed().as_millis() as u64,"numFiles":names.len(),"filenames":names,"truncated":truncated})))
    }
}

/// Keep the `keep` newest entries, ties broken by path, so a pruned candidate set can still
/// produce the same top-N as a full sort. Called from the walk in Glob.
fn prune_newest(found: &mut Vec<(SystemTime, String)>, keep: usize) {
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    found.truncate(keep);
}

// ---------------------------------------------------------------- LS
pub struct Ls;
impl Tool for Ls {
    fn name(&self) -> &str {
        "LS"
    }
    fn description(&self) -> String {
        "Lists files and directories in a given absolute path as a tree (max 1000 entries, hidden files skipped). Optional `ignore` is a list of glob patterns to skip.".into()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{
            "path":{"type":"string","description":"The absolute path to the directory to list"},
            "ignore":{"type":"array","items":{"type":"string"},"description":"List of glob patterns to ignore"}
        },"required":["path"],"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn permission_target(&self, input: &Value) -> Option<String> {
        input.get("path").and_then(Value::as_str).map(str::to_string)
    }
    fn paths(&self, ctx: &ToolCtx, input: &Value) -> Vec<PathBuf> {
        vec![root_of(ctx, input)]
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let (root, note) = root_reported(ctx, &input)?;
        if !root.is_dir() {
            return Err(ToolError::NotFound(format!("Not a directory: {}", root.display())));
        }
        let ignores: Vec<String> = input.get("ignore").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
        // The listing is written straight into one buffer as the walk produces it. It used to be a
        // Vec<String> of lines that was then joined, so every entry existed three times at the peak:
        // as a line, as a copy in the joined text, and as a path in `paths`. The walk already stops
        // at 1000 entries, so what this removes is constant overhead per call, not a ceiling.
        let mut text = String::new();
        let mut count = 0usize;
        fn line(buf: &mut String, s: &str) {
            if !buf.is_empty() {
                buf.push('\n');
            }
            buf.push_str(s);
        }
        fn walk(dir: &Path, depth: usize, ign: &[String], buf: &mut String, count: &mut usize, cancel: &dyn Fn() -> bool) {
            let Ok(rd) = fs::read_dir(dir) else { return };
            let mut es: Vec<_> = rd.filter_map(Result::ok).collect();
            es.sort_by_key(|e| e.file_name());
            for e in es {
                if *count >= 1000 || cancel() {
                    return;
                }
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with('.') || name == "node_modules" || ign.iter().any(|g| glob::matches_path(g, &name)) {
                    continue;
                }
                let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                *count += 1;
                line(buf, &format!("{}- {}{}", "  ".repeat(depth), name, if is_dir { "/" } else { "" }));
                if is_dir {
                    walk(&e.path(), depth + 1, ign, buf, count, cancel);
                }
            }
        }
        let started = std::time::Instant::now();
        line(&mut text, &format!("- {}/", root.display()));
        walk(&root, 1, &ignores, &mut text, &mut count, &|| ctx.cancelled());
        if count >= 1000 {
            line(&mut text, "(truncated at 1000 entries; list a subdirectory for more)");
        }
        // No `filenames` array. It was added so a caller could name a path without parsing text, and
        // then measured: on a 1000-entry listing it cost 95 KB of a 175 KB peak, and nothing in the
        // tree reads it - the model never sees meta at all, and the only meta readers outside this
        // crate are the hub's backgroundTaskId and the browser tool's image paths. The text is the
        // answer and it names every path, so the array was 95 KB of meta nobody reads.
        // `numEntries`, not `numFiles`: this counts entries, directories included, which is what a
        // listing is. Glob's numFiles is accurate for Glob and stays as it is.
        text.push_str(&note);
        Ok(ToolOutput::ok(text).with_meta(json!({
            "durationMs": started.elapsed().as_millis() as u64,
            "numEntries": count,
            "truncated": count >= 1000,
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ctx_for_tests, Registry};

    fn setup() -> (tempfile::TempDir, ToolCtx, Registry) {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir_all(d.path().join("src/deep")).unwrap();
        fs::write(d.path().join("src/a.rs"), "fn main() {}\n// TODO: أصلح هذا\nlet x = 1;\n").unwrap();
        fs::write(d.path().join("src/deep/b.rs"), "// todo later\nfn b() {}\n").unwrap();
        fs::write(d.path().join("README.md"), "hello\n").unwrap();
        // a repo root, because .gitignore only applies inside one: that is rg's rule and Grep's now
        fs::create_dir_all(d.path().join(".git")).unwrap();
        fs::write(d.path().join(".gitignore"), "ignored.txt\n").unwrap();
        fs::write(d.path().join("ignored.txt"), "TODO hidden\n").unwrap();
        fs::write(d.path().join("bin.dat"), b"TODO\0\0").unwrap();
        let ctx = ctx_for_tests(d.path());
        (d, ctx, Registry::with_builtin())
    }

    fn selection_fixture(repo: bool) -> (tempfile::TempDir, ToolCtx, Registry) {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        fs::create_dir_all(r.join("src")).unwrap();
        fs::create_dir_all(r.join(".github/workflows")).unwrap();
        fs::write(r.join("src/a.rs"), "fn main() {}\n// NEEDLE here\n").unwrap();
        fs::write(r.join("plain.txt"), "NEEDLE plain\n").unwrap();
        fs::write(r.join(".dotfile"), "NEEDLE in a dotfile\n").unwrap();
        fs::write(r.join(".github/workflows/ci.yml"), "NEEDLE in workflows\n").unwrap();
        fs::write(r.join(".gitignore"), "ignored.txt\n").unwrap();
        fs::write(r.join("ignored.txt"), "NEEDLE ignored\n").unwrap();
        if repo {
            fs::create_dir_all(r.join(".git/objects/ab")).unwrap();
            fs::write(r.join(".git/config"), "NEEDLE in git config\n").unwrap();
            fs::write(r.join(".git/objects/ab/cdef"), "NEEDLE in a loose object\n").unwrap();
        }
        let ctx = ctx_for_tests(r);
        (d, ctx, Registry::with_builtin())
    }

    /// The reference runs rg with --hidden, and its .gitignore rules apply only inside a repo
    /// because rg requires one. This holds both halves: a dotfile and a file under a dot-directory
    /// come back, nothing under .git does (rg makes the same exception, and descending into .git
    /// would be far worse than the silence this replaces), and a .gitignore outside a repo no longer
    /// hides anything. Measured on this fixture before the change: 2 files in both cases - the
    /// dotfile, the .github file and the ignored file were all silent.
    #[test]
    fn hidden_files_are_searched_and_git_is_never_descended_into() {
        for (repo, want_ignored) in [(true, false), (false, true)] {
            let (d, ctx, r) = selection_fixture(repo);
            let out = r.execute(&ctx, "Grep", json!({"pattern":"NEEDLE","output_mode":"content"}));
            // Paths are shown relative to the working directory, as the reference formats them.
            let hits: Vec<String> = out.text.lines().map(str::to_string).collect();
            let has = |f: &str| hits.iter().any(|h| h.starts_with(f));
            assert!(has(".dotfile:"), "repo={repo}: a dotfile is searched: {hits:?}");
            assert!(has(".github/workflows/ci.yml:"), "repo={repo}: a dot-directory's file is searched: {hits:?}");
            assert!(has("src/a.rs:"), "repo={repo}: {hits:?}");
            assert!(!hits.iter().any(|h| h.starts_with('/')), "repo={repo}: no absolute paths: {hits:?}");
            assert!(!hits.iter().any(|h| h.contains(".git/")), "repo={repo}: nothing from .git is walked: {hits:?}");
            assert_eq!(has("ignored.txt:"), want_ignored, "repo={repo}: gitignore applies only inside a repo: {hits:?}");
        }
    }

    #[test]
    fn search_root_outside_workspace_is_refused() {
        // The same rule as Read: a refusal the model can act on beats a silent redirect to a
        // same-named file in the workspace.
        let d = tempfile::tempdir().unwrap();
        let files = d.path().join("files");
        let ws = files.join("workspace");
        fs::create_dir_all(&ws).unwrap();
        fs::create_dir_all(files.join("agent")).unwrap();
        fs::write(files.join("agent").join("h.json"), "{\"live\":true}").unwrap();
        let ctx = ctx_for_tests(&files);
        ctx.set_root_remap(files.clone(), ws.clone());
        let r = Registry::with_builtin();
        let live = files.join("agent").join("h.json");
        let g = r.execute(&ctx, "Grep", json!({"pattern":"live","path": live.to_str().unwrap()}));
        assert!(g.is_error, "{}", g.text);
        assert!(g.text.contains("outside the workspace"), "{}", g.text);
        let gl = r.execute(&ctx, "Glob", json!({"pattern":"*.json","path": live.to_str().unwrap()}));
        assert!(gl.is_error, "{}", gl.text);
        assert!(gl.text.contains("outside the workspace"), "{}", gl.text);
    }

    #[test]
    fn grep_zero_results_hints_case_insensitive_match() {
        let (_d, ctx, r) = setup();
        let o = r.execute(&ctx, "Grep", json!({"pattern":"Todo LATER"}));
        assert!(o.text.starts_with("No matches found") && o.text.contains("case-insensitively") && o.text.contains("b.rs"), "{}", o.text);
        let o = r.execute(&ctx, "Grep", json!({"pattern":"zzzznotthere"}));
        assert_eq!(o.text, "No matches found");
    }

        #[test]
    fn a_multiline_match_prints_every_line_it_spans() {
        // Half a match with no sign the rest existed is worse than no match: a model reads the first line as
        // the whole of it and reasons on that. The fixture is the case that caught it.
        let dir = std::env::temp_dir().join(format!("reev-grep-ml-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("ml.rs"), "start foo\nbar end\n").unwrap();
        let ctx = crate::ctx_for_tests(&dir);
        let reg = crate::Registry::with_builtin();
        let out = reg.execute(&ctx, "Grep", json!({"pattern":"foo\\nbar","output_mode":"content","multiline":true}));
        let lines: Vec<&str> = out.text.lines().collect();
        assert!(lines.contains(&"ml.rs:1:start foo"), "the first line of the match: {}", out.text);
        assert!(lines.contains(&"ml.rs:2:bar end"), "and the line it ends on, not just where it began: {}", out.text);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn grep_paths_are_relative_to_the_working_directory() {
        let dir = std::env::temp_dir().join(format!("reev-grep-rel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("pkg")).unwrap();
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        std::fs::write(dir.join("pkg/a.rs"), "let needle = 1;\n").unwrap();
        std::fs::write(dir.join(".hidden.rs"), "let needle = 2;\n").unwrap();
        std::fs::write(dir.join(".git/config.rs"), "needle in a vcs dir\n").unwrap();
        std::fs::write(dir.join("ignored.rs"), "needle ignored\n").unwrap();
        std::fs::write(dir.join(".gitignore"), "ignored.rs\n").unwrap();
        let ctx = crate::ctx_for_tests(&dir);
        let reg = crate::Registry::with_builtin();
        let out = reg.execute(&ctx, "Grep", json!({"pattern":"needle","output_mode":"files_with_matches"}));
        let lines: Vec<&str> = out.text.lines().collect();
        assert!(lines.contains(&"pkg/a.rs"), "a nested match is shown relative to the working directory: {}", out.text);
        assert!(lines.contains(&".hidden.rs"), "a hidden file is found: {}", out.text);
        assert!(!lines.iter().any(|l| l.starts_with('/')), "no absolute paths: {}", out.text);
        assert!(!lines.iter().any(|l| l.contains(".git/config.rs")), "a VCS dir is not searched: {}", out.text);
        assert!(!lines.iter().any(|l| l.contains("ignored.rs")), "a gitignored file is not searched: {}", out.text);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn grep_modes() {
        let (d, ctx, r) = setup();
        let o = r.execute(&ctx, "Grep", json!({"pattern":"TODO","-i":true}));
        let lines: Vec<&str> = o.text.lines().collect();
        assert_eq!(lines.len(), 2, "{}", o.text);
        assert!(!o.text.contains("ignored.txt") && !o.text.contains("bin.dat"));
        let o = r.execute(&ctx, "Grep", json!({"pattern":"TODO: (\\S+)","output_mode":"content","-o":true}));
        assert!(o.text.contains(":2:TODO: أصلح"), "{}", o.text);
        let o = r.execute(&ctx, "Grep", json!({"pattern":"fn main","output_mode":"content","-C":1}));
        assert!(o.text.contains(":1:fn main") && o.text.contains("-2-// TODO"), "{}", o.text);
        let o = r.execute(&ctx, "Grep", json!({"pattern":"fn","output_mode":"count","glob":"*.rs"}));
        assert!(o.text.contains("a.rs:1") && o.text.contains("b.rs:1"), "{}", o.text);
        let o = r.execute(&ctx, "Grep", json!({"pattern":"fn","type":"md"}));
        assert_eq!(o.text, "No matches found");
        let o = r.execute(&ctx, "Grep", json!({"pattern":"main\\(\\) \\{\\}\\n//","multiline":true,"output_mode":"content"}));
        assert!(o.text.contains("fn main"), "{}", o.text);
        let o = r.execute(&ctx, "Grep", json!({"pattern":"fn","head_limit":1}));
        assert!(o.text.contains("truncated"), "{}", o.text);
        let o = r.execute(&ctx, "Grep", json!({"pattern":"(","path":d.path().to_str().unwrap()}));
        assert!(o.is_error);
    }

    #[test]
    fn glob_and_ls() {
        let (d, ctx, r) = setup();
        let o = r.execute(&ctx, "Glob", json!({"pattern":"**/*.rs"}));
        assert_eq!(o.text.lines().count(), 2, "{}", o.text);
        let o = r.execute(&ctx, "Glob", json!({"pattern":"*.md","path":d.path().to_str().unwrap()}));
        assert!(o.text.ends_with("README.md"), "{}", o.text);
        let abs = format!("{}/src/*.rs", d.path().display());
        let o = r.execute(&ctx, "Glob", json!({"pattern":abs}));
        assert!(o.text.ends_with("a.rs") && o.text.lines().count() == 1, "{}", o.text);
        let o = r.execute(&ctx, "LS", json!({"path":d.path().to_str().unwrap(),"ignore":["*.md"]}));
        assert!(o.text.contains("- src/") && o.text.contains("  - a.rs") && !o.text.contains("README"), "{}", o.text);
    }

    #[test]
    fn glob_absolute_literal_file_returns_it() {
        let (d, ctx, r) = setup();
        // no metachars: the pattern IS the file, not a directory to scan
        let abs = format!("{}/src/a.rs", d.path().display());
        let o = r.execute(&ctx, "Glob", json!({"pattern":abs}));
        assert!(!o.is_error && o.text.ends_with("a.rs") && o.text.lines().count() == 1, "{}", o.text);
        // missing literal file still errors as not-found
        let abs = format!("{}/src/nope.rs", d.path().display());
        assert!(r.execute(&ctx, "Glob", json!({"pattern":abs})).is_error);
    }

    #[test]
    fn grep_meta_matches_the_contract_output_schema() {
        let (_d, ctx, r) = setup();
        let c = crate::contract::get("Grep").expect("Grep contract is dumped");
        let cases = [
            json!({"pattern":"TODO","-i":true}),
            json!({"pattern":"TODO","-i":true,"output_mode":"content"}),
            json!({"pattern":"TODO","-i":true,"output_mode":"count"}),
            json!({"pattern":"TODO","-i":true,"head_limit":1}),
            json!({"pattern":"zzzznotthere"}),
        ];
        for input in cases {
            let o = r.execute(&ctx, "Grep", input.clone());
            crate::contract::validate(&c.output_schema, &o.meta).unwrap_or_else(|v| {
                panic!("Grep {input} returned meta {} which violates the contract output schema: {}", o.meta, crate::contract::format_violations("Grep", &v))
            });
        }
        // Both TODO-bearing files are reported, and the truncated page still counts them.
        let o = r.execute(&ctx, "Grep", json!({"pattern":"TODO","-i":true,"head_limit":1}));
        assert_eq!(o.meta["numFiles"], json!(2), "{}", o.meta);
        assert_eq!(o.meta["truncated"], json!(true), "{}", o.meta);
        assert_eq!(o.meta["appliedLimit"], json!(1), "{}", o.meta);
        assert_eq!(o.meta["filenames"].as_array().map(|a| a.len()), Some(2), "{}", o.meta);
        let o = r.execute(&ctx, "Grep", json!({"pattern":"zzzznotthere"}));
        assert_eq!(o.meta["numFiles"], json!(0), "{}", o.meta);
        assert_eq!(o.meta["numMatches"], json!(0), "{}", o.meta);
    }

    #[test]
    fn grep_offset_past_end_says_so() {
        let (_d, ctx, r) = setup();
        let o = r.execute(&ctx, "Grep", json!({"pattern":"fn","head_limit":1,"offset":50}));
        assert!(o.text.contains("offset 50") && o.text.contains("past the"), "{}", o.text);
        assert!(!o.text.contains("No matches found"), "{}", o.text);
    }

    #[test]
    fn grep_type_takes_the_long_spellings_and_globs_a_name_it_does_not_know() {
        let (d, ctx, r) = setup();
        fs::write(d.path().join("note.txt"), "NEEDLE in a text file").unwrap();
        fs::write(d.path().join("note.ts"), "const NEEDLE: number = 1;").unwrap();
        fs::write(d.path().join("App.vue"), "NEEDLE in a component").unwrap();
        fs::write(d.path().join("src/deep/Deep.vue"), "NEEDLE in a nested component").unwrap();
        // The three names the device audit sent that used to be refused outright.
        for t in ["text", "txt", "typescript", "TS"] {
            let o = r.execute(&ctx, "Grep", json!({"pattern":"NEEDLE","type":t,"output_mode":"content"}));
            assert!(o.text.contains("NEEDLE"), "type={t} found nothing: {}", o.text);
        }
        // An empty type is no filter, not an unknown type.
        let o = r.execute(&ctx, "Grep", json!({"pattern":"NEEDLE","type":"","output_mode":"content"}));
        assert!(!o.is_error, "empty type refused: {}", o.text);
        // A name the table does not know is an extension to glob, not a refusal: the reference
        // searches it, so `vue` has to find the component rather than teach the model our list.
        for t in ["vue", ".vue", "VUE"] {
            let o = r.execute(&ctx, "Grep", json!({"pattern":"NEEDLE","type":t,"output_mode":"content"}));
            assert!(!o.is_error && o.text.contains("App.vue"), "type={t}: {}", o.text);
            assert!(o.text.contains("src/deep/Deep.vue"), "type={t} missed the nested one: {}", o.text);
        }
        // Even a name with no files behind it is an empty result, not an error.
        let o = r.execute(&ctx, "Grep", json!({"pattern":"NEEDLE","type":"cobol"}));
        assert!(!o.is_error && o.text.contains("No matches found"), "{}", o.text);
        // A name that cannot be a glob is refused, and the message says what a type is.
        let o = r.execute(&ctx, "Grep", json!({"pattern":"NEEDLE","type":"../*.rs"}));
        assert!(o.is_error && o.text.contains("letters, digits"), "{}", o.text);
    }

    #[test]
    fn grep_content_clips_very_long_lines() {
        let (d, ctx, r) = setup();
        let long = format!("TODO {}", "x".repeat(5000));
        fs::write(d.path().join("long.txt"), long).unwrap();
        let o = r.execute(&ctx, "Grep", json!({"pattern":"TODO","output_mode":"content"}));
        let line = o.text.lines().find(|l| l.contains("long.txt")).unwrap();
        assert!(line.contains("line truncated") && line.len() < 2400, "{}", line.len());
    }
}
