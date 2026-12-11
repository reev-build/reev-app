// A run with no name must not draw its id.
//
// The run object carries no name of its own - the v4 reducer builds it from
// runId, toolCallId, status, usage, actors, nodes and lastEventSequence
// (backend/crates/reev-services/src/v4_workflow/reducer.rs:70-76) - so the name
// comes from the tool call that launched it. When that is absent the card draws
// the catalog's own word, which is how the reference resolves it:
// run.name ?? chat.toolCall.workflow.graph.phase.workflow
// (ref-TaskWorkflowRunLines.tsx:83), with the id kept in a data attribute rather
// than drawn (:160).
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/interfaces/controller.dart';
import 'package:reev_session_pane/src/logic/workflow_graph.dart';
import 'package:reev_session_pane/src/model/rows.dart';
import 'package:reev_session_pane/src/widgets/row_view.dart';

Widget wrap(Widget child, {Locale locale = const Locale('en')}) {
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    locale: locale,
    supportedLocales: const [Locale('en'), Locale('ar')],
    localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
    theme: ReevTheme.zaiDark(),
    home: MediaQuery(
      data: const MediaQueryData(size: Size(500, 900)),
      child: Scaffold(
        body: RowRenderContext(
          host: const SessionPaneHost(),
          child: SizedBox(width: 500, child: SingleChildScrollView(child: child)),
        ),
      ),
    ),
  );
}

// Stopped, not running: a live run's gradient never settles and pumpAndSettle
// would time out on an animation that has nothing to do with the name.
WorkflowRun run() => const WorkflowRun(
      status: RunStatus.stopped,
      stopReason: 'user',
      phases: [WorkflowRunPhaseEntry(name: 'plan')],
    );

WorkflowRunRow row({String? name}) => WorkflowRunRow('workflow:run-1',
    runId: 'run-1', name: name, run: run(), toolCallId: 'call-1');

/// Every drawn string in the tree. Listing them is the point: an assertion that
/// looks only for one absent string cannot say the id is drawn nowhere.
List<String> drawnTexts(WidgetTester t) => t
    .widgetList<Text>(find.byType(Text))
    .map((w) => w.data ?? w.textSpan?.toPlainText() ?? '')
    .toList();

void main() {
  testWidgets('a run with no name draws the catalog word, never its id',
      (t) async {
    await t.pumpWidget(wrap(RowView(row())));
    await t.pumpAndSettle();
    final texts = drawnTexts(t);
    expect(texts, isNotEmpty, reason: 'an empty tree would pass the next line');
    expect(texts.where((x) => x.contains('run-1')), isEmpty,
        reason: 'every drawn string, for the record: $texts');
    expect(find.text('Workflow'), findsWidgets);
  });

  testWidgets('control: a run that has a name draws that name', (t) async {
    await t.pumpWidget(wrap(RowView(row(name: 'Weekly digest'))));
    await t.pumpAndSettle();
    expect(find.text('Weekly digest'), findsOneWidget);
    expect(find.text('Workflow'), findsNothing,
        reason: 'the fallback word must not appear when a name exists');
  });

  testWidgets('Arabic draws its own word, not the English one', (t) async {
    await t.pumpWidget(wrap(RowView(row()), locale: const Locale('ar')));
    await t.pumpAndSettle();
    expect(find.text('مسار العمل'), findsWidgets);
    expect(find.text('Workflow'), findsNothing);
    final texts = drawnTexts(t);
    expect(texts.where((x) => x.contains('run-1')), isEmpty,
        reason: 'every drawn string, for the record: $texts');
  });
}
