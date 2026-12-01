/// Unicode bidi isolates for Latin values (paths, commands, models, versions)
/// embedded in Arabic text. ICU placeholders get NO automatic isolation.
library;

const String fsi = '\u2068'; // First Strong Isolate
const String pdi = '\u2069'; // Pop Directional Isolate

/// Wrap [value] so it keeps its own direction inside surrounding text.
/// Idempotent: an already isolated string is returned unchanged.
String isolate(Object? value) {
  final s = value?.toString() ?? '';
  if (s.isEmpty) return s;
  if (s.startsWith(fsi) && s.endsWith(pdi)) return s;
  return '$fsi$s$pdi';
}

/// Isolate every item (e.g. `paths.map(isolate)`) and join with [separator].
String isolateJoin(Iterable<Object?> values, [String separator = ', ']) =>
    values.map(isolate).join(separator);

/// Strip isolate marks (for clipboard copy, search, logs, tests).
String stripIsolates(String s) => s.replaceAll(fsi, '').replaceAll(pdi, '');

extension BidiString on String {
  String get isolated => isolate(this);
  String get withoutIsolates => stripIsolates(this);
}
