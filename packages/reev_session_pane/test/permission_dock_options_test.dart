import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

Future<void> _mount(WidgetTester t, PermissionPrompt p) async {
  await t.pumpWidget(MaterialApp(
    theme: ReevTheme.zaiDark(),
    localizationsDelegates: const [...GlobalMaterialLocalizations.delegates],
    home: Scaffold(
      body: PermissionDock(prompt: p, onAnswer: (id, text) async {}),
    ),
  ));
  await t.pump(const Duration(milliseconds: 200));
}

PermissionPrompt _prompt(List<PermissionOption> options) => PermissionPrompt(
      'p1',
      subject: 'echo followup-test-1',
      risk: PermissionRisk.medium,
      command: 'echo followup-test-1',
      detail: 'echo followup-test-1',
      options: options,
    );

void main() {
  setUpAll(loadReevTestFonts);

  // Device defect: the engine sends Deny as kind `rejectOnce` with no
  // destructive flag, so the dock used to fall back to a disabled "Cancel" in
  // the deny slot and push the real Deny into a full-width extra row.
  testWidgets('reject kind is the Deny option, and no phantom Cancel',
      (t) async {
    await _mount(
        t,
        _prompt(const [
          PermissionOption('a1', 'Allow', kind: 'allowOnce'),
          PermissionOption('a2', 'Always allow in this session',
              kind: 'allowAlways'),
          PermissionOption('d', 'Deny', kind: 'rejectOnce'),
        ]));
    expect(find.text('Cancel'), findsNothing);
    expect(find.text('Deny'), findsOneWidget);
    expect(find.text('Allow'), findsOneWidget);
    expect(find.text('Always allow in this session'), findsOneWidget);
    expect(find.byKey(const ValueKey('approval-option-1')), findsOneWidget);
    expect(find.byKey(const ValueKey('approval-option-2')), findsOneWidget);
    expect(find.byKey(const ValueKey('approval-option-3')), findsOneWidget);
    expect(find.byKey(const ValueKey('approval-option-4')), findsNothing);
    expect(t.takeException(), isNull);
  });

  testWidgets('wire order is kept and each option carries its description',
      (t) async {
    await _mount(
        t,
        _prompt(const [
          PermissionOption('a1', 'Allow', description: 'Allow only this time',
              kind: 'allowOnce'),
          PermissionOption('d', 'Deny', description: 'Reject it for now',
              kind: 'rejectOnce'),
        ]));
    expect(find.text('Allow only this time'), findsOneWidget);
    expect(find.text('Reject it for now'), findsOneWidget);
    final one = t.getTopLeft(find.byKey(const ValueKey('approval-option-1')));
    final two = t.getTopLeft(find.byKey(const ValueKey('approval-option-2')));
    expect(one.dy, lessThan(two.dy));
    expect(t.takeException(), isNull);
  });

  testWidgets('the free-text option is the input slot, not a numbered row',
      (t) async {
    await _mount(
        t,
        _prompt(const [
          PermissionOption('a1', 'Allow', kind: 'allowOnce'),
          PermissionOption('c', 'Tell the model what to do instead',
              kind: 'custom', freeText: true),
        ]));
    expect(find.byKey(const ValueKey('approval-option-1')), findsOneWidget);
    expect(find.byKey(const ValueKey('approval-option-2')), findsNothing);
    expect(t.takeException(), isNull);
  });
}
