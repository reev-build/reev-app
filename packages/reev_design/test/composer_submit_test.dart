import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Return-key and empty-draft submit rules. The hardware path follows the
/// reference - LexicalChatInput.tsx:850-855 (Return submits; Shift/Ctrl/Meta
/// stay newlines; nothing submits while a turn runs) - and
/// v4/ConversationComposer.tsx:3157-3166 covers allowSubmitWhenEmpty. The soft
/// keyboard path deliberately diverges from the reference: it does not take
/// back the IME's newline to send, so on a phone Return types a newline and the
/// send circle is the only way to send. See reev_composer.dart `_onChanged`.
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

  testWidgets('a soft-keyboard newline stays a newline and never sends',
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
    expect(sent, 0, reason: 'a phone sends from the circle, not from Return');
    expect(c.text, 'hello\n', reason: 'the newline the IME committed is kept');
  });

  testWidgets('a hardware Return sends on a phone-sized viewport too',
      (t) async {
    var sent = 0;
    final c = ReevComposerController();
    t.view.physicalSize = const Size(400, 800);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.resetPhysicalSize);
    addTearDown(t.view.resetDevicePixelRatio);
    await t.pumpWidget(_host(c, onSend: () => sent++));
    await t.enterText(find.byType(TextField), 'hello');
    await t.pump();
    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.pump();
    expect(sent, 1,
        reason: 'a bluetooth keyboard is a hardware keyboard whatever the '
            'screen size, so the rule must not come from the viewport');
  });

  testWidgets('an attachment-only draft is sendable from the send control',
      (t) async {
    var sent = 0;
    final c = ReevComposerController();
    final h = t.ensureSemantics();
    await t.pumpWidget(
        _host(c, onSend: () => sent++, allowSubmitWhenEmpty: true));
    await t.pump();
    await t.tap(find.bySemanticsLabel('Send'));
    await t.pump();
    expect(sent, 1, reason: 'a file attached alone can be sent');
    h.dispose();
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
