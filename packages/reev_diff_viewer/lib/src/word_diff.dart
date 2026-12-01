/// Intra-line "word-alt" highlighting: tokens are words, whitespace runs or
/// single punctuation chars. Changed tokens are marked; changed runs separated
/// only by whitespace are merged (the "alt" behavior of the original option).
class WordSpan {
  const WordSpan(this.start, this.end, this.changed);
  final int start;
  final int end;
  final bool changed;
}

final _tokenRe = RegExp(r'\s+|\w+|[^\w\s]', unicode: true);

List<String> _tokens(String s) => _tokenRe.allMatches(s).map((m) => m[0]!).toList();

/// Returns (oldSpans, newSpans) covering every char of each line.
(List<WordSpan>, List<WordSpan>) wordDiff(String oldLine, String newLine) {
  final a = _tokens(oldLine), b = _tokens(newLine);
  final n = a.length, m = b.length;
  if (n * m > 40000) {
    return (
      [WordSpan(0, oldLine.length, true)],
      [WordSpan(0, newLine.length, true)],
    );
  }
  final dp = List.generate(n + 1, (_) => List.filled(m + 1, 0));
  for (var i = n - 1; i >= 0; i--) {
    for (var j = m - 1; j >= 0; j--) {
      dp[i][j] = a[i] == b[j]
          ? dp[i + 1][j + 1] + 1
          : (dp[i + 1][j] >= dp[i][j + 1] ? dp[i + 1][j] : dp[i][j + 1]);
    }
  }
  final aChanged = List.filled(n, true), bChanged = List.filled(m, true);
  var i = 0, j = 0;
  while (i < n && j < m) {
    if (a[i] == b[j]) {
      aChanged[i] = false;
      bChanged[j] = false;
      i++;
      j++;
    } else if (dp[i + 1][j] >= dp[i][j + 1]) {
      i++;
    } else {
      j++;
    }
  }
  return (_spans(a, aChanged), _spans(b, bChanged));
}

List<WordSpan> _spans(List<String> toks, List<bool> changed) {
  // merge: whitespace-only token between two changed tokens becomes changed
  final c = [...changed];
  for (var i = 1; i < toks.length - 1; i++) {
    if (!c[i] && toks[i].trim().isEmpty && c[i - 1] && c[i + 1]) c[i] = true;
  }
  final out = <WordSpan>[];
  var pos = 0;
  for (var i = 0; i < toks.length; i++) {
    final end = pos + toks[i].length;
    if (out.isNotEmpty && out.last.changed == c[i]) {
      final l = out.removeLast();
      out.add(WordSpan(l.start, end, c[i]));
    } else {
      out.add(WordSpan(pos, end, c[i]));
    }
    pos = end;
  }
  return out;
}
