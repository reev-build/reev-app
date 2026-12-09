// Long-session behavior on the host VM: windowing, scroll cost, append cost,
// reading position while the model streams. Budgets are loose on purpose
// (debug VM, no GPU): they catch O(n) regressions, not 60fps on a device.
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';

/// The rows currently mounted, whichever renderer draws them: the pane's own
/// row or the shipped one the app passes a builder for. The guard is about how
/// many rows the window holds, not about which renderer drew them, so it must
/// not stop counting the day one renderer replaces the other.
final Finder _mountedRows = find.byWidgetPredicate(
    (w) => w is RowView || w is ReevConversationRowView);

/// Wall-clock budgets only mean something on a quiet machine: on a shared
/// CI runner they fail regardless of behaviour. Run with REEV_PERF=1.
final bool _perf = Platform.environment['REEV_PERF'] == '1';

List<ConversationRow> _rows(int n) => [
      for (var i = 0; i < n; i++)
        switch (i % 5) {
          0 => UserInputRow('r$i', text: 'Question number $i about the login flow'),
          1 => ReasoningRow('r$i', text: 'thinking about $i'),
          2 => ToolCallRow('r$i', toolName: 'Read lib/auth/file_$i.dart'),
          3 => ToolCallRow('r$i', toolName: 'Terminal', running: i == n - 3),
          _ => AssistantTextRow('r$i', markdown: 'Answer $i. The refresh token was stored before the session was ready, so the first call used an empty header. Mixed مرحبا text $i.'),
        }
    ];

class _Host extends StatefulWidget {
  const _Host(this.rows);
  final ValueNotifier<List<ConversationRow>> rows;
  @override
  State<_Host> createState() => _HostState();
}

class _HostState extends State<_Host> {
  @override
  Widget build(BuildContext context) => ValueListenableBuilder<List<ConversationRow>>(
      valueListenable: widget.rows,
      builder: (c, rows, _) => TimelineView(rows: rows));
}

Widget _app(ValueNotifier<List<ConversationRow>> rows) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiLight(),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(body: _Host(rows)),
    );

Future<List<int>> _timed(WidgetTester t, int frames, Future<void> Function(int) step) async {
  final us = <int>[];
  for (var i = 0; i < frames; i++) {
    final sw = Stopwatch()..start();
    await step(i);
    sw.stop();
    us.add(sw.elapsedMicroseconds);
  }
  us.sort();
  return us;
}

int _p95(List<int> sorted) => sorted[(sorted.length * 0.95).floor().clamp(0, sorted.length - 1)] ~/ 1000;

void main() {
  void phone(WidgetTester t) {
    t.view.physicalSize = const Size(412 * 2.75, 915 * 2.75);
    t.view.devicePixelRatio = 2.75;
    addTearDown(t.view.reset);
  }

  testWidgets('5000 rows: only a window is mounted, first build is fast', (t) async {
    phone(t);
    final rows = ValueNotifier(_rows(5000));
    final sw = Stopwatch()..start();
    await t.pumpWidget(_app(rows));
    await t.pump();
    sw.stop();
    final mounted = _mountedRows.evaluate().length;
    expect(mounted, lessThan(40), reason: 'only visible rows plus cache extent');
    expect(sw.elapsedMilliseconds, lessThan(3000), reason: 'first build of 5000 rows');
    expect(find.byKey(const Key('load-older')), findsNothing, reason: 'older button is past the window until scrolled');
  }, skip: !_perf);

  testWidgets('5000 rows: scrolling stays cheap per frame', (t) async {
    phone(t);
    final rows = ValueNotifier(_rows(5000));
    await t.pumpWidget(_app(rows));
    await t.pump();
    final us = await _timed(t, 60, (i) async {
      await t.drag(find.byKey(const Key('timeline')), const Offset(0, 120), warnIfMissed: false);
      await t.pump(const Duration(milliseconds: 16));
    });
    // ignore: avoid_print
    print('scroll step p95 ${_p95(us)} ms, max ${us.last ~/ 1000} ms');
    expect(_p95(us), lessThan(150));
    expect(_mountedRows.evaluate().length, lessThan(60));
  }, skip: !_perf);

  testWidgets('5000 rows: fling then jump-to-latest returns to newest quickly', (t) async {
    phone(t);
    final rows = ValueNotifier(_rows(5000));
    await t.pumpWidget(_app(rows));
    await t.pump();
    await t.fling(find.byKey(const Key('timeline')), const Offset(0, 800), 6000);
    await t.pump(const Duration(milliseconds: 100));
    await t.pump(const Duration(seconds: 2));
    expect(find.byKey(const Key('jump-latest')), findsOneWidget);
    final sw = Stopwatch()..start();
    await t.tap(find.byKey(const Key('jump-latest')));
    await t.pump(const Duration(milliseconds: 300));
    sw.stop();
    expect(find.byKey(const Key('jump-latest')), findsNothing, reason: 'back at the newest row');
    expect(sw.elapsedMilliseconds, lessThan(1500));
  }, skip: !_perf);

  testWidgets('5000 rows: appending streamed rows costs the same as on a short list', (t) async {
    phone(t);
    final big = ValueNotifier(_rows(5000));
    await t.pumpWidget(_app(big));
    await t.pump();
    final usBig = await _timed(t, 40, (i) async {
      big.value = [...big.value, AssistantTextRow('s$i', markdown: 'token $i', streaming: true)];
      await t.pump(const Duration(milliseconds: 16));
    });
    final small = ValueNotifier(_rows(20));
    await t.pumpWidget(_app(small));
    await t.pump();
    final usSmall = await _timed(t, 40, (i) async {
      small.value = [...small.value, AssistantTextRow('s$i', markdown: 'token $i', streaming: true)];
      await t.pump(const Duration(milliseconds: 16));
    });
    // ignore: avoid_print
    print('append p95 big ${_p95(usBig)} ms, small ${_p95(usSmall)} ms');
    expect(_p95(usBig), lessThan(100));
    expect(_p95(usBig), lessThan(_p95(usSmall) * 4 + 30), reason: 'append must not scale with list length');
  }, skip: !_perf);

  testWidgets('load older grows the window and stays bounded', (t) async {
    phone(t);
    final rows = ValueNotifier(_rows(5000));
    await t.pumpWidget(_app(rows));
    await t.pump();
    // The shipped UX auto-grows the mounted window when the reader reaches
    // the top of the history (_maybeAutoLoadOlder); the 'load-older' button
    // remains only as a fallback. Reaching the top repeatedly must grow the
    // window with no tap, and lazy building must keep mounted rows bounded.
    final ctl = t.state<ScrollableState>(find.byType(Scrollable).first).position;
    final startExtent = ctl.maxScrollExtent;
    for (var k = 0; k < 12; k++) {
      ctl.jumpTo(ctl.maxScrollExtent);
      await t.pump(const Duration(milliseconds: 50));
    }
    expect(ctl.maxScrollExtent, greaterThan(startExtent),
        reason: 'window auto-grows at the top of the history, no tap');
    expect(_mountedRows.evaluate().length, lessThan(60));
  });

  testWidgets('reading history while rows stream in: visible text must not jump', (t) async {
    phone(t);
    final rows = ValueNotifier(_rows(400));
    await t.pumpWidget(_app(rows));
    await t.pump();
    await t.drag(find.byKey(const Key('timeline')), const Offset(0, 900), warnIfMissed: false);
    await t.pump(const Duration(milliseconds: 100));
    final probe = find.textContaining('Question number').first;
    final text = (t.widget(probe) as Text).data!;
    final before = t.getTopLeft(find.text(text).first);
    rows.value = [...rows.value, const AssistantTextRow('late', markdown: 'A late streamed paragraph that adds height to the list bottom.')];
    await t.pump(const Duration(milliseconds: 50));
    await t.pump(const Duration(milliseconds: 50));
    final after = t.getTopLeft(find.text(text).first);
    expect((after.dy - before.dy).abs(), lessThan(1), reason: 'reading position preserved when scrolled up');
  });

  testWidgets('rows held back while reading history appear after jump to latest', (t) async {
    phone(t);
    final rows = ValueNotifier(_rows(400));
    await t.pumpWidget(_app(rows));
    await t.pump();
    await t.drag(find.byKey(const Key('timeline')), const Offset(0, 900), warnIfMissed: false);
    await t.pump(const Duration(milliseconds: 100));
    rows.value = [...rows.value, const AssistantTextRow('late', markdown: 'LATE-ROW-TEXT')];
    await t.pump(const Duration(milliseconds: 50));
    expect(find.text('LATE-ROW-TEXT'), findsNothing);
    await t.tap(find.byKey(const Key('jump-latest')));
    await t.pump(const Duration(milliseconds: 300));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.textContaining('LATE-ROW-TEXT'), findsWidgets);
  });

  testWidgets('sending a message while scrolled up shows it at the bottom', (t) async {
    phone(t);
    final rows = ValueNotifier(_rows(400));
    await t.pumpWidget(_app(rows));
    await t.pump();
    await t.drag(find.byKey(const Key('timeline')), const Offset(0, 900), warnIfMissed: false);
    await t.pump(const Duration(milliseconds: 100));
    rows.value = [...rows.value, const UserInputRow('mine', text: 'MY-NEW-MESSAGE')];
    await t.pump(const Duration(milliseconds: 50));
    await t.pump(const Duration(milliseconds: 50));
    expect(find.textContaining('MY-NEW-MESSAGE'), findsWidgets);
  });
}
