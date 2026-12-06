import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/model/state.dart';
import 'package:reev_session_pane/src/widgets/access_mode_menu.dart';

/// `twopAvailable` is "this host can serve the Db tools at all", not "the 2P connection works".
/// The app decides it in `twopAvailableProvider` (app/lib/shell/db_profile_hub.dart): true for any
/// host that answers the db-profile channel, false only where there is no such channel. The widget's
/// rule below is unchanged - it draws what it is told - and these three cases are the whole of it.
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
  testWidgets('2P row is hidden only where the host has no Db tools at all', (t) async {
    await t.pumpWidget(card(twopAvailable: false));
    expect(find.byKey(const Key('access-option-twop')), findsNothing);
    expect(find.byKey(const Key('access-option-yolo')), findsOneWidget);
    await t.pumpWidget(card(twopAvailable: true));
    expect(find.byKey(const Key('access-option-twop')), findsOneWidget);
  });

  testWidgets('2P row stays when it is the current mode, even where the host cannot serve it', (t) async {
    await t.pumpWidget(card(twopAvailable: false, current: ApprovalMode.twop));
    expect(find.byKey(const Key('access-option-twop')), findsOneWidget);
  });
}
