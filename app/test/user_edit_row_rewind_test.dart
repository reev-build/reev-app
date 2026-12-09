// The edit composer's rewind entry: where the reference puts it, what it says
// when it is off, and what it hands up when it is used.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/screens/file_rewind.dart';
import 'package:reev_app/screens/user_edit_row.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

Widget _app(Widget child) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [
        ReevL10n.delegate,
        ...GlobalMaterialLocalizations.delegates,
      ],
      home: Scaffold(body: child),
    );

void main() {
  testWidgets('the entry sits between cancel and send', (t) async {
    await t.pumpWidget(_app(UserEditRow(
      initialText: 'hello',
      onCancel: () {},
      onSend: (_) {},
      rewind: const FileRewindAvailability(FileRewindReason.available),
      onRewind: (_) {},
    )));
    await t.pumpAndSettle();
    final row = find.ancestor(
        of: find.byKey(const Key('user-edit-rewind')),
        matching: find.byType(Row));
    expect(row, findsWidgets);
    final x = t.getTopLeft(find.byKey(const Key('user-edit-rewind'))).dx;
    final cancelX = t.getTopLeft(find.byKey(const Key('user-edit-cancel'))).dx;
    final sendX = t.getTopLeft(find.byKey(const Key('user-edit-send'))).dx;
    expect(x, greaterThan(cancelX));
    expect(x, lessThan(sendX));
  });

  testWidgets('no capability means no entry', (t) async {
    await t.pumpWidget(_app(UserEditRow(
      initialText: 'hello',
      onCancel: () {},
      onSend: (_) {},
    )));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('user-edit-rewind')), findsNothing);
  });

  testWidgets('a disabled entry still says why', (t) async {
    await t.pumpWidget(_app(UserEditRow(
      initialText: 'hello',
      onCancel: () {},
      onSend: (_) {},
      rewind: const FileRewindAvailability(FileRewindReason.running),
      onRewind: (_) {},
    )));
    await t.pumpAndSettle();
    final r = await ReevL10n.delegate.load(const Locale('en'));
    final button =
        t.widget<IconButton>(find.byKey(const Key('user-edit-rewind')));
    expect(button.onPressed, isNull);
    final tip = t.widget<Tooltip>(find.ancestor(
        of: find.byKey(const Key('user-edit-rewind')),
        matching: find.byType(Tooltip)).first);
    expect(tip.message,
        '${r.chatEditResetConversationAndFilesTooltip}\n${r.chatEditResetConversationAndFilesRunning}');
  });

  testWidgets('an enabled entry hands up the draft as it stands', (t) async {
    String? handed;
    await t.pumpWidget(_app(UserEditRow(
      initialText: 'hello',
      onCancel: () {},
      onSend: (_) {},
      rewind: const FileRewindAvailability(FileRewindReason.available),
      onRewind: (text) => handed = text,
    )));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('user-edit-rewind')));
    expect(handed, 'hello',
        reason: 'the reference submits the current draft with the rewind');
  });

  testWidgets('an empty draft has nothing to send, so the entry waits', (t) async {
    await t.pumpWidget(_app(UserEditRow(
      initialText: '   ',
      onCancel: () {},
      onSend: (_) {},
      rewind: const FileRewindAvailability(FileRewindReason.available),
      onRewind: (_) {},
    )));
    await t.pumpAndSettle();
    final button =
        t.widget<IconButton>(find.byKey(const Key('user-edit-rewind')));
    expect(button.onPressed, isNull);
  });
}
