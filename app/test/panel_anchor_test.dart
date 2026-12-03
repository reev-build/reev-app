import 'package:flutter/widgets.dart' hide Row;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/app.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/shell/services.dart';
import 'package:reev_session_pane/reev_session_pane.dart' show ApprovalMode, QueuedInputRow;
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_markdown/reev_markdown.dart';
import 'package:reev_state/reev_state.dart';

import 'support.dart';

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

List<Row> _rows() => [
      {'rowId': 1, 'kind': 'turnHeader', 'turnIndex': 1, 'turnId': 't1'},
      {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'Analyze the project and show tools please', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'assistantText', 'text': "I'll inspect the project first.", 'turnId': 't1'},
      {'rowId': 4, 'kind': 'toolCall', 'toolName': 'Bash', 'status': 'success', 'inputText': 'ls -la && cat README.md', 'turnId': 't1'},
      {'rowId': 5, 'kind': 'assistantText', 'text': _md, 'turnId': 't1'},
    ];


void main() {
  setUpAll(loadReevTestFonts);

Future<FakeTransport> mountTr(WidgetTester t, {String lang = 'en', double w = 390, double h = 844, double scale = 1, List<Map<String, dynamic>> pending = const [], List<Map<String, dynamic>> queue = const [], Map<String, dynamic> rest = const {}, bool hookGate = false}) async {
    t.view.physicalSize = Size(w * 2, h * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final tr = FakeTransport();
    await t.pumpWidget(ProviderScope(
      overrides: [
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
    await mountTr(t, h: 600, queue: [
      {'queueItemId': 'q1', 'text': 'queued while reading', 'kind': 'prompt', 'dispatch': {'state': 'queued'}},
    ]);
    expect(find.text('Idle'), findsOneWidget, reason: 'the panel is up');
    expect(find.text('queued while reading'), findsOneWidget,
        reason: 'newest content stays in view when already at the bottom');
  });

  testWidgets('scrolled up: the status panel appearing holds the reading position',
      (t) async {
    final tr = await mountTr(t, h: 600, queue: const []);
    await scrollUp(t);
    final before = t.getRect(find.text('first point'));
    tr.onFrame!(
        'sub1',
        ConversationFrame.snapshot(
            ConversationSnapshot(
                seq: 2,
                rows: RowsWindow(window: _rows(), totalCount: _rows().length, firstRowId: 1),
                queueItems: [
                  {'queueItemId': 'q1', 'text': 'arrived late', 'kind': 'prompt', 'dispatch': {'state': 'queued'}},
                ],
                rest: const {'revision': 8}),
            toSeq: 2));
    for (var i = 0; i < 8; i++) {
      await t.pump(const Duration(milliseconds: 150));
    }
    expect(find.text('Idle'), findsOneWidget, reason: 'the panel appeared');
    final after = t.getRect(find.text('first point'));
    expect(after.top, closeTo(before.top, 1.0),
        reason: 'measured: the line must not move when the panel takes 52px');
  });

  testWidgets('scrolled up: a generic height change (the notice banner) holds too',
      (t) async {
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
