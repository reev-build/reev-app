//! `RepoMap`: token-capped outline of a repository (files + top-level symbol signatures), ranked so the most
//! relevant and most-referenced files fit the budget. Meant as the cheap "scout" step before reading files.
//! Pure std + regex (no tree-sitter, Android safe). Output is deterministic (cache-stable): ranking picks
//! which files fit, display is in path order.
use crate::{num_arg, search_tools::walker, Tool, ToolCtx, ToolKind, ToolOutput, ToolResult, ToolError};
use regex::Regex;
use reev_context::est_tokens;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub fn tools() -> Vec<Arc<dyn Tool>> {
    vec![Arc::new(RepoMap)]
}

const MAX_FILES: usize = 4000;
const MAX_FILE_BYTES: u64 = 300 * 1024;
const MAX_SYMS_PER_FILE: usize = 40;
const SIG_CLIP: usize = 110;

struct Lang {
    exts: &'static [&'static str],
    re: Vec<Regex>,
}

fn langs() -> &'static Vec<Lang> {
    static L: OnceLock<Vec<Lang>> = OnceLock::new();
    L.get_or_init(|| {
        let mk = |exts: &'static [&'static str], pats: &[&str]| Lang { exts, re: pats.iter().map(|p| Regex::new(p).unwrap()).collect() };
        vec![
            mk(&["rs"], &[r"^\s{0,4}(?:pub(?:\([a-z:]+\))?\s+)?(?:async\s+)?(?:unsafe\s+)?(?:fn|struct|enum|trait|type|mod|const|static|union)\s+[A-Za-z_]\w*", r"^impl\b.*"]),
            mk(&["py", "pyi"], &[r"^(?:async\s+)?def\s+\w+", r"^class\s+\w+", r"^    (?:async\s+)?def\s+\w+"]),
            mk(&["ts", "tsx", "js", "jsx", "mjs", "cjs"], &[r"^\s{0,2}(?:export\s+)?(?:default\s+)?(?:async\s+)?(?:function\*?|class|interface|type|enum)\s+\w+", r"^\s{0,2}export\s+(?:const|let|var)\s+\w+"]),
            mk(&["go"], &[r"^func\s+(?:\([^)]*\)\s*)?\w+", r"^type\s+\w+"]),
            mk(&["java", "kt", "kts", "scala"], &[r"^\s{0,4}(?:public|private|protected|internal|abstract|final|open|data|sealed|static|\s)*(?:class|interface|enum|object|record|fun|trait)\s+\w+", r"^\s{4}(?:public|protected)\s+[\w<>\[\], ?]+\s+\w+\s*\("]),
            mk(&["c", "h", "cpp", "cc", "cxx", "hpp", "hh"], &[r"^(?:class|struct|enum|namespace)\s+\w+", r"^[A-Za-z_][\w:<>\*&\s]+\s+\**\w+\s*\([^;]*\)\s*(?:const\s*)?\{?\s*$"]),
            mk(&["dart"], &[r"^(?:abstract\s+|sealed\s+|base\s+|final\s+)*(?:class|mixin|enum|extension|typedef)\s+\w+", r"^[A-Za-z_][\w<>?, ]*\s+\w+\s*\([^;]*\)\s*(?:async\s*)?(?:\{|=>)"]),
            mk(&["swift"], &[r"^\s{0,4}(?:public|private|internal|open|final|\s)*(?:class|struct|enum|protocol|extension|func)\s+\w+"]),
            mk(&["rb"], &[r"^\s{0,2}(?:def|class|module)\s+\w+"]),
        ]
    })
}

fn lang_for(path: &Path) -> Option<&'static Lang> {
    let ext = path.extension()?.to_str()?;
    langs().iter().find(|l| l.exts.contains(&ext))
}

/// Name defined on a signature line: the identifier after the keyword (or before `(` for typed functions).
fn sym_name(line: &str) -> Option<String> {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| Regex::new(r"(?:fn|struct|enum|trait|type|mod|const|static|union|def|class|interface|func|fun|object|record|module|protocol|extension|mixin|namespace|function)\s+([A-Za-z_]\w*)").unwrap());
    if let Some(c) = r.captures(line) {
        return Some(c[1].to_string());
    }
    static R2: OnceLock<Regex> = OnceLock::new();
    let r2 = R2.get_or_init(|| Regex::new(r"([A-Za-z_]\w*)\s*\(").unwrap());
    r2.captures(line).map(|c| c[1].to_string())
}

fn clip(s: &str, n: usize) -> String {
    let t = s.trim_end().trim_end_matches('{').trim_end();
    if t.chars().count() <= n {
        t.to_string()
    } else {
        let c: String = t.chars().take(n).collect();
        format!("{c}…")
    }
}

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub path: String,
    /// (name, signature line)
    pub syms: Vec<(String, String)>,
    pub score: f64,
}

fn idents(text: &str) -> HashSet<&str> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| w.len() >= 3 && !w.chars().next().unwrap().is_ascii_digit()).collect()
}

/// Scan `root` and rank files. `focus` terms boost matching paths and symbol names.
pub fn build_entries(root: &Path, focus: &[String]) -> Vec<FileEntry> {
    let mut files: Vec<(PathBuf, String)> = vec![];
    for e in walker(root).build().flatten() {
        if files.len() >= MAX_FILES {
            break;
        }
        let p = e.path();
        if !e.file_type().is_some_and(|t| t.is_file()) || lang_for(p).is_none() {
            continue;
        }
        if e.metadata().map_or(true, |m| m.len() > MAX_FILE_BYTES) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(p) else { continue };
        let rel = p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/");
        files.push((p.to_path_buf(), format!("{rel}\0{text}")));
    }
    // per-file identifier sets for reference counting
    let mut parsed: Vec<(String, String)> = files.iter().map(|(_, s)| { let (a, b) = s.split_once('\0').unwrap(); (a.to_string(), b.to_string()) }).collect();
    parsed.sort_by(|a, b| a.0.cmp(&b.0));
    let mut ref_files: HashMap<&str, usize> = HashMap::new();
    let id_sets: Vec<HashSet<&str>> = parsed.iter().map(|(_, t)| idents(t)).collect();
    for s in &id_sets {
        for w in s {
            *ref_files.entry(w).or_default() += 1;
        }
    }
    let focus_l: Vec<String> = focus.iter().map(|f| f.to_lowercase()).filter(|f| !f.is_empty()).collect();
    let mut out = vec![];
    for (i, (rel, text)) in parsed.iter().enumerate() {
        let lang = lang_for(Path::new(rel)).unwrap();
        let mut syms: Vec<(String, String)> = vec![];
        let mut seen = HashSet::new();
        for line in text.lines() {
            if line.len() > 400 || syms.len() >= MAX_SYMS_PER_FILE {
                continue;
            }
            if lang.re.iter().any(|r| r.is_match(line)) {
                let name = sym_name(line).unwrap_or_default();
                let sig = clip(line.trim(), SIG_CLIP);
                if seen.insert(sig.clone()) {
                    syms.push((name, sig));
                }
            }
        }
        if syms.is_empty() {
            continue;
        }
        // in-degree: number of OTHER files that mention a symbol defined here
        let mut score = 0.0f64;
        for (n, _) in &syms {
            if n.len() >= 3 {
                let c = ref_files.get(n.as_str()).copied().unwrap_or(1).saturating_sub(1);
                score += (1.0 + c as f64).ln();
            }
        }
        score /= (1.0 + syms.len() as f64).sqrt();
        let pl = rel.to_lowercase();
        for f in &focus_l {
            if pl.contains(f) {
                score += 20.0;
            }
            if syms.iter().any(|(n, _)| n.to_lowercase().contains(f)) {
                score += 12.0;
            }
            if id_sets[i].iter().any(|w| w.to_lowercase() == *f) {
                score += 2.0;
            }
        }
        // shallow paths and entry points are usually more useful
        score += 1.0 / (1.0 + rel.matches('/').count() as f64);
        if matches!(rel.rsplit('/').next(), Some("lib.rs" | "main.rs" | "mod.rs" | "index.ts" | "main.dart" | "__init__.py" | "main.go")) {
            score += 1.5;
        }
        out.push(FileEntry { path: rel.clone(), syms, score });
    }
    out
}

/// `mod x;` / `pub mod x;` lines carry little information; list them last.
fn is_mod_decl(sig: &str) -> bool {
    let t = sig.trim_end();
    t.ends_with(';') && (t.starts_with("mod ") || t.starts_with("pub mod ") || t.starts_with("pub(crate) mod "))
}

fn is_public(sig: &str) -> bool {
    let t = sig.trim_start();
    t.starts_with("pub ") || t.starts_with("pub(") || t.starts_with("export ") || t.starts_with("class ") || t.starts_with("def ") || t.starts_with("func ") || t.starts_with("public ") || t.starts_with("abstract ")
}

/// Render within `max_tokens`: breadth first. Pass 1 gives each file (best score first) its path plus up to
/// `FIRST_PASS` public-first signatures; pass 2 spends leftover budget on more signatures of the best files.
/// Files are shown in path order so repeated calls are byte-identical.
pub fn render(entries: &[FileEntry], max_tokens: usize) -> (String, usize, usize) {
    const FIRST_PASS: usize = 4;
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by(|&a, &b| entries[b].score.partial_cmp(&entries[a].score).unwrap().then(entries[a].path.cmp(&entries[b].path)));
    // per-file signature priority: public first, then source order
    let prio: Vec<Vec<usize>> = entries
        .iter()
        .map(|e| {
            let mut v: Vec<usize> = (0..e.syms.len()).collect();
            v.sort_by_key(|&i| (is_mod_decl(&e.syms[i].1), !is_public(&e.syms[i].1), i));
            v
        })
        .collect();
    let mut taken: Vec<usize> = vec![0; entries.len()];
    let mut shown: Vec<bool> = vec![false; entries.len()];
    let mut used = 0usize;
    for &i in &order {
        let head = est_tokens(&entries[i].path) + 2;
        if used + head + 8 > max_tokens {
            continue;
        }
        let mut cost = head;
        let mut n = 0;
        for &k in prio[i].iter().take(FIRST_PASS) {
            let t = est_tokens(&entries[i].syms[k].1) + 1;
            if used + cost + t > max_tokens {
                break;
            }
            cost += t;
            n += 1;
        }
        if n > 0 {
            used += cost;
            taken[i] = n;
            shown[i] = true;
        }
    }
    for &i in order.iter().filter(|&&i| shown[i]) {
        while taken[i] < entries[i].syms.len() {
            let t = est_tokens(&entries[i].syms[prio[i][taken[i]]].1) + 1;
            if used + t > max_tokens {
                break;
            }
            used += t;
            taken[i] += 1;
        }
    }
    let mut by_path: Vec<usize> = (0..entries.len()).filter(|&i| shown[i]).collect();
    by_path.sort_by(|&a, &b| entries[a].path.cmp(&entries[b].path));
    let mut s = String::new();
    for &i in &by_path {
        let e = &entries[i];
        let mut idx: Vec<usize> = prio[i][..taken[i]].to_vec();
        idx.sort();
        s.push_str(&e.path);
        s.push_str(":\n");
        for k in idx {
            s.push_str("  ");
            s.push_str(&e.syms[k].1);
            s.push('\n');
        }
        if taken[i] < e.syms.len() {
            s.push_str(&format!("  … +{} more\n", e.syms.len() - taken[i]));
        }
    }
    let omitted = entries.len() - by_path.len();
    if omitted > 0 {
        s.push_str(&format!("… {omitted} more files not shown (raise max_tokens or pass focus)\n"));
    }
    (s, by_path.len(), omitted)
}

/// The output budget's bounds, in one place: the clamp and the schema text both read these, so the
/// number the model is told and the number the code enforces cannot drift apart.
pub const REPO_MAP_DEFAULT_TOKENS: usize = 1500;
pub const REPO_MAP_MIN_TOKENS: usize = 200;
pub const REPO_MAP_MAX_TOKENS: usize = 8000;

pub struct RepoMap;
impl Tool for RepoMap {
    fn name(&self) -> &str {
        "RepoMap"
    }
    fn description(&self) -> String {
        "Compact outline of the repository: files with their top-level symbol signatures (Rust, Python, TS/JS, Go, Java/Kotlin, C/C++, Dart, Swift, Ruby), ranked by how often other files reference them. Use it first to find where things live instead of reading many files. Optional `focus` terms boost matching paths/symbols. Respects .gitignore, capped by max_tokens (default {REPO_MAP_DEFAULT_TOKENS}, between {REPO_MAP_MIN_TOKENS} and {REPO_MAP_MAX_TOKENS}).".into()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{
            "path":{"type":"string","description":"Directory to map. Defaults to the current working directory."},
            "max_tokens":{"type":"number","description":format!("Output budget in tokens (default {REPO_MAP_DEFAULT_TOKENS}, min {REPO_MAP_MIN_TOKENS}, max {REPO_MAP_MAX_TOKENS}); a smaller request is raised to the minimum, because a map below it is not a map")},
            "focus":{"type":"array","items":{"type":"string"},"description":"Words to prioritise (feature or symbol names)"}
        },"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn permission_target(&self, input: &Value) -> Option<String> {
        input.get("path").and_then(Value::as_str).map(str::to_string)
    }
    fn paths(&self, ctx: &ToolCtx, input: &Value) -> Vec<PathBuf> {
        vec![root(ctx, input)]
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let (root, note) = root_reported(ctx, &input)?;
        let max = budget(&input);
        let focus: Vec<String> = input.get("focus").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
        if !root.exists() {
            return Ok(ToolOutput::err(format!(
                "no such directory: `{}`; RepoMap maps a directory that exists",
                root.display()
            )));
        }
        let entries = build_entries(&root, &focus);
        if entries.is_empty() {
            return Ok(ToolOutput::ok(format!("No source files with recognisable symbols found{note}")).with_meta(json!({"filesShown":0,"filesOmitted":0,"filesTotal":0})));
        }
        let (mut text, shown, omitted) = render(&entries, max);
        text.push_str(&note);
        Ok(ToolOutput::ok(text).with_meta(json!({"filesShown":shown,"filesOmitted":omitted,"filesTotal":entries.len()})))
    }
}

/// The budget the render runs under. A request below the floor is raised rather than honoured: the
/// map's own overhead is most of a tiny budget, and a caller who asked for 50 tokens got a map of
/// every file's path with no symbols in it, which reads as a broken tool rather than a small answer.
fn budget(input: &Value) -> usize {
    num_arg(input, "max_tokens")
        .unwrap_or(REPO_MAP_DEFAULT_TOKENS as i64)
        .clamp(REPO_MAP_MIN_TOKENS as i64, REPO_MAP_MAX_TOKENS as i64) as usize
}

/// The map root, refusing an absolute path the workspace remap would have moved and reporting a
/// moved relative one. `root` stays for the permission check, which only needs a path.
fn root_reported(ctx: &ToolCtx, input: &Value) -> Result<(PathBuf, String), ToolError> {
    match input.get("path").and_then(Value::as_str).filter(|s| !s.is_empty() && *s != "undefined" && *s != "null") {
        Some(p) => {
            let (root, note) = ctx.resolve_or_refuse(p).map_err(ToolError::InvalidInput)?;
            Ok((root, note.unwrap_or_default()))
        }
        None => Ok((root(ctx, input), String::new())),
    }
}

fn root(ctx: &ToolCtx, input: &Value) -> PathBuf {
    match input.get("path").and_then(Value::as_str).filter(|s| !s.is_empty() && *s != "undefined" && *s != "null") {
        Some(p) => ctx.resolve(p),
        None => ctx.cwd(),
    }
}

#[cfg(test)]
mod tests {
    /// The schema is the model's only statement of the budget, so the bounds the code enforces have
    /// to be the bounds it names. They were not: max_tokens was clamped to [200, 8000] while the
    /// property said "default 1500, max 8000", so a request for 100 came back with more than it asked
    /// for and nothing said why.
    #[test]
    fn the_schema_states_the_bounds_the_clamp_enforces() {
        let schema = crate::Tool::input_schema(&RepoMap);
        let text = schema["properties"]["max_tokens"]["description"].as_str().unwrap_or("");
        assert!(text.contains("min 200"), "the schema states the floor the clamp enforces: {text}");
        assert!(text.contains("max 8000"), "and the ceiling: {text}");
        assert!(text.contains("default 1500"), "and the default: {text}");

        // And the code enforces exactly those: an absent budget is the default, a smaller one is
        // raised to the floor the text names, a larger one is cut to the ceiling it names.
        assert_eq!(budget(&json!({})), 1500);
        assert_eq!(budget(&json!({"max_tokens": 100})), 200);
        assert_eq!(budget(&json!({"max_tokens": 1_000_000})), 8000);
    }

    #[test]
    fn a_missing_directory_is_a_failure_not_an_empty_map() {
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = crate::Registry::with_builtin();
        let missing = d.path().join("nope");
        let o = r.execute(&ctx, "RepoMap", json!({"path": missing.to_str().unwrap()}));
        assert!(o.is_error, "a missing directory is not an empty map: {}", o.text);
        assert!(o.text.contains("no such directory"), "{}", o.text);
        // an existing but symbol-free directory stays a success with an honest empty result
        let empty = d.path().join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        let o = r.execute(&ctx, "RepoMap", json!({"path": empty.to_str().unwrap()}));
        assert!(!o.is_error, "{}", o.text);
        assert!(o.text.contains("No source files"), "{}", o.text);
    }

    use super::*;
    use crate::{ctx_for_tests, Registry};
    use std::fs;

    fn repo() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let w = |p: &str, s: &str| {
            let f = d.path().join(p);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, s).unwrap();
        };
        w("src/lib.rs", "pub mod net;\npub struct Config {\n    pub a: u32,\n}\npub fn load_config() -> Config { todo!() }\nimpl Config {\n    pub fn new() -> Self { todo!() }\n}\n");
        w("src/net.rs", "use crate::Config;\npub async fn fetch_page(c: &Config) {}\nfn helper() {}\n");
        w("src/other.rs", "fn load_config_twice() { crate::load_config(); }\n");
        w("app/main.py", "class Server:\n    def run(self):\n        pass\n\ndef main():\n    pass\n");
        w("app/ui.dart", "class HomePage extends StatelessWidget {\n}\nWidget build(BuildContext c) {\n  return x;\n}\n");
        w("notes.md", "# nothing\n");
        w(".gitignore", "ignored.rs\n");
        w("ignored.rs", "pub fn hidden_fn() {}\n");
        d
    }

    #[test]
    fn repomap_root_outside_workspace_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let files = d.path().join("files");
        let ws = files.join("workspace");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::create_dir_all(files.join("agent")).unwrap();
        std::fs::write(files.join("agent").join("h.json"), "{}").unwrap();
        let ctx = ctx_for_tests(&files);
        ctx.set_root_remap(files.clone(), ws.clone());
        let r = Registry::with_builtin();
        let live = files.join("agent").join("h.json");
        let o = r.execute(&ctx, "RepoMap", json!({"path": live.to_str().unwrap()}));
        assert!(o.is_error, "{}", o.text);
        assert!(o.text.contains("outside the workspace"), "{}", o.text);
    }

    #[test]
    fn maps_symbols_and_respects_gitignore() {
        let d = repo();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let o = r.execute(&ctx, "RepoMap", json!({}));
        assert!(!o.is_error, "{}", o.text);
        for want in ["src/lib.rs:", "pub struct Config", "pub fn load_config", "pub async fn fetch_page", "class Server", "def main", "class HomePage"] {
            assert!(o.text.contains(want), "missing {want}:\n{}", o.text);
        }
        assert!(!o.text.contains("hidden_fn") && !o.text.contains("notes.md"), "{}", o.text);
    }

    #[test]
    fn deterministic_and_path_ordered() {
        let d = repo();
        let ctx = ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let a = r.execute(&ctx, "RepoMap", json!({}));
        let b = r.execute(&ctx, "RepoMap", json!({}));
        assert_eq!(a.text, b.text);
        let heads: Vec<&str> = a.text.lines().filter(|l| l.ends_with(':') && !l.starts_with(' ')).collect();
        let mut s = heads.clone();
        s.sort();
        assert_eq!(heads, s);
    }

    #[test]
    fn budget_is_respected_and_focus_wins() {
        let d = repo();
        let entries = build_entries(d.path(), &[]);
        let (small, shown, omitted) = render(&entries, 40);
        assert!(est_tokens(&small) < 80, "{}", small);
        assert!(omitted > 0 && shown >= 1);
        let f = build_entries(d.path(), &["fetch_page".into()]);
        let (txt, _, _) = render(&f, 30);
        assert!(txt.contains("src/net.rs"), "{txt}");
    }

    #[test]
    fn most_referenced_file_ranks_high() {
        let d = repo();
        let e = build_entries(d.path(), &[]);
        let lib = e.iter().find(|x| x.path == "src/lib.rs").unwrap().score;
        let ui = e.iter().find(|x| x.path == "app/ui.dart").unwrap().score;
        assert!(lib > ui, "{lib} {ui}");
    }

    #[test]
    fn empty_dir_is_not_an_error() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let o = Registry::with_builtin().execute(&ctx, "RepoMap", json!({}));
        assert!(!o.is_error && o.text.starts_with("No source files"));
    }
}
