import 'patch_parser.dart';

/// Limits copied from the original patchDiffPreview.ts.
const maxPatchDiffSafeLineCount = 1200;
const maxPatchDiffSafeCharCount = 180000;
const maxPatchDiffSafeHunkLineNumber = 1200;
const maxPlainTextFallbackRenderLines = 800;

const _truncatedPrefix = r'\ __ZCODE_DIFF_TRUNCATED__:';
final _truncatedRe = RegExp(r'^\\ __ZCODE_DIFF_TRUNCATED__:(\d+)$');
const _lockfiles = {
  'bun.lock',
  'bun.lockb',
  'npm-shrinkwrap.json',
  'package-lock.json',
  'pnpm-lock.yaml',
  'yarn.lock',
};
const _forcePlainSuffixes = ['.gradle', '.gradle.kts'];
const _forcePlainExtensions = {'zsh', 'sh'};

final _lineSplit = RegExp(r'\r?\n');
final _rangeRe = RegExp(r'^@@\s-\d+(?:,(\d+))?\s\+\d+(?:,(\d+))?\s@@');

String buildTruncatedMarkerLine(int omitted) => '$_truncatedPrefix$omitted';

int? parseTruncatedMarkerOmittedLineCount(String line) {
  final m = _truncatedRe.firstMatch(line);
  if (m == null) return null;
  final n = int.tryParse(m[1]!);
  return (n == null || n <= 0) ? null : n;
}

String patchPreviewLineContent(String line) =>
    (line.startsWith('+') || line.startsWith('-') || line.startsWith(' '))
        ? line.substring(1)
        : line;

bool _isHunkHeader(String l) => l == '@@' || l.startsWith('@@ ');

/// Port of countPatchFileDiffs.
int countPatchFileDiffs(String patch) {
  final lines = patch.split(_lineSplit);
  final git = lines.where((l) => l.startsWith('diff --git ')).length;
  if (git > 0) return git;

  bool isHeaderPair(int i) =>
      i + 1 < lines.length &&
      lines[i].startsWith('--- ') &&
      lines[i + 1].startsWith('+++ ');

  int? consume(int start, int oldLines, int newLines) {
    var c = start, ro = oldLines, rn = newLines;
    while (ro > 0 || rn > 0) {
      if (c >= lines.length) return null;
      final l = lines[c];
      if (isHeaderPair(c)) return c;
      if (l.startsWith(r'\ ')) {
        c++;
        continue;
      }
      if (l.startsWith(' ')) {
        ro--;
        rn--;
      } else if (l.startsWith('-')) {
        ro--;
      } else if (l.startsWith('+')) {
        rn--;
      } else {
        return null;
      }
      if (ro < 0 || rn < 0) return null;
      c++;
    }
    while (c < lines.length && lines[c].startsWith(r'\ ')) {
      c++;
    }
    return c;
  }

  var count = 0, cursor = 0;
  while (cursor < lines.length) {
    if (!isHeaderPair(cursor)) {
      cursor++;
      continue;
    }
    var h = cursor + 2;
    var hasHunk = false, sawHeader = false;
    while (h < lines.length) {
      final m = _rangeRe.firstMatch(lines[h]);
      if (m == null) break;
      sawHeader = true;
      final next = consume(h + 1, int.parse(m[1] ?? '1'), int.parse(m[2] ?? '1'));
      if (next == null) break;
      hasHunk = true;
      h = next;
    }
    if (!hasHunk && !sawHeader) {
      cursor++;
      continue;
    }
    count++;
    cursor = hasHunk ? h : cursor + 2;
  }
  return count;
}

int _maxHunkLineNumber(List<String> lines) {
  var max = 0;
  final re = RegExp(r'^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@');
  for (final l in lines) {
    if (!l.startsWith('@@ ')) continue;
    final m = re.firstMatch(l);
    if (m == null) continue;
    final os = int.parse(m[1]!), oc = int.parse(m[2] ?? '1');
    final ns = int.parse(m[3]!), nc = int.parse(m[4] ?? '1');
    final oe = os + (oc < 0 ? 0 : oc) - 1;
    final ne = ns + (nc < 0 ? 0 : nc) - 1;
    if (oe > max) max = oe;
    if (ne > max) max = ne;
  }
  return max;
}

List<String> _limit(List<String> lines) {
  if (lines.length <= maxPlainTextFallbackRenderLines) return [...lines];
  final keep = maxPlainTextFallbackRenderLines - 1;
  final head = (keep / 2).ceil();
  final tail = keep - head;
  final omitted = lines.length - keep;
  return [
    ...lines.sublist(0, head),
    buildTruncatedMarkerLine(omitted),
    ...lines.sublist(lines.length - tail),
  ];
}

String? _contentFileName(List<String> lines) {
  for (final l in lines) {
    if (!l.startsWith('--- ') && !l.startsWith('+++ ')) continue;
    final name = l.substring(4).trim().split('\t').first.trim();
    if (name.isEmpty || name == '/dev/null') continue;
    return name;
  }
  return null;
}

String _normName(String n) => n.replaceFirst(RegExp(r'^[ab]/'), '');

bool _forcePlain(String? name) {
  if (name == null) return false;
  final n = _normName(name).toLowerCase();
  if (_lockfiles.contains(n.split('/').last)) return true;
  if (_forcePlainSuffixes.any(n.endsWith)) return true;
  final dot = n.lastIndexOf('.');
  return dot >= 0 && _forcePlainExtensions.contains(n.substring(dot + 1));
}

List<String> _metadataLines(List<String> lines) => lines.where((l) {
      if (l.trim().isEmpty) return false;
      return !l.startsWith('diff --git ') &&
          !l.startsWith('index ') &&
          !l.startsWith('--- ') &&
          !l.startsWith('+++ ');
    }).toList();

List<String> _collectPreview(List<String> lines) {
  final out = <String>[];
  var inHunk = false;
  for (final l in lines) {
    if (!inHunk) {
      if (_isHunkHeader(l)) inHunk = true;
      continue;
    }
    if (_isHunkHeader(l)) continue;
    out.add(l);
  }
  if (inHunk || out.isNotEmpty) return out;
  return _metadataLines(lines);
}

List<String> _normalize(List<String> lines) {
  final n = _limit(lines);
  while (n.isNotEmpty && n.last == '') {
    n.removeLast();
  }
  return n.isNotEmpty ? n : [''];
}

List<String> plainTextPatchContentLines(String patch) =>
    _collectPreview(patch.split(_lineSplit));

List<String> plainTextPatchPreviewLines(String patch) =>
    _normalize(plainTextPatchContentLines(patch));

/// Port of getPlainTextPatchFallbackLines. Returns null when the patch is safe
/// for the rich renderer, otherwise the lines for the lightweight preview.
/// (The original's trailing file-type branch is unreachable after the earlier
/// size/depth checks, so it is not ported.)
List<String>? plainTextPatchFallbackLines(String patch) {
  final lines = patch.split(_lineSplit);
  final fileCount = countPatchFileDiffs(patch);
  final multiple = fileCount > 1;
  final none = fileCount == 0;
  final created = lines.any((l) => l == '--- /dev/null');
  final deleted = lines.any((l) => l == '+++ /dev/null');
  final oversized =
      lines.length > maxPatchDiffSafeLineCount ||
      patch.length > maxPatchDiffSafeCharCount;
  final deep = _maxHunkLineNumber(lines) > maxPatchDiffSafeHunkLineNumber;
  final forcePlain = _forcePlain(_contentFileName(lines));
  final meta = _metadataLines(lines);
  final metadataOnly = meta.isNotEmpty && !lines.any(_isHunkHeader);

  if (!none &&
      !multiple &&
      !created &&
      !deleted &&
      !oversized &&
      !deep &&
      !metadataOnly &&
      !forcePlain) {
    try {
      final parsed = parseUnifiedPatch(patch);
      // The original's renderer mis-splits a body line that itself starts
      // with a file-header marker (e.g. a deleted SQL comment `--- x`), so
      // those patches must not reach the rich path.
      final inBody = _bodyHasHeaderLikeLine(lines);
      if (parsed.length == 1 && !inBody) return null;
    } on FormatException {
      // parser rejection or multi-file mis-split: fall through to fallback
    }
    return _normalize(_collectPreview(lines));
  }
  if (metadataOnly) return _normalize(meta);
  return _normalize(_collectPreview(lines));
}

bool _bodyHasHeaderLikeLine(List<String> lines) {
  var inHunk = false;
  for (final l in lines) {
    if (_isHunkHeader(l)) {
      inHunk = true;
      continue;
    }
    if (inHunk && (l.startsWith('--- ') || l.startsWith('+++ '))) return true;
  }
  return false;
}

sealed class DiffPreviewPlan {
  const DiffPreviewPlan();
}

class RichDiffPlan extends DiffPreviewPlan {
  const RichDiffPlan();
}

class PlainTextDiffPlan extends DiffPreviewPlan {
  const PlainTextDiffPlan(this.lines);
  final List<String> lines;
}

DiffPreviewPlan planDiffPreview(String patch) {
  final fb = plainTextPatchFallbackLines(patch);
  return fb == null ? const RichDiffPlan() : PlainTextDiffPlan(fb);
}
