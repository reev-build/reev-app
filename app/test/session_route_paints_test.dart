// Does the real /session/<id> route paint anything?
//
// The emu-screens lane screenshots this route in the demo build and uploads
// whatever it caught, and one of those captures was a black frame. This mounts
// the same route the router builds - no demo harness around it - and reads the
// pixels back, so the answer is "the screen drew" or "the screen did not",
// not "the widgets exist".
//
// Three mounts, in the order a real user meets them:
//   A  the route with a workspace resolved (what the app has after boot);
//   B  the route with no workspace resolved yet (base null: the state the
//      screen is in before /workspaces answers, and in a build that never
//      answers);
//   C  the demo env the emu lane builds (REEV_DEMO=true -> demoEnv()), which
//      is the build the black capture came from.
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart' show MissingPluginException;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/app.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/shell/demo.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';

import 'support/test_sessions_index.dart';

class _Transport implements ConversationTransport {
  void Function(String, ConversationFrame)? onFrame;
  @override
  Future<SubscribeAck> subscribe(String sessionId,
      {int? sinceSeq,
      bool forceSnapshot = false,
      required void Function(String, ConversationFrame) onFrame}) async {
    this.onFrame = onFrame;
    return const SubscribeAck('sub1');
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

ConversationFrame oneTurn() => ConversationFrame.snapshot(
      ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(
            window: const [
              {'rowId': 1, 'kind': 'userInput', 'origin': 'realUser', 'text': 'Is this screen alive?', 'turnId': 't1'},
              {'rowId': 2, 'kind': 'assistantText', 'text': 'It is drawing the transcript.', 'turnId': 't1'},
            ],
            totalCount: 2,
            firstRowId: 1),
        rest: const {
          'control': {'canStop': false, 'activeWorks': []},
        },
      ),
      toSeq: 1,
    );

const _base = (
  workspace: WorkspaceKey('/w'),
  scope: ComposerScope('mobile', 'host', null),
);

/// Counts pixels that are not the frame's own most common colour. A screen that
/// painted nothing is one colour edge to edge; a screen that drew its chrome,
/// timeline and composer is thousands.
Future<({int distinct, int ink, int total, String top})> stats(
    WidgetTester t) async {
  final boundary =
      t.renderObject<RenderRepaintBoundary>(find.byKey(const Key('shot')));
  late Uint8List data;
  await t.runAsync(() async {
    final img = await boundary.toImage(pixelRatio: 1);
    final bytes = await img.toByteData(format: ui.ImageByteFormat.rawRgba);
    data = bytes!.buffer.asUint8List();
  });
  final counts = <int, int>{};
  var total = 0;
  for (var i = 0; i + 3 < data.length; i += 4) {
    final c = (data[i] << 24) | (data[i + 1] << 16) | (data[i + 2] << 8) | data[i + 3];
    counts[c] = (counts[c] ?? 0) + 1;
    total++;
  }
  final sorted = counts.entries.toList()..sort((a, b) => b.value.compareTo(a.value));
  final top = sorted.first;
  final ink = total - top.value;
  final topHex = '#${top.key.toRadixString(16).padLeft(8, '0')}';
  return (distinct: counts.length, ink: ink, total: total, top: '$topHex x${top.value}');
}

Future<void> pumpRoute(WidgetTester t,
    {required List<Override> overrides, String initial = '/session/s1'}) async {
  t.view.physicalSize = const Size(1080, 2400);
  t.view.devicePixelRatio = 3;
  addTearDown(t.view.reset);
  await t.pumpWidget(ProviderScope(
    overrides: overrides,
    child: RepaintBoundary(
        key: const Key('shot'),
        child: ReevApp(router: buildRouter(initialLocation: initial))),
  ));
  for (var i = 0; i < 10; i++) {
    await t.pump(const Duration(milliseconds: 100));
  }
}

ConversationFrame emptySession() => ConversationFrame.snapshot(
      ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: const [], totalCount: 0, firstRowId: 0),
        rest: const {
          'control': {'canStop': false, 'activeWorks': []},
        },
      ),
      toSeq: 1,
    );

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('A: the session route paints with a workspace resolved',
      (t) async {
    final tr = _Transport();
    await pumpRoute(t, overrides: [
      demoSessionsIndexOverride,
      conversationTransportProvider.overrideWithValue(tr),
      composerPortProvider.overrideWithValue(_Port()),
      themeModeProvider.overrideWith((_) => ReevThemeMode.zaiDark),
      activeComposerBaseProvider.overrideWith((_) => _base),
    ]);
    tr.onFrame!('sub1', oneTurn());
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    final s = await stats(t);
    // ignore: avoid_print
    print('A ink=${s.ink}/${s.total} distinct=${s.distinct} top=${s.top}');
    expect(find.text('Is this screen alive?'), findsWidgets);
    expect(s.ink, greaterThan(2000), reason: 'the screen drew nothing: $s');
    final ex = t.takeException();
    expect(ex == null || ex is MissingPluginException, isTrue, reason: '$ex');
  });

  testWidgets('B: the session route paints with no workspace resolved yet',
      (t) async {
    final tr = _Transport();
    await pumpRoute(t, overrides: [
      demoSessionsIndexOverride,
      conversationTransportProvider.overrideWithValue(tr),
      composerPortProvider.overrideWithValue(_Port()),
      themeModeProvider.overrideWith((_) => ReevThemeMode.zaiDark),
    ]);
    tr.onFrame!('sub1', oneTurn());
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    final s = await stats(t);
    // ignore: avoid_print
    print('B ink=${s.ink}/${s.total} distinct=${s.distinct} top=${s.top}');
    expect(s.ink, greaterThan(2000), reason: 'the screen drew nothing: $s');
    final ex = t.takeException();
    expect(ex == null || ex is MissingPluginException, isTrue, reason: '$ex');
  });

  testWidgets('D: an empty session on a Pixel 6 frame still draws its chrome',
      (t) async {
    // The worst realistic case for a blank-capture check: nothing in the
    // transcript. If this drew almost nothing, a threshold tuned on a full
    // transcript would call a working screen blank.
    t.view.physicalSize = const Size(1080, 2400);
    t.view.devicePixelRatio = 2.625;
    addTearDown(t.view.reset);
    final tr = _Transport();
    await t.pumpWidget(ProviderScope(
      overrides: [
        demoSessionsIndexOverride,
        conversationTransportProvider.overrideWithValue(tr),
        composerPortProvider.overrideWithValue(_Port()),
        themeModeProvider.overrideWith((_) => ReevThemeMode.zaiDark),
        activeComposerBaseProvider.overrideWith((_) => _base),
      ],
      child: RepaintBoundary(
          key: const Key('shot'),
          child: ReevApp(router: buildRouter(initialLocation: Routes.session('s1')))),
    ));
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    tr.onFrame!('sub1', emptySession());
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    final s = await stats(t);
    // ignore: avoid_print
    print('D ink=${s.ink}/${s.total} distinct=${s.distinct} top=${s.top}');
    expect(s.ink, greaterThan(2000), reason: 'the empty session drew nothing: $s');
    final ex = t.takeException();
    expect(ex == null || ex is MissingPluginException, isTrue, reason: '$ex');
  });

  testWidgets('C: the demo env the emu lane builds paints the session route',
      (t) async {
    final env = demoEnv();
    await pumpRoute(
      t,
      initial: Routes.session(demoSessionId),
      overrides: [
        ...env.overrides,
        themeModeProvider.overrideWith((_) => ReevThemeMode.zaiDark),
        // What _Connected._fetch sets once /workspaces answers.
        activeComposerBaseProvider.overrideWith((_) => _base),
      ],
    );
    final s = await stats(t);
    // ignore: avoid_print
    print('C ink=${s.ink}/${s.total} distinct=${s.distinct} top=${s.top}');
    expect(find.textContaining('Summarize the parser'), findsWidgets);
    expect(s.ink, greaterThan(2000), reason: 'the demo screen drew nothing: $s');
    final ex = t.takeException();
    expect(ex == null || ex is MissingPluginException, isTrue, reason: '$ex');
  });
}
