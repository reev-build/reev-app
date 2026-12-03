import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

/// Fails loudly when `flutter gen-l10n` did not regenerate the dart (it can
/// fail on one bad ICU string and leave the old files, which then ship with
/// green tests). Every arb key must exist in the generated class and every
/// plain (no-placeholder) arb value must appear verbatim in it.
void main() {
  for (final loc in ['en', 'ar']) {
    test('generated app_localizations_$loc.dart matches app_$loc.arb', () {
      final arb = jsonDecode(File('lib/l10n/app_$loc.arb').readAsStringSync())
          as Map<String, dynamic>;
      final gen = File('lib/gen/app_localizations_$loc.dart').readAsStringSync();
      final missing = <String>[];
      final stale = <String>[];
      for (final e in arb.entries) {
        if (e.key.startsWith('@')) continue;
        final v = e.value;
        if (v is! String) continue;
        if (!RegExp('(String\\s+get\\s+${e.key}\\b|String\\s+${e.key}\\()').hasMatch(gen)) {
          missing.add(e.key);
          continue;
        }
        if (!v.contains('{') && !v.contains('\n') && !v.contains(r'$') && !v.contains(r'\') && !v.contains('"')) {
          final lit = v.replaceAll("''", "'").replaceAll("'", r"\'");
          if (!gen.contains(lit)) stale.add(e.key);
        }
      }
      expect(missing, isEmpty, reason: 'keys in arb but not generated: run flutter gen-l10n');
      expect(stale, isEmpty, reason: 'arb value differs from generated dart: run flutter gen-l10n (check its output for errors)');
    });
  }
}
