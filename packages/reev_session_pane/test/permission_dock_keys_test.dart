import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

/// Rows 21 + 95: the reference answers a permission prompt from a hardware
/// keyboard - digits answer a row, arrows move the selection, Enter confirms
/// (PermissionDialog.tsx:745-800, handleOptionKeyDown :765-810). Row 93 (the
/// first tap only selects) was already fixed at f09e5f1c.
///
/// The dangerous half is the note field: a digit typed there is text, never an
/// answer, so the shortcut scope must not swallow it.

Future<void> _mount(WidgetTester t, PermissionPrompt p,
    {required List<String> answers}) async {
  await t.pumpWidget(MaterialApp(
    theme: ReevTheme.zaiDark(),
    localizationsDelegates: const [...GlobalMaterialLocalizations.delegates],
    home: Scaffold(
      body: PermissionDock(
          prompt: p, onAnswer: (id, text) async => answers.add(id)),
    ),
  ));
  await t.pump(const Duration(milliseconds: 200));
}

PermissionPrompt _prompt({bool note = false}) => PermissionPrompt(
      'p1',
      subject: 'Run the migration',
      risk: PermissionRisk.medium,
      command: 'flutter build apk',
      options: [
        const PermissionOption('a1', 'Allow', kind: 'allowOnce'),
        const PermissionOption('a2', 'Always allow in this session',
            kind: 'allowAlways'),
        const PermissionOption('d', 'Deny', kind: 'rejectOnce'),
        if (note) const PermissionOption('f', 'Tell the model what to do',
            freeText: true, kind: 'custom'),
      ],
    );

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('a digit answers that row directly', (t) async {
    final answers = <String>[];
    await _mount(t, _prompt(), answers: answers);

    await t.sendKeyEvent(LogicalKeyboardKey.digit1);
    await t.pump();

    expect(answers, ['a1']);
  });

  testWidgets('arrows move the selection and Enter answers it', (t) async {
    final answers = <String>[];
    await _mount(t, _prompt(), answers: answers);

    await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await t.pump();
    await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await t.pump();
    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.pump();

    expect(answers, ['a2']);
  });

  testWidgets('a digit typed in the note field is not taken as an answer',
      (t) async {
    final answers = <String>[];
    await _mount(t, _prompt(note: true), answers: answers);

    await t.tap(find.byType(TextField));
    await t.pump();
    // The field really owns the keyboard, otherwise this proves nothing.
    final focus = FocusManager.instance.primaryFocus!;
    expect(
        focus.debugLabel == 'EditableText' ||
            focus.context?.findAncestorWidgetOfExactType<EditableText>() !=
                null,
        isTrue,
        reason: 'the note field must own the keyboard for this test to mean '
            'anything');

    await t.sendKeyEvent(LogicalKeyboardKey.digit1);
    await t.pump();

    // LIMIT: Flutter's test platform does not insert characters from key
    // events into an EditableText, so this cannot assert the field's text.
    // What it pins is the guard: with the note field focused the dock answers
    // nothing. Reverting the _noteOwnsKeyboard check makes this fail.
    expect(answers, isEmpty,
        reason: 'the shortcut must not steal a digit from the note field');
  });

  testWidgets('the keyboard hint is shown with the prompt', (t) async {
    await _mount(t, _prompt(), answers: []);
    expect(find.textContaining('Tab'), findsOneWidget);
  });
}
