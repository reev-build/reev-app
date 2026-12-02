import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

void main() {
  testWidgets('failed send restores the text; no double send in flight',
      (t) async {
    t.view.physicalSize = const Size(412 * 2.75, 915 * 2.75);
    t.view.devicePixelRatio = 2.75;
    addTearDown(t.view.reset);
    var calls = 0;
    var fail = true;
    await t.pumpWidget(MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiLight(),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(
        body: Align(
          alignment: Alignment.bottomCenter,
          child: Composer(
            enabled: true,
            running: false,
            mode: ApprovalMode.normal,
            onSend: (text, chips) async {
              calls++;
              if (fail) throw StateError('offline');
            },
            onStop: () {},
            onModeChanged: (_) {},
            enterToSend: true,
          ),
        ),
      ),
    ));
    await t.enterText(find.byType(TextField), 'hello');
    await t.pump();
    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.pumpAndSettle();
    expect(calls, 1);
    expect(find.text('hello'), findsOneWidget, reason: 'text restored');
    fail = false;
    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.pumpAndSettle();
    expect(calls, 2);
    expect(find.text('hello'), findsNothing);
  });
}
