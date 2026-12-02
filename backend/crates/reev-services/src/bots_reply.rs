//! Third-party reply text: tool-call summaries, permission previews, reply splitting, @mention name
//! resolution. Ports bots/replyFormatter.ts, bots/channelMentionResolver.ts and the shared helpers
//! they use (tool-call-summary, permission-request-preview, channel-mention resolve). JSON key order
//! matters (first command / first paths), so serde_json `preserve_order` is relied on.
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

const MAX_TOOL_SUMMARY_ITEMS: usize = 10;
const MAX_FIELD_LENGTH: usize = 160;
const MAX_COMMAND_FIELD_LENGTH: usize = 96;
pub const MAX_REPLY_MESSAGE_LENGTH: usize = 3500;
const MAX_PERMISSION_FILE_PATHS: usize = 6;
const DIFF_ADDED: &str = "🟢";
const DIFF_REMOVED: &str = "🔴";

// ---- UTF-16 helpers (JS string semantics) ----
fn u16s(s: &str) -> Vec<u16> { s.encode_utf16().collect() }
fn from16(v: &[u16]) -> String { String::from_utf16_lossy(v) }
fn len16(s: &str) -> usize { s.encode_utf16().count() }
fn norm_inline(v: &str) -> String { v.split_whitespace().collect::<Vec<_>>().join(" ") }
fn truncate(v: &str, max: usize) -> String {
    let u = u16s(v);
    if u.len() > max { format!("{}...", from16(&u[..max - 3])) } else { v.to_string() }
}
fn truncate_middle(v: &str, max: usize) -> String {
    let u = u16s(v);
    if u.len() <= max { return v.to_string(); }
    let head = (((max - 5) as f64) * 0.65).ceil() as usize;
    let tail = (max - 5).saturating_sub(head);
    format!("{} ... {}", from16(&u[..head]), from16(&u[u.len() - tail..]))
}
pub fn inline_code(v: &str) -> String { format!("`{}`", v.replace('\\', "\\\\").replace('`', "\\`")) }

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> { v.get(k).and_then(Value::as_str) }
fn is_rec(v: &Value) -> bool { v.is_object() }
fn is_container(v: &Value) -> bool { v.is_object() || v.is_array() }

// ---- tool-call summary ----
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ToolSummary { pub primary: String, pub secondary: Option<String>, pub change_stat: Option<(i64, i64)> }

fn count_lines(v: &str) -> i64 {
    if v.is_empty() { return 0; }
    let mut c = 1 + v.bytes().filter(|b| *b == b'\n').count() as i64;
    if v.ends_with('\n') { c -= 1; }
    c
}
fn first_str<'a>(v: &'a Value, keys: &[&str]) -> Option<&'a str> { keys.iter().find_map(|k| v.get(*k).and_then(Value::as_str)) }
const BEFORE: [&str; 4] = ["old_string", "oldString", "oldText", "before"];
const AFTER: [&str; 5] = ["new_string", "newString", "newText", "after", "content"];
fn before_after(src: &Value) -> Option<(&str, &str)> {
    if !is_rec(src) { return None; }
    if let (Some(b), Some(a)) = (first_str(src, &BEFORE), first_str(src, &AFTER)) { return Some((b, a)); }
    if let Some(fd) = src.get("metadata").filter(|m| is_rec(m)).and_then(|m| m.get("filediff")).filter(|f| is_rec(f)) {
        if let (Some(b), Some(a)) = (first_str(fd, &BEFORE), first_str(fd, &AFTER)) { return Some((b, a)); }
    }
    if let Some(blocks) = src.get("content").and_then(Value::as_array) {
        for bl in blocks.iter().filter(|b| is_rec(b)) {
            if let (Some(b), Some(a)) = (first_str(bl, &BEFORE), first_str(bl, &AFTER)) { return Some((b, a)); }
        }
    }
    None
}
fn kind_is_edit(kind: &str) -> bool {
    let k = kind.to_lowercase();
    ["edit", "patch", "replace", "multiedit"].iter().any(|n| k.contains(n)) || {
        // /multi.?edit/ : "multi" + at most one char + "edit"
        k.find("multi").is_some_and(|i| { let r = &k[i + 5..]; r.starts_with("edit") || r.chars().next().is_some_and(|c| r[c.len_utf8()..].starts_with("edit")) })
    }
}
fn change_stat(kind: &str, input: &Value, output: &Value, raw: &Value) -> Option<(i64, i64)> {
    if !kind_is_edit(kind) { return None; }
    let (b, a) = before_after(input).or_else(|| before_after(output)).or_else(|| before_after(raw))?;
    let (removed, added) = (count_lines(b), count_lines(a));
    if added == 0 && removed == 0 { None } else { Some((added, removed)) }
}
fn input_summary(input: &Value) -> Option<String> {
    if let Some(t) = input.as_str() { let n = norm_inline(t); return (!n.is_empty()).then_some(n); }
    if !is_rec(input) { return None; }
    for k in ["command", "path", "file_path", "filePath", "prompt"] {
        if let Some(c) = input.get(k).and_then(Value::as_str) { let n = norm_inline(c); if !n.is_empty() { return Some(n); } }
    }
    None
}
pub fn compact_tool_call_summary(title: Option<&str>, kind: &str, input: &Value, output: &Value, raw: &Value) -> ToolSummary {
    ToolSummary {
        primary: title.map(norm_inline).filter(|t| !t.is_empty()).unwrap_or_else(|| "tool".into()),
        secondary: input_summary(input),
        change_stat: change_stat(kind, input, output, raw),
    }
}

// ---- permission preview ----
#[derive(Debug, Clone, PartialEq)]
pub struct FileChange { pub path: String, pub ty: String }
#[derive(Debug, Clone, PartialEq)]
pub struct PermissionPreview { pub title: String, pub command: Option<String>, pub file_paths: Vec<String>, pub scope: &'static str, pub file_change: Option<FileChange>, pub file_changes: Vec<FileChange> }

fn block_text(v: &str) -> String { v.trim().replace("\r\n", "\n") }
fn string_array(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|i| match i {
        Value::String(s) => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }).filter(|s| !s.is_empty()).collect()).unwrap_or_default()
}
fn permission_input_source(raw: &Value) -> &Value {
    if !is_rec(raw) { return raw; }
    if let Some(r) = raw.get("rawInput") { return r; }
    raw.get("input").unwrap_or(raw)
}
fn command_from_record(r: &Value) -> Option<String> {
    let m = r.as_object()?;
    for (k, v) in m {
        if !["command", "cmd", "script", "shellcommand"].contains(&k.to_lowercase().as_str()) { continue; }
        let Some(c) = v.as_str() else { continue };
        let c = block_text(c);
        if c.is_empty() { continue; }
        for (ak, av) in m {
            if !["args", "argv", "arguments"].contains(&ak.to_lowercase().as_str()) { continue; }
            let args = string_array(av);
            if !args.is_empty() { return Some(format!("{c} {}", args.join(" "))); }
        }
        return Some(c);
    }
    None
}
fn find_first_command(v: &Value, allow_bare: bool) -> Option<String> {
    match v {
        Value::String(t) => if allow_bare { let c = block_text(t); (!c.is_empty()).then_some(c) } else { None },
        Value::Array(a) => a.iter().find_map(|i| find_first_command(i, false)),
        Value::Object(m) => {
            if let Some(c) = command_from_record(v) { return Some(c); }
            for k in ["rawInput", "input", "params", "toolCall"] {
                if let Some(n) = m.get(k) {
                    if let Some(c) = find_first_command(n, k == "rawInput" || k == "input" || k == "params") { return Some(c); }
                }
            }
            m.values().filter(|n| is_container(n)).find_map(|n| find_first_command(n, false))
        }
        _ => None,
    }
}
fn push_path(paths: &mut Vec<String>, v: &str) { let n = norm_inline(v); if !n.is_empty() && !paths.contains(&n) { paths.push(n); } }
fn extract_paths(v: &Value, paths: &mut Vec<String>) {
    if paths.len() >= MAX_PERMISSION_FILE_PATHS { return; }
    match v {
        Value::String(t) => push_path(paths, t),
        Value::Array(a) => for i in a { extract_paths(i, paths); if paths.len() >= MAX_PERMISSION_FILE_PATHS { return; } },
        Value::Object(m) => {
            if let Some(p) = m.get("path").and_then(Value::as_str) { push_path(paths, p); if paths.len() >= MAX_PERMISSION_FILE_PATHS { return; } }
            for n in m.values() { extract_paths(n, paths); if paths.len() >= MAX_PERMISSION_FILE_PATHS { return; } }
        }
        _ => {}
    }
}
const FILE_KEYS: [&str; 13] = ["path", "paths", "file", "file_path", "filepath", "files", "filename", "filenames", "target", "targets", "location", "locations", "locations"];
fn collect_paths(v: &Value, paths: &mut Vec<String>) {
    if paths.len() >= MAX_PERMISSION_FILE_PATHS { return; }
    match v {
        Value::Array(a) => for i in a { collect_paths(i, paths); if paths.len() >= MAX_PERMISSION_FILE_PATHS { return; } },
        Value::Object(m) => for (k, c) in m {
            let k = k.to_lowercase();
            if ["cwd", "directory", "workingdirectory"].contains(&k.as_str()) { continue; }
            if FILE_KEYS.contains(&k.as_str()) { extract_paths(c, paths); if paths.len() >= MAX_PERMISSION_FILE_PATHS { return; } continue; }
            if !is_container(c) { continue; }
            collect_paths(c, paths);
            if paths.len() >= MAX_PERMISSION_FILE_PATHS { return; }
        },
        _ => {}
    }
}
fn collect_changes(v: &Value, out: &mut Vec<FileChange>) {
    match v {
        Value::Array(a) => a.iter().for_each(|i| collect_changes(i, out)),
        Value::Object(m) => {
            if let Some(ch) = m.get("changes").and_then(Value::as_object) {
                for (path, c) in ch {
                    let Some(ty) = c.as_object().and_then(|_| s(c, "type")).filter(|t| *t == "add" || *t == "update") else { continue };
                    if out.iter().any(|i| i.path == *path && i.ty == ty) { continue; }
                    out.push(FileChange { path: path.clone(), ty: ty.into() });
                }
            }
            for n in m.values().filter(|n| is_container(n)) { collect_changes(n, out); }
        }
        _ => {}
    }
}
/// `request`: {title?, description?, kind, raw?}.
pub fn permission_request_preview(request: &Value) -> PermissionPreview {
    let raw = request.get("raw").unwrap_or(&Value::Null);
    let mut file_paths = vec![];
    collect_paths(raw, &mut file_paths);
    let title = [s(request, "title"), s(request, "description")].into_iter().flatten().next().or(s(request, "kind")).map(norm_inline).filter(|t| !t.is_empty()).unwrap_or_else(|| "permission".into());
    let command = find_first_command(permission_input_source(raw), true);
    let mut file_changes = vec![];
    collect_changes(raw, &mut file_changes);
    let file_change = (file_changes.len() == 1).then(|| file_changes[0].clone());
    let scope = if command.is_some() { "command" } else if !file_paths.is_empty() { "file" } else { "generic" };
    PermissionPreview { title, command, file_paths, scope, file_change, file_changes }
}

// ---- reply formatter ----
fn msg(key: &str) -> &'static str {
    match key {
        "toolCalls" => "Tool calls:", "completed" => "Completed", "failed" => "Failed", "denied" => "Denied", "inProgress" => "Running", "pending" => "Pending",
        "permissionRequired" => "Permission required:", "editWriting" => "Writing", "editUpdating" => "Updating", "editDeleting" => "Deleting", "editEditing" => "Editing",
        "changeSummary" => "Change summary", "moreFiles" => "{count} more files", "moreToolCalls" => "{count} more tool calls",
        _ => "",
    }
}
#[derive(Debug, Clone, Default)]
pub struct FormatOptions { pub workspace_path: Option<String>, pub locale: Option<String> }

fn norm_sep(v: &str) -> String { v.replace('\\', "/") }
fn strip_trailing_slash(v: &str) -> String { if v.len() > 1 { let t = v.trim_end_matches('/'); if t.is_empty() { "/".into() } else { t.into() } } else { v.into() } }
pub fn to_workspace_relative_path(path: &str, workspace: Option<&str>) -> String {
    let p = strip_trailing_slash(&norm_sep(path.trim()));
    let Some(ws) = workspace.map(str::trim).filter(|w| !w.is_empty()) else { return p };
    let w = strip_trailing_slash(&norm_sep(ws));
    let (cp, cw) = (p.to_lowercase(), w.to_lowercase());
    if cp == cw { return ".".into(); }
    if cp.starts_with(&format!("{cw}/")) { return p.chars().skip(w.chars().count() + 1).collect(); }
    p
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ToolCallState {
    pub tool_id: String, pub parent_tool_use_id: Option<String>, pub title: Option<String>, pub kind: Option<String>,
    pub input: Value, pub output: Value, pub status: Option<String>, pub error: Option<String>, pub raw: Value,
}
fn norm_summary_input(tc: &ToolCallState, o: &FormatOptions) -> Value {
    if !is_rec(&tc.input) || tc.kind.as_deref() != Some("edit") { return tc.input.clone(); }
    let mut m = tc.input.as_object().cloned().unwrap();
    for k in ["path", "file_path", "filePath"] {
        if let Some(v) = m.get(k).and_then(Value::as_str) { let r = to_workspace_relative_path(v, o.workspace_path.as_deref()); m.insert(k.into(), json!(r)); }
    }
    Value::Object(m)
}
fn diff_count(added: i64, removed: i64) -> String {
    let mut p = vec![];
    if added > 0 { p.push(format!("{DIFF_ADDED} {}", inline_code(&format!("+{added}")))); }
    if removed > 0 { p.push(format!("{DIFF_REMOVED} {}", inline_code(&format!("-{removed}")))); }
    p.join(" ")
}
fn summary_detail(sm: &ToolSummary) -> Option<String> {
    let mut p = vec![];
    if let Some(sec) = sm.secondary.as_deref().filter(|x| !x.is_empty()) { p.push(inline_code(&truncate_middle(&norm_inline(sec), MAX_COMMAND_FIELD_LENGTH))); }
    if let Some((a, r)) = sm.change_stat { let st = diff_count(a, r); if !st.is_empty() { p.push(st); } }
    (!p.is_empty()).then(|| p.join(" · "))
}
fn tool_status(status: Option<&str>, error: Option<&str>) -> String {
    match status {
        Some("completed") => msg("completed").into(),
        Some("failed") => format!("{}{}", msg("failed"), error.filter(|e| !e.is_empty()).map(|e| format!(": {}", truncate(&norm_inline(e), MAX_FIELD_LENGTH))).unwrap_or_default()),
        Some("denied") => msg("denied").into(),
        Some("in_progress") => msg("inProgress").into(),
        _ => msg("pending").into(),
    }
}
pub fn format_tool_call_summary_line(tc: &ToolCallState, o: &FormatOptions) -> String {
    let sm = compact_tool_call_summary(tc.title.as_deref(), tc.kind.as_deref().unwrap_or("tool"), &norm_summary_input(tc, o), &tc.output, &tc.raw);
    let detail = summary_detail(&sm);
    format!("- {} · {}{}", tool_status(tc.status.as_deref(), tc.error.as_deref()), sm.primary, detail.map(|d| format!(" · {d}")).unwrap_or_default())
}
pub fn format_tool_call_reply(tc: &ToolCallState, o: &FormatOptions) -> String { format!("{}\n{}", msg("toolCalls"), format_tool_call_summary_line(tc, o)) }
pub fn is_tool_call_reply_terminal(status: Option<&str>) -> bool { matches!(status, Some("completed" | "failed" | "denied" | "stopped")) }

pub fn split_long_reply_text(text: &str) -> Vec<String> {
    let mut chunks = vec![];
    let mut rem: Vec<u16> = u16s(text.trim());
    let trim16 = |v: &[u16]| u16s(from16(v).trim());
    let last_index_of = |v: &[u16], ch: u16, from: usize| -> Option<usize> { (0..=from.min(v.len().saturating_sub(1))).rev().find(|i| v.get(*i) == Some(&ch)) };
    while rem.len() > MAX_REPLY_MESSAGE_LENGTH {
        let bp = [last_index_of(&rem, b'\n' as u16, MAX_REPLY_MESSAGE_LENGTH), last_index_of(&rem, b' ' as u16, MAX_REPLY_MESSAGE_LENGTH)].into_iter().flatten().max();
        let end = match bp { Some(b) if b > 0 => b, _ => MAX_REPLY_MESSAGE_LENGTH };
        chunks.push(from16(&trim16(&rem[..end])));
        rem = trim16(&rem[end..]);
    }
    if !rem.is_empty() { chunks.push(from16(&rem)); }
    chunks
}
/// Non-final buffers stay merged; only `force` flushes (sent in <=3500-unit chunks).
pub fn extract_assistant_response_messages(buffer: &str, force: bool) -> (Vec<String>, String) {
    let n = buffer.replace("\r\n", "\n");
    if !force { return (vec![], n); }
    (split_long_reply_text(&n), String::new())
}

fn edit_kind_label(request: &Value, preview: &PermissionPreview) -> &'static str {
    let raw = request.get("raw").unwrap_or(&Value::Null);
    let text = [s(request, "title"), s(request, "description"), s(raw, "kind"), s(raw, "title")].into_iter().flatten().collect::<Vec<_>>().join(" ").trim().to_lowercase();
    let has_word = |words: &[&str]| text.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|w| words.contains(&w));
    if has_word(&["delete", "deleted", "remove", "removed", "erase", "erased", "unlink", "rm"]) { return msg("editDeleting"); }
    if preview.file_change.as_ref().is_some_and(|c| c.ty == "add") || has_word(&["write", "wrote", "create", "created", "add", "added", "save", "saved", "new"]) { return msg("editWriting"); }
    if has_word(&["update", "updating", "updated"]) { return msg("editUpdating"); }
    msg("editEditing")
}
fn permission_title(request: &Value, preview: &PermissionPreview, o: &FormatOptions) -> String {
    if s(request, "kind") != Some("edit") || (preview.scope != "file" && preview.file_changes.is_empty()) { return preview.title.clone(); }
    let label = edit_kind_label(request, preview);
    // strip a leading /^edit\b[:：]?\s*/i
    let lower = preview.title.to_lowercase();
    let without = if lower.starts_with("edit") && lower[4..].chars().next().map_or(true, |c| !(c.is_alphanumeric() || c == '_')) {
        let rest = &preview.title[4..];
        let rest = rest.strip_prefix(':').or_else(|| rest.strip_prefix('：')).unwrap_or(rest);
        rest.trim_start().trim().to_string()
    } else { preview.title.trim().to_string() };
    let target = if !without.is_empty() && without != preview.title { without } else if preview.file_paths.len() == 1 || preview.file_changes.len() == 1 {
        let p = preview.file_paths.first().cloned().or_else(|| preview.file_changes.first().map(|c| c.path.clone())).unwrap_or_default();
        to_workspace_relative_path(&p, o.workspace_path.as_deref())
    } else { String::new() };
    if target.is_empty() { label.into() } else { format!("{label} {target}") }
}
pub fn format_permission_request_summary(request: &Value, o: &FormatOptions) -> String {
    let preview = permission_request_preview(request);
    let header = format!("{}\n{}", msg("permissionRequired"), permission_title(request, &preview, o));
    if let Some(c) = &preview.command { return format!("{header}\n{}", inline_code(&truncate_middle(c, MAX_COMMAND_FIELD_LENGTH))); }
    let paths: Vec<String> = if preview.file_paths.is_empty() { preview.file_changes.iter().map(|c| c.path.clone()).collect() } else { preview.file_paths.clone() };
    if !paths.is_empty() {
        let joined = paths.iter().take(3).map(|p| inline_code(&to_workspace_relative_path(p, o.workspace_path.as_deref()))).collect::<Vec<_>>().join(", ");
        return format!("{header}\n{}", truncate(&joined, MAX_FIELD_LENGTH));
    }
    header
}

/// `change_summary`: {fileCount, files:[{path, added, removed}], added, removed}.
pub fn format_change_summary(cs: &Value, locale: Option<&str>) -> String {
    let count = cs["fileCount"].as_i64().unwrap_or(0);
    let files = cs["files"].as_array().cloned().unwrap_or_default();
    if count <= 0 || files.is_empty() { return String::new(); }
    let dc = |v: &Value| diff_count(v["added"].as_i64().unwrap_or(0), v["removed"].as_i64().unwrap_or(0));
    let mut lines = vec![if locale == Some("en-US") { format!("{}: {count} files, {}", msg("changeSummary"), dc(cs)) } else { format!("{}：{count} 个文件，{}", msg("changeSummary"), dc(cs)) }];
    for f in files.iter().take(MAX_TOOL_SUMMARY_ITEMS) { lines.push(format!("- {} ({})", inline_code(f["path"].as_str().unwrap_or("")), dc(f))); }
    if files.len() > MAX_TOOL_SUMMARY_ITEMS { lines.push(format!("- {}", msg("moreFiles").replace("{count}", &(files.len() - MAX_TOOL_SUMMARY_ITEMS).to_string()))); }
    lines.join("\n")
}

/// Ordered tool-call table fed by `tool_call` / `tool_call_update` stream events.
#[derive(Debug, Clone, Default)]
pub struct ToolCalls(pub Vec<ToolCallState>);
impl ToolCalls {
    pub fn update(&mut self, e: &Value) {
        let ty = s(e, "type").unwrap_or("");
        let id = s(e, "toolId").unwrap_or("").to_string();
        let opt = |k: &str| s(e, k).map(String::from);
        let nn = |k: &str| e.get(k).filter(|v| !v.is_null()).cloned();
        if ty == "tool_call" {
            let st = ToolCallState { tool_id: id.clone(), parent_tool_use_id: opt("parentToolUseId"), title: opt("title"), kind: opt("kind"), input: nn("input").unwrap_or(Value::Null), output: Value::Null, status: Some("pending".into()), error: None, raw: nn("raw").unwrap_or(Value::Null) };
            match self.0.iter_mut().find(|t| t.tool_id == id) { Some(x) => *x = st, None => self.0.push(st) }
            return;
        }
        if ty != "tool_call_update" { return; }
        let pos = self.0.iter().position(|t| t.tool_id == id);
        let ex = pos.map(|p| self.0[p].clone()).unwrap_or(ToolCallState { tool_id: id.clone(), ..Default::default() });
        let st = ToolCallState {
            tool_id: id.clone(), parent_tool_use_id: opt("parentToolUseId").or(ex.parent_tool_use_id), title: opt("title").or(ex.title), kind: opt("kind").or(ex.kind),
            input: nn("input").unwrap_or(ex.input), output: nn("content").unwrap_or(ex.output), status: opt("status"), error: opt("error").or(ex.error), raw: nn("raw").unwrap_or(ex.raw),
        };
        match pos { Some(p) => self.0[p] = st, None => self.0.push(st) }
    }
}

/// Block: {type:"content",content} | {type:"tool-call",toolCall:{..}} | {type:"change-summary",changeSummary}.
pub fn format_assistant_reply_blocks(blocks: &[BotReplyBlock], o: &FormatOptions) -> Vec<String> {
    let mut out = vec![];
    for b in blocks {
        match b {
            BotReplyBlock::Content(c) => out.extend(split_long_reply_text(&c.replace("\r\n", "\n"))),
            BotReplyBlock::ToolCall(t) => out.extend(split_long_reply_text(&format_tool_call_reply(t, o))),
            BotReplyBlock::ChangeSummary(c) => { let t = format_change_summary(c, o.locale.as_deref()); if !t.is_empty() { out.extend(split_long_reply_text(&t)); } }
        }
    }
    out
}
#[derive(Debug, Clone, PartialEq)]
pub enum BotReplyBlock { Content(String), ToolCall(ToolCallState), ChangeSummary(Value) }

// ---- channel mention resolution ----
const MAX_CANDIDATES: usize = 10;
/// Approximates NFKC (no unicode tables offline): fullwidth ASCII forms and ideographic space fold to
/// ASCII, which covers the mention-name cases (CJK/Latin mixed names, fullwidth letters/digits).
fn nfkc_lite(n: &str) -> String {
    n.chars().map(|c| match c { '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c), '\u{3000}' | '\u{00A0}' => ' ', _ => c }).collect()
}
fn norm_name(n: &str) -> String { nfkc_lite(n).trim().to_lowercase() }
fn is_mention(p: &Value) -> bool { s(p, "type") == Some("channelMention") }
fn valid_open_id(t: &str) -> bool { t.len() <= 128 && t.strip_prefix("ou_").is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')) }

/// `resolveChannelReplyParts` for non-name parts: text passes through, `mention` resolves a trusted refId.
fn resolve_reply_part(part: &Value, trusted: &[Value]) -> Result<Value, String> {
    let ref_id = s(part, "refId").ok_or("Unknown channel mention reference")?;
    let mut found: Option<&Value> = None;
    for t in trusted.iter().filter(|t| is_mention(t)) {
        if s(t, "refId") != Some(ref_id) { continue; }
        if let Some(prev) = found { if prev != t { return Err("Conflicting channel mention reference".into()); } }
        found = Some(t);
    }
    found.cloned().ok_or_else(|| "Unknown channel mention reference".into())
}
/// Names are queries only; identities come from the provider directory and trusted native nodes.
/// `members`: targetId -> name (None = directory lookup failed). Err = hard failure (bad ref);
/// Ok(Err(clarification)) = needs clarification.
pub fn resolve_channel_mention_names(parts: &[Value], trusted: &[Value], members: Option<&Map<String, Value>>, scope: &str, channel: &str, name_candidates: &[Value]) -> Result<Result<Vec<Value>, Value>, String> {
    let mut nodes: Vec<Value> = trusted.iter().chain(name_candidates).filter(|p| is_mention(p)).cloned().collect();
    for (target, name) in members.into_iter().flatten() {
        let Some(n) = name.as_str().filter(|n| !n.is_empty() && n.len() <= 200) else { continue };
        if valid_open_id(target) { nodes.push(json!({"type": "channelMention", "targetId": target, "name": n, "channel": channel, "refId": "directory", "idType": "open_id", "entityType": "user"})); }
    }
    let mut resolved: Vec<Value> = vec![];
    let mut unresolved: Vec<Value> = vec![];
    for part in parts {
        if s(part, "type") != Some("mentionName") {
            if s(part, "type") == Some("text") { resolved.push(part.clone()); } else { resolved.push(resolve_reply_part(part, trusted)?); }
            continue;
        }
        let name = s(part, "name").unwrap_or("");
        let q = norm_name(name);
        let mut by_id: Vec<(String, Value)> = vec![];
        for n in &nodes {
            if s(n, "channel") == Some(channel) && !q.is_empty() && norm_name(s(n, "name").unwrap_or("")).contains(&q) {
                let t = s(n, "targetId").unwrap_or("").to_string();
                match by_id.iter_mut().find(|(k, _)| *k == t) { Some(e) => e.1 = n.clone(), None => by_id.push((t, n.clone())) }
            }
        }
        by_id.sort_by(|a, b| a.0.cmp(&b.0));
        let cands: Vec<(Value, String)> = by_id.into_iter().map(|(t, n)| {
            let h = Sha256::digest(json!([scope, t]).to_string().as_bytes());
            (n, format!("name:{}", h.iter().map(|b| format!("{b:02x}")).collect::<String>()))
        }).collect();
        let exact: Vec<&(Value, String)> = cands.iter().filter(|(n, _)| norm_name(s(n, "name").unwrap_or("")) == q).collect();
        let automatic = if exact.len() == 1 { Some(exact[0]) } else if cands.len() == 1 { Some(&cands[0]) } else { None };
        let selected = match s(part, "candidateRef") { Some(r) => cands.iter().find(|c| c.1 == r), None => automatic };
        if members.is_some() {
            if let Some((n, r)) = selected { let mut n = n.clone(); n["refId"] = json!(r); resolved.push(n); continue; }
        }
        let reason = if members.is_none() { "unavailable" } else if part.get("candidateRef").is_some() { "selection_expired" } else if !cands.is_empty() { "ambiguous" } else { "not_found" };
        let candidates: Vec<Value> = if members.is_some() { cands.iter().take(MAX_CANDIDATES).map(|(n, r)| {
            let t = s(n, "targetId").unwrap_or("");
            let tail: String = t.chars().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect();
            json!({"ref": r, "name": s(n, "name"), "kind": s(n, "entityType"), "label": format!("{} ({}, …{})", s(n, "name").unwrap_or(""), s(n, "entityType").unwrap_or(""), tail)})
        }).collect() } else { vec![] };
        unresolved.push(json!({"name": name, "reason": reason, "candidates": candidates, "truncated": cands.len() > MAX_CANDIDATES}));
    }
    Ok(if unresolved.is_empty() { Ok(resolved) } else { Err(json!({"status": "needs_clarification", "unresolved": unresolved})) })
}
pub fn channel_content_text(parts: &[Value]) -> String {
    parts.iter().map(|p| if s(p, "type") == Some("text") { s(p, "text").unwrap_or("").to_string() } else { format!("@{}", s(p, "name").unwrap_or("")) }).collect()
}
#[allow(dead_code)]
fn _len(s: &str) -> usize { len16(s) }

// ===== startTaskStream event-arm helpers (delta 47) =====

/// TS shared/assistant-message-parts.ts appendAssistantMessagePart:
/// consecutive same-kind text chunks merge into one content/thought part.
pub fn append_assistant_message_part(parts: &mut Vec<Value>, next_part: Value) {
    let next_type = next_part.get("type").and_then(Value::as_str).unwrap_or("");
    let merge = parts
        .last()
        .and_then(|last| last.get("type").and_then(Value::as_str))
        .map(|lt| {
            lt == next_type && matches!(next_type, "content" | "thought")
        })
        .unwrap_or(false);
    if merge {
        let last = parts.last_mut().expect("last part");
        let combined = format!(
            "{}{}",
            last.get("content").and_then(Value::as_str).unwrap_or(""),
            next_part.get("content").and_then(Value::as_str).unwrap_or("")
        );
        if let Some(o) = last.as_object_mut() {
            o.insert("content".into(), Value::String(combined));
        }
        return;
    }
    parts.push(next_part);
}

impl ToolCalls {
    pub fn get(&self, tool_id: &str) -> Option<&ToolCallState> {
        self.0.iter().find(|t| t.tool_id == tool_id)
    }
}

/// TS buildFallbackAssistantParts: with no recorded parts the presentation
/// falls back to the root tool-call list (a child whose parent is known is
/// rendered under its parent, not on its own).
fn fallback_assistant_parts(tool_calls: &ToolCalls) -> Vec<Value> {
    tool_calls
        .0
        .iter()
        .filter(|t| {
            match t.parent_tool_use_id.as_deref() {
                None => true,
                Some(p) if p.is_empty() || p == t.tool_id => true,
                Some(p) => tool_calls.get(p).is_none(),
            }
        })
        .map(|t| json!({"type": "tool-call", "toolId": t.tool_id}))
        .collect()
}

/// TS createAssistantReplyBlocks (botsService.ts 4097-4141), streaming=false:
/// blocks from the parts (tool-call parts deduped, children of known parents
/// skipped); summary_changes keeps only the latest content part; other modes
/// keep content blocks plus, for assistant_toolcalls_changes, tool-call
/// blocks; a non-empty change summary always appends a change-summary block.
pub fn create_assistant_reply_blocks(
    parts: &[Value],
    tool_calls: &ToolCalls,
    mode: Option<&str>,
    change_summary: Option<&Value>,
) -> Vec<BotReplyBlock> {
    let resolved_mode = mode.unwrap_or("assistant_changes");
    let owned;
    let message_parts: &[Value] = if !parts.is_empty() {
        parts
    } else {
        owned = fallback_assistant_parts(tool_calls);
        &owned
    };
    let mut rendered: Vec<String> = vec![];
    let mut blocks: Vec<BotReplyBlock> = vec![];
    let mut latest_content: Option<String> = None;
    for part in message_parts {
        match part.get("type").and_then(Value::as_str).unwrap_or("") {
            "content" => {
                let content = part.get("content").and_then(Value::as_str).unwrap_or("").to_string();
                latest_content = Some(content.clone());
                blocks.push(BotReplyBlock::Content(content));
            }
            "thought" => {
                // Thought blocks exist in the presentation but never reach
                // third-party reply output.
            }
            "tool-call" => {
                let tool_id = part.get("toolId").and_then(Value::as_str).unwrap_or("");
                let Some(tool_call) = tool_calls.get(tool_id) else { continue };
                if rendered.iter().any(|r| r == tool_id) {
                    continue;
                }
                if let Some(parent) = tool_call.parent_tool_use_id.as_deref() {
                    if !parent.is_empty() && parent != tool_id && tool_calls.get(parent).is_some() {
                        continue;
                    }
                }
                rendered.push(tool_id.to_string());
                blocks.push(BotReplyBlock::ToolCall(tool_call.clone()));
            }
            _ => {}
        }
    }
    let mut out: Vec<BotReplyBlock> = vec![];
    if resolved_mode == "summary_changes" {
        if let Some(content) = latest_content.filter(|c| !c.trim().is_empty()) {
            out.push(BotReplyBlock::Content(content));
        }
    } else {
        for block in blocks {
            match block {
                BotReplyBlock::Content(c) => {
                    if !c.trim().is_empty() {
                        out.push(BotReplyBlock::Content(c));
                    }
                }
                BotReplyBlock::ToolCall(t) => {
                    if resolved_mode == "assistant_toolcalls_changes" {
                        out.push(BotReplyBlock::ToolCall(t));
                    }
                }
                other => out.push(other),
            }
        }
    }
    if let Some(cs) = change_summary {
        let count = cs.get("fileCount").and_then(Value::as_i64).unwrap_or(0);
        let files = cs.get("files").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
        if count > 0 && files > 0 {
            out.push(BotReplyBlock::ChangeSummary(cs.clone()));
        }
    }
    out
}

// ===== permission option presentation (botsService.ts 569-731) =====

fn permission_words(text: &str, words: &[&str]) -> bool {
    let re = regex::Regex::new(&format!(r"\b({})\b", words.join("|"))).expect("static regex");
    re.is_match(text)
}

/// TS getBotPermissionOptionDisplayKind: allow words win over reject words;
/// "always" only upgrades an already-classified allow/reject.
pub fn bot_permission_option_display_kind(option: &Value) -> &'static str {
    let text = format!(
        "{} {} {}",
        option.get("optionId").and_then(Value::as_str).unwrap_or(""),
        option.get("kind").and_then(Value::as_str).unwrap_or(""),
        option.get("name").and_then(Value::as_str).unwrap_or("")
    )
    .to_lowercase();
    let is_always = permission_words(&text, &["always", "persistent", "permanent", "remember"])
        || ["始终", "永久", "记住", "不再询问"].iter().any(|w| text.contains(w));
    let is_allow = permission_words(&text, &["allow", "approve", "accept", "yes"])
        || ["允许", "同意", "批准"].iter().any(|w| text.contains(w));
    let is_reject = permission_words(&text, &["deny", "reject", "decline", "no"])
        || ["拒绝", "不允许", "否"].iter().any(|w| text.contains(w));
    if is_allow {
        return if is_always { "allowAlways" } else { "allowOnce" };
    }
    if is_reject {
        return if is_always { "rejectAlways" } else { "rejectOnce" };
    }
    "custom"
}

fn permission_kind_priority(kind: &str) -> u8 {
    match kind {
        "allowOnce" => 0,
        "allowAlways" => 1,
        "rejectOnce" => 2,
        "rejectAlways" => 3,
        _ => 4,
    }
}

/// TS sortBotPermissionOptions (stable sort by display-kind priority).
pub fn sort_bot_permission_options(options: &[Value]) -> Vec<Value> {
    let mut sorted = options.to_vec();
    sorted.sort_by_key(|o| permission_kind_priority(bot_permission_option_display_kind(o)));
    sorted
}

/// TS formatBotPermissionOptionLabel; hub locale is en-US only.
pub fn format_bot_permission_option_label(option: &Value) -> String {
    match bot_permission_option_display_kind(option) {
        "allowOnce" => "Allow".to_string(),
        "allowAlways" => "Always Allow".to_string(),
        "rejectOnce" => "Deny".to_string(),
        "rejectAlways" => "Always Deny".to_string(),
        _ => option
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
    }
}

/// TS formatBotPermissionOptionDescription; custom options echo their kind.
pub fn format_bot_permission_option_description(option: &Value, request: &Value) -> Option<String> {
    let kind = bot_permission_option_display_kind(option);
    if kind == "custom" {
        return option
            .get("kind")
            .and_then(Value::as_str)
            .filter(|k| !k.is_empty())
            .map(str::to_string);
    }
    let scope = permission_request_preview(request).scope;
    let text = match (kind, scope) {
        ("allowOnce", _) => "Allow this time only",
        ("rejectOnce", _) => "Reject this time",
        ("allowAlways", "command") => "Do not ask again for the same command",
        ("allowAlways", "file") => "Do not ask again for the same file operation",
        ("allowAlways", _) => "Do not ask again for the same permission request",
        ("rejectAlways", "command") => "Always reject the same command",
        ("rejectAlways", "file") => "Always reject the same file operation",
        _ => "Always reject the same permission request",
    };
    Some(text.to_string())
}

/// TS isBotPermissionRejectOption.
pub fn is_bot_permission_reject_option(option: &Value) -> bool {
    matches!(bot_permission_option_display_kind(option), "rejectOnce" | "rejectAlways")
}

// ===== live status progress (statusFormatting.ts 96-157) =====

/// TS normalizeStatusProgressText: trim + collapse whitespace runs.
pub fn normalize_status_progress_text(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// TS truncateLiveStatusProgressText (default 1000): keeps the TAIL, in
/// UTF-16 units like JS slice.
pub fn truncate_live_status_progress_text(value: &str, max_length: usize) -> String {
    let units: Vec<u16> = value.encode_utf16().collect();
    if units.len() <= max_length {
        return value.to_string();
    }
    String::from_utf16_lossy(&units[units.len() - max_length..])
}

const STATUS_DETAIL_KEYS: [&str; 5] = ["command", "path", "file_path", "filePath", "prompt"];

fn read_status_string_field(value: Option<&Value>, keys: &[&str]) -> Option<String> {
    let value = value?;
    if let Some(s) = value.as_str() {
        let text = normalize_status_progress_text(s);
        return (!text.is_empty()).then_some(text);
    }
    let o = value.as_object()?;
    for key in keys {
        if let Some(s) = o.get(*key).and_then(Value::as_str) {
            let text = normalize_status_progress_text(s);
            if !text.is_empty() {
                return Some(text);
            }
        }
    }
    None
}

/// TS formatStatusStreamToolProgress (tool_call/tool_call_update events).
pub fn format_status_stream_tool_progress(event: &Value) -> Option<String> {
    let title = {
        let t = event
            .get("title")
            .and_then(Value::as_str)
            .or_else(|| event.get("kind").and_then(Value::as_str))
            .unwrap_or("tool");
        normalize_status_progress_text(t)
    };
    let detail = read_status_string_field(event.get("input"), &STATUS_DETAIL_KEYS)
        .or_else(|| {
            if event.get("content").is_some() {
                read_status_string_field(event.get("content"), &STATUS_DETAIL_KEYS)
            } else {
                None
            }
        })
        .or_else(|| read_status_string_field(event.get("raw"), &STATUS_DETAIL_KEYS));
    let status = event
        .get("status")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(|s| format!(" [{s}]"))
        .unwrap_or_default();
    let text = match detail {
        Some(d) => format!("{title}{status}: {d}"),
        None => format!("{title}{status}"),
    };
    (!text.is_empty()).then_some(text)
}

/// TS updateLiveStatusProgress (botsService.ts 3248-3269). The map value is
/// (kind, text); same-kind text accumulates, a kind switch replaces.
pub fn update_live_status_progress(
    map: &mut std::collections::HashMap<String, (String, String)>,
    event: &Value,
) {
    let ty = event.get("type").and_then(Value::as_str).unwrap_or("");
    let task_id = event.get("taskId").and_then(Value::as_str).unwrap_or("");
    if task_id.is_empty() {
        return;
    }
    if ty == "agent_message_chunk" || ty == "agent_thought_chunk" {
        let text = normalize_status_progress_text(
            event.get("content").and_then(Value::as_str).unwrap_or(""),
        );
        if text.is_empty() {
            return;
        }
        let kind = if ty == "agent_message_chunk" { "message" } else { "thought" };
        let previous = map.get(task_id);
        let combined = match previous {
            Some((pk, pt)) if pk == kind => format!("{pt}{text}"),
            _ => text,
        };
        map.insert(
            task_id.to_string(),
            (kind.to_string(), truncate_live_status_progress_text(&combined, 1000)),
        );
        return;
    }
    if ty == "tool_call" || ty == "tool_call_update" {
        if let Some(text) = format_status_stream_tool_progress(event) {
            map.insert(task_id.to_string(), ("tool".to_string(), text));
        }
    }
}

const MAX_LCS_CELLS: usize = 400_000;

fn split_logical_lines(content: Option<&str>) -> Vec<&str> {
    let Some(content) = content else { return vec![] };
    if content.is_empty() { return vec![]; }
    let mut lines: Vec<&str> = content.split('\n').collect();
    if lines.last() == Some(&"") { lines.pop(); }
    lines
}

/// TS shared/lineChangeStat.ts computeLineChangeStat: prefix/suffix trim, then
/// a line-level LCS; over MAX_LCS_CELLS it falls back to the conservative
/// whole-block count. Returns (added, removed).
pub fn compute_line_change_stat(before: Option<&str>, after: &str) -> (u64, u64) {
    let before_lines = split_logical_lines(before);
    let after_lines = split_logical_lines(Some(after));
    let mut prefix = 0usize;
    while prefix < before_lines.len()
        && prefix < after_lines.len()
        && before_lines[prefix] == after_lines[prefix]
    {
        prefix += 1;
    }
    let mut bt = before_lines.len() as isize - 1;
    let mut at = after_lines.len() as isize - 1;
    while bt >= prefix as isize
        && at >= prefix as isize
        && before_lines[bt as usize] == after_lines[at as usize]
    {
        bt -= 1;
        at -= 1;
    }
    let tb: &[&str] = if bt >= prefix as isize { &before_lines[prefix..=(bt as usize)] } else { &[] };
    let ta: &[&str] = if at >= prefix as isize { &after_lines[prefix..=(at as usize)] } else { &[] };
    if tb.is_empty() { return (ta.len() as u64, 0); }
    if ta.is_empty() { return (0, tb.len() as u64); }
    if tb.len() * ta.len() > MAX_LCS_CELLS {
        return (ta.len() as u64, tb.len() as u64);
    }
    let mut lcs = vec![0u64; ta.len() + 1];
    for bi in 1..=tb.len() {
        let mut prev_diag = 0u64;
        for ai in 1..=ta.len() {
            let prev_row = lcs[ai];
            if tb[bi - 1] == ta[ai - 1] {
                lcs[ai] = prev_diag + 1;
            } else {
                lcs[ai] = lcs[ai].max(lcs[ai - 1]);
            }
            prev_diag = prev_row;
        }
    }
    let unchanged = lcs[ta.len()];
    (ta.len() as u64 - unchanged, tb.len() as u64 - unchanged)
}

/// TS session/taskChangeSummary.ts buildPerTurnChangeSummaries: per-turn file
/// change summaries, aggregating same-path snapshots inside one turn.
/// Insertion-ordered (TS Map). File sort uses code-unit order where TS uses
/// localeCompare; equal for the ASCII paths this feeds.
fn build_per_turn_change_summaries(file_changes: &[Value]) -> Vec<(f64, Value)> {
    let mut result: Vec<(f64, Value)> = vec![];
    for turn in file_changes {
        let snapshots = turn.get("snapshots").and_then(Value::as_array).cloned().unwrap_or_default();
        if snapshots.is_empty() { continue; }
        let turn_index_key = turn.get("turnIndex").and_then(Value::as_f64).unwrap_or(0.0);
        let turn_index = turn.get("turnIndex").cloned().unwrap_or(Value::Null);
        let mut order: Vec<String> = vec![];
        let mut map: std::collections::HashMap<String, (Option<String>, String, u64)> =
            std::collections::HashMap::new();
        for snap in &snapshots {
            let path = snap.get("path").and_then(Value::as_str).unwrap_or("").to_string();
            let after = snap.get("afterContent").and_then(Value::as_str).unwrap_or("").to_string();
            let write_count = snap.get("writeCount").and_then(Value::as_u64).unwrap_or(0);
            match map.get_mut(&path) {
                Some(entry) => {
                    entry.1 = after;
                    entry.2 += write_count;
                }
                None => {
                    order.push(path.clone());
                    map.insert(
                        path.clone(),
                        (
                            snap.get("beforeContent").and_then(Value::as_str).map(str::to_string),
                            after,
                            write_count,
                        ),
                    );
                }
            }
        }
        let mut added = 0u64;
        let mut removed = 0u64;
        let mut files: Vec<Value> = vec![];
        for path in &order {
            let (before, after, write_count) = &map[path];
            let (a, r) = compute_line_change_stat(before.as_deref(), after);
            added += a;
            removed += r;
            files.push(json!({
                "path": path, "added": a, "removed": r,
                "writeCount": write_count, "lastTurnIndex": turn_index,
            }));
        }
        files.sort_by(|l, r| {
            let lp = l.get("path").and_then(Value::as_str).unwrap_or("");
            let rp = r.get("path").and_then(Value::as_str).unwrap_or("");
            lp.cmp(rp)
        });
        result.push((
            turn_index_key,
            json!({"fileCount": files.len(), "added": added, "removed": removed, "files": files}),
        ));
    }
    result
}

/// TS statusFormatting.ts readLatestAssistantTurnChangeSummary: the change
/// summary of the LATEST assistant turn only (task-level changeSummary merges
/// history and must not ride a third-party reply).
pub fn read_latest_assistant_turn_change_summary(snapshot: Option<&Value>) -> Option<Value> {
    let snapshot = snapshot?;
    let file_changes = snapshot.get("fileChanges").and_then(Value::as_array)?;
    if file_changes.is_empty() { return None; }
    let latest_turn = snapshot
        .get("messages")
        .and_then(Value::as_array)
        .and_then(|messages| {
            messages
                .iter()
                .rev()
                .find(|m| {
                    m.get("role").and_then(Value::as_str) == Some("assistant")
                        && m.get("turnIndex").map(|t| !t.is_null()).unwrap_or(false)
                })
                .and_then(|m| m.get("turnIndex").and_then(Value::as_f64))
        })?;
    let (_, summary) = build_per_turn_change_summaries(file_changes)
        .into_iter()
        .find(|(turn, _)| *turn == latest_turn)?;
    let file_count = summary.get("fileCount").and_then(Value::as_u64).unwrap_or(0);
    let files_len = summary.get("files").and_then(Value::as_array).map(|f| f.len()).unwrap_or(0);
    if file_count > 0 && files_len > 0 { Some(summary) } else { None }
}
