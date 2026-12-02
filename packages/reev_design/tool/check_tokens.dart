// Token lint: flags raw colors, font sizes and spacing literals in Dart
// source and suggests the design token to use instead.
//
//   dart run tool/check_tokens.dart [--warn] [--allow FILE] DIR [DIR...]
//
// Flags:
//   Color(0x...), Color.fromARGB/fromRGBO, Colors.<name>  -> context.colors.*
//   fontSize: <number>                                     -> context.typography.*
//   EdgeInsets*.all/symmetric/only/fromLTRB(<numbers>)     -> ReevSpacing.*
//
// Silence one line with a trailing `// token-ok: reason`. Silence paths with
// an allowlist file (one glob-ish substring per line, `#` comments), default
// tool/token_allowlist.txt next to this script when it exists.
// Exit 1 when anything is flagged, unless --warn.
import 'dart:io';

const _spacing = {
  0: 's0',
  4: 's1',
  8: 's2',
  12: 's3',
  16: 's4',
  20: 's5',
  24: 's6',
  32: 's8',
  40: 's10',
  48: 's12',
  64: 's16',
};

// Sizes at the default uiFontSize 13 (they scale with the user's setting).
const _fonts = {
  8: 'x2s',
  9: 'xs',
  11: 'sm',
  12: 'caption',
  13: 'base',
  15: 'lg',
  16: 'mobileInputSafe (or lg)',
  17: 'xl',
  23: 'settingsTitle',
  29: 'settingsTitleLg',
};

const _colorHints = {
  '0x00000000': 'allowed (fully transparent)',
  '0xff000000':
      'shadow black is fine for BoxShadow; for text/fills use colors.foreground or colors.background',
  '0xffffffff': 'colors.foregroundInverse / colors.primaryForeground',
};

// Plain Text/Text.rich/TextSpan whose style color is a raw status token.
// Small status-colored text must go through BidiText/ReevAutoText (which
// correct it) or context.legibleStatus(...) / reevLegibleOn(...).
final _textStart = RegExp(r'\bText(?:\.rich)?\(|\bTextSpan\(');
final _statusColor = RegExp(
  r'color:\s*[\w.!?()]*\.(destructive|success|warning|gitAdded|gitDeleted|gitModified|gitRenamed|gitUntracked|iconPurple|error)\b(?!\w)',
);

/// Returns 1-based line numbers of plain Text calls with status colors.
List<int> statusTextLines(String src) {
  final out = <int>[];
  for (final m in _textStart.allMatches(src)) {
    var depth = 1;
    var i = m.end;
    while (i < src.length && depth > 0) {
      final ch = src[i];
      if (ch == '(') depth++;
      if (ch == ')') depth--;
      i++;
    }
    final span = src.substring(m.end, i);
    if (!_statusColor.hasMatch(span)) continue;
    if (span.contains('legibleStatus') ||
        span.contains('reevLegibleOn') ||
        span.contains('reevSafeStyle')) {
      continue;
    }
    final line = '\n'.allMatches(src.substring(0, m.start)).length + 1;
    out.add(line);
  }
  return out;
}

final _durLit = RegExp(r'\bDuration\(\s*milliseconds:\s*(\d+)');
final _curveLit = RegExp(r'\bCurves\.(\w+)');

final _colorLit = RegExp(r'\bColor\(\s*(0x[0-9a-fA-F]{6,8})\s*\)');
final _colorFn = RegExp(r'\bColor\.from(ARGB|RGBO)\(');
final _colorsNamed = RegExp(r'\bColors\.([a-zA-Z]+)');
final _fontSize = RegExp(r'\bfontSize:\s*(-?\d+(?:\.\d+)?)\b');
final _insets = RegExp(
  r'EdgeInsets(?:Directional)?\.(all|symmetric|only|fromLTRB|fromSTEB)\(([^)]*)\)',
);
final _num = RegExp(r'(?<![\w.])(\d+(?:\.\d+)?)(?![\w.])');

String _spaceHint(double v) {
  final k = v.toInt();
  if (v == k && _spacing.containsKey(k)) return 'ReevSpacing.${_spacing[k]}';
  final nearest = _spacing.keys.reduce(
    (a, b) => (a - v).abs() <= (b - v).abs() ? a : b,
  );
  return 'off-grid; nearest ReevSpacing.${_spacing[nearest]} ($nearest)';
}

Future<void> main(List<String> args) async {
  var warn = false;
  String? allowPath;
  final dirs = <String>[];
  for (var i = 0; i < args.length; i++) {
    final a = args[i];
    if (a == '--warn') {
      warn = true;
    } else if (a == '--allow') {
      allowPath = args[++i];
    } else {
      dirs.add(a);
    }
  }
  if (dirs.isEmpty) {
    stderr.writeln(
      'usage: dart run tool/check_tokens.dart [--warn] [--allow FILE] DIR...',
    );
    exit(2);
  }
  final scriptDir = File.fromUri(Platform.script).parent.path;
  allowPath ??= '$scriptDir/token_allowlist.txt';
  final allow = <String>[];
  final af = File(allowPath);
  if (af.existsSync()) {
    for (final l in af.readAsLinesSync()) {
      final t = l.trim();
      if (t.isNotEmpty && !t.startsWith('#')) allow.add(t);
    }
  }
  bool skipPath(String p) =>
      p.contains('/.dart_tool/') ||
      p.contains('/build/') ||
      p.endsWith('.g.dart') ||
      p.endsWith('.freezed.dart') ||
      p.contains('/generated/') ||
      allow.any('/$p'.contains);

  var count = 0;
  for (final d in dirs) {
    final root = Directory(d);
    if (!root.existsSync()) {
      stderr.writeln('no such directory: $d');
      exit(2);
    }
    await for (final e in root.list(recursive: true, followLinks: false)) {
      if (e is! File || !e.path.endsWith('.dart')) continue;
      final path = e.path.replaceAll('\\', '/');
      if (skipPath(path)) continue;
      final src = e.readAsStringSync();
      final lines = src.split('\n');
      for (final ln in statusTextLines(src)) {
        if (lines[ln - 1].contains('token-ok')) continue;
        count++;
        stdout.writeln(
          '$path:$ln: plain Text with a raw status color: use BidiText, context.legibleStatus(color) or reevLegibleOn (small status text needs 4.5:1)',
        );
      }
      for (var n = 0; n < lines.length; n++) {
        final line = lines[n];
        final trimmed = line.trimLeft();
        if (trimmed.startsWith('//') || line.contains('token-ok')) continue;
        void flag(String msg) {
          count++;
          stdout.writeln('$path:${n + 1}: $msg');
        }

        for (final m in _durLit.allMatches(line)) {
          flag(
            'Duration ${m.group(1)} ms: use context.motion.fast/base/slow (or ReevMotion.*D); wrap with motion.effective(...) so reduced motion is respected',
          );
        }
        for (final m in _curveLit.allMatches(line)) {
          flag(
            'Curves.${m.group(1)}: use context.motion.curve (ReevMotion.curveOut/curveIn)',
          );
        }
        for (final m in _colorLit.allMatches(line)) {
          final hex = m.group(1)!.toLowerCase();
          final norm = hex.length == 8 ? '0xff${hex.substring(2)}' : hex;
          final hint = _colorHints[hex] ?? _colorHints[norm];
          if (hex == '0x00000000') continue;
          flag(
            'raw color ${m.group(1)}: ${hint ?? "use context.colors.<token> (foreground, card, panel, brand, success, warning, destructive...)"}',
          );
        }
        if (_colorFn.hasMatch(line)) {
          flag(
            'raw Color.from*: use context.colors.<token>; for tints use token.withValues(alpha: x)',
          );
        }
        for (final m in _colorsNamed.allMatches(line)) {
          if (m.group(1) == 'transparent') continue;
          flag('Colors.${m.group(1)}: use context.colors.<token>');
        }
        for (final m in _fontSize.allMatches(line)) {
          final v = double.parse(m.group(1)!);
          final hint = v == v.toInt() ? _fonts[v.toInt()] : null;
          flag(
            'fontSize ${m.group(1)}: ${hint != null ? "context.typography.$hint" : "off-scale; pick a context.typography token"} (copyWith for weight/color)',
          );
        }
        for (final m in _insets.allMatches(line)) {
          for (final nm in _num.allMatches(m.group(2)!)) {
            final v = double.parse(nm.group(1)!);
            final k = v.toInt();
            if (v == k && _spacing.containsKey(k) && k != 0) {
              // On-grid numbers still should use the named token.
              flag('EdgeInsets literal $k: ReevSpacing.${_spacing[k]}');
            } else if (v != 0) {
              flag('EdgeInsets literal ${nm.group(1)}: ${_spaceHint(v)}');
            }
          }
        }
      }
    }
  }
  stdout.writeln(count == 0 ? 'Token lint clean.' : '$count token issue(s).');
  if (count > 0 && !warn) exit(1);
}
