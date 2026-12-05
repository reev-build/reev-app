import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// The 2P database block (Remote Database, 2P Mode) on the General page.
///
/// Ahmed's rule, which overrides the reference: the block never disappears.
/// No profile yet is the first-run state (an empty form), and a failed fetch
/// keeps the form and states the failure above it. Nothing underneath it can
/// remove it from the page.
const phone = Size(390, 1400);

Future<void> openGeneral(WidgetTester t, SettingsController c) async {
  await pumpAt(
    t,
    settingsApp(
      section: SettingsSectionId.general,
      controller: c,
      env: const SettingsEnv(isDesktop: false),
    ),
    phone,
  );
  await t.pumpAndSettle();
}

Future<void> scrollTo(WidgetTester t, Finder f) async {
  await t.dragUntilVisible(
    f,
    find.byType(Scrollable).first,
    const Offset(0, -300),
  );
  await t.pumpAndSettle();
}

void main() {
  testWidgets('no profile yet: the empty form is on General', (t) async {
    final c = SettingsController.fixture()
      ..dbProfile = null
      ..dbProfileLoad = const LoadState(LoadPhase.ready);
    await openGeneral(t, c);
    await scrollTo(t, find.byKey(const Key('db-save')));
    expect(find.text('Remote Database (2P Mode)'), findsOneWidget);
    expect(find.byKey(const Key('db-host')), findsOneWidget);
    expect(find.byKey(const Key('db-port')), findsOneWidget);
    expect(find.byKey(const Key('db-user')), findsOneWidget);
    expect(find.byKey(const Key('db-password')), findsOneWidget);
    expect(find.byKey(const Key('db-database')), findsOneWidget);
    expect(find.byKey(const Key('db-prompt')), findsOneWidget);
    expect(find.byKey(const Key('db-save')), findsOneWidget);
    // Port defaults to the reference's 1433 (the field's own hint is 1433
    // too, so both the value and the hint match).
    expect(find.text('1433'), findsWidgets);
    // No failure to report.
    expect(find.text('Retry'), findsNothing);
  });

  testWidgets('failed fetch: the form stays and the failure is on it', (
    t,
  ) async {
    final c = SettingsController.fixture()
      ..dbProfile = null
      ..dbProfileLoad = const LoadState(
        LoadPhase.error,
        error: 'host/db-profile/get: unknown channel',
      );
    await openGeneral(t, c);
    final message = find.text('host/db-profile/get: unknown channel');
    await scrollTo(t, message);
    expect(message, findsOneWidget);
    expect(find.text('Retry'), findsOneWidget);
    // The form is still there, so the failure is recoverable in place.
    await scrollTo(t, find.byKey(const Key('db-save')));
    expect(find.byKey(const Key('db-host')), findsOneWidget);
    expect(find.byKey(const Key('db-save')), findsOneWidget);
  });

  testWidgets('a saved profile fills the fields', (t) async {
    final c = SettingsController.fixture()
      ..dbProfile = DbProfileBundle.fromJson(const {
        'profile': {
          'host': 'sql.corp.test',
          'port': 1444,
          'username': 'sa',
          'database': 'sales',
          'encrypt': false,
        },
        'systemPrompt': 'Orders live in dbo.Orders',
        'availability': {'secretReady': true, 'available': true},
      })
      ..dbProfileLoad = const LoadState(LoadPhase.ready);
    await openGeneral(t, c);
    await scrollTo(t, find.byKey(const Key('db-save')));
    expect(find.text('sql.corp.test'), findsOneWidget);
    expect(find.text('1444'), findsOneWidget);
    expect(find.text('sales'), findsOneWidget);
  });
}
