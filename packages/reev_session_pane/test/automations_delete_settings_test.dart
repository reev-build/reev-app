import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

Widget _app(Widget home, {bool ar = false}) => MaterialApp(
      debugShowCheckedModeBanner: false,
      locale: Locale(ar ? 'ar' : 'en'),
      theme: ReevTheme.zaiLight(),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: home,
    );

void main() {
  testWidgets('delete needs confirmation, then removes automation', (t) async {
    t.view.physicalSize = const Size(390 * 2.75, 844 * 2.75);
    t.view.devicePixelRatio = 2.75;
    addTearDown(t.view.reset);
    final src = MockAutomationsSource();
    final data = await src.load();
    final a = data.automations.first;
    await t.pumpWidget(_app(Scaffold(
        body: AutomationEditor(source: src, existing: a))));
    await t.pump();
    await t.ensureVisible(find.byKey(const Key('auto-delete')));
    await t.tap(find.byKey(const Key('auto-delete')));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('auto-delete-dialog')), findsOneWidget);
    await t.tap(find.byKey(const Key('auto-delete-cancel')));
    await t.pumpAndSettle();
    expect(src.log.where((l) => l.startsWith('delete')), isEmpty);
    await t.ensureVisible(find.byKey(const Key('auto-delete')));
    await t.tap(find.byKey(const Key('auto-delete')));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('auto-delete-confirm')));
    await t.pumpAndSettle();
    expect(src.log, contains('delete:${a.id}'));
    expect((await src.load()).automations.any((x) => x.id == a.id), isFalse);
  });

  testWidgets('new automation has no delete button', (t) async {
    await t.pumpWidget(
        _app(Scaffold(body: AutomationEditor(source: MockAutomationsSource()))));
    await t.pump();
    expect(find.byKey(const Key('auto-delete')), findsNothing);
  });

  testWidgets('Arabic delete dialog', (t) async {
    t.view.physicalSize = const Size(390 * 2.75, 844 * 2.75);
    t.view.devicePixelRatio = 2.75;
    addTearDown(t.view.reset);
    final src = MockAutomationsSource(ar: true);
    final a = (await src.load()).automations.first;
    await t.pumpWidget(_app(
        Scaffold(body: AutomationEditor(source: src, existing: a)),
        ar: true));
    await t.pump();
    await t.ensureVisible(find.byKey(const Key('auto-delete')));
    await t.tap(find.byKey(const Key('auto-delete')));
    await t.pumpAndSettle();
    expect(find.text('حذف الأتمتة'), findsWidgets);
  });

  test('settings clamp and wire payload', () async {
    final src = MockAutomationsSource();
    await src.saveSettings(const AutomationSettings(
        maxConcurrent: 9,
        muted: true,
        quietHours: AutomationQuietHours(startHour: 22, endHour: 7)));
    final s = await src.loadSettings();
    expect(s.maxConcurrent, 2);
    expect(s.toWire(), {
      'maxConcurrent': 2,
      'muted': true,
      'quietHours': {'startHour': 22, 'endHour': 7, 'tzOffsetMin': 0},
    });
    expect(const AutomationSettings().toWire().containsKey('quietHours'), isFalse);
  });
}
