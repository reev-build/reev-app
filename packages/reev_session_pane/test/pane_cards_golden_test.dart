// Goldens: ChatErrorBanner, MessageChangeSummaryPanel (expanded),
// WorkflowPermissionHoles. en + ar, phone viewports only.
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

class _Scene extends StatelessWidget {
  const _Scene();
  @override
  Widget build(BuildContext context) {
    return ListView(
      padding: const EdgeInsets.all(10),
      children: const [
        ChatErrorBanner(
          error: PaneUiError(
              code: 'WHATEVER',
              message: 'Failed to send. Try again later.',
              detail: 'stack',
              traceId: 'T1'),
          onRetry: _noop,
          onDismiss: _noop,
        ),
        SizedBox(height: 12),
        MessageChangeSummaryPanel(
          summary: PaneChangeSummary(files: [
            ChangeSummaryFile(
                path: 'lib/src/widgets/row_view.dart',
                added: 42,
                removed: 7,
                hasDiff: true),
            ChangeSummaryFile(path: 'README.md', added: 3, hasDiff: true),
          ]),
          onToggleFiles: _noop,
          onOpenDiff: _noopDiff,
        ),
        SizedBox(height: 12),
        WorkflowPermissionHoles(holes: [
          WorkflowPermissionHole(siteId: 'h1', name: 'Pick vendor'),
          WorkflowPermissionHole(siteId: 'h2', name: 'Budget cap'),
        ]),
      ],
    );
  }

  static void _noop() {}
  static void _noopDiff(String _) {}
}

Widget _app({required bool rtl}) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiLight(),
      locale: Locale(rtl ? 'ar' : 'en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: const Scaffold(body: _Scene()),
    );

void main() {
  const sizes = {
    '390x844': Size(390, 844),
    '412x915': Size(412, 915),
    '430x932': Size(430, 932),
  };
  for (final rtl in [false, true]) {
    for (final e in sizes.entries) {
      testWidgets('pane_cards ${rtl ? "ar" : "en"} ${e.key}', (t) async {
        t.view.physicalSize = e.value;
        t.view.devicePixelRatio = 1.0;
        addTearDown(t.view.reset);
        await t.pumpWidget(_app(rtl: rtl));
        await t.pumpAndSettle();
        await t.tap(find.byKey(const Key('cs-toggle')));
        await t.pumpAndSettle();
        await expectLater(
          find.byType(Scaffold),
          matchesGoldenFile(
              'goldens/pane_cards_${rtl ? "ar" : "en"}_${e.key}.png'),
        );
      });
    }
  }
}
