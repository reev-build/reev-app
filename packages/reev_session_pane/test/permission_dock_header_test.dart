import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/shipped_rows.dart';

Widget _host(SessionPaneController c, {double scale = 1.0, TextDirection dir = TextDirection.ltr}) =>
    MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiLight(),
      locale: dir == TextDirection.rtl ? const Locale('ar') : const Locale('en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      builder: (ctx, child) => MediaQuery(
          data: MediaQuery.of(ctx).copyWith(textScaler: TextScaler.linear(scale)),
          child: child!),
      home: SessionPane(rowBuilder: shippedRowBuilder(), controller: c),
    );

PermissionPrompt _prompt({bool allowEnabled = true}) => PermissionPrompt(
      'w1',
      subject: 'Run workflow',
      header: const SizedBox(key: Key('test-header'), height: 40, child: Text('workflow block')),
      options: [
        PermissionOption('once', 'Allow', enabled: allowEnabled),
        PermissionOption('always', 'Always allow', enabled: allowEnabled),
        const PermissionOption('deny', 'Deny', destructive: true),
      ],
    );

void _phone(WidgetTester t) {
  t.view.physicalSize = const Size(412, 915);
  t.view.devicePixelRatio = 1.0;
  addTearDown(t.view.reset);
}

void main() {
  testWidgets('header renders above the dock options', (t) async {
    _phone(t);
    await t.pumpWidget(_host(FixtureController(SessionPaneState(permission: _prompt()))));
    final header = find.byKey(const Key('test-header'));
    expect(header, findsOneWidget);
    expect(t.getTopLeft(header).dy, lessThan(t.getTopLeft(find.byType(ReevApprovalDock)).dy));
  });

  testWidgets('disabled allow and always do nothing; deny still answers',
      (t) async {
    _phone(t);
    final c = FixtureController(SessionPaneState(permission: _prompt(allowEnabled: false)));
    await t.pumpWidget(_host(c));
    await t.tap(find.text('Allow'), warnIfMissed: false);
    await t.tap(find.text('Always allow'), warnIfMissed: false);
    await t.pump();
    expect(c.answers, isEmpty);
    // Deny is a decision like any other: pick it, then answer it.
    await t.tap(find.text('Deny'));
    await t.pump();
    expect(c.answers, isEmpty);
    await t.tap(find.text('Deny'));
    await t.pump();
    expect(c.answers, ['w1:deny:']);
  });

  testWidgets('enabled allow answers with the header present', (t) async {
    _phone(t);
    final c = FixtureController(SessionPaneState(permission: _prompt()));
    await t.pumpWidget(_host(c));
    await t.tap(find.text('Allow'));
    await t.pump();
    expect(c.answers, isEmpty);
    await t.tap(find.text('Allow'));
    await t.pump();
    expect(c.answers, ['w1:once:']);
  });

  testWidgets('the first tap only picks a row, Confirm answers it', (t) async {
    _phone(t);
    final c = FixtureController(SessionPaneState(permission: _prompt()));
    await t.pumpWidget(_host(c));
    // Reference PermissionDialog.tsx:1047-1051: the first tap highlights,
    // the answer comes on the second tap of that row or on Confirm.
    await t.tap(find.text('Always allow'));
    await t.pump();
    expect(c.answers, isEmpty);
    // Moving the pick to another row does not answer either.
    await t.tap(find.text('Allow'));
    await t.pump();
    expect(c.answers, isEmpty);
    await t.tap(find.byKey(const Key('approval-confirm')));
    await t.pump();
    expect(c.answers, ['w1:once:']);
  });

  for (final dir in [TextDirection.ltr, TextDirection.rtl]) {
    testWidgets('no overflow at 2.0x text, $dir', (t) async {
      _phone(t);
      await t.pumpWidget(_host(FixtureController(SessionPaneState(permission: _prompt())), scale: 2.0, dir: dir));
      expect(t.takeException(), isNull);
    });
  }
}
