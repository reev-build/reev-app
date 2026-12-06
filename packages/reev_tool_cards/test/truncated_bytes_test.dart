// A bounded output has to say how big the whole thing was. "Output truncated"
// on its own cannot tell 4 KB of 4 KB from 4 KB of 900 KB, and the reader is
// the one who has to decide whether to go and look at the rest.
//
// The host already sends the totals on the bash result meta
// (agent-tools/src/bash.rs:725: `stdoutTruncated`, and `stdoutBytes` which is
// what the command produced, not what was kept). The reference keeps the same
// two facts together: execution-output-preview.ts carries `text` bounded at
// 4096 characters next to `totalBytes` and `totalLines`.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';
import 'support/strings.dart';

ToolCallRow bash({Map<String, Object?>? meta}) => ToolCallRow.fromJson({
      'toolCallId': 'c1',
      'toolName': 'Bash',
      'status': 'success',
      'input': {'command': 'flutter test'},
      'output': {'text': 'ok'},
      if (meta != null) 'meta': meta,
    });

Widget host(Widget child) => MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: ReevTheme.zaiDark(),
    home: Scaffold(
        body: Padding(padding: const EdgeInsets.all(16), child: child)));

void main() {
  setUpAll(loadTestFonts);
  final reg = ToolRendererRegistry();
  const ctx = ToolContext(l10n: ToolStrings('en'));
  const en = ToolStrings('en');
  const ar = ToolStrings('ar');

  test('the note carries the true size when the host sent one', () {
    final spec = reg.build(
        bash(meta: {'stdoutTruncated': true, 'stdoutBytes': 900000}), ctx);
    expect(spec.truncated, isTrue);
    expect(spec.truncatedBytes, 900000);
    expect(spec.truncatedNote(en), 'Output truncated \u00b7 879 KB');
    // The words are the approved Arabic, unchanged; only the number is added.
    expect(spec.truncatedNote(ar), contains('\u062a\u0645 \u0627\u0642\u062a\u0637\u0627\u0639 \u0627\u0644\u0646\u0627\u062a\u062c'));
    expect(spec.truncatedNote(ar), contains('879 KB'));
  });

  test('a bounded output with no total still says truncated, without a number',
      () {
    final spec = reg.build(bash(meta: {'stdoutTruncated': true}), ctx);
    expect(spec.truncated, isTrue);
    expect(spec.truncatedBytes, isNull);
    expect(spec.truncatedNote(en), 'Output truncated');
  });

  test('an output the host did not bound has no note and no size', () {
    final spec = reg.build(bash(meta: {'stdoutBytes': 12}), ctx);
    expect(spec.truncated, isFalse);
    expect(spec.truncatedBytes, isNull);
  });

  test('byte sizes read the way a log size is read', () {
    expect(formatByteCount(0), '0 B');
    expect(formatByteCount(1023), '1023 B');
    expect(formatByteCount(1024), '1.0 KB');
    expect(formatByteCount(1536), '1.5 KB');
    expect(formatByteCount(900000), '879 KB');
    expect(formatByteCount(5000000), '4.8 MB');
  });

  testWidgets('the size is on the card, not only in the spec', (t) async {
    // Opened by construction (autoOpen) so the assertion is about the note and
    // not about which InkWell a tap would land on.
    final spec = ToolCardSpec(
      kindLabel: 'Terminal',
      status: CardStatus.done,
      statusLabel: 'Done',
      bodyKind: BodyKind.execute,
      bodyText: 'ok',
      bodyData: const ['flutter test'],
      truncated: true,
      truncatedBytes: 900000,
      autoOpen: true,
    );
    await t.pumpWidget(host(ToolCard(l10n: stringsFor('en'), id: 'c1', spec: spec)));
    await t.pump();
    expect(find.textContaining('879 KB'), findsOneWidget);
  });
}
