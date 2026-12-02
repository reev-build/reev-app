//! Read / Write / Edit / MultiEdit. Atomic writes, read-before-edit + stale-file protection,
//! CRLF preservation, diff results via `reev_context::diff_edit_result`, read dedupe via `ReadCache`.
use crate::{bool_arg, hash64, num_arg, str_arg, Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Value};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const READ_MAX_FILE_SIZE_BYTES: u64 = 256 * 1024;
pub const READ_DEFAULT_MAX_LINES: usize = 2000;
pub const MAX_LINE_CHARS: usize = 2000;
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

pub(crate) fn write_atomic(path: &Path, content: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = path.with_file_name(format!(".{name}.reev-tmp-{}", std::process::id()));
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
        "Reads a file from the local filesystem. file_path should be absolute. By default reads up to 2000 lines from the start; use offset (1-based line) and limit for large files. Results use `cat -n` format (line number, tab, text). Supports images (returned as base64 metadata). A repeated read of an unchanged range returns a short 'unchanged' stub.".into()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{
            "file_path":{"type":"string","description":"The absolute path to the file to read"},
            "offset":{"type":"integer","minimum":0,"description":"The line number to start reading from. Only provide if the file is too large to read at once"},
            "limit":{"type":"integer","minimum":1,"description":"The number of lines to read. Only provide if the file is too large to read at once."}
        },"required":["file_path"],"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn paths(&self, ctx: &ToolCtx, input: &Value) -> Vec<PathBuf> {
        path_of(ctx, input).into_iter().collect()
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let fp = str_arg(&input, "file_path")?;
        let path = ctx.resolve(fp);
        let offset = num_arg(&input, "offset").unwrap_or(0).max(0) as usize;
        let limit = num_arg(&input, "limit").map(|l| l.max(1) as usize);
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
                .with_meta(json!({"type":"image","mime":mime,"base64":base64(&bytes),"filePath":s})));
        }
        if BINARY_EXT.contains(&ext.as_str()) {
            return Err(ToolError::InvalidInput(format!("cannot read binary .{ext} file")));
        }
        if meta.len() > READ_MAX_FILE_SIZE_BYTES && offset == 0 && limit.is_none() {
            return Err(ToolError::InvalidInput(format!(
                "File is {} bytes (max {READ_MAX_FILE_SIZE_BYTES} for a full read). Use offset and limit to read a range, or Grep to search.",
                meta.len()
            )));
        }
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
        ctx.read_files.lock().unwrap().insert(s.clone(), hash64(&text));
        if text.is_empty() {
            return Ok(ToolOutput::ok("(the file exists but is empty)").with_meta(json!({"filePath":s,"numLines":0,"totalLines":0})));
        }
        let lines: Vec<&str> = text.split('\n').collect();
        let total = if text.ends_with('\n') { lines.len() - 1 } else { lines.len() };
        let start = offset.saturating_sub(1).min(total); // offset is 1-based
        let n = limit.unwrap_or(READ_DEFAULT_MAX_LINES).min(READ_DEFAULT_MAX_LINES.max(limit.unwrap_or(0)));
        let end = (start + n).min(total);
        let mut out = String::new();
        for (i, l) in lines[start..end].iter().enumerate() {
            let l = l.strip_suffix('\r').unwrap_or(l);
            out.push_str(&format!("{:>6}\t{}\n", start + i + 1, truncate_chars(l, MAX_LINE_CHARS)));
        }
        if start >= total {
            out = format!("(offset {offset} is past the end of the file; it has {total} lines)\n");
        } else if end < total {
            out.push_str(&format!("[showing lines {}-{} of {total}; pass offset={} to continue]\n", start + 1, end, end + 1));
        }
        let turn = ctx.turn.load(std::sync::atomic::Ordering::SeqCst);
        let shown = ctx.read_cache.lock().unwrap().filter(&s, &out, turn, offset, limit);
        Ok(ToolOutput::ok(shown).with_meta(json!({"filePath":s,"startLine":start+1,"numLines":end-start,"totalLines":total})))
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
    // fallback: trailing-whitespace-insensitive line window match
    let olines: Vec<&str> = old.trim_end_matches('\n').split('\n').map(|l| l.trim_end()).collect();
    let src: Vec<&str> = content.split('\n').collect();
    let mut hits = vec![];
    if olines.len() <= src.len() {
        for i in 0..=src.len() - olines.len() {
            if olines.iter().enumerate().all(|(k, ol)| src[i + k].trim_end() == *ol) {
                hits.push(i);
            }
        }
    }
    if hits.len() == 1 {
        let i = hits[0];
        let mut out: Vec<String> = src[..i].iter().map(|s| s.to_string()).collect();
        out.push(new.trim_end_matches('\n').to_string());
        out.extend(src[i + olines.len()..].iter().map(|s| s.to_string()));
        return Ok(Applied { content: out.join("\n"), count: 1, strategy: "line-trimmed" });
    }
    if hits.len() > 1 {
        return Err(ToolError::InvalidInput(format!("Found {} fuzzy matches of old_string; add more context.", hits.len())));
    }
    Err(ToolError::InvalidInput("String to replace not found in file. It must match exactly, including whitespace and indentation.".into()))
}

fn check_fresh(ctx: &ToolCtx, key: &str, current: &str) -> Result<(), ToolError> {
    if !ctx.require_read_before_edit {
        return Ok(());
    }
    match ctx.read_files.lock().unwrap().get(key) {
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
    ctx.read_files.lock().unwrap().insert(key.to_string(), hash64(content));
    ctx.read_cache.lock().unwrap().invalidate(key);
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
        "Writes a file to the local filesystem, overwriting an existing file (which must have been Read first). Creates parent directories. Prefer Edit for changes to existing files.".into()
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
        let path = ctx.resolve(str_arg(&input, "file_path")?);
        let content = str_arg(&input, "content")?;
        let key = path.to_string_lossy().to_string();
        if path.is_dir() {
            return Err(ToolError::InvalidInput(format!("{key} is a directory")));
        }
        if path.exists() {
            let old = read_utf8(&path)?;
            check_fresh(ctx, &key, &old)?;
            commit(ctx, &path, &key, content)?;
            let diff = reev_context::edit_result(&key, &old, content, 3);
            Ok(ToolOutput::ok(format!("The file {key} has been updated.\n{diff}")).with_meta(json!({"type":"update","filePath":key})))
        } else {
            commit(ctx, &path, &key, content)?;
            Ok(ToolOutput::ok(format!("File created successfully at: {key} ({} lines)", content.lines().count()))
                .with_meta(json!({"type":"create","filePath":key})))
        }
    }
}

// ---------------------------------------------------------------- Edit
pub struct Edit;
impl Tool for Edit {
    fn name(&self) -> &str {
        "Edit"
    }
    fn description(&self) -> String {
        "Performs an exact string replacement in a file. The file must have been Read first. old_string must be unique unless replace_all is true. An empty old_string on a non-existent file creates it.".into()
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
        let path = ctx.resolve(str_arg(&input, "file_path")?);
        let old = str_arg(&input, "old_string")?;
        let new = str_arg(&input, "new_string")?;
        let all = bool_arg(&input, "replace_all").unwrap_or(false);
        let key = path.to_string_lossy().to_string();
        if !path.exists() {
            if old.is_empty() {
                commit(ctx, &path, &key, new)?;
                return Ok(ToolOutput::ok(format!("File created successfully at: {key}")).with_meta(json!({"filePath":key,"created":true})));
            }
            return Err(ToolError::NotFound(format!("File does not exist: {key}")));
        }
        let content = read_utf8(&path)?;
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
        Ok(ToolOutput::ok(format!("The file {key} has been updated ({} replacement{}).\n{diff}", a.count, if a.count == 1 { "" } else { "s" }))
            .with_meta(json!({"filePath":key,"replaceAll":all,"numReplacements":a.count,"matchStrategy":a.strategy})))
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
        let path = ctx.resolve(str_arg(&input, "file_path")?);
        let edits = input.get("edits").and_then(Value::as_array).ok_or_else(|| ToolError::InvalidInput("`edits` (array) is required".into()))?;
        if edits.is_empty() {
            return Err(ToolError::InvalidInput("`edits` must not be empty".into()));
        }
        let key = path.to_string_lossy().to_string();
        let content = read_utf8(&path)?;
        check_fresh(ctx, &key, &content)?;
        let mut cur = content.clone();
        for (i, e) in edits.iter().enumerate() {
            let old = str_arg(e, "old_string")?;
            let new = str_arg(e, "new_string")?;
            let all = bool_arg(e, "replace_all").unwrap_or(false);
            cur = apply_edit(&cur, old, new, all).map_err(|er| ToolError::InvalidInput(format!("edit #{}: {er}", i + 1)))?.content;
        }
        commit(ctx, &path, &key, &cur)?;
        let diff = reev_context::edit_result(&key, &content, &cur, 3);
        Ok(ToolOutput::ok(format!("Applied {} edits to {key}.\n{diff}", edits.len())).with_meta(json!({"filePath":key,"numEdits":edits.len()})))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ctx_for_tests, Registry};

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
        let b = r.execute(&ctx, "Read", json!({"file_path":ps,"offset":"3","limit":"2"}));
        assert!(b.text.contains("unchanged"), "{}", b.text);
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
