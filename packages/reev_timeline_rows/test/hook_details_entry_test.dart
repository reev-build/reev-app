// The reply's action bar carries the turn's hook details entry, which is where
// the reference puts hooks: it draws no hook row in the transcript
// (ConversationHookDetailsAction, rows + turnId, behind the bar).
//
// Ours drew hooks as a transcript row instead, and that row has never had data
// behind it: the engine emits hook invocations as telemetry, not as rows. So the
// entry is drawn only when the turn actually has hooks, and only on a complete
// reply - the same rule the rest of the bar follows.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart' hide ReevQuotaBanner;
import 'package:reev_timeline_rows/reev_timeline_rows.dart';

import 'host.dart';

HookInvocationView hook(String name) => HookInvocationView({
      'rowId': 11,
      'kind': 'hookInvocation',
      'hookEventName': name,
      'hookCount': 1,
      'state': 'completed',
      'executions': const [],
    });

Widget app(Widget child) => hostApp(
      theme: ReevTheme.zaiLight(),
      locale: const Locale('en'),
      home: Scaffold(body: child),
    );

Map<String, Object?> reply(String state) => {
      'rowId': 7,
      'kind': 'assistantText',
      'text': 'the answer',
      'state': state,
    };

void main() {
  testWidgets('a turn with hooks offers the details entry', (t) async {
    var opened = 0;
    await t.pumpWidget(app(ReevConversationRowView(
      row: reply('complete'),
      hookInvocations: [hook('PreToolUse'), hook('PostToolUse')],
      onHookDetails: () => opened++,
    )));
    await t.pump(const Duration(milliseconds: 200));
    final entry = find.byKey(const ValueKey('message-hook-details'));
    expect(entry, findsOneWidget, reason: 'the turn has hooks');
    await t.tap(entry);
    expect(opened, 1, reason: 'the tap opens the turn\'s details');
  });

  testWidgets('a turn with no hooks draws no entry', (t) async {
    await t.pumpWidget(app(ReevConversationRowView(
      row: reply('complete'),
      onHookDetails: () {},
    )));
    await t.pump(const Duration(milliseconds: 200));
    expect(find.byKey(const ValueKey('message-hook-details')), findsNothing,
        reason: 'nothing to show, so no control to show it with');
  });

  testWidgets('a reply that is not complete draws no entry', (t) async {
    await t.pumpWidget(app(ReevConversationRowView(
      row: reply('streaming'),
      hookInvocations: [hook('PreToolUse')],
      onHookDetails: () {},
    )));
    await t.pump(const Duration(milliseconds: 200));
    expect(find.byKey(const ValueKey('message-hook-details')), findsNothing,
        reason: 'a streaming reply has no action bar at all');
  });
}
