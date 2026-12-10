// The three rows the session controller invents that production draws through
// the pane's fallback, named.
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
// UnknownRow is not one of them and is not here. The controller's default branch
// keeps the wire row's own id (:2582), so the app's rawRow lookup finds it and
// the shipped row draws it - measured, not traced. The reference settles what
// that should be: for a kind the protocol knows and a build cannot read it has
// UnreadableRowView and mounts it (ConversationRowView.tsx:258-281 @82a618d4,
// quoted at row_view.dart:121-130); for a kind nothing knows it returns null.
// Our shipped row mirrors both - ReevUnreadableRow for 'unreadable',
// SizedBox.shrink() for anything else - so UnknownRow is our own invention,
// reached by nothing, and is removed rather than pictured.
//
// Each scene asserts the route by type before it asserts a pixel: RowView (the
// pane's own row widget, row_view.dart:213) is mounted and no
// ReevConversationRowView is mounted in the scene. What that can and cannot say:
// it proves the pane's row drew the kind, not that the app still routes the kind
// here, because that decision lives in the app's rowBuilder and this file's
// builder answers null for every row.
//
// Masters: recorded on the gate by .github/workflows/goldens-recut.yml, never on
// a developer box. Until that dispatch runs these three fail on a missing golden
// and nothing else - the route assertions have already passed by then.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart'
    show ReevConversationRowView, ReevRowClock;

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
}
