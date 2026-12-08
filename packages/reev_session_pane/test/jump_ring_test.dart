// Row 91: the jump-to-latest button tells the user a turn is alive.
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

List<ConversationRow> _rows(int n) =>
    [for (var i = 0; i < n; i++) UserInputRow('u$i', text: 'message $i')];

Widget _app(List<ConversationRow> rows, {required bool running}) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      home: Scaffold(body: TimelineView(rows: rows, running: running)),
    );

double _progress(WidgetTester t) {
  final cp = t.widget<CustomPaint>(find.byKey(const Key('jump-latest-ring')));
  return (cp.painter as dynamic).progress as double;
}

Future<void> _scrollUp(WidgetTester t) async {
  await t.drag(find.byKey(const Key('timeline')), const Offset(0, 400),
      warnIfMissed: false);
  await t.pump();
}

void main() {
  testWidgets('a running turn rings the jump button; a still one has no ring',
      (t) async {
    t.view.physicalSize = const Size(390, 700);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);

    await t.pumpWidget(_app(_rows(40), running: true));
    await t.pump(const Duration(milliseconds: 300));
    await _scrollUp(t);
    expect(find.byKey(const Key('jump-latest')), findsOneWidget);
    expect(find.byKey(const Key('jump-latest-ring')), findsOneWidget);

    // The ring sweeps (ConversationTimeline.tsx:157-183 @82a618d4)...
    final before = _progress(t);
    await t.pump(const Duration(milliseconds: 250));
    expect(_progress(t), isNot(before), reason: 'the ring rotates');

    // ...and the arrow under it does not move.
    final m = t
        .renderObject<RenderBox>(find.byIcon(Icons.arrow_downward))
        .getTransformTo(null);
    expect(m.entry(0, 1).abs() < 1e-6, isTrue);
    expect(m.entry(1, 0).abs() < 1e-6, isTrue);

    await t.pumpWidget(_app(_rows(40), running: false));
    await t.pump(const Duration(milliseconds: 300));
    await _scrollUp(t);
    expect(find.byKey(const Key('jump-latest')), findsOneWidget);
    expect(find.byKey(const Key('jump-latest-ring')), findsNothing);
  });
}
