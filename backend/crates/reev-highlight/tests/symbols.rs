use reev_highlight::*;

fn names(lang: Lang, src: &str) -> Vec<(String, String)> {
    definitions(lang, src).into_iter().map(|s| (s.kind, s.name)).collect()
}
fn has(v: &[(String, String)], kind: &str, name: &str) -> bool {
    v.iter().any(|(k, n)| k == kind && n == name)
}

#[test]
fn new_grammars_highlight() {
    let samples = [
        (Lang::Dart, "class A { final int x = 1; // c\n  void f() { print('hi'); } }\n", "keyword"),
        (Lang::Markdown, "# Title\n\n```rust\nfn a() {}\n```\n", "text.title"),
        (Lang::Yaml, "name: reev\nitems:\n  - a: true\n# note\n", "comment"),
        (Lang::Toml, "[package]\nname = \"reev\"\nn = 3\n", "string"),
        (Lang::Kotlin, "package a\n@Suppress(\"x\") fun main() { val s = \"hi\" // c\n}\n", "keyword"),
    ];
    let mut h = Highlight::new();
    for (l, src, class) in samples {
        let spans = h.highlight_range(l, src, 0, 20).unwrap();
        assert!(spans.iter().any(|s| CLASSES[s.class as usize] == class), "{l:?} {class}: {:?}", spans.iter().map(|s| CLASSES[s.class as usize]).collect::<Vec<_>>());
        assert!(syntax_issues(l, src, 5).is_empty(), "{l:?} clean source flagged: {:?}", syntax_issues(l, src, 5));
    }
    let k = h.highlight_range(Lang::Kotlin, "val s = \"hi\" // c\n", 0, 0).unwrap();
    let c: Vec<&str> = k.iter().map(|s| CLASSES[s.class as usize]).collect();
    assert!(c.contains(&"string") && c.contains(&"comment"), "{c:?}");
    for (ext, lang) in [("dart", Lang::Dart), ("md", Lang::Markdown), ("yml", Lang::Yaml), ("toml", Lang::Toml), ("kt", Lang::Kotlin), ("kts", Lang::Kotlin)] {
        assert_eq!(Lang::from_extension(ext), Some(lang));
    }
    assert!(Lang::ALL.len() == 13);
}

#[test]
fn old_class_indices_are_stable() {
    assert_eq!(CLASSES[0], "attribute");
    assert_eq!(CLASSES[26], "variable.parameter");
    assert_eq!(CLASSES[27], "boolean");
}

#[test]
fn rust_definitions() {
    let src = "pub struct Foo;\nimpl Foo {\n    pub fn bar(&self) {}\n}\nfn free() {}\ntrait T { fn m(&self); }\nmod inner {}\nmacro_rules! mk { () => {} }\n";
    let n = names(Lang::Rust, src);
    assert!(has(&n, "class", "Foo"), "{n:?}");
    assert!(has(&n, "function", "bar") || has(&n, "method", "bar"), "{n:?}");
    assert!(has(&n, "function", "free"), "{n:?}");
    assert!(has(&n, "interface", "T"), "{n:?}");
    assert!(has(&n, "module", "inner"), "{n:?}");
    let d = definitions(Lang::Rust, src);
    let bar = d.iter().find(|s| s.name == "bar").unwrap();
    assert_eq!((bar.line, bar.col), (2, 11));
    assert_eq!(bar.signature, "pub fn bar(&self) {}");
}

#[test]
fn python_js_ts_dart_kotlin_definitions() {
    let py = names(Lang::Python, "class A:\n    def m(self): pass\ndef f(): pass\n");
    assert!(has(&py, "class", "A") && has(&py, "function", "f"), "{py:?}");
    let js = names(Lang::JavaScript, "class C { run() {} }\nfunction g() {}\nconst h = () => 1;\n");
    assert!(has(&js, "class", "C") && has(&js, "function", "g"), "{js:?}");
    let ts = names(Lang::TypeScript, "interface I { a: string }\nclass K {}\nfunction f(): void {}\n");
    assert!(has(&ts, "interface", "I") && has(&ts, "class", "K") && has(&ts, "function", "f"), "{ts:?}");
    let dart = names(Lang::Dart, "class Widget {\n  void build() {}\n}\nvoid main() {}\nmixin M {}\nenum E { a }\n");
    assert!(has(&dart, "class", "Widget") && has(&dart, "function", "main") && has(&dart, "class", "M") && has(&dart, "class", "E"), "{dart:?}");
    let kt = names(Lang::Kotlin, "class A { fun m() {} }\nobject O\nfun top() {}\ninterface I\n");
    assert!(has(&kt, "class", "A") && has(&kt, "class", "O") && has(&kt, "function", "top") && has(&kt, "function", "m") && has(&kt, "class", "I"), "{kt:?}");
}

#[test]
fn markdown_headings_and_toml_tables() {
    let md = names(Lang::Markdown, "# Intro\ntext\n## Usage\n");
    assert!(has(&md, "heading", "Intro") && has(&md, "heading", "Usage"), "{md:?}");
    let toml = names(Lang::Toml, "[package]\nname = \"x\"\n[[bin]]\nname = \"y\"\n");
    assert!(has(&toml, "module", "package") && has(&toml, "module", "bin"), "{toml:?}");
    assert!(definitions(Lang::Json, "{\"a\":1}").is_empty());
}

#[test]
fn arabic_identifiers_and_multibyte_columns_use_utf16() {
    let d = definitions(Lang::Python, "print('😀'); \ndef دالة(): pass\n");
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!((d[0].name.as_str(), d[0].line, d[0].col), ("دالة", 1, 4));
    let e = definitions(Lang::Python, "def f(): pass; 😀 = 1\nclass \u{1F600}x: pass\n");
    assert!(e.iter().any(|s| s.name == "f"));
}

#[test]
fn broken_source_still_yields_the_definitions_that_parse() {
    let d = names(Lang::Rust, "fn ok() {}\nfn broken( {{{\nfn also_ok() {}\n");
    assert!(has(&d, "function", "ok"), "{d:?}");
}

fn index() -> SymbolIndex {
    let mut ix = SymbolIndex::new();
    ix.index_file("src/store.rs", "pub struct SessionStore;\nimpl SessionStore { pub fn open() {} }\nfn session_list() {}\n");
    ix.index_file("src/ui.dart", "class SessionView {}\nvoid sessions() {}\n");
    ix.index_file("README.md", "# Sessions\n");
    ix.index_file("data.bin", "garbage");
    ix
}

#[test]
fn search_ranks_exact_prefix_substring_fuzzy() {
    let ix = index();
    assert_eq!(ix.file_count(), 3);
    let h = ix.search("@SessionStore", 5);
    assert_eq!((h[0].file.as_str(), h[0].symbol.name.as_str(), h[0].score), ("src/store.rs", "SessionStore", 100));
    let h = ix.search("session", 10);
    assert!(h[0].score >= 75 && h.iter().all(|x| x.symbol.name.to_lowercase().contains("session")), "{h:?}");
    assert!(h.len() >= 4);
    // shorter names rank before longer ones at equal score
    let pref: Vec<&str> = h.iter().filter(|x| x.score == 75).map(|x| x.symbol.name.as_str()).collect();
    let mut sorted = pref.clone();
    sorted.sort_by_key(|n| n.len());
    assert_eq!(pref, sorted);
    // fuzzy subsequence
    let f = ix.search("sstore", 3);
    assert_eq!(f[0].symbol.name, "SessionStore");
    assert_eq!(f[0].score, 25);
    assert!(ix.search("   ", 5).is_empty());
    assert!(ix.search("zzzzqq", 5).is_empty());
    assert_eq!(ix.search("session", 2).len(), 2);
}

#[test]
fn reindex_replaces_and_remove_drops() {
    let mut ix = index();
    let before = ix.symbol_count();
    assert_eq!(ix.index_file("src/ui.dart", "class Other {}\n"), 1);
    assert!(ix.search("SessionView", 5).is_empty());
    assert_eq!(ix.search("Other", 5).len(), 1);
    assert_eq!(ix.index_file("src/ui.dart", "// nothing\n"), 0);
    assert_eq!(ix.file_count(), 2);
    assert!(ix.remove_file("src/store.rs"));
    assert!(!ix.remove_file("src/store.rs"));
    assert!(ix.symbol_count() < before);
}

#[test]
fn outline_is_budgeted_and_reports_omissions() {
    let ix = index();
    let full = ix.outline(10_000);
    assert!(full.contains("src/store.rs:\n") && full.contains("  class SessionStore (L1)"), "{full}");
    assert!(!full.contains("omitted"));
    let cut = ix.outline(60);
    assert!(cut.contains("more files omitted"), "{cut}");
    assert!(cut.len() < 140);
}
