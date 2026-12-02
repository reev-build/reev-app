import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

ReevGenUiWebLabels _labels(bool ar) => ReevGenUiWebLabels(
  loadingLabel: ar ? 'جارٍ تحميل الأداة' : 'Loading widget',
  errorTitle: ar ? 'تعذر عرض الأداة' : 'Could not render widget',
  retryLabel: ar ? 'إعادة المحاولة' : 'Retry',
  libraryMissingTitle: ar ? 'المكتبة غير متوفرة' : 'Library not available',
  libraryMissingBody: ar
      ? 'هذه الأداة تحتاج إلى تنزيل مكتبتها مرة واحدة وأنت غير متصل.'
      : 'This widget needs a one-time library download and you are offline.',
  snapshotLabel: ar ? 'لقطة سابقة للأداة' : 'Previous snapshot of the widget',
  expandLabel: ar ? 'توسيع' : 'Expand',
  collapseLabel: ar ? 'طي' : 'Collapse',
);

Widget _app(Widget child, TextDirection dir) => MaterialApp(
  theme: ReevTheme.zaiDark(),
  debugShowCheckedModeBanner: false,
  builder: (c, ch) => MediaQuery(
    data: MediaQuery.of(c).copyWith(disableAnimations: true),
    child: Directionality(textDirection: dir, child: ch!),
  ),
  home: Scaffold(
    body: Align(
      alignment: Alignment.topCenter,
      child: Padding(
        padding: const EdgeInsets.all(ReevSpacing.s3),
        child: child,
      ),
    ),
  ),
);

Widget _snapshot() => Container(
  color: const Color(0xFF1E3A5F),
  alignment: Alignment.center,
  child: const Text('SNAPSHOT'),
);

void main() {
  testWidgets('error state: title, detail and retry fire', (t) async {
    var retries = 0;
    await t.pumpWidget(
      _app(
        ReevGenUiWebCard(
          state: ReevGenUiWebState.error,
          labels: _labels(false),
          title: 'Chart',
          errorDetail: 'WebView crashed',
          onRetry: () => retries++,
        ),
        TextDirection.ltr,
      ),
    );
    expect(find.text('Could not render widget'), findsOneWidget);
    expect(find.text('WebView crashed'), findsOneWidget);
    await t.tap(find.text('Retry'));
    expect(retries, 1);
  });

  testWidgets('library missing: body shows, retry fires', (t) async {
    var retries = 0;
    await t.pumpWidget(
      _app(
        ReevGenUiWebCard(
          state: ReevGenUiWebState.libraryMissing,
          labels: _labels(false),
          onRetry: () => retries++,
        ),
        TextDirection.ltr,
      ),
    );
    expect(find.text('Library not available'), findsOneWidget);
    expect(find.textContaining('one-time library download'), findsOneWidget);
    await t.tap(find.text('Retry'));
    expect(retries, 1);
  });

  testWidgets('loading: skeleton with a live label, no retry', (t) async {
    await t.pumpWidget(
      _app(
        ReevGenUiWebCard(
          state: ReevGenUiWebState.loading,
          labels: _labels(false),
        ),
        TextDirection.ltr,
      ),
    );
    expect(find.byType(ReevSkeletonRows), findsOneWidget);
    expect(find.text('Retry'), findsNothing);
  });

  testWidgets('content: expand toggles, button is 44 and exposes state', (
    t,
  ) async {
    bool? expanded;
    await t.pumpWidget(
      _app(
        ReevGenUiWebCard(
          state: ReevGenUiWebState.content,
          labels: _labels(false),
          title: 'Chart',
          snapshot: _snapshot(),
          onExpandChanged: (v) => expanded = v,
        ),
        TextDirection.ltr,
      ),
    );
    final button = find.byTooltip('Expand');
    expect(button, findsOneWidget);
    final size = t.getSize(button);
    expect(size.width, greaterThanOrEqualTo(44));
    expect(size.height, greaterThanOrEqualTo(44));
    await t.tap(button);
    expect(expanded, isTrue);
  });

  testWidgets('content: snapshot shows while child is null', (t) async {
    await t.pumpWidget(
      _app(
        ReevGenUiWebCard(
          state: ReevGenUiWebState.content,
          labels: _labels(false),
          snapshot: _snapshot(),
        ),
        TextDirection.ltr,
      ),
    );
    expect(find.text('SNAPSHOT'), findsOneWidget);
  });

  testWidgets('non-content states hide the expand button', (t) async {
    await t.pumpWidget(
      _app(
        ReevGenUiWebCard(
          state: ReevGenUiWebState.error,
          labels: _labels(false),
          onExpandChanged: (_) {},
        ),
        TextDirection.ltr,
      ),
    );
    expect(find.byTooltip('Expand'), findsNothing);
  });

  // Goldens: one per state, both directions.
  final scenes = <String, ReevGenUiWebCard Function(bool ar)>{
    'loading': (ar) => ReevGenUiWebCard(
      state: ReevGenUiWebState.loading,
      labels: _labels(ar),
      title: ar ? 'مخطط الاستخدام' : 'Usage chart',
    ),
    'error': (ar) => ReevGenUiWebCard(
      state: ReevGenUiWebState.error,
      labels: _labels(ar),
      title: ar ? 'مخطط الاستخدام' : 'Usage chart',
      errorDetail: ar ? 'تعطلت صفحة المعاينة' : 'The preview page crashed',
      onRetry: () {},
    ),
    'offline': (ar) => ReevGenUiWebCard(
      state: ReevGenUiWebState.libraryMissing,
      labels: _labels(ar),
      title: ar ? 'مخطط الاستخدام' : 'Usage chart',
      onRetry: () {},
    ),
    'collapsed': (ar) => ReevGenUiWebCard(
      state: ReevGenUiWebState.content,
      labels: _labels(ar),
      title: ar ? 'مخطط الاستخدام' : 'Usage chart',
      snapshot: _snapshot(),
      onExpandChanged: (_) {},
    ),
    'expanded': (ar) => ReevGenUiWebCard(
      state: ReevGenUiWebState.content,
      labels: _labels(ar),
      title: ar ? 'مخطط الاستخدام' : 'Usage chart',
      snapshot: _snapshot(),
      expanded: true,
      onExpandChanged: (_) {},
      child: Container(
        color: const Color(0xFF0F1B2D),
        alignment: Alignment.center,
        child: Text(ar ? 'أداة حية' : 'LIVE WIDGET'),
      ),
    ),
  };

  scenes.forEach((name, build) {
    for (final dir in TextDirection.values) {
      testWidgets('genui_web $name ${dir.name}', (t) async {
        t.view.physicalSize = const Size(390 * 2, 844 * 2);
        t.view.devicePixelRatio = 2;
        addTearDown(t.view.reset);
        final ar = dir == TextDirection.rtl;
        await t.pumpWidget(_app(build(ar), dir));
        await t.pump(const Duration(milliseconds: 300));
        expect(t.takeException(), isNull);
        await expectLater(
          find.byType(ReevGenUiWebCard),
          matchesGoldenFile('goldens/genui_web_${name}_${dir.name}.png'),
        );
      });
    }
  });
}
