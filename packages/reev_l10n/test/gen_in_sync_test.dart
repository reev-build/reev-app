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
      final gen =
          File('lib/gen/app_localizations_$loc.dart').readAsStringSync();
      final missing = <String>[];
      final stale = <String>[];
      for (final e in arb.entries) {
        if (e.key.startsWith('@')) continue;
        final v = e.value;
        if (v is! String) continue;
        if (!RegExp('(String\\s+get\\s+${e.key}\\b|String\\s+${e.key}\\()')
            .hasMatch(gen)) {
          missing.add(e.key);
          continue;
        }
        if (!v.contains('{') &&
            !v.contains('\n') &&
            !v.contains(r'$') &&
            !v.contains(r'\') &&
            !v.contains('"')) {
          final lit = v.replaceAll("''", "'").replaceAll("'", r"\'");
          if (!gen.contains(lit)) stale.add(e.key);
        }
      }
      expect(missing, isEmpty,
          reason: 'keys in arb but not generated: run flutter gen-l10n');
      expect(stale, isEmpty,
          reason:
              'arb value differs from generated dart: run flutter gen-l10n (check its output for errors)');
    });
  }

  // A method with two or more placeholders takes them POSITIONALLY, in the order the ARB
  // declares them under `@key.placeholders` - which is neither alphabetical nor the order they
  // appear in the sentence. 84 of the 199 multi-placeholder strings here declare them in some
  // other order than the sentence reads, so "Imported {imported}, skipped {skipped}, failed
  // {failed}" is `(failed, imported, skipped)` and a caller reading the sentence transposes the
  // counts with no analyzer complaint. That shipped once, in the Migration result line; a widget
  // test caught it, not the compiler.
  //
  // Two things are checked here, both static because there is no reflection to call 199
  // generated methods by name:
  //  1. the generated parameter list is the ARB declaration order, so a gen-l10n upgrade that
  //     reorders arguments is a red build instead of a quiet transposition at every call site;
  //  2. for strings without a plural, the generated body interpolates each placeholder in the
  //     slot the sentence puts it in - the same mapping a render-with-sentinels test would see,
  //     read off the code that does the rendering.
  for (final loc in ['en', 'ar']) {
    test(
        '$loc multi-placeholder methods keep the generated parameter and slot order',
        () {
      final arb = jsonDecode(File('lib/l10n/app_$loc.arb').readAsStringSync())
          as Map<String, dynamic>;
      final gen =
          File('lib/gen/app_localizations_$loc.dart').readAsStringSync();
      final wrongParams = <String>[];
      final wrongSlots = <String>[];
      var checked = 0;
      var slotsChecked = 0;
      for (final e in arb.entries) {
        if (e.key.startsWith('@')) continue;
        final message = e.value;
        if (message is! String) continue;
        final placeholders =
            (arb['@${e.key}'] as Map?)?['placeholders'] as Map?;
        if (placeholders == null || placeholders.length < 2) continue;
        checked++;
        final declared = placeholders.keys.toList();
        final body =
            RegExp('String\\s+${e.key}\\(([^)]*)\\)\\s*\\{([\\s\\S]*?)\\n  \\}')
                .firstMatch(gen);
        if (body == null) {
          wrongParams.add('${e.key}: no generated method');
          continue;
        }
        final params = [
          for (final part in body.group(2 - 1)!.split(','))
            if (part.trim().isNotEmpty) part.trim().split(RegExp(r'\s+')).last,
        ];
        if (params.join(',') != declared.join(',')) {
          wrongParams
              .add('${e.key}: generated ($params) vs declared ($declared)');
        }
        if (message.contains('plural')) continue;
        slotsChecked++;
        final appears = <String>[];
        for (final m in RegExp(r'\{(\w+)').allMatches(message)) {
          if (declared.contains(m.group(1)) && !appears.contains(m.group(1))) {
            appears.add(m.group(1)!);
          }
        }
        final interpolated = <String>[];
        for (final m in RegExp(r'\$\{?(\w+)').allMatches(body.group(2)!)) {
          if (declared.contains(m.group(1)) &&
              !interpolated.contains(m.group(1))) {
            interpolated.add(m.group(1)!);
          }
        }
        if (interpolated.join(',') != appears.join(',')) {
          wrongSlots.add(
              '${e.key}: body interpolates ($interpolated) vs sentence reads ($appears)');
        }
      }
      expect(checked, greaterThan(0),
          reason: 'no multi-placeholder strings found to check');
      expect(slotsChecked, greaterThan(0),
          reason: 'no non-plural multi-placeholder strings found');
      expect(wrongParams, isEmpty,
          reason: 'generated argument order drifted from the ARB declaration');
      expect(wrongSlots, isEmpty,
          reason:
              'generated body interpolates a placeholder into the wrong slot');
    });
  }
}
