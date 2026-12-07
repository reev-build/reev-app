import 'package:flutter/services.dart' show LogicalKeyboardKey;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart';

import 'flow_test.dart' show Env;

/// Row 20, the half the field cannot do itself: the reference keeps the last
/// prompts per session in prefs (promptHistoryStorage.ts @82a618d4), so Up
/// still recalls them in a new composer. The field remembers what it sends
/// while it lives; these tests fail if a send stops reaching the store, or if
/// a fresh composer stops seeding its recall from it.
void main() {
  test('a send is remembered in the session prompt history', () async {
    final e = Env();
    await e.live();
    e.draftN.setText('read the parser');
    expect(await e.flow.submit(), SubmitResult.sent);
    expect(e.c.read(promptHistoryProvider).read(promptHistoryScope(e.key)),
        ['read the parser'],
        reason: 'a prompt the user typed is kept per session');
  });

  test('a compression command is not remembered as a prompt', () async {
    final e = Env();
    await e.live();
    e.draftN.setText('a half-written message');
    await e.flow.submit(commandText: '/compact');
    expect(e.c.read(promptHistoryProvider).read(promptHistoryScope(e.key)),
        isEmpty,
        reason: 'the command is not something the user typed into the field');
    expect(e.draft.text, 'a half-written message', reason: 'draft untouched');
  });

  testWidgets('a fresh composer recalls the prompt the last one sent',
      (t) async {
    // What a previous run leaves behind: the store already holds the prompt.
    // The send-to-store half is the first test above; this is the other end -
    // a composer built fresh reads that store, so recall survives a restart
    // instead of dying with the widget (the reference's promptHistoryStorage).
    final e = Env();
    final store = e.c.read(promptHistoryProvider);
    store.push(promptHistoryScope(e.key), 'read the parser');
    final kept = store.read(promptHistoryScope(e.key));
    expect(kept, ['read the parser'], reason: 'the send reached the store');

    final c = ReevComposerController();
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Scaffold(
        body: ReevComposer(
          controller: c,
          hint: 'Message',
          sendLabel: 'Send',
          stopLabel: 'Stop',
          attachLabel: 'Attach',
          promptHistory: kept,
        ),
      ),
    ));
    await t.showKeyboard(find.byType(TextField));
    await t.pump();
    await t.sendKeyEvent(LogicalKeyboardKey.arrowUp);
    await t.pump();
    expect(c.text, 'read the parser',
        reason: 'the new composer recalls what the last one sent');
  });
}
