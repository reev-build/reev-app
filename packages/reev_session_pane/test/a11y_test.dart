// Left on the pane's own row for now: wired to the shipped row, this file's
// tap-target check fails on that row's Copy control (28.3x33 against the 44
// this file requires). That is a defect in the shipped row, not in the pane,
// so the wire-up waits for it rather than loosening the standard.

import 'package:flutter/semantics.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

Widget _host(SessionPaneState st, {TextDirection dir = TextDirection.ltr, double scale = 1, bool reduce = false}) {
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: ReevTheme.zaiLight(),
    locale: dir == TextDirection.rtl ? const Locale('ar') : const Locale('en'),
    supportedLocales: const [Locale('en'), Locale('ar')],
    localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
    builder: (ctx, child) => MediaQuery(
      data: MediaQuery.of(ctx).copyWith(textScaler: TextScaler.linear(scale), disableAnimations: reduce),
      child: Directionality(textDirection: dir, child: child!),
    ),
    home: SessionPane(controller: FixtureController(st)),
  );
}

const _queued = SessionPaneState(
  title: 't', modelLabel: 'm', queuePaused: true,
  rows: [
    UserInputRow('u1', text: 'hello'),
    QueuedInputRow('q1', text: 'queued message one'),
    QueuedInputRow('q2', text: 'queued message two'),
  ],
);

void main() {
  for (final dir in TextDirection.values) {
    for (final scale in [1.0, 2.0]) {
      testWidgets('queue UI tap targets + labels $dir x$scale', (t) async {
        final h = t.ensureSemantics();
        t.view.physicalSize = const Size(800, 1600);
        t.view.devicePixelRatio = 2;
        addTearDown(t.view.reset);
        await t.pumpWidget(_host(_queued, dir: dir, scale: scale));
        await t.pump(const Duration(milliseconds: 300));
        expect(t.takeException(), isNull);
        await expectLater(t, meetsGuideline(iOSTapTargetGuideline));
        await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
        h.dispose();
      });
    }
  }

  testWidgets('streaming caret stops under disableAnimations', (t) async {
    await t.pumpWidget(_host(
        const SessionPaneState(rows: [AssistantTextRow('a1', markdown: 'hi', streaming: true)]),
        reduce: true));
    // would never settle with a repeating controller
    await t.pumpAndSettle(const Duration(milliseconds: 50), EnginePhase.sendSemanticsUpdate, const Duration(seconds: 2));
  });

  testWidgets('queue-paused banner is a live region', (t) async {
    final h = t.ensureSemantics();
    await t.pumpWidget(_host(_queued));
    final node = t.getSemantics(find.byKey(const Key('queue-paused-banner')));
    expect(node.hasFlag(SemanticsFlag.isLiveRegion), isTrue);
    h.dispose();
  });

  testWidgets('announces phases only, never streamed text', (t) async {
    final sent = <String>[];
    t.binding.defaultBinaryMessenger.setMockDecodedMessageHandler<dynamic>(SystemChannels.accessibility, (m) async {
      if (m is Map && m['type'] == 'announce') sent.add((m['data'] as Map)['message'] as String);
      return null;
    });
    addTearDown(() => t.binding.defaultBinaryMessenger.setMockDecodedMessageHandler<dynamic>(SystemChannels.accessibility, null));
    SessionPaneState st(String md, bool streaming) =>
        SessionPaneState(rows: [AssistantTextRow('a1', markdown: md, streaming: streaming)]);
    await t.pumpWidget(_host(st('', false)));
    await t.pumpWidget(_host(st('he', true)));
    await t.pumpWidget(_host(st('hello wor', true)));
    await t.pumpWidget(_host(st('hello world', true)));
    await t.pumpWidget(_host(st('hello world', false)));
    expect(sent, ['Agent is responding', 'Response complete']);
  });
}
