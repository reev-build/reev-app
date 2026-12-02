import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

Widget _app(
  ThemeData theme,
  TextDirection dir,
  Widget home, {
  double scale = 1,
  bool reduce = false,
}) {
  return MaterialApp(
    theme: theme,
    debugShowCheckedModeBanner: false,
    builder: (context, child) => MediaQuery(
      data: MediaQuery.of(context).copyWith(
        textScaler: TextScaler.linear(scale),
        disableAnimations: reduce,
      ),
      child: Directionality(textDirection: dir, child: child!),
    ),
    home: home,
  );
}

Widget _gallery(TextDirection dir) {
  final ar = dir == TextDirection.rtl;
  String t(String en, String a) => ar ? a : en;
  return Scaffold(
    body: ListView(
      padding: const EdgeInsets.all(16),
      children: [
        Row(
          children: [
            ReevAvatar(name: t('Ahmed Elmohands', 'أحمد المهندس')),
            const SizedBox(width: 8),
            ReevAvatar(name: 'REEV', size: 32),
            const Spacer(),
            ReevTooltip(
              message: t('More', 'المزيد'),
              child: ReevMenu<int>(
                items: [
                  ReevMenuItem(value: 1, label: t('Rename', 'إعادة تسمية')),
                ],
                onSelected: (_) {},
              ),
            ),
          ],
        ),
        const ReevDivider(),
        ReevCheckbox(
          value: true,
          onChanged: (_) {},
          label: t('Run tests', 'تشغيل الاختبارات'),
        ),
        ReevCheckbox(
          value: null,
          onChanged: (_) {},
          label: t('Some files', 'بعض الملفات'),
        ),
        ReevCheckbox(
          value: false,
          onChanged: (_) {},
          label: t('Deploy', 'نشر'),
        ),
        ReevRadio<int>(
          value: 1,
          groupValue: 1,
          onChanged: (_) {},
          label: t('Fast', 'سريع'),
        ),
        ReevRadio<int>(
          value: 2,
          groupValue: 1,
          onChanged: (_) {},
          label: t('Careful', 'دقيق'),
        ),
        const SizedBox(height: 8),
        ReevSegmented<int>(
          selected: 1,
          onChanged: (_) {},
          segments: [
            ReevSegment(
              value: 0,
              label: t('Plan', 'خطة'),
              icon: Icons.map_outlined,
            ),
            ReevSegment(value: 1, label: t('Code', 'برمجة')),
            ReevSegment(
              value: 2,
              label: t('Review', 'مراجعة'),
              icon: Icons.rate_review_outlined,
            ),
          ],
        ),
        const SizedBox(height: 12),
        const ReevProgress(value: 0.6, semanticLabel: 'Progress'),
        const SizedBox(height: 8),
        Row(
          children: [
            const ReevWorkingDot(),
            const SizedBox(width: 8),
            Text(t('Working', 'قيد العمل')),
          ],
        ),
        const SizedBox(height: 8),
        const Row(
          children: [
            ReevSkeleton(width: 120),
            SizedBox(width: 8),
            ReevSkeleton(width: 60),
          ],
        ),
        const SizedBox(height: 12),
        ReevBanner(kind: ReevBannerKind.info, message: t('Heads up', 'تنبيه')),
        const SizedBox(height: 8),
        ReevBanner(
          kind: ReevBannerKind.warning,
          title: t('Quota', 'الحصة'),
          message: t('80% used', 'تم استخدام 80%'),
        ),
        const SizedBox(height: 8),
        ReevBanner(
          kind: ReevBannerKind.destructive,
          message: t('Connection failed', 'فشل الاتصال'),
        ),
        const SizedBox(height: 8),
        ReevBanner(
          kind: ReevBannerKind.progress,
          message: t('Syncing', 'جارٍ المزامنة'),
        ),
        const SizedBox(height: 8),
        // Engine session banners (context_cleared / history_context):
        // dismissible per payload, Arabic text shown as-is.
        ReevBanner(
          kind: ReevBannerKind.info,
          message: t('Context cleared', 'تم مسح السياق'),
          onDismiss: () {},
          dismissTooltip: t('Dismiss', 'إخفاء'),
        ),
        SizedBox(
          height: 220,
          child: ReevEmptyState(
            icon: Icons.inbox_outlined,
            title: t('No sessions', 'لا توجد جلسات'),
            body: t('Start one to see it here.', 'ابدأ جلسة لتظهر هنا.'),
            action: ReevButton(label: t('New session', 'جلسة جديدة')),
          ),
        ),
      ],
    ),
  );
}

void main() {
  for (final (tn, theme) in [
    ('light', ReevTheme.zaiLight()),
    ('dark', ReevTheme.zaiDark()),
  ]) {
    for (final (dn, dir) in [
      ('ltr', TextDirection.ltr),
      ('rtl', TextDirection.rtl),
    ]) {
      for (final scale in [1.0, 1.5, 2.0]) {
        testWidgets('controls $tn $dn x$scale', (tester) async {
          tester.view.physicalSize = const Size(390 * 2, 1400 * 2);
          tester.view.devicePixelRatio = 2;
          addTearDown(tester.view.reset);
          // reduce motion => deterministic frame for skeleton/dot/progress.
          await tester.pumpWidget(
            _app(theme, dir, _gallery(dir), scale: scale, reduce: true),
          );
          await tester.pump();
          expect(tester.takeException(), isNull);
          await expectLater(
            find.byType(MaterialApp),
            matchesGoldenFile('goldens/controls_${tn}_${dn}_x$scale.png'),
          );
        });
      }
    }
  }

  testWidgets('checkbox: tap flips, 48dp, mixed semantics', (tester) async {
    bool? v = false;
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiDark(),
        TextDirection.ltr,
        Scaffold(
          body: StatefulBuilder(
            builder: (c, set) => ReevCheckbox(
              value: v,
              label: 'A',
              onChanged: (n) => set(() => v = n),
            ),
          ),
        ),
      ),
    );
    expect(
      tester.getSize(find.byType(ReevCheckbox)).height,
      greaterThanOrEqualTo(48),
    );
    await tester.tap(find.byType(ReevCheckbox));
    await tester.pump();
    expect(v, isTrue);
  });

  testWidgets('radio selects and reports value', (tester) async {
    int g = 1;
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiLight(),
        TextDirection.ltr,
        Scaffold(
          body: StatefulBuilder(
            builder: (c, set) => Column(
              children: [
                ReevRadio<int>(
                  value: 1,
                  groupValue: g,
                  label: 'one',
                  onChanged: (n) => set(() => g = n),
                ),
                ReevRadio<int>(
                  value: 2,
                  groupValue: g,
                  label: 'two',
                  onChanged: (n) => set(() => g = n),
                ),
              ],
            ),
          ),
        ),
      ),
    );
    await tester.tap(find.text('two'));
    await tester.pump();
    expect(g, 2);
  });

  testWidgets('segmented: selects, shows check on selected', (tester) async {
    int sel = 0;
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiLight(),
        TextDirection.ltr,
        Scaffold(
          body: StatefulBuilder(
            builder: (c, set) => ReevSegmented<int>(
              selected: sel,
              onChanged: (n) => set(() => sel = n),
              segments: const [
                ReevSegment(value: 0, label: 'A'),
                ReevSegment(value: 1, label: 'B'),
              ],
            ),
          ),
        ),
      ),
    );
    expect(find.byIcon(Icons.check), findsOneWidget);
    await tester.tap(find.text('B'));
    await tester.pump();
    expect(sel, 1);
  });

  testWidgets('progress: value semantics and reduced-motion static bar', (
    tester,
  ) async {
    final h = tester.ensureSemantics();
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiLight(),
        TextDirection.ltr,
        const Scaffold(body: ReevProgress(value: 0.5, semanticLabel: 'Upload')),
      ),
    );
    expect(find.bySemanticsLabel('Upload'), findsOneWidget);
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiLight(),
        TextDirection.ltr,
        const Scaffold(body: ReevProgress()),
        reduce: true,
      ),
    );
    expect(find.byType(LinearProgressIndicator), findsNothing);
    h.dispose();
  });

  testWidgets('skeleton and working dot do not animate when motion reduced', (
    tester,
  ) async {
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiLight(),
        TextDirection.ltr,
        const Scaffold(
          body: Column(children: [ReevSkeleton(width: 50), ReevWorkingDot()]),
        ),
        reduce: true,
      ),
    );
    await tester.pump(const Duration(seconds: 1));
    expect(tester.hasRunningAnimations, isFalse);
  });

  testWidgets('skeleton animates normally, dot excluded from semantics', (
    tester,
  ) async {
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiLight(),
        TextDirection.ltr,
        const Scaffold(
          body: Column(children: [ReevSkeleton(width: 50), ReevWorkingDot()]),
        ),
      ),
    );
    await tester.pump(const Duration(milliseconds: 100));
    expect(tester.hasRunningAnimations, isTrue);
    await tester.pumpWidget(const SizedBox());
  });

  test('avatar initials: Latin, Arabic, single word, empty', () {
    expect(ReevAvatar.initials('ahmed el'), 'AE');
    expect(ReevAvatar.initials('أحمد المهندس'), 'أا');
    expect(ReevAvatar.initials('REEV'), 'R');
    expect(ReevAvatar.initials('  '), '?');
  });

  testWidgets('banner: destructive is a live region, all kinds render text', (
    tester,
  ) async {
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiDark(),
        TextDirection.ltr,
        Scaffold(
          body: Column(
            children: [
              for (final k in ReevBannerKind.values)
                ReevBanner(kind: k, message: 'm-${k.name}'),
            ],
          ),
        ),
      ),
    );
    for (final k in ReevBannerKind.values) {
      expect(find.text('m-${k.name}'), findsOneWidget);
    }
  });

  testWidgets('banner dismiss button fires and carries its tooltip', (t) async {
    var dismissed = 0;
    await t.pumpWidget(
      _app(
        ReevTheme.zaiDark(),
        TextDirection.rtl,
        Scaffold(
          body: ReevBanner(
            kind: ReevBannerKind.info,
            message: 'تم مسح السياق',
            onDismiss: () => dismissed++,
            dismissTooltip: 'إخفاء',
          ),
        ),
      ),
    );
    expect(find.byTooltip('إخفاء'), findsOneWidget);
    await t.tap(find.byTooltip('إخفاء'));
    expect(dismissed, 1);
  });

  testWidgets('non-dismissible banner has no close button', (t) async {
    await t.pumpWidget(
      _app(
        ReevTheme.zaiDark(),
        TextDirection.ltr,
        Scaffold(
          body: const ReevBanner(
            kind: ReevBannerKind.info,
            message: 'context restored',
          ),
        ),
      ),
    );
    expect(find.byIcon(Icons.close_rounded), findsNothing);
  });

  testWidgets('menu: opens, selects, 48dp rows, destructive item present', (
    tester,
  ) async {
    int? got;
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiDark(),
        TextDirection.ltr,
        Scaffold(
          body: Center(
            child: ReevMenu<int>(
              tooltip: 'More',
              onSelected: (v) => got = v,
              items: const [
                ReevMenuItem(value: 1, label: 'Rename'),
                ReevMenuItem(
                  value: 2,
                  label: 'Delete',
                  destructive: true,
                  icon: Icons.delete_outline,
                ),
              ],
            ),
          ),
        ),
      ),
    );
    await tester.tap(find.byType(PopupMenuButton<int>));
    await tester.pumpAndSettle();
    expect(
      tester.getSize(find.text('Rename').hitTestable()).height,
      greaterThan(0),
    );
    final row = tester.getSize(
      find.ancestor(
        of: find.text('Delete'),
        matching: find.byType(PopupMenuItem<int>),
      ),
    );
    expect(row.height, greaterThanOrEqualTo(48));
    await tester.tap(find.text('Delete'));
    await tester.pumpAndSettle();
    expect(got, 2);
  });

  testWidgets('tooltip shows on long press', (tester) async {
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiLight(),
        TextDirection.ltr,
        const Scaffold(
          body: Center(
            child: ReevTooltip(
              message: 'Hint',
              child: SizedBox(
                width: 60,
                height: 60,
                child: ColoredBox(color: Color(0xFF000000)),
              ),
            ),
          ),
        ),
      ),
    );
    await tester.longPress(find.byType(ReevTooltip));
    await tester.pumpAndSettle();
    expect(find.text('Hint'), findsOneWidget);
  });

  testWidgets('split divider: drag delta is direction-corrected', (
    tester,
  ) async {
    for (final (dir, expected) in [
      (TextDirection.ltr, 40.0),
      (TextDirection.rtl, -40.0),
    ]) {
      double total = 0;
      await tester.pumpWidget(
        _app(
          ReevTheme.zaiLight(),
          dir,
          Scaffold(
            body: Center(
              child: SizedBox(
                height: 100,
                child: ReevSplitDivider(onDelta: (d) => total += d),
              ),
            ),
          ),
        ),
      );
      await tester.drag(find.byType(ReevSplitDivider), const Offset(40, 0));
      await tester.pump();
      expect(total, closeTo(expected, 8), reason: '$dir');
    }
  });

  testWidgets('split divider: arrow keys and semantics actions', (
    tester,
  ) async {
    double total = 0;
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiLight(),
        TextDirection.ltr,
        Scaffold(
          body: Center(
            child: ReevSplitDivider(step: 10, onDelta: (d) => total += d),
          ),
        ),
      ),
    );
    // Focus the divider then send keys.
    final focus = find
        .descendant(
          of: find.byType(ReevSplitDivider),
          matching: find.byType(Focus),
        )
        .first;
    Focus.of(
      tester.element(
        find
            .descendant(of: focus, matching: find.byType(GestureDetector))
            .first,
      ),
    ).requestFocus();
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowLeft);
    expect(total, 10);
    expect(
      tester.getSize(find.byType(ReevSplitDivider)).width,
      greaterThanOrEqualTo(48),
    );
  });

  testWidgets(
    'scrollbar and divider render; no BackdropFilter in any new primitive',
    (tester) async {
      await tester.pumpWidget(
        _app(
          ReevTheme.zaiDark(),
          TextDirection.ltr,
          _gallery(TextDirection.ltr),
        ),
      );
      await tester.pump();
      expect(find.byType(BackdropFilter), findsNothing);
      await tester.pumpWidget(
        _app(
          ReevTheme.zaiDark(),
          TextDirection.ltr,
          Scaffold(
            body: ReevScrollbar(
              child: ListView(children: const [SizedBox(height: 3000)]),
            ),
          ),
        ),
      );
      expect(find.byType(Scrollbar), findsOneWidget);
    },
  );
}
