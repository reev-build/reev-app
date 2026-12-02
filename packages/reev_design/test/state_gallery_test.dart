import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// The eight screens of the emulator fail list.
class _Screen {
  const _Screen(
    this.id,
    this.icon,
    this.en,
    this.ar,
    this.emptyEn,
    this.emptyAr,
  );
  final String id;
  final IconData icon;
  final String en;
  final String ar;
  final String emptyEn;
  final String emptyAr;
}

const _screens = [
  _Screen(
    'session',
    Icons.chat_bubble_outline,
    'Session',
    'الجلسة',
    'No messages yet',
    'لا توجد رسائل بعد',
  ),
  _Screen(
    'files',
    Icons.folder_outlined,
    'Files',
    'الملفات',
    'This folder is empty',
    'هذا المجلد فارغ',
  ),
  _Screen(
    'git',
    Icons.commit,
    'Git',
    'غيت',
    'No changes to commit',
    'لا توجد تغييرات للإيداع',
  ),
  _Screen(
    'diff',
    Icons.difference_outlined,
    'Diff',
    'الفروقات',
    'Nothing to compare',
    'لا شيء للمقارنة',
  ),
  _Screen(
    'settings',
    Icons.settings_outlined,
    'Settings',
    'الإعدادات',
    'No settings found',
    'لم يتم العثور على إعدادات',
  ),
  _Screen(
    'sidebar',
    Icons.menu,
    'Tasks',
    'المهام',
    'No tasks yet',
    'لا توجد مهام بعد',
  ),
  _Screen(
    'onboarding',
    Icons.rocket_launch_outlined,
    'Setup',
    'الإعداد',
    'Nothing to set up',
    'لا شيء للإعداد',
  ),
  _Screen(
    'terminal',
    Icons.terminal,
    'Terminal',
    'الطرفية',
    'No terminal open',
    'لا توجد طرفية مفتوحة',
  ),
];

enum _St { empty, loading, error, offline, longArabic, x2 }

Widget _state(_Screen s, _St st, bool ar) {
  final name = ar ? s.ar : s.en;
  switch (st) {
    case _St.empty:
      return ReevEmptyState(
        icon: s.icon,
        title: ar ? s.emptyAr : s.emptyEn,
        body: ar ? 'ابدأ من الزر أدناه' : 'Start from the button below',
        action: ReevButton(label: ar ? 'ابدأ' : 'Start', onPressed: () {}),
      );
    case _St.loading:
      return ReevSkeletonRows(
        semanticLabel: ar ? 'جارٍ تحميل $name' : 'Loading $name',
      );
    case _St.error:
      return ReevErrorState(
        title: ar ? 'تعذر التحميل' : 'Could not load',
        body: ar
            ? 'حدث خطأ أثناء فتح $name.'
            : 'Something went wrong in $name.',
        details: 'ERR_${s.id.toUpperCase()}_500',
        retryLabel: ar ? 'إعادة المحاولة' : 'Retry',
        onRetry: () {},
      );
    case _St.offline:
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(
            padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
            child: ReevBanner(
              kind: ReevBannerKind.warning,
              title: ar ? 'لا يوجد اتصال' : 'You are offline',
              message: ar
                  ? 'التغييرات محفوظة محلياً وستتم المزامنة عند عودة الاتصال.'
                  : 'Changes are saved locally and will sync when you are back online.',
            ),
          ),
          Expanded(
            child: ReevEmptyState(
              icon: Icons.cloud_off,
              title: ar ? s.emptyAr : s.emptyEn,
            ),
          ),
        ],
      );
    case _St.longArabic:
      return ReevErrorState(
        title:
            'تعذر تحميل محتوى هذه الشاشة بسبب انقطاع الاتصال بالخادم أثناء المزامنة',
        body:
            'يرجى التحقق من الاتصال بالشبكة ثم المحاولة مرة أخرى؛ إذا استمرت المشكلة فافتح ملف السجل config.json وأرسله إلى الدعم.',
        details: 'ERR_${s.id.toUpperCase()}_TIMEOUT',
        retryLabel: 'إعادة المحاولة الآن',
        onRetry: () {},
      );
    case _St.x2:
      return ReevErrorState(
        title: ar ? 'تعذر التحميل' : 'Could not load',
        body: ar
            ? 'حدث خطأ أثناء فتح $name.'
            : 'Something went wrong while opening $name.',
        retryLabel: ar ? 'إعادة المحاولة' : 'Retry',
        onRetry: () {},
      );
  }
}

Widget _frame(_Screen s, _St st, bool ar, TextDirection dir) {
  final title = st == _St.longArabic
      ? 'الملفات والمجلدات المشتركة في المشروع'
      : (ar ? s.ar : s.en);
  return MediaQuery(
    data: MediaQueryData(
      size: const Size(390, 340),
      textScaler: TextScaler.linear(st == _St.x2 ? 2.0 : 1.0),
    ),
    child: Directionality(
      textDirection: dir,
      child: Builder(
        builder: (c) {
          final col = c.colors;
          return ColoredBox(
            color: col.background,
            child: Column(
              children: [
                SizedBox(
                  height: 56,
                  child: Container(
                    color: col.header,
                    padding: const EdgeInsetsDirectional.symmetric(
                      horizontal: ReevSpacing.s2,
                    ),
                    child: Row(
                      children: [
                        ReevGlassHeaderButton(
                          icon: Icons.menu,
                          tooltip: ar ? 'القائمة' : 'Menu',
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
                          tooltip: ar ? 'الإعدادات' : 'Settings',
                          onPressed: () {},
                        ),
                      ],
                    ),
                  ),
                ),
                Expanded(child: _state(s, st, ar || st == _St.longArabic)),
              ],
            ),
          );
        },
      ),
    ),
  );
}

/// Every node that can be tapped must carry a label (emulator: 2-4
/// unlabelled interactive nodes per screen).
List<String> _unlabelled(SemanticsNode root) {
  final bad = <String>[];
  void walk(SemanticsNode n) {
    final d = n.getSemanticsData();
    final tappable =
        d.hasAction(SemanticsAction.tap) ||
        d.hasAction(SemanticsAction.longPress);
    if (tappable && d.label.trim().isEmpty && d.tooltip.trim().isEmpty) {
      bad.add('node ${n.id} ${n.rect} $d');
    }
    n.visitChildren((c) {
      walk(c);
      return true;
    });
  }

  walk(root);
  return bad;
}

void main() {
  for (final s in _screens) {
    for (final dir in TextDirection.values) {
      final ar = dir == TextDirection.rtl;
      testWidgets('state gallery ${s.id} ${dir.name}', (t) async {
        final handle = t.ensureSemantics();
        t.view.physicalSize = const Size(390 * 2, 340 * 2 * 6);
        t.view.devicePixelRatio = 2;
        addTearDown(t.view.reset);
        final states = [
          _St.empty,
          _St.loading,
          _St.error,
          _St.offline,
          if (ar) _St.longArabic else _St.x2,
          _St.x2,
        ];
        await t.pumpWidget(
          MaterialApp(
            theme: ReevTheme.zaiDark(),
            debugShowCheckedModeBanner: false,
            builder: (c, child) =>
                Directionality(textDirection: dir, child: child!),
            home: Scaffold(
              body: Column(
                children: [
                  for (final st in states)
                    SizedBox(
                      height: 340,
                      child: ClipRect(
                        child: Stack(
                          children: [
                            _frame(s, st, ar, dir),
                            PositionedDirectional(
                              bottom: 0,
                              end: 0,
                              child: Container(
                                color: const Color(0xCC000000),
                                padding: const EdgeInsets.symmetric(
                                  horizontal: 6,
                                ),
                                child: Text(
                                  st.name,
                                  textDirection: TextDirection.ltr,
                                  style: const TextStyle(
                                    color: Color(0xFFFFFFFF),
                                    fontSize: 10,
                                  ),
                                ),
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
                ],
              ),
            ),
          ),
        );
        await t.pump(const Duration(milliseconds: 400));
        expect(t.takeException(), isNull);
        final root = t.getSemantics(find.byType(Scaffold));
        expect(_unlabelled(root), isEmpty);
        // Every tappable header/retry/start target is at least 44 dp.
        for (final b in t.widgetList<ReevGlassHeaderButton>(
          find.byType(ReevGlassHeaderButton),
        )) {
          final sz = t.getSize(find.byWidget(b));
          expect(sz.width, greaterThanOrEqualTo(44));
          expect(sz.height, greaterThanOrEqualTo(44));
        }
        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/states_${s.id}_${dir.name}.png'),
        );
        handle.dispose();
      });
    }
  }
}
