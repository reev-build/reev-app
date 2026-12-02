//! Repo-map style symbol index: definitions per file from tree-sitter tags queries, for @symbol mentions and a
//! compact outline the agent can read. Pure in-memory; the caller decides which files to index and when.
use crate::highlight::Lang;
use std::collections::BTreeMap;
use streaming_iterator::StreamingIterator;
use tree_sitter::{Parser, Query, QueryCursor};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub name: String,
    /// class, function, method, module, interface, type, macro, constant, ...
    pub kind: String,
    /// 0-based line of the name; `end_line` is the end of the whole definition.
    pub line: u32,
    pub end_line: u32,
    /// UTF-16 column of the name.
    pub col: u32,
    /// First line of the definition, trimmed to 120 chars (what a repo map prints).
    pub signature: String,
}

const KOTLIN_TAGS: &str = r#"
(class_declaration name: (identifier) @name) @definition.class
(object_declaration name: (identifier) @name) @definition.class
(function_declaration name: (identifier) @name) @definition.function
"#;

const TOML_TAGS: &str = r#"
(table (bare_key) @name) @definition.module
(table_array_element (bare_key) @name) @definition.module
"#;

const MD_TAGS: &str = r#"
(atx_heading (inline) @name) @definition.heading
(setext_heading (paragraph (inline) @name)) @definition.heading
"#;

fn tags_query(lang: Lang) -> Option<String> {
    Some(match lang {
        Lang::Rust => tree_sitter_rust::TAGS_QUERY.into(),
        Lang::Python => tree_sitter_python::TAGS_QUERY.into(),
        Lang::JavaScript => tree_sitter_javascript::TAGS_QUERY.into(),
        Lang::TypeScript => format!("{}\n{}", tree_sitter_javascript::TAGS_QUERY, tree_sitter_typescript::TAGS_QUERY),
        Lang::Dart => tree_sitter_dart::TAGS_QUERY.into(),
        Lang::Kotlin => KOTLIN_TAGS.into(),
        Lang::Toml => TOML_TAGS.into(),
        Lang::Markdown => MD_TAGS.into(),
        _ => return None,
    })
}

/// Definitions in `source`, in source order. Languages without a tags query return an empty list.
pub fn definitions(lang: Lang, source: &str) -> Vec<Symbol> {
    let Some(q) = tags_query(lang) else { return vec![] };
    let language = lang.language();
    let Ok(query) = Query::new(&language, &q) else { return vec![] };
    let mut parser = Parser::new();
    if parser.set_language(&language).is_err() {
        return vec![];
    }
    let Some(tree) = parser.parse(source, None) else { return vec![] };
    let names = query.capture_names();
    let lines: Vec<&str> = source.split('\n').collect();
    let mut cursor = QueryCursor::new();
    let mut matches = cursor.matches(&query, tree.root_node(), source.as_bytes());
    let mut out: Vec<Symbol> = vec![];
    while let Some(m) = matches.next() {
        let mut name = None;
        let mut def = None;
        for c in m.captures {
            let n = names[c.index as usize];
            if n == "name" {
                name = Some(c.node);
            } else if let Some(k) = n.strip_prefix("definition.") {
                def = Some((k, c.node));
            }
        }
        let (Some(name), Some((kind, def))) = (name, def) else { continue };
        let Ok(text) = name.utf8_text(source.as_bytes()) else { continue };
        let row = name.start_position().row;
        let line_text = lines.get(row).copied().unwrap_or("");
        let col = line_text.get(..name.start_position().column.min(line_text.len())).map(|s| s.encode_utf16().count()).unwrap_or(0) as u32;
        let sig_row = def.start_position().row;
        let sig: String = lines.get(sig_row).copied().unwrap_or("").trim().chars().take(120).collect();
        out.push(Symbol { name: text.trim().to_string(), kind: kind.to_string(), line: row as u32, end_line: def.end_position().row as u32, col, signature: sig });
    }
    out.sort_by_key(|s| (s.line, s.col));
    out.dedup_by(|a, b| a.line == b.line && a.name == b.name && a.kind == b.kind);
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolHit {
    pub file: String,
    pub symbol: Symbol,
    pub score: u32,
}

/// Per-file definitions with @symbol lookup and a budgeted outline.
#[derive(Default)]
pub struct SymbolIndex {
    files: BTreeMap<String, Vec<Symbol>>,
}

impl SymbolIndex {
    pub fn new() -> Self {
        Self::default()
    }
    /// (Re)index one file; returns the number of definitions. Unknown extensions index as empty.
    pub fn index_file(&mut self, path: &str, source: &str) -> usize {
        let ext = path.rsplit('.').next().unwrap_or("");
        let syms = Lang::from_extension(ext).map(|l| definitions(l, source)).unwrap_or_default();
        let n = syms.len();
        if n == 0 {
            self.files.remove(path);
        } else {
            self.files.insert(path.to_string(), syms);
        }
        n
    }
    pub fn remove_file(&mut self, path: &str) -> bool {
        self.files.remove(path).is_some()
    }
    pub fn file_symbols(&self, path: &str) -> &[Symbol] {
        self.files.get(path).map(|v| v.as_slice()).unwrap_or(&[])
    }
    pub fn file_count(&self) -> usize {
        self.files.len()
    }
    pub fn symbol_count(&self) -> usize {
        self.files.values().map(|v| v.len()).sum()
    }

    /// Rank symbols for an `@symbol` mention. Exact name > case-insensitive exact > prefix > substring >
    /// in-order subsequence (fuzzy). Ties: shorter name, then path, then line. At most `limit` hits.
    pub fn search(&self, query: &str, limit: usize) -> Vec<SymbolHit> {
        let q = query.trim().trim_start_matches('@').to_lowercase();
        if q.is_empty() {
            return vec![];
        }
        let mut hits = vec![];
        for (file, syms) in &self.files {
            for s in syms {
                let n = s.name.to_lowercase();
                let score = if s.name == query.trim().trim_start_matches('@') {
                    100
                } else if n == q {
                    90
                } else if n.starts_with(&q) {
                    75
                } else if n.contains(&q) {
                    50
                } else if is_subsequence(&q, &n) {
                    25
                } else {
                    continue;
                };
                hits.push(SymbolHit { file: file.clone(), symbol: s.clone(), score });
            }
        }
        hits.sort_by(|a, b| b.score.cmp(&a.score).then(a.symbol.name.len().cmp(&b.symbol.name.len())).then(a.file.cmp(&b.file)).then(a.symbol.line.cmp(&b.symbol.line)));
        hits.truncate(limit);
        hits
    }

    /// Compact outline: `path:` then indented `kind name (line)` rows. Stops before exceeding `max_chars`
    /// and says how many files were left out, so the agent never sees a silently cut map.
    pub fn outline(&self, max_chars: usize) -> String {
        let mut out = String::new();
        let total = self.files.len();
        let mut shown = 0;
        for (file, syms) in &self.files {
            let mut block = format!("{file}:\n");
            for s in syms {
                block.push_str(&format!("  {} {} (L{})\n", s.kind, s.name, s.line + 1));
            }
            if out.len() + block.len() > max_chars {
                break;
            }
            out.push_str(&block);
            shown += 1;
        }
        if shown < total {
            out.push_str(&format!("... {} more files omitted\n", total - shown));
        }
        out
    }
}

fn is_subsequence(needle: &str, hay: &str) -> bool {
    let mut it = hay.chars();
    needle.chars().all(|c| it.any(|h| h == c))
}
