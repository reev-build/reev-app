// Selection and copy over the timeline, LTR and RTL apps, mixed-direction text.
import 'package:flutter/services.dart';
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

void main() {
  const rows = <ConversationRow>[
    UserInputRow('u1', text: 'لماذا يفشل تسجيل الدخول؟ see AuthService.login()'),
    AssistantTextRow('a1', markdown: 'السبب هو refresh token قديم في الملف lib/auth.dart وليس الشبكة.'),
    ToolCallRow('t1', toolName: 'Read lib/auth.dart'),
    AssistantTextRow('a2', markdown: 'Fixed. تم الإصلاح بنجاح.', timeLabel: '10:30'),
  ];

  for (final rtl in [false, true]) {
    testWidgets('select all copies every visible message in reading order (${rtl ? 'rtl' : 'ltr'})', (t) async {
      t.view.physicalSize = const Size(412 * 2.75, 915 * 2.75);
      t.view.devicePixelRatio = 2.75;
      addTearDown(t.view.reset);
      String? copied;
      t.binding.defaultBinaryMessenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
        if (call.method == 'Clipboard.setData') copied = (call.arguments as Map)['text'] as String?;
        return null;
      });
      addTearDown(() => t.binding.defaultBinaryMessenger.setMockMethodCallHandler(SystemChannels.platform, null));
      await t.pumpWidget(_app(rtl, rows));
      await t.pump(const Duration(milliseconds: 300));
      final region = t.state<SelectableRegionState>(find.byType(SelectableRegion));
      region.selectAll();
      await t.pump();
      region.copySelection(SelectionChangedCause.toolbar);
      await t.pump();
      expect(copied, isNotNull, reason: 'selection produced text');
      final c = copied!;
      final iu = c.indexOf('لماذا يفشل');
      final ia = c.indexOf('السبب هو');
      final ib = c.indexOf('Fixed.');
      expect(iu, greaterThanOrEqualTo(0));
      expect(ia, greaterThan(iu), reason: 'oldest first');
      expect(ib, greaterThan(ia));
      expect(c.contains('AuthService.login()'), isTrue, reason: 'Latin run inside Arabic kept whole');
      expect(c.contains('refresh token'), isTrue);
      expect(c.contains('lib/auth.dart'), isTrue);
      expect(c.contains('تم الإصلاح بنجاح'), isTrue);
      expect(c.contains('10:30'), isFalse, reason: 'action row (time, copy, fork) is not selectable');
      expect(c.contains('Copy') || c.contains('نسخ'), isFalse);
    });
  }

  testWidgets('copy button on an answer copies the raw markdown, not the rendered text', (t) async {
    String? copied;
    t.binding.defaultBinaryMessenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
      if (call.method == 'Clipboard.setData') copied = (call.arguments as Map)['text'] as String?;
      return null;
    });
    addTearDown(() => t.binding.defaultBinaryMessenger.setMockMethodCallHandler(SystemChannels.platform, null));
    t.view.physicalSize = const Size(412 * 2.75, 915 * 2.75);
    t.view.devicePixelRatio = 2.75;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(true, const [
      AssistantTextRow('a', markdown: 'استخدم **bold** و `code` هنا', timeLabel: '10:30'),
    ]));
    await t.pump(const Duration(milliseconds: 300));
    await t.tap(find.byTooltip('نسخ'));
    await t.pump();
    expect(copied, 'استخدم **bold** و `code` هنا');
  });
}
