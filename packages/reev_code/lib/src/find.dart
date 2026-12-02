import 'package:flutter/painting.dart' show TextRange;

class CodeFindOptions {
  const CodeFindOptions({
    this.query = '',
    this.caseSensitive = false,
    this.wholeWord = false,
    this.regex = false,
  });
  final String query;
  final bool caseSensitive;
  final bool wholeWord;
  final bool regex;

  CodeFindOptions copyWith({
    String? query,
    bool? caseSensitive,
    bool? wholeWord,
    bool? regex,
  }) => CodeFindOptions(
    query: query ?? this.query,
    caseSensitive: caseSensitive ?? this.caseSensitive,
    wholeWord: wholeWord ?? this.wholeWord,
    regex: regex ?? this.regex,
  );

  /// Null when the query is empty or the regex does not compile.
  RegExp? compile() {
    if (query.isEmpty) return null;
    var src = regex ? query : RegExp.escape(query);
    if (wholeWord) src = '\\b(?:$src)\\b';
    try {
      return RegExp(src, caseSensitive: caseSensitive, multiLine: true);
    } on FormatException {
      return null;
    }
  }

  bool get invalidRegex => regex && query.isNotEmpty && compile() == null;
}

/// All non-empty matches, in order. Zero-width regex matches are skipped.
List<TextRange> findMatches(String text, CodeFindOptions o) {
  final re = o.compile();
  if (re == null) return const [];
  return [
    for (final m in re.allMatches(text))
      if (m.end > m.start) TextRange(start: m.start, end: m.end),
  ];
}

class CodeReplaceResult {
  const CodeReplaceResult(this.text, this.count, this.selection);
  final String text;
  final int count;

  /// Range of the replacement in [text] (single replace) or collapsed at 0.
  final TextRange selection;
}

/// Replaces every match. In regex mode `$1` style groups are expanded.
CodeReplaceResult replaceAllMatches(
  String text,
  CodeFindOptions o,
  String replacement,
) {
  final re = o.compile();
  if (re == null) return CodeReplaceResult(text, 0, TextRange.collapsed(0));
  var n = 0;
  final out = text.replaceAllMapped(re, (m) {
    if (m.end == m.start) return m.group(0)!;
    n++;
    return o.regex ? _expand(m, replacement) : replacement;
  });
  return CodeReplaceResult(out, n, TextRange.collapsed(0));
}

/// Replaces the match at [index] (index into [findMatches]).
CodeReplaceResult replaceMatchAt(
  String text,
  CodeFindOptions o,
  String replacement,
  int index,
) {
  final re = o.compile();
  final all = findMatches(text, o);
  if (re == null || index < 0 || index >= all.length) {
    return CodeReplaceResult(text, 0, TextRange.collapsed(0));
  }
  final r = all[index];
  final m = re.matchAsPrefix(text, r.start)!;
  final rep = o.regex ? _expand(m, replacement) : replacement;
  return CodeReplaceResult(
    text.replaceRange(r.start, r.end, rep),
    1,
    TextRange(start: r.start, end: r.start + rep.length),
  );
}

String _expand(Match m, String rep) =>
    rep.replaceAllMapped(RegExp(r'\$(\d+|\$)'), (g) {
      final k = g.group(1)!;
      if (k == r'$') return r'$';
      final i = int.parse(k);
      return i <= m.groupCount ? (m.group(i) ?? '') : g.group(0)!;
    });
