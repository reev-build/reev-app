// Row 64: the plan card's body is markdown.
//
// The original draws the plan with the full markdown renderer
// (<MessageResponse>, ToolCallBlocks/renderers/switch-mode.tsx:116-126), so a
// table, a fenced block, a link and a numbered list read as themselves. Ours
// drew the plan with a hand-rolled line loop, and everything past headings and
// bullets fell through as plain text. This mounts the real screen with a real
// plan row, so it fails if the card stops being handed the renderer.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_design/testing.dart';
import 'package:reev_markdown/reev_markdown.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/frame_transport.dart';
import 'support/session_harness.dart';

const planMd = r'''# Ship the plan

| Step | Owner |
| --- | --- |
| Port cards | us |
| Ship the tgz | you |

1. Read the row
2. Cut the patch

See [the runbook](https://example.com/runbook) for the rest.

```dart
final x = 1;
```
''';

void main() {
  // The reading position is process-wide, so one test's scroll offset would
  // be the next test's starting point. Start every test from the top.
  setUp(() => TimelineScrollMemory.shared.clear());
  setUpAll(loadReevTestFonts);

  testWidgets('a plan with a table, a fenced block, a link and a numbered list draws as markdown',
      (t) async {
    phoneWindow(t);
    final h = await mountSession(t);
    await h.show(t, [turnHeaderRow(), userRow(), planRow(markdown: planMd)]);
    await t.pump();

    final card = find.byKey(const ValueKey('tool.3'));
    expect(card, findsOneWidget, reason: 'the plan row is on screen');

    expect(find.descendant(of: card, matching: find.byType(Table)), findsOneWidget,
        reason: 'the table is a table, not its pipes');
    expect(find.descendant(of: card, matching: find.byType(CodeBlockView)), findsWidgets,
        reason: 'the fence is a code block');
    expect(find.descendant(of: card, matching: find.textContaining('the runbook')), findsWidgets,
        reason: 'the link keeps its label');
    expect(find.descendant(of: card, matching: find.textContaining('Cut the patch')), findsWidgets,
        reason: 'the numbered list keeps its items');

    for (final syntax in ['| ---', '[the runbook](', '```', '1. Read the row']) {
      expect(find.descendant(of: card, matching: find.textContaining(syntax)), findsNothing,
          reason: '"$syntax" is markup, not something the user should read');
    }
  });
}
