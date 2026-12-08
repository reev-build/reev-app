// The self-test for the ambient clock guard. Its job is to make a guard that
// passes everything fail: if expectNoAmbientClockReads stops throwing on the
// first case below, this file goes red, and nobody can ship the guard as a
// no-op.

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'support/ambient_clock_lint.dart';

Widget _host(Widget child) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      home: Scaffold(body: child),
    );

void main() {
  final t0 = DateTime(2026, 1, 1, 12);

  testWidgets('fails on a working indicator given a start and no clock',
      (t) async {
    await t.pumpWidget(_host(ReevWorkingIndicator(since: t0)));
    expect(
      () => expectNoAmbientClockReads(t),
      throwsA(predicate((e) {
        final text = e.toString();
        return text.contains('ReevWorkingIndicator') &&
            text.contains('since') &&
            text.contains('clock');
      })),
    );
  });

  testWidgets('passes once the clock is injected', (t) async {
    final now = t0.add(const Duration(seconds: 3));
    await t.pumpWidget(_host(ReevWorkingIndicator(since: t0, clock: () => now)));
    expectNoAmbientClockReads(t);
  });

  testWidgets('passes when no duration is drawn at all', (t) async {
    await t.pumpWidget(_host(const ReevWorkingIndicator()));
    expectNoAmbientClockReads(t);
  });

  testWidgets('fails on a countdown glyph given a window and no clock',
      (t) async {
    await t.pumpWidget(_host(ReevTaskInteractionGlyph(
      visibleAtMs: t0.millisecondsSinceEpoch,
      deadlineAtMs: t0.add(const Duration(minutes: 2)).millisecondsSinceEpoch,
    )));
    expect(
      () => expectNoAmbientClockReads(t),
      throwsA(predicate((e) {
        final text = e.toString();
        return text.contains('ReevTaskInteractionGlyph') &&
            text.contains('visibleAtMs') &&
            text.contains('clock');
      })),
    );
  });

  testWidgets('an exemption without a reason is itself a failure', (t) async {
    final now = t0.add(const Duration(seconds: 3));
    await t.pumpWidget(_host(ReevWorkingIndicator(since: t0, clock: () => now)));
    expect(
      () => expectNoAmbientClockReads(
        t,
        allow: const [AmbientClockAllowance('ReevWorkingIndicator', '  ')],
      ),
      throwsA(predicate((e) => e.toString().contains('no reason'))),
    );
  });
}
