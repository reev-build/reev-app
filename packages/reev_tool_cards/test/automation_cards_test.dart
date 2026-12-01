import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';

Widget app(Widget w, {bool ar = false}) => MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: ReevTheme.zaiDark(),
    home: Directionality(
        textDirection: ar ? TextDirection.rtl : TextDirection.ltr,
        child: Scaffold(body: Padding(padding: const EdgeInsets.all(12), child: Align(alignment: Alignment.topCenter, child: w)))));

void main() {
  setUpAll(loadTestFonts);
  const en = ToolStrings('en');

  test('cron parsing and schedule text', () {
    final a = AutomationSummary.parseCron(
        '{"automation":{"automationId":"a1","title":"Nightly","cronExpr":"30 9 * * 1-5"}}')!;
    expect(a.id, 'a1');
    expect(describeSchedule(a, en), 'Every weekday at 9:30 AM');
    String d(String cron, {int? n, bool? rec}) => describeSchedule(
        AutomationSummary(cronExpr: cron, ruleInterval: n, recurring: rec), en);
    expect(d('5 * * * *'), 'Every hour at :05');
    expect(d('*/15 * * * *'), 'Every 15 minutes');
    expect(d('0 18 * * *'), 'Daily at 6:00 PM');
    expect(d('0 0 * * *', n: 40), 'Every 40 days at 12:00 AM');
    expect(d('0 9 * * 1'), 'Weekly on Mon at 9:00 AM');
    expect(d('0 9 15 * *'), 'Monthly on day 15 at 9:00 AM');
    expect(d('0 9 * * *', rec: false), 'One-time');
    expect(AutomationSummary.parseCron('{"x":1}'), isNull);
    expect(AutomationSummary.parseCron('not json'), isNull);
  });

  test('off-peak parsing requires id', () {
    expect(AutomationSummary.parseOffPeak('{"task":{"title":"x"}}'), isNull);
    final t = AutomationSummary.parseOffPeak('{"offPeakTaskId":"t1","queuePosition":3}')!;
    expect(describeOffPeak(t, en), '#3 in queue · Runs in this session');
    expect(describeOffPeak(const AutomationSummary(id: 'q'), en),
        'Queued for idle-time compute · Runs in this session');
  });

  testWidgets('open pill passes id; disabled without handler', (t) async {
    String? got;
    await t.pumpWidget(app(AutomationCard(
        summary: const AutomationSummary(id: 'a1', title: 'Nightly', cronExpr: '0 9 * * *'),
        onOpen: (i) => got = i)));
    await t.tap(find.text('Go to scheduled tasks'));
    expect(got, 'a1');
    expect(find.text('Daily at 9:00 AM'), findsOneWidget);
    await t.pumpWidget(app(const AutomationCard(summary: AutomationSummary(title: 'x', cronExpr: '0 9 * * *'))));
    await t.tap(find.text('Go to scheduled tasks'), warnIfMissed: false);
    expect(got, 'a1');
  });

  for (final ar in [false, true]) {
    testWidgets('golden ${ar ? 'ar' : 'en'}', (t) async {
      await t.binding.setSurfaceSize(const Size(390, 280));
      addTearDown(() => t.binding.setSurfaceSize(null));
      final l = ToolStrings(ar ? 'ar' : 'en');
      await t.pumpWidget(app(
          Column(mainAxisSize: MainAxisSize.min, children: [
            AutomationCard(
                l10n: l,
                summary: const AutomationSummary(
                    id: 'a1', title: 'Nightly report', cronExpr: '30 9 * * 1-5'),
                onOpen: (_) {}),
            AutomationCard(
                l10n: l,
                offPeak: true,
                summary: const AutomationSummary(id: 't1', title: 'Index repo', queuePosition: 3),
                onOpen: (_) {}),
          ]),
          ar: ar));
      await expectLater(find.byType(Scaffold), matchesGoldenFile('goldens/automation_${ar ? 'ar' : 'en'}.png'));
    });
  }
}
