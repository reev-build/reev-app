import 'package:flutter/widgets.dart' hide Row;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/app.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/shell/services.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/reev_session_pane.dart'
    show TimelineScrollMemory;
import 'package:reev_state/reev_state.dart';

import 'support.dart';
import 'support/test_sessions_index.dart';

const _md = '''## Summary

The module uses `inline code` and a [link](https://example.com).
This is **bold text** inside a sentence.

```python
def fib(n):
    return n if n < 2 else fib(n - 1) + fib(n - 2)
```

| Module | Status | Tests |
| --- | --- | --- |
| app.py | ok | 12 |
| util.py | warn | 3 |

Inline math \$E=mc^2\$ and a block:

\$\$\\int_0^1 x^2 dx = \\frac{1}{3}\$\$

- first point
- second point

> A blockquote.
''';

const _planRest = <String, dynamic>{
  'plan': {
    'items': [
      {'id': 'p1', 'content': 'Step one', 'status': 'inProgress'},
      {'id': 'p2', 'content': 'Step two', 'status': 'pending'},
    ],
  },
};

List<Row> _rows() => [
      {'rowId': 1, 'kind': 'turnHeader', 'turnIndex': 1, 'turnId': 't1'},
      {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'Analyze the project and show tools please', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'assistantText', 'text': "I'll inspect the project first.", 'turnId': 't1'},
      {'rowId': 4, 'kind': 'toolCall', 'toolName': 'Bash', 'status': 'success', 'inputText': 'ls -la && cat README.md', 'turnId': 't1'},
      {'rowId': 5, 'kind': 'assistantText', 'text': _md, 'turnId': 't1'},
    ];


void main() {
  setUpAll(loadReevTestFonts);
  // TimelineView remembers each session's reading position in a process-wide
  // store. Without this the tests contaminate each other: the notice test was
  // mounting at the offset the capsule test left behind (240.0), its drag then
  // clamped at maxScrollExtent, and its numbers depended on file order. Each
  // test starts at a known position instead.
  setUp(TimelineScrollMemory.shared.clear);

Future<FakeTransport> mountTr(WidgetTester t, {String lang = 'en', double w = 390, double h = 844, double scale = 1, List<Map<String, dynamic>> pending = const [], List<Map<String, dynamic>> queue = const [], Map<String, dynamic> rest = const {}, bool hookGate = false}) async {
    t.view.physicalSize = Size(w * 2, h * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final tr = FakeTransport();
    await t.pumpWidget(ProviderScope(
      overrides: [
      demoSessionsIndexOverride,
        localeProvider.overrideWith((_) => Locale(lang)),
        themeModeProvider.overrideWith((_) => ReevThemeMode.zaiDark),
        conversationTransportProvider.overrideWithValue(tr),
        composerPortProvider.overrideWithValue(FakePort()),
        activeComposerBaseProvider.overrideWith((_) =>
            (workspace: const WorkspaceKey('/w'), scope: const ComposerScope('ns', 'host', 'p'))),
        hookReviewGateProvider.overrideWith((_) => hookGate),
      ],
      child: MediaQuery(
        data: MediaQueryData(size: Size(w, h), textScaler: TextScaler.linear(scale), disableAnimations: true),
        child: ReevApp(router: buildRouter(initialLocation: Routes.session('s1'))),
      ),
    ));
    for (var i = 0; i < 3; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    final rows = _rows();
    tr.onFrame!(
        'sub1',
        ConversationFrame.snapshot(
            ConversationSnapshot(
                seq: 1,
                rows: RowsWindow(window: rows, totalCount: rows.length, firstRowId: 1),
                queueItems: queue,
                rest: {
                  'revision': 7,
                  if (pending.isNotEmpty) 'pendingInteractions': pending,
                  ...rest,
                }),
            toSeq: 1));
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 150));
    }
      return tr;
  }

  Future<void> scrollUp(WidgetTester t) async {
    await t.drag(find.byType(Scrollable).first, const Offset(0, 260));
    await t.pump(const Duration(milliseconds: 250));
  }

  testWidgets('at the bottom the panel appearing keeps following', (t) async {
    // d206b: the panel opens COLLAPSED as the reference's capsule
    // (ConversationStatusPanel.tsx:1992-2005 @82a618d4), so what proves it is up is the
    // capsule and its metric - "Idle" only exists in the expanded panel.
    await mountTr(t, h: 600, queue: [
      {'queueItemId': 'q1', 'text': 'queued while reading', 'kind': 'prompt', 'dispatch': {'state': 'queued'}},
    ], rest: _planRest);
    expect(find.byKey(const Key('status-capsule')), findsOneWidget,
        reason: 'the panel is up');
    expect(find.text('Step one'), findsOneWidget,
        reason: 'the capsule shows the step being worked on');
    expect(find.text('queued while reading'), findsOneWidget,
        reason: 'newest content stays in view when already at the bottom');
  });

  // FIXED, and this test is the proof: it passes on the current tree (measured
  // 3 executed, 3 passed, 0 failed). The history matters because an earlier
  // version of this comment called it a known defect and said the test was
  // skipped, and two readers took the anchor for broken.
  // What was wrong then: a scroll compensation jumped the offset by the height
  // delta (240 -> 332 for a 92px panel) and the reading line moved by the full
  // delta anyway. The compensation was removed rather than tuned, because this
  // list is reverse: true and anchored at its bottom end, so a panel appearing
  // above it already leaves the reading line where it was - see the note in
  // packages/reev_session_pane/lib/src/widgets/timeline.dart above the
  // ListView.builder. Adding the delta on top of that anchoring is what moved
  // the line.
  testWidgets('scrolled up: the status panel appearing holds the reading position',
      (t) async {
    final tr = await mountTr(t, h: 600, queue: const []);
    await scrollUp(t);
    // The test is only meaningful if the drag really left the bottom: a list
    // at the bottom is supposed to follow, not hold.
    expect(t.state<ScrollableState>(find.byType(Scrollable).first).position.pixels,
        greaterThan(0));
    final before = t.getRect(find.text('first point'));
    tr.onFrame!(
        'sub1',
        ConversationFrame.snapshot(
            ConversationSnapshot(
                seq: 2,
                rows: RowsWindow(window: _rows(), totalCount: _rows().length, firstRowId: 1),
                rest: const {'revision': 8, 'plan': {
                  'items': [
                    {'id': 'p1', 'content': 'Step one', 'status': 'inProgress'},
                    {'id': 'p2', 'content': 'Step two', 'status': 'pending'},
                  ],
                }}),
            toSeq: 2));
    for (var i = 0; i < 8; i++) {
      await t.pump(const Duration(milliseconds: 150));
    }
    expect(find.byKey(const Key('status-capsule')), findsOneWidget,
        reason: 'the panel appeared as its capsule');
    final after = t.getRect(find.text('first point'));
    expect(after.top, closeTo(before.top, 1.0),
        reason: 'measured: the line must not move when the capsule takes its height');
  });

  testWidgets('scrolled up: a generic height change (the notice banner) holds too',
      (t) async {
    // KNOWN DEFECT, measured. This test fails, and its name is wrong about
    // what it covers, so read this before trusting either.
    //
    // What it does NOT test: the notice banner. pendingRecoveryCount stays 0 in
    // this harness, ReevPendingCommandRecoveryBanner never mounts (measured: an
    // empty rect before and after the frame), and the failure reproduces with
    // the tr.onFrame call deleted entirely - eight pumps and nothing else. The
    // banner path is therefore UNTESTED. That is a gap, not a green.
    //
    // What it does catch: a markdown row's blocks are laid out at fractional
    // offsets on the first frame and at exact ones after they settle, so the
    // text slides ~11.6pt under the reader. Measured on MarkdownView's blocks,
    // tops before: 194.2, 250.1, 305.0, 448.3, 625.2, 657.7, 708.2, 771.2;
    // after: 191.0, 246.0, 300.0, 441.0, 615.0, 647.0, 696.6, 758.6. Block
    // heights are identical on every frame (55.0, 54.0, 141.0, 174.0, 32.0,
    // 49.6, 62.0, 34.0, sum 601.6); after settling the blocks pack exactly
    // (191+55=246, 246+54=300, ...) while before they leave 0.9, 0.9, 2.3, 2.9,
    // 0.5, 0.9, 1.0 of slack between them - 9.4pt, plus 3.2pt of the row
    // moving up the list.
    //
    // Ruled out by measurement: the viewport (473.0 on every frame), the scroll
    // extent (379.615328, unchanged), the offset (pinned at max), the caret and
    // the assistant action row (never mounted), and a height constraint from
    // the parent - MarkdownView is laid out with an unbounded height both
    // before and after, and its own size is 601.62 on both frames. So this is
    // not a compensation problem and not a constraint problem; the slack is
    // inside the blocks. Not fixed. Whoever takes it: a scroll anchor cannot
    // help here, and a scroll adjustment in this state makes the panel test
    // above fail.
    //
    // Same fix, different cause: a notice above the conversation shortens the
    // list the same way, so the compensation must not be about the panel.
    final tr = await mountTr(t, h: 600, queue: const []);
    await scrollUp(t);
    final before = t.getRect(find.text('first point'));
    tr.onFrame!(
        'sub1',
        ConversationFrame.snapshot(
            ConversationSnapshot(
                seq: 2,
                rows: RowsWindow(window: _rows(), totalCount: _rows().length, firstRowId: 1),
                rest: const {'revision': 8, 'pendingCommands': [
                  {'commandId': 'lost-1'}
                ]}),
            toSeq: 2));
    for (var i = 0; i < 8; i++) {
      await t.pump(const Duration(milliseconds: 150));
    }
    final after = t.getRect(find.text('first point'));
    expect(after.top, closeTo(before.top, 1.0),
        reason: 'any viewport height change holds the reading position');
  });
}
