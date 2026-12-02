import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/logic/workflow_graph.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/card_chrome.dart';

/// The card chrome in one static frame: a live header (running kind sweep,
/// detail string, both ghost buttons, expanded chevron) with its footer,
/// then a stopped-superseded-style header (reason + resumable words, a
/// leading chip forcing the cluster onto its own line) with its footer.
Widget goldenSurface({required bool arabic}) {
  final en = !arabic;
  return Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      WorkflowCardHeader(
        kind: en ? 'Workflow running' : 'مسار العمل قيد التشغيل',
        name: 'content-pipeline',
        live: true,
        status: const WorkflowRunStatus(status: RunStatus.running),
        detail: '3/8 ${en ? "steps" : "خطوات"}',
        detailTitle: 'haiku 4.5 · provider/model\$high',
        expanded: true,
        onToggle: () {},
        onOpenDetails: () {},
      ),
      const SizedBox(height: 8),
      WorkflowCardFooter(
        status: RunStatus.running,
        parts: en
            ? const ['3 phases', '2 rounds', '12.4k tokens']
            : const ['3 مراحل', 'جولتان', '12.4k رمز'],
      ),
      const SizedBox(height: 24),
      WorkflowCardHeader(
        kind: en ? 'Workflow stopped' : 'توقف مسار العمل',
        name: en ? 'nightly-media-transcode-pipeline' : 'خط-معالجة-الوسائط-الليلي',
        leading: Container(
          padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 2),
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(999),
            border: Border.all(color: const Color(0x44FFFFFF)),
          ),
          child: Text(en ? '1 question' : 'سؤال واحد',
              style: const TextStyle(fontSize: 12)),
        ),
        status: const WorkflowRunStatus(
            run: WorkflowRun(
                status: RunStatus.stopped,
                stopReason: 'user',
                resumable: true)),
        detail: '5/8 ${en ? "steps" : "خطوات"}',
        expanded: false,
        onToggle: () {},
        onOpenDetails: () {},
      ),
      const SizedBox(height: 8),
      WorkflowCardFooter(
        status: RunStatus.stopped,
        parts: en ? const ['4 phases'] : const ['4 مراحل'],
        trailing: Text(en ? 'Resume' : 'استئناف',
            style: const TextStyle(fontSize: 12)),
      ),
    ],
  );
}

void main() {
  const sizes = [Size(390, 844), Size(412, 915), Size(430, 932)];

  Future<void> shot(
      WidgetTester t, Size sz, Brightness b, bool arabic, String name) async {
    t.view.physicalSize = Size(sz.width * 2.75, sz.height * 2.75);
    t.view.devicePixelRatio = 2.75;
    addTearDown(t.view.reset);
    await t.pumpWidget(RepaintBoundary(
      key: const Key('shot'),
      child: MaterialApp(
        debugShowCheckedModeBanner: false,
        locale: arabic ? const Locale('ar') : const Locale('en'),
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
        theme: b == Brightness.dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
        home: MediaQuery(
          data: MediaQueryData(size: sz),
          child: Scaffold(
            body: Padding(
              padding: const EdgeInsets.all(16),
              child: goldenSurface(arabic: arabic),
            ),
          ),
        ),
      ),
    ));
    // Deterministic sweep/pulse phase across runs.
    await t.pump();
    await t.pump(const Duration(milliseconds: 900));
    await expectLater(
        find.byKey(const Key('shot')),
        matchesGoldenFile(
            'goldens/${name}_${sz.width.toInt()}x${sz.height.toInt()}.png'));
  }

  for (final sz in sizes) {
    final tag = '${sz.width.toInt()}x${sz.height.toInt()}';
    testWidgets('card chrome dark $tag',
        (t) => shot(t, sz, Brightness.dark, false, 'workflow_card_dark'));
    testWidgets('card chrome light $tag',
        (t) => shot(t, sz, Brightness.light, false, 'workflow_card_light'));
    testWidgets('card chrome ar dark $tag',
        (t) => shot(t, sz, Brightness.dark, true, 'workflow_card_ar_dark'));
  }
}
