import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Row 42: `#` opens the session list in the composer. The scanner that reads
/// the token under the caret accepted only @, / and $, so `#` reached nothing
/// however the suggestion source was wired. The reference routes `#` to
/// sessions alone (MentionPlugin.tsx:176-177, mentionPanelRouting.ts:25-42
/// @82a618d4).
void main() {
  testWidgets('typing `#` opens the suggestion panel, `!` still does not',
      (t) async {
    final asked = <String>[];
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
          suggestionsFor: (trigger, query) {
            asked.add(trigger);
            return const [
              ReevSuggestion(
                  chip: ReevComposerChip(
                      kind: ReevChipKind.session,
                      label: 'first chat',
                      id: 's-1'),
                  group: 'Sessions'),
            ];
          },
        ),
      ),
    ));
    await t.pump();
    await t.enterText(find.byType(TextField), '#');
    await t.pumpAndSettle();
    expect(asked, contains('#'), reason: 'the scanner has to hand `#` over');
    expect(find.text('first chat'), findsOneWidget);

    asked.clear();
    await t.enterText(find.byType(TextField), '!');
    await t.pumpAndSettle();
    expect(asked, isEmpty, reason: '`!` is not a trigger and must stay inert');
  });
}
