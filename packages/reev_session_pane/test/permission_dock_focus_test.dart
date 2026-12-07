import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

/// Probe for the focus policy the reference does not have: a prompt arriving
/// must not take focus away from a composer the user is typing in.
PermissionPrompt _prompt() => const PermissionPrompt(
      'p1',
      subject: 'Run the migration',
      risk: PermissionRisk.medium,
      command: 'flutter build apk',
      options: [
        PermissionOption('a1', 'Allow', kind: 'allowOnce'),
        PermissionOption('d', 'Deny', kind: 'rejectOnce'),
      ],
    );

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('a prompt arriving does not take focus from a typing field',
      (t) async {
    final answers = <String>[];
    final field = FocusNode();
    var showDock = false;
    late StateSetter setOuter;
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      localizationsDelegates: const [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(
        body: StatefulBuilder(builder: (ctx, setState) {
          setOuter = setState;
          return Column(children: [
            TextField(focusNode: field),
            if (showDock)
              PermissionDock(
                  prompt: _prompt(),
                  onAnswer: (id, text) async => answers.add(id)),
          ]);
        }),
      ),
    ));
    field.requestFocus();
    await t.pump();
    expect(field.hasFocus, isTrue, reason: 'setup: the field holds focus');
    setOuter(() => showDock = true);
    await t.pump(const Duration(milliseconds: 300));
    debugPrint('FOCUS-PROBE field.hasFocus=${field.hasFocus} '
        'primary=${FocusManager.instance.primaryFocus?.debugLabel} '
        'answers=$answers');
    expect(field.hasFocus, isTrue,
        reason: 'the dock must stay passive while the composer has focus');
  });

  testWidgets('with nothing focused, the arriving dock takes the keyboard',
      (t) async {
    final answers = <String>[];
    var showDock = false;
    late StateSetter setOuter;
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      localizationsDelegates: const [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(
        body: StatefulBuilder(builder: (ctx, setState) {
          setOuter = setState;
          return Column(children: [
            const TextField(),
            if (showDock)
              PermissionDock(
                  prompt: _prompt(),
                  onAnswer: (id, text) async => answers.add(id)),
          ]);
        }),
      ),
    ));
    setOuter(() => showDock = true);
    await t.pump(const Duration(milliseconds: 300));
    await t.sendKeyEvent(LogicalKeyboardKey.digit1);
    await t.pump();
    debugPrint('FOCUS-PROBE-B answers=$answers '
        'primary=${FocusManager.instance.primaryFocus?.debugLabel}');
    expect(answers, ['a1'],
        reason: 'an arriving prompt answers to a digit when nothing else holds '
            'the keyboard');
  });
}
