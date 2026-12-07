// The Arabic build still drawing our own prose in English is the defect no
// golden can see: a master cut from the same run compares equal to itself.
// These read the strings out of the frame instead of its pixels.
//
// What stays Latin on purpose: tool names and the user's own data (the command
// that ran, its output, a file name, a search pattern, a subagent type). Every
// entry in [data] below is one of those, taken from the fixture the case builds.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_test_support/testing.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

import 'test_fonts.dart';

Widget host(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('ar'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: const [
        ...ReevL10n.localizationsDelegates,
        ...GlobalMaterialLocalizations.delegates,
      ],
      home: Directionality(
        textDirection: TextDirection.rtl,
        child: Scaffold(
            body: SizedBox(
                width: 390, child: SingleChildScrollView(child: child))),
      ),
    );

void main() {
  setUpAll(loadTestFonts);

  const ar = ToolStrings('ar');
  const ctx = ToolContext(workspacePath: '/ws', l10n: ar);

  Future<void> pumpCard(WidgetTester t, Map<String, Object?> json) async {
    final r = ToolCallRow.fromJson(json);
    await t.pumpWidget(host(ToolCard(
        id: r.toolCallId,
        spec: ToolRendererRegistry().build(r, ctx),
        l10n: ar)));
    await t.pump();
    await t.pump(const Duration(seconds: 1));
    await t.tap(find.byType(ToolCard)); // the body is where the prose lives
    await t.pump();
    await t.pump(const Duration(seconds: 1));
  }

  final cases = <String, (Map<String, Object?>, Set<String>)>{
    // A command that exited non-zero: the card's own "Exit code N" line.
    'bash non-zero exit': (
      {
        'toolCallId': 'b1',
        'toolName': 'Bash',
        'status': 'success',
        'input': {'command': 'ls /nope'},
        'output': {
          'text': 'ls: cannot access',
          'display': {'kind': 'bash', 'stdout': 'ls: cannot access', 'exitCode': 1},
        },
      },
      {'ls', 'nope', 'cannot', 'access'},
    ),
    // A long body: the "show more" button and the copy tooltip.
    'bash long output': (
      {
        'toolCallId': 'b2',
        'toolName': 'Bash',
        'status': 'success',
        'input': {'command': 'seq 1 900'},
        'output': {'text': List.generate(900, (i) => 'line $i').join('\n')},
      },
      {'seq', 'line'},
    ),
    'bash truncated': (
      {
        'toolCallId': 'b3',
        'toolName': 'Bash',
        'status': 'success',
        'input': {'command': 'yes'},
        'output': {
          'text': 'y',
          'display': {'kind': 'bash', 'stdout': 'y', 'truncated': true},
        },
        'meta': {'stdoutBytes': 4096, 'stdoutTruncated': true},
      },
      {'yes', 'KB'},
    ),
    'read': (
      {
        'toolCallId': 'r1',
        'toolName': 'Read',
        'status': 'success',
        'input': {'path': '/ws/a.dart'},
        'output': {'text': 'void main() {}'},
      },
      {'dart', 'void', 'main'},
    ),
    'search': (
      {
        'toolCallId': 'g1',
        'toolName': 'Grep',
        'status': 'success',
        'input': {'pattern': 'foo'},
        'output': {'text': '/ws/a.dart:1:foo'},
      },
      {'foo', 'dart'},
    ),
    'failed call': (
      {
        'toolCallId': 'x1',
        'toolName': 'Bash',
        'status': 'error',
        'input': {'command': 'boom'},
        'error': 'permission denied',
      },
      {'boom', 'permission', 'denied'},
    ),
    // A subagent card: the tool's own input (its description) is data.
    'subagent': (
      {
        'toolCallId': 'ag1',
        'toolName': 'Agent',
        'status': 'success',
        'input': {'description': 'Explore'},
        'output': {'text': 'done'},
      },
      {'Explore', 'done', 'general', 'purpose'},
    ),
  };

  for (final e in cases.entries) {
    testWidgets('arabic card: ${e.key} draws no English prose', (t) async {
      await pumpCard(t, e.value.$1);
      expectNoLatinProse(t,
          subject: find.byType(ToolCard),
          allow: e.value.$2,
          reason: 'card: ${e.key}');
    });
  }

  // The control. Without it the guard could be passing because it reads
  // nothing at all: an English card must fail it.
  testWidgets('control: an English card is refused', (t) async {
    final r = ToolCallRow.fromJson(<String, Object?>{
      'toolCallId': 'en1',
      'toolName': 'Bash',
      'status': 'success',
      'input': {'command': 'seq 1 900'},
      'output': {'text': List.generate(900, (i) => 'line $i').join('\n')},
    });
    await t.pumpWidget(host(ToolCard(
        id: r.toolCallId,
        spec: ToolRendererRegistry().build(
            r, const ToolContext(workspacePath: '/ws')),
        l10n: const ToolStrings('en'))));
    await t.pump();
    await t.tap(find.byType(ToolCard));
    await t.pump();
    expect(
      () => expectNoLatinProse(t,
          subject: find.byType(ToolCard), allow: const {'seq', 'line'}),
      throwsA(isA<TestFailure>()),
      reason: 'an English card must fail the guard, or the guard proves nothing',
    );
  });
}
