import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

/// Row 23: a prompt raised by a subagent names that subagent, so it is not
/// mistaken for one raised by the session in view. Reference:
/// InteractionRequestOriginBadge.tsx:10-20 (badge only for origin.kind ==
/// "subagent"; the label carries origin.description when present). The field
/// was already on our side of the wire (interactions.dart:51 parses origin);
/// what was missing was the model field and the badge.

Future<void> _mount(WidgetTester t, PermissionPrompt p) async {
  await t.pumpWidget(MaterialApp(
    theme: ReevTheme.zaiDark(),
    localizationsDelegates: const [...GlobalMaterialLocalizations.delegates],
    home: Scaffold(body: PermissionDock(prompt: p, onAnswer: (_, __) async {})),
  ));
  await t.pump(const Duration(milliseconds: 200));
}

PermissionPrompt _prompt(PermissionOrigin? origin) => PermissionPrompt(
      'p1',
      subject: 'Run the migration',
      risk: PermissionRisk.medium,
      command: 'flutter build apk',
      origin: origin,
      options: const [
        PermissionOption('a1', 'Allow', kind: 'allowOnce'),
        PermissionOption('d', 'Deny', kind: 'rejectOnce'),
      ],
    );

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('a subagent prompt names the subagent', (t) async {
    await _mount(
        t,
        _prompt(const PermissionOrigin(
            kind: 'subagent', description: 'planner (wf1@2)')));

    expect(find.text('Subagent · planner (wf1@2)'), findsOneWidget);
  });

  testWidgets('a subagent prompt with no description still says Subagent',
      (t) async {
    await _mount(t, _prompt(const PermissionOrigin(kind: 'subagent')));
    expect(find.text('Subagent'), findsOneWidget);
  });

  testWidgets('a prompt from the session in view shows no badge', (t) async {
    await _mount(t, _prompt(null));
    expect(find.textContaining('Subagent'), findsNothing);
  });

  testWidgets('a non-subagent origin shows no badge', (t) async {
    await _mount(
        t, _prompt(const PermissionOrigin(kind: 'workflow', description: 'x')));
    expect(find.textContaining('Subagent'), findsNothing);
  });
}
