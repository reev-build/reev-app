// The failed assistant row renders its own state and its own Retry.
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/shipped_rows.dart';

Future<void> _pump(WidgetTester t,
    {required AssistantTextRow row, SessionPaneHost host = const SessionPaneHost()}) async {
  t.view.physicalSize = const Size(360, 800);
  t.view.devicePixelRatio = 1.0;
  addTearDown(t.view.reset);
  final c = FixtureController(SessionPaneState(
    title: 't',
    modelLabel: 'm',
    rows: [const UserInputRow('u1', text: 'go'), row],
  ));
  await t.pumpWidget(MaterialApp(
    theme: ReevTheme.zaiDark(),
    localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
    home: SessionPane(rowBuilder: shippedRowBuilder(), controller: c, host: host),
  ));
  await t.pump(const Duration(milliseconds: 300));
}

void main() {
  testWidgets('a failed row says Failed and shows Retry', (t) async {
    String? retried;
    await _pump(t,
        row: const AssistantTextRow('failed:t1',
            markdown: 'sign in again', state: AssistantTextState.failed),
        host: SessionPaneHost(onRetryMessage: (id) => retried = id));
    expect(find.byKey(const Key('failed-note')), findsOneWidget);
    expect(find.text('sign in again'), findsOneWidget);
    await t.tap(find.byKey(const Key('retry-send')));
    await t.pump();
    expect(retried, 'failed:t1');
  });

  testWidgets('a failed row with no host retry shows no button', (t) async {
    await _pump(t,
        row: const AssistantTextRow('failed:t1',
            markdown: 'sign in again', state: AssistantTextState.failed));
    expect(find.byKey(const Key('failed-note')), findsOneWidget);
    expect(find.byKey(const Key('retry-send')), findsNothing);
  });

  testWidgets('a complete row keeps its action row and no failed note',
      (t) async {
    await _pump(t,
        row: const AssistantTextRow('a1',
            markdown: 'done', timeLabel: '01:00 PM'));
    expect(find.byKey(const Key('failed-note')), findsNothing);
    expect(find.text('done'), findsOneWidget);
  });
}
