import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// Two sentences on the 2P database block, both about legibility:
///
/// 1. A certificate failure must not reach the reader as the TLS library's own
///    words. The hub's text says "no usable CA certificates found in the
///    platform trust store", which names neither the cause nor a next step.
/// 2. "Encrypt connection (TLS)" off means encryption without authentication.
///    That downgrade has to be visible where the switch is, not only in the
///    source.
const phone = Size(390, 1400);

DbProfileBundle bundle() => const DbProfileBundle(
  profile: DbProfile(
    host: 'sql.corp.test',
    port: 1433,
    username: 'sa',
    database: 'sales',
  ),
  availability: DbAvailability(profileFile: true, secretReady: true),
);

Future<void> open(WidgetTester t, SettingsController c) async {
  await pumpAt(
    t,
    settingsApp(
      section: SettingsSectionId.general,
      controller: c,
      env: const SettingsEnv(),
    ),
    phone,
  );
  await t.dragUntilVisible(
    find.byKey(const Key('db-save')),
    find.byType(Scrollable).first,
    const Offset(0, -300),
  );
  await t.pumpAndSettle();
}

void main() {
  test('certificate trust failures are told apart from other failures', () {
    // Certificate trust: the sentence is replaced.
    expect(
      isDbCertificateFailure(
        'connection_failed: invalid peer certificate: UnknownIssuer',
      ),
      isTrue,
    );
    expect(
      isDbCertificateFailure(
        'connection_failed: no usable CA certificates found in the platform trust store',
      ),
      isTrue,
    );
    expect(
      isDbCertificateFailure('tls handshake failed: self-signed certificate'),
      isTrue,
    );
    expect(
      isDbCertificateFailure(
        'connection_failed: received fatal alert: HandshakeFailure',
      ),
      isTrue,
    );

    // Everything else keeps the hub's text.
    expect(
      isDbCertificateFailure('connection_failed: Login failed for user sa'),
      isFalse,
    );
    expect(
      isDbCertificateFailure('query_timeout: TCP connect exceeded 15s'),
      isFalse,
    );
    expect(
      isDbCertificateFailure(
        'connection_failed: Connection refused (os error 111)',
      ),
      isFalse,
    );
    expect(
      isDbCertificateFailure('mssql: Invalid object name dbo.Orderz'),
      isFalse,
    );
    expect(isDbCertificateFailure(null), isFalse);
    expect(isDbCertificateFailure(''), isFalse);
  });

  testWidgets(
    'a certificate failure reads as a sentence, not a library string',
    (t) async {
      final c = SettingsController.fixture()
        ..dbProfile = bundle()
        ..dbProfileLoad = const LoadState(LoadPhase.ready);
      c.onDbProfileTest = (d) async => (
        error: null,
        test: const DbLastTest(
          ok: false,
          error: 'connection_failed: invalid peer certificate: UnknownIssuer',
        ),
      );
      await open(t, c);
      await t.tap(find.byKey(const Key('db-test')));
      await t.pumpAndSettle();
      final line = t.widget<Text>(find.byKey(const Key('db-test-result'))).data;
      expect(line, contains('did not validate'));
      expect(line, contains('not supported yet'));
      expect(line, isNot(contains('UnknownIssuer')));
      expect(line, isNot(contains('connection_failed')));
    },
  );

  testWidgets('a login failure still shows the hub text', (t) async {
    final c = SettingsController.fixture()
      ..dbProfile = bundle()
      ..dbProfileLoad = const LoadState(LoadPhase.ready);
    c.onDbProfileTest = (d) async => (
      error: null,
      test: const DbLastTest(
        ok: false,
        error: 'connection_failed: Login failed for user sa',
      ),
    );
    await open(t, c);
    await t.tap(find.byKey(const Key('db-test')));
    await t.pumpAndSettle();
    final line = t.widget<Text>(find.byKey(const Key('db-test-result'))).data;
    expect(line, contains('Login failed for user sa'));
  });

  testWidgets('turning TLS off says the certificate is not verified', (
    t,
  ) async {
    final c = SettingsController.fixture()
      ..dbProfile = bundle()
      ..dbProfileLoad = const LoadState(LoadPhase.ready);
    await open(t, c);
    // On by default: no downgrade note.
    expect(find.byKey(const Key('db-encrypt-hint')), findsNothing);
    await t.tap(find.byKey(const Key('db-encrypt')));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('db-encrypt-hint')), findsOneWidget);
    final hint = t.widget<Text>(find.byKey(const Key('db-encrypt-hint'))).data!;
    expect(hint, contains('not verified'));
    await t.tap(find.byKey(const Key('db-encrypt')));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('db-encrypt-hint')), findsNothing);
  });
}
