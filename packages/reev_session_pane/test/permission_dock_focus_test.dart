import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

// The permission dock's focus behaviour, the reference's
// PermissionDialog.tsx:637-660: a request that appears puts focus on the row
// the user is being asked about, so a screen reader announces the choice; a
// rejection with a note field moves it to the note. The second test is the one
// that matters most: a request can arrive while the user is mid-message in the
// composer, and stealing the keyboard there would swallow what they typed.

PermissionPrompt _prompt({bool withNote = true}) => PermissionPrompt(
      'p1',
      subject: 'echo followup-test-1',
      risk: PermissionRisk.medium,
      command: 'echo followup-test-1',
      detail: 'echo followup-test-1',
      options: [
        const PermissionOption('a1', 'Allow', kind: 'allowOnce'),
        const PermissionOption('a2', 'Always allow in this session',
            kind: 'allowAlways'),
        const PermissionOption('d1', 'Deny', kind: 'rejectOnce'),
        if (withNote)
          const PermissionOption('f1', 'Something else', freeText: true),
      ],
    );

Widget _app(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      localizationsDelegates: const [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(body: child),
    );

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('a permission that appears focuses its first option', (t) async {
    final handle = t.ensureSemantics();
    await t.pumpWidget(_app(
        PermissionDock(prompt: _prompt(), onAnswer: (id, text) async {})));
    await t.pumpAndSettle();

    expect(FocusManager.instance.primaryFocus?.debugLabel,
        'permission-option-a1');
    // And a screen reader sees it as the focused element, not just the tree.
    final node = t.getSemantics(find.byKey(const ValueKey('approval-option-1')));
    expect(node.hasFlag(SemanticsFlag.isFocused), isTrue);
    handle.dispose();
  });

  testWidgets('a permission arriving mid-typing leaves the composer alone',
      (t) async {
    final field = FocusNode(debugLabel: 'composer');
    addTearDown(field.dispose);
    Widget tree({required bool docked}) => _app(Column(children: [
          TextField(focusNode: field),
          if (docked)
            PermissionDock(prompt: _prompt(), onAnswer: (id, text) async {}),
        ]));

    await t.pumpWidget(tree(docked: false));
    field.requestFocus();
    await t.pumpAndSettle();
    expect(FocusManager.instance.primaryFocus, field);

    await t.pumpWidget(tree(docked: true));
    await t.pumpAndSettle();

    // The dock opened and did not take the keyboard: what the user was typing
    // is still where they left it.
    expect(FocusManager.instance.primaryFocus, field);
    expect(find.byKey(const ValueKey('approval-option-1')), findsOneWidget);
  });

  // Deny is the answer people give fastest, and on a phone focusing the note
  // would raise the keyboard in their way. The row takes the focus; the note
  // opens on an explicit tap.
  testWidgets('picking Deny focuses the row and raises no keyboard', (t) async {
    final answers = <String>[];
    await t.pumpWidget(_app(PermissionDock(
      prompt: _prompt(),
      onAnswer: (id, text) async => answers.add(id),
    )));
    await t.pumpAndSettle();

    await t.tap(find.byKey(const ValueKey('approval-option-3')));
    await t.pumpAndSettle();

    expect(FocusManager.instance.primaryFocus?.debugLabel,
        'permission-option-d1');
    expect(FocusManager.instance.primaryFocus?.context
        ?.findAncestorWidgetOfExactType<EditableText>(), isNull);
    // Picking is not answering: the reference answers on the second tap or on
    // Confirm, and this row still has not answered.
    expect(answers, isEmpty);
  });

  testWidgets('the note still takes focus on an explicit tap', (t) async {
    await t.pumpWidget(_app(
        PermissionDock(prompt: _prompt(), onAnswer: (id, text) async {})));
    await t.pumpAndSettle();

    await t.tap(find.byType(TextField).last);
    await t.pumpAndSettle();

    expect(FocusManager.instance.primaryFocus?.debugLabel, 'permission-note');
  });
}
