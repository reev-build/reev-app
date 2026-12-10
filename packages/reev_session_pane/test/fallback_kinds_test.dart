// The four rows the session controller invents, or hands back unrecognised,
// that production draws through the pane's fallback, named.
//
// Production splits rows two ways: a row with a wire payload is drawn by the
// shipped row (app/lib/screens/session_screen.dart:748-1002), a row the
// controller invented has no payload, the app's rowBuilder answers null and the
// pane's own row draws it (row_view.dart:173). Three kinds reach it that way,
// because the controller gives each a synthesised id that is never in its raw
// map: WorkedForRow ('worked:$turn', state_session_controller.dart:2072, :2235,
// :2271), QueuedInputRow ('queue:${queueItemId}', :1145) and WorkflowRunRow
// ('workflow:$runId', :2419).
//
// UnknownRow is the fourth and reaches it by the other road. The controller's
// default branch builds one for a wire kind this build cannot read, keeping the
// wire row's own id (:2581-2582), so in the shipped app the app's rawRow lookup
// finds that row and the shipped row draws it - which is what 0020 pins. A host
// that supplies no rowBuilder has no shipped row to fall back to, and the pane
// draws the row itself.
//
// That is why the fourth scene exists and why it asserts a widget type rather
// than a blank: the pane's UnknownRow arm draws ReevUnreadableRow, the same
// class the app's arm draws (reev_timeline_rows row_view.dart:104, asserted in
// app/test/fallback_routing_test.dart). One implementation, two hosts. Before
// this, the pane's arm drew SizedBox.shrink() and the two hosts disagreed about
// the same input - a blank row on one, a line on the other. The reference
// settles which is right: for a kind the protocol knows and a build cannot read
// it has UnreadableRowView and mounts it (ConversationRowView.tsx:258-281
// @82a618d4, quoted at row_view.dart:121-130), keeping the row's place so the
// turns around it do not shift.
//
// Each scene asserts the route by type before it asserts a pixel: RowView (the
// pane's own row widget, row_view.dart:213) is mounted and no
// ReevConversationRowView is mounted in the scene. What that can and cannot say:
// it proves the pane's row drew the kind, not that the app still routes the kind
// here, because that decision lives in the app's rowBuilder and this file's
// builder answers null for every row.
//
// Masters: recorded on the gate by .github/workflows/goldens-recut.yml, never on
// a developer box. Until that dispatch runs these scenes fail on a missing
// golden and nothing else - the route assertions have already passed by then.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart'
    show ReevConversationRowView, ReevRowClock, ReevUnreadableRow;

const _size = Size(412, 915);
final _pin = DateTime(2026, 1, 1, 21, 33);

Widget _app(SessionPaneState s) => ReevRowClock(
      now: () => _pin,
      child: MaterialApp(
        debugShowCheckedModeBanner: false,
        locale: const Locale('en'),
        theme: ReevTheme.zaiLight(),
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
        home: SessionPane(
          controller: FixtureController(s),
          markdownBuilder: fixtureMarkdown,
          // The production split, same shape as golden_test.dart's app().
          rowBuilder: (ctx, row, def) => null,
        ),
      ),
    );

Future<void> _scene(WidgetTester t, SessionPaneState s, String name,
    {required void Function() routesToFallback}) async {
  t.view.physicalSize = Size(_size.width * 2.75, _size.height * 2.75);
  t.view.devicePixelRatio = 2.75;
  addTearDown(t.view.reset);
  await t.pumpWidget(RepaintBoundary(key: const Key('shot'), child: _app(s)));
  await t.pump(const Duration(milliseconds: 200));
  // The route, by type rather than by text.
  expect(find.byType(RowView), findsWidgets);
  expect(find.byType(ReevConversationRowView), findsNothing);
  routesToFallback();
  await expectLater(find.byKey(const Key('shot')),
      matchesGoldenFile('goldens/$name.png'));
}

void main() {
  testWidgets('WorkedForRow reaches the pane row', (t) async {
    await _scene(
      t,
      SessionPaneState(
        title: 'Fallback kinds',
        modelLabel: 'GLM 4.6',
        rows: const [
          WorkedForRow('w1', seconds: 6, items: [
            ToolCallRow('w1-t1',
                toolName: 'Bash', payload: {'command': 'ls -la'}),
          ]),
        ],
      ),
      'fallback_worked_for',
      routesToFallback: () =>
          expect(find.textContaining('Worked for'), findsWidgets),
    );
  });

  testWidgets('QueuedInputRow reaches the pane row', (t) async {
    await _scene(
      t,
      SessionPaneState(
        title: 'Fallback kinds',
        modelLabel: 'GLM 4.6',
        rows: const [QueuedInputRow('q1', text: 'queued message one')],
      ),
      'fallback_queued_input',
      routesToFallback: () =>
          expect(find.text('queued message one'), findsWidgets),
    );
  });

  testWidgets('WorkflowRunRow reaches the pane row', (t) async {
    await _scene(
      t,
      SessionPaneState(
        title: 'Fallback kinds',
        modelLabel: 'GLM 4.6',
        rows: [
          WorkflowRunRow('r1',
              runId: 'run-1',
              name: 'Nightly digest',
              run: const WorkflowRun(status: RunStatus.running)),
        ],
      ),
      'fallback_workflow_run',
      routesToFallback: () =>
          expect(find.textContaining('Nightly digest'), findsWidgets),
    );
  });

  testWidgets('UnknownRow reaches the pane row and draws the app\'s line',
      (t) async {
    await _scene(
      t,
      SessionPaneState(
        title: 'Fallback kinds',
        modelLabel: 'GLM 4.6',
        rows: const [UnknownRow('x1', 'futureKind')],
      ),
      'fallback_unknown_kind',
      routesToFallback: () {
        // The same widget class the app's arm draws, not a lookalike: a future
        // divergence between the two hosts fails here instead of looking fine.
        expect(find.byType(ReevUnreadableRow), findsOneWidget);
        expect(find.byKey(const Key('unreadable-row')), findsOneWidget);
      },
    );
  });
}
