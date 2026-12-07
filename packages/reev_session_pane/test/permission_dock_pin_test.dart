import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

/// Row 99: on a long command the option rows and Confirm stay reachable. The
/// reference bounds its dialog and pins the option list (PermissionDialog.tsx
/// :898 max-h with [@media(min-height:36rem)]:overflow-hidden, options pinned
/// at :965 shrink-0), scrolling only the content above them. Ours put the
/// whole dock in one scroll view, so a long command pushed Allow and Deny
/// below the fold. Reverting to the single scroll view fails the first test.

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

PermissionPrompt _prompt(String command) => PermissionPrompt(
      'p1',
      subject: 'Run the migration',
      risk: PermissionRisk.high,
      command: command,
      detail: 'flutter build apk',
      options: const [
        PermissionOption('a1', 'Allow', kind: 'allowOnce'),
        PermissionOption('a2', 'Always allow in this session',
            kind: 'allowAlways'),
        PermissionOption('d', 'Deny', kind: 'rejectOnce'),
      ],
    );

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('a long command keeps the options and Confirm on screen',
      (t) async {
    t.view.physicalSize = const Size(400, 420);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);

    final long = List.generate(40, (i) => 'echo step $i').join('\n');
    await _mount(t, _prompt(long));

    // Confirm only exists once a row is picked (the dock answers on a second
    // tap or on Confirm), so pick one first.
    await t.tap(find.byKey(const ValueKey('approval-option-1')));
    await t.pump();

    const screenH = 420.0;
    final confirm = find.byKey(const Key('approval-confirm'));
    expect(confirm, findsOneWidget);
    expect(t.getRect(confirm).bottom, lessThanOrEqualTo(screenH),
        reason: 'Confirm must not be pushed below the fold');
    // hitTestable is the discriminating check: a row inside the clipped scroll
    // viewport is laid out but cannot be tapped, which is exactly the defect.
    expect(confirm.hitTestable(), findsOneWidget,
        reason: 'Confirm must be tappable without scrolling first');
    for (var i = 1; i <= 3; i++) {
      final row = find.byKey(ValueKey('approval-option-$i'));
      expect(row, findsOneWidget);
      expect(t.getRect(row).bottom, lessThanOrEqualTo(screenH),
          reason: 'option $i must stay reachable without scrolling');
      expect(row.hitTestable(), findsOneWidget,
          reason: 'option $i must be tappable without scrolling first');
    }
    expect(t.takeException(), isNull);
  });

  testWidgets('the command itself scrolls inside the dock', (t) async {
    t.view.physicalSize = const Size(400, 420);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);

    final long = List.generate(40, (i) => 'echo step $i').join('\n');
    await _mount(t, _prompt(long));
    // Confirm only exists once a row is picked; without a pick this test would
    // pass on the broken layout for the wrong reason.
    await t.tap(find.byKey(const ValueKey('approval-option-1')));
    await t.pump();

    expect(
        find.descendant(
            of: find.byType(SingleChildScrollView),
            matching: find.textContaining('echo step')),
        findsWidgets,
        reason: 'the block above the options is the scrolling region');
    expect(
        find.descendant(
            of: find.byType(SingleChildScrollView),
            matching: find.byKey(const Key('approval-confirm'))),
        findsNothing,
        reason: 'Confirm is pinned, not scrolled with the command');
  });
}
