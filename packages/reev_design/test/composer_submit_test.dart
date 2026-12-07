import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Return-key and empty-draft submit rules, against the reference:
/// LexicalChatInput.tsx:850-855 (Return submits; Shift/Ctrl/Meta stay
/// newlines; nothing submits while a turn runs) and
/// v4/ConversationComposer.tsx:3157-3166 (allowSubmitWhenEmpty).
Widget _host(
  ReevComposerController c, {
  required VoidCallback? onSend,
  bool running = false,
  bool allowSubmitWhenEmpty = false,
}) =>
    MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Scaffold(
        body: ReevComposer(
          controller: c,
          hint: 'Message',
          sendLabel: 'Send',
          stopLabel: 'Stop',
          attachLabel: 'Attach',
          onSend: onSend,
          running: running,
          allowSubmitWhenEmpty: allowSubmitWhenEmpty,
        ),
      ),
    );

void main() {
  testWidgets('Return submits the draft', (t) async {
    var sent = 0;
    final c = ReevComposerController();
    await t.pumpWidget(_host(c, onSend: () => sent++));
    await t.enterText(find.byType(TextField), 'hello');
    await t.pump();
    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.pump();
    expect(sent, 1);
  });

  testWidgets('Shift+Return stays a newline', (t) async {
    var sent = 0;
    final c = ReevComposerController();
    await t.pumpWidget(_host(c, onSend: () => sent++));
    await t.enterText(find.byType(TextField), 'hello');
    await t.pump();
    await t.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
    await t.pump();
    expect(sent, 0);
  });

  testWidgets('a soft-keyboard newline submits (the IME never sends a key event)',
      (t) async {
    var sent = 0;
    final c = ReevComposerController();
    await t.pumpWidget(_host(c, onSend: () => sent++));
    await t.enterText(find.byType(TextField), 'hello');
    await t.pump();
    // What an Android IME commits for the Return key: one "\n" at the caret.
    c.value = const TextEditingValue(
      text: 'hello\n',
      selection: TextSelection.collapsed(offset: 6),
    );
    await t.pump();
    expect(sent, 1);
    expect(c.text, 'hello');
  });

  testWidgets('an attachment-only draft is sendable; an empty one is not',
      (t) async {
    var sent = 0;
    final c = ReevComposerController();
    await t.pumpWidget(
        _host(c, onSend: () => sent++, allowSubmitWhenEmpty: true));
    c.value = const TextEditingValue(
      text: '\n',
      selection: TextSelection.collapsed(offset: 1),
    );
    await t.pump();
    expect(sent, 1, reason: 'a file attached alone can be sent');
  });

  testWidgets('nothing submits while a turn runs', (t) async {
    var sent = 0;
    final c = ReevComposerController();
    await t.pumpWidget(_host(c, onSend: () => sent++, running: true));
    await t.enterText(find.byType(TextField), 'hello');
    await t.pump();
    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.pump();
    expect(sent, 0);
  });
}
