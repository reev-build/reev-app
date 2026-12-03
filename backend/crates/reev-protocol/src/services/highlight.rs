//! `highlight` channel: exposes the `reev-highlight` editor crate (data s1g)
//! over the WS RPC contract.
//!
//! - `highlightRange {text, lang?|path?, firstLine, lastLine}`: tree-sitter
//!   highlight spans per line range; columns are UTF-16 code units (Dart
//!   string indices), `class` indexes into the returned `classes` list.
//! - `diagnosticsForSave {path, text, cwd?}`: per-save diagnostics. Runs the
//!   default checkers that match the extension (cargo/ruff/eslint/dart/tsc)
//!   and falls back to tree-sitter syntax errors when none produce a usable
//!   result.
//! - `symbolsIndex {path, text?}` / `symbolsRemove {path}`: maintain the
//!   hub-side symbol index (repo-map style; text omitted = read from disk).
//! - `symbolsSearch {query, limit?}`: ranked @symbol lookup.
//! - `symbolsOutline {maxChars?}`: budgeted outline for the agent.
//! - `classes`: the stable span-class table.
use super::{req_str, svc_err, Service, SvcResult};
use reev_highlight::{Checker, Highlight, Lang, SymbolIndex};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

fn herr(msg: String) -> (String, String) {
    svc_err("fault.highlight.failed", &msg)
}

fn lang_of(o: &Map<String, Value>) -> Result<Lang, String> {
    if let Some(l) = o.get("lang").and_then(Value::as_str) {
        return Lang::ALL
            .iter()
            .copied()
            .find(|x| x.name() == l.to_ascii_lowercase())
            .ok_or_else(|| format!("unsupported language: {l}"));
    }
    if let Some(p) = o.get("path").and_then(Value::as_str) {
        let ext = p.rsplit('.').next().unwrap_or("");
        return Lang::from_extension(ext)
            .ok_or_else(|| format!("cannot determine language from path: {p}"));
    }
    Err("lang or path required".into())
}

pub struct HighlightService {
    hl: Mutex<Highlight>,
    index: Mutex<SymbolIndex>,
}

impl Default for HighlightService {
    fn default() -> Self {
        Self::new()
    }
}

impl HighlightService {
    pub fn new() -> Self {
        Self {
            hl: Mutex::new(Highlight::new()),
            index: Mutex::new(SymbolIndex::new()),
        }
    }

    fn highlight_range(&self, p: &Value) -> Result<Value, String> {
        let o = p.as_object().ok_or("params")?;
        let text = req_str(o, "text").map_err(|e| e.1)?;
        let lang = lang_of(o)?;
        let first = o.get("firstLine").and_then(Value::as_u64).unwrap_or(0) as u32;
        let last = o
            .get("lastLine")
            .and_then(Value::as_u64)
            .unwrap_or(u32::MAX as u64) as u32;
        let spans = self
            .hl
            .lock()
            .unwrap()
            .highlight_range(lang, &text, first, last)
            .map_err(|e| e.to_string())?;
        Ok(json!({
            "lang": lang.name(),
            "classes": reev_highlight::CLASSES,
            "spans": spans
                .iter()
                .map(|s| json!({"line": s.line, "start": s.start, "end": s.end, "class": s.class}))
                .collect::<Vec<_>>(),
        }))
    }

    fn diagnostics_for_save(&self, p: &Value) -> Result<Value, String> {
        let o = p.as_object().ok_or("params")?;
        let path = req_str(o, "path").map_err(|e| e.1)?;
        let text = req_str(o, "text").map_err(|e| e.1)?;
        let file = PathBuf::from(&path);
        let cwd = o
            .get("cwd")
            .and_then(Value::as_str)
            .map(PathBuf::from)
            .or_else(|| file.parent().map(Path::to_path_buf))
            .ok_or("cwd")?;
        let checkers = vec![
            Checker::cargo_check(),
            Checker::ruff(),
            Checker::eslint(),
            Checker::dart_analyze(),
            Checker::tsc(),
        ];
        let res = reev_highlight::diagnostics_for_save(&file, &text, &cwd, &checkers);
        Ok(json!({
            "diagnostics": res.diagnostics,
            "runs": res.runs.iter().map(|r| json!({
                "checker": r.checker,
                "status": match &r.status {
                    reev_highlight::RunStatus::Ok => json!("ok"),
                    reev_highlight::RunStatus::Unavailable(e) => json!({"unavailable": e}),
                    reev_highlight::RunStatus::TimedOut => json!("timedOut"),
                    reev_highlight::RunStatus::BadOutput(e) => json!({"badOutput": e}),
                },
                "millis": r.millis,
            })).collect::<Vec<_>>(),
            "fallbackUsed": res.fallback_used,
        }))
    }

    fn symbols_index(&self, p: &Value) -> Result<Value, String> {
        let o = p.as_object().ok_or("params")?;
        let path = req_str(o, "path").map_err(|e| e.1)?;
        let text = match o.get("text").and_then(Value::as_str) {
            Some(t) => t.to_string(),
            None => std::fs::read_to_string(&path)
                .map_err(|e| format!("cannot read {path}: {e}"))?,
        };
        let n = crate::lock_recover(&self.index).index_file(&path, &text);
        Ok(json!({"path": path, "symbols": n}))
    }

    fn symbols_search(&self, p: &Value) -> Result<Value, String> {
        let o = p.as_object().ok_or("params")?;
        let query = req_str(o, "query").map_err(|e| e.1)?;
        let limit = o.get("limit").and_then(Value::as_u64).unwrap_or(20) as usize;
        let hits = crate::lock_recover(&self.index).search(&query, limit);
        Ok(json!({
            "hits": hits.iter().map(|h| json!({
                "file": h.file,
                "score": h.score,
                "name": h.symbol.name,
                "kind": h.symbol.kind,
                "line": h.symbol.line,
                "endLine": h.symbol.end_line,
                "col": h.symbol.col,
                "signature": h.symbol.signature,
            })).collect::<Vec<_>>(),
        }))
    }
}

impl Service for HighlightService {
    fn channel(&self) -> &'static str {
        "highlight"
    }

    fn commands(&self) -> &'static [&'static str] {
        &[
            "highlightRange",
            "diagnosticsForSave",
            "symbolsIndex",
            "symbolsRemove",
            "symbolsSearch",
            "symbolsOutline",
            "classes",
        ]
    }

    fn call(&self, cmd: &str, p: Value) -> SvcResult {
        match self.call_inner(cmd, p) {
            Ok(v) => Ok(v),
            Err(e) => Err(herr(e)),
        }
    }
}

impl HighlightService {
    fn call_inner(&self, cmd: &str, p: Value) -> Result<Value, String> {
        match cmd {
            "highlightRange" => self.highlight_range(&p),
            "diagnosticsForSave" => self.diagnostics_for_save(&p),
            "symbolsIndex" => self.symbols_index(&p),
            "symbolsRemove" => {
                let o = p.as_object().ok_or("params")?;
                let path = req_str(o, "path").map_err(|e| e.1)?;
                let removed = crate::lock_recover(&self.index).remove_file(&path);
                Ok(json!({"removed": removed}))
            }
            "symbolsSearch" => self.symbols_search(&p),
            "symbolsOutline" => {
                let max = p
                    .as_object()
                    .and_then(|o| o.get("maxChars"))
                    .and_then(Value::as_u64)
                    .unwrap_or(8192) as usize;
                let outline = crate::lock_recover(&self.index).outline(max);
                Ok(json!({"outline": outline}))
            }
            "classes" => Ok(json!({"classes": reev_highlight::CLASSES})),
            _ => Err(format!("unknown command {cmd}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlight_range_returns_utf16_spans() {
        let svc = HighlightService::new();
        let v = svc
            .call(
                "highlightRange",
                json!({"text": "fn main() {\n    let x = 1;\n}\n", "lang": "rust", "firstLine": 0, "lastLine": 0}),
            )
            .unwrap();
        let spans = v["spans"].as_array().unwrap();
        assert!(!spans.is_empty());
        assert!(spans.iter().all(|s| s["line"] == 0));
        // `fn` is a keyword: class index must resolve in the classes table.
        let kw = spans.iter().find(|s| s["start"] == 0 && s["end"] == 2).unwrap();
        let classes = v["classes"].as_array().unwrap();
        assert_eq!(classes[kw["class"].as_u64().unwrap() as usize], "keyword");
        // Line windowing: asking for line 1 only returns line-1 spans.
        let v = svc
            .call(
                "highlightRange",
                json!({"text": "fn main() {\n    let x = 1;\n}\n", "path": "/a/b.rs", "firstLine": 1, "lastLine": 1}),
            )
            .unwrap();
        assert!(v["spans"].as_array().unwrap().iter().all(|s| s["line"] == 1));
    }

    #[test]
    fn diagnostics_falls_back_to_syntax_issues() {
        let svc = HighlightService::new();
        // .py: ruff is not installed in this environment, so the checker is
        // unavailable and the tree-sitter fallback reports the syntax error.
        let v = svc
            .call(
                "diagnosticsForSave",
                json!({"path": "/tmp/diag-x.py", "text": "def f(:\n    pass\n"}),
            )
            .unwrap();
        assert_eq!(v["fallbackUsed"], true);
        let d = v["diagnostics"].as_array().unwrap();
        assert!(!d.is_empty());
        assert_eq!(d[0]["source"], "syntax");
        assert_eq!(d[0]["severity"], "error");
    }

    #[test]
    fn symbols_index_search_outline_remove() {
        let svc = HighlightService::new();
        let n = svc
            .call(
                "symbolsIndex",
                json!({"path": "/w/a.rs", "text": "pub fn alpha() {}\nfn beta() {}\n"}),
            )
            .unwrap();
        assert_eq!(n["symbols"], 2);
        svc.call(
            "symbolsIndex",
            json!({"path": "/w/b.md", "text": "# Alpha Notes\n\ntext\n"}),
        )
        .unwrap();

        let hits = svc.call("symbolsSearch", json!({"query": "alpha"})).unwrap();
        let hits = hits["hits"].as_array().unwrap();
        assert_eq!(hits[0]["name"], "alpha");
        assert_eq!(hits[0]["file"], "/w/a.rs");
        assert!(hits.iter().any(|h| h["name"] == "Alpha Notes"));

        let outline = svc.call("symbolsOutline", json!({})).unwrap();
        let outline = outline["outline"].as_str().unwrap();
        assert!(outline.contains("/w/a.rs:"));
        assert!(outline.contains("function alpha (L1)"));

        let r = svc.call("symbolsRemove", json!({"path": "/w/a.rs"})).unwrap();
        assert_eq!(r["removed"], true);
        let hits = svc.call("symbolsSearch", json!({"query": "beta"})).unwrap();
        assert!(hits["hits"].as_array().unwrap().is_empty());
    }

    #[test]
    fn bad_params_are_invalid_payload() {
        let svc = HighlightService::new();
        let (code, _) = svc
            .call("highlightRange", json!({"lang": "rust"}))
            .unwrap_err();
        // req_str errors map through the channel error code here.
        assert_eq!(code, "fault.highlight.failed");
        assert!(svc
            .call("highlightRange", json!({"text": "x", "lang": "cobol"}))
            .is_err());
    }
}
