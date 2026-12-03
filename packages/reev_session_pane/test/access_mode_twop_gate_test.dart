import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/model/state.dart';
import 'package:reev_session_pane/src/widgets/access_mode_menu.dart';

Widget card({required bool twopAvailable, ApprovalMode current = ApprovalMode.normal}) =>
    MaterialApp(
      theme: ReevTheme.zaiDark(),
      home: Scaffold(
        body: SingleChildScrollView(
          child: AccessModeCard(current: current, twopAvailable: twopAvailable),
        ),
      ),
    );

void main() {
  testWidgets('2P row hidden unless available', (t) async {
    await t.pumpWidget(card(twopAvailable: false));
    expect(find.byKey(const Key('access-option-twop')), findsNothing);
    expect(find.byKey(const Key('access-option-yolo')), findsOneWidget);
    await t.pumpWidget(card(twopAvailable: true));
    expect(find.byKey(const Key('access-option-twop')), findsOneWidget);
  });

  testWidgets('2P row stays when it is the current mode', (t) async {
    await t.pumpWidget(card(twopAvailable: false, current: ApprovalMode.twop));
    expect(find.byKey(const Key('access-option-twop')), findsOneWidget);
  });
}
