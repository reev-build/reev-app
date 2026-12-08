import 'package:flutter/widgets.dart' hide Row;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:intl/date_symbol_data_local.dart'
    show initializeDateFormatting;
import 'package:intl/intl.dart' as intl;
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
import 'package:reev_timeline_rows/reev_timeline_rows.dart'
    show ReevRowClock;

import 'support.dart';
import 'support/test_sessions_index.dart';

/// The clock these masters are cut against: an absolute instant, deliberately
/// built from literals with no reference to the current date.
///
/// A pin derived from now() would shift at midnight and red the morning after
/// it was cut, with the same shape of failure as the wall clock it replaced, and
/// a run an hour later would never see it. The stamp and the label both read
/// this clock, so the label is the time alone in every locale, no date reaches a
/// pixel, and the drawn hour does not depend on the runner's time zone either.
///
/// A golden that contains a clock is not a golden, it is a photograph of today.
DateTime pinnedSessionClock() => DateTime(2026, 1, 1, 21, 33);

/// The label the reply row must draw for [pinnedSessionClock], formatted through
/// intl in the scene's locale, which is the path the row itself takes in
/// clockTime. The date symbols are loaded in setUpAll, so intl cannot fall back
/// to MaterialLocalizations and quietly format something else.
String pinnedReplyLabel(String lang) =>
    intl.DateFormat.jm(lang).format(pinnedSessionClock());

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
  // intl raises for a locale whose symbols were never loaded, and the app only
  // loads them in main(), which these tests do not run.
  setUpAll(() async => initializeDateFormatting());

  Future<void> mount(WidgetTester t, {String lang = 'en', double w = 390, double h = 844, double scale = 1, List<Map<String, dynamic>> pending = const [], List<Map<String, dynamic>> queue = const [], Map<String, dynamic> rest = const {}, bool hookGate = false}) async {
    t.view.physicalSize = Size(w * 2, h * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final tr = FakeTransport();
    await t.pumpWidget(ProviderScope(
      overrides: [
      demoSessionsIndexOverride,
        sessionClockProvider.overrideWithValue(pinnedSessionClock),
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
        child: ReevRowClock(
            now: pinnedSessionClock,
            child: ReevApp(
                router: buildRouter(initialLocation: Routes.session('s1')))),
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
  }

  testWidgets('queued messages render as cards after the timeline', (t) async {
    await mount(t, queue: [
      {'queueItemId': 'q1', 'text': 'also run the tests when done', 'kind': 'prompt', 'dispatch': {'state': 'queued'}},
      {'queueItemId': 'q2', 'text': 'and summarise the failures', 'kind': 'prompt', 'dispatch': {'state': 'queued'}},
    ]);
    expect(find.text('also run the tests when done'), findsOneWidget);
    expect(find.text('and summarise the failures'), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  for (final (lang, name) in [('en', 'ltr'), ('ar', 'rtl')]) {
    testWidgets('golden queued cards $name', (t) async {
      await mount(t, lang: lang, queue: [
        {'queueItemId': 'q1', 'text': 'also run the tests when done', 'kind': 'prompt', 'dispatch': {'state': 'queued'}},
      ]);
      // Content first: the queued prompt is on screen, so the frame below is
      // a session with a queued card in it and not an empty shell.
      expect(find.textContaining('also run the tests when done',
          findRichText: true), findsWidgets);
      expect(t.takeException(), isNull);
      // Proves the RTL layout under the Arabic locale with a queued card in
      // it; the queued prompt above is fixture content, not catalog copy. In
      // this state the composer's catalog hint is not drawn (both the follow-up
      // and the queue hint measure zero), so the Arabic catalog copy here is
      // covered by the session chrome elsewhere, not by this master.
      await expectLater(find.byType(ReevApp),
          matchesGoldenFile('goldens/session_queue_dark_${name}_390x844.png'));
    });
    testWidgets('golden workspace-hook banner $name', (t) async {
      await mount(t, lang: lang, hookGate: true, rest: const {
        'workspaceHookAdmission': {
          'pendingCount': 3,
          'bundleDigest': 'dg-1',
          'workspaceIdentity': 'ws-1',
        },
      });
      expect(find.byKey(const Key('workspace-hook-banner')), findsOneWidget);
      expect(t.takeException(), isNull);
      // Same as the queued master: RTL under the Arabic locale, with the
      // banner present (asserted by key above). No catalog string is drawn in
      // this state, so the frame does not claim one.
      await expectLater(find.byType(ReevApp),
          matchesGoldenFile('goldens/session_hook_banner_dark_${name}_390x844.png'));
    });
  }

  test('queue commands carry the item id and the snapshot revision', () async {
    final sent = <(String, String, int?, String?, String?)>[];
    final c = StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
      queueCommandFn: (type, itemId, rev, {newText, beforeQueueItemId}) async =>
          sent.add((type, itemId, rev, newText, beforeQueueItemId)),
    );
    c.update(ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
          seq: 1,
          queueItems: [
            {'queueItemId': 'q1', 'text': 'a'},
            {'queueItemId': 'q2', 'text': 'b'},
          ],
          rest: const {'revision': 7}),
    ));
    // Queue items map to card rows after the timeline rows.
    final rows = c.state.value.rows;
    expect(rows.whereType<QueuedInputRow>().map((r) => r.id),
        ['queue:q1', 'queue:q2']);
    await c.cancelQueued('queue:q1');
    await c.sendQueued('queue:q2');
    expect(sent, [
      ('deleteQueueItem', 'q1', 7, null, null),
      ('sendQueuedNow', 'q2', 7, null, null),
    ]);
    c.dispose();
  });

  test('queuePaused maps from queue.autoDrain; resumeQueue sends setAutoDrain',
      () async {
    final sent = <(bool, int?)>[];
    final c = StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
      setAutoDrainFn: (autoDrain, rev) async => sent.add((autoDrain, rev)),
    );
    c.update(ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
          seq: 1,
          queueItems: [
            {'queueItemId': 'q1', 'text': 'a'},
          ],
          rest: const {
            'revision': 4,
            'queue': {'autoDrain': false},
          }),
    ));
    expect(c.state.value.queuePaused, isTrue);
    await c.resumeQueue();
    expect(sent, [(true, 4)]);
    // autoDrain true (or empty queue) hides the banner.
    c.update(ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
          seq: 2,
          queueItems: [
            {'queueItemId': 'q1', 'text': 'a'},
          ],
          rest: const {
            'revision': 5,
            'queue': {'autoDrain': true},
          }),
    ));
    expect(c.state.value.queuePaused, isFalse);
    c.dispose();
  });

  test('editUser/retryTurn target the wire entity and trim; no-ops are quiet',
      () async {
    final sent = <(String, String, String, String?)>[];
    final c = StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
      editUserQueryFn: (rowId, entityId, newText, rev,
          {required workspaceMode,
          required attachments,
          required conversationQuotes}) async {
        sent.add(('editUserQuery', rowId, entityId, newText));
        return null;
      },
      retryTurnFn: (rowId, entityId, rev) async =>
          sent.add(('retryTurn', rowId, entityId, null)),
    );
    c.update(ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
          seq: 1,
          rows: RowsWindow(
              window: const [
                {'rowId': 1, 'entityId': 'e1', 'kind': 'userInput', 'text': 'hi', 'turnId': 't1'},
                {'rowId': 2, 'entityId': 'e2', 'kind': 'assistantText', 'text': 'yo', 'turnId': 't1'},
              ],
              totalCount: 2,
              firstRowId: 1),
          rest: const {'revision': 9}),
    ));
    await c.editUser('1', '  hi again  ');
    await c.retryTurn('2');
    // No-ops: empty edit, unknown rows.
    await c.editUser('1', '   ');
    await c.editUser('99', 'x');
    await c.retryTurn('99');
    expect(sent, [
      ('editUserQuery', '1', 'e1', 'hi again'),
      ('retryTurn', '2', 'e2', null),
    ]);
    c.dispose();
  });

  test('forkAssistant returns the child session id from the ack result',
      () async {
    final sent = <(String, String)>[];
    final c = StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
      forkAssistantFn: (rowId, entityId, rev) async {
        sent.add((rowId, entityId));
        return {'type': 'forkAssistant', 'sessionId': 'child-9'};
      },
    );
    c.update(ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
          seq: 1,
          rows: RowsWindow(
              window: const [
                {'rowId': 2, 'entityId': 'e2', 'kind': 'assistantText', 'text': 'yo', 'turnId': 't1'},
              ],
              totalCount: 1,
              firstRowId: 2),
          rest: const {'revision': 9}),
    ));
    expect(await c.forkAssistant('2'), 'child-9');
    expect(sent, [('2', 'e2')]);
    // Unknown row / missing entity: quiet no-op.
    expect(await c.forkAssistant('99'), isNull);
    // A non-fork ack result navigates nowhere.
    final c2 = StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
      forkAssistantFn: (rowId, entityId, rev) async => {'type': 'noop'},
    );
    c2.update(ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
          seq: 1,
          rows: RowsWindow(
              window: const [
                {'rowId': 2, 'entityId': 'e2', 'kind': 'assistantText', 'text': 'yo', 'turnId': 't1'},
              ],
              totalCount: 1,
              firstRowId: 2)),
    ));
    expect(await c2.forkAssistant('2'), isNull);
    c.dispose();
    c2.dispose();
  });

  test('editQueued sends the new text; moveQueued computes the neighbour',
      () async {
    final sent = <(String, String, String?, String?)>[];
    final c = StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
      queueCommandFn: (type, itemId, rev, {newText, beforeQueueItemId}) async =>
          sent.add((type, itemId, newText, beforeQueueItemId)),
    );
    c.update(ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
          seq: 1,
          queueItems: [
            {'queueItemId': 'q1', 'text': 'a'},
            {'queueItemId': 'q2', 'text': 'b'},
            {'queueItemId': 'q3', 'text': 'c'},
          ],
          rest: const {'revision': 3}),
    ));
    await c.editQueued('queue:q2', 'b2');
    // Up: q2 goes before q1.
    await c.moveQueued('queue:q2', -1);
    // Down: q1 goes before q3 (after q2).
    await c.moveQueued('queue:q1', 1);
    // No-ops: unknown id, already first/last.
    await c.moveQueued('queue:nope', 1);
    await c.moveQueued('queue:q1', -1);
    await c.moveQueued('queue:q3', 1);
    expect(sent, [
      ('editQueueItem', 'q2', 'b2', null),
      ('reorderQueueItem', 'q2', null, 'q1'),
      ('reorderQueueItem', 'q1', null, 'q3'),
    ]);
    c.dispose();
  });

  test('workspace hook admission: banner, review command, local dismiss', () async {
    final sent = <(String, Map<String, dynamic>)>[];
    final c = StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
      hookCommandFn: (type, payload) async => sent.add((type, payload)),
      hookGateEnabled: true,
    );
    ConversationState snap(Map<String, dynamic> rest) => ConversationState(
        status: ConversationStatus.live,
        snapshot: ConversationSnapshot(seq: 1, rest: rest));
    // No admission -> no banner.
    c.update(snap(const {'revision': 1}));
    expect(c.state.value.hookAdmission, isNull);
    // pendingCount > 0 -> banner with digest + identity.
    c.update(snap(const {
      'revision': 2,
      'workspaceHookAdmission': {
        'pendingCount': 3,
        'bundleDigest': 'dg-1',
        'workspaceIdentity': 'ws-1',
      },
    }));
    final a = c.state.value.hookAdmission;
    expect(a?.pendingCount, 3);
    expect(a?.bundleDigest, 'dg-1');
    // Review sends requestWorkspaceHookReview with the original payload shape.
    await c.reviewWorkspaceHooks();
    expect(sent.single.$1, 'requestWorkspaceHookReview');
    expect(sent.single.$2, {
      'sessionId': 's1',
      'bundleDigest': 'dg-1',
      'workspaceIdentity': 'ws-1',
    });
    // Dismiss hides it for this session + digest...
    await c.dismissWorkspaceHooks();
    expect(c.state.value.hookAdmission, isNull);
    c.update(snap(const {
      'workspaceHookAdmission': {'pendingCount': 3, 'bundleDigest': 'dg-1'},
    }));
    expect(c.state.value.hookAdmission, isNull);
    // ...but a changed digest re-shows it.
    c.update(snap(const {
      'workspaceHookAdmission': {'pendingCount': 1, 'bundleDigest': 'dg-2'},
    }));
    expect(c.state.value.hookAdmission?.bundleDigest, 'dg-2');
    // pendingCount 0 hides it.
    c.update(snap(const {
      'workspaceHookAdmission': {'pendingCount': 0, 'bundleDigest': 'dg-2'},
    }));
    expect(c.state.value.hookAdmission, isNull);
    c.dispose();
  });

  test('setMode: optimistic state + switchCollaborationMode wire id', () async {
    final sent = <(String, int?)>[];
    final c = StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
      modeCommandFn: (modeId, rev) async => sent.add((modeId, rev)),
    );
    c.update(ConversationState(
        status: ConversationStatus.live,
        snapshot: ConversationSnapshot(seq: 1, rest: const {'revision': 7})));
    expect(c.state.value.mode, ApprovalMode.normal);
    await c.setMode(ApprovalMode.plan);
    expect(c.state.value.mode, ApprovalMode.plan);
    // Server id: normal sends 'build' (access_mode.dart, since 2087fbd6);
    // 'default' is only the legacy alias the reader still accepts.
    await c.setMode(ApprovalMode.normal);
    await c.setMode(ApprovalMode.twop);
    await c.setMode(ApprovalMode.yolo);
    expect(sent, [('plan', 7), ('build', 7), ('twop', 7), ('yolo', 7)]);
    // The optimistic mode survives later snapshot updates.
    c.update(ConversationState(
        status: ConversationStatus.live,
        snapshot: ConversationSnapshot(seq: 2, rest: const {'revision': 8})));
    expect(c.state.value.mode, ApprovalMode.yolo);
    c.dispose();
  });

  testWidgets('real markdown renders table, code, math, link, bold', (t) async {
    await mount(t);
    expect(find.byType(MarkdownView), findsWidgets);
    expect(find.textContaining('bold text', findRichText: true), findsWidgets);
    expect(find.textContaining('app.py', findRichText: true), findsWidgets);
    expect(find.textContaining('fib', findRichText: true), findsWidgets);
    // raw table syntax must not leak as text
    expect(find.textContaining('| --- |', findRichText: true), findsNothing);
    expect(find.textContaining('**bold', findRichText: true), findsNothing);
    expect(t.takeException(), isNull);
    await expectLater(find.byType(ReevApp), matchesGoldenFile('goldens/session_part4_dark_ltr_390x844.png'));
  });

  testWidgets('real markdown renders table, code, math, link, bold in Arabic',
      (t) async {
    await mount(t, lang: 'ar');
    expect(find.byType(MarkdownView), findsWidgets);
    expect(find.textContaining('bold text', findRichText: true), findsWidgets);
    expect(find.textContaining('app.py', findRichText: true), findsWidgets);
    expect(find.textContaining('fib', findRichText: true), findsWidgets);
    expect(find.textContaining('| --- |', findRichText: true), findsNothing);
    expect(find.textContaining('**bold', findRichText: true), findsNothing);
    expect(t.takeException(), isNull);
    await expectLater(find.byType(ReevApp),
        matchesGoldenFile('goldens/session_part4_dark_rtl_390x844.png'));
  });

  for (final lang in ['ar', 'en']) {
    for (final (w, h) in [(390.0, 844.0), (412.0, 915.0), (430.0, 932.0)]) {
      testWidgets('session adapter no overflow $lang ${w}x$h at 2.0x', (t) async {
        await mount(t, lang: lang, w: w, h: h, scale: 2);
        expect(t.takeException(), isNull);
        expect(find.byType(MarkdownView), findsWidgets);
      });
    }
  }

  testWidgets('pending AskUserQuestion replaces the composer', (t) async {
    await mount(t, pending: [
      {
        'interactionId': 'u1',
        'kind': 'userInput',
        'createdAt': 1,
        'payload': {
          'kind': 'userInput',
          'toolName': 'AskUserQuestion',
          'questions': [
            {
              'question': 'Which?',
              'header': 'H',
              'options': [
                {'value': 'a', 'label': 'Alpha'}
              ]
            }
          ]
        },
      }
    ]);
    // The pane's question dock replaces the composer (option tile visible).
    expect(find.byKey(const Key('question-dock')), findsOneWidget);
    expect(find.text('Which?'), findsOneWidget);
    expect(find.text('Alpha'), findsOneWidget);
    expect(find.text('Ask for follow-up changes'), findsNothing);
    expect(t.takeException(), isNull);
  });
  test('turn-tail copy: only the tail segment shows actions, merged text',
      () async {
    final c = StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
    );
    c.update(ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
          seq: 1,
          rows: RowsWindow(
              window: const [
                {'rowId': 1, 'kind': 'userInput', 'text': 'q', 'turnId': 't1'},
                {'rowId': 2, 'kind': 'assistantText', 'text': 'part one', 'turnId': 't1'},
                {'rowId': 3, 'kind': 'assistantText', 'text': 'part two', 'turnId': 't1'},
                {'rowId': 4, 'kind': 'assistantText', 'text': 'other turn', 'turnId': 't2'},
              ],
              totalCount: 4,
              firstRowId: 1)),
    ));
    expect(c.rawRow('2')?['hideActions'], isTrue);
    expect(c.rawRow('3')?['copyText'], 'part one\n\npart two');
    // Single-segment turns are left untouched.
    expect(c.rawRow('4')?['hideActions'], isNull);
    expect(c.rawRow('4')?['copyText'], isNull);
    c.dispose();
  });

  test('turn copy carries the plan body of a plan tool call', () async {
    // Reference resolveAssistantCopyText: a turn's copy is every assistant
    // segment plus the plan markdown, unless that text is already a segment.
    StateSessionController build(List<Map<String, dynamic>> rows) =>
        StateSessionController(
          sessionId: 's1',
          loadOlderFn: () async {},
          stopFn: () async {},
        )..update(ConversationState(
            status: ConversationStatus.live,
            snapshot: ConversationSnapshot(
                seq: 1,
                rows: RowsWindow(
                    window: rows,
                    totalCount: rows.length,
                    firstRowId: 1))));

    // One segment and a plan: the copy is both, in that order.
    final one = build([
      {'rowId': 1, 'kind': 'userInput', 'text': 'q', 'turnId': 't1'},
      {
        'rowId': 2,
        'kind': 'toolCall',
        'toolName': 'ExitPlanMode',
        'status': 'success',
        'turnId': 't1',
        'input': {'plan': '# Plan\n\nstep one'},
      },
      {'rowId': 3, 'kind': 'assistantText', 'text': 'done', 'turnId': 't1'},
    ]);
    expect(one.rawRow('3')?['copyText'], 'done\n\n# Plan\n\nstep one');
    one.dispose();

    // A plan whose text is already one of the segments is not repeated.
    final dup = build([
      {'rowId': 1, 'kind': 'toolCall', 'toolName': 'ExitPlanMode', 'turnId': 't1',
       'input': {'content': 'step one'}},
      {'rowId': 2, 'kind': 'assistantText', 'text': 'step one', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'assistantText', 'text': 'tail', 'turnId': 't1'},
    ]);
    expect(dup.rawRow('3')?['copyText'], 'step one\n\ntail');
    dup.dispose();

    // Streaming: the plan is still partial JSON on inputText.
    final partial = build([
      {'rowId': 1, 'kind': 'toolCall', 'toolName': 'ExitPlanMode', 'turnId': 't1',
       'inputText': '{"plan":"# P"}'},
      {'rowId': 2, 'kind': 'assistantText', 'text': 'ok', 'turnId': 't1'},
    ]);
    expect(partial.rawRow('2')?['copyText'], 'ok\n\n# P');
    partial.dispose();

    // A turn with neither a second segment nor a plan stays untouched.
    final plain = build([
      {'rowId': 1, 'kind': 'assistantText', 'text': 'only', 'turnId': 't1'},
    ]);
    expect(plain.rawRow('1')?['copyText'], isNull);
    plain.dispose();
  });

  test('a text segment with work after it is not the tail, so it shows no '
      'action bar', () async {
    // The 2:49 build: the engine settles the open text row to complete when
    // the next tool call starts, so a turn's intro text was complete and
    // unannotated while Explore and Terminal of the same turn ran below it.
    final c = StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
    );
    c.update(ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
          seq: 1,
          rows: RowsWindow(window: const [
            {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1', 'state': 'open'},
            {'rowId': 2, 'kind': 'userInput', 'text': 'q', 'turnId': 't1'},
            {'rowId': 3, 'kind': 'assistantText', 'text': 'intro', 'turnId': 't1', 'state': 'complete'},
            {'rowId': 4, 'kind': 'toolCall', 'toolName': 'Bash', 'status': 'running', 'turnId': 't1'},
            {'rowId': 5, 'kind': 'assistantText', 'text': 'done', 'turnId': 't1', 'state': 'complete'},
          ], totalCount: 5, firstRowId: 1)),
    ));
    expect(c.rawRow('3')?['hideActions'], isTrue,
        reason: 'the turn keeps working after this text');
    expect(c.rawRow('5')?['hideActions'], isNull,
        reason: 'the answer is the tail, so it keeps the bar');
    expect(c.rawRow('5')?['copyText'], 'intro\n\ndone');
    c.dispose();
  });

  test('a turn that stops at a tool call has no tail segment, so it shows no '
      'action bar', () async {
    final c = StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
    );
    c.update(ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
          seq: 1,
          rows: RowsWindow(window: const [
            {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1', 'state': 'completedSuccess'},
            {'rowId': 2, 'kind': 'userInput', 'text': 'q', 'turnId': 't1'},
            {'rowId': 3, 'kind': 'assistantText', 'text': 'intro', 'turnId': 't1', 'state': 'complete'},
            {'rowId': 4, 'kind': 'toolCall', 'toolName': 'Bash', 'status': 'success', 'turnId': 't1'},
          ], totalCount: 4, firstRowId: 1)),
    ));
    expect(c.rawRow('3')?['hideActions'], isTrue,
        reason: 'no answer row means no place for the bar');
    expect(c.rawRow('3')?['copyText'], isNull);
    c.dispose();
  });

  testWidgets('a drawn reply time is the injected clock, not the wall clock',
      (t) async {
    await mount(t);
    expect(find.textContaining(pinnedReplyLabel('en')), findsWidgets,
        reason: 'the reply time must come from the injected clock; if this fails the '
            'injection is gone and the master is a photograph of today, '
            'which reds at the next minute');
  });
}
