import 'dart:io';
import 'dart:ui' as ui;
import 'package:flutter/rendering.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/app.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_app/screens/session_screen.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';
import 'support/test_sessions_index.dart';

class _Transport implements ConversationTransport {
  final onFrame = <String, void Function(String, ConversationFrame)>{};
  @override
  Future<SubscribeAck> subscribe(String sessionId,
      {int? sinceSeq,
      bool forceSnapshot = false,
      required void Function(String, ConversationFrame) onFrame}) async {
    this.onFrame[sessionId] = onFrame;
    return SubscribeAck('sub-$sessionId');
  }

  @override
  Future<void> unsubscribe(String id) async {}
  @override
  Future<void> recover(String id, {required int fromSeq}) async {}
  @override
  Future<List<Row>> rowsRange(String sessionId,
          {required int beforeRowId, required int limit}) async =>
      [];
}

class _Port implements ComposerPort {
  @override
  String newCommandId() => 'c1';
  @override
  Future<SendResult> sendText(SendTextRequest r) async =>
      const SendResult(SendOutcome.accepted);
  @override
  Future<void> stop(String s) async {}
  @override
  Future<List<FileHit>> searchFiles(String w, String q) async => [];
  @override
  Future<String> uploadAttachment(String id, String n, void Function(double) p) async => 'r';
}

List<Row> rows(String who) => [
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
      {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'parent: map the settings lane', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'assistantText', 'text': 'parent: handing it to a subagent.', 'turnId': 't1'},
    ];

List<Row> childRows() => [
      {'rowId': 11, 'kind': 'turnHeader', 'turnId': 'c1'},
      {'rowId': 12, 'kind': 'userInput', 'origin': 'realUser', 'text': 'Map every settings section and report', 'turnId': 'c1'},
      {'rowId': 13, 'kind': 'reasoning', 'text': 'Reading settingsPageConfig first.', 'turnId': 'c1', 'durationMs': 1500},
      {'rowId': 14, 'kind': 'toolCall', 'toolCallId': 'tc1', 'toolName': 'Bash', 'status': 'success',
       'input': {'command': 'rg -n "Section" app/lib/screens/settings_screen.dart'}, 'turnId': 'c1'},
      {'rowId': 15, 'kind': 'toolCall', 'toolCallId': 'tc2', 'toolName': 'EnterPlanMode', 'status': 'success',
       'input': {'plan': '# Plan\n\n1. Read the config\n2. Map every section'}, 'turnId': 'c1'},
      {'rowId': 16, 'kind': 'assistantText', 'text': '18 sections, all wired. Report is in the side tab.', 'turnId': 'c1'},
    ];

ConversationFrame parentFrame() => ConversationFrame.snapshot(
      ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: rows('parent'), totalCount: 3, firstRowId: 1),
        rest: {
          'control': {'canStop': true},
          'subagents': {
            'revision': 3,
            'childSessionIds': ['child-1'],
            'running': [
              {
                'childSessionId': 'child-1',
                'subagentType': 'explore',
                'title': 'Map the settings lane',
                'status': 'running',
              }
            ],
            'endedTotal': 0,
          },
        },
      ),
      toSeq: 1,
    );

ConversationFrame childFrame() => ConversationFrame.snapshot(
      ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: childRows(), totalCount: 6, firstRowId: 11),
      ),
      toSeq: 1,
    );

// ignore: library_private_types_in_public_api
Future<_Transport> pump(WidgetTester t, {Size size = const Size(1600, 1000)}) async {
  t.view.physicalSize = size;
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
  final tr = _Transport();
  await t.pumpWidget(ProviderScope(
    overrides: [
      demoSessionsIndexOverride,
      localeProvider.overrideWith((_) => const Locale('en')),
      conversationTransportProvider.overrideWithValue(tr),
      composerPortProvider.overrideWithValue(_Port()),
      themeModeProvider.overrideWith((_) => ReevThemeMode.zaiDark),
      activeComposerBaseProvider.overrideWith((_) => (
            workspace: const WorkspaceKey('/w'),
            scope: const ComposerScope('mobile', 'host', null),
          )),
    ],
    child: RepaintBoundary(
        key: const Key('shot'),
        child: ReevApp(router: buildRouter(initialLocation: Routes.session('s1')))),
  ));
  await t.pump(const Duration(milliseconds: 400));
  tr.onFrame['s1']!('sub-s1', parentFrame());
  for (var i = 0; i < 8; i++) {
    await t.pump(const Duration(milliseconds: 150));
  }
  return tr;
}

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('a running subagent row opens its child session in a side tab',
      (t) async {
    final tr = await pump(t);
    final composBefore = find.byType(ReevComposerView).evaluate().length;
    // The row is the projection's childSessionId, labelled by its title.
    expect(find.text('Map the settings lane'), findsOneWidget);
    await t.tap(find.text('Map the settings lane'));
    for (var i = 0; i < 8; i++) {
      await t.pump(const Duration(milliseconds: 150));
    }
    // The tab hosts the child session by the engine's own id.
    expect(
        find.byWidgetPredicate(
            (w) => w is SessionScreen && w.sessionId == 'child-1'),
        findsOneWidget);
    // And it renders the child's own conversation, not the parent's.
    tr.onFrame['child-1']?.call('sub-child-1', childFrame());
    for (var i = 0; i < 8; i++) {
      await t.pump(const Duration(milliseconds: 150));
    }
    expect(find.textContaining('Map every settings section and report'),
        findsOneWidget);
    // Read-only child: the transcript renders, and opening the tab added no
    // composer at all - the only one on screen is still the parent's.
    expect(find.byType(ReevComposerView).evaluate().length, composBefore,
        reason: 'the subagent tab must not add a composer');
    expect(find.byType(ReevComposerView), findsOneWidget);
    expect(find.text('Ask for follow-up changes'), findsNothing);
    // The tool renderer is built with readOnly: true for this pane, so no
    // card can offer an action into the child session (unit-proven in
    // reev_tool_cards/test/read_only_context_test.dart).
    expect(t.takeException(), isNull);
  });

  testWidgets('subagent side tab shot', (t) async {
    final tr = await pump(t);
    await t.tap(find.text('Map the settings lane'));
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 150));
    }
    tr.onFrame['child-1']?.call('sub-child-1', childFrame());
    for (var i = 0; i < 8; i++) {
      await t.pump(const Duration(milliseconds: 150));
    }
    await t.runAsync(() async {
      final b = t.renderObject<RenderRepaintBoundary>(find.byKey(const Key('shot')));
      final img = await b.toImage(pixelRatio: 1);
      final bytes = await img.toByteData(format: ui.ImageByteFormat.png);
      Directory('/tmp/shot').createSync(recursive: true);
      File('/tmp/shot/subagent_pane.png').writeAsBytesSync(bytes!.buffer.asUint8List());
    });
    debugPrint('EXC ${t.takeException()}');
  });
}
