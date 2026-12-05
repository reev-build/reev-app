// The inline editor for a sent message.
//
// Reference shape: the bubble is replaced in place, the action is Send (not
// Save), and Cancel is an icon. Getting this wrong is visible: a dialog is a
// different interaction, and a Save label describes the opposite of what the
// host does - it truncates the conversation at the message and reruns it.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/user_edit_row.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

Widget _wrap(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      debugShowCheckedModeBanner: false,
      home: Scaffold(body: child),
    );

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('opens on the message text with Cancel and Send', (t) async {
    await t.pumpWidget(_wrap(UserEditRow(
        initialText: 'first draft', onCancel: () {}, onSend: (_) {})));
    await t.pump();
    expect(find.text('first draft'), findsOneWidget);
    expect(find.byKey(const Key('user-edit-cancel')), findsOneWidget);
    expect(find.byKey(const Key('user-edit-send')), findsOneWidget);
    // The label is Send, not Save.
    expect(find.byTooltip('Send'), findsOneWidget);
    expect(find.text('Save'), findsNothing);
  });

  testWidgets('Send sends the trimmed text', (t) async {
    String? sent;
    await t.pumpWidget(_wrap(UserEditRow(
        initialText: 'old', onCancel: () {}, onSend: (v) => sent = v)));
    await t.pump();
    await t.enterText(find.byKey(const Key('user-edit-field')), '  new text  ');
    await t.pump();
    await t.tap(find.byKey(const Key('user-edit-send')));
    expect(sent, 'new text');
  });

  testWidgets('an emptied field cannot be sent', (t) async {
    var sends = 0;
    await t.pumpWidget(_wrap(UserEditRow(
        initialText: 'old', onCancel: () {}, onSend: (_) => sends++)));
    await t.pump();
    await t.enterText(find.byKey(const Key('user-edit-field')), '   ');
    await t.pump();
    await t.tap(find.byKey(const Key('user-edit-send')));
    expect(sends, 0, reason: 'an empty edit would rerun the turn for nothing');
  });

  testWidgets('Cancel cancels without sending', (t) async {
    var cancels = 0, sends = 0;
    await t.pumpWidget(_wrap(UserEditRow(
        initialText: 'old',
        onCancel: () => cancels++,
        onSend: (_) => sends++)));
    await t.pump();
    await t.tap(find.byKey(const Key('user-edit-cancel')));
    expect(cancels, 1);
    expect(sends, 0);
  });
}
