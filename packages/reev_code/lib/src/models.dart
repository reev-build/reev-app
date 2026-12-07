import 'dart:async';

/// Token classes the hub's highlight service returns (tree-sitter capture
/// names collapse to these on the app side).
enum CodeTokenKind {
  plain,
  keyword,
  string,
  comment,
  number,
  type,
  function,
  variable,
  operator,
  punctuation,
}

/// A highlighted run inside one line: columns are UTF-16 offsets, end is
/// exclusive. Spans of one line never overlap and are sorted.
class CodeSpan {
  const CodeSpan(this.start, this.end, this.kind);
  final int start;
  final int end;
  final CodeTokenKind kind;
}

enum CodeSeverity { error, warning, info }

class CodeDiagnostic {
  const CodeDiagnostic({
    required this.line,
    required this.startCol,
    required this.endCol,
    required this.severity,
    required this.message,
  });

  /// 0-based line.
  final int line;
  final int startCol;
  final int endCol;
  final CodeSeverity severity;
  final String message;
}

/// Plug point for the hub's syntax highlight service (reev-highlight).
/// Returns one span list per requested line, [startLine, endLine) 0-based.
abstract interface class CodeHighlighter {
  Future<List<List<CodeSpan>>> spans(String path, int startLine, int endLine);
}

/// Plug point for the diagnostics runner (per save).
abstract interface class CodeDiagnostics {
  Future<List<CodeDiagnostic>> run(String path);
}

/// Windowed line access (readFileRange on the hub). `revision` is the file
/// revision the lines belong to, used for save-with-revision and the
/// "agent changed this file" banner.
abstract interface class CodeLineSource {
  int get lineCount;
  String get revision;
  Future<List<String>> read(int start, int end);
}

class InMemoryLineSource implements CodeLineSource {
  InMemoryLineSource(String text, {this.revision = '1'})
    : _lines = text.split('\n');
  final List<String> _lines;
  @override
  final String revision;
  @override
  int get lineCount => _lines.length;
  @override
  Future<List<String>> read(int start, int end) async => _lines.sublist(
    start.clamp(0, _lines.length),
    end.clamp(0, _lines.length),
  );
}

/// Dependency-free stand-in used by tests and as the fallback when the hub
/// service is offline: keywords, strings, line comments and numbers.
class KeywordHighlighter implements CodeHighlighter {
  /// [language] picks a keyword set for that language; an unknown language, or
  /// none at all, keeps [_defaultKeywords], which is what every caller did
  /// before this parameter existed. [keywords] still wins over both.
  KeywordHighlighter(this.lines, {Set<String>? keywords, String? language})
    : keywords = keywords ?? keywordsFor(language) ?? _defaultKeywords,
      language = language;
  final List<String> lines;
  final Set<String> keywords;

  /// The language this highlighter colours for, when the caller named one.
  final String? language;

  /// Keywords for [language] - a language name or a file extension - or null
  /// when this package has no set for it.
  ///
  /// These are keyword lists, not grammars: the reference's diff preview runs
  /// Shiki, which parses, and this colours reserved words, strings, numbers and
  /// comments. The visible difference is small and the fidelity gap is real.
  static Set<String>? keywordsFor(String? language) {
    if (language == null) return null;
    return _languageKeywords[language.toLowerCase().trim()];
  }

  /// The language of [path] from its extension, or null. The diff preview has
  /// only the file path to go on, the same input the reference's
  /// inferCodeLanguage receives.
  static String? languageForPath(String? path) {
    if (path == null) return null;
    final dot = path.lastIndexOf('.');
    if (dot < 0 || dot == path.length - 1) return null;
    final ext = path.substring(dot + 1).toLowerCase();
    return _extensions[ext];
  }

  static const _extensions = <String, String>{
    'dart': 'dart',
    'ts': 'typescript',
    'tsx': 'typescript',
    'mts': 'typescript',
    'cts': 'typescript',
    'js': 'javascript',
    'jsx': 'javascript',
    'mjs': 'javascript',
    'cjs': 'javascript',
    'py': 'python',
    'pyi': 'python',
    'rs': 'rust',
    'go': 'go',
    'json': 'json',
    'yaml': 'yaml',
    'yml': 'yaml',
    'sql': 'sql',
  };

  static const _languageKeywords = <String, Set<String>>{
    'dart': {
      'abstract', 'as', 'assert', 'async', 'await', 'base', 'break', 'case',
      'catch', 'class', 'const', 'continue', 'covariant', 'default', 'deferred',
      'do', 'dynamic', 'else', 'enum', 'export', 'extends', 'extension',
      'external', 'factory', 'false', 'final', 'finally', 'for', 'get', 'hide',
      'if', 'implements', 'import', 'in', 'interface', 'is', 'late', 'library',
      'mixin', 'new', 'null', 'on', 'operator', 'part', 'required', 'rethrow',
      'return', 'sealed', 'set', 'show', 'static', 'super', 'switch', 'sync',
      'this', 'throw', 'true', 'try', 'typedef', 'var', 'void', 'when', 'while',
      'with', 'yield',
    },
    'typescript': {
      'abstract', 'as', 'async', 'await', 'break', 'case', 'catch', 'class',
      'const', 'continue', 'declare', 'default', 'delete', 'do', 'else', 'enum',
      'export', 'extends', 'false', 'finally', 'for', 'from', 'function', 'get',
      'if', 'implements', 'import', 'in', 'instanceof', 'interface', 'keyof',
      'let', 'new', 'null', 'of', 'private', 'protected', 'public', 'readonly',
      'return', 'satisfies', 'set', 'static', 'super', 'switch', 'this',
      'throw', 'true', 'try', 'type', 'typeof', 'undefined', 'var', 'void',
      'while', 'yield',
    },
    'javascript': {
      'async', 'await', 'break', 'case', 'catch', 'class', 'const', 'continue',
      'debugger', 'default', 'delete', 'do', 'else', 'export', 'extends',
      'false', 'finally', 'for', 'from', 'function', 'get', 'if', 'import',
      'in', 'instanceof', 'let', 'new', 'null', 'of', 'return', 'set', 'static',
      'super', 'switch', 'this', 'throw', 'true', 'try', 'typeof', 'undefined',
      'var', 'void', 'while', 'yield',
    },
    'python': {
      'and', 'as', 'assert', 'async', 'await', 'break', 'class', 'continue',
      'def', 'del', 'elif', 'else', 'except', 'False', 'finally', 'for', 'from',
      'global', 'if', 'import', 'in', 'is', 'lambda', 'None', 'nonlocal', 'not',
      'or', 'pass', 'raise', 'return', 'True', 'try', 'while', 'with', 'yield',
    },
    'rust': {
      'as', 'async', 'await', 'break', 'const', 'continue', 'crate', 'dyn',
      'else', 'enum', 'extern', 'false', 'fn', 'for', 'if', 'impl', 'in', 'let',
      'loop', 'match', 'mod', 'move', 'mut', 'pub', 'ref', 'return', 'self',
      'static', 'struct', 'super', 'trait', 'true', 'type', 'unsafe', 'use',
      'where', 'while',
    },
    'go': {
      'break', 'case', 'chan', 'const', 'continue', 'default', 'defer', 'else',
      'fallthrough', 'false', 'for', 'func', 'go', 'goto', 'if', 'import',
      'interface', 'map', 'nil', 'package', 'range', 'return', 'select',
      'struct', 'switch', 'true', 'type', 'var',
    },
    'json': {'true', 'false', 'null'},
    'yaml': {'true', 'false', 'null', 'yes', 'no', 'on', 'off'},
    'sql': {
      'add', 'all', 'alter', 'and', 'as', 'asc', 'begin', 'between', 'by',
      'case', 'column', 'commit', 'constraint', 'create', 'delete', 'desc',
      'distinct', 'drop', 'else', 'end', 'exists', 'from', 'group', 'having',
      'if', 'in', 'index', 'inner', 'insert', 'into', 'is', 'join', 'key',
      'left', 'like', 'limit', 'not', 'null', 'on', 'or', 'order', 'outer',
      'primary', 'references', 'right', 'rollback', 'select', 'set', 'table',
      'then', 'union', 'unique', 'update', 'values', 'when', 'where', 'with',
    },
  };

  static const _defaultKeywords = {
    'final',
    'const',
    'var',
    'void',
    'class',
    'return',
    'if',
    'else',
    'for',
    'while',
    'import',
    'fn',
    'let',
    'pub',
    'struct',
    'impl',
    'async',
    'await',
  };
  static final _re = RegExp(
    r'(//.*$)|("(?:[^"\\]|\\.)*"|\x27(?:[^\x27\\]|\\.)*\x27)|(\b\d+(?:\.\d+)?\b)|([A-Za-z_]\w*)',
  );

  @override
  Future<List<List<CodeSpan>>> spans(
    String path,
    int startLine,
    int endLine,
  ) async => [
    for (var i = startLine; i < endLine && i < lines.length; i++)
      highlightLine(lines[i]),
  ];

  List<CodeSpan> highlightLine(String line) {
    final out = <CodeSpan>[];
    for (final m in _re.allMatches(line)) {
      if (m.group(1) != null) {
        out.add(CodeSpan(m.start, m.end, CodeTokenKind.comment));
      } else if (m.group(2) != null) {
        out.add(CodeSpan(m.start, m.end, CodeTokenKind.string));
      } else if (m.group(3) != null) {
        out.add(CodeSpan(m.start, m.end, CodeTokenKind.number));
      } else if (keywords.contains(m.group(4))) {
        out.add(CodeSpan(m.start, m.end, CodeTokenKind.keyword));
      }
    }
    return out;
  }
}

/// One span as reev-highlight's `highlight_range` returns it: absolute
/// 0-based [line], UTF-16 columns, and the capture [cls] name.
class HubSpan {
  const HubSpan(this.line, this.start, this.end, this.cls);

  /// From the wire form `Span{line,start,end,class:u8}`.
  factory HubSpan.fromIndex(int line, int start, int end, int classIndex) =>
      HubSpan(
        line,
        start,
        end,
        classIndex >= 0 && classIndex < hubClasses.length
            ? hubClasses[classIndex]
            : 'unknown',
      );
  final int line;
  final int start;
  final int end;
  final String cls;
}

/// reev-highlight `CLASSES` in order: `Span.class` is an index into this list
/// (crates/reev-highlight/src/highlight.rs). Indices are stable (append-only).
const hubClasses = <String>[
  'attribute',
  'comment',
  'constant',
  'constant.builtin',
  'constructor',
  'embedded',
  'escape',
  'function',
  'function.builtin',
  'function.macro',
  'function.method',
  'keyword',
  'label',
  'number',
  'operator',
  'property',
  'punctuation',
  'punctuation.bracket',
  'punctuation.delimiter',
  'string',
  'string.special',
  'tag',
  'type',
  'type.builtin',
  'variable',
  'variable.builtin',
  'variable.parameter',
  'boolean',
  'text.title',
  'text.literal',
  'text.reference',
  'text.uri',
];

/// Maps one exact reev-highlight capture name to the token kinds the UI
/// styles. Unknown names (a newer crate) fall back to plain.
CodeTokenKind tokenKindForHubClass(String cls) => switch (cls) {
  'comment' => CodeTokenKind.comment,
  'string' ||
  'string.special' ||
  'escape' ||
  'text.literal' => CodeTokenKind.string,
  'keyword' || 'tag' || 'label' || 'text.title' => CodeTokenKind.keyword,
  'number' ||
  'constant' ||
  'constant.builtin' ||
  'boolean' => CodeTokenKind.number,
  'type' ||
  'type.builtin' ||
  'constructor' ||
  'attribute' ||
  'text.reference' ||
  'text.uri' => CodeTokenKind.type,
  'function' ||
  'function.builtin' ||
  'function.macro' ||
  'function.method' => CodeTokenKind.function,
  'variable' ||
  'variable.builtin' ||
  'variable.parameter' ||
  'property' ||
  'embedded' => CodeTokenKind.variable,
  'operator' => CodeTokenKind.operator,
  'punctuation' ||
  'punctuation.bracket' ||
  'punctuation.delimiter' => CodeTokenKind.punctuation,
  _ => CodeTokenKind.plain,
};

/// Adapter for the hub call `highlight_range(lang, src, first, last)`:
/// the host fetches `List<HubSpan>` for [first, last) and this returns one
/// sorted, non-overlapping span list per line, as [CodeHighlighter] needs.
List<List<CodeSpan>> spansFromHub(List<HubSpan> hub, int first, int last) {
  final out = List.generate(
    last > first ? last - first : 0,
    (_) => <CodeSpan>[],
  );
  for (final s in hub) {
    final i = s.line - first;
    if (i < 0 || i >= out.length || s.end <= s.start) continue;
    out[i].add(CodeSpan(s.start, s.end, tokenKindForHubClass(s.cls)));
  }
  for (final l in out) {
    l.sort((a, b) => a.start.compareTo(b.start));
    var end = 0;
    l.removeWhere((s) {
      if (s.start < end) return true;
      end = s.end;
      return false;
    });
  }
  return out;
}

final _rtlRun = RegExp(
  r'[\u0590-\u08FF\uFB1D-\uFDFF\uFE70-\uFEFF](?:[\u0590-\u08FF\uFB1D-\uFDFF\uFE70-\uFEFF\s\d]*[\u0590-\u08FF\uFB1D-\uFDFF\uFE70-\uFEFF\d])?',
);

/// Wraps each Arabic/Hebrew run in an RLI..PDI isolate so the surrounding
/// code punctuation keeps its LTR order (`"نص"; // سطر` stays in code order).
/// Display only: it changes string offsets, so never use it on editable text.
String isolateRtlRuns(String s) =>
    s.replaceAllMapped(_rtlRun, (m) => '\u2067${m[0]}\u2069');

/// Reply of the hub `highlightRange` call: `classes` is the class table the
/// span `class` indexes (falls back to [hubClasses] when empty).
class HubHighlightResponse {
  const HubHighlightResponse({this.classes = const [], required this.spans});
  final List<String> classes;

  /// (line, start, end, classIndex), absolute 0-based lines, UTF-16 columns.
  final List<(int, int, int, int)> spans;
}

/// [CodeHighlighter] over the hub channel. The host passes a function that
/// calls `highlightRange{path, firstLine, lastLine}`.
class HubHighlighter implements CodeHighlighter {
  HubHighlighter(this.call);
  final Future<HubHighlightResponse> Function(String path, int first, int last)
  call;

  @override
  Future<List<List<CodeSpan>>> spans(String path, int start, int end) async {
    final r = await call(path, start, end);
    final table = r.classes.isEmpty ? hubClasses : r.classes;
    return spansFromHub(
      [
        for (final (l, s, e, c) in r.spans)
          HubSpan(l, s, e, c >= 0 && c < table.length ? table[c] : 'unknown'),
      ],
      start,
      end,
    );
  }
}
