// Every display shape the engine can send has to have a case in
// ToolDisplay.decode, and every case has to be a shape the engine can send.
//
// The kinds are read from the validators that define them, not written here: a
// hand list drifts, and the failure this guards against is silent by nature -
// an unmatched kind returns null, an unmatched key reads an empty string, and
// nobody reports an empty second line. Eight of the sixteen shapes were in that
// state when this test was written, and two of the cases that did exist spelled
// the kind with a hyphen, so they could never run either.
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

/// The two tables that say which display kinds exist:
/// `validate_tool_call_display` (the row display the app receives) and
/// `member_keys` (the share-public members).
const _validatorFile =
    'backend/crates/reev-services/src/conversation_share/tool_display.rs';
const _parserFile = 'packages/reev_tool_cards/lib/src/model.dart';

/// Dart-side aliases that are not wire kinds. Each entry needs a reason; an
/// alias is not a way to silence a mismatch.
const _aliases = <String, String>{
  // `bash` is the Dart parser's older spelling of the bash_output shape; the
  // wire only ever sends bash_output.
  'bash': 'bash_output',
};

String _read(String relative) {
  for (final prefix in ['../../', './', '']) {
    final f = File('$prefix$relative');
    if (f.existsSync()) return f.readAsStringSync();
  }
  throw StateError('cannot find $relative from ${Directory.current.path}');
}

/// Kinds from `validate_tool_call_display`'s match arms and from `member_keys`.
Set<String> wireKinds() {
  final src = _read(_validatorFile);
  final kinds = <String>{};

  final v = RegExp(
          r'fn validate_tool_call_display.*?match kind \{(.*?)_ => Err\(fail\("kind"\)\)',
          dotAll: true)
      .firstMatch(src);
  if (v == null) {
    throw StateError('validate_tool_call_display moved - fix this extractor '
        'rather than trusting a test that reads nothing');
  }
  kinds.addAll(RegExp(r'"([a-z0-9_]+)" => validate_')
      .allMatches(v.group(1)!)
      .map((m) => m.group(1)!));

  final m = RegExp(
          r'fn member_keys\(kind: &str\).*?Some\(match kind \{(.*?)_ => return None,',
          dotAll: true)
      .firstMatch(src);
  if (m == null) {
    throw StateError('member_keys moved - fix this extractor');
  }
  kinds.addAll(RegExp(r'"([a-z0-9_]+)" => &?\[')
      .allMatches(m.group(1)!)
      .map((x) => x.group(1)!));
  return kinds;
}

/// The `case '<kind>':` labels in ToolDisplay.decode.
Set<String> dartKinds() {
  final src = _read(_parserFile);
  final body = RegExp(r'static ToolDisplay\? decode\(.*?\n  \}', dotAll: true)
      .firstMatch(src);
  if (body == null) {
    throw StateError('ToolDisplay.decode moved - fix this extractor');
  }
  return RegExp(r"case '([a-z0-9_\-]+)':")
      .allMatches(body.group(0)!)
      .map((m) => m.group(1)!)
      .toSet();
}

void main() {
  test('every display kind the wire can send has a Dart case', () {
    final missing = wireKinds().difference(dartKinds()).toList()..sort();
    expect(missing, isEmpty,
        reason: 'these kinds are validated by the engine and have no case in '
            'ToolDisplay.decode, so their display is dropped and the card falls '
            'back to whatever it can read off the row:\n${missing.join('\n')}');
  });

  test('every Dart case is a display kind the wire can send', () {
    final known = wireKinds();
    final orphans = dartKinds()
        .where((k) => !known.contains(_aliases[k] ?? k))
        .toList()
      ..sort();
    expect(orphans, isEmpty,
        reason: 'these cases never run because no validator accepts the kind - '
            'usually a hyphen where the wire has an underscore:\n'
            '${orphans.join('\n')}');
  });
}
