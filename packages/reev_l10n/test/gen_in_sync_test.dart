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

  // A method with two or more placeholders takes them POSITIONALLY, in the order the template
  // ARB declares them under `@key.placeholders` - which is neither alphabetical nor the order
  // they appear in the sentence. 84 of the 199 multi-placeholder strings here declare them in
  // some other order than the sentence reads, so "Imported {imported}, skipped {skipped}, failed
  // {failed}" is `(failed, imported, skipped)` and a caller reading the sentence transposes the
  // counts with no analyzer complaint. That shipped once, in the Migration result line; a widget
  // test caught it, not the compiler.
  //
  // The declaration order is read from app_en.arb for every locale: it is the template, and
  // gen-l10n builds each locale's signature from it. app_ar.arb carries @-metadata for 7 keys
  // only, so reading it per locale would have checked almost nothing while still passing.
  //
  // Both counts are exact rather than floors. A floor cannot notice its own coverage collapsing:
  // if a selector change left this matching one string it would still pass. Counted over the
  // template's 7,704 keys as those whose `@key.placeholders` has two or more entries: 207
  // multi-placeholder strings, 183 of them without an ICU plural. Adding or removing one moves
  // this number on purpose - update it in the same change and name the string. The move to
  // 206/182 was settingsPersonalizationSaveNotLanded ({stored}, {sent}) and
  // settingsPersonalizationSizeCount ({used}, {limit}), 2026-12-10. The move to 207/183 is
  // settingsProjectsRemoveDescription ({name}, {sessions}), the Projects section's confirm
  // sentence, same day: linux-gates 48458815873 reported both walks one ahead of both constants
  // and nothing else, which is what a two-placeholder string with no plural looks like.
  const multiPlaceholderStrings = 207;
  const nonPluralMultiPlaceholderStrings = 183;
  final template = jsonDecode(File('lib/l10n/app_en.arb').readAsStringSync())
      as Map<String, dynamic>;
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
      for (final e in template.entries) {
        if (e.key.startsWith('@')) continue;
        final message = arb[e.key];
        if (message is! String) continue;
        final placeholders =
            (template['@${e.key}'] as Map?)?['placeholders'] as Map?;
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
          for (final part in body.group(1)!.split(','))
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
      // Both counts in one assertion. As two expects the first throw hid the second: on
      // 2026-12-10 linux-gates 48443497600 reported "206 of 204" and said nothing about the
      // non-plural constant, so the second stale number only surfaced on the next run. A
      // census file with several constants reports all of them in one failure.
      final census = <String>[
        if (checked != multiPlaceholderStrings)
          'multi-placeholder strings: the walk covered $checked, the census says '
              '$multiPlaceholderStrings (a selector change shrank it, or a string was added)',
        if (slotsChecked != nonPluralMultiPlaceholderStrings)
          'non-plural multi-placeholder strings: the walk covered $slotsChecked, the census '
              'says $nonPluralMultiPlaceholderStrings',
      ];
      expect(census, isEmpty,
          reason: 'the census constants and the walk disagree on '
              '${census.length} count(s):\n  ${census.join('\n  ')}');
      expect(wrongParams, isEmpty,
          reason: 'generated argument order drifted from the ARB declaration');
      expect(wrongSlots, isEmpty,
          reason:
              'generated body interpolates a placeholder into the wrong slot');
    });
  }
}
