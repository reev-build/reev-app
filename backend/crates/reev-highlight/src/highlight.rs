use std::collections::HashMap;
use tree_sitter::{Language, Node, Parser};
use tree_sitter_highlight::{HighlightConfiguration, HighlightEvent, Highlighter};

/// Capture names we map to. The index in this list is `Span::class`; the app maps classes to theme colours.
pub const CLASSES: &[&str] = &[
    "attribute", "comment", "constant", "constant.builtin", "constructor", "embedded", "escape", "function", "function.builtin",
    "function.macro", "function.method", "keyword", "label", "number", "operator", "property", "punctuation", "punctuation.bracket",
    "punctuation.delimiter", "string", "string.special", "tag", "type", "type.builtin", "variable", "variable.builtin", "variable.parameter",
    // appended (indices above stay stable): markdown / yaml / toml / dart
    "boolean", "text.title", "text.literal", "text.reference", "text.uri",
];

/// One highlighted run inside a single line. Columns are UTF-16 code units (Dart string indices), end exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub line: u32,
    pub start: u32,
    pub end: u32,
    pub class: u8,
}

#[derive(Debug, thiserror::Error)]
pub enum HighlightError {
    #[error("unsupported language: {0}")]
    Unsupported(String),
    #[error("highlight failed: {0}")]
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lang {
    Rust,
    Json,
    Python,
    JavaScript,
    TypeScript,
    Bash,
    Html,
    Css,
    Dart,
    Markdown,
    Yaml,
    Toml,
    Kotlin,
}

impl Lang {
    pub const ALL: &'static [Lang] = &[Lang::Rust, Lang::Json, Lang::Python, Lang::JavaScript, Lang::TypeScript, Lang::Bash, Lang::Html, Lang::Css, Lang::Dart, Lang::Markdown, Lang::Yaml, Lang::Toml, Lang::Kotlin];
    pub fn from_extension(ext: &str) -> Option<Lang> {
        Some(match ext.trim_start_matches('.').to_ascii_lowercase().as_str() {
            "rs" => Lang::Rust,
            "json" | "jsonc" => Lang::Json,
            "py" => Lang::Python,
            "js" | "mjs" | "cjs" | "jsx" => Lang::JavaScript,
            "ts" | "tsx" | "mts" | "cts" => Lang::TypeScript,
            "sh" | "bash" | "zsh" => Lang::Bash,
            "html" | "htm" => Lang::Html,
            "css" => Lang::Css,
            "dart" => Lang::Dart,
            "md" | "markdown" => Lang::Markdown,
            "yaml" | "yml" => Lang::Yaml,
            "toml" => Lang::Toml,
            "kt" | "kts" => Lang::Kotlin,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            Lang::Rust => "rust",
            Lang::Json => "json",
            Lang::Python => "python",
            Lang::JavaScript => "javascript",
            Lang::TypeScript => "typescript",
            Lang::Bash => "bash",
            Lang::Html => "html",
            Lang::Css => "css",
            Lang::Dart => "dart",
            Lang::Markdown => "markdown",
            Lang::Yaml => "yaml",
            Lang::Toml => "toml",
            Lang::Kotlin => "kotlin",
        }
    }
    pub fn language(self) -> Language {
        match self {
            Lang::Rust => tree_sitter_rust::LANGUAGE.into(),
            Lang::Json => tree_sitter_json::LANGUAGE.into(),
            Lang::Python => tree_sitter_python::LANGUAGE.into(),
            Lang::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
            Lang::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Lang::Bash => tree_sitter_bash::LANGUAGE.into(),
            Lang::Html => tree_sitter_html::LANGUAGE.into(),
            Lang::Css => tree_sitter_css::LANGUAGE.into(),
            Lang::Dart => tree_sitter_dart::LANGUAGE.into(),
            Lang::Markdown => tree_sitter_md::LANGUAGE.into(),
            Lang::Yaml => tree_sitter_yaml::LANGUAGE.into(),
            Lang::Toml => tree_sitter_toml_ng::LANGUAGE.into(),
            Lang::Kotlin => tree_sitter_kotlin_ng::LANGUAGE.into(),
        }
    }
    fn queries(self) -> (String, &'static str, &'static str) {
        match self {
            Lang::Rust => (tree_sitter_rust::HIGHLIGHTS_QUERY.into(), tree_sitter_rust::INJECTIONS_QUERY, ""),
            Lang::Json => (tree_sitter_json::HIGHLIGHTS_QUERY.into(), "", ""),
            Lang::Python => (tree_sitter_python::HIGHLIGHTS_QUERY.into(), "", ""),
            Lang::JavaScript => (tree_sitter_javascript::HIGHLIGHT_QUERY.into(), "", tree_sitter_javascript::LOCALS_QUERY),
            // typescript's query extends the javascript one
            Lang::TypeScript => (format!("{}\n{}", tree_sitter_javascript::HIGHLIGHT_QUERY, tree_sitter_typescript::HIGHLIGHTS_QUERY), "", tree_sitter_typescript::LOCALS_QUERY),
            Lang::Bash => (tree_sitter_bash::HIGHLIGHT_QUERY.into(), "", ""),
            Lang::Html => (tree_sitter_html::HIGHLIGHTS_QUERY.into(), tree_sitter_html::INJECTIONS_QUERY, ""),
            Lang::Css => (tree_sitter_css::HIGHLIGHTS_QUERY.into(), "", ""),
            Lang::Dart => (tree_sitter_dart::HIGHLIGHTS_QUERY.into(), "", tree_sitter_dart::LOCALS_QUERY),
            // block grammar only: headings, fences, list markers. Inline emphasis needs the inline grammar via injection.
            Lang::Markdown => (tree_sitter_md::HIGHLIGHT_QUERY_BLOCK.into(), "", ""),
            Lang::Yaml => (tree_sitter_yaml::HIGHLIGHTS_QUERY.into(), "", ""),
            Lang::Toml => (tree_sitter_toml_ng::HIGHLIGHTS_QUERY.into(), "", ""),
            Lang::Kotlin => (KOTLIN_HIGHLIGHTS.into(), "", ""),
        }
    }
}

/// The kotlin-ng crate ships no queries; this minimal set (written for this project) covers comments, strings,
/// numbers, annotations and keywords.
const KOTLIN_HIGHLIGHTS: &str = r#"
[(line_comment) (block_comment)] @comment
[(string_literal) (multiline_string_literal) (character_literal)] @string
[(number_literal) (float_literal)] @number
(annotation) @attribute
(type_alias) @type
["abstract" "actual" "as" "by" "catch" "class" "companion" "const" "constructor" "crossinline" "data" "do" "else" "enum" "expect"
 "external" "final" "finally" "for" "fun" "if" "import" "in" "infix" "init" "inline" "inner" "interface" "internal" "is"
 "lateinit" "noinline" "object" "open" "operator" "out" "override" "package" "private" "protected" "public" "return" "sealed"
 "super" "suspend" "tailrec" "this" "throw" "try" "typealias" "val" "var" "vararg" "when" "while"] @keyword
"#;

pub struct Highlight {
    hl: Highlighter,
    configs: HashMap<Lang, HighlightConfiguration>,
}

impl Default for Highlight {
    fn default() -> Self {
        Self::new()
    }
}

impl Highlight {
    pub fn new() -> Self {
        Self { hl: Highlighter::new(), configs: HashMap::new() }
    }

    fn config(&mut self, lang: Lang) -> Result<&HighlightConfiguration, HighlightError> {
        if let std::collections::hash_map::Entry::Vacant(e) = self.configs.entry(lang) {
            let (h, i, l) = lang.queries();
            let mut c = HighlightConfiguration::new(lang.language(), lang.name(), &h, i, l).map_err(|e| HighlightError::Failed(e.to_string()))?;
            c.configure(CLASSES);
            e.insert(c);
        }
        Ok(&self.configs[&lang])
    }

    /// Spans for lines `[first_line, last_line]` (0-based, inclusive). The whole source is parsed (tree-sitter needs
    /// context) but only spans inside the window are returned; multi-line tokens are split per line. Innermost
    /// capture wins; adjacent runs of one class are merged. Unhighlighted text produces no span.
    pub fn highlight_range(&mut self, lang: Lang, source: &str, first_line: u32, last_line: u32) -> Result<Vec<Span>, HighlightError> {
        let bytes = source.as_bytes();
        let mut line_starts = vec![0usize];
        for (i, b) in bytes.iter().enumerate() {
            if *b == b'\n' {
                line_starts.push(i + 1);
            }
        }
        let line_of = |off: usize| match line_starts.binary_search(&off) {
            Ok(i) => i,
            Err(i) => i - 1,
        };
        let utf16 = |line: usize, byte_off: usize| -> u32 {
            let s = line_starts[line];
            source[s..byte_off].encode_utf16().count() as u32
        };
        // borrow dance: compute config then run a fresh Highlighter-borrowing iterator
        self.config(lang)?;
        let cfg = &self.configs[&lang];
        let events = self.hl.highlight(cfg, bytes, None, |_| None).map_err(|e| HighlightError::Failed(e.to_string()))?;
        let mut stack: Vec<usize> = vec![];
        let mut out: Vec<Span> = vec![];
        for ev in events {
            match ev.map_err(|e| HighlightError::Failed(e.to_string()))? {
                HighlightEvent::HighlightStart(h) => stack.push(h.0),
                HighlightEvent::HighlightEnd => {
                    stack.pop();
                }
                HighlightEvent::Source { start, end } => {
                    let Some(&class) = stack.last() else { continue };
                    let mut pos = start;
                    while pos < end {
                        let line = line_of(pos);
                        let line_end = line_starts.get(line + 1).copied().unwrap_or(bytes.len());
                        let seg_end = end.min(line_end);
                        // exclude the trailing newline from the span
                        let text_end = if seg_end > pos && bytes[seg_end - 1] == b'\n' { seg_end - 1 } else { seg_end };
                        if text_end > pos && (line as u32) >= first_line && (line as u32) <= last_line {
                            let (s, e) = (utf16(line, pos), utf16(line, text_end));
                            match out.last_mut() {
                                Some(l) if l.line == line as u32 && l.end == s && l.class == class as u8 => l.end = e,
                                _ => out.push(Span { line: line as u32, start: s, end: e, class: class as u8 }),
                            }
                        }
                        pos = seg_end;
                    }
                }
            }
        }
        Ok(out)
    }
}

/// A syntax problem found by the parser (no external tool needed). Lines/columns are 0-based, UTF-16 columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxIssue {
    pub line: u32,
    pub col: u32,
    pub end_line: u32,
    pub end_col: u32,
    pub message: String,
}

/// ERROR and MISSING nodes, outermost ERROR only (no cascades), capped at `max`.
pub fn syntax_issues(lang: Lang, source: &str, max: usize) -> Vec<SyntaxIssue> {
    let mut parser = Parser::new();
    if parser.set_language(&lang.language()).is_err() {
        return vec![];
    }
    let Some(tree) = parser.parse(source, None) else { return vec![] };
    let lines: Vec<&str> = source.split('\n').collect();
    let col16 = |row: usize, byte_col: usize| -> u32 {
        let l = lines.get(row).copied().unwrap_or("");
        let b = byte_col.min(l.len());
        l.get(..b).map(|s| s.encode_utf16().count()).unwrap_or(b) as u32
    };
    let mut out = vec![];
    fn walk(n: Node, out: &mut Vec<SyntaxIssue>, max: usize, col16: &dyn Fn(usize, usize) -> u32) {
        if out.len() >= max || !n.has_error() {
            return;
        }
        let (s, e) = (n.start_position(), n.end_position());
        if n.is_missing() || n.is_error() {
            let message = if n.is_missing() { format!("missing {}", n.kind()) } else { "syntax error".to_string() };
            out.push(SyntaxIssue { line: s.row as u32, col: col16(s.row, s.column), end_line: e.row as u32, end_col: col16(e.row, e.column), message });
            if n.is_error() {
                return;
            }
        }
        let mut c = n.walk();
        for ch in n.children(&mut c) {
            walk(ch, out, max, col16);
        }
    }
    walk(tree.root_node(), &mut out, max, &col16);
    out
}
