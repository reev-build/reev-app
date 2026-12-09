import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart' hide ReevQuotaBanner;
import 'package:reev_timeline_rows/reev_timeline_rows.dart';
import 'host.dart';

Widget app(Widget child, {required bool rtl, bool dark = false, double scale = 1, double width = 390}) {
  return hostApp(
    theme: dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
    locale: Locale(rtl ? 'ar' : 'en'),
    builder: (context, c) => MediaQuery(
      data: MediaQuery.of(context).copyWith(textScaler: TextScaler.linear(scale), disableAnimations: true),
      child: Directionality(textDirection: rtl ? TextDirection.rtl : TextDirection.ltr, child: c!),
    ),
    home: Scaffold(
      body: Align(
        alignment: Alignment.topCenter,
        child: SizedBox(width: width, child: SingleChildScrollView(child: Padding(padding: const EdgeInsets.symmetric(vertical: 8), child: child))),
      ),
    ),
  );
}

RowMap base(String kind, [Map<String, dynamic> extra = const {}]) => {'rowId': 7, 'kind': kind, ...extra};
RowMap marker(Map<String, dynamic> m, [String? lane]) => base('timelineMarker', {'marker': m, if (lane != null) 'lane': lane});

/// 19 widgets: 10 row kinds (+ timelineMarker split in 9 payloads).
final Map<String, Widget Function(bool ar)> cases = {
  'turnHeader': (ar) => ReevConversationRowView(row: base('turnHeader', {'origin': 'userInput', 'state': 'running'})),
  'userInput': (ar) => ReevConversationRowView(row: base('userInput', {
        'origin': 'realUser',
        'text': ar ? 'أصلح مشكلة تسجيل الدخول في التطبيق' : 'Fix the login bug in the app',
        'attachments': [{'filename': 'login.dart'}],
      })),
  'userInput_guided_epilogue': (ar) => ReevConversationRowView(row: base('userInput', {
        'origin': 'goalContinuation',
        'guided': true,
        'text': ar ? 'تابع العمل. ملاحظة من المحرك' : 'Keep going. Engine note',
        'epilogueStart': ar ? 11 : 12,
      })),
  'assistantText': (ar) => ReevConversationRowView(row: base('assistantText', {
        'state': 'complete',
        'text': ar ? 'تم إصلاح المشكلة: يتم حفظ الرمز قبل قراءته.' : 'Fixed: the token is now saved before it is read.',
      })),
  'assistantText_streaming': (ar) => ReevConversationRowView(row: base('assistantText', {
        'state': 'streaming',
        'text': ar ? 'جارٍ العمل على' : 'Working on',
      })),
  'assistantText_failed': (ar) => ReevConversationRowView(row: base('assistantText', {
        'state': 'failed',
        'text': ar ? 'تعذر إكمال' : 'Could not finish',
      })),
  'reasoning': (ar) => ReevConversationRowView(row: base('reasoning', {
        'state': 'complete',
        'durationMs': 4200,
        'text': ar ? 'الرمز يُقرأ قبل أن يُحفظ.' : 'The token is read before it is saved.',
      })),
  'toolCall_running': (ar) => ReevConversationRowView(row: base('toolCall', {
        'toolName': 'Bash', 'status': 'running', 'toolCallId': 'c1', 'inputText': 'flutter test',
      })),
  'toolCall_error': (ar) => ReevConversationRowView(row: base('toolCall', {
        'toolName': ar ? 'تشغيل الاختبارات الطويلة جدًا في المشروع' : 'Run the full project test suite',
        'status': 'error', 'toolCallId': 'c2', 'inputText': 'flutter test',
        'error': {'code': 'E', 'message': ar ? 'فشل الاختبار' : 'Test failed'},
      })),
  'artifact': (ar) => ReevConversationRowView(row: base('artifact', {
        'displayName': ar ? 'ملاحظات المشروع.md' : 'project-report.pdf', 'artifactType': 'pdf', 'sizeBytes': 20480,
      })),
  'subagent': (ar) => ReevConversationRowView(row: base('subagent', {
        'subagentType': 'explore', 'status': 'success', 'summaryText': ar ? 'وُجدت ثلاثة ملفات' : 'Found three files',
      })),
  'unreadable': (ar) => ReevConversationRowView(row: base('unreadable')),
  'hookInvocation': (ar) => ReevConversationRowView(row: base('hookInvocation', {
        'hookEventName': 'PreToolUse', 'hookCount': 2, 'state': 'completed',
        'executions': [
          {'displayName': 'lint', 'state': 'completed', 'outcome': 'success', 'sourceKind': 'project'},
          {'displayName': 'guard', 'state': 'completed', 'outcome': 'blocked', 'sourceKind': 'plugin', 'blockReason': 'protected path'},
        ],
      })),
  'marker_compact_running': (ar) => ReevConversationRowView(row: marker({'type': 'compact', 'origin': 'auto', 'status': 'running'}, 'assistantWork')),
  'marker_compact_auto': (ar) => ReevConversationRowView(row: marker({'type': 'compact', 'origin': 'auto', 'status': 'success'})),
  'marker_worktreeCreated': (ar) => ReevConversationRowView(
        row: marker({'type': 'worktreeCreated', 'path': '/w/source', 'sha': '9e6d2f72d4', 'ref': 'origin/main', 'output': 'HEAD is now at 9e6d2f7\n'}, 'assistantWork')),
  'marker_forkNotice': (ar) => ReevConversationRowView(
        row: marker({'type': 'forkNotice', 'parentSessionId': 's1', 'parentRowId': 3}, 'turnTailBoundary'),
        onNavigateToRow: (_, __) {},
      ),
  'marker_modelChange_switch': (ar) => ReevConversationRowView(row: marker({
        'type': 'modelChange', 'fromProvider': 'zai', 'fromModel': 'glm-4.6', 'toProvider': 'zai', 'toModel': 'glm-5', 'toThought': 'high',
      }, 'lightBoundary')),
  'marker_modelChange_using': (ar) => ReevConversationRowView(row: marker({
        'type': 'modelChange', 'toProvider': 'anthropic', 'toModel': 'claude', 'toThought': 'high',
      }, 'lightBoundary')),
  'marker_goalVerify_pass': (ar) => ReevConversationRowView(row: marker({'type': 'goalVerify', 'iteration': 2, 'outcome': 'pass'}, 'turnTailBoundary')),
  'marker_goalVerify_running': (ar) => ReevConversationRowView(row: marker({'type': 'goalVerify', 'iteration': 1, 'outcome': 'running'})),
};

const hiddenMarkers = {
  'goalSet': {'type': 'goalSet', 'objective': 'x'},
  'forkCreated': {'type': 'forkCreated', 'childSessionId': 'c', 'atRowId': 1},
  'retryNotice': {'type': 'retryNotice', 'attempt': 2, 'reasonCode': 'x'},
  'checkpointRestored': {'type': 'checkpointRestored', 'checkpointId': 'k'},
};

final surfaces = <String, Widget Function(bool ar)>{
  'surface_goalBanner': (ar) => ReevGoalBanner(objective: ar ? 'ترحيل التطبيق إلى فلاتر' : 'Migrate the app to Flutter', status: 'active', iteration: 3),
  'surface_quotaBanner': (ar) => ReevQuotaBanner(kind: ReevQuotaKind.modelVeryLow, modelName: 'GLM-5', remainingPercent: 8, remainingTokens: 120000, onUpgrade: () {}, onDismiss: () {}),
  'surface_recoveryBanner': (ar) => ReevPendingCommandRecoveryBanner(onResend: () {}, onDismiss: () {}),
  'surface_workingRow': (ar) => const ReevWorkingRow(),
  'surface_pendingInteraction': (ar) => ReevPendingInteractionCard(
        title: ar ? 'السماح بتشغيل الأمر؟' : 'Allow this command?',
        detail: 'rm -rf build',
        actions: [ReevButton(label: ar ? 'سماح' : 'Allow', onPressed: () {}), ReevButton(label: ar ? 'رفض' : 'Deny', variant: ReevButtonVariant.secondary, onPressed: () {})],
      ),
  'surface_statusPanel': (ar) => const ReevStatusPanel(running: true, goalObjective: 'Ship', goalIteration: 2, additions: 120, deletions: 14, files: 5, queued: 2),
  'surface_openingIndicator': (ar) => const SizedBox(height: 120, child: ReevOpeningIndicator()),
};

void main() {
  final all = {...cases, ...surfaces};
  for (final e in all.entries) {
    for (final ar in [false, true]) {
      final tag = ar ? 'rtl' : 'ltr';
      testWidgets('${e.key} $tag golden', (t) async {
        t.view.physicalSize = const Size(390, 220) * 2;
        t.view.devicePixelRatio = 2;
        addTearDown(t.view.resetPhysicalSize);
        await t.pumpWidget(app(e.value(ar), rtl: ar));
        await t.pump();
        expect(t.takeException(), isNull);
        await expectLater(find.byType(MaterialApp), matchesGoldenFile('goldens/${e.key}_$tag.png'));
      });
    }
    testWidgets('${e.key} no overflow at 2.0x text scale, narrow, both directions', (t) async {
      for (final ar in [false, true]) {
        t.view.physicalSize = const Size(320, 640);
        t.view.devicePixelRatio = 1;
        await t.pumpWidget(app(e.value(ar), rtl: ar, scale: 2, width: 320));
        await t.pump();
        expect(t.takeException(), isNull, reason: '${e.key} ar=$ar');
      }
      addTearDown(t.view.resetPhysicalSize);
    });
  }

  const hard = ['surface_pendingInteraction', 'surface_quotaBanner', 'surface_recoveryBanner', 'surface_statusPanel', 'toolCall_error', 'userInput'];
  for (final k in hard) {
    testWidgets('$k rtl 2.0x 320px golden', (t) async {
      t.view.physicalSize = const Size(320, 420) * 2;
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.resetPhysicalSize);
      await t.pumpWidget(app(all[k]!(true), rtl: true, scale: 2, width: 320));
      await t.pump();
      expect(t.takeException(), isNull);
      await expectLater(find.byType(MaterialApp), matchesGoldenFile('goldens/${k}_rtl_320_2x.png'));
    });
  }
  for (final e in all.entries) {
    for (final ar in [false, true]) {
      testWidgets('${e.key} dark ${ar ? 'rtl' : 'ltr'} golden', (t) async {
        t.view.physicalSize = const Size(390, 220) * 2;
        t.view.devicePixelRatio = 2;
        addTearDown(t.view.resetPhysicalSize);
        await t.pumpWidget(app(e.value(ar), rtl: ar, dark: true));
        await t.pump();
        expect(t.takeException(), isNull);
        await expectLater(find.byType(MaterialApp), matchesGoldenFile('goldens/dark/${e.key}_${ar ? 'rtl' : 'ltr'}.png'));
      });
    }
  }

  // d206b: the panel ships collapsed as a capsule (reference `variant ===
  // "mini"`); this pins the expanded card that a tap produces, with the plan
  // section and the live header.
  for (final ar in [false, true]) {
    final tag = ar ? 'rtl' : 'ltr';
    testWidgets('surface_statusPanelExpanded $tag golden', (t) async {
      t.view.physicalSize = const Size(390, 420) * 2;
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.resetPhysicalSize);
      await t.pumpWidget(app(const ReevStatusPanel(
        running: true,
        goalObjective: 'Ship',
        goalIteration: 2,
        additions: 120,
        deletions: 14,
        files: 5,
        queued: 2,
        plan: [
          ReevPlanItem('1', 'Read the reference', ReevPlanStatus.completed),
          ReevPlanItem('2', 'Cut the patch', ReevPlanStatus.inProgress),
          ReevPlanItem('3', 'Render it', ReevPlanStatus.pending),
        ],
      ), rtl: ar));
      await t.pump();
      await t.tap(find.byKey(const Key('status-capsule')));
      await t.pump();
      await t.pump(const Duration(milliseconds: 400));
      expect(t.takeException(), isNull);
      await expectLater(find.byType(MaterialApp),
          matchesGoldenFile('goldens/surface_statusPanelExpanded_$tag.png'));
    });
  }

  testWidgets('artifact size humanized, enum values localized', (t) async {
    await t.pumpWidget(app(Column(children: [
      ReevConversationRowView(row: base('artifact', {'displayName': 'a', 'artifactType': 'pdf', 'sizeBytes': 20480})),
      ReevConversationRowView(row: base('turnHeader', {'origin': 'userInput', 'state': 'running'})),
      ReevConversationRowView(row: base('turnHeader', {'origin': 'futureOrigin', 'state': 'running'})),
    ]), rtl: false));
    expect(find.text('\u2066PDF\u2069 · \u206820 KB\u2069'), findsOneWidget);
    expect(find.text('turn · You · Running'), findsOneWidget);
    expect(find.text('turn · futureOrigin · Running'), findsOneWidget);
  });

  for (final h in hiddenMarkers.entries) {
    testWidgets('marker ${h.key} renders nothing (matches original)', (t) async {
      await t.pumpWidget(app(ReevConversationRowView(row: marker(h.value)), rtl: false));
      expect(find.byType(ReevMarkerDivider), findsNothing);
      expect(find.byType(ReevHiddenMarker), findsOneWidget);
    });
  }

  testWidgets('unknown kind and empty streaming reasoning render nothing', (t) async {
    await t.pumpWidget(app(Column(children: [
      ReevConversationRowView(row: base('hole')),
      ReevConversationRowView(row: base('reasoning', {'state': 'streaming', 'text': ''})),
    ]), rtl: false));
    expect(find.byType(ReevReasoningRow), findsNothing);
    expect(find.byType(ReevTurnHeaderRow), findsNothing);
  });

  testWidgets('dispatch covers the 9 original kinds plus unreadable', (t) async {
    // The reference's switch has the same nine and adds `unreadable`
    // (ConversationRowView.tsx:2116 @82a618d4); ours also keeps hookInvocation,
    // which the reference does not draw (row 66 of the parity list).
    expect(ReevConversationRowView.kinds.length, 10);
  });

  testWidgets('markers: labels and ordering of states', (t) async {
    await t.pumpWidget(app(Column(children: [
      ReevConversationRowView(row: marker({'type': 'compact', 'origin': 'manual', 'status': 'noop'})),
      ReevConversationRowView(row: marker({'type': 'compact', 'origin': 'manual', 'status': 'cancelled'})),
      ReevConversationRowView(row: marker({'type': 'goalVerify', 'iteration': 4, 'outcome': 'notSatisfied'})),
    ]), rtl: false));
    expect(find.text('Context is up to date; no compression needed'), findsOneWidget);
    expect(find.text('Context compression interrupted'), findsOneWidget);
    expect(find.text('Iteration 4 · Goal incomplete, continuing'), findsOneWidget);
  });

  testWidgets('modelChange source-less has no arrow; with source has', (t) async {
    await t.pumpWidget(app(ReevConversationRowView(row: marker({'type': 'modelChange', 'toProvider': 'p', 'toModel': 'm', 'toThought': 'x'})), rtl: false));
    expect(find.text('Using p/m'), findsOneWidget);
    expect(find.byIcon(Icons.swap_horiz), findsNothing);
    await t.pumpWidget(app(ReevConversationRowView(row: marker({'type': 'modelChange', 'fromProvider': 'a', 'fromModel': 'b', 'toProvider': 'p', 'toModel': 'm', 'toThought': 'x'})), rtl: false));
    expect(find.text('Model switched a/b → p/m'), findsOneWidget);
  });

  testWidgets('compact action bar is 33dp tall', (t) async {
    // 33dp is the VIDEO value (bubble to next row 59.4pt). The 48dp
    // touch-target floor was consciously set aside per Main (1:07); revisit
    // if this ships to real users.
    await t.pumpWidget(app(const ReevMessageActions(copyText: 'x', compact: true), rtl: false));
    expect(t.getSize(find.byType(ReevMessageActions)).height, 33);
    // The video's 28.3pt pitch was measured copy to anchor, and the reference
    // has no anchor, so that number no longer describes this bar: the pair
    // that survives measures 38.15. Kept as our own measurement, not carried
    // over as if it were still the video's.
    await t.pumpWidget(app(ReevMessageActions(copyText: 'x', compact: true, onFork: () {}), rtl: false));
    final c = t.getCenter(find.byIcon(Icons.content_copy)).dx;
    final a = t.getCenter(find.byIcon(Icons.call_split)).dx;
    expect((a - c).abs(), closeTo(38.15, 0.5));
    // Inset: the compact bar is pulled 11.8pt toward its edge (video: outer
    // glyph 13.2pt from the screen edge).
    expect(c, closeTo(14.15 - 11.8 + (t.getTopLeft(find.byType(ReevMessageActions)).dx), 0.6));
  });

  testWidgets('forkNotice navigates only when handler provided', (t) async {
    String? got;
    await t.pumpWidget(app(ReevConversationRowView(
      row: marker({'type': 'forkNotice', 'parentSessionId': 'sess-9', 'parentRowId': 4}),
      onNavigateToRow: (s, r) => got = '$s:$r',
    ), rtl: false));
    await t.tap(find.text('Forked from conversation'));
    expect(got, 'sess-9:4');
  });

  testWidgets('user epilogue folds into a disclosure', (t) async {
    await t.pumpWidget(app(ReevConversationRowView(row: base('userInput', {'text': 'Hello NOTE', 'epilogueStart': 5, 'origin': 'realUser'})), rtl: false));
    expect(find.text('NOTE'), findsNothing);
    await t.tap(find.text('Show details'));
    await t.pump();
    expect(find.text(' NOTE'), findsOneWidget);
  });

  testWidgets('tool renderer override wins; fallback toggles detail', (t) async {
    await t.pumpWidget(app(ReevConversationRowView(
      row: base('toolCall', {'toolName': 'Read', 'status': 'success', 'inputText': 'a.txt'}),
      toolRenderer: (c, v) => v.toolName == 'Read' ? const Text('CUSTOM') : null,
    ), rtl: false));
    expect(find.text('CUSTOM'), findsOneWidget);
    await t.pumpWidget(app(ReevConversationRowView(row: base('toolCall', {'toolName': 'Bash', 'status': 'success', 'inputText': 'ls'})), rtl: false));
    expect(find.text('ls'), findsNothing);
    await t.tap(find.text('Bash'));
    await t.pump();
    expect(find.text('ls'), findsOneWidget);
  });

  testWidgets('failed tool shows the failure reason while collapsed', (t) async {
    await t.pumpWidget(app(
      ReevConversationRowView(
          row: base('toolCall', {
        'toolName': 'Bash',
        'status': 'failed',
        'inputText': 'make test',
        'error': {'code': 'E', 'message': 'exit code 2\nlong trace tail'},
      })),
      rtl: false,
    ));
    // Collapsed: first error line visible, trace tail ellipsized away.
    expect(find.text('exit code 2'), findsOneWidget);
    expect(find.text('make test'), findsNothing);
    // Expanded: full detail still there.
    await t.tap(find.text('Bash'));
    await t.pump();
    expect(find.text('make test'), findsOneWidget);
    expect(find.textContaining('long trace tail'), findsOneWidget);
  });

  testWidgets('malformed rows never throw', (t) async {
    for (final k in ReevConversationRowView.kinds) {
      await t.pumpWidget(app(ReevConversationRowView(row: {'rowId': 1, 'kind': k, 'marker': 'bad', 'executions': 5, 'attachments': 'x'}), rtl: false));
      expect(t.takeException(), isNull, reason: k);
    }
  });

  testWidgets('Arabic strings resolve in RTL', (t) async {
    await t.pumpWidget(app(ReevConversationRowView(row: marker({'type': 'compact', 'origin': 'manual', 'status': 'success'})), rtl: true));
    expect(find.text('تم ضغط السياق'), findsOneWidget);
  });
  testWidgets('message actions: copy writes the clipboard and swaps to a check', (t) async {
    final logs = <String>[];
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(SystemChannels.platform, (call) async {
      if (call.method == 'Clipboard.setData') {
        logs.add('${call.arguments['text']}');
      }
      return null;
    });
    addTearDown(() => TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(SystemChannels.platform, null));
    await t.pumpWidget(app(
        ReevConversationRowView(row: base('assistantText', {'text': 'the answer'})),
        rtl: false));
    await t.tap(find.byIcon(Icons.content_copy));
    await t.pump();
    expect(logs, ['the answer']);
    expect(find.byIcon(Icons.check), findsOneWidget);
    // 1200ms later the check reverts to the copy icon.
    await t.pump(const Duration(milliseconds: 1300));
    expect(find.byIcon(Icons.content_copy), findsOneWidget);
  });

  testWidgets('assistant actions only on complete; user rows always copy', (t) async {
    for (final state in ['streaming', 'interrupted', 'failed']) {
      await t.pumpWidget(app(
          ReevConversationRowView(row: base('assistantText', {'text': 'x', 'state': state})),
          rtl: false));
      expect(find.byIcon(Icons.content_copy), findsNothing, reason: state);
    }
    await t.pumpWidget(app(
        ReevConversationRowView(row: base('assistantText', {'text': 'x', 'state': 'complete'})),
        rtl: false));
    expect(find.byIcon(Icons.content_copy), findsOneWidget);
    // User rows always draw copy and the pencil (video); the pencil is inert
    // (no tap) until the host supplies onEditUserInput. No behaviour invented.
    await t.pumpWidget(app(
        ReevConversationRowView(row: base('userInput', {'text': 'hello'})),
        rtl: false));
    expect(find.byIcon(Icons.content_copy), findsOneWidget);
    expect(find.byIcon(Icons.edit_outlined), findsOneWidget);
    final pencil = t.widget<InkWell>(find.ancestor(of: find.byIcon(Icons.edit_outlined), matching: find.byType(InkWell)).first);
    expect(pencil.onTap, isNull);
  });

  testWidgets('edit and fork fire with the wire row id', (t) async {
    var edited = -1;
    var forked = -1;
    await t.pumpWidget(app(
        Column(children: [
          ReevConversationRowView(
              row: base('userInput', {'text': 'hello'}),
              onEditUserInput: (id) => edited = id),
          ReevConversationRowView(
              row: base('assistantText', {'text': 'answer'}),
              onForkAssistant: (id) => forked = id),
        ]),
        rtl: false));
    await t.tap(find.byIcon(Icons.edit_outlined));
    await t.tap(find.byIcon(Icons.call_split));
    expect(edited, 7);
    expect(forked, 7);
  });
}
