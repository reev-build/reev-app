// Pure-Dart ports of the web pre-pass functions (message.tsx ~461-700).
// Same inputs/outputs as the TS so the test oracles transfer 1:1.

final RegExp _fencePattern = RegExp(r'^(?: {0,3})(`{3,}|~{3,})');
final RegExp _likelyMathSyntax = RegExp(
  r'[\\{}^_=+\-*/<>|()\[\]∇∂∫∑√∞≈≠≤≥±×÷πΠα-ωΑ-Ω]',
  unicode: true,
);
final RegExp _texCommand = RegExp(r'\\[A-Za-z]+');
final RegExp _simpleMathIdentifier = RegExp(
  r'^(?:[A-Za-z]|[a-z][A-Za-z0-9]{1,2}|\d+(?:\.\d+)?)$',
);
final RegExp _currencyRangePrefix = RegExp(
  r'^(?:\d[\d,]*(?:\.\d+)?|\.\d+)[+\-*/]$',
);
final RegExp _currencyAmountStart = RegExp(r'^(?:\d|\.\d)');

/// Returns (marker, length) when [line] opens or closes a code fence.
({String marker, int length})? markdownFence(String line) {
  final m = _fencePattern.firstMatch(line);
  if (m == null) return null;
  final seq = m.group(1)!;
  return (marker: seq[0], length: seq.length);
}

bool _isEscaped(String text, int index) {
  var slashes = 0;
  for (var i = index - 1; i >= 0 && text[i] == r'\'; i--) {
    slashes++;
  }
  return slashes.isOdd;
}

bool _isSingleDollar(String t, int i) =>
    t[i] == r'$' &&
    (i == 0 || t[i - 1] != r'$') &&
    (i + 1 >= t.length || t[i + 1] != r'$') &&
    !_isEscaped(t, i);

int _findClosing(String t, int from) {
  for (var i = from; i < t.length; i++) {
    if (_isSingleDollar(t, i)) return i;
  }
  return -1;
}

bool isLikelySingleDollarMath(String c) {
  if (c.isEmpty || c != c.trim() || c.contains(RegExp(r'[\r\n]'))) return false;
  if (_texCommand.hasMatch(c) || _likelyMathSyntax.hasMatch(c)) return true;
  if (!c.contains(RegExp(r'\s')) && _simpleMathIdentifier.hasMatch(c))
    return true;
  return false;
}

String _normalizeText(String text) {
  if (!text.contains(r'$')) return text;
  final out = StringBuffer();
  for (var i = 0; i < text.length; i++) {
    if (!_isSingleDollar(text, i)) {
      out.write(text[i]);
      continue;
    }
    final close = _findClosing(text, i + 1);
    if (close == -1) {
      out.write(text[i]);
      continue;
    }
    final content = text.substring(i + 1, close);
    if (_currencyRangePrefix.hasMatch(content) &&
        _currencyAmountStart.hasMatch(text.substring(close + 1))) {
      out.write(r'\$');
      continue;
    }
    if (isLikelySingleDollarMath(content)) {
      out.write(text.substring(i, close + 1));
      i = close;
      continue;
    }
    out.write(r'\$');
  }
  return out.toString();
}

String _normalizeOutsideInlineCode(String line) {
  final out = StringBuffer();
  var cursor = 0;
  while (cursor < line.length) {
    final start = line.indexOf('`', cursor);
    if (start == -1) {
      out.write(_normalizeText(line.substring(cursor)));
      break;
    }
    out.write(_normalizeText(line.substring(cursor, start)));
    var fenceEnd = start + 1;
    while (fenceEnd < line.length && line[fenceEnd] == '`') {
      fenceEnd++;
    }
    final marker = line.substring(start, fenceEnd);
    final end = line.indexOf(marker, fenceEnd);
    if (end == -1) {
      out.write(_normalizeText(line.substring(start)));
      break;
    }
    out.write(line.substring(start, end + marker.length));
    cursor = end + marker.length;
  }
  return out.toString();
}

/// Port of normalizeMessageSingleDollarMath: escapes `$` that is not math
/// (`$5 and $10`, `$HOME/$PATH`) outside fenced and inline code.
String normalizeSingleDollarMath(String markdown) {
  if (!markdown.contains(r'$')) return markdown;
  final out = StringBuffer();
  var cursor = 0;
  ({String marker, int length})? active;
  while (cursor < markdown.length) {
    final nl = markdown.indexOf('\n', cursor);
    final lineEnd = nl == -1 ? markdown.length : nl;
    final line = markdown.substring(cursor, lineEnd);
    final newline = nl == -1 ? '' : '\n';
    final fence = markdownFence(line);
    if (active != null) {
      out.write(line + newline);
      if (fence != null &&
          fence.marker == active.marker &&
          fence.length >= active.length) {
        active = null;
      }
    } else {
      out.write(_normalizeOutsideInlineCode(line) + newline);
      if (fence != null) active = fence;
    }
    cursor = lineEnd + newline.length;
  }
  return out.toString();
}
