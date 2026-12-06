import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/bash_output_pane.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

Widget _app(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      home: Scaffold(body: child),
    );

SessionPaneState _state({
  String? output,
  bool running = false,
  bool truncated = false,
  String? path,
  bool withRow = true,
  String workId = 'w1',
}) =>
    SessionPaneState(
      title: 't',
      rows: [
        if (withRow)
          ToolCallRow('tc1',
              toolName: 'bash',
              running: running,
              payload: {
                'workId': workId,
                if (output != null) 'output': output,
                if (truncated) 'truncated': true,
                if (path != null) 'outputPath': path,
              }),
      ],
    );

/// The localization delegate loads asynchronously, so the first frame after
/// pumpWidget is empty. Pump once more before looking for anything.
Future<void> _pump(WidgetTester t, Widget w) async {
  await t.pumpWidget(_app(w));
  await t.pump();
}

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('a session that is gone says so', (t) async {
    await _pump(t, const BashOutputPane(workId: 'w1', state: null));
    expect(find.text('Task or session is unavailable'), findsOneWidget);
  });

  testWidgets('a row with no output yet says so', (t) async {
    await _pump(t, BashOutputPane(
        workId: 'w1',
        state: ValueNotifier<SessionPaneState>(_state(withRow: false))));
    expect(find.text('No output yet'), findsOneWidget);
  });

  testWidgets('a running command with nothing yet says it is running',
      (t) async {
    await _pump(t, BashOutputPane(
        workId: 'w1',
        state: ValueNotifier<SessionPaneState>(_state(running: true))));
    expect(find.text('Running'), findsOneWidget);
    expect(find.byKey(const Key('bashOutputText')), findsNothing);
  });

  testWidgets('output is shown, and it follows the row', (t) async {
    final s = ValueNotifier<SessionPaneState>(_state(output: 'first'));
    await _pump(t, BashOutputPane(workId: 'w1', state: s));
    expect(find.byKey(const Key('bashOutputText')), findsOneWidget);
    expect(find.text('first'), findsOneWidget);

    // The row is the live value: a new state with more output must reach the
    // pane without anything else happening.
    s.value = _state(output: 'first\nsecond');
    await t.pump();
    expect(find.text('first\nsecond'), findsOneWidget);
  });

  testWidgets('a cut output says it is cut and offers the file', (t) async {
    String? opened;
    await _pump(t, BashOutputPane(
      workId: 'w1',
      state: ValueNotifier<SessionPaneState>(
          _state(output: 'tail', truncated: true, path: '/tmp/w1.log')),
      onOpenFullFile: (p) => opened = p,
    ));
    expect(find.byKey(const Key('bashOutputTruncated')), findsOneWidget);
    expect(find.byKey(const Key('bashOutputFullFile')), findsOneWidget);
    await t.tap(find.byKey(const Key('bashOutputFullFile')));
    expect(opened, '/tmp/w1.log');
  });

  testWidgets('a cut output with no path offers no control it cannot honour',
      (t) async {
    await _pump(t, BashOutputPane(
      workId: 'w1',
      state: ValueNotifier<SessionPaneState>(
          _state(output: 'tail', truncated: true)),
      onOpenFullFile: (p) {},
    ));
    expect(find.byKey(const Key('bashOutputTruncated')), findsOneWidget);
    expect(find.byKey(const Key('bashOutputFullFile')), findsNothing);
  });

  testWidgets('the pane keys on the work id, not the tool call id', (t) async {
    // The row's tool call id is 'tc1' and its work id is 'w2'; asking for w1
    // must find nothing even though a row exists with the same call id shape.
    await _pump(t, BashOutputPane(
        workId: 'w1',
        state: ValueNotifier<SessionPaneState>(_state(output: 'x', workId: 'w2'))));
    expect(find.text('No output yet'), findsOneWidget);
  });
}
