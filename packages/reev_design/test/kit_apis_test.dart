import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Shell-facing APIs: suggestion leading slot, footer hints, option dividers
/// and the measured upward select-menu offset. Arabic RTL goldens at 390w.

Widget _host(
  Widget child, {
  TextDirection dir = TextDirection.rtl,
  double scale = 1,
}) {
  return MediaQuery(
    data: MediaQueryData(
      size: const Size(390, 844),
      disableAnimations: true,
      textScaler: TextScaler.linear(scale),
    ),
    child: MaterialApp(
      theme: ReevTheme.zaiDark(),
      debugShowCheckedModeBanner: false,
      home: Directionality(
        textDirection: dir,
        child: Scaffold(body: SafeArea(child: child)),
      ),
    ),
  );
}

void _view(WidgetTester t) {
  t.view.physicalSize = const Size(390, 844);
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
}

const _options = [
  ReevOption(
    value: 'plan',
    label: 'وضع التخطيط',
    subtitle: 'خطّط قبل التعديل.',
    icon: Icons.lightbulb_outline,
  ),
  ReevOption(
    value: 'ask',
    label: 'اسأل قبل التغييرات',
    subtitle: 'اسأل قبل تعديل الملفات.',
    icon: Icons.back_hand_outlined,
    dividerBefore: true,
  ),
  ReevOption(
    value: 'auto',
    label: 'وضع مستقل',
    subtitle: 'اسأل عند وجود خطر',
    icon: Icons.verified_user_outlined,
  ),
  ReevOption(
    value: 'full',
    label: 'وصول كامل',
    subtitle: 'تشغيل بتأكيدات أقل. نص طويل يلتف على سطر ثان عند الحاجة.',
    icon: Icons.shield_outlined,
  ),
];

Widget _menu() => Align(
  alignment: Alignment.bottomRight,
  child: Padding(
    padding: const EdgeInsets.only(bottom: 160),
    child: ReevSelectMenu<String>(
      semanticLabel: 'الوضع',
      icon: Icons.back_hand_outlined,
      selected: 'ask',
      onSelected: (_) {},
      options: _options,
    ),
  ),
);

void main() {
  for (final scale in [1.0, 2.0]) {
    testWidgets('select menu opens upward, bottom hugs button @$scale', (
      t,
    ) async {
      _view(t);
      await t.pumpWidget(_host(_menu(), scale: scale));
      final button = t.getRect(find.byType(ReevSelectMenu<String>));
      await t.tap(find.byType(ReevSelectMenu<String>));
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
      final menu = t.getRect(
        find
            .ancestor(
              of: find.byType(PopupMenuDivider),
              matching: find.byType(Material),
            )
            .first,
      );
      // Menu sits above the button (measured height), gap within 4dp.
      expect(menu.bottom, lessThanOrEqualTo(button.top + 4));
      expect(menu.bottom, greaterThan(button.top - 4));
      expect(find.byType(PopupMenuDivider), findsOneWidget);
      if (scale == 1.0) {
        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/kit_select_menu_rtl_ar.png'),
        );
      }
    });
  }

  testWidgets('divider on first row is ignored', (t) async {
    _view(t);
    await t.pumpWidget(
      _host(
        Align(
          alignment: Alignment.bottomCenter,
          child: ReevSelectMenu<String>(
            semanticLabel: 'm',
            selected: 'a',
            onSelected: (_) {},
            options: const [
              ReevOption(value: 'a', label: 'A', dividerBefore: true),
              ReevOption(value: 'b', label: 'B'),
            ],
          ),
        ),
      ),
    );
    await t.tap(find.byType(ReevSelectMenu<String>));
    await t.pumpAndSettle();
    expect(find.byType(PopupMenuDivider), findsNothing);
  });

  testWidgets('suggestion leading slot + footer hints, Arabic RTL', (t) async {
    _view(t);
    final c = ReevComposerController();
    addTearDown(c.dispose);
    Widget tsIcon(Color col) => Container(
      decoration: BoxDecoration(
        color: col,
        borderRadius: BorderRadius.circular(3),
      ),
    );
    await t.pumpWidget(
      _host(
        Column(
          children: [
            const Spacer(),
            Padding(
              padding: const EdgeInsets.all(12),
              child: ReevComposer(
                controller: c,
                hint: 'اسأل Reev أي شيء',
                sendLabel: 'إرسال',
                stopLabel: 'إيقاف',
                attachLabel: 'إضافة سياق',
                onSend: () {},
                footerHints: const [
                  ReevSuggestionHint(trigger: '@', label: 'إضافة سياق'),
                  ReevSuggestionHint(trigger: '/', label: 'اختر القدرات'),
                  ReevSuggestionHint(trigger: r'$', label: 'اختر المهارات'),
                ],
                footerNote: 'اكتب للبحث في الإضافات والملفات والمحادثات',
                suggestionsFor: (trigger, q) => [
                  ReevSuggestion(
                    chip: const ReevComposerChip(
                      kind: ReevChipKind.file,
                      label: 'build-remote.ts',
                    ),
                    subtitle: 'server',
                    group: 'الملفات',
                    leading: tsIcon(const Color(0xFF3178C6)),
                  ),
                  ReevSuggestion(
                    chip: const ReevComposerChip(
                      kind: ReevChipKind.file,
                      label: 'chunk.js',
                    ),
                    leading: tsIcon(const Color(0xFFF7DF1E)),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
    await t.pumpAndSettle();
    await t.enterText(find.byType(TextField), '@');
    await t.pump();
    expect(t.takeException(), isNull);
    expect(find.text('اختر القدرات'), findsOneWidget);
    expect(
      find.text('اكتب للبحث في الإضافات والملفات والمحادثات'),
      findsOneWidget,
    );
    // Leading replaces the kind icon.
    expect(find.byIcon(Icons.insert_drive_file_outlined), findsNothing);
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/kit_suggestions_footer_rtl_ar.png'),
    );
  });

  for (final h in [844.0, 500.0]) {
    testWidgets('suggestion list cap is min(380, 45% of height) @${h}h', (
      t,
    ) async {
      t.view.physicalSize = Size(390, h);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      final c = ReevComposerController();
      addTearDown(c.dispose);
      await t.pumpWidget(
        MediaQuery(
          data: MediaQueryData(size: Size(390, h), disableAnimations: true),
          child: MaterialApp(
            theme: ReevTheme.zaiDark(),
            home: Scaffold(
              body: Column(
                children: [
                  const Spacer(),
                  ReevComposer(
                    controller: c,
                    hint: 'h',
                    sendLabel: 's',
                    stopLabel: 'x',
                    attachLabel: 'a',
                    onSend: () {},
                    suggestionsFor: (tr, q) => [
                      for (var i = 0; i < 30; i++)
                        ReevSuggestion(
                          chip: ReevComposerChip(
                            kind: ReevChipKind.file,
                            label: 'f$i',
                          ),
                        ),
                    ],
                  ),
                ],
              ),
            ),
          ),
        ),
      );
      await t.enterText(find.byType(TextField), '@');
      await t.pump();
      final list = t.getSize(find.byType(ListView));
      final cap = h * 0.45 < 380 ? h * 0.45 : 380.0;
      expect(list.height, closeTo(cap, 0.5));
    });
  }
}
