// TalkBack/VoiceOver order for the composer, LTR + RTL. UNRUN.
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/shipped_rows.dart';

Widget _app(bool rtl) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiLight(),
      locale: rtl ? const Locale('ar') : const Locale('en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      builder: (ctx, child) => Directionality(textDirection: rtl ? TextDirection.rtl : TextDirection.ltr, child: child!),
      home: SessionPane(rowBuilder: shippedRowBuilder(), controller: FixtureController(const SessionPaneState(title: 't', modelLabel: 'm'))),
    );

String _txt(SemanticsNode n) => '${n.label} ${n.tooltip} ${n.value}'.trim();

void main() {
  for (final rtl in [false, true]) {
    final tag = rtl ? 'rtl' : 'ltr';
    final attach = rtl ? 'إضافة ملف' : 'Add file';
    final mode = rtl ? 'وضع الوصول' : 'Approval mode';
    final send = rtl ? 'إرسال' : 'Send';

    testWidgets('composer order: text field, then attach, mode, send ($tag)', (t) async {
      final h = t.ensureSemantics();
      t.view.physicalSize = const Size(412, 915);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      await t.pumpWidget(_app(rtl));
      await t.pump(const Duration(milliseconds: 300));
      final order = t.semantics.simulatedAccessibilityTraversal().toList();
      int idx(String s) => order.indexWhere((n) => _txt(n).contains(s));
      final field = order.indexWhere((n) => n.hasFlag(SemanticsFlag.isTextField));
      expect(field, greaterThanOrEqualTo(0));
      for (final l in [attach, mode, send]) {
        expect(idx(l), greaterThanOrEqualTo(0), reason: '$l unreachable');
      }
      expect(idx(attach), greaterThan(field));
      expect(idx(mode), greaterThan(idx(attach)));
      expect(idx(send), greaterThan(idx(mode)));
      // composer is last: nothing interactive follows send
      expect(order.skip(idx(send) + 1).where((n) => n.getSemanticsData().hasAction(SemanticsAction.tap)), isEmpty);
      h.dispose();
    });

    testWidgets('send is a button; disabled with empty text ($tag)', (t) async {
      final h = t.ensureSemantics();
      t.view.physicalSize = const Size(412, 915);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      await t.pumpWidget(_app(rtl));
      await t.pump(const Duration(milliseconds: 300));
      final d = t.getSemantics(find.bySemanticsLabel(send)).getSemanticsData();
      expect(d.hasFlag(SemanticsFlag.isButton), isTrue);
      expect(d.hasFlag(SemanticsFlag.hasEnabledState), isTrue);
      expect(d.hasFlag(SemanticsFlag.isEnabled), isFalse);
      await t.enterText(find.byType(TextField), 'hi');
      await t.pump();
      final e = t.getSemantics(find.bySemanticsLabel(send)).getSemanticsData();
      expect(e.hasFlag(SemanticsFlag.isEnabled), isTrue);
      expect(e.hasAction(SemanticsAction.tap), isTrue);
      h.dispose();
    });
  }
}
