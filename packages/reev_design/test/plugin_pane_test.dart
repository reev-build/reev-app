import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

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

ReevPluginPaneLabels _l(bool ar) => ReevPluginPaneLabels(
  refreshLabel: ar ? 'تحديث' : 'Refresh',
  expandLabel: ar ? 'توسيع اللوحة' : 'Expand pane',
  collapseLabel: ar ? 'تصغير اللوحة' : 'Collapse pane',
  closeLabel: ar ? 'إغلاق' : 'Close',
  sandboxLabel: ar ? 'معزول' : 'Sandboxed',
  loadingTitle: ar ? 'جارٍ تحميل التطبيق...' : 'Loading app...',
  progressLabel: ar ? 'جارٍ التحميل' : 'Loading',
  installTitle: ar
      ? 'يلزم تثبيت هذا التطبيق'
      : 'This app needs to be installed',
  installBody: ar
      ? 'سيُنزَّل التطبيق ويعمل داخل بيئة معزولة، ولن يصل إلى ملفاتك.'
      : 'The app is downloaded and runs in a sandbox. It cannot reach your files.',
  installAction: ar ? 'تثبيت' : 'Install',
  installingLabel: ar ? 'جارٍ التثبيت...' : 'Installing...',
  errorTitle: ar ? 'تعذّر عرض التطبيق' : 'Could not show the app',
  retryLabel: ar ? 'إعادة المحاولة' : 'Try again',
  emptyTitle: ar ? 'لا شيء لعرضه بعد' : 'Nothing to show yet',
);

Widget _fakeApp(bool ar) => Container(
  margin: const EdgeInsets.all(12),
  decoration: BoxDecoration(
    color: const Color(0xFF1F1F23),
    borderRadius: BorderRadius.circular(12),
    border: Border.all(color: const Color(0xFF3A3A40)),
  ),
  padding: const EdgeInsets.all(16),
  child: Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Text(
        ar ? 'تقرير المبيعات' : 'Sales report',
        style: const TextStyle(color: Color(0xFFEDEDED), fontSize: 18),
      ),
      const SizedBox(height: 12),
      for (final w in [0.9, 0.6, 0.75, 0.4])
        Padding(
          padding: const EdgeInsets.only(bottom: 8),
          child: FractionallySizedBox(
            widthFactor: w,
            child: const SizedBox(
              height: 18,
              child: ColoredBox(color: Color(0xFF4F8CFF)),
            ),
          ),
        ),
    ],
  ),
);

Widget _pane(
  ReevPluginPaneState s, {
  bool ar = true,
  bool installing = false,
  double? progress,
  bool expanded = false,
  List<String>? log,
}) => ReevPluginPane(
  state: s,
  labels: _l(ar),
  title: ar ? 'مخطط المبيعات التفاعلي' : 'Interactive sales chart',
  sourceLabel: ar ? 'من إضافة Acme Analytics' : 'From Acme Analytics',
  expanded: expanded,
  content: _fakeApp(ar),
  installSummary: ar ? '3 حزم · 2.6 MB' : '3 packages · 2.6 MB',
  installing: installing,
  installProgress: progress,
  errorBody: ar
      ? 'انتهت مهلة تحميل واجهة التطبيق.'
      : 'The app UI took too long to load.',
  emptyBody: ar
      ? 'ستظهر هنا واجهة الإضافة عند تشغيل أداتها.'
      : 'The plugin UI appears here when its tool runs.',
  onRefresh: () => log?.add('refresh'),
  onToggleExpand: () => log?.add('expand'),
  onClose: () => log?.add('close'),
  onInstall: () => log?.add('install'),
  onRetry: () => log?.add('retry'),
);

Future<void> _show(
  WidgetTester t,
  Widget w, {
  required Size size,
  required bool ar,
  double scale = 1,
}) async {
  _view(t, size);
  await t.pumpWidget(
    _host(
      w,
      dir: ar ? TextDirection.rtl : TextDirection.ltr,
      scale: scale,
      size: size,
    ),
  );
  await t.pumpAndSettle();
  expect(t.takeException(), isNull);
}

String _tag(Size s, bool ar, double scale) =>
    '${s.width.toInt()}_${ar ? 'rtl_ar' : 'ltr_en'}${scale == 1 ? '' : '_x2'}';

void main() {
  const sizes = [Size(390, 844), Size(430, 932)];
  // Install is the richest state: the full matrix.
  for (final sz in sizes) {
    for (final ar in [true, false]) {
      for (final scale in [1.0, 2.0]) {
        testWidgets('needs install ${_tag(sz, ar, scale)}', (t) async {
          await _show(
            t,
            _pane(ReevPluginPaneState.needsInstall, ar: ar),
            size: sz,
            ar: ar,
            scale: scale,
          );
          await expectLater(
            find.byType(MaterialApp),
            matchesGoldenFile(
              'goldens/plugin_pane_install_${_tag(sz, ar, scale)}.png',
            ),
          );
        });
        testWidgets('ready ${_tag(sz, ar, scale)}', (t) async {
          await _show(
            t,
            _pane(ReevPluginPaneState.ready, ar: ar),
            size: sz,
            ar: ar,
            scale: scale,
          );
          await expectLater(
            find.byType(MaterialApp),
            matchesGoldenFile(
              'goldens/plugin_pane_ready_${_tag(sz, ar, scale)}.png',
            ),
          );
        });
      }
    }
  }

  // Other states: Arabic 390 and English 430, plus 2.0 for the error.
  for (final s in [
    ReevPluginPaneState.loading,
    ReevPluginPaneState.error,
    ReevPluginPaneState.empty,
  ]) {
    for (final cfg in [
      (const Size(390, 844), true, 1.0),
      (const Size(430, 932), false, 1.0),
      (const Size(390, 844), true, 2.0),
    ]) {
      testWidgets('${s.name} ${_tag(cfg.$1, cfg.$2, cfg.$3)}', (t) async {
        await _show(
          t,
          _pane(s, ar: cfg.$2),
          size: cfg.$1,
          ar: cfg.$2,
          scale: cfg.$3,
        );
        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile(
            'goldens/plugin_pane_${s.name}_${_tag(cfg.$1, cfg.$2, cfg.$3)}.png',
          ),
        );
      });
    }
  }

  testWidgets('installing shows progress and hides the button (golden)', (
    t,
  ) async {
    await _show(
      t,
      _pane(ReevPluginPaneState.needsInstall, installing: true, progress: 0.4),
      size: sizes[0],
      ar: true,
    );
    expect(find.text('تثبيت'), findsNothing);
    expect(find.text('جارٍ التثبيت...'), findsWidgets);
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/plugin_pane_installing_390_rtl_ar.png'),
    );
  });

  testWidgets('callbacks: install, retry, close, expand, refresh', (t) async {
    final log = <String>[];
    await _show(
      t,
      _pane(ReevPluginPaneState.needsInstall, log: log),
      size: sizes[0],
      ar: true,
    );
    await t.ensureVisible(find.text('تثبيت'));
    await t.tap(find.text('تثبيت'));
    await t.tap(find.byTooltip('إغلاق'));
    await t.tap(find.byTooltip('توسيع اللوحة'));
    await t.tap(find.byTooltip('تحديث'));
    expect(log, ['install', 'close', 'expand', 'refresh']);
    await _show(
      t,
      _pane(ReevPluginPaneState.error, log: log),
      size: sizes[0],
      ar: true,
    );
    await t.tap(find.text('إعادة المحاولة'));
    expect(log.last, 'retry');
  });

  testWidgets(
    'expanded flips the expand control; refresh disabled while loading',
    (t) async {
      final log = <String>[];
      await _show(
        t,
        _pane(ReevPluginPaneState.loading, expanded: true, log: log),
        size: sizes[0],
        ar: true,
      );
      expect(find.byTooltip('تصغير اللوحة'), findsOneWidget);
      expect(find.byTooltip('توسيع اللوحة'), findsNothing);
      await t.tap(find.byTooltip('تحديث'));
      expect(log, isNot(contains('refresh')));
    },
  );

  testWidgets('chrome controls are at least 44dp', (t) async {
    await _show(
      t,
      _pane(ReevPluginPaneState.ready),
      size: sizes[0],
      ar: true,
      scale: 2,
    );
    for (final tip in ['إغلاق', 'توسيع اللوحة', 'تحديث']) {
      final s = t.getSize(find.byTooltip(tip));
      expect(s.width, greaterThanOrEqualTo(44), reason: tip);
      expect(s.height, greaterThanOrEqualTo(44), reason: tip);
    }
  });

  testWidgets('no technical details are shown', (t) async {
    await _show(
      t,
      _pane(ReevPluginPaneState.needsInstall),
      size: sizes[0],
      ar: true,
    );
    expect(find.textContaining('@acme'), findsNothing);
    expect(find.textContaining('ui://'), findsNothing);
    expect(find.textContaining('3 حزم'), findsOneWidget);
    await _show(t, _pane(ReevPluginPaneState.error), size: sizes[0], ar: true);
    expect(find.textContaining('csp'), findsNothing);
  });

  testWidgets('semantics: title is a header; sandbox badge is spoken', (
    t,
  ) async {
    final h = t.ensureSemantics();
    await _show(t, _pane(ReevPluginPaneState.ready), size: sizes[0], ar: true);
    final title = t.getSemantics(find.text('مخطط المبيعات التفاعلي'));
    expect(title.hasFlag(SemanticsFlag.isHeader), isTrue);
    expect(find.bySemanticsLabel(RegExp('معزول')), findsWidgets);
    h.dispose();
  });
}
