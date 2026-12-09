// The rule is pinned elsewhere (timeline_load_older_trigger_test). This pins
// the WIRING: a scroll that reaches the prefetch window must actually ask the
// host for the older page.
//
// It is built to go red, not green. The previous attempt could not produce a
// scrollable extent (60 turn-header rows have no height worth scrolling), so
// every test passed whether or not the call site was reachable. Here the
// fixture is tall enough to overflow a phone viewport, the scroll is a real
// drag, and the assertion is a count of onLoadOlder calls - the count is the
// wiring; pixels are not.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

/// Rows with real content: a turn header has no height, an answer has plenty.
List<ConversationRow> tallRows(int n) => [
      for (var i = 0; i < n; i++)
        AssistantTextRow('r$i',
            markdown: 'Answer $i. The refresh token was stored before the '
                'session was ready, so the first call went out with an empty '
                'header and the server answered 401. ' * 4),
    ];

Widget app(Widget child) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiLight(),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(body: child),
    );

void main() {
  testWidgets('reaching the top of the loaded history asks the host for the '
      'older page', (t) async {
    t.view.physicalSize = const Size(390, 844);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);

    var loads = 0;
    await t.pumpWidget(app(TimelineView(
      rows: tallRows(12),
      hasOlder: true,
      onLoadOlder: () => loads++,
    )));
    await t.pump();

    final scrollable = find.byType(Scrollable).first;
    final position = t.state<ScrollableState>(scrollable).position;
    expect(position.maxScrollExtent, greaterThan(position.viewportDimension),
        reason: 'the fixture must overflow, or this test proves nothing');
    expect(loads, 0, reason: 'nothing is asked for before the reader gets near '
        'the top of the history');

    // A reversed list: dragging down walks toward the older end. Drag until
    // the prefetch window is reached, with a cap so a broken listener fails
    // instead of hanging.
    for (var i = 0; i < 25 && loads == 0; i++) {
      await t.drag(scrollable, const Offset(0, 400));
      await t.pump(const Duration(milliseconds: 16));
    }

    expect(loads, 1,
        reason: 'the scroll listener must call the host, not only the rule');
  });
}
