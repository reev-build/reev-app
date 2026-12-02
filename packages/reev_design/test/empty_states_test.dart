import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// First-run / empty-state pass: every pane in Arabic RTL at 390w, normal and
/// large (2.0) font scale. One scene per (pane, scale); the golden pins the
/// layout so legibility or overflow regressions in the empty states fail CI.

Widget _host(Widget child, {double textScale = 1.0}) {
  return MediaQuery(
    data: MediaQueryData(
      size: const Size(390, 844),
      disableAnimations: true,
      textScaler: TextScaler.linear(textScale),
    ),
    child: MaterialApp(
      theme: ReevTheme.zaiDark(),
      debugShowCheckedModeBanner: false,
      home: Directionality(
        textDirection: TextDirection.rtl,
        child: Scaffold(body: SafeArea(child: child)),
      ),
    ),
  );
}

/// The pane frame: header bar (menu, pane title, settings) over the content.
Widget _pane({required String title, required Widget content}) {
  return Builder(
    builder: (c) {
      final col = c.colors;
      return ColoredBox(
        color: col.background,
        child: Column(
          children: [
            Container(
              height: 56,
              color: col.header,
              padding: const EdgeInsetsDirectional.symmetric(
                horizontal: ReevSpacing.s2,
              ),
              child: Row(
                children: [
                  ReevGlassHeaderButton(
                    icon: Icons.menu,
                    tooltip: 'القائمة',
                    onPressed: () {},
                  ),
                  Expanded(
                    child: BidiText(
                      title,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: c.typography.lg.copyWith(
                        color: col.foreground,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ),
                  ReevGlassHeaderButton(
                    icon: Icons.settings_outlined,
                    tooltip: 'الإعدادات',
                    onPressed: () {},
                  ),
                ],
              ),
            ),
            Expanded(child: content),
          ],
        ),
      );
    },
  );
}

Widget _empty({
  required IconData icon,
  required String title,
  required String body,
  String? actionLabel,
}) {
  return ReevEmptyState(
    icon: icon,
    title: title,
    body: body,
    action: actionLabel == null
        ? null
        : ReevButton(label: actionLabel, onPressed: () {}),
  );
}

final _panes = <String, Widget Function()>{
  'sessions': () => _pane(
    title: 'المحادثات',
    content: _empty(
      icon: Icons.chat_bubble_outline,
      title: 'لا توجد محادثات بعد',
      body: 'ابدأ محادثة جديدة لتظهر هنا.',
      actionLabel: 'محادثة جديدة',
    ),
  ),
  'git': () => _pane(
    title: 'غيت',
    content: _empty(
      icon: Icons.commit,
      title: 'لا يوجد مستودع مفتوح',
      body: 'افتح مستودعاً لتتبع التغييرات من هنا.',
      actionLabel: 'فتح مستودع',
    ),
  ),
  'files': () => _pane(
    title: 'الملفات',
    content: _empty(
      icon: Icons.folder_outlined,
      title: 'لا يوجد مجلد مفتوح',
      body: 'افتح مجلد المشروع لتصفح ملفاته.',
      actionLabel: 'فتح مجلد',
    ),
  ),
  'terminal': () => _pane(
    title: 'الطرفية',
    content: _empty(
      icon: Icons.terminal,
      title: 'لا توجد طرفية مفتوحة',
      body: 'افتح طرفية لتشغيل الأوامر من هنا.',
      actionLabel: 'طرفية جديدة',
    ),
  ),
  'mcp': () => _pane(
    title: 'خوادم MCP',
    content: _empty(
      icon: Icons.extension_outlined,
      title: 'لا توجد خوادم متصلة',
      body: 'أضف خادم MCP لاستخدام أدواته من الجلسة.',
      actionLabel: 'إضافة خادم',
    ),
  ),
  // Search first-run: field ready, nothing typed, no results yet.
  'search': () => _pane(
    title: 'البحث',
    content: Column(
      children: [
        const Padding(
          padding: EdgeInsetsDirectional.all(ReevSpacing.s4),
          child: ReevTextField(
            hint: 'ابحث في الجلسات والملفات',
            cursorOpacityAnimates: false,
          ),
        ),
        Expanded(
          child: _empty(
            icon: Icons.search,
            title: 'ابدأ الكتابة للبحث',
            body: 'ستظهر النتائج هنا أثناء الكتابة.',
          ),
        ),
      ],
    ),
  ),
  // Settings has no natural first-run empty; the state worth pinning is the
  // settings-search no-results state.
  'settings': () => _pane(
    title: 'الإعدادات',
    content: Column(
      children: [
        Padding(
          padding: const EdgeInsetsDirectional.all(ReevSpacing.s4),
          child: ReevTextField(
            controller: TextEditingController(text: 'مزامنة'),
            hint: 'ابحث في الإعدادات',
            cursorOpacityAnimates: false,
          ),
        ),
        Expanded(
          child: _empty(
            icon: Icons.settings_outlined,
            title: 'لم يتم العثور على إعدادات',
            body: 'جرّب كلمة مختلفة.',
          ),
        ),
      ],
    ),
  ),
};

void main() {
  for (final scale in [1.0, 2.0]) {
    final suffix = scale == 1.0 ? '' : '_x2';
    for (final e in _panes.entries) {
      testWidgets('empty ${e.key} rtl ar $suffix', (t) async {
        t.view.physicalSize = const Size(390, 844);
        t.view.devicePixelRatio = 1;
        addTearDown(t.view.reset);
        await t.pumpWidget(_host(e.value(), textScale: scale));
        await t.pump(const Duration(milliseconds: 400));
        expect(t.takeException(), isNull);
        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/empty_${e.key}_rtl_ar$suffix.png'),
        );
      });
    }
  }
}
