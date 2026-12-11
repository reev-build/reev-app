//! `@`-mentions as structured parts: `session/send {text, mentions: [{type:"file", path, range?:{start,end}}]}`.
//! The engine expands them once, at send time, into a bounded block that rides on the user message (so queued and
//! edited inputs keep the same content) and reports `mentions.expanded {count, tokens, truncated, skipped}` ("N tokens
//! added"). Reading goes through `EngineConfig.mention_reader(cwd, path)`; the engine only accepts workspace-relative
//! paths (no `..`, absolute only inside the cwd) and slices `range` (1-based, inclusive lines) itself.
use super::*;

pub type MentionReader = Arc<dyn Fn(&str, &str) -> Result<String, String> + Send + Sync>;
pub const MAX_MENTIONS: usize = 20;
pub const FILE_CAP_CHARS: usize = 64_000;
pub const TOTAL_CAP_CHARS: usize = 200_000;

fn safe_rel(cwd: &str, path: &str) -> Option<String> {
    let p = path.trim();
    if p.is_empty() || p.contains('\0') {
        return None;
    }
    let rel = if p.starts_with('/') {
        let base = cwd.trim_end_matches('/');
        p.strip_prefix(base).and_then(|r| r.strip_prefix('/'))?.to_string()
    } else {
        p.trim_start_matches("./").to_string()
    };
    if rel.is_empty() || rel.split(['/', '\\']).any(|c| c == "..") || rel.contains(':') && rel.len() > 1 && rel.as_bytes()[1] == b':' {
        return None;
    }
    Some(rel)
}

impl Engine {
    /// Expand mentions to `(block, summary)`; `block` is empty when nothing could be read.
    pub(crate) fn expand_mentions(&self, cwd: &str, mentions: &[Value]) -> (String, Value) {
        let Some(reader) = self.0.cfg.mention_reader.clone() else {
            return (String::new(), json!({"count": 0, "tokens": 0, "truncated": false, "skipped": mentions.iter().map(|m| json!({"path": m["path"], "reason": "no reader"})).collect::<Vec<_>>()}));
        };
        let mut block = String::new();
        let (mut count, mut truncated, mut total) = (0usize, false, 0usize);
        let mut skipped = vec![];
        for (i, m) in mentions.iter().enumerate() {
            let path = m["path"].as_str().unwrap_or("");
            if i >= MAX_MENTIONS {
                skipped.push(json!({"path": path, "reason": "too many mentions"}));
                continue;
            }
            if m["type"].as_str().map_or(false, |t| t != "file") {
                skipped.push(json!({"path": path, "reason": "unsupported type"}));
                continue;
            }
            let Some(rel) = safe_rel(cwd, path) else {
                skipped.push(json!({"path": path, "reason": "path outside the workspace"}));
                continue;
            };
            let text = match reader(cwd, &rel) {
                Ok(t) => t,
                Err(e) => {
                    skipped.push(json!({"path": path, "reason": e}));
                    continue;
                }
            };
            let (start, end) = (m.pointer("/range/start").and_then(Value::as_u64), m.pointer("/range/end").and_then(Value::as_u64));
            let (body, label) = match (start, end) {
                (Some(a), b) if a >= 1 => {
                    let lines: Vec<&str> = text.lines().collect();
                    let a0 = (a as usize - 1).min(lines.len());
                    let b0 = b.map_or(lines.len(), |b| (b as usize).clamp(a0, lines.len()));
                    (lines[a0..b0].join("\n"), format!(" lines=\"{}-{}\"", a0 + 1, b0))
                }
                _ => (text, String::new()),
            };
            let room = TOTAL_CAP_CHARS.saturating_sub(total);
            let cap = FILE_CAP_CHARS.min(room);
            if cap == 0 {
                skipped.push(json!({"path": path, "reason": "size budget used up"}));
                truncated = true;
                continue;
            }
            let n = body.chars().count();
            let (shown, cut) = if n > cap { (body.chars().take(cap).collect::<String>(), true) } else { (body, false) };
            total += shown.chars().count();
            truncated |= cut;
            let note = if cut { format!("\n[truncated: {cap} of {n} characters]") } else { String::new() };
            block.push_str(&format!("<mentioned_file path=\"{}\"{}>\n{}{}\n</mentioned_file>\n", rel.replace('"', "'"), label, shown.replace("</mentioned_file>", "< /mentioned_file>"), note));
            count += 1;
        }
        // The same estimator every other stage uses: a reported token count in a second vocabulary
        // is how two numbers for one block end up disagreeing.
        let tokens = reev_context::est_tokens(&block);
        (block, json!({"count": count, "tokens": tokens, "truncated": truncated, "skipped": skipped}))
    }

    /// `session/send` with mentions: queue the input with the expanded block as intent.
    pub(crate) fn send_with_mentions(&self, id: &str, text: &str, mentions: &[Value]) -> Result<Value, RpcError> {
        self.send_rich(id, text, mentions, &[], None, None)
    }

    /// `session/send` with mentions and/or attachment refs (`[{ref,fileName,mime,bytes}]`) carried as the queue item's intent.
    /// `exec` is the per-execution selection a send may carry (`modelSelection` + `modelExecution`); it is the same
    /// `ExecCfg` the edit path builds, so a send with mentions or attachments spends a card exactly like a plain one.
    pub(crate) fn send_rich(&self, id: &str, text: &str, mentions: &[Value], attachments: &[Value], delivery: Option<String>, exec: Option<Arc<ExecCfg>>) -> Result<Value, RpcError> {
        let s = self.get(id)?;
        let cwd = s.meta.lock().unwrap_or_else(|e| e.into_inner()).cwd.clone();
        let (block, summary) = if mentions.is_empty() { (String::new(), json!(null)) } else { self.expand_mentions(&cwd, mentions) };
        if !mentions.is_empty() { self.emit(&s, "mentions.expanded", summary.clone()); }
        let mut intent = json!({});
        if !block.is_empty() { intent["mentionText"] = json!(block); }
        if !attachments.is_empty() { intent["attachments"] = json!(attachments); }
        let intent = if intent.as_object().map_or(true, |o| o.is_empty()) { None } else { Some(intent) };
        let mut r = self.send_item_delivered(id, text, intent, exec, delivery, None)?;
        if !mentions.is_empty() { r["mentions"] = summary; }
        Ok(r)
    }
}
