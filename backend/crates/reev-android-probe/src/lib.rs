//! Exercises one call into each native-heavy crate: FTS5 (bundled SQLite), every tree-sitter
//! grammar, and the snapshot secret scan. Returns 0 when everything worked.
use reev_fts::{FtsIndex, MessageRec, SearchOptions};

pub fn probe() -> i32 {
    let mut ix = match FtsIndex::open_in_memory() { Ok(i) => i, Err(_) => return 1 };
    let m = MessageRec { message_id: "m".into(), session_id: "s".into(), seq: 0, role: "user".into(), ts: 0, text: "السَّلامُ عليكم".into() };
    if ix.upsert_message(&m).is_err() { return 2; }
    match ix.search("السلام", &SearchOptions::default()) { Ok(h) if h.len() == 1 => {} _ => return 3 }
    let samples: [(&str, &str); 13] = [("rs", "fn a() {}"), ("py", "def a(): pass"), ("js", "function a(){}"), ("ts", "let a: number = 1;"),
        ("json", "{\"a\":1}"), ("dart", "class A {}"), ("md", "# t\n"), ("yml", "a: 1\n"), ("toml", "a = 1\n"), ("kt", "fun a() {}"),
        ("sh", "echo hi"), ("html", "<p>x</p>"), ("css", "a { color: red }")];
    for (ext, src) in samples {
        let Some(l) = reev_highlight::Lang::from_extension(ext) else { return 10 };
        let mut h = reev_highlight::Highlight::new();
        if h.highlight_range(l, src, 0, 5).is_err() { return 11; }
    }
    if reev_snapshots::secrets::scan_text("AKIAIOSFODNN7EXAMPLE").is_empty() { return 20; }
    0
}

#[no_mangle]
pub extern "C" fn reev_probe() -> i32 {
    probe()
}

#[cfg(test)]
mod tests {
    #[test]
    fn probe_passes_on_host() {
        assert_eq!(super::probe(), 0);
    }
}
