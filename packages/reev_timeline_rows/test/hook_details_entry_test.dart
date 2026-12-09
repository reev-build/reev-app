// The reply's action bar carries the turn's hook details, which is where the
// reference puts hooks: it draws no hook row in the transcript, it opens a
// popover from the bar (ConversationHookDetailsAction, rows + turnId,
// ConversationRowView.tsx:1547). Ported from the archive's own files, so the
// rules below are the reference's, not ours.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart' hide ReevQuotaBanner;
import 'package:reev_timeline_rows/reev_timeline_rows.dart';

import 'host.dart';

Map<String, Object?> execution({
  String runId = 'r1',
  int index = 0,
  bool didExecute = true,
  String state = 'completed',
  String? outcome = 'success',
  double? durationMs = 120,
  String sourceKind = 'project',
  String? blockReason,
}) =>
    {
      'hookRunId': runId,
      'hookIndex': index,
      'didExecute': didExecute,
      'state': state,
      if (outcome != null) 'outcome': outcome,
      if (durationMs != null) 'durationMs': durationMs,
      'displayName': 'hook',
      'sourceKind': sourceKind,
      if (blockReason != null) 'blockReason': blockReason,
    };

HookInvocationView hook(String name, List<Map<String, Object?>> executions) =>
    HookInvocationView({
      'rowId': 11,
      'kind': 'hookInvocation',
      'turnId': 't1',
      'hookEventName': name,
      'hookCount': executions.length,
      'state': 'completed',
      'executions': executions,
    });

Widget app(Widget child) => hostApp(
      theme: ReevTheme.zaiLight(),
      locale: const Locale('en'),
      home: Scaffold(body: child),
    );

Map<String, Object?> reply(String state, {bool midTurn = false}) => {
      'rowId': 7,
      'kind': 'assistantText',
      'turnId': 't1',
      'text': 'the answer',
      'state': state,
      // The host marks every segment of a turn but the last one.
      if (midTurn) 'hideActions': true,
    };

void main() {
  testWidgets('a turn with a hook offers the entry, and it opens the list',
      (t) async {
    await t.pumpWidget(app(ReevConversationRowView(
      row: reply('complete'),
      hookInvocations: [hook('PreToolUse', [execution()])],
      hookTurnId: 't1',
    )));
    await t.pump(const Duration(milliseconds: 200));
    final trigger = find.byKey(const ValueKey('hook-details-trigger-t1'));
    expect(trigger, findsOneWidget);
    expect(find.byKey(const ValueKey('hook-details-content-t1')), findsNothing,
        reason: 'the list is closed until it is asked for');
    await t.tap(trigger);
    await t.pumpAndSettle();
    expect(find.byKey(const ValueKey('hook-details-content-t1')), findsOneWidget);
    expect(find.text('PreToolUse'), findsOneWidget);
  });

  testWidgets('a turn with no hooks draws no entry', (t) async {
    await t.pumpWidget(app(ReevConversationRowView(
      row: reply('complete'),
      hookTurnId: 't1',
    )));
    await t.pump(const Duration(milliseconds: 200));
    expect(find.byKey(const ValueKey('hook-details-trigger-t1')), findsNothing);
  });

  testWidgets('a hook that never ran draws no entry', (t) async {
    await t.pumpWidget(app(ReevConversationRowView(
      row: reply('complete'),
      hookInvocations: [
        hook('PreToolUse', [execution(didExecute: false)])
      ],
      hookTurnId: 't1',
    )));
    await t.pump(const Duration(milliseconds: 200));
    expect(find.byKey(const ValueKey('hook-details-trigger-t1')), findsNothing,
        reason: 'admitted but never started is not something that happened');
  });

  testWidgets('a mid-turn segment draws no entry', (t) async {
    // The turn's hooks belong to the turn, not to every segment of it: the
    // reference draws the entry where the turn ends, and the host marks the
    // other segments with hideActions.
    await t.pumpWidget(app(ReevConversationRowView(
      row: reply('streaming', midTurn: true),
      hookInvocations: [hook('PreToolUse', [execution()])],
      hookTurnId: 't1',
    )));
    await t.pump(const Duration(milliseconds: 200));
    expect(find.byKey(const ValueKey('hook-details-trigger-t1')), findsNothing);
  });

  testWidgets('a turn with hooks and no reply bar still offers the entry',
      (t) async {
    // The reference's second mount (ConversationTurnGroup): hooks ran, the
    // reply never completed, so there is no action bar - and the entry is the
    // only way to find out a hook blocked or failed.
    await t.pumpWidget(app(ReevConversationRowView(
      row: reply('interrupted'),
      hookInvocations: [
        hook('PreToolUse', [
          execution(outcome: 'blocked', blockReason: 'denied by policy')
        ])
      ],
      hookTurnId: 't1',
    )));
    await t.pump(const Duration(milliseconds: 200));
    expect(find.byKey(const ValueKey('hook-details-trigger-t1')), findsOneWidget,
        reason: 'no reply bar, but the turn still has hooks');
    expect(find.byKey(const ValueKey('reply-actions')), findsNothing,
        reason: 'and the copy/fork bar is still absent');
  });

  testWidgets('a turn with no hooks and no reply bar draws nothing', (t) async {
    await t.pumpWidget(app(ReevConversationRowView(
      row: reply('interrupted'),
      hookTurnId: 't1',
    )));
    await t.pump(const Duration(milliseconds: 200));
    expect(find.byKey(const ValueKey('hook-details-trigger-t1')), findsNothing);
  });

  test('durations follow the reference at its boundaries', () {
    expect(formatHookDuration(0), '0ms');
    expect(formatHookDuration(999), '999ms');
    expect(formatHookDuration(1000), '1.00s');
    expect(formatHookDuration(1500), '1.50s');
    expect(formatHookDuration(9999), '10.00s');
    expect(formatHookDuration(12000), '12.0s');
    expect(formatHookDuration(-5), '0ms', reason: 'clamped, never negative');
  });

  test('the status ladder is the reference order', () {
    HookDetailStatus? st(Map<String, Object?> e) =>
        hookDetailStatus(HookExecutionView(e));
    expect(st(execution(state: 'running', outcome: 'blocked')),
        HookDetailStatus.running);
    expect(st(execution(outcome: 'timed_out')), HookDetailStatus.timedOut);
    expect(st(execution(outcome: 'cancelled')), HookDetailStatus.cancelled);
    expect(st(execution(outcome: 'blocked')), HookDetailStatus.blocked);
    expect(st(execution(state: 'failed', outcome: null)),
        HookDetailStatus.failed);
    expect(st(execution(outcome: 'failed')), HookDetailStatus.failed);
    expect(st(execution()), isNull, reason: 'a clean run has no status');
  });

  test('items sort by hookIndex, skip what did not run, and keep block reason '
      'and duration to their own cases', () {
    final items = buildHookDetailItems([
      hook('PreToolUse', [
        execution(runId: 'b', index: 2, durationMs: 1500),
        execution(runId: 'skip', index: 0, didExecute: false),
        execution(
            runId: 'a',
            index: 1,
            outcome: 'blocked',
            blockReason: 'denied by policy',
            durationMs: 999),
      ]),
    ]);
    expect(items.map((i) => i.key).toList(), ['11:a', '11:b'],
        reason: 'by hookIndex ascending, and the one that never ran is gone');
    expect(items[0].blockReason, 'denied by policy');
    expect(items[1].blockReason, isNull, reason: 'no reason without a block');
    expect(formatHookDuration(items[1].durationMs!), '1.50s');
    final running = buildHookDetailItems([
      hook('Stop', [execution(state: 'running', outcome: null, durationMs: 40)]),
    ]);
    expect(running.single.durationMs, isNull,
        reason: 'no duration while it is still running');
  });
}
