import 'package:material_ui/material_ui.dart' show MaterialApp;
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'package:reev_settings/src/sections/db_profile_section.dart'
    show kDbProfileClientValidation;

import 'harness.dart';

const phone = Size(390, 844);

DbProfileBundle bundle({
  bool visible = true,
  bool available = false,
  bool secretReady = false,
  DbLastTest? lastTest,
  bool withProfile = true,
}) => DbProfileBundle(
  profile: withProfile
      ? const DbProfile(
          host: 'sql.corp.test',
          port: 1433,
          username: 'sa',
          database: 'sales',
        )
      : null,
  systemPrompt: 'Orders table is dbo.Orders',
  availability: DbAvailability(
    profileFile: withProfile,
    secretReady: secretReady,
    available: available,
    visible: visible,
  ),
  lastTest: lastTest,
);

SettingsController ctl(DbProfileBundle? b) {
  final c = SettingsController.fixture();
  c.dbProfile = b;
  return c;
}

Future<void> open(
  WidgetTester t,
  SettingsController c, {
  bool rtl = false,
  Size size = phone,
}) async {
  await pumpAt(
    t,
    settingsApp(
      section: SettingsSectionId.general,
      controller: c,
      rtl: rtl,
      // The auto-resolution row draws only when the route exists (a control with nowhere to write is
      // not a control), and this page has to be the page a person with a hub sees. Without the stub
      // the General section is one row shorter, `dragUntilVisible` below lands at a different offset,
      // and the master's header edge moves by a couple of pixels - which is not the screen.
      env: SettingsEnv(
        askAutoResolutionWire: (enabled) async =>
            const AskAutoResolutionValue(enabled: true, isDefault: false),
      ),
    ),
    size,
  );
  await t.dragUntilVisible(
    find.byKey(const Key('db-save')),
    find.byType(Scrollable).first,
    const Offset(0, -300),
  );
  await t.pumpAndSettle();
}

void main() {
  test('bundle mapping never carries a password and tolerates null profile', () {
    final b = DbProfileBundle.fromJson({
      'profile': null,
      'systemPrompt': '',
      'availability': {
        'profileFile': false,
        'secretReady': false,
        'available': false,
        'visible': true,
      },
      'lastTest': {
        'ok': true,
        'latencyMs': 12,
        'serverVersion': '16.0',
        'at': 't',
      },
    });
    expect(b.profile, isNull);
    expect(b.availability.visible, isTrue);
    expect(b.lastTest!.latencyMs, 12);
    expect(DbProfileBundle.fromJson(null).availability.visible, isFalse);
  });

  // Contract change (Ahmed, 22:17): the block never disappears. No bundle is
  // the first-run state - an empty form he can type into - and it used to be
  // hidden here, which is why 2P mode was unreachable on his device.
  testWidgets('renders the empty form before any bundle loads', (t) async {
    final c2 = ctl(null);
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.general,
        controller: c2,
        env: const SettingsEnv(),
      ),
      phone,
    );
    await t.dragUntilVisible(
      find.byKey(const Key('db-save')),
      find.byType(Scrollable).first,
      const Offset(0, -300),
    );
    expect(find.byKey(const Key('db-save')), findsOneWidget);
    expect(find.text('Remote Database (2P Mode)'), findsOneWidget);
    expect(find.byKey(const Key('db-host')), findsOneWidget);
  });

  testWidgets('validation blocks save and test, nothing reaches the hook', (
    t,
  ) async {
    if (!kDbProfileClientValidation) return;
    final c = ctl(bundle(withProfile: false));
    var saves = 0, tests = 0;
    c.onDbProfileSave = (d) async {
      saves++;
      return (error: null, bundle: null);
    };
    c.onDbProfileTest = (d) async {
      tests++;
      return (error: null, test: null);
    };
    await open(t, c);
    await t.tap(find.byKey(const Key('db-save')));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('db-validation')), findsOneWidget);
    await t.tap(find.byKey(const Key('db-test')));
    await t.pumpAndSettle();
    expect(saves + tests, 0);
    // Bad port still invalid even with the other fields filled.
    await t.enterText(find.byKey(const Key('db-host')), 'h');
    await t.enterText(find.byKey(const Key('db-user')), 'u');
    await t.enterText(find.byKey(const Key('db-database')), 'd');
    await t.enterText(find.byKey(const Key('db-port')), '70000');
    await t.tap(find.byKey(const Key('db-save')));
    await t.pumpAndSettle();
    expect(saves, 0);
    expect(find.byKey(const Key('db-validation')), findsOneWidget);
  });

  testWidgets('without client validation the raw form reaches the hook', (
    t,
  ) async {
    if (kDbProfileClientValidation) return;
    final c = ctl(bundle(withProfile: false));
    DbProfileDraft? got;
    c.onDbProfileSave = (d) async {
      got = d;
      return (error: 'server says no', bundle: null);
    };
    await open(t, c);
    await t.enterText(find.byKey(const Key('db-port')), 'abc');
    await t.tap(find.byKey(const Key('db-save')));
    await t.pumpAndSettle();
    expect(got, isNotNull);
    expect(got!.host, '');
    expect(got!.port, 1433); // reference: Number(port) || 1433
    expect(find.byKey(const Key('db-validation')), findsNothing);
    // Server error is shown as-is.
    expect(t.widget<Text>(find.byKey(const Key('db-save-result'))).data,
        'server says no');
  });

  testWidgets('save reaches the hook with the draft; password never shown', (
    t,
  ) async {
    final c = ctl(bundle());
    DbProfileDraft? got;
    c.onDbProfileSave = (d) async {
      got = d;
      return (error: null, bundle: bundle(secretReady: true, available: true));
    };
    await open(t, c);
    // Stored profile loaded, password field empty and obscured.
    expect(find.text('sql.corp.test'), findsOneWidget);
    expect(find.byKey(const Key('db-password-missing')), findsOneWidget);
    await t.enterText(find.byKey(const Key('db-password')), 's3cret-pw');
    await t.pump();
    final pw = t.widget<EditableText>(
      find.descendant(
        of: find.byKey(const Key('db-password')),
        matching: find.byType(EditableText),
      ),
    );
    expect(pw.obscureText, isTrue);
    await t.tap(find.byKey(const Key('db-save')));
    await t.pumpAndSettle();
    expect(got!.host, 'sql.corp.test');
    expect(got!.port, 1433);
    expect(got!.password, 's3cret-pw');
    expect(got!.encrypt, isTrue);
    expect(got!.systemPrompt, 'Orders table is dbo.Orders');
    // After save the typed password is gone from the UI and the missing
    // hint disappears (secretReady).
    expect(find.text('s3cret-pw'), findsNothing);
    expect(find.byKey(const Key('db-password-missing')), findsNothing);
    expect(find.byKey(const Key('db-save-result')), findsOneWidget);
  });

  testWidgets('blank password is sent blank (hub keeps the secret)', (t) async {
    final c = ctl(bundle(secretReady: true, available: true));
    DbProfileDraft? got;
    c.onDbProfileSave = (d) async {
      got = d;
      return (error: null, bundle: null);
    };
    await open(t, c);
    expect(find.byKey(const Key('db-password-missing')), findsNothing);
    await t.tap(find.byKey(const Key('db-save')));
    await t.pumpAndSettle();
    expect(got!.password, '');
  });

  testWidgets('test result line: ok with latency and version, then error', (
    t,
  ) async {
    final c = ctl(bundle(secretReady: true));
    var n = 0;
    c.onDbProfileTest = (d) async {
      n++;
      return n == 1
          ? (
              error: null,
              test: const DbLastTest(
                ok: true,
                latencyMs: 42,
                serverVersion: '16.0.1000',
              ),
            )
          : (
              error: null,
              test: const DbLastTest(ok: false, error: 'Login failed'),
            );
    };
    await open(t, c);
    await t.tap(find.byKey(const Key('db-test')));
    await t.pumpAndSettle();
    final ok = t.widget<Text>(find.byKey(const Key('db-test-result'))).data!;
    expect(ok, contains('42'));
    expect(ok, contains('16.0.1000'));
    await t.tap(find.byKey(const Key('db-test')));
    await t.pumpAndSettle();
    final bad = t.widget<Text>(find.byKey(const Key('db-test-result'))).data!;
    expect(bad, contains('Login failed'));
  });

  testWidgets('a refreshed bundle never overwrites unsaved edits', (t) async {
    final c = ctl(bundle());
    await open(t, c);
    await t.enterText(find.byKey(const Key('db-host')), 'typing.example');
    await t.enterText(find.byKey(const Key('db-password')), 'pw1');
    // Hub pushes a new bundle (test invalidation / onDidChange).
    c.update((x) => x.dbProfile = bundle(secretReady: true, available: true));
    await t.pumpAndSettle();
    expect(find.text('typing.example'), findsOneWidget);
    expect(find.text('sql.corp.test'), findsNothing);
    // Secret-ready mark now shows; typed password is still there.
    expect(find.byKey(const Key('db-secret-ready')), findsOneWidget);
    expect(find.byKey(const Key('db-password-missing')), findsNothing);
    final pw = t.widget<EditableText>(find.descendant(
        of: find.byKey(const Key('db-password')),
        matching: find.byType(EditableText)));
    expect(pw.controller.text, 'pw1');
  });

  testWidgets('clear calls the hook and resets the form', (t) async {
    final c = ctl(bundle(secretReady: true, available: true));
    var cleared = 0;
    c.onDbProfileClear = () async {
      cleared++;
      return null;
    };
    await open(t, c);
    await t.tap(find.byKey(const Key('db-clear')));
    await t.pumpAndSettle();
    expect(cleared, 1);
    expect(find.text('sql.corp.test'), findsNothing);
  });

  for (final rtl in [false, true]) {
    testWidgets('golden 390 dark ${rtl ? 'ar' : 'en'}', (t) async {
      final c = ctl(
        bundle(
          secretReady: true,
          available: true,
          lastTest: const DbLastTest(
            ok: true,
            latencyMs: 42,
            serverVersion: '16.0.1000',
          ),
        ),
      );
      c.onDbProfileSave = (d) async => (error: null, bundle: null);
      c.onDbProfileTest = (d) async => (error: null, test: null);
      c.onDbProfileClear = () async => null;
      await open(t, c, rtl: rtl, size: const Size(390, 1500));
      expect(realException(t), isNull);
      await expectLater(
        find.byType(MaterialApp).first,
        matchesGoldenFile('goldens/db_profile_${rtl ? 'ar' : 'en'}_dark_390.png'),
      );
    });
  }
}
