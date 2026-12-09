// Screen-reader traversal order (TalkBack/VoiceOver swipe order), LTR and RTL.
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/shipped_rows.dart';

Widget _app(SessionPaneState st, {required bool rtl, double scale = 1}) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiLight(),
      locale: rtl ? const Locale('ar') : const Locale('en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      builder: (ctx, child) => MediaQuery(
        data: MediaQuery.of(ctx).copyWith(textScaler: TextScaler.linear(scale)),
        child: Directionality(textDirection: rtl ? TextDirection.rtl : TextDirection.ltr, child: child!),
      ),
      home: SessionPane(rowBuilder: shippedRowBuilder(), controller: FixtureController(st)),
    );

String _text(SemanticsNode n) => '${n.label} ${n.value} ${n.tooltip}'.trim();

Rect _global(SemanticsNode n) {
  var r = n.rect;
  SemanticsNode? cur = n;
  while (cur != null) {
    if (cur.transform != null) r = MatrixUtils.transformRect(cur.transform!, r);
    cur = cur.parent;
  }
  return r;
}

int _indexOf(List<SemanticsNode> order, String needle) =>
    order.indexWhere((n) => _text(n).contains(needle));

void main() {
  for (final rtl in [false, true]) {
    testWidgets('chronological + dock-last order ${rtl ? 'rtl' : 'ltr'}', (t) async {
      final h = t.ensureSemantics();
      t.view.physicalSize = const Size(412, 915);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      final st = rtl ? arabicFixture() : englishFixture();
      await t.pumpWidget(_app(st, rtl: rtl));
      await t.pump(const Duration(milliseconds: 300));
      final order = t.semantics.simulatedAccessibilityTraversal().toList();
      final user = rtl
          ? st.rows.whereType<UserInputRow>().first.text
          : 'Why does login fail on Android?';
      final assistant = st.rows.whereType<AssistantTextRow>().first.markdown;
      final iu = _indexOf(order, user), ia = _indexOf(order, assistant);
      expect(iu, greaterThanOrEqualTo(0), reason: 'user message must be reachable');
      expect(ia, greaterThan(iu), reason: 'answer must come after the question (oldest first)');
      final title = _indexOf(order, st.title);
      if (title >= 0) expect(title, lessThan(iu), reason: 'session title/header before messages');
      // composer is the last interactive group: nothing from timeline rows after the send/input nodes
      final inputIdx = order.lastIndexWhere((n) => n.hasFlag(SemanticsFlag.isTextField));
      if (inputIdx >= 0) expect(inputIdx, greaterThan(ia), reason: 'composer after timeline');
      h.dispose();
    });

    testWidgets('same-row siblings follow reading direction ${rtl ? 'rtl' : 'ltr'}', (t) async {
      final h = t.ensureSemantics();
      t.view.physicalSize = const Size(412, 915);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      await t.pumpWidget(_app(rtl ? arabicFixture() : englishFixture(), rtl: rtl));
      await t.pump(const Duration(milliseconds: 300));
      final order = t.semantics.simulatedAccessibilityTraversal().toList();
      for (var i = 0; i + 1 < order.length; i++) {
        final a = _global(order[i]), b = _global(order[i + 1]);
        final sameRow = (a.center.dy - b.center.dy).abs() < 4 && a.width < 300 && b.width < 300;
        if (!sameRow || (a.center.dx - b.center.dx).abs() < 2) continue;
        final firstIsStart = rtl ? a.center.dx > b.center.dx : a.center.dx < b.center.dx;
        expect(firstIsStart, isTrue,
            reason: 'nodes "${_text(order[i])}" -> "${_text(order[i + 1])}" visit against ${rtl ? 'RTL' : 'LTR'} reading order');
      }
      h.dispose();
    });
  }

  testWidgets('at least one header node on the session screen', (t) async {
    final h = t.ensureSemantics();
    await t.pumpWidget(_app(englishFixture(), rtl: false));
    await t.pump(const Duration(milliseconds: 300));
    final order = t.semantics.simulatedAccessibilityTraversal().toList();
    expect(order.any((n) => n.hasFlag(SemanticsFlag.isHeader)), isTrue);
    h.dispose();
  });
}
