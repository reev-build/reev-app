import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

Widget _row(String s) => Padding(
  padding: const EdgeInsets.symmetric(vertical: 2),
  child: ReevPillRow(
    variant: ReevRowVariant.flat,
    title: s,
    leading: const Icon(Icons.terminal),
    onTap: () {},
  ),
);

Widget _app(TextDirection dir, Widget body, {bool reduce = false}) =>
    MaterialApp(
      theme: ReevTheme.zaiDark(),
      debugShowCheckedModeBanner: false,
      builder: (c, child) => MediaQuery(
        data: MediaQuery.of(c).copyWith(disableAnimations: reduce),
        child: Directionality(textDirection: dir, child: child!),
      ),
      home: Scaffold(
        body: Padding(padding: const EdgeInsets.all(12), child: body),
      ),
    );

ReevWorkGroup _group(
  bool ar, {
  required bool running,
  ReevWorkGroupMode mode = ReevWorkGroupMode.auto,
  bool? expanded,
}) => ReevWorkGroup(
  running: running,
  mode: mode,
  expanded: expanded,
  workingLabel: ar
      ? (running ? 'يعمل منذ 12 ثانية' : 'عمل لمدة 34 ثانية')
      : (running ? 'Working for 12s' : 'Worked for 34s'),
  barTitle: ar
      ? 'تخطيط تصميم واجهة محادثة الوكيل الذكي'
      : 'Planning the agent chat UI design',
  children: [
    _row(ar ? 'قراءة src/app.ts' : 'Read src/app.ts'),
    _row(ar ? 'تشغيل flutter test' : 'Run flutter test'),
    _row(ar ? 'تعديل pubspec.yaml' : 'Edit pubspec.yaml'),
  ],
);

Widget _sheet(bool ar) => ListView(
  children: [
    _group(ar, running: true),
    const SizedBox(height: 16),
    _group(ar, running: true, mode: ReevWorkGroupMode.expanded),
    const SizedBox(height: 16),
    _group(ar, running: false),
    const SizedBox(height: 16),
    _group(ar, running: false, mode: ReevWorkGroupMode.expanded),
    const SizedBox(height: 16),
    _group(ar, running: false, mode: ReevWorkGroupMode.hidden),
  ],
);

void main() {
  test('resolveWorkGroupExpanded', () {
    for (final running in [true, false]) {
      expect(
        resolveWorkGroupExpanded(ReevWorkGroupMode.auto, running: running),
        isFalse,
      );
      expect(
        resolveWorkGroupExpanded(ReevWorkGroupMode.expanded, running: running),
        isTrue,
      );
    }
  });

  for (final dir in TextDirection.values) {
    testWidgets('work group states ${dir.name}', (t) async {
      t.view.physicalSize = const Size(780, 1500);
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      await t.pumpWidget(_app(dir, _sheet(dir == TextDirection.rtl)));
      await t.pump(const Duration(milliseconds: 400));
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/work_group_${dir.name}.png'),
      );
    });
  }

  testWidgets('auto: live bar while running, gone when done; log toggles', (
    t,
  ) async {
    final h = t.ensureSemantics();
    Widget build(bool running) => _app(
      TextDirection.ltr,
      SingleChildScrollView(child: _group(false, running: running)),
    );
    await t.pumpWidget(build(true));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.byType(ReevWorkBar), findsOneWidget);
    expect(find.text('Planning the agent chat UI design'), findsOneWidget);
    expect(find.text('Read src/app.ts'), findsNothing);
    // Expand the log during work: bar stays, rows appear.
    await t.tap(find.text('Working for 12s'));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.byType(ReevWorkBar), findsOneWidget);
    expect(find.text('Read src/app.ts'), findsOneWidget);
    // Answer arrives: bar steps away, log collapsed behind the line.
    await t.pumpWidget(build(false));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.byType(ReevWorkBar), findsNothing);
    expect(find.text('Read src/app.ts'), findsNothing);
    expect(find.text('Worked for 34s'), findsOneWidget);
    await t.tap(find.text('Worked for 34s'));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.text('Read src/app.ts'), findsOneWidget);
    expect(
      find.byWidgetPredicate(
        (w) =>
            w is Semantics &&
            w.properties.expanded == true &&
            w.properties.label == 'Worked for 34s',
      ),
      findsOneWidget,
    );
    h.dispose();
  });

  testWidgets('one group per reply holds every step: one line, one bar', (
    t,
  ) async {
    t.view.physicalSize = const Size(780, 3000);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final steps = [for (var i = 0; i < 12; i++) _row('Step $i')];
    Widget build(bool running, bool open) => _app(
      TextDirection.ltr,
      SingleChildScrollView(
        child: ReevWorkGroup(
          running: running,
          expanded: open,
          workingLabel: running ? 'Working for 40s' : 'Worked for 40s',
          barTitle: 'Running flutter test',
          children: steps,
        ),
      ),
    );
    await t.pumpWidget(build(true, true));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.byType(ReevWorkBar), findsOneWidget);
    expect(find.byType(ReevWorkingLine), findsOneWidget);
    for (var i = 0; i < 12; i++) {
      expect(find.text('Step $i'), findsOneWidget);
    }
    await t.pumpWidget(build(false, false));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.byType(ReevWorkBar), findsNothing);
    expect(find.byType(ReevWorkingLine), findsOneWidget);
    expect(find.text('Step 0'), findsNothing);
  });

  testWidgets('status text follows the current step', (t) async {
    Widget build(String s) => _app(
      TextDirection.ltr,
      ReevWorkGroup(
        running: true,
        workingLabel: 'Working for 3s',
        barTitle: s,
        children: const [],
      ),
    );
    await t.pumpWidget(build('Reading app.ts'));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.text('Reading app.ts'), findsOneWidget);
    await t.pumpWidget(build('Running flutter test'));
    await t.pump(const Duration(milliseconds: 400));
    expect(find.text('Running flutter test'), findsOneWidget);
    expect(find.text('Reading app.ts'), findsNothing);
  });

  testWidgets('hidden: plain rows, no bar and no toggle line', (t) async {
    await t.pumpWidget(
      _app(
        TextDirection.ltr,
        _group(false, running: true, mode: ReevWorkGroupMode.hidden),
      ),
    );
    await t.pump(const Duration(milliseconds: 100));
    expect(find.byType(ReevWorkBar), findsNothing);
    expect(find.byType(ReevWorkingLine), findsNothing);
    expect(find.text('Read src/app.ts'), findsOneWidget);
  });

  testWidgets('reduced motion: running bar is static', (t) async {
    await t.pumpWidget(
      _app(TextDirection.ltr, _group(false, running: true), reduce: true),
    );
    await t.pump(const Duration(milliseconds: 50));
    expect(find.byType(ReevWorkBar), findsOneWidget);
    expect(t.binding.hasScheduledFrame, isFalse);
  });

  testWidgets('running bar animates', (t) async {
    await t.pumpWidget(
      _app(TextDirection.ltr, const ReevWorkBar(title: 'x', running: true)),
    );
    await t.pump(const Duration(milliseconds: 100));
    expect(t.binding.hasScheduledFrame, isTrue);
  });

  testWidgets('done bar is static', (t) async {
    await t.pumpWidget(
      _app(TextDirection.ltr, const ReevWorkBar(title: 'x', running: false)),
    );
    await t.pump(const Duration(milliseconds: 100));
    expect(t.binding.hasScheduledFrame, isFalse);
  });

  testWidgets('tap targets and labels', (t) async {
    final h = t.ensureSemantics();
    t.view.physicalSize = const Size(780, 1500);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    await t.pumpWidget(
      _app(TextDirection.rtl, _group(true, running: false), reduce: true),
    );
    await t.pump(const Duration(milliseconds: 100));
    await expectLater(t, meetsGuideline(iOSTapTargetGuideline));
    await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
    h.dispose();
  });
}
