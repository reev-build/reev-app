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

/// The rule for a compound run: a value together with the neutral sign or
/// separator that only means anything attached to it - `42%`, `3/5`,
/// `--version`, `user@host:port`.
///
/// Isolate the WHOLE run, never its parts. Isolating the parts leaves the
/// separator to the paragraph direction, and in an Arabic paragraph that
/// reverses them: `⁨42⁩%` draws "%42" and `⁨3⁩/⁨5⁩`
/// draws "5/3". Measured in rendered RTL frames, not reasoned about.
///
/// This is the helper for runs built in code. Catalog strings carry the same
/// shape by hand, because ICU substitution cannot call Dart; the rule there is
/// held by `app/test/arabic_bidi_runs_test.dart`, which fails on a string that
/// isolates the parts of a run.
String isolateRun(Object? value) => isolate(value);

/// A percentage as one run: `42` -> `⁨42%⁩`. The sign belongs to the
/// number, so it goes inside the isolate.
String percentRun(Object? value) => isolate('${value ?? ''}%');

/// Strip isolate marks (for clipboard copy, search, logs, tests).
String stripIsolates(String s) => s.replaceAll(fsi, '').replaceAll(pdi, '');

extension BidiString on String {
  String get isolated => isolate(this);
  String get withoutIsolates => stripIsolates(this);
}
