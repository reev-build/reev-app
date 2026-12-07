import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/interfaces/controller.dart';
import 'package:reev_session_pane/src/logic/workflow_amend_meta.dart';
import 'package:reev_session_pane/src/logic/workflow_artifacts.dart';
import 'package:reev_session_pane/src/logic/workflow_graph.dart';
import 'package:reev_session_pane/src/model/rows.dart';
import 'package:reev_session_pane/src/widgets/row_view.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/artifacts.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/run_digest.dart';

Widget wrap(Widget child, {SessionPaneHost host = const SessionPaneHost()}) {
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    locale: const Locale('en'),
    supportedLocales: const [Locale('en'), Locale('ar')],
    localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
    theme: ReevTheme.zaiDark(),
    home: MediaQuery(
      data: const MediaQueryData(size: Size(500, 900)),
      child: Scaffold(
        body: RowRenderContext(
          host: host,
          child: SizedBox(width: 500, child: SingleChildScrollView(child: child)),
        ),
      ),
    ),
  );
}

WorkflowRun run({bool? resumable}) => WorkflowRun(
      status: RunStatus.stopped,
      stopReason: 'user',
      resumable: resumable,
      phases: const [
        WorkflowRunPhaseEntry(name: 'plan'),
        WorkflowRunPhaseEntry(name: 'build'),
      ],
      nodes: const [
        WorkflowRunNode(
            siteId: 's1', phase: 'settled', outcome: 'done', phaseName: 'plan'),
        WorkflowRunNode(
            siteId: 's2', phase: 'settled', outcome: 'done', phaseName: 'build'),
      ],
    );

WorkflowRunRow row({bool? resumable}) => WorkflowRunRow('workflow:run-1',
    runId: 'run-1',
    name: 'Weekly digest',
    run: run(resumable: resumable),
    toolCallId: 'call-1');

void main() {
  testWidgets('a run row renders the digest, not an unknown-row placeholder',
      (t) async {
    await t.pumpWidget(wrap(RowView(row())));
    await t.pumpAndSettle();
    expect(find.byType(WorkflowRunDigest), findsOneWidget);
  });

  testWidgets('the digest sits after the turn group, not inside it',
      (t) async {
    // A grouped timeline: the work group first, the run digest at the tail -
    // the shape the controller builds (`_withWorkflowDigests` inserts after the
    // group). The group must not swallow the row and the row must not fold into
    // the group's collapsed body.
    final group = WorkedForRow('worked:turn-1',
        seconds: 12,
        running: false,
        items: [
          ToolCallRow('call-1',
              toolName: 'CreateWorkflow', payload: const {'name': 'Weekly digest'}),
        ]);
    await t.pumpWidget(wrap(Column(children: [
      RowView(group),
      RowView(row()),
    ])));
    await t.pumpAndSettle();
    expect(find.byType(WorkflowRunDigest), findsOneWidget);
    final groupTop = t.getTopLeft(find.byType(RowView).first).dy;
    final digestTop = t.getTopLeft(find.byType(WorkflowRunDigest)).dy;
    expect(digestTop, greaterThan(groupTop));
  });

  testWidgets('resume is offered only when the run says it is resumable',
      (t) async {
    final host = SessionPaneHost(onResumeWorkflow: (_) async {});
    await t.pumpWidget(wrap(RowView(row(resumable: false)), host: host));
    await t.pumpAndSettle();
    expect(find.text('Resume'), findsNothing);

    await t.pumpWidget(wrap(RowView(row(resumable: true)), host: host));
    await t.pumpAndSettle();
    // The control exists only because both the run flag and the callback do;
    // the label comes from the pane's own strings, so assert on the widget the
    // digest builds for it rather than on English copy.
    expect(find.byKey(const Key('workflow-digest-resume')), findsOneWidget);
  });

  testWidgets('a refused resume shows the host sentence, with retry', (t) async {
    // The host answers a refusal with its own words (workflow_call maps
    // ServiceError::Project(m) to code == message == m). The row used to drop the
    // future, so a refused resume looked exactly like a successful one.
    var attempts = 0;
    final host = SessionPaneHost(onResumeWorkflow: (_) async {
      attempts++;
      if (attempts == 1) throw _Refusal('No journal for run run_1.');
    });
    await t.pumpWidget(wrap(RowView(row(resumable: true)), host: host));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('workflow-digest-resume')));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('workflow-digest-resume-error')), findsOneWidget);
    expect(find.text('No journal for run run_1.'), findsOneWidget);

    // Retry is the same control, and a success clears the sentence.
    await t.tap(find.byKey(const Key('workflow-digest-resume-retry')));
    await t.pumpAndSettle();
    expect(attempts, 2);
    expect(find.byKey(const Key('workflow-digest-resume-error')), findsNothing);
  });

  testWidgets('without an opener the artifact strip reads as labels, not buttons',
      (t) async {
    final r = WorkflowRunRow('workflow:run-2',
        runId: 'run-2',
        name: 'Weekly digest',
        run: run(),
        artifacts: const [
          WorkflowCompletionArtifact(
              id: 'a1', kind: WorkflowArtifactKind.file, title: 'report.csv')
        ]);
    await t.pumpWidget(wrap(RowView(r)));
    await t.pumpAndSettle();
    final strip = t.widget<WorkflowArtifactStrip>(
        find.byKey(const Key('workflow-digest-artifacts')));
    // A pill with no opener must not look like a control: the link variant
    // draws icon + name with no gesture and no hover underline.
    expect(strip.variant, WorkflowArtifactPillVariant.link);
    expect(find.text('report.csv'), findsOneWidget);
  });

  testWidgets('with an opener the strip is interactive pills', (t) async {
    final r = WorkflowRunRow('workflow:run-3',
        runId: 'run-3',
        name: 'Weekly digest',
        run: run(),
        artifacts: const [
          WorkflowCompletionArtifact(
              id: 'a1', kind: WorkflowArtifactKind.file, title: 'report.csv')
        ]);
    await t.pumpWidget(
        wrap(RowView(r), host: SessionPaneHost(onOpenArtifact: (_) {})));
    await t.pumpAndSettle();
    final strip = t.widget<WorkflowArtifactStrip>(
        find.byKey(const Key('workflow-digest-artifacts')));
    expect(strip.variant, WorkflowArtifactPillVariant.pill);
  });

  test('amend meta comes from the call input plus the predecessor run', () {
    final meta = amendMetaFromToolInput(
        {'runId': 'run-0', 'subagentModel': 'prov/m2', 'maxConcurrency': 4},
        newRun: run(),
        predecessor: const WorkflowRun(
            status: RunStatus.completed,
            subagentModel: 'prov/m1',
            concurrencyLimit: 2));
    expect(meta!.predecessorRunId, 'run-0');
    expect(meta.subagentModelFrom, 'prov/m1');
    expect(meta.subagentModelTo, 'prov/m2');
    expect(meta.maxConcurrencyFrom, 2);
    expect(meta.maxConcurrencyTo, 4);
  });

  test('a script-only amend says nothing about settings', () {
    expect(amendMetaFromToolInput({'runId': 'run-0', 'script': 'x'}), isNull);
  });

  test('an untouched setting is left out, not copied from the predecessor', () {
    final meta = amendMetaFromToolInput(
        {'runId': 'run-0', 'maxConcurrency': 3},
        predecessor: const WorkflowRun(
            status: RunStatus.completed,
            subagentModel: 'prov/m1',
            concurrencyLimit: 2));
    expect(meta!.touchesModel, isFalse);
    expect(meta.subagentModelFrom, isNull);
    expect(meta.subagentModelTo, isNull);
    expect(meta.maxConcurrencyTo, 3);
  });
}


/// The shape of a host refusal as the app receives it: a transport error whose
/// message is the host's sentence.
class _Refusal implements Exception {
  _Refusal(this.message);
  final String message;
  @override
  String toString() => 'TransportError(other, $message)';
}
