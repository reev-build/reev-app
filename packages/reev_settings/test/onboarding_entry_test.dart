import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// The Onboard entry is the reference's manual-open hook for its first-run flow
/// (`OccupationOnboarding`, mounted as an app-level gate in Root.tsx and
/// reopenable by hand from the nav and from General settings). That flow is not
/// mounted in this app, so neither entry may render: a button that swallows the
/// tap, or a "Open onboarding" button that is disabled forever, tells the user
/// the app can do something and then silently refuses. No golden and no parity
/// diff can see the difference between that and a working control.
void main() {
  const desktop = Size(1280, 900);
  const phone = Size(390, 844);

  /// The nav list is a lazy ListView: on phone widths the entry sits past the
  /// fold, so walk to the end before asserting anything about it.
  Future<void> scrollNavToEnd(WidgetTester t) async {
    for (var i = 0; i < 8; i++) {
      await t.drag(find.byType(ListView).first, const Offset(0, -300));
      await t.pumpAndSettle();
    }
  }

  testWidgets('desktop nav: no handler, no entry', (t) async {
    await pumpAt(t, settingsApp(section: SettingsSectionId.appearance), desktop);
    await scrollNavToEnd(t);
    expect(find.text('Onboard'), findsNothing);
  });

  testWidgets('desktop nav: a handler shows the entry and it fires', (
    t,
  ) async {
    var opened = 0;
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.appearance,
        onOnboarding: () => opened++,
      ),
      desktop,
    );
    await scrollNavToEnd(t);
    expect(find.text('Onboard'), findsOneWidget);
    await t.tap(find.text('Onboard'));
    expect(opened, 1);
  });

  testWidgets('phone hub: no handler, no entry', (t) async {
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.general, hub: true),
      phone,
    );
    await scrollNavToEnd(t);
    expect(find.text('Onboard'), findsNothing);
  });

  testWidgets('phone hub: a handler shows the entry and it fires', (t) async {
    var opened = 0;
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.general,
        hub: true,
        onOnboarding: () => opened++,
      ),
      phone,
    );
    await scrollNavToEnd(t);
    expect(find.text('Onboard'), findsOneWidget);
    await t.tap(find.text('Onboard'));
    expect(opened, 1);
  });

  testWidgets('general settings: the permanently disabled row is gone', (
    t,
  ) async {
    // A viewport tall enough that the whole General column builds: absence has
    // to mean "not rendered", not "below the fold".
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.general),
      const Size(1280, 6000),
    );
    expect(find.text('Open onboarding'), findsNothing);
    expect(find.textContaining('Choose your role'), findsNothing);
  });
}
