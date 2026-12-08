import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

// The note is not an answer of its own when a rejection is picked. The
// reference types the reason into the deny row and submits the two together
// (PermissionDialog.tsx:1215-1252); the wire carries them together too, as
// {optionId, freeText} (packages/reev_state/lib/src/ws/interactions.dart:150),
// where freeText is gated on the interaction rather than on one option. So a
// note typed with Deny picked answers the deny row, and the free-text option is
// only the answer when nothing is picked.

PermissionPrompt _prompt() => PermissionPrompt(
      'p1',
      subject: 'echo followup-test-1',
      risk: PermissionRisk.medium,
      command: 'echo followup-test-1',
      detail: 'echo followup-test-1',
      options: const [
        PermissionOption('a1', 'Allow', kind: 'allowOnce'),
        PermissionOption('a2', 'Always allow in this session',
            kind: 'allowAlways'),
        PermissionOption('d1', 'Deny', kind: 'rejectOnce'),
        PermissionOption('f1', 'Something else', freeText: true),
      ],
    );

Future<List<(String, String?)>> _mount(WidgetTester t) async {
  final answers = <(String, String?)>[];
  await t.pumpWidget(MaterialApp(
    theme: ReevTheme.zaiDark(),
    localizationsDelegates: const [...GlobalMaterialLocalizations.delegates],
    home: Scaffold(
      body: PermissionDock(
        prompt: _prompt(),
        onAnswer: (id, text) async => answers.add((id, text)),
      ),
    ),
  ));
  await t.pumpAndSettle();
  return answers;
}

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('a note typed with Deny picked answers the deny row',
      (t) async {
    final answers = await _mount(t);

    await t.tap(find.byKey(const ValueKey('approval-option-3')));
    await t.pumpAndSettle();
    await t.enterText(find.byType(TextField), 'that would delete the fixtures');
    await t.pumpAndSettle();
    await t.tap(find.byIcon(Icons.arrow_upward));
    await t.pumpAndSettle();

    expect(answers, [('d1', 'that would delete the fixtures')]);
  });

  testWidgets('a note typed with nothing picked answers the free-text option',
      (t) async {
    final answers = await _mount(t);

    await t.enterText(find.byType(TextField), 'run the tests first');
    await t.pumpAndSettle();
    await t.tap(find.byIcon(Icons.arrow_upward));
    await t.pumpAndSettle();

    expect(answers, [('f1', 'run the tests first')]);
  });

  testWidgets('Confirm carries the typed note on a picked rejection',
      (t) async {
    final answers = await _mount(t);

    await t.tap(find.byKey(const ValueKey('approval-option-3')));
    await t.pumpAndSettle();
    await t.enterText(find.byType(TextField), 'not that directory');
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('approval-confirm')));
    await t.pumpAndSettle();

    expect(answers, [('d1', 'not that directory')]);
  });

  testWidgets('Confirm on an allow row sends no reason', (t) async {
    final answers = await _mount(t);

    await t.tap(find.byKey(const ValueKey('approval-option-1')));
    await t.pumpAndSettle();
    await t.enterText(find.byType(TextField), 'stray text');
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('approval-confirm')));
    await t.pumpAndSettle();

    expect(answers, [('a1', null)]);
  });
}
