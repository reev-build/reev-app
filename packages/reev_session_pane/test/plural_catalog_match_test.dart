import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/src/l10n/strings.dart';

/// The pane's plural form tables say they are verbatim copies of the catalog's
/// ICU plural messages, and until now nothing checked that. A copy that drifts
/// from its source is the defect this package has already paid for once, so
/// this test reads the ARB files and compares the two, form by form.
///
/// Nothing here says which catalog key a table key maps to: the table key is
/// the catalog key, and the forms are pulled out of the ICU message by parsing
/// it. A hand-written key map would be a third copy and would prove nothing.
const _enArb = '../reev_l10n/lib/l10n/app_en.arb';
const _arArb = '../reev_l10n/lib/l10n/app_ar.arb';

/// Pulls `{cat{text}}` pairs out of a `{count, plural, ...}` message.
Map<String, String>? pluralForms(String message) {
  final plural = message.indexOf('plural,');
  if (plural < 0) return null;
  var i = plural + 'plural,'.length;
  final out = <String, String>{};
  while (i < message.length) {
    while (i < message.length && ' \t\n,'.contains(message[i])) {
      i++;
    }
    final cat = RegExp(r'([a-zA-Z]+)\s*\{').matchAsPrefix(message, i);
    if (cat == null) break;
    i = cat.end;
    var depth = 1;
    final start = i;
    while (i < message.length && depth > 0) {
      if (message[i] == '{') {
        depth++;
      } else if (message[i] == '}') {
        depth--;
      }
      i++;
    }
    out[cat.group(1)!] = message.substring(start, i - 1);
    if (i < message.length && message[i] == '}') break;
  }
  return out;
}

Map<String, dynamic> _load(String path) {
  final file = File(path);
  if (!file.existsSync()) {
    fail('cannot read the catalog at $path (cwd ${Directory.current.path})');
  }
  return json.decode(file.readAsStringSync()) as Map<String, dynamic>;
}

void main() {
  test('every plural form matches the catalog, form by form', () {
    final en = _load(_enArb);
    final ar = _load(_arArb);
    final problems = <String>[];

    void compare(String lang, Map<String, Map<String, String>> table,
        Map<String, dynamic> catalog) {
      for (final entry in table.entries) {
        final key = entry.key;
        final message = catalog[key];
        if (message is! String) {
          problems.add('$lang $key: not in the catalog');
          continue;
        }
        final forms = pluralForms(message);
        if (forms == null) {
          problems.add('$lang $key: the catalog message is not a plural');
          continue;
        }
        for (final f in entry.value.entries) {
          final want = forms[f.key];
          if (want == null) {
            problems.add('$lang $key "${f.key}": the catalog has no such form');
          } else if (want != f.value) {
            problems.add('$lang $key "${f.key}": table "${f.value}" '
                'against catalog "$want"');
          }
        }
        for (final cat in forms.keys) {
          if (!entry.value.containsKey(cat)) {
            problems.add('$lang $key "$cat": the catalog has it, the table '
                'does not');
          }
        }
      }
    }

    compare('en', pluralFormsEn, en);
    compare('ar', pluralFormsAr, ar);

    expect(pluralFormsEn.length, greaterThan(10));
    expect(problems, isEmpty,
        reason: 'plural tables that disagree with the catalog:\n'
            '${problems.join('\n')}');
  });
}
