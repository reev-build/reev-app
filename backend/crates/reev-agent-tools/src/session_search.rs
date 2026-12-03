//! `SessionSearch`: full-text search over past sessions (SQLite FTS5, in-memory index built lazily and updated
//! per session when `messages.jsonl` changes). Indexes the ORIGINAL messages (the store keeps full originals even
//! when the model's view was cleared), so cleared tool output stays findable without re-reading files.
//! Layout read: `<root>/<session_id>/{meta.json,messages.jsonl}` (REEV `FileStore`).
//! Not in `Registry::with_builtin`: the host registers it with the sessions root.
use crate::{num_arg, str_arg, Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;

const MAX_TEXT_PER_MSG: usize = 8000;
const DEFAULT_LIMIT: usize = 8;

struct Index {
    conn: Connection,
    seen: HashMap<String, (u64, u64)>,
    titles: HashMap<String, String>,
}

pub struct SessionSearch {
    root: PathBuf,
    current: Arc<Mutex<Option<String>>>,
    idx: Mutex<Option<Index>>,
}

impl SessionSearch {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into(), current: Arc::new(Mutex::new(None)), idx: Mutex::new(None) }
    }
    /// Fallback for hosts that do not stamp CallInfo: the running session's id (scope "this").
    /// The stamped per-call id on the tool context takes precedence; this handle is process-wide.
    pub fn current_session(&self) -> Arc<Mutex<Option<String>>> {
        self.current.clone()
    }
}

fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() < 128 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        s.chars().take(n).collect()
    }
}

/// Searchable text of one stored message (text parts, tool calls, tool results; reasoning is skipped).
fn message_text(m: &Value) -> String {
    let mut out = String::new();
    for p in m.get("parts").and_then(Value::as_array).into_iter().flatten() {
        match p.get("type").and_then(Value::as_str) {
            Some("text") => {
                out.push_str(p.get("text").and_then(Value::as_str).unwrap_or(""));
                out.push('\n');
            }
            Some("toolCall") => {
                out.push_str(p.get("name").and_then(Value::as_str).unwrap_or(""));
                out.push(' ');
                out.push_str(&p.get("input").map(|v| v.to_string()).unwrap_or_default());
                out.push('\n');
            }
            Some("toolResult") => {
                out.push_str(&clip(p.get("output").and_then(Value::as_str).unwrap_or(""), MAX_TEXT_PER_MSG));
                out.push('\n');
            }
            _ => {}
        }
    }
    clip(&out, MAX_TEXT_PER_MSG)
}

fn stamp(p: &Path) -> Option<(u64, u64)> {
    let m = std::fs::metadata(p).ok()?;
    let t = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos() as u64;
    Some((m.len(), t))
}

impl Index {
    fn open() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| e.to_string())?;
        conn.execute_batch(
            "CREATE VIRTUAL TABLE docs USING fts5(text, session UNINDEXED, idx UNINDEXED, role UNINDEXED, ts UNINDEXED, tokenize='unicode61 remove_diacritics 2');",
        )
        .map_err(|e| format!("FTS5 unavailable: {e}"))?;
        Ok(Self { conn, seen: HashMap::new(), titles: HashMap::new() })
    }

    /// Re-index sessions whose messages file changed; drop sessions that disappeared.
    fn sync(&mut self, root: &Path) -> Result<usize, String> {
        let mut live: Vec<String> = vec![];
        let mut changed = 0;
        let rd = std::fs::read_dir(root).map_err(|e| format!("cannot read sessions dir: {e}"))?;
        let mut dirs: Vec<_> = rd.flatten().collect();
        dirs.sort_by_key(|e| e.file_name());
        for e in dirs {
            let id = e.file_name().to_string_lossy().to_string();
            if !safe_id(&id) {
                continue;
            }
            let mp = e.path().join("messages.jsonl");
            let Some(st) = stamp(&mp) else { continue };
            live.push(id.clone());
            if self.seen.get(&id) == Some(&st) {
                continue;
            }
            let title = std::fs::read(e.path().join("meta.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| v.get("title").and_then(Value::as_str).map(str::to_string)).unwrap_or_default();
            self.titles.insert(id.clone(), title);
            let txt = std::fs::read(&mp).map_err(|e| e.to_string())?;
            let txt = String::from_utf8_lossy(&txt);
            let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
            tx.execute("DELETE FROM docs WHERE session = ?1", params![id]).map_err(|e| e.to_string())?;
            {
                let mut ins = tx.prepare("INSERT INTO docs(text, session, idx, role, ts) VALUES (?1,?2,?3,?4,?5)").map_err(|e| e.to_string())?;
                for (i, line) in txt.lines().enumerate() {
                    let Ok(m) = serde_json::from_str::<Value>(line) else { continue };
                    let t = message_text(&m);
                    if t.trim().is_empty() {
                        continue;
                    }
                    let role = m.get("role").and_then(Value::as_str).unwrap_or("");
                    let ts = m.get("ts").and_then(Value::as_i64).unwrap_or(0);
                    ins.execute(params![t, id, i as i64, role, ts]).map_err(|e| e.to_string())?;
                }
            }
            tx.commit().map_err(|e| e.to_string())?;
            self.seen.insert(id, st);
            changed += 1;
        }
        let gone: Vec<String> = self.seen.keys().filter(|k| !live.contains(k)).cloned().collect();
        for g in gone {
            self.conn.execute("DELETE FROM docs WHERE session = ?1", params![g]).map_err(|e| e.to_string())?;
            self.seen.remove(&g);
            self.titles.remove(&g);
        }
        Ok(changed)
    }
}

/// Turn free text into a safe FTS5 query: every word quoted, joined with `op` (AND, then OR as fallback).
fn fts_query(q: &str, op: &str) -> Option<String> {
    let toks: Vec<String> = q.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|t| t.chars().count() >= 2).take(12).map(|t| format!("\"{t}\"")).collect();
    if toks.is_empty() {
        None
    } else {
        Some(toks.join(&format!(" {op} ")))
    }
}

impl Tool for SessionSearch {
    fn name(&self) -> &str {
        "SessionSearch"
    }
    fn description(&self) -> String {
        "Full-text search over this device's past conversations (messages, tool calls and tool outputs, including output that was cleared from the model's context). Use it to recall what was done, decided or found earlier without re-reading files. Returns snippets with session, message number and role. scope: all (default) or this.".into()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{
            "query":{"type":"string","description":"Words to look for (all must match; falls back to any)"},
            "scope":{"type":"string","enum":["all","this"],"description":"Search every session or only the current one"},
            "role":{"type":"string","enum":["user","assistant","tool"],"description":"Only messages with this role"},
            "limit":{"type":"number","description":"Max hits (default 8, max 30)"}
        },"required":["query"],"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn permission_target(&self, _input: &Value) -> Option<String> {
        None
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let q = str_arg(&input, "query")?;
        let limit = num_arg(&input, "limit").unwrap_or(DEFAULT_LIMIT as i64).clamp(1, 30);
        let scope_this = input.get("scope").and_then(Value::as_str) == Some("this");
        let role = input.get("role").and_then(Value::as_str).map(str::to_string);
        // The engine stamps the per-call session id on the context; only fall back to the shared
        // host handle when it is absent (the shared handle races when sessions run concurrently).
        let stamped = crate::lock_recover(&ctx.call).session_id.clone();
        let cur = if !stamped.is_empty() { Some(stamped) } else { crate::lock_recover(&self.current).clone() };
        if scope_this && cur.is_none() {
            return Err(ToolError::InvalidInput("scope \"this\" needs a running session id; use scope \"all\"".into()));
        }
        let mut g = crate::lock_recover(&self.idx);
        if g.is_none() {
            *g = Some(Index::open().map_err(ToolError::Io)?);
        }
        let ix = g.as_mut().unwrap();
        ix.sync(&self.root).map_err(ToolError::Io)?;
        let mut rows: Vec<(String, i64, String, String)> = vec![];
        for op in ["AND", "OR"] {
            let Some(m) = fts_query(q, op) else { return Err(ToolError::InvalidInput("query has no searchable words".into())) };
            let mut sql = String::from("SELECT session, idx, role, snippet(docs, 0, '«', '»', '…', 24) FROM docs WHERE docs MATCH ?1");
            let mut args: Vec<String> = vec![m];
            if scope_this {
                args.push(cur.clone().unwrap());
                sql.push_str(&format!(" AND session = ?{}", args.len()));
            }
            if let Some(r) = &role {
                args.push(r.clone());
                sql.push_str(&format!(" AND role = ?{}", args.len()));
            }
            sql.push_str(&format!(" ORDER BY rank LIMIT {limit}"));
            let mut st = ix.conn.prepare(&sql).map_err(|e| ToolError::Io(e.to_string()))?;
            let it = st
                .query_map(rusqlite::params_from_iter(args.iter()), |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))
                .map_err(|e| ToolError::Io(e.to_string()))?;
            rows = it.flatten().collect();
            if !rows.is_empty() {
                break;
            }
        }
        if rows.is_empty() {
            return Ok(ToolOutput::ok("No matches found").with_meta(json!({"hits":0})));
        }
        let mut out = String::new();
        let hits: Vec<Value> = rows.iter().map(|(s, i, r, sn)| json!({"session":s,"message":i,"role":r,"snippet":sn})).collect();
        for (s, i, r, sn) in &rows {
            let title = ix.titles.get(s).filter(|t| !t.is_empty()).map(|t| format!(" \"{}\"", clip(t, 60))).unwrap_or_default();
            out.push_str(&format!("{s}{title} #{i} {r}: {}\n", sn.replace('\n', " ")));
        }
        Ok(ToolOutput::ok(out).with_meta(json!({"hits":hits})))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ctx_for_tests;
    use std::fs;

    fn write_session(root: &Path, id: &str, title: &str, msgs: &[Value]) {
        let d = root.join(id);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("meta.json"), json!({"sessionId":id,"title":title}).to_string()).unwrap();
        let s: String = msgs.iter().map(|m| m.to_string() + "\n").collect();
        fs::write(d.join("messages.jsonl"), s).unwrap();
    }
    fn text(role: &str, t: &str) -> Value {
        json!({"role":role,"parts":[{"type":"text","text":t}],"ts":1})
    }
    fn setup() -> (tempfile::TempDir, SessionSearch, ToolCtx) {
        let d = tempfile::tempdir().unwrap();
        write_session(d.path(), "s1", "Fix login", &[text("user", "the login page crashes with a null pointer"), json!({"role":"assistant","parts":[{"type":"toolCall","id":"c1","name":"Read","input":{"path":"src/auth/login.rs"}}],"ts":2}), json!({"role":"tool","parts":[{"type":"toolResult","id":"c1","name":"Read","output":"fn verify_token() { unwrap() }","isError":false}],"ts":3})]);
        write_session(d.path(), "s2", "", &[text("user", "اشرح لي كيف يعمل البحث في الجلسات"), text("assistant", "The scheduler uses a priority queue")]);
        let tool = SessionSearch::new(d.path());
        let ctx = ctx_for_tests(d.path());
        (d, tool, ctx)
    }

    #[test]
    fn finds_text_tool_input_and_tool_output() {
        let (_d, t, ctx) = setup();
        let o = t.call(&ctx, json!({"query":"null pointer"})).unwrap();
        assert!(o.text.contains("s1 \"Fix login\" #0 user") && o.text.contains('«'), "{}", o.text);
        let o = t.call(&ctx, json!({"query":"auth login.rs"})).unwrap();
        assert!(o.text.contains("#1 assistant"), "{}", o.text);
        let o = t.call(&ctx, json!({"query":"verify_token","role":"tool"})).unwrap();
        assert!(o.text.contains("#2 tool"), "{}", o.text);
    }

    #[test]
    fn arabic_and_fallback_or() {
        let (_d, t, ctx) = setup();
        let o = t.call(&ctx, json!({"query":"البحث الجلسات"})).unwrap();
        assert!(o.text.contains("s2 #0 user"), "{}", o.text);
        // AND finds nothing (no message has both), OR fallback finds both sessions
        let o = t.call(&ctx, json!({"query":"scheduler pointer"})).unwrap();
        assert!(o.text.contains("s1") && o.text.contains("s2"), "{}", o.text);
        assert_eq!(t.call(&ctx, json!({"query":"zzzqqq"})).unwrap().text, "No matches found");
    }

    #[test]
    fn hostile_query_is_sanitised() {
        let (_d, t, ctx) = setup();
        for q in ["\" OR \"", "NEAR(a b)", "col:text*", "a AND (", "'; DROP TABLE docs;--"] {
            let r = t.call(&ctx, json!({"query":q}));
            match r {
                Ok(_) => {}
                Err(ToolError::InvalidInput(_)) => {}
                Err(e) => panic!("{q}: {e}"),
            }
        }
        assert!(matches!(t.call(&ctx, json!({"query":"! ?"})), Err(ToolError::InvalidInput(_))));
        // index still alive
        assert!(t.call(&ctx, json!({"query":"scheduler"})).unwrap().text.contains("s2"));
    }

    #[test]
    fn scope_this_prefers_the_stamped_call_context() {
        // The engine stamps the per-call session id on the tool context; the shared host handle is
        // only a fallback and must not override the stamp (it races across concurrent sessions).
        let (d, t, ctx) = setup();
        let p = d.path().join("s2/messages.jsonl");
        std::fs::write(&p, text("user", "stamped context lookup").to_string() + "\n").unwrap();
        *t.current_session().lock().unwrap() = Some("s1".into());
        crate::lock_recover(&ctx.call).session_id = "s2".into();
        let o = t.call(&ctx, json!({"query":"stamped","scope":"this"})).unwrap();
        assert!(o.text.contains("s2"), "{}", o.text);
    }

    #[test]
    fn scope_this_and_incremental_update() {
        let (d, t, ctx) = setup();
        assert!(matches!(t.call(&ctx, json!({"query":"login","scope":"this"})), Err(ToolError::InvalidInput(_))));
        *t.current_session().lock().unwrap() = Some("s2".into());
        let o = t.call(&ctx, json!({"query":"login","scope":"this"})).unwrap();
        assert_eq!(o.text, "No matches found");
        // append a message to s2 (file changes), then it is found without rebuilding everything
        let p = d.path().join("s2/messages.jsonl");
        let mut s = fs::read_to_string(&p).unwrap();
        s.push_str(&(text("user", "now check the login flow too").to_string() + "\n"));
        fs::write(&p, s).unwrap();
        let o = t.call(&ctx, json!({"query":"login flow","scope":"this"})).unwrap();
        assert!(o.text.contains("s2") && o.text.contains("#2 user"), "{}", o.text);
        // deleted session disappears
        fs::remove_dir_all(d.path().join("s1")).unwrap();
        let o = t.call(&ctx, json!({"query":"null pointer"})).unwrap();
        assert_eq!(o.text, "No matches found");
    }

    #[test]
    fn limit_and_missing_root() {
        let (_d, t, ctx) = setup();
        let o = t.call(&ctx, json!({"query":"the","limit":1})).unwrap();
        assert!(o.text.lines().count() <= 1);
        let bad = SessionSearch::new("/nonexistent/reev-sessions");
        assert!(matches!(bad.call(&ctx, json!({"query":"x1"})), Err(ToolError::Io(_))));
    }
}
