/// Port of shared/src/gen-ui/contract.ts: wire constants, the strict
/// reference/path schemas, widget-state validation (JSON only, 16 KiB),
/// scope/state keys, and the bounded model-context build/strip helpers.
library;

import 'dart:convert';

/// Strict JSON decode (JSON.parse semantics) for directive/marker payloads
/// and the strip re-validation.
Object? parseJsonLiteral(String source) => jsonDecode(source);

const genUiHtmlMaxBytes = 5000000;
const genUiStateMaxBytes = 16 * 1024;
const genUiStateMaxEntries = 100;
const genUiContextMaxBytes = 64 * 1024;
const genUiGlobalsEvent = 'zcode:set_globals';
const genUiStateContextKey = 'zcode/genUiState';
const genUiTweakContextKey = 'zcode/genUiTweaks';
const genUiStyleContextKey = 'zcode/genUiStyles';
const genUiStateMethod = 'zcode/gen-ui/state';
const genUiFollowUpMethod = 'zcode/gen-ui/follow-up';
const genUiTweakMethod = 'zcode/gen-ui/tweak';
const genUiPresentationMethod = 'zcode/gen-ui/presentation';

const genUiStaticDomains = [
  'cdnjs.cloudflare.com',
  'esm.sh',
  'cdn.jsdelivr.net',
  'unpkg.com',
  'fonts.googleapis.com',
  'fonts.gstatic.com',
  'fonts.bunny.net',
];

final _basenamePattern = RegExp(r'^[a-z0-9]+(?:-[a-z0-9]+)*\.html$');
final _absolutePattern = RegExp(r'^(?:/|[A-Za-z]:[\\/]|\\\\)');

/// Wire-format check (genUiPathSchema). The executor owns normalization and
/// filesystem authorization.
bool isValidGenUiPath(String path) {
  if (path.isEmpty || path.length > 4096) return false;
  if (path.contains('\0') || path.contains('\r') || path.contains('\n')) {
    return false;
  }
  final segments = path.split(RegExp(r'[\\/]'));
  return _absolutePattern.hasMatch(path) &&
      !segments.contains('..') &&
      _basenamePattern.hasMatch(segments.last);
}

class GenUiReference {
  const GenUiReference({required this.path, this.title, this.mode});

  final String path;
  final String? title;

  /// Only 'wide' is valid; any other value fails validation.
  final String? mode;

  /// Strict schema: unknown keys, bad path, title > 250, mode != 'wide' all
  /// throw a [FormatException].
  static GenUiReference parse(Object? raw) {
    if (raw is! Map) throw const FormatException('reference must be an object');
    for (final key in raw.keys) {
      if (key != 'path' && key != 'title' && key != 'mode') {
        throw FormatException('unknown key: $key');
      }
    }
    final path = raw['path'];
    if (path is! String || !isValidGenUiPath(path)) {
      throw const FormatException('invalid path');
    }
    final title = raw['title'];
    if (title != null && (title is! String || title.length > 250)) {
      throw const FormatException('invalid title');
    }
    final mode = raw['mode'];
    if (mode != null && mode != 'wide') {
      throw const FormatException('invalid mode');
    }
    return GenUiReference(
        path: path, title: title as String?, mode: mode as String?);
  }

  Map<String, Object?> toJson() => {
        'path': path,
        if (title != null) 'title': title,
        if (mode != null) 'mode': mode
      };

  @override
  bool operator ==(Object other) =>
      other is GenUiReference &&
      other.path == path &&
      other.title == title &&
      other.mode == mode;

  @override
  int get hashCode => Object.hash(path, title, mode);
}

class GenUiScope {
  const GenUiScope({
    required this.workspacePath,
    this.workspaceIdentity,
    required this.sessionId,
  });
  final String workspacePath;
  final String? workspaceIdentity;
  final String sessionId;

  bool get isValid =>
      workspacePath.isNotEmpty &&
      workspacePath.length <= 4096 &&
      (workspaceIdentity == null || workspaceIdentity!.length <= 4096) &&
      sessionId.isNotEmpty &&
      sessionId.length <= 512;
}

class GenUiStateTarget extends GenUiScope {
  const GenUiStateTarget({
    required super.workspacePath,
    super.workspaceIdentity,
    required super.sessionId,
    required this.path,
  });
  final String path;

  bool get isTargetValid => isValid && isValidGenUiPath(path);
}

String buildGenUiScopeKey(GenUiScope scope) {
  final identity = scope.workspaceIdentity?.trim();
  return _jsonEncode([
    (identity == null || identity.isEmpty) ? scope.workspacePath : identity,
    scope.sessionId
  ]);
}

String buildGenUiStateKey(GenUiStateTarget target) =>
    _jsonEncode([buildGenUiScopeKey(target), target.path]);

String _jsonEncode(Object? value) {
  final buffer = StringBuffer();
  _writeJson(buffer, value);
  return buffer.toString();
}

void _writeJson(StringBuffer out, Object? value) {
  switch (value) {
    case null:
      out.write('null');
    case bool b:
      out.write(b ? 'true' : 'false');
    case int i:
      out.write(i);
    case double d:
      if (!d.isFinite) {
        throw const FormatException(
            'Widget state must contain JSON values only');
      }
      out.write(d == d.roundToDouble() && d.abs() < 1e21 ? d.toInt() : d);
    case String s:
      out.write(_jsonString(s));
    case List list:
      out.write('[');
      for (var i = 0; i < list.length; i++) {
        if (i > 0) out.write(',');
        _writeJson(out, list[i]);
      }
      out.write(']');
    case Map map:
      out.write('{');
      var first = true;
      for (final entry in map.entries) {
        final key = entry.key;
        if (key is! String) {
          throw const FormatException(
              'Widget state must contain JSON values only');
        }
        if (!first) out.write(',');
        first = false;
        out.write(_jsonString(key));
        out.write(':');
        _writeJson(out, entry.value);
      }
      out.write('}');
    default:
      throw const FormatException('Widget state must contain JSON values only');
  }
}

String _jsonString(String value) {
  final out = StringBuffer('"');
  for (final unit in value.codeUnits) {
    switch (unit) {
      case 0x22:
        out.write(r'\"');
      case 0x5C:
        out.write(r'\\');
      case 0x08:
        out.write(r'\b');
      case 0x0C:
        out.write(r'\f');
      case 0x0A:
        out.write(r'\n');
      case 0x0D:
        out.write(r'\r');
      case 0x09:
        out.write(r'\t');
      default:
        if (unit < 0x20) {
          out.write('\\u${unit.toRadixString(16).padLeft(4, '0')}');
        } else {
          out.writeCharCode(unit);
        }
    }
  }
  out.write('"');
  return out.toString();
}

/// Validated widget state (genUiWidgetStateSchema): JSON values only, both
/// keys present after defaults, serialized size <= 16 KiB.
class GenUiWidgetState {
  const GenUiWidgetState({this.modelContent, this.privateContent});
  final Object? modelContent;
  final Object? privateContent;

  static GenUiWidgetState parse(Object? raw) {
    if (raw is! Map) throw const FormatException('state must be an object');
    for (final key in raw.keys) {
      if (key != 'modelContent' && key != 'privateContent') {
        throw FormatException('unknown key: $key');
      }
    }
    final state = GenUiWidgetState(
      modelContent: raw['modelContent'],
      privateContent: raw['privateContent'],
    );
    // JSON-only values + 16 KiB cap, checked on the serialized form.
    final serialized = _jsonEncode(state.toJson());
    if (serialized.length > genUiStateMaxBytes) {
      throw const FormatException('Widget state exceeds 16 KiB');
    }
    return state;
  }

  Map<String, Object?> toJson() =>
      {'modelContent': modelContent, 'privateContent': privateContent};
}

class GenUiFollowUp {
  const GenUiFollowUp({required this.prompt, this.title});
  final String prompt;
  final String? title;

  static GenUiFollowUp parse(Object? raw) {
    if (raw is! Map) throw const FormatException('follow-up must be an object');
    for (final key in raw.keys) {
      if (key != 'prompt' && key != 'title') {
        throw FormatException('unknown key: $key');
      }
    }
    final prompt = raw['prompt'];
    if (prompt is! String ||
        prompt.trim().isEmpty ||
        prompt.length > 64 * 1024) {
      throw const FormatException('invalid prompt');
    }
    final title = raw['title'];
    if (title != null && (title is! String || title.length > 250)) {
      throw const FormatException('invalid title');
    }
    return GenUiFollowUp(prompt: prompt, title: title as String?);
  }
}

final _styleVariablePattern = RegExp(r'^--gen-ui-[a-z-]+$');

/// genUiStyleVariablesSchema: only `--gen-ui-*` string variables pass.
Map<String, String> parseGenUiStyleVariables(Object? raw) {
  if (raw is! Map) throw const FormatException('style variables must be a map');
  final out = <String, String>{};
  for (final entry in raw.entries) {
    final key = entry.key;
    final value = entry.value;
    if (key is! String ||
        !_styleVariablePattern.hasMatch(key) ||
        value is! String) {
      throw FormatException('invalid style variable: $key');
    }
    out[key] = value;
  }
  return out;
}

class GenUiStateEntry {
  const GenUiStateEntry({required this.path, required this.state});
  final String path;
  final GenUiWidgetState state;
}

/// buildGenUiModelContext: sorted by path, <=100 entries, <=64 KiB, only
/// entries with non-null modelContent, '<' escaped as ‹.
String buildGenUiModelContext(List<GenUiStateEntry> entries) {
  final sorted = [...entries]..sort((a, b) => a.path.compareTo(b.path));
  final selected = <Map<String, Object?>>[];
  for (final entry in sorted.take(genUiStateMaxEntries)) {
    final GenUiWidgetState state;
    try {
      state = GenUiWidgetState.parse(entry.state.toJson());
    } on FormatException {
      continue;
    }
    if (state.modelContent == null) continue;
    final next = {'path': entry.path, 'state': state.modelContent};
    if (_jsonEncode([...selected, next]).length > genUiContextMaxBytes) break;
    selected.add(next);
  }
  if (selected.isEmpty) return '';
  return '<untrusted_gen_ui_state>\n'
      '${_jsonEncode(selected).replaceAll('<', r'‹')}'
      '\n</untrusted_gen_ui_state>';
}

final _contextBlockPattern = RegExp(
  r'\n\n<untrusted_gen_ui_state>\n([^]*?)\n</untrusted_gen_ui_state>\s*$',
);

/// stripGenUiModelContext: removes the trailing context block only when its
/// payload re-validates (bounded entry list of {path, state}).
String stripGenUiModelContext(String content) {
  final match = _contextBlockPattern.firstMatch(content);
  if (match == null) return content;
  try {
    final decoded = parseJsonLiteral(match.group(1)!);
    if (decoded is! List || decoded.length > genUiStateMaxEntries) {
      return content;
    }
    for (final entry in decoded) {
      if (entry is! Map) return content;
      for (final key in entry.keys) {
        if (key != 'path' && key != 'state') return content;
      }
      final path = entry['path'];
      if (path is! String || !isValidGenUiPath(path)) return content;
      if (!entry.containsKey('state')) return content;
    }
    return content.substring(0, match.start);
  } catch (_) {
    return content;
  }
}
