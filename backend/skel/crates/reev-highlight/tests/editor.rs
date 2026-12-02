use reev_highlight::*;
use std::path::Path;
use std::time::Duration;

fn classes(src: &str, lang: Lang, first: u32, last: u32) -> Vec<(u32, String, &'static str)> {
    let mut h = Highlight::new();
    h.highlight_range(lang, src, first, last).unwrap().into_iter().map(|s| {
        let text: String = src.lines().nth(s.line as usize).unwrap().encode_utf16().skip(s.start as usize).take((s.end - s.start) as usize).collect::<Vec<u16>>().pipe(|v| String::from_utf16(&v).unwrap());
        (s.line, text, CLASSES[s.class as usize])
    }).collect()
}
trait Pipe: Sized { fn pipe<R>(self, f: impl FnOnce(Self) -> R) -> R { f(self) } }
impl<T> Pipe for T {}

#[test]
fn rust_spans_for_keywords_strings_comments() {
    let src = "fn main() {\n    let s = \"hi\"; // note\n}\n";
    let c = classes(src, Lang::Rust, 0, 2);
    assert!(c.iter().any(|x| x.1 == "fn" && x.2 == "keyword"), "{c:?}");
    assert!(c.iter().any(|x| x.1 == "\"hi\"" && x.2 == "string"), "{c:?}");
    assert!(c.iter().any(|x| x.1.starts_with("// note") && x.2 == "comment"), "{c:?}");
}

#[test]
fn line_window_only_returns_requested_lines_and_splits_multiline_tokens() {
    let src = "/* a\nb\nc */\nlet x = 1;\n";
    let c = classes(src, Lang::JavaScript, 1, 1);
    assert_eq!(c.len(), 1);
    assert_eq!((c[0].0, c[0].1.as_str(), c[0].2), (1, "b", "comment"));
    let all = classes(src, Lang::JavaScript, 0, 3);
    assert_eq!(all.iter().filter(|x| x.2 == "comment").count(), 3);
}

#[test]
fn columns_are_utf16_units_for_dart() {
    // Arabic text and an emoji (2 UTF-16 units, 4 UTF-8 bytes) before the string
    let src = "x = '😀'  # تعليق\n";
    let mut h = Highlight::new();
    let spans = h.highlight_range(Lang::Python, src, 0, 0).unwrap();
    let s = spans.iter().find(|s| CLASSES[s.class as usize] == "string").unwrap();
    assert_eq!((s.start, s.end), (4, 8)); // ' + emoji(2) + '
    let cm = spans.iter().find(|s| CLASSES[s.class as usize] == "comment").unwrap();
    assert_eq!(cm.start, 10);
    assert_eq!(cm.end, "x = '😀'  # تعليق".encode_utf16().count() as u32);
}

#[test]
fn all_default_grammars_load_and_highlight() {
    let samples = [
        (Lang::Rust, "fn a() {}"),
        (Lang::Json, "{\"a\": 1, \"b\": [true, null]}"),
        (Lang::Python, "def f(x):\n    return 1\n"),
        (Lang::JavaScript, "const a = () => 1;"),
        (Lang::TypeScript, "const a: number = 1; interface I { x: string }"),
        (Lang::Bash, "echo \"hi\" | grep h"),
        (Lang::Html, "<div class=\"a\">x</div>"),
        (Lang::Css, "a { color: red; }"),
    ];
    let mut h = Highlight::new();
    for (l, src) in samples {
        assert!(!h.highlight_range(l, src, 0, 10).unwrap().is_empty(), "{l:?}");
    }
    assert_eq!(Lang::from_extension(".TSX"), Some(Lang::TypeScript));
    assert_eq!(Lang::from_extension("xyz"), None);
}

#[test]
fn syntax_issues_flag_errors_and_missing_tokens() {
    assert!(syntax_issues(Lang::Rust, "fn main() { let x = 1; }", 10).is_empty());
    let bad = syntax_issues(Lang::Json, "{\"a\": 1,, }", 10);
    assert!(!bad.is_empty());
    assert_eq!(bad[0].line, 0);
    let missing = syntax_issues(Lang::Python, "def f(:\n  pass\n", 10);
    assert!(!missing.is_empty());
    assert!(syntax_issues(Lang::Rust, "fn ((( {{{ ", 1).len() <= 1);
}

// ---- diagnostics parsers on fixtures ----
const CARGO: &str = r#"{"reason":"compiler-artifact","package_id":"x"}
{"reason":"compiler-message","message":{"level":"error","code":{"code":"E0425"},"message":"cannot find value `y`","spans":[{"file_name":"src/main.rs","line_start":3,"line_end":3,"column_start":5,"column_end":6,"is_primary":true}]}}
{"reason":"compiler-message","message":{"level":"warning","code":null,"message":"unused variable","spans":[{"file_name":"src/other.rs","line_start":1,"line_end":1,"column_start":1,"column_end":2,"is_primary":true}]}}
{"reason":"build-finished","success":false}"#;

#[test]
fn parse_cargo_ruff_eslint_dart_tsc() {
    let c = parse_cargo_json(CARGO).unwrap();
    assert_eq!(c.len(), 2);
    assert_eq!((c[0].line, c[0].col, c[0].severity, c[0].code.as_deref()), (3, 5, Severity::Error, Some("E0425")));
    assert_eq!(c[1].severity, Severity::Warning);
    assert!(parse_cargo_json("not json at all").is_err());

    let r = parse_ruff_json(r#"[{"code":"F401","message":"unused import","filename":"a.py","location":{"row":1,"column":8},"end_location":{"row":1,"column":10}}]"#).unwrap();
    assert_eq!((r[0].line, r[0].col, r[0].end_col, r[0].severity), (1, 8, 10, Severity::Warning));
    assert!(parse_ruff_json("{}").is_err());

    let e = parse_eslint_json(r#"[{"filePath":"/p/a.js","messages":[{"ruleId":"no-undef","severity":2,"message":"x is not defined","line":2,"column":3,"endLine":2,"endColumn":4},{"ruleId":null,"fatal":true,"severity":2,"message":"Parsing error","line":9,"column":1}]}]"#).unwrap();
    assert_eq!(e.len(), 2);
    assert_eq!((e[0].end_col, e[0].severity, e[0].code.as_deref()), (4, Severity::Error, Some("no-undef")));
    assert_eq!(e[1].code, None);

    let d = parse_dart_json("Analyzing a.dart...\n{\"version\":1,\"diagnostics\":[{\"code\":\"undefined_identifier\",\"severity\":\"ERROR\",\"type\":\"COMPILE_TIME_ERROR\",\"location\":{\"file\":\"/p/a.dart\",\"range\":{\"start\":{\"offset\":1,\"line\":4,\"column\":7},\"end\":{\"offset\":3,\"line\":4,\"column\":9}}},\"problemMessage\":\"Undefined name 'x'.\"}]}").unwrap();
    assert_eq!((d[0].line, d[0].col, d[0].end_col, d[0].severity), (4, 7, 9, Severity::Error));
    assert!(parse_dart_json("no json").is_err());

    let t = parse_tsc_text("src/a.ts(10,5): error TS2322: Type 'string' is not assignable to type 'number'.\nsrc/b.ts(1,1): warning TS6133: unused\nrandom line\n").unwrap();
    assert_eq!(t.len(), 2);
    assert_eq!((t[0].line, t[0].col, t[0].code.as_deref(), t[0].severity), (10, 5, Some("TS2322"), Severity::Error));
    assert!(t[0].message.starts_with("Type 'string'"));
}

fn fake(name: &str, script: &str, fmt: OutputFormat, ext: &str, project_wide: bool, timeout_ms: u64) -> Checker {
    Checker { name: name.into(), program: "sh".into(), args: vec!["-c".into(), script.into()], format: fmt, extensions: vec![ext.into()], timeout: Duration::from_millis(timeout_ms), project_wide }
}

#[test]
fn runner_runs_checker_ignores_exit_code_and_filters_project_wide_output() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("src")).unwrap();
    std::fs::write(d.path().join("src/main.rs"), "fn main(){}").unwrap();
    std::fs::write(d.path().join("src/other.rs"), "").unwrap();
    let c = fake("cargo", &format!("cat <<'X'\n{CARGO}\nX\nexit 101"), OutputFormat::CargoJson, "rs", true, 5000);
    let r = diagnostics_for_save(&d.path().join("src/main.rs"), "fn main(){}", d.path(), &[c]);
    assert!(!r.fallback_used);
    assert_eq!(r.runs[0].status, RunStatus::Ok);
    assert_eq!(r.diagnostics.len(), 1);
    assert_eq!(r.diagnostics[0].file, "src/main.rs");
}

#[test]
fn runner_falls_back_to_syntax_errors_when_checker_missing_bad_or_slow() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("a.py");
    let bad_src = "def f(:\n  pass\n";
    let missing = Checker { program: "definitely-not-installed-xyz".into(), ..fake("ruff", "", OutputFormat::RuffJson, "py", false, 1000) };
    let r = diagnostics_for_save(&f, bad_src, d.path(), &[missing]);
    assert!(r.fallback_used);
    assert!(matches!(r.runs[0].status, RunStatus::Unavailable(_)));
    assert!(r.diagnostics.iter().all(|x| x.source == "syntax" && x.severity == Severity::Error && x.line >= 1));

    let garbage = fake("ruff", "echo 'oops: traceback'", OutputFormat::RuffJson, "py", false, 3000);
    let r = diagnostics_for_save(&f, bad_src, d.path(), &[garbage]);
    assert!(r.fallback_used && matches!(r.runs[0].status, RunStatus::BadOutput(_)));

    let slow = fake("ruff", "sleep 5", OutputFormat::RuffJson, "py", false, 150);
    let t = std::time::Instant::now();
    let r = diagnostics_for_save(&f, bad_src, d.path(), &[slow]);
    assert!(t.elapsed() < Duration::from_secs(3));
    assert!(r.fallback_used && r.runs[0].status == RunStatus::TimedOut);
}

#[test]
fn runner_no_fallback_when_checker_ok_with_zero_findings_or_unknown_language() {
    let d = tempfile::tempdir().unwrap();
    let ok = fake("ruff", "echo '[]'", OutputFormat::RuffJson, "py", false, 3000);
    let r = diagnostics_for_save(&d.path().join("a.py"), "def f(:\n", d.path(), &[ok]);
    assert!(!r.fallback_used && r.diagnostics.is_empty());
    // unknown extension: nothing runs, no grammar, empty result
    let r = diagnostics_for_save(Path::new("x.xyz"), "garbage((", d.path(), &[]);
    assert!(r.diagnostics.is_empty() && r.runs.is_empty() && !r.fallback_used);
    // checkers for other extensions are not run
    let other = fake("ruff", "echo '[]'", OutputFormat::RuffJson, "py", false, 3000);
    let r = diagnostics_for_save(&d.path().join("a.rs"), "fn main(){}", d.path(), &[other]);
    assert!(r.runs.is_empty());
}
