import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/src/screens/screen_strings.dart';

/// [ScreenStrings.t] returns the key itself when it is not in the dispatch
/// table, so a typo renders its own name on screen and nothing fails. These
/// tests make that fail the build instead.
void main() {
  test('every literal t() key in lib resolves through the dispatch', () {
    // Literal keys only. A key held in a variable is invisible to this scan,
    // so keep t() call sites on literals; the count assertion below protects
    // that.
    final call = RegExp(r"\.t\(\s*'([A-Za-z0-9_.]+)'");
    final missing = <String>[];
    final skipped = <String>[];
    var literals = 0;

    for (final entity in Directory('lib').listSync(recursive: true)) {
      if (entity is! File || !entity.path.endsWith('.dart')) continue;
      final source = entity.readAsStringSync();
      // Files that use PaneStrings (lib/src/l10n/strings.dart) call t() on
      // that class, not on ScreenStrings. PaneStrings is a second
      // hand-maintained map - ~552 English keys with the Arabic written
      // inline next to them - and it is not what this guard covers. It is
      // the same drift surface this file's move removed from
      // screen_strings.dart, so the skip list is a ratchet: when PaneStrings
      // moves to the catalog, this list must shrink to nothing.
      if (source.contains('l10n/strings.dart')) {
        skipped.add(entity.path);
        continue;
      }
      for (final m in call.allMatches(source)) {
        literals++;
        final key = m.group(1)!;
        if (!ScreenStrings.keys.contains(key)) {
          missing.add('${entity.path}: $key');
        }
      }
    }

    // A scan that silently stops matching is not a guard.
    expect(literals, greaterThan(60),
        reason: 'the t() literal scan found only $literals ScreenStrings '
            'call sites');
    expect(missing, isEmpty,
        reason: 't() keys with no dispatch entry:\n${missing.join('\n')}');
    expect(skipped.length, lessThanOrEqualTo(40),
        reason: 'a new file started using PaneStrings; if the move to the '
            'catalog is happening, lower this ratchet with it. Skipped:\n'
            '${skipped.join('\n')}');
  });

  test('an unknown key renders itself, which is why the guard above exists',
      () {
    final s = ScreenStrings('ar');
    expect(s.t('noSuchKeyAnywhere'), 'noSuchKeyAnywhere');
  });
}
