import 'diff_model.dart';

/// Builds a [DiffFile] from full before/after contents (the MultiFileDiff
/// input of the original). Context is 3 lines; the full lines are kept so gaps
/// can be expanded.
class ContentDiff {
  ContentDiff(this.file, this.oldLines, this.newLines);
  final DiffFile file;
  final List<String> oldLines;
  final List<String> newLines;
}

List<String> _split(String s) {
  if (s.isEmpty) return const [];
  final l = s.split(RegExp(r'\r?\n'));
  if (l.isNotEmpty && l.last == '') l.removeLast();
  return l;
}

ContentDiff diffContents(String before, String after,
    {String? path, int context = 3}) {
  final a = _split(before), b = _split(after);
  var pre = 0;
  while (pre < a.length && pre < b.length && a[pre] == b[pre]) {
    pre++;
  }
  var suf = 0;
  while (suf < a.length - pre &&
      suf < b.length - pre &&
      a[a.length - 1 - suf] == b[b.length - 1 - suf]) {
    suf++;
  }
  final am = a.sublist(pre, a.length - suf), bm = b.sublist(pre, b.length - suf);
  // ops over the middle: 0 equal, 1 removed, 2 added
  final ops = <(int, int, int)>[]; // (op, oldIdx, newIdx) absolute 0-based
  final n = am.length, m = bm.length;
  if (n * m > 4000000) {
    for (var i = 0; i < n; i++) {
      ops.add((1, pre + i, -1));
    }
    for (var j = 0; j < m; j++) {
      ops.add((2, -1, pre + j));
    }
  } else {
    final dp = List.generate(n + 1, (_) => List.filled(m + 1, 0));
    for (var i = n - 1; i >= 0; i--) {
      for (var j = m - 1; j >= 0; j--) {
        dp[i][j] = am[i] == bm[j]
            ? dp[i + 1][j + 1] + 1
            : (dp[i + 1][j] >= dp[i][j + 1] ? dp[i + 1][j] : dp[i][j + 1]);
      }
    }
    var i = 0, j = 0;
    while (i < n || j < m) {
      if (i < n && j < m && am[i] == bm[j]) {
        ops.add((0, pre + i, pre + j));
        i++;
        j++;
      } else if (i < n && (j >= m || dp[i + 1][j] >= dp[i][j + 1])) {
        ops.add((1, pre + i, -1));
        i++;
      } else {
        ops.add((2, -1, pre + j));
        j++;
      }
    }
  }
  // full line list: prefix equal + ops + suffix equal
  final all = <DiffLine>[];
  for (var i = 0; i < pre; i++) {
    all.add(DiffLine(DiffLineKind.context, a[i], oldNumber: i + 1, newNumber: i + 1));
  }
  for (final (op, oi, ni) in ops) {
    if (op == 0) {
      all.add(DiffLine(DiffLineKind.context, a[oi], oldNumber: oi + 1, newNumber: ni + 1));
    } else if (op == 1) {
      all.add(DiffLine(DiffLineKind.removed, a[oi], oldNumber: oi + 1));
    } else {
      all.add(DiffLine(DiffLineKind.added, b[ni], newNumber: ni + 1));
    }
  }
  for (var k = 0; k < suf; k++) {
    final oi = a.length - suf + k, ni = b.length - suf + k;
    all.add(DiffLine(DiffLineKind.context, a[oi], oldNumber: oi + 1, newNumber: ni + 1));
  }
  // group into hunks with `context` lines
  final hunks = <DiffHunk>[];
  final changed = <int>[
    for (var i = 0; i < all.length; i++)
      if (all[i].kind != DiffLineKind.context) i
  ];
  var idx = 0;
  while (idx < changed.length) {
    var start = (changed[idx] - context).clamp(0, all.length);
    var end = changed[idx];
    while (idx < changed.length && changed[idx] - end <= context * 2 + 1) {
      end = changed[idx];
      idx++;
    }
    end = (end + context + 1).clamp(0, all.length);
    final lines = all.sublist(start, end);
    final olds = lines.where((l) => l.oldNumber != null).toList();
    final news = lines.where((l) => l.newNumber != null).toList();
    hunks.add(DiffHunk(
      oldStart: olds.isEmpty ? 0 : olds.first.oldNumber!,
      oldCount: olds.length,
      newStart: news.isEmpty ? 0 : news.first.newNumber!,
      newCount: news.length,
      lines: lines,
    ));
  }
  return ContentDiff(DiffFile(oldPath: path, newPath: path, hunks: hunks), a, b);
}
