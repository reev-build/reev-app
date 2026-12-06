import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

const _longName = 'reev-app-with-a-very-long-name';
const _tag = 'work-mac-2019';

void _noop(String _) {}

Widget _app(double scale) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      builder: (c, child) => MediaQuery(
          data: MediaQuery.of(c)
              .copyWith(textScaler: TextScaler.linear(scale), disableAnimations: true),
          child: child!),
      home: Scaffold(
        body: SizedBox(
          width: 390,
          height: 600,
          child: ReevSidebarGroupedList(
            scrollable: false,
            projects: const [
              ReevSidebarProjectData(
                id: 'p1',
                name: _longName,
                hostTag: _tag,
                tasks: [ReevSidebarTaskData(id: 't1', title: 'Deploy v2.1')],
              ),
            ],
            looseTasks: const [],
            projectsLabel: 'Projects',
            chatsLabel: 'Chats',
            onSelectTask: _noop,
            onNewChat: _noop,
          ),
        ),
      ),
    );

double _fraction(WidgetTester t, String text) {
  final p = t.renderObject<RenderParagraph>(find.text(text));
  return p.size.width / p.getMaxIntrinsicWidth(double.infinity);
}

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('the project name keeps priority over the host tag', (t) async {
    await t.pumpWidget(_app(1.0));
    await t.pump(const Duration(milliseconds: 100));
    expect(t.takeException(), isNull);
    // Before the fix the name showed 32.5% of itself here, because a flat 96dp
    // tag cap plus a Spacer took the room.
    expect(_fraction(t, _longName), greaterThan(0.70));
    expect(_fraction(t, _tag), greaterThan(0.60));
  });

  testWidgets('at 2x the tag gives way first and nothing overflows', (t) async {
    await t.pumpWidget(_app(2.0));
    await t.pump(const Duration(milliseconds: 100));
    expect(t.takeException(), isNull);
    expect(_fraction(t, _longName), greaterThan(0.35));
    // Measured 0.404 in this fixture; the point is that it gives way while the
    // name keeps a third or more of itself.
    expect(_fraction(t, _tag), lessThan(0.45));
  });
}
