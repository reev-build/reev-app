import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/shipped_rows.dart';

void main() {
  setUpAll(loadReevTestFonts);

  group('stripSystemReminders', () {
    test('a trailing block goes and the message stays', () {
      expect(
        stripSystemReminders(
            'echo one\n\n<system-reminder>\nno such file\n</system-reminder>'),
        'echo one',
      );
    });

    test('a block in the middle goes without eating the rest', () {
      expect(
        stripSystemReminders('first\n<system-reminder>x</system-reminder>\nlast'),
        'first\n\nlast',
      );
    });

    test('several blocks, multi-line bodies, any case', () {
      expect(
        stripSystemReminders(
            '<SYSTEM-REMINDER>a\nb</SYSTEM-REMINDER>keep'
            '<System-Reminder>c</System-Reminder>'),
        'keep',
      );
    });

    test('an unterminated block takes the tail, never the opening tag', () {
      final out = stripSystemReminders('ask\n<system-reminder>rest of it');
      expect(out, 'ask');
      expect(out.contains('system-reminder'), isFalse);
    });

    test('a stray closing tag is removed', () {
      expect(stripSystemReminders('ask\n</system-reminder>'), 'ask');
    });

    test('text without a reminder is returned untouched', () {
      const s = 'plain answer\n\nwith a blank line';
      expect(stripSystemReminders(s), s);
    });
  });

  group('sanitizeRows', () {
    test('no reminder anywhere returns the same list', () {
      final rows = <ConversationRow>[
        const UserInputRow('u1', text: 'hi'),
        const AssistantTextRow('a1', markdown: 'hello'),
      ];
      expect(identical(sanitizeRows(rows), rows), isTrue);
    });

    test('a row that is only a block is dropped, not left empty', () {
      final out = sanitizeRows(const <ConversationRow>[
        UserInputRow('u1', text: '<system-reminder>context</system-reminder>'),
        AssistantTextRow('a1', markdown: 'the answer'),
      ]);
      expect(out, hasLength(1));
      expect(out.single.id, 'a1');
    });

    test('ids, status, origin and the time label survive the rewrite', () {
      final out = sanitizeRows(const <ConversationRow>[
        UserInputRow('u1',
            text: 'hi<system-reminder>x</system-reminder>',
            status: SendStatus.failed,
            origin: 'goal'),
        AssistantTextRow('a1',
            markdown: 'done<system-reminder>y</system-reminder>',
            state: AssistantTextState.interrupted,
            timeLabel: '11:53'),
      ]);
      final u = out[0] as UserInputRow;
      expect([u.id, u.text, u.status, u.origin],
          ['u1', 'hi', SendStatus.failed, 'goal']);
      final a = out[1] as AssistantTextRow;
      expect([a.id, a.markdown, a.state, a.timeLabel],
          ['a1', 'done', AssistantTextState.interrupted, '11:53']);
    });
  });

  testWidgets('the pane never paints a system-reminder block', (t) async {
    final c = FixtureController(const SessionPaneState(
      title: 'session',
      modelLabel: 'm',
      rows: [
        UserInputRow('u1', text: 'echo one<system-reminder>ctx</system-reminder>'),
        UserInputRow('u2', text: '<system-reminder>only this</system-reminder>'),
        AssistantTextRow('a1',
            markdown: 'the answer<system-reminder>hidden</system-reminder>'),
      ],
    ));
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      localizationsDelegates: const [...GlobalMaterialLocalizations.delegates],
      home: SessionPane(rowBuilder: shippedRowBuilder(), controller: c),
    ));
    await t.pump(const Duration(milliseconds: 200));
    expect(find.textContaining('system-reminder'), findsNothing);
    expect(find.textContaining('ctx'), findsNothing);
    expect(find.textContaining('only this'), findsNothing);
    expect(find.textContaining('hidden'), findsNothing);
    expect(find.textContaining('echo one'), findsOneWidget);
    expect(find.textContaining('the answer'), findsOneWidget);
    expect(t.takeException(), isNull);
  });
}
