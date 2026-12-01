/// Port of packages/ui/src/lib/assistantDirectiveParser.ts. Offsets are
/// UTF-16 code units, same as the TS, so oracle tests transfer 1:1.
class ParsedDirective {
  ParsedDirective(this.start, this.end, this.name, this.raw, this.parameters);
  final int start, end;
  final String name, raw;
  final Map<String, String>? parameters;
}

class DirectiveSyntax {
  const DirectiveSyntax({
    this.allowSmartQuotes = false,
    this.allowSingleColon = false,
    this.allowTripleColon = false,
  });
  final bool allowSmartQuotes, allowSingleColon, allowTripleColon;
}

typedef TextRange = (int, int);

RegExp _startPattern(String name, DirectiveSyntax o) {
  final min = o.allowSingleColon ? 1 : 2;
  final max = o.allowTripleColon ? 3 : 2;
  return RegExp('(?<!:):{$min,$max}${RegExp.escape(name)}\\s*\\{');
}

class _Quote {
  const _Quote(this.open, this.close);
  final String open, close;
}

_Quote? _quoteState(String? c, DirectiveSyntax o) {
  if (c == '"' || c == "'") return _Quote(c!, c);
  if (!o.allowSmartQuotes) return null;
  if (c == '“') return const _Quote('“', '”');
  if (c == '‘') return const _Quote('‘', '’');
  return null;
}

int _closingBrace(String s, int open, DirectiveSyntax o) {
  _Quote? quote;
  var escaped = false;
  for (var i = open + 1; i < s.length; i++) {
    final c = s[i];
    if (quote != null) {
      if (escaped) {
        escaped = false;
      } else if (c == r'\') {
        escaped = true;
      } else if (c == quote.close) {
        quote = null;
      }
      continue;
    }
    final q = _quoteState(c, o);
    if (q != null) {
      quote = q;
    } else if (c == '}') {
      return i;
    }
  }
  return -1;
}

({int next, String value})? _parseQuoted(String s, int start, _Quote q) {
  final v = StringBuffer();
  for (var i = start + 1; i < s.length; i++) {
    final c = s[i];
    if (c == q.close) return (next: i + 1, value: v.toString());
    if (c != r'\' || i + 1 >= s.length) {
      v.write(c);
      continue;
    }
    final e = s[i + 1];
    if (e == q.open || e == q.close || e == r'\') {
      v.write(e);
    } else {
      v.write('\\$e'); // not JSON: keep backslash (Windows paths)
    }
    i++;
  }
  return null;
}

final _ws = RegExp(r'\s');
final _wsComma = RegExp(r'[\s,]');
final _paramName = RegExp(r'^[a-zA-Z_][a-zA-Z\d_-]*');

Map<String, String>? parseDirectiveParameters(String s, DirectiveSyntax o) {
  final params = <String, String>{};
  var i = 0;
  while (i < s.length) {
    while (i < s.length && _wsComma.hasMatch(s[i])) {
      i++;
    }
    if (i >= s.length) return params;
    final nm = _paramName.firstMatch(s.substring(i));
    if (nm == null) return null;
    final name = nm.group(0)!;
    i += name.length;
    while (i < s.length && _ws.hasMatch(s[i])) {
      i++;
    }
    if (i >= s.length || s[i] != '=') return null;
    i++;
    while (i < s.length && _ws.hasMatch(s[i])) {
      i++;
    }
    if (i >= s.length) return null;
    String value;
    final q = _quoteState(s[i], o);
    if (q != null) {
      final p = _parseQuoted(s, i, q);
      if (p == null) return null;
      value = p.value;
      i = p.next;
    } else {
      final vs = i;
      while (i < s.length && !_wsComma.hasMatch(s[i])) {
        i++;
      }
      value = s.substring(vs, i);
      if (value.isEmpty) return null;
    }
    if (i < s.length && !_wsComma.hasMatch(s[i])) return null;
    params[name] = value;
  }
  return params;
}

List<ParsedDirective> extractDirectives(
  String content,
  String name, [
  DirectiveSyntax o = const DirectiveSyntax(),
]) {
  if (content.trim().isEmpty || name.trim().isEmpty) return [];
  final out = <ParsedDirective>[];
  var consumed = 0;
  for (final m in _startPattern(name, o).allMatches(content)) {
    final start = m.start;
    if (start < consumed) continue;
    final open = start + m.group(0)!.lastIndexOf('{');
    if (open < start) continue;
    final close = _closingBrace(content, open, o);
    if (close < 0) continue;
    final end = close + 1;
    consumed = end;
    out.add(
      ParsedDirective(
        start,
        end,
        name,
        content.substring(start, end),
        parseDirectiveParameters(content.substring(open + 1, close), o),
      ),
    );
  }
  return out;
}

List<TextRange> _merge(List<TextRange> r) {
  final sorted = [...r]..sort((a, b) => a.$1 - b.$1);
  final merged = <List<int>>[];
  for (final (s, e) in sorted) {
    if (merged.isNotEmpty && s <= merged.last[1]) {
      if (e > merged.last[1]) merged.last[1] = e;
    } else {
      merged.add([s, e]);
    }
  }
  return [for (final m in merged) (m[0], m[1])];
}

List<TextRange> findMarkdownCodeRanges(String content) {
  final ranges = <TextRange>[];
  final fenced = <TextRange>[];
  ({String ch, int len, int start})? fence;
  var lineStart = 0;
  final fenceRe = RegExp(r'^ {0,3}(`{3,}|~{3,})');
  while (lineStart < content.length) {
    final nl = content.indexOf('\n', lineStart);
    final lineEnd = nl < 0 ? content.length : nl + 1;
    final line = content.substring(lineStart, nl < 0 ? content.length : nl);
    final marker = fenceRe.firstMatch(line)?.group(1);
    if (marker != null) {
      if (fence == null) {
        fence = (ch: marker[0], len: marker.length, start: lineStart);
      } else if (marker[0] == fence.ch && marker.length >= fence.len) {
        fenced.add((fence.start, lineEnd));
        fence = null;
      }
    }
    lineStart = lineEnd;
  }
  if (fence != null) fenced.add((fence.start, content.length));
  ranges.addAll(fenced);
  for (final m in RegExp(
    r'<(code|pre)(?:\s[^>]*)?>[\s\S]*?</\1\s*>',
    caseSensitive: false,
  ).allMatches(content)) {
    ranges.add((m.start, m.end));
  }
  bool isFenced(int i) => fenced.any((r) => i >= r.$1 && i < r.$2);
  for (var i = 0; i < content.length; i++) {
    if (content[i] != '`' || isFenced(i)) continue;
    var ml = 1;
    while (i + ml < content.length && content[i + ml] == '`') {
      ml++;
    }
    final marker = '`' * ml;
    final closing = content.indexOf(marker, i + ml);
    if (closing < 0 || isFenced(closing)) {
      i += ml - 1;
      continue;
    }
    ranges.add((i, closing + ml));
    i = closing + ml - 1;
  }
  return _merge(ranges);
}

bool overlapsRanges(int start, int end, List<TextRange> ranges) =>
    ranges.any((r) => start < r.$2 && end > r.$1);

int? findUnclosedDirectiveStart(
  String content,
  String name,
  List<TextRange> protectedRanges,
  DirectiveSyntax o,
) {
  int? unclosed;
  for (final m in _startPattern(name, o).allMatches(content)) {
    final start = m.start;
    final open = start + m.group(0)!.lastIndexOf('{');
    if (open < start || overlapsRanges(start, open + 1, protectedRanges))
      continue;
    if (_closingBrace(content, open, o) < 0) {
      final prefix = content.substring(open + 1);
      _Quote? quote;
      var escaped = false;
      for (final c in prefix.split('')) {
        if (quote != null) {
          if (escaped) {
            escaped = false;
          } else if (c == r'\') {
            escaped = true;
          } else if (c == quote.close) {
            quote = null;
          }
        } else {
          quote = _quoteState(c, o);
        }
      }
      final isPrefix =
          parseDirectiveParameters(prefix, o) != null ||
          quote != null ||
          RegExp(r'(?:^|[\s,])[a-zA-Z_][a-zA-Z\d_-]*\s*(?:=\s*)?$')
              .hasMatch(prefix);
      if (isPrefix) unclosed = start;
    }
  }
  return unclosed;
}

int? findDirectivePrefixStart(
  String content,
  List<String> names,
  List<TextRange> protectedRanges, {
  int minSingleColonPrefixLength = 2,
  Set<String> singleColonNames = const {},
  Set<String> tripleColonNames = const {},
}) {
  final onlyWs = RegExp(r'^\s*$');
  for (var i = content.length - 1; i >= 0; i--) {
    if (content[i] != ':') continue;
    if (i > 0 && content[i - 1] == ':') continue;
    if (overlapsRanges(i, i + 1, protectedRanges)) continue;
    final suffix = content.substring(i);
    final isPrefix = names.any((name) {
      final canonical = '::$name';
      final triple = ':::$name';
      if (tripleColonNames.contains(name) &&
          suffix.startsWith(':::') &&
          (triple.startsWith(suffix) ||
              (suffix.startsWith(triple) &&
                  onlyWs.hasMatch(suffix.substring(triple.length))))) {
        return true;
      }
      if (suffix.startsWith('::') &&
          (canonical.startsWith(suffix) ||
              (suffix.startsWith(canonical) &&
                  onlyWs.hasMatch(suffix.substring(canonical.length))))) {
        return true;
      }
      if (!singleColonNames.contains(name) ||
          suffix.length < minSingleColonPrefixLength)
        return false;
      final compat = ':$name';
      if (compat.startsWith(suffix)) return true;
      return suffix.startsWith(compat) &&
          onlyWs.hasMatch(suffix.substring(compat.length));
    });
    if (isPrefix) return i;
  }
  return null;
}
