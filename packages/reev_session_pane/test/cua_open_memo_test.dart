// A computer-use group the reader opened stays open after its row is
// disposed by the lazy list and built again.
import 'package:flutter/widgets.dart' show Key, SizedBox;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_session_pane/src/widgets/cua_group.dart';
import 'package:reev_session_pane/src/widgets/group_open_memo.dart';

Widget _app(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(body: child),
    );

void main() {
  testWidgets('an opened group is still open after its row remounts',
      (t) async {
    final memo = GroupOpenStore();
    Widget group() => GroupOpenMemo(
          memo: memo,
          child: CuaGroupView(
            rows: const [ToolCallRow('c1', toolName: 'computer')],
            running: false,
            childBuilder: (c, rows) => const SizedBox(),
          ),
        );
    await t.pumpWidget(_app(group()));
    expect(find.byIcon(Icons.expand_more), findsOneWidget);
    await t.tap(find.byKey(const Key('cua-group-toggle')));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.byIcon(Icons.expand_less), findsOneWidget);

    await t.pumpWidget(_app(const SizedBox())); // row disposed
    await t.pumpWidget(_app(group())); // row built again
    expect(find.byIcon(Icons.expand_less), findsOneWidget,
        reason: 'still open');
  });
}
