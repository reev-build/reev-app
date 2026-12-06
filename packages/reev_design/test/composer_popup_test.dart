import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

ReevComposerController _c(String text) {
  final c = ReevComposerController();
  c.value = TextEditingValue(
    text: text,
    selection: TextSelection.collapsed(offset: text.length),
  );
  return c;
}

void main() {
  focusRestoreTests();
  test('triggers: @ and \$ after whitespace, / only at line start', () {
    expect(_c('hi @fo').activeToken()?.trigger, '@');
    expect(_c(r'use $sk').activeToken()?.trigger, r'$');
    expect(_c('/he').activeToken()?.trigger, '/');
    expect(_c('line\n/he').activeToken()?.trigger, '/');
    expect(_c('hello /he').activeToken(), isNull);
    expect(
      const ReevComposerChip(kind: ReevChipKind.skill, label: 'x').trigger,
      r'$',
    );
    expect(
      const ReevComposerChip(kind: ReevChipKind.command, label: 'x').trigger,
      '/',
    );
  });

  testWidgets('popup: group headers, disabled skipped, keyboard nav + pick', (
    t,
  ) async {
    final c = ReevComposerController();
    addTearDown(c.dispose);
    ReevComposerChip chip(String l) =>
        ReevComposerChip(kind: ReevChipKind.file, label: l);
    await t.pumpWidget(
      MaterialApp(
        theme: ReevTheme.zaiDark(),
        home: Scaffold(
          body: Align(
            alignment: Alignment.bottomCenter,
            child: ReevComposer(
              controller: c,
              hint: 'h',
              sendLabel: 's',
              stopLabel: 'x',
              attachLabel: 'a',
              onSend: () {},
              suggestionsFor: (trigger, q) => [
                ReevSuggestion(chip: chip('one'), group: 'Files'),
                ReevSuggestion(
                  chip: chip('off'),
                  group: 'Files',
                  enabled: false,
                ),
                ReevSuggestion(chip: chip('two'), group: 'Plugins'),
              ],
            ),
          ),
        ),
      ),
    );
    await t.enterText(find.byType(TextField), '@o');
    await t.pump();
    expect(find.text('Files'), findsOneWidget);
    expect(find.text('Plugins'), findsOneWidget);
    for (final label in ['one', 'off', 'two']) {
      expect(find.text(label), findsOneWidget);
    }
    Semantics sem(String label) => t.widget<Semantics>(
      find.byWidgetPredicate(
        (w) => w is Semantics && w.properties.label == label,
      ),
    );
    // Disabled row is exposed as not enabled.
    expect(sem('off').properties.enabled, isFalse);
    // Initial selection is the first enabled row.
    expect(sem('one').properties.selected, isTrue);
    await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await t.pump();
    // Disabled row skipped: selection moved from 'one' to 'two'.
    expect(sem('two').properties.selected, isTrue);
    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.pump();
    // Popup closed; the token was replaced by the picked chip.
    expect(find.text('Plugins'), findsNothing);
    expect(c.text, isNot(contains('@o')));
  });

  testWidgets('slash panel: Enter takes the best match across groups', (
    t,
  ) async {
    final handle = t.ensureSemantics();
    final c = ReevComposerController();
    addTearDown(c.dispose);
    await t.pumpWidget(
      MaterialApp(
        theme: ReevTheme.zaiDark(),
        home: Scaffold(
          body: Align(
            alignment: Alignment.bottomCenter,
            child: ReevComposer(
              controller: c,
              hint: 'h',
              sendLabel: 's',
              stopLabel: 'x',
              attachLabel: 'a',
              onSend: () {},
              suggestionsFor: (trigger, q) => [
                ReevSuggestion(
                  chip: const ReevComposerChip(
                    kind: ReevChipKind.command,
                    label: 'compact',
                    id: 'compact',
                  ),
                  subtitle: 'Compact the conversation and review notes',
                  group: 'Commands',
                ),
                ReevSuggestion(
                  chip: const ReevComposerChip(
                    kind: ReevChipKind.skill,
                    label: 'review',
                    id: 'skills/review',
                  ),
                  subtitle: 'Review the diff',
                  group: 'Skills',
                ),
                ReevSuggestion(
                  chip: const ReevComposerChip(
                    kind: ReevChipKind.subagent,
                    label: 'reviewer',
                    id: 'ag-1',
                  ),
                  subtitle: 'Reviews changes',
                  group: 'Agents',
                ),
              ],
            ),
          ),
        ),
      ),
    );
    await t.enterText(find.byType(TextField), '/rev');
    await t.pump();
    Semantics sem(String label) => t.widget<Semantics>(
      find.byWidgetPredicate(
        (w) => w is Semantics && w.properties.label == label,
      ),
    );
    // Row one is a command whose description merely contains "review"; the
    // skill's name starts with the query, so the skill is the default.
    expect(sem('review').properties.selected, isTrue);
    expect(sem('compact').properties.selected, isFalse);
    expect(sem('reviewer').properties.selected, isFalse);
    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.pump();
    expect(c.text, isNot(contains('/rev')));
    // The skill was picked, not the command that only mentions "review".
    expect(c.chips.single.label, 'review');
    expect(c.chips.single.kind, ReevChipKind.skill);
    handle.dispose();
  });

  testWidgets('popup rows meet the 48dp android tap target', (t) async {
    final handle = t.ensureSemantics();
    final c = ReevComposerController();
    addTearDown(c.dispose);
    await t.pumpWidget(
      MaterialApp(
        theme: ReevTheme.zaiDark(),
        home: Scaffold(
          body: Align(
            alignment: Alignment.bottomCenter,
            child: ReevComposer(
              controller: c,
              hint: 'h',
              sendLabel: 's',
              stopLabel: 'x',
              attachLabel: 'a',
              onSend: () {},
              suggestionsFor: (trigger, q) => [
                ReevSuggestion(
                  chip: ReevComposerChip(
                    kind: ReevChipKind.file,
                    label: 'one',
                  ),
                ),
                ReevSuggestion(
                  chip: ReevComposerChip(
                    kind: ReevChipKind.file,
                    label: 'two',
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
    await t.enterText(find.byType(TextField), '@o');
    await t.pump();
    expect(find.text('one'), findsOneWidget);
    await expectLater(t, meetsGuideline(androidTapTargetGuideline));
    await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
    handle.dispose();
  });
}

void focusRestoreTests() {
  testWidgets('select menu returns focus to the composer field (C4)', (
    t,
  ) async {
    final node = FocusNode();
    addTearDown(node.dispose);
    final other = FocusNode();
    addTearDown(other.dispose);
    await t.pumpWidget(
      MaterialApp(
        theme: ReevTheme.zaiDark(),
        home: Scaffold(
          body: Column(
            children: [
              TextField(focusNode: node),
              ReevSelectMenu<int>(
                semanticLabel: 'Model',
                selected: 0,
                onSelected: (_) {},
                restoreFocusTo: node,
                options: [
                  ReevOption(value: 0, label: 'A'),
                  ReevOption(value: 1, label: 'B'),
                ],
              ),
              TextField(focusNode: other),
            ],
          ),
        ),
      ),
    );
    other.requestFocus();
    await t.pump();
    await t.tap(find.byType(ReevSelectMenu<int>));
    await t.pumpAndSettle();
    await t.tap(find.text('B').last);
    await t.pumpAndSettle();
    expect(node.hasFocus, isTrue);
    // Dismiss path.
    other.requestFocus();
    await t.pump();
    await t.tap(find.byType(ReevSelectMenu<int>));
    await t.pumpAndSettle();
    await t.tapAt(const Offset(2, 2));
    await t.pumpAndSettle();
    expect(node.hasFocus, isTrue);
  });

  testWidgets('select menu popup renders option icons and a trailing check', (
    t,
  ) async {
    await t.pumpWidget(
      MaterialApp(
        theme: ReevTheme.zaiDark(),
        home: Scaffold(
          body: ReevSelectMenu<int>(
            semanticLabel: 'Mode',
            selected: 1,
            onSelected: (_) {},
            options: const [
              ReevOption(value: 0, label: 'A', icon: Icons.lightbulb_outline),
              ReevOption(
                value: 1,
                label: 'B',
                subtitle: 'Second.',
                icon: Icons.back_hand_outlined,
              ),
            ],
          ),
        ),
      ),
    );
    await t.tap(find.byType(ReevSelectMenu<int>));
    await t.pumpAndSettle();
    // Option icons render in the popup (parity: original mode menu).
    expect(find.byIcon(Icons.lightbulb_outline), findsOneWidget);
    expect(find.byIcon(Icons.back_hand_outlined), findsWidgets);
    // Selected row carries a check; selection is not weight/color alone.
    expect(find.byIcon(Icons.check), findsOneWidget);
    final checkLeft = t.getTopLeft(find.byIcon(Icons.check)).dx;
    final labelLeft = t.getTopLeft(find.text('B').last).dx;
    expect(checkLeft, greaterThan(labelLeft));
  });
}
