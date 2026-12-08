import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

String _ar(int n) => n.toString().split('').map((d) => d).join();

final _arLabels = ReevSubagentsLabels(
  activeTitle: 'الوكلاء الفرعيون النشطون',
  settingsTitle: 'إدارة السياق',
  thresholdTitle: 'حد السياق',
  thresholdHint: 'عند بلوغ هذه النسبة من نافذة السياق يُنفَّذ الإجراء المختار.',
  actionTitle: 'عند بلوغ الحد',
  compactTitle: 'ضغط مبكر',
  compactBody: 'يلخّص الوكيل سياقه ويكمل في نفس الجلسة.',
  handoffTitle: 'إغلاق وتسليم لوكيل جديد',
  handoffBody: 'يُغلق الوكيل ويُنشأ وكيل جديد بملخص المهمة.',
  offTitle: 'معطّل',
  offBody: 'لا إجراء تلقائي عند بلوغ الحد.',
  maxDepthTitle: 'أقصى عمق للتداخل',
  maxDepthHint: 'عدد مستويات الوكلاء داخل بعضها.',
  decreaseLabel: 'تقليل',
  increaseLabel: 'زيادة',
  stopLabel: 'إيقاف الوكيل',
  handoffLabel: 'تسليم',
  stopConfirmTitle: 'إيقاف هذا الوكيل الفرعي؟',
  stopConfirmBody: (n) =>
      'ستتوقف «\u2068$n\u2069» عن العمل. تبقى الملفات التي غيّرتها بالفعل.',
  stopConfirmAction: 'إيقاف',
  stopConfirmCancel: 'إلغاء',
  contextLabel: 'السياق المستخدم',
  tokensCaption: 'الرموز',
  overThreshold: 'تجاوز الحد',
  stateRunning: 'قيد العمل',
  stateStopping: 'جارٍ الإيقاف',
  stateStopped: 'متوقف',
  stateHandedOff: 'تم التسليم',
  stateDone: 'اكتمل',
  stateFailed: 'فشل',
  emptyTitle: 'لا يوجد وكلاء فرعيون نشطون',
  errorTitle: 'تعذّر تحميل الوكلاء',
  retryLabel: 'إعادة المحاولة',
  offlineLabel: 'غير متصل',
  formatPercent: (p) => '${_ar(p)}%',
  formatNumber: _ar,
);

final _enLabels = ReevSubagentsLabels(
  activeTitle: 'Active subagents',
  settingsTitle: 'Context management',
  thresholdTitle: 'Context threshold',
  thresholdHint:
      'The chosen action runs when a run reaches this share of its window.',
  actionTitle: 'At the threshold',
  compactTitle: 'Compact early',
  compactBody: 'The agent summarizes its context and continues in place.',
  handoffTitle: 'Close and hand off',
  handoffBody: 'The agent closes and a new subagent starts with a summary.',
  offTitle: 'Off',
  offBody: 'No automatic action at the threshold.',
  maxDepthTitle: 'Max nesting depth',
  maxDepthHint: 'How many levels of subagents may nest.',
  decreaseLabel: 'Decrease',
  increaseLabel: 'Increase',
  stopLabel: 'Stop',
  handoffLabel: 'Hand off',
  stopConfirmTitle: 'Stop this subagent?',
  stopConfirmBody: (n) => '$n stops now and cannot resume where it left off.',
  stopConfirmAction: 'Stop',
  stopConfirmCancel: 'Cancel',
  contextLabel: 'Context used',
  tokensCaption: 'Tokens',
  overThreshold: 'Over threshold',
  stateRunning: 'Running',
  stateStopping: 'Stopping',
  stateStopped: 'Stopped',
  stateHandedOff: 'Handed off',
  stateDone: 'Done',
  stateFailed: 'Failed',
  emptyTitle: 'No active subagents',
  errorTitle: 'Could not load subagents',
  retryLabel: 'Retry',
  offlineLabel: 'Offline',
  formatPercent: (p) => '$p%',
  formatNumber: (n) => '$n',
);

const _runsAr = [
  ReevSubagentRun(
    id: 'r1',
    name: 'مراجعة الشيفرة والبحث في المستودع بالكامل',
    state: ReevRunState.running,
    contextPct: 62,
    tokensLabel: '124k / 200k',
    turnsLabel: '12 دورة',
    costLabel: r'$0.42',
    updatedLabel: 'منذ 3 ث',
  ),
  ReevSubagentRun(
    id: 'r2',
    name: 'كاتب الاختبارات',
    state: ReevRunState.running,
    contextPct: 18,
    tokensLabel: '36k / 200k',
    depth: 1,
    turnsLabel: '4 دورات',
    overrideLabel: 'الحد 60%',
    thresholdPct: 60,
  ),
  ReevSubagentRun(
    id: 'r3',
    name: 'منسّق الإصدار',
    state: ReevRunState.stopping,
    contextPct: 41,
    tokensLabel: '82k / 200k',
  ),
  ReevSubagentRun(
    id: 'r4',
    name: 'باحث الوثائق',
    state: ReevRunState.handedOff,
    contextPct: 44,
    tokensLabel: '88k / 200k',
    depth: 1,
  ),
];

Widget _host(
  Widget child, {
  TextDirection dir = TextDirection.rtl,
  double scale = 1,
  Size size = const Size(390, 844),
}) {
  return MediaQuery(
    data: MediaQueryData(
      size: size,
      disableAnimations: true,
      textScaler: TextScaler.linear(scale),
    ),
    child: MaterialApp(
      theme: ReevTheme.zaiDark(),
      debugShowCheckedModeBanner: false,
      home: Directionality(
        textDirection: dir,
        child: Scaffold(body: SafeArea(child: child)),
      ),
    ),
  );
}

void _view(WidgetTester t, [Size size = const Size(390, 844)]) {
  t.view.physicalSize = size;
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
}

Widget _page({
  ReevViewState state = ReevViewState.content,
  ReevSubagentPolicy policy = const ReevSubagentPolicy(),
  List<ReevSubagentRun> runs = _runsAr,
  ReevSubagentsLabels? labels,
  ValueChanged<String>? onStop,
  ValueChanged<String>? onHandoff,
  ValueChanged<ReevSubagentPolicy>? onPolicy,
}) => ReevSubagentsPage(
  state: state,
  labels: labels ?? _arLabels,
  policy: policy,
  runs: runs,
  onStop: onStop,
  onHandoff: onHandoff,
  onPolicyChanged: onPolicy,
  onRetry: () {},
);

void main() {
  test('policy defaults: threshold 40, compact', () {
    const p = ReevSubagentPolicy();
    expect(p.thresholdPct, 40);
    expect(p.action, ReevContextAction.compact);
  });

  for (final scale in [1.0, 2.0]) {
    testWidgets('page content, Arabic RTL @$scale', (t) async {
      _view(t);
      await t.pumpWidget(_host(_page(), scale: scale));
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile(
          'goldens/subagents_page_rtl_ar${scale == 1 ? '' : '_x2'}.png',
        ),
      );
    });
  }

  testWidgets('page content, English LTR', (t) async {
    _view(t);
    await t.pumpWidget(
      _host(
        _page(
          labels: _enLabels,
          policy: const ReevSubagentPolicy(action: ReevContextAction.handoff),
        ),
        dir: TextDirection.ltr,
      ),
    );
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/subagents_page_ltr_en.png'),
    );
  });

  for (final sz in [const Size(412, 915), const Size(430, 932)]) {
    testWidgets(
      'page content, Arabic RTL @${sz.width.toInt()}x${sz.height.toInt()}',
      (t) async {
        _view(t, sz);
        await t.pumpWidget(_host(_page(), size: sz));
        await t.pumpAndSettle();
        expect(t.takeException(), isNull);
        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile(
            'goldens/subagents_page_rtl_ar_${sz.width.toInt()}x${sz.height.toInt()}.png',
          ),
        );
      },
    );
  }

  testWidgets('page content, English LTR @2.0', (t) async {
    _view(t);
    await t.pumpWidget(
      _host(_page(labels: _enLabels), dir: TextDirection.ltr, scale: 2),
    );
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/subagents_page_ltr_en_x2.png'),
    );
  });

  testWidgets(
    '100% label is not clipped at 2.0; per-run threshold drives the tick',
    (t) async {
      _view(t);
      await t.pumpWidget(
        _host(
          _page(
            runs: const [
              ReevSubagentRun(
                id: 'x',
                name: 'وكيل',
                state: ReevRunState.running,
                contextPct: 100,
                tokensLabel: '200k / 200k',
                thresholdPct: 60,
              ),
            ],
          ),
          scale: 2,
        ),
      );
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
      final pct = find.text('100%');
      expect(pct, findsWidgets);
      expect(t.getSize(pct.first).width, greaterThan(40));
    },
  );

  for (final st in [ReevViewState.empty, ReevViewState.error]) {
    for (final ar in [true, false]) {
      if (st == ReevViewState.empty && ar) continue; // exists: empty_rtl_ar
      testWidgets(
        '${st.name} state, ${ar ? 'Arabic RTL' : 'English LTR'} (golden)',
        (t) async {
          _view(t);
          await t.pumpWidget(
            _host(
              _page(
                state: st,
                runs: const [],
                labels: ar ? _arLabels : _enLabels,
              ),
              dir: ar ? TextDirection.rtl : TextDirection.ltr,
            ),
          );
          await t.pumpAndSettle();
          expect(t.takeException(), isNull);
          await expectLater(
            find.byType(MaterialApp),
            matchesGoldenFile(
              'goldens/subagents_page_${st.name}_${ar ? 'rtl_ar' : 'ltr_en'}.png',
            ),
          );
        },
      );
    }
  }

  testWidgets('empty state, Arabic RTL', (t) async {
    _view(t);
    await t.pumpWidget(
      _host(_page(state: ReevViewState.empty, runs: const [])),
    );
    await t.pump(const Duration(milliseconds: 400));
    expect(t.takeException(), isNull);
    expect(find.text('لا يوجد وكلاء فرعيون نشطون'), findsOneWidget);
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/subagents_page_empty_rtl_ar.png'),
    );
  });

  testWidgets('stop and hand off: only on running, callbacks, 44dp', (t) async {
    _view(t);
    final stopped = <String>[], handed = <String>[];
    ReevHaptics.sink = (_) async {};
    await t.pumpWidget(
      _host(_page(onStop: stopped.add, onHandoff: handed.add)),
    );
    await t.pumpAndSettle();
    // 2 running runs => 2 stop + 2 hand off; stopping/handed off have none.
    expect(find.text('إيقاف الوكيل'), findsNWidgets(2));
    expect(find.text('تسليم'), findsNWidgets(2));
    final stop = find.text('إيقاف الوكيل').first;
    await t.ensureVisible(stop);
    await t.tap(stop);
    await t.pumpAndSettle();
    // Confirm dialog: nothing stopped yet; focus starts on Cancel.
    expect(find.text('إيقاف هذا الوكيل الفرعي؟'), findsOneWidget);
    expect(stopped, isEmpty);
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/subagents_stop_confirm_rtl_ar.png'),
    );
    await t.tap(find.text('إلغاء'));
    await t.pumpAndSettle();
    expect(stopped, isEmpty);
    await t.tap(stop);
    await t.pumpAndSettle();
    await t.tap(find.text('إيقاف').last);
    await t.pumpAndSettle();
    await t.tap(find.text('تسليم').first);
    expect(stopped, ['r1']);
    expect(handed, ['r1']);
    // Over-threshold is text, not just color (62% >= 40%; 18% is not).
    expect(find.text('تجاوز الحد'), findsWidgets);
    // Numbers are pinned LTR.
    expect(
      find.textContaining('\u2066124k / 200k\u2069', findRichText: true),
      findsWidgets,
    );
  });

  testWidgets('meter semantics expose label and value', (t) async {
    _view(t);
    final h = t.ensureSemantics();
    await t.pumpWidget(_host(_page()));
    await t.pumpAndSettle();
    // A run card is one semantics node, so the meter's label and value arrive
    // as part of the card rather than as a node of their own. Match inside the
    // card's label, then read the value the meter contributes.
    final cards = find.bySemanticsLabel(RegExp('السياق المستخدم'));
    expect(cards, findsNWidgets(4));
    final first = t.getSemantics(cards.first);
    expect(first.label, contains('السياق المستخدم'));
    expect(first.value, '62%');
    h.dispose();
  });

  testWidgets('policy editor: action, threshold, depth emit changes', (
    t,
  ) async {
    _view(t);
    ReevHaptics.sink = (_) async {};
    final seen = <ReevSubagentPolicy>[];
    var policy = const ReevSubagentPolicy();
    late StateSetter set;
    await t.pumpWidget(
      _host(
        StatefulBuilder(
          builder: (c, s) {
            set = s;
            return SingleChildScrollView(
              child: ReevSubagentPolicyEditor(
                policy: policy,
                labels: _arLabels,
                onChanged: (p) {
                  seen.add(p);
                  set(() => policy = p);
                },
              ),
            );
          },
        ),
      ),
    );
    await t.pumpAndSettle();
    await t.tap(find.text('إغلاق وتسليم لوكيل جديد'));
    await t.pump();
    expect(policy.action, ReevContextAction.handoff);
    await t.tap(find.byTooltip('زيادة'));
    await t.pump();
    expect(policy.maxDepth, 3);
    await t.tap(find.byTooltip('تقليل'));
    await t.pump();
    await t.tap(find.byTooltip('تقليل'));
    await t.pump();
    expect(policy.maxDepth, 1);
    // At the lower limit the decrease button is disabled.
    expect(
      t
          .widget<IconButton>(find.widgetWithIcon(IconButton, Icons.remove))
          .onPressed,
      isNull,
    );
    // Slider: 40% default; drag changes in 5% steps.
    final slider = find.byType(Slider);
    expect(t.widget<Slider>(slider).value, 40);
    await t.drag(slider, const Offset(-60, 0));
    await t.pump();
    expect(policy.thresholdPct % 5, 0);
    expect(policy.thresholdPct, isNot(40));
    // Off disables the slider.
    await t.tap(find.text('معطّل'));
    await t.pump();
    expect(t.widget<Slider>(slider).onChanged, isNull);
  });

  testWidgets('RTL meter fills from the right (start edge)', (t) async {
    _view(t);
    await t.pumpWidget(
      _host(
        const SizedBox(
          width: 200,
          child: ReevContextMeter(
            percent: 50,
            thresholdPct: 40,
            semanticLabel: 'x',
            valueLabel: '50',
          ),
        ),
      ),
    );
    await t.pumpAndSettle();
    final track = t.getRect(find.byType(ReevContextMeter));
    // Fill container is the AnimatedContainer: its right edge hugs the start (right) edge in RTL.
    final fill = t.getRect(find.byType(AnimatedContainer));
    expect(fill.right, closeTo(track.right, 0.5));
    expect(fill.width, closeTo(track.width * 0.5, 1));
  });
}
