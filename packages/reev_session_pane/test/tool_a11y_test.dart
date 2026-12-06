// TalkBack/VoiceOver on tool calls and worked groups: one stop per tool call
// with a name and state, chronological order, expand state announced.
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

Widget _app(bool rtl, List<ConversationRow> rows) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiLight(),
      locale: Locale(rtl ? 'ar' : 'en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(body: TimelineView(rows: rows)),
    );

String _txt(SemanticsNode n) => '${n.label} ${n.value} ${n.tooltip}'.trim();

void main() {
  for (final rtl in [false, true]) {
    final tag = rtl ? 'rtl' : 'ltr';
    final done = rtl ? 'مكتملة' : 'done';
    final running = rtl ? 'قيد التشغيل' : 'running';
    testWidgets('tool calls: one stop each, name + state, chronological ($tag)', (t) async {
      final h = t.ensureSemantics();
      t.view.physicalSize = const Size(412 * 2.75, 915 * 2.75);
      t.view.devicePixelRatio = 2.75;
      addTearDown(t.view.reset);
      await t.pumpWidget(_app(rtl, const [
        UserInputRow('u', text: 'QUESTION'),
        ToolCallRow('t1', toolName: 'Read lib/a.dart'),
        ToolCallRow('t2', toolName: 'Terminal', running: true),
        AssistantTextRow('a', markdown: 'ANSWER'),
      ]));
      await t.pump(const Duration(milliseconds: 300));
      final order = t.semantics.simulatedAccessibilityTraversal().toList();
      int idx(String s) => order.indexWhere((n) => _txt(n).contains(s));
      final iq = idx('QUESTION'), i1 = idx('Read lib/a.dart'), i2 = idx('Terminal'), ia = idx('ANSWER');
      expect([iq, i1, i2, ia].every((i) => i >= 0), isTrue, reason: 'all reachable: $iq $i1 $i2 $ia');
      expect(i1, greaterThan(iq));
      expect(i2, greaterThan(i1));
      expect(ia, greaterThan(i2));
      expect(_txt(order[i1]), contains(done));
      expect(_txt(order[i2]), contains(running));
      expect(order.where((n) => _txt(n).contains('Read lib/a.dart')).length, 1, reason: 'no duplicate stops');
      h.dispose();
    });

    testWidgets('worked-for group announces expanded state and reveals tools ($tag)', (t) async {
      final h = t.ensureSemantics();
      t.view.physicalSize = const Size(412 * 2.75, 915 * 2.75);
      t.view.devicePixelRatio = 2.75;
      addTearDown(t.view.reset);
      await t.pumpWidget(_app(rtl, const [
        WorkedForRow('w', seconds: 12, items: [ToolCallRow('t1', toolName: 'Grep auth')]),
        AssistantTextRow('a', markdown: 'ANSWER'),
      ]));
      await t.pump(const Duration(milliseconds: 300));
      SemanticsNode header() => t.semantics.simulatedAccessibilityTraversal().firstWhere((n) => n.getSemanticsData().hasAction(SemanticsAction.tap) && n.hasFlag(SemanticsFlag.isButton));
      expect(header().hasFlag(SemanticsFlag.hasExpandedState), isTrue);
      expect(header().hasFlag(SemanticsFlag.isExpanded), isFalse);
      expect(find.text('Grep auth'), findsNothing);
      await t.tap(find.byKey(const Key('worked-for')));
      // The revealed body fades in over 300ms, and a RenderOpacity at 0 keeps
      // its subtree out of the semantics tree. A single 300ms pump can still
      // land on the frame where the body is at opacity 0, where the traversal
      // correctly reports nothing, so settle the reveal before reading it.
      await t.pumpAndSettle();
      expect(header().hasFlag(SemanticsFlag.isExpanded), isTrue);
      final order = t.semantics.simulatedAccessibilityTraversal().toList();
      final ih = order.indexOf(header());
      final it = order.indexWhere((n) => _txt(n).contains('Grep auth'));
      expect(it, greaterThan(ih), reason: 'revealed tool follows its header');
      h.dispose();
    });
  }
}
