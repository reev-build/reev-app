import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/logic/workflow_graph.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/card_chrome.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/lucide_icons.dart';

Widget wrap(Widget child, {Size size = const Size(390, 200), Locale locale = const Locale('en')}) {
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    locale: locale,
    supportedLocales: const [Locale('en'), Locale('ar')],
    localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
    theme: ReevTheme.zaiDark(),
    home: MediaQuery(
      data: MediaQueryData(size: size),
      child: Scaffold(
        body: SizedBox(width: size.width, child: child),
      ),
    ),
  );
}

void main() {
  group('workflowRunKindMessageId', () {
    test('maps every status, pending reads started', () {
      expect(workflowRunKindMessageId(const WorkflowRun(status: RunStatus.pending)),
          'chat.toolCall.workflow.card.started');
      expect(workflowRunKindMessageId(const WorkflowRun(status: RunStatus.running)),
          'chat.toolCall.workflow.card.running');
      expect(workflowRunKindMessageId(const WorkflowRun(status: RunStatus.completed)),
          'chat.toolCall.workflow.card.completed');
      expect(workflowRunKindMessageId(const WorkflowRun(status: RunStatus.errored)),
          'chat.toolCall.workflow.card.errored');
      expect(workflowRunKindMessageId(const WorkflowRun(status: RunStatus.stopped)),
          'chat.toolCall.workflow.card.stopped');
    });

    test('stopped + superseded reads superseded', () {
      expect(
          workflowRunKindMessageId(const WorkflowRun(
              status: RunStatus.stopped, stopReason: 'superseded')),
          'chat.toolCall.workflow.card.superseded');
    });
  });

  group('WorkflowCardHeader', () {
    testWidgets('renders kind, name, detail and both buttons; callbacks fire',
        (t) async {
      var toggled = 0;
      var opened = 0;
      await t.pumpWidget(wrap(WorkflowCardHeader(
        kind: 'Workflow running',
        name: 'content-pipeline',
        live: true,
        detail: '3/8 steps',
        expanded: false,
        onToggle: () => toggled++,
        onOpenDetails: () => opened++,
      )));
      await t.pump();
      expect(find.text('content-pipeline'), findsOneWidget);
      expect(find.text('3/8 steps'), findsOneWidget);
      expect(find.byKey(const Key('workflow-card-header')), findsOneWidget);
      expect(find.byKey(const Key('workflow-card-kind')), findsOneWidget);
      expect(find.byKey(const Key('workflow-card-name')), findsOneWidget);
      expect(find.byKey(const Key('workflow-card-detail')), findsOneWidget);
      await t.tap(find.byKey(const Key('workflow-card-toggle')));
      await t.tap(find.byKey(const Key('workflow-card-open-details')));
      expect(toggled, 1);
      expect(opened, 1);
    });

    testWidgets('kind word swaps by value (wf-swap replays on change)',
        (t) async {
      var kind = 'Workflow running';
      await t.pumpWidget(wrap(StatefulBuilder(
        builder: (context, _) => WorkflowCardHeader(
            kind: kind, name: 'n', expanded: false, onToggle: () {}),
      )));
      await t.pump();
      expect(find.text('Workflow running'), findsOneWidget);
      // Rebuild with a new kind: the AnimatedSwitcher holds old + new.
      final element = t.element(find.byKey(const Key('workflow-card-kind')));
      element.markNeedsBuild();
      kind = 'Workflow completed';
      await t.pumpWidget(wrap(WorkflowCardHeader(
          kind: kind, name: 'n', expanded: false, onToggle: () {})));
      await t.pump();
      await t.pump(const Duration(milliseconds: 200));
      expect(find.text('Workflow completed'), findsOneWidget);
      expect(find.text('Workflow running'), findsNothing);
    });

    testWidgets('buttons absent without callbacks', (t) async {
      await t.pumpWidget(
          wrap(const WorkflowCardHeader(kind: 'Workflow ended', name: 'n', expanded: false)));
      await t.pump();
      expect(find.byKey(const Key('workflow-card-toggle')), findsNothing);
      expect(find.byKey(const Key('workflow-card-open-details')), findsNothing);
    });

    testWidgets('chevron rotates when expanded; default labels from l10n',
        (t) async {
      await t.pumpWidget(wrap(WorkflowCardHeader(
          kind: 'k', name: 'n', expanded: true, onToggle: () {})));
      await t.pump();
      final rotation =
          t.widget<AnimatedRotation>(find.byType(AnimatedRotation));
      expect(rotation.turns, .25);
      final toggle = t.widget<AnimatedRotation>(find
          .descendant(
              of: find.byKey(const Key('workflow-card-toggle')),
              matching: find.byType(AnimatedRotation)));
      expect(toggle.turns, .25);
      expect(
          find.byWidgetPredicate((w) =>
              w is Tooltip && w.message == 'Collapse tool details'),
          findsOneWidget);

      await t.pumpWidget(wrap(WorkflowCardHeader(
          kind: 'k',
          name: 'n',
          expanded: false,
          onToggle: () {},
          toggleLabel: 'Custom toggle')));
      await t.pump();
      expect(
          find.byWidgetPredicate(
              (w) => w is Tooltip && w.message == 'Custom toggle'),
          findsOneWidget);
    });

    testWidgets('wide: cluster stays on the header line', (t) async {
      await t.pumpWidget(wrap(
        WorkflowCardHeader(
            kind: 'Workflow running',
            name: 'content-pipeline',
            expanded: false,
            onToggle: () {}),
        size: const Size(800, 200),
      ));
      await t.pump();
      final iconY = t.getTopLeft(find.byKey(const Key('workflow-card-header'))).dy;
      final toggleY =
          t.getTopLeft(find.byKey(const Key('workflow-card-toggle'))).dy;
      expect(toggleY, lessThan(iconY + 40));
    });

    testWidgets('narrow: cluster wraps to its own line, name keeps 80px floor',
        (t) async {
      await t.pumpWidget(wrap(
        WorkflowCardHeader(
          kind: 'Workflow running',
          name: 'a-quite-long-workflow-script-name',
          status: const WorkflowRunStatus(status: RunStatus.running),
          detail: '3/8 steps · 2 agents working',
          expanded: false,
          onToggle: () {},
          onOpenDetails: () {},
        ),
        size: const Size(320, 200),
      ));
      await t.pump();
      final headerY =
          t.getTopLeft(find.byKey(const Key('workflow-card-header'))).dy;
      final toggleY =
          t.getTopLeft(find.byKey(const Key('workflow-card-toggle'))).dy;
      expect(toggleY, greaterThan(headerY + 20));
      // The cluster right-aligns on its own line.
      final toggleRight =
          t.getRect(find.byKey(const Key('workflow-card-toggle'))).right;
      expect(toggleRight, greaterThan(320 - 30));
      // The name is laid out at its 80px floor, not crushed to zero.
      final nameWidth =
          t.getSize(find.byKey(const Key('workflow-card-name'))).width;
      expect(nameWidth, greaterThanOrEqualTo(80));
    });
  });

  group('WorkflowRunStatus', () {
    testWidgets('lamp + word per status; pending default when both absent',
        (t) async {
      await t.pumpWidget(wrap(const WorkflowRunStatus()));
      await t.pump();
      expect(find.text('Pending'), findsOneWidget);
    });

    testWidgets('stopped appends the reason word only with a known reason',
        (t) async {
      await t.pumpWidget(wrap(const WorkflowRunStatus(
          run: WorkflowRun(status: RunStatus.stopped, stopReason: 'user'))));
      await t.pump();
      expect(find.text('Stopped'), findsOneWidget);
      expect(find.text('· by you'), findsOneWidget);

      await t.pumpWidget(wrap(const WorkflowRunStatus(
          run: WorkflowRun(status: RunStatus.stopped, stopReason: 'bogus'))));
      await t.pump();
      expect(find.textContaining('·'), findsNothing);
    });

    testWidgets('resumable appends a third word only when the bit is set',
        (t) async {
      await t.pumpWidget(wrap(const WorkflowRunStatus(
          run: WorkflowRun(
              status: RunStatus.stopped,
              stopReason: 'user',
              resumable: true))));
      await t.pump();
      expect(find.text('· resumable'), findsOneWidget);

      await t.pumpWidget(wrap(const WorkflowRunStatus(
          run: WorkflowRun(status: RunStatus.stopped, stopReason: 'user'))));
      await t.pump();
      expect(find.text('· resumable'), findsNothing);
    });

    testWidgets('word swaps by value keyed on the status', (t) async {
      await t.pumpWidget(
          wrap(const WorkflowRunStatus(status: RunStatus.running)));
      await t.pump();
      expect(find.text('Running'), findsOneWidget);
      await t.pumpWidget(
          wrap(const WorkflowRunStatus(status: RunStatus.completed)));
      await t.pump();
      await t.pump(const Duration(milliseconds: 200));
      expect(find.text('Completed'), findsOneWidget);
    });

    testWidgets('Arabic words resolve from the ar map', (t) async {
      await t.pumpWidget(wrap(
          const WorkflowRunStatus(
              run: WorkflowRun(
                  status: RunStatus.stopped,
                  stopReason: 'model',
                  resumable: true)),
          locale: const Locale('ar')));
      await t.pump();
      expect(find.text('متوقف'), findsOneWidget);
      expect(find.text('· بواسطة الوكيل'), findsOneWidget);
      expect(find.text('· قابل للاستئناف'), findsOneWidget);
    });
  });

  group('WorkflowStaticStatus', () {
    testWidgets('empty-ring lamp + word', (t) async {
      await t.pumpWidget(wrap(const WorkflowStaticStatus(word: 'Compiled')));
      await t.pump();
      expect(find.text('Compiled'), findsOneWidget);
      expect(find.byKey(const Key('workflow-card-static-status')),
          findsOneWidget);
    });
  });

  group('WorkflowCardFooter', () {
    testWidgets('parts joined by separators; list icon only with parts',
        (t) async {
      await t.pumpWidget(wrap(const WorkflowCardFooter(
          status: RunStatus.running, parts: ['3 phases', '2 rounds'])));
      await t.pump();
      expect(find.text('3 phases'), findsOneWidget);
      expect(find.text('2 rounds'), findsOneWidget);
      expect(find.text('·'), findsOneWidget);
      // The lamp is painted (StatusLamp), so only the list glyph is an icon.
      expect(
          find.byWidgetPredicate(
              (w) => w is LucideIcon && w.glyph == LucideGlyph.list),
          findsOneWidget);

      await t.pumpWidget(
          wrap(const WorkflowCardFooter(status: RunStatus.completed)));
      await t.pump();
      expect(
          find.byWidgetPredicate(
              (w) => w is LucideIcon && w.glyph == LucideGlyph.list),
          findsNothing);
    });

    testWidgets('trailing renders', (t) async {
      await t.pumpWidget(wrap(const WorkflowCardFooter(
          status: RunStatus.errored, trailing: Text('Resume'))));
      await t.pump();
      expect(find.text('Resume'), findsOneWidget);
    });
  });
}
