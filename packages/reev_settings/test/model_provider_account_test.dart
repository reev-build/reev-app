import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// A subscription-account provider row (ChatGPT plan): no base URL, key or
/// API format, and three real states when the account has no models.
ProviderItem accountItem({
  List<String> models = const [],
  ProviderDiscovery? discovery,
  ProviderAccount? account,
}) =>
    ProviderItem(
      id: 'account:chatgpt-plan',
      name: 'ChatGPT plan',
      status: ProviderStatus.error,
      models: models,
      account: account ??
          const ProviderAccount(
            signedIn: true,
            email: 'ahmed@example.com',
            usageLoaded: true,
            plan: 'plus',
            session: ProviderUsageWindow(remainingPercent: 60),
          ),
      discovery: discovery,
    );

/// Bounded pumps: the provider section can hold an indeterminate progress
/// bar while the list is not ready, which pumpAndSettle would wait on forever.
Future<void> pumpFrames(WidgetTester t) async {
  for (var i = 0; i < 6; i++) {
    await t.pump(const Duration(milliseconds: 100));
  }
}

Future<void> pumpAccount(WidgetTester t, ProviderItem item,
    {SettingsController? controller, bool rtl = false}) async {
  final c = controller ?? SettingsController.fixture();
  c.providers = [item];
  c.onModelsDiscover = (_) async => const [];
  c.onAccountSignOut ??= () async => null;
  t.view.physicalSize = const Size(1000, 1400);
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
  await t.pumpWidget(
    settingsApp(
      section: SettingsSectionId.modelProvider,
      controller: c,
      rtl: rtl,
    ),
  );
  await pumpFrames(t);
}

void main() {
  testWidgets('account row shows the account card, not the key form',
      (t) async {
    await pumpAccount(t, accountItem());
    expect(find.text('Signed in as ahmed@example.com'), findsOneWidget);
    expect(find.text('plus'), findsOneWidget);
    expect(find.textContaining('Session: 60% left'), findsOneWidget);
    expect(find.text('Sign out'), findsOneWidget);
    // No editable provider form: base URL, key and Save belong to a
    // key-based provider, and this row gets them from the sign-in.
    expect(find.text('Save'), findsNothing);
    expect(find.byKey(const ValueKey('account-models-action')), findsOneWidget);
    expect(realException(t), isNull);
  });

  testWidgets('no discovery yet says so and offers Discover', (t) async {
    await pumpAccount(t, accountItem());
    expect(find.text('No models yet. Discover what this account can use.'),
        findsOneWidget);
    expect(find.byKey(const ValueKey('account-models-action')), findsOneWidget);
    expect(find.text('Retry'), findsNothing);
    expect(realException(t), isNull);
  });

  testWidgets('a failed discovery shows the mapped code, never the raw text',
      (t) async {
    await pumpAccount(
      t,
      accountItem(
        discovery: const ProviderDiscovery(failed: true, code: 'http_401'),
      ),
    );
    expect(find.text('The server returned 401 while listing models.'),
        findsOneWidget);
    expect(find.text('Retry'), findsOneWidget);
    expect(find.byKey(const ValueKey('account-models-action')), findsOneWidget);
    expect(realException(t), isNull);
  });

  testWidgets('an unknown failure code falls back to a generic line',
      (t) async {
    await pumpAccount(
      t,
      accountItem(
        discovery: const ProviderDiscovery(failed: true, code: 'weird_code'),
      ),
    );
    expect(find.text('Discovery failed. Try again.'), findsOneWidget);
    expect(find.text('Retry'), findsOneWidget);
    expect(realException(t), isNull);
  });

  testWidgets('empty_catalog reads as none found, not as an error', (t) async {
    await pumpAccount(
      t,
      accountItem(
        discovery: const ProviderDiscovery(failed: true, code: 'empty_catalog'),
      ),
    );
    expect(find.text('Discovery found no models for this account.'),
        findsOneWidget);
    expect(find.text('Retry'), findsOneWidget);
    expect(realException(t), isNull);
  });

  testWidgets('discovery ok with zero models says none found', (t) async {
    await pumpAccount(
      t,
      accountItem(discovery: const ProviderDiscovery(failed: false)),
    );
    expect(find.text('Discovery found no models for this account.'),
        findsOneWidget);
    expect(find.text('Retry'), findsOneWidget);
    expect(realException(t), isNull);
  });

  testWidgets('with models the list replaces the empty state', (t) async {
    await pumpAccount(t, accountItem(models: const ['gpt-5']));
    expect(find.text('gpt-5'), findsOneWidget);
    expect(find.byKey(const ValueKey('account-models-empty')), findsNothing);
    expect(realException(t), isNull);
  });

  testWidgets('usage not loaded says so and shows no percent', (t) async {
    await pumpAccount(
      t,
      accountItem(
        account: const ProviderAccount(signedIn: true, email: 'a@b.c'),
      ),
    );
    expect(find.text('Usage not loaded yet'), findsOneWidget);
    expect(find.textContaining('%'), findsNothing);
    expect(realException(t), isNull);
  });

  testWidgets('a spent window with a reset ahead reads limit reached',
      (t) async {
    // Both conditions, not either: nothing left AND the window is still the current one.
    final reset = DateTime.now().add(const Duration(hours: 3));
    await pumpAccount(
      t,
      accountItem(
        account: ProviderAccount(
          signedIn: true,
          email: 'a@b.c',
          usageLoaded: true,
          plan: 'plus',
          session: ProviderUsageWindow(remainingPercent: 0, resetAt: reset),
        ),
      ),
    );
    expect(find.textContaining('Session: limit reached'), findsOneWidget);
    // The provider-level sentence is gone: the numbers are what he came for.
    expect(find.byKey(const ValueKey('account-limit-reached')), findsNothing);
    expect(realException(t), isNull);
  });

  testWidgets('a window whose reset has passed shows its numbers, not a sentence',
      (t) async {
    // The reset lifted the limit; the read behind it is older than the window it describes.
    final reset = DateTime.now().subtract(const Duration(minutes: 5));
    await pumpAccount(
      t,
      accountItem(
        account: ProviderAccount(
          signedIn: true,
          email: 'a@b.c',
          usageLoaded: true,
          session: ProviderUsageWindow(remainingPercent: 0, resetAt: reset),
        ),
      ),
    );
    expect(find.text('Session: 0% left'), findsOneWidget);
    expect(find.textContaining('limit reached'), findsNothing);
    expect(realException(t), isNull);
  });

  testWidgets('a window with no reset time never reads limit reached', (t) async {
    await pumpAccount(
      t,
      accountItem(
        account: const ProviderAccount(
          signedIn: true,
          email: 'a@b.c',
          usageLoaded: true,
          session: ProviderUsageWindow(remainingPercent: 0),
        ),
      ),
    );
    expect(find.text('Session: 0% left'), findsOneWidget);
    expect(find.textContaining('limit reached'), findsNothing);
    expect(realException(t), isNull);
  });

  testWidgets('a read with a time shows how old it is', (t) async {
    // The numbers are a snapshot: the card says when it was taken.
    await pumpAccount(
      t,
      accountItem(
        account: ProviderAccount(
          signedIn: true,
          email: 'a@b.c',
          usageLoaded: true,
          session: const ProviderUsageWindow(remainingPercent: 60),
          fetchedAt: DateTime.now().subtract(const Duration(minutes: 5)),
        ),
      ),
    );
    expect(find.byKey(const ValueKey('account-usage-age')), findsOneWidget);
    expect(find.text('Updated 5m ago'), findsOneWidget);
    expect(realException(t), isNull);
  });

  testWidgets('the age line counts days and hours', (t) async {
    await pumpAccount(
      t,
      accountItem(
        account: ProviderAccount(
          signedIn: true,
          email: 'a@b.c',
          usageLoaded: true,
          session: const ProviderUsageWindow(remainingPercent: 60),
          fetchedAt: DateTime.now()
              .subtract(const Duration(days: 2, hours: 5, minutes: 7)),
        ),
      ),
    );
    expect(find.text('Updated 2d 5h ago'), findsOneWidget);
    expect(realException(t), isNull);
  });

  testWidgets('a read with no time gets no age line, not a guessed one',
      (t) async {
    await pumpAccount(
      t,
      accountItem(
        account: const ProviderAccount(
          signedIn: true,
          email: 'a@b.c',
          usageLoaded: true,
          session: ProviderUsageWindow(remainingPercent: 60),
        ),
      ),
    );
    expect(find.byKey(const ValueKey('account-usage-age')), findsNothing);
    expect(find.textContaining('Updated'), findsNothing);
    expect(realException(t), isNull);
  });

  testWidgets('a stale read whose window reset shows numbers, not a sentence',
      (t) async {
    // The sequence the report was about: the read is two hours old, the session
    // window was spent when it was taken, and that window's reset has passed since.
    // The numbers are still 0% left; the limit itself lifted, so the card must not
    // go on saying it was reached.
    final now = DateTime.now();
    await pumpAccount(
      t,
      accountItem(
        account: ProviderAccount(
          signedIn: true,
          email: 'a@b.c',
          usageLoaded: true,
          plan: 'plus',
          fetchedAt: now.subtract(const Duration(hours: 2)),
          session: ProviderUsageWindow(
            remainingPercent: 0,
            resetAt: now.subtract(const Duration(hours: 2)),
          ),
          weekly: ProviderUsageWindow(
            remainingPercent: 45,
            resetAt: now.add(const Duration(days: 3)),
          ),
        ),
      ),
    );
    expect(find.text('Session: 0% left'), findsOneWidget);
    expect(find.textContaining('limit reached'), findsNothing);
    expect(find.text('Updated 2h ago'), findsOneWidget);
    expect(find.textContaining('Weekly: 45% left'), findsOneWidget);
    expect(realException(t), isNull);
  });

  testWidgets('the age line speaks Arabic with the unit inside the token',
      (t) async {
    await pumpAccount(
      t,
      accountItem(
        account: ProviderAccount(
          signedIn: true,
          email: 'a@b.c',
          usageLoaded: true,
          session: const ProviderUsageWindow(remainingPercent: 60),
          fetchedAt: DateTime.now().subtract(const Duration(minutes: 5)),
        ),
      ),
      rtl: true,
    );
    expect(find.textContaining('آخر تحديث'), findsOneWidget);
    // The unit is a word, so it comes from the catalog: the Arabic line reads
    // "5 د", not the "5m" this test used to pin. Pinning the Latin form kept
    // the defect green.
    expect(find.textContaining('5 د'), findsOneWidget);
    expect(find.textContaining('5m'), findsNothing);
    expect(realException(t), isNull);
  });

  testWidgets('Sign out reaches the hook and shows its error', (t) async {
    final c = SettingsController.fixture();
    var calls = 0;
    c.onAccountSignOut = () async {
      calls++;
      return 'host said no';
    };
    await pumpAccount(t, accountItem(), controller: c);
    await t.tap(find.text('Sign out'));
    await pumpFrames(t);
    expect(calls, 1);
    expect(find.text('host said no'), findsOneWidget);
    expect(realException(t), isNull);
  });
}
