import 'package:flutter/services.dart' show LogicalKeyboardKey;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Parity row 20: the reference lets Up/Down walk the prompts already sent
/// (PromptHistoryPlugin, LexicalChatInput.tsx:1333-1485, on promptHistory.ts
/// :31-79 @82a618d4). These tests fail if the field goes back to ignoring the
/// arrows whenever the suggestion popup is closed.
Widget _app(Widget composer) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      debugShowCheckedModeBanner: false,
      home: Scaffold(body: composer),
    );

Widget _composer(ReevComposerController c, List<String> sent) => ReevComposer(
      controller: c,
      hint: 'Message',
      sendLabel: 'Send',
      stopLabel: 'Stop',
      attachLabel: 'Attach',
      onSend: () {
        sent.add(c.plainText);
        c.clear();
      },
    );

Future<void> _send(WidgetTester t, String text) async {
  await t.enterText(find.byType(TextField), text);
  await t.pump();
  await t.sendKeyEvent(LogicalKeyboardKey.enter);
  await t.pump();
}

Future<void> _key(WidgetTester t, LogicalKeyboardKey key) async {
  await t.sendKeyEvent(key);
  await t.pump();
}

void main() {
  testWidgets('Up recalls the last sent prompt, then the one before it',
      (t) async {
    final c = ReevComposerController();
    final sent = <String>[];
    await t.pumpWidget(_app(_composer(c, sent)));
    await _send(t, 'first prompt');
    await _send(t, 'second prompt');
    expect(sent, ['first prompt', 'second prompt']);
    expect(c.text, isEmpty);

    await _key(t, LogicalKeyboardKey.arrowUp);
    expect(c.text, 'second prompt', reason: 'Up starts at the newest prompt');
    await _key(t, LogicalKeyboardKey.arrowUp);
    expect(c.text, 'first prompt', reason: 'and walks back');
    await _key(t, LogicalKeyboardKey.arrowUp);
    expect(c.text, 'first prompt', reason: 'it stops at the oldest');

    await _key(t, LogicalKeyboardKey.arrowDown);
    expect(c.text, 'second prompt');
    await _key(t, LogicalKeyboardKey.arrowDown);
    expect(c.text, isEmpty,
        reason: 'past the newest entry the empty draft comes back');
  });

  testWidgets('a recalled prompt can be edited, and editing leaves history',
      (t) async {
    final c = ReevComposerController();
    final sent = <String>[];
    await t.pumpWidget(_app(_composer(c, sent)));
    await _send(t, 'alpha');
    await _send(t, 'beta');
    await _key(t, LogicalKeyboardKey.arrowUp);
    expect(c.text, 'beta');
    await _key(t, LogicalKeyboardKey.arrowUp);
    expect(c.text, 'alpha');

    // Editing the recalled prompt drops out of history browsing: the arrows
    // stop taking history and the caret keeps them (LexicalChatInput.tsx
    // :1355-1378 for the reset, :1420-1426 for the bail-out).
    await t.enterText(find.byType(TextField), 'alpha edited');
    await t.pump();
    await _key(t, LogicalKeyboardKey.arrowUp);
    expect(c.text, 'alpha edited',
        reason: 'an edited draft is not a history entry any more');

    await t.enterText(find.byType(TextField), '');
    await t.pump();
    await _key(t, LogicalKeyboardKey.arrowUp);
    expect(c.text, 'beta', reason: 'a fresh empty field starts from the newest');
  });

  testWidgets('a non-empty draft keeps its own arrow keys', (t) async {
    final c = ReevComposerController();
    final sent = <String>[];
    await t.pumpWidget(_app(_composer(c, sent)));
    await _send(t, 'remembered');
    await t.enterText(find.byType(TextField), 'a draft I am typing');
    await t.pump();
    await _key(t, LogicalKeyboardKey.arrowUp);
    expect(c.text, 'a draft I am typing',
        reason: 'the reference only takes the arrow when the field is empty');
  });

  testWidgets('the same prompt twice in a row is remembered once', (t) async {
    final c = ReevComposerController();
    final sent = <String>[];
    await t.pumpWidget(_app(_composer(c, sent)));
    await _send(t, 'a');
    await _send(t, 'b');
    await _send(t, 'b');
    await _key(t, LogicalKeyboardKey.arrowUp);
    expect(c.text, 'b');
    await _key(t, LogicalKeyboardKey.arrowUp);
    expect(c.text, 'a',
        reason: 'a consecutive duplicate must not sit between b and a');
  });

  testWidgets('a host-supplied history is recalled too', (t) async {
    final c = ReevComposerController();
    final sent = <String>[];
    await t.pumpWidget(_app(ReevComposer(
      controller: c,
      hint: 'Message',
      sendLabel: 'Send',
      stopLabel: 'Stop',
      attachLabel: 'Attach',
      promptHistory: const ['from the host'],
      onSend: () {
        sent.add(c.plainText);
        c.clear();
      },
    )));
    await t.tap(find.byType(TextField));
    await t.pump();
    await _key(t, LogicalKeyboardKey.arrowUp);
    expect(c.text, 'from the host');
  });
}
