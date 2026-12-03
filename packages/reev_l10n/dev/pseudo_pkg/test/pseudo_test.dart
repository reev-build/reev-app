import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:flutter_test/flutter_test.dart';
// Relative import on purpose: this nested dev package gets no `pub get` in CI,
// so a package:self URI never resolves there and fails `flutter analyze`.
// package:material_ui is NOT used here for the same reason: reev_l10n's
// package_config (the one the analyzer sees for this nested package) does not
// include it, so any material_ui import is an unresolvable URI in CI.
import '../lib/gen/pseudo_localizations.dart';

void main() {
  test('pseudo locales exist', () {
    final tags = ReevPseudoL10n.supportedLocales.map((l) => l.toString()).toSet();
    expect(tags, containsAll({'en', 'en_XA', 'ar_XB'}));
  });

  testWidgets('ar_XB renders RTL with isolates and 6 plural categories', (t) async {
    late ReevPseudoL10n l;
    await t.pumpWidget(MaterialApp(
      locale: const Locale('ar', 'XB'),
      supportedLocales: const [Locale('ar', 'XB')],
      localizationsDelegates: const [
        ReevPseudoL10n.delegate,
        ...GlobalMaterialLocalizations.delegates,
      ],
      home: Builder(builder: (c) {
        l = ReevPseudoL10n.of(c);
        return Text(l.notificationCommand('git status'));
      }),
    ));
    expect(Directionality.of(t.element(find.byType(Text))), TextDirection.rtl);
    expect(l.notificationCommand('x'), contains('\u2068x\u2069'));
    expect({for (final n in [0, 1, 2, 3, 11, 100]) l.chatCodeComments(n)}.length, greaterThan(1));
  });

  test('en_XA is longer than English and keeps placeholders', () async {
    final xa = await ReevPseudoL10n.delegate.load(const Locale('en', 'XA'));
    final en = await ReevPseudoL10n.delegate.load(const Locale('en'));
    expect(xa.commonMinutesAgo(5).length, greaterThan(en.commonMinutesAgo(5).length));
    expect(xa.commonMinutesAgo(5), contains('5'));
    expect(xa.notificationCommand('git status'), contains('git status'));
    expect(xa.notificationCommand('git status'), startsWith('['));
  });
}
