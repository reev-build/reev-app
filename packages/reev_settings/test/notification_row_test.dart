import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_settings/reev_settings.dart';
import 'package:reev_settings/src/sections/notification_row.dart';

void main() {
  late ReevL10n l;
  late int opens;

  setUpAll(() async {
    l = await ReevL10n.delegate.load(const Locale('en'));
  });

  SettingsEnv envWith(bool granted) => SettingsEnv(
        notificationsPermission: () async => granted,
        openNotificationSettings: () async {
          opens++;
          return true;
        },
      );

  Future<void> pump(WidgetTester t, SettingsEnv env) async {
    opens = 0;
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      home: Scaffold(
        body: NotificationRow(
          l: l,
          c: SettingsController.fixture(),
          env: env,
        ),
      ),
    ));
    await t.pumpAndSettle();
  }

  testWidgets('granted: the row is the local preference, as before',
      (t) async {
    await pump(t, envWith(true));
    expect(find.text(l.settingsNotificationDescription), findsOneWidget);
    expect(find.byType(SettingsSwitch), findsOneWidget);
    expect(find.text(l.notificationDeniedHint), findsNothing);
    expect(find.text(l.notificationOpenSettings), findsNothing);
  });

  testWidgets('denied: says the OS is blocking it and opens the system page',
      (t) async {
    await pump(t, envWith(false));
    // The row must not offer a switch the OS overrules.
    expect(find.byType(SettingsSwitch), findsNothing);
    expect(find.text(l.settingsNotificationDescription), findsNothing);
    expect(find.text(l.notificationDeniedHint), findsOneWidget);
    expect(find.text(l.notificationOpenSettings), findsOneWidget);
    await t.tap(find.text(l.notificationOpenSettings));
    await t.pumpAndSettle();
    expect(opens, 1);
  });

  testWidgets('no OS permission to read (desktop, fixture): keeps the switch',
      (t) async {
    await pump(t, const SettingsEnv(isDesktop: true));
    expect(find.byType(SettingsSwitch), findsOneWidget);
    expect(find.text(l.notificationDeniedHint), findsNothing);
  });

  testWidgets('the local preference is kept, not replaced: it still flips',
      (t) async {
    final c = SettingsController.fixture();
    opens = 0;
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      home: Scaffold(
        body: NotificationRow(l: l, c: c, env: envWith(true)),
      ),
    ));
    await t.pumpAndSettle();
    final before = c.notificationEnabled;
    await t.tap(find.byType(SettingsSwitch));
    await t.pumpAndSettle();
    expect(c.notificationEnabled, isNot(before));
  });
}
