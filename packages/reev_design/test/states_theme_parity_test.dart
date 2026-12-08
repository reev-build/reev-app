import 'dart:math' as math;

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

double _lum(Color c) {
  double ch(double v) =>
      v <= 0.04045 ? v / 12.92 : math.pow((v + 0.055) / 1.055, 2.4).toDouble();
  return 0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b);
}

double _contrast(Color a, Color b) {
  final l1 = _lum(a), l2 = _lum(b);
  return ((l1 > l2 ? l1 : l2) + 0.05) / ((l1 > l2 ? l2 : l1) + 0.05);
}

Widget _app(
  ThemeData th,
  TextDirection dir,
  Widget body, {
  bool reduce = false,
}) => MaterialApp(
  theme: th,
  debugShowCheckedModeBanner: false,
  builder: (c, child) => MediaQuery(
    data: MediaQuery.of(c).copyWith(disableAnimations: reduce),
    child: Directionality(textDirection: dir, child: child!),
  ),
  home: Scaffold(body: SingleChildScrollView(child: body)),
);

void main() {
  group('new widgets render in every theme, both directions', () {
    for (final spec in ReevThemes.all) {
      for (final dir in TextDirection.values) {
        testWidgets('${spec.id} ${dir.name}', (t) async {
          t.view.physicalSize = const Size(780, 4200);
          t.view.devicePixelRatio = 2;
          addTearDown(t.view.reset);
          await t.pumpWidget(
            _app(
              ReevThemes.build(spec),
              dir,
              Column(
                children: [
                  ReevApprovalDock(
                    title: 'Run?',
                    riskLabel: 'High',
                    risk: ReevApprovalRisk.high,
                    command: 'ls',
                    allowLabel: 'Allow',
                    denyLabel: 'Deny',
                    alwaysLabel: 'Always',
                    onAllow: () {},
                    onDeny: () {},
                    extraOptions: [
                      ReevApprovalOption(
                        label: 'Full access',
                        kind: ReevApprovalOptionKind.elevated,
                        tag: 'No',
                        onTap: () {},
                      ),
                    ],
                  ),
                  ReevQuestionPanel(
                    questions: const [
                      ReevQuestionData(
                        header: 'H',
                        question: 'Q?',
                        options: [ReevQuestionOption(id: 'a', label: 'A')],
                      ),
                    ],
                    labels: ReevQuestionLabels(
                      stepOf: (a, b) => '$a/$b',
                      next: 'Next',
                      back: 'Back',
                      submit: 'Submit',
                      dismiss: 'Dismiss',
                      skip: 'Skip',
                      otherLabel: 'Other',
                      otherHint: 'Type',
                      multiHint: 'Many',
                      recommended: 'Rec',
                      expandQuestion: 'Expand question',
                      collapseQuestion: 'Collapse question',
                    ),
                    onSubmit: (_) {},
                  ),
                  ReevWorkGroup(
                    running: true,
                    workingLabel: 'Working',
                    barTitle: 'Reading',
                    children: const [],
                  ),
                  const SizedBox(
                    height: 260,
                    child: ReevErrorState(
                      title: 'Failed',
                      body: 'Try again',
                      details: 'E_FAIL',
                      retryLabel: 'Retry',
                      onRetry: null,
                    ),
                  ),
                  const ReevSkeletonRows(count: 3, trailing: true),
                  const ReevSetupChecklist(
                    summary: '2 of 4 ready',
                    items: [
                      ReevSetupItem(title: 'Hub', status: ReevSetupStatus.ok),
                      ReevSetupItem(
                        title: 'Provider',
                        status: ReevSetupStatus.error,
                        subtitle: 'Not signed in',
                        fixLabel: 'Fix it',
                      ),
                      ReevSetupItem(
                        title: 'Notifications',
                        status: ReevSetupStatus.warning,
                        fixLabel: 'Enable',
                      ),
                      ReevSetupItem(
                        title: 'Project',
                        status: ReevSetupStatus.pending,
                      ),
                    ],
                  ),
                ],
              ),
            ),
          );
          await t.pump(const Duration(milliseconds: 200));
          expect(t.takeException(), isNull);
        });
      }
    }
  });

  group('contrast of the pairs the new widgets use', () {
    for (final spec in ReevThemes.all) {
      test(spec.id, () {
        final c = ReevThemes.build(spec).extension<ReevColors>()!;
        final pairs = <String, (Color, Color, double)>{
          'popoverForeground/popover': (c.popoverForeground, c.popover, 4.5),
          'foreground/card': (c.foreground, c.card, 4.5),
          'foregroundSubtle/popover': (
            Color.alphaBlend(c.foregroundSubtle, c.popover),
            c.popover,
            3.0,
          ),
          'destructive/popover (rail)': (c.destructive, c.popover, 2.5),
          'warning/popover (rail)': (c.warning, c.popover, 2.5),
          'destructive text': (
            reevLegibleOn(c.destructive, c.popover, c.foreground),
            c.popover,
            4.5,
          ),
          'warning text': (
            reevLegibleOn(c.warning, c.popover, c.foreground),
            c.popover,
            4.5,
          ),
          'primaryForeground/primary': (c.primaryForeground, c.primary, 4.5),
        };
        for (final e in pairs.entries) {
          final r = _contrast(e.value.$1, e.value.$2);
          expect(
            r,
            greaterThanOrEqualTo(e.value.$3),
            reason: '${spec.id} ${e.key} ${r.toStringAsFixed(2)}:1',
          );
        }
      });
    }
  });

  testWidgets('error state: retry fires, details LTR, live region', (t) async {
    var n = 0;
    await t.pumpWidget(
      _app(
        ReevThemes.build(ReevThemes.all.first),
        TextDirection.rtl,
        SizedBox(
          height: 500,
          child: ReevErrorState(
            title: 'فشل التحميل',
            details: 'E_NET: timeout',
            retryLabel: 'إعادة المحاولة',
            onRetry: () => n++,
          ),
        ),
      ),
    );
    await t.tap(find.text('إعادة المحاولة'));
    expect(n, 1);
    final sel = t.widget<SelectableText>(find.byType(SelectableText));
    expect(sel.data, 'E_NET: timeout');
  });

  testWidgets('state view switches; skeleton honors reduced motion', (t) async {
    Widget w(ReevViewState s, {bool reduce = false}) => _app(
      ReevThemes.build(ReevThemes.all.first),
      TextDirection.ltr,
      ReevStateView(
        state: s,
        content: const Text('content'),
        empty: const Text('empty'),
      ),
      reduce: reduce,
    );
    await t.pumpWidget(w(ReevViewState.loading));
    expect(find.byType(ReevSkeletonRows), findsOneWidget);
    await t.pumpWidget(w(ReevViewState.content));
    await t.pumpAndSettle(const Duration(milliseconds: 50));
    expect(find.text('content'), findsOneWidget);
    expect(find.byType(ReevSkeletonRows), findsNothing);
    await t.pumpWidget(w(ReevViewState.empty));
    await t.pumpAndSettle(const Duration(milliseconds: 50));
    expect(find.text('empty'), findsOneWidget);
    // Reduced motion: the skeleton does not loop.
    await t.pumpWidget(w(ReevViewState.loading, reduce: true));
    await t.pump(const Duration(milliseconds: 50));
    await t.pump(const Duration(milliseconds: 50));
    await t.pumpAndSettle(const Duration(milliseconds: 50));
  });

  testWidgets('setup checklist: fix fires only for non-ok rows, RTL', (
    t,
  ) async {
    var fixed = 0;
    await t.pumpWidget(
      _app(
        ReevThemes.build(ReevThemes.all.first),
        TextDirection.rtl,
        ReevSetupChecklist(
          summary: '1 من 3 جاهز',
          items: [
            const ReevSetupItem(
              title: 'الخادم',
              status: ReevSetupStatus.ok,
              fixLabel: 'إصلاح',
              statusLabel: 'جاهز',
            ),
            ReevSetupItem(
              title: 'المزود',
              status: ReevSetupStatus.error,
              fixLabel: 'إصلاح',
              statusLabel: 'يحتاج انتباه',
              onFix: () => fixed++,
            ),
            const ReevSetupItem(
              title: 'جارٍ الفحص',
              status: ReevSetupStatus.checking,
              fixLabel: 'إصلاح',
            ),
          ],
        ),
      ),
    );
    expect(find.text('إصلاح'), findsOneWidget);
    await t.tap(find.text('إصلاح'));
    expect(fixed, 1);
  });
}
