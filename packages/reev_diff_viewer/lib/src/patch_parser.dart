import 'diff_model.dart';

final _hunkRe = RegExp(r'^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@ ?(.*)$');

String? _cleanPath(String raw) {
  final p = raw.trim().split('\t').first.trim();
  if (p.isEmpty || p == '/dev/null') return null;
  return p.replaceFirst(RegExp(r'^[ab]/'), '');
}

/// Strict unified-diff parser. Throws [FormatException] when a hunk body does
/// not match its header counts or contains an unknown line prefix (this is the
/// "parser rejection" the original treats as a lightweight-fallback case).
/// A hunk body ends exactly when both counts are consumed, so file headers of
/// the next file are never swallowed (same rule as the original counter).
List<DiffFile> parseUnifiedPatch(String patch) {
  final lines = patch.split(RegExp(r'\r?\n'));
  final files = <DiffFile>[];
  var i = 0;
  String? oldPath;
  String? newPath;
  var hunks = <DiffHunk>[];
  var open = false;

  void flush() {
    if (open && hunks.isNotEmpty) {
      files.add(DiffFile(oldPath: oldPath, newPath: newPath, hunks: hunks));
    }
    hunks = <DiffHunk>[];
    oldPath = null;
    newPath = null;
    open = false;
  }

  while (i < lines.length) {
    final line = lines[i];
    if (line.startsWith('diff --git ')) {
      flush();
      open = true;
      i++;
      continue;
    }
    if (line.startsWith('--- ') &&
        i + 1 < lines.length &&
        lines[i + 1].startsWith('+++ ')) {
      if (hunks.isNotEmpty) flush();
      open = true;
      oldPath = _cleanPath(line.substring(4));
      newPath = _cleanPath(lines[i + 1].substring(4));
      i += 2;
      continue;
    }
    final m = _hunkRe.firstMatch(line);
    if (m != null) {
      open = true;
      final oldStart = int.parse(m[1]!);
      final oldCount = m[2] == null ? 1 : int.parse(m[2]!);
      final newStart = int.parse(m[3]!);
      final newCount = m[4] == null ? 1 : int.parse(m[4]!);
      var ro = oldCount, rn = newCount;
      var on = oldStart, nn = newStart;
      final body = <DiffLine>[];
      i++;
      while (ro > 0 || rn > 0) {
        if (i >= lines.length) throw const FormatException('truncated hunk');
        final l = lines[i];
        if (l.startsWith('\\')) {
          i++;
          continue;
        }
        if (l.startsWith(' ') || (l.isEmpty && i < lines.length - 1)) {
          if (ro <= 0 || rn <= 0) throw const FormatException('hunk overflow');
          body.add(DiffLine(DiffLineKind.context,
              l.isEmpty ? '' : l.substring(1),
              oldNumber: on++, newNumber: nn++));
          ro--;
          rn--;
        } else if (l.startsWith('-')) {
          if (ro <= 0) throw const FormatException('hunk overflow');
          body.add(DiffLine(DiffLineKind.removed, l.substring(1),
              oldNumber: on++));
          ro--;
        } else if (l.startsWith('+')) {
          if (rn <= 0) throw const FormatException('hunk overflow');
          body.add(DiffLine(DiffLineKind.added, l.substring(1),
              newNumber: nn++));
          rn--;
        } else {
          throw const FormatException('bad hunk line');
        }
        i++;
      }
      while (i < lines.length && lines[i].startsWith('\\')) {
        i++;
      }
      hunks.add(DiffHunk(
        oldStart: oldStart,
        oldCount: oldCount,
        newStart: newStart,
        newCount: newCount,
        section: m[5] ?? '',
        lines: body,
      ));
      continue;
    }
    i++;
  }
  flush();
  return files;
}
