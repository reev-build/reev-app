/// Streaming-tail incomplete-markdown repair (virtual: never mutates stored
/// text). Fixes the REEV prod bug where an unclosed-bold repair appended `**`
/// to `./src/**/*`: an opener must be followed by a non-space and must not be
/// preceded by `/` or an alphanumeric/path char.
String repairIncomplete(String src) {
  final out = StringBuffer();
  final stack = <String>[]; // pending closers in open order
  var i = 0;
  final n = src.length;
  bool isWordChar(String c) =>
      RegExp(r'[\p{L}\p{N}_/\\.]', unicode: true).hasMatch(c);

  while (i < n) {
    final c = src[i];
    if (c == r'\') {
      out.write(i + 1 < n ? src.substring(i, i + 2) : c);
      i += 2;
      continue;
    }
    if (c == '`') {
      var j = i;
      while (j < n && src[j] == '`') {
        j++;
      }
      final marker = src.substring(i, j);
      final end = src.indexOf(marker, j);
      if (end == -1) {
        // unclosed inline code
        out.write(src.substring(i));
        out.write(marker);
        return _finish(out, stack);
      }
      out.write(src.substring(i, end + marker.length));
      i = end + marker.length;
      continue;
    }
    if (c == '*' || c == '_' || c == '~') {
      var j = i;
      while (j < n && src[j] == c) {
        j++;
      }
      final run = j - i;
      final prev = i == 0 ? ' ' : src[i - 1];
      final next = j < n ? src[j] : ' ';
      final marker = src.substring(i, j);
      final closerTop = stack.isNotEmpty ? stack.last : null;
      final canClose = closerTop == marker && !RegExp(r'\s').hasMatch(prev);
      final canOpen =
          !RegExp(r'\s').hasMatch(next) &&
          prev != '/' &&
          prev != r'\' &&
          !(c == '_' && isWordChar(prev)) &&
          !(c != '_' &&
              RegExp(r'[\p{L}\p{N}]', unicode: true).hasMatch(prev) &&
              false) &&
          !(c == '*' &&
              run == 1 &&
              RegExp(r'[\p{L}\p{N}]', unicode: true).hasMatch(prev)) &&
          (run <= 2) &&
          !(c == '~' && run != 2);
      if (!canClose &&
          j >= n &&
          run >= 2 &&
          (c == '*' || c == '~') &&
          RegExp(r'\s').hasMatch(prev)) {
        i = j; // dangling `**` / `~~` with nothing after it yet
        continue;
      }
      if (canClose) {
        stack.removeLast();
      } else if (canOpen && j < n) {
        stack.add(marker);
      } else if (canOpen && j >= n) {
        // opener with nothing after it yet: drop the dangling marker
        i = j;
        continue;
      }
      out.write(marker);
      i = j;
      continue;
    }
    out.write(c);
    i++;
  }
  // `[text](url` partial link
  var s = out.toString();
  final open = RegExp(r'\[[^\]\n]*\]\([^)\s\n]*$');
  if (open.hasMatch(s)) s = '$s)';
  final res = StringBuffer(s);
  return _finish(res, stack);
}

String _finish(StringBuffer out, List<String> stack) {
  final s = out.toString();
  final b = StringBuffer(s);
  for (final m in stack.reversed) {
    b.write(m);
  }
  return b.toString();
}
