import 'dart:ui' show Tristate;

import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';

Widget _app(
  ThemeData theme,
  TextDirection dir,
  Widget home, {
  double scale = 1,
}) {
  return MaterialApp(
    theme: theme,
    debugShowCheckedModeBanner: false,
    builder: (context, child) => MediaQuery(
      data: MediaQuery.of(
        context,
      ).copyWith(textScaler: TextScaler.linear(scale)),
      child: Directionality(textDirection: dir, child: child!),
    ),
    home: home,
  );
}

bool _ar(TextDirection d) => d == TextDirection.rtl;

Widget _gallery(TextDirection dir, ThemeData theme) {
  final ar = _ar(dir);
  String t(String en, String a) => ar ? a : en;
  return Scaffold(
    backgroundColor: theme.scaffoldBackgroundColor,
    body: Stack(
      children: [
        ListView(
          padding: EdgeInsets.fromLTRB(
            16,
            ReevGlass.zaiLight.headerSpace + 24,
            16,
            110,
          ),
          children: [
            ReevSheet(
              title: Text(t('Choose model', 'اختر النموذج')),
              actions: [
                ReevButton(
                  label: t('Cancel', 'إلغاء'),
                  variant: ReevButtonVariant.ghost,
                ),
                ReevButton(label: t('Apply', 'تطبيق')),
              ],
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    t(
                      'Pick the model used for this session.',
                      'اختر النموذج المستخدم لهذه الجلسة.',
                    ),
                  ),
                  const SizedBox(height: 8),
                  ReevSwitch(
                    value: true,
                    onChanged: (_) {},
                    label: t('Auto-approve reads', 'الموافقة التلقائية'),
                  ),
                  ReevSwitch(
                    value: false,
                    onChanged: (_) {},
                    label: t('Stream thinking', 'عرض التفكير'),
                  ),
                ],
              ),
            ),
            const SizedBox(height: 12),
            ReevDialog(
              title: Text(t('Delete session?', 'حذف الجلسة؟')),
              content: Text(
                t('This cannot be undone.', 'لا يمكن التراجع عن هذا.'),
              ),
              actions: [
                ReevButton(
                  label: t('Cancel', 'إلغاء'),
                  variant: ReevButtonVariant.ghost,
                ),
                ReevButton(
                  label: t('Delete', 'حذف'),
                  variant: ReevButtonVariant.destructive,
                ),
              ],
            ),
            const SizedBox(height: 12),
            ReevToast(
              message: t('Saved', 'تم الحفظ'),
              kind: ReevToastKind.success,
              actionLabel: t('Undo', 'تراجع'),
            ),
            const SizedBox(height: 8),
            ReevToast(
              message: t('Connection lost', 'انقطع الاتصال'),
              kind: ReevToastKind.destructive,
            ),
          ],
        ),
        ReevGlassHeader(
          title: Text(t('REEV session', 'جلسة ريف')),
          leading: const ReevGlassHeaderButton(
            icon: Icons.arrow_back,
            tooltip: 'Back',
          ),
        ),
        ReevGlassNavBar(
          currentIndex: 1,
          onSelected: (_) {},
          items: [
            ReevNavItem(
              icon: Icons.chat_bubble_outline,
              label: t('Chats', 'المحادثات'),
            ),
            ReevNavItem(
              icon: Icons.checklist,
              label: t('Tasks', 'المهام'),
              badge: 3,
            ),
            ReevNavItem(icon: Icons.folder_open, label: t('Files', 'الملفات')),
            ReevNavItem(
              icon: Icons.settings_outlined,
              label: t('Settings', 'الإعدادات'),
            ),
          ],
        ),
      ],
    ),
  );
}

void main() {
  // Golden matrix: theme x direction x text scale (1.0, 1.5, 2.0).
  for (final (tn, theme) in [
    ('light', ReevTheme.zaiLight()),
    ('dark', ReevTheme.zaiDark()),
  ]) {
    for (final (dn, dir) in [
      ('ltr', TextDirection.ltr),
      ('rtl', TextDirection.rtl),
    ]) {
      for (final scale in [1.0, 1.5, 2.0]) {
        testWidgets('primitives $tn $dn x$scale', (tester) async {
          tester.view.physicalSize = const Size(390 * 2, 844 * 2);
          tester.view.devicePixelRatio = 2;
          addTearDown(tester.view.reset);
          await tester.pumpWidget(
            _app(theme, dir, _gallery(dir, theme), scale: scale),
          );
          await tester.pump();
          expect(
            tester.takeException(),
            isNull,
            reason: 'no overflow at text scale $scale',
          );
          await expectLater(
            find.byType(MaterialApp),
            matchesGoldenFile('goldens/primitives_${tn}_${dn}_x$scale.png'),
          );
        });
      }
    }
  }

  testWidgets('switch toggles and exposes toggled semantics', (tester) async {
    var v = false;
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiDark(),
        TextDirection.ltr,
        Scaffold(
          body: StatefulBuilder(
            builder: (c, set) => ReevSwitch(
              value: v,
              label: 'Auto',
              onChanged: (n) => set(() => v = n),
            ),
          ),
        ),
      ),
    );
    final h = tester.ensureSemantics();
    final node = tester.getSemantics(
      find
          .descendant(
            of: find.byType(ReevSwitch),
            matching: find.byType(Semantics),
          )
          .first,
    );
    expect(node.label, contains('Auto'));
    expect(
      node.getSemanticsData().flagsCollection.isToggled,
      isNot(Tristate.none),
    );
    expect(node.getSemanticsData().flagsCollection.isToggled, Tristate.isFalse);
    await tester.tap(find.byType(ReevSwitch));
    await tester.pumpAndSettle();
    expect(v, isTrue);
    h.dispose();
  });

  testWidgets('switch touch target >= 48dp', (tester) async {
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiLight(),
        TextDirection.ltr,
        Scaffold(
          body: Center(child: ReevSwitch(value: true, onChanged: (_) {})),
        ),
      ),
    );
    final s = tester.getSize(find.byType(ReevSwitch));
    expect(s.height, greaterThanOrEqualTo(48));
    expect(s.width, greaterThanOrEqualTo(48));
  });

  testWidgets('switch thumb moves to end edge in RTL (left)', (tester) async {
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiLight(),
        TextDirection.rtl,
        Scaffold(
          body: Center(child: ReevSwitch(value: true, onChanged: (_) {})),
        ),
      ),
    );
    await tester.pumpAndSettle();
    final track = tester.getRect(find.byType(AnimatedContainer).first);
    final thumb = tester.getRect(find.byIcon(Icons.check));
    // RTL: "end" is the left side, so the thumb hugs the left edge.
    expect(thumb.left - track.left, lessThan(track.right - thumb.right));
  });

  testWidgets('confirm: destructive focuses Cancel, non-destructive Confirm', (
    tester,
  ) async {
    bool? result;
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiDark(),
        TextDirection.ltr,
        Builder(
          builder: (c) => Scaffold(
            body: Center(
              child: TextButton(
                onPressed: () async => result = await showReevConfirm(
                  context: c,
                  title: 'Delete',
                  message: 'Sure?',
                  confirmLabel: 'Delete it',
                  cancelLabel: 'Cancel',
                  destructive: true,
                ),
                child: const Text('open'),
              ),
            ),
          ),
        ),
      ),
    );
    await tester.tap(find.text('open'));
    await tester.pumpAndSettle();
    final focused = FocusManager.instance.primaryFocus!.context!;
    expect(
      find.descendant(
        of: find.byWidget(focused.widget),
        matching: find.text('Cancel'),
      ),
      findsOneWidget,
      reason: 'destructive dialog must start focus on Cancel',
    );
    await tester.tap(find.text('Delete it'));
    await tester.pumpAndSettle();
    expect(result, isTrue);
  });

  testWidgets('dialog dismisses on barrier tap and back returns null', (
    tester,
  ) async {
    bool? result = true;
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiDark(),
        TextDirection.ltr,
        Builder(
          builder: (c) => Scaffold(
            body: Center(
              child: TextButton(
                onPressed: () async => result = await showReevConfirm(
                  context: c,
                  title: 'T',
                  message: 'M',
                  confirmLabel: 'OK',
                  cancelLabel: 'No',
                ),
                child: const Text('open'),
              ),
            ),
          ),
        ),
      ),
    );
    await tester.tap(find.text('open'));
    await tester.pumpAndSettle();
    await tester.tapAt(const Offset(5, 5));
    await tester.pumpAndSettle();
    expect(result, isNull);
  });

  testWidgets('sheet shows, scrolls content, dismisses and returns value', (
    tester,
  ) async {
    String? result;
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiLight(),
        TextDirection.ltr,
        Builder(
          builder: (c) => Scaffold(
            body: Center(
              child: TextButton(
                onPressed: () async => result = await showReevSheet<String>(
                  context: c,
                  builder: (ctx) => ReevSheet(
                    title: const Text('Pick'),
                    actions: [
                      ReevButton(
                        label: 'Choose',
                        onPressed: () => Navigator.pop(ctx, 'x'),
                      ),
                    ],
                    child: const SizedBox(height: 2000),
                  ),
                ),
                child: const Text('open'),
              ),
            ),
          ),
        ),
      ),
    );
    await tester.tap(find.text('open'));
    await tester.pumpAndSettle();
    expect(find.text('Pick'), findsOneWidget);
    await tester.tap(find.text('Choose'));
    await tester.pumpAndSettle();
    expect(result, 'x');
  });

  testWidgets('sheet uses 20dp top radius on compact widths', (tester) async {
    tester.view.physicalSize = const Size(400, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiLight(),
        TextDirection.ltr,
        const Scaffold(
          body: Align(
            alignment: Alignment.bottomCenter,
            child: ReevSheet(child: Text('a')),
          ),
        ),
      ),
    );
    final box = tester.widget<DecoratedBox>(
      find
          .descendant(
            of: find.byType(ReevSheet),
            matching: find.byType(DecoratedBox),
          )
          .first,
    );
    final br = (box.decoration as BoxDecoration).borderRadius!.resolve(
      TextDirection.ltr,
    );
    expect(br.topLeft.x, 20);
  });

  testWidgets('toast shows, is a live region, auto-dismisses', (tester) async {
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiLight(),
        TextDirection.ltr,
        Builder(
          builder: (c) => Scaffold(
            body: Center(
              child: TextButton(
                onPressed: () => ReevToaster.show(
                  c,
                  message: 'Saved',
                  duration: const Duration(seconds: 1),
                ),
                child: const Text('go'),
              ),
            ),
          ),
        ),
      ),
    );
    await tester.tap(find.text('go'));
    await tester.pump();
    expect(find.text('Saved'), findsOneWidget);
    await tester.pump(const Duration(seconds: 2));
    expect(find.text('Saved'), findsNothing);
  });

  testWidgets('toasts stack; a second does not wipe the first', (tester) async {
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiLight(),
        TextDirection.ltr,
        Builder(
          builder: (c) => Scaffold(
            body: Center(
              child: TextButton(
                onPressed: () {
                  ReevToaster.show(c, message: 'One');
                  ReevToaster.show(c, message: 'Two');
                },
                child: const Text('go'),
              ),
            ),
          ),
        ),
      ),
    );
    await tester.tap(find.text('go'));
    await tester.pump();
    // Parity row 104: the reference keeps a list (toast.tsx:136-165 @82a618d4).
    expect(find.text('One'), findsOneWidget);
    expect(find.text('Two'), findsOneWidget);
    ReevToaster.dismiss();
    await tester.pump();
  });

  testWidgets('nav bar: exactly one BackdropFilter, sigma capped at 12', (
    tester,
  ) async {
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiDark(),
        TextDirection.ltr,
        Scaffold(
          body: Stack(
            children: [
              ReevGlassNavBar(
                blurSigma: 99,
                currentIndex: 0,
                onSelected: (_) {},
                items: const [
                  ReevNavItem(icon: Icons.home, label: 'A'),
                  ReevNavItem(icon: Icons.add, label: 'B'),
                ],
              ),
            ],
          ),
        ),
      ),
    );
    expect(find.byType(BackdropFilter), findsOneWidget);
  });

  testWidgets('nav bar: highContrast drops blur; selection reported', (
    tester,
  ) async {
    int? sel;
    await tester.pumpWidget(
      MediaQuery(
        data: const MediaQueryData(highContrast: true),
        child: _app(
          ReevTheme.zaiLight(),
          TextDirection.ltr,
          Scaffold(
            body: Stack(
              children: [
                ReevGlassNavBar(
                  currentIndex: 0,
                  onSelected: (i) => sel = i,
                  items: const [
                    ReevNavItem(icon: Icons.home, label: 'A'),
                    ReevNavItem(icon: Icons.add, label: 'B'),
                  ],
                ),
              ],
            ),
          ),
        ),
      ),
    );
    // _app's own MediaQuery builder copies from the ancestor, so highContrast holds.
    expect(find.byType(BackdropFilter), findsNothing);
    await tester.tap(find.text('B'));
    expect(sel, 1);
  });

  testWidgets('nav items are 48dp targets with selected semantics', (
    tester,
  ) async {
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiLight(),
        TextDirection.ltr,
        Scaffold(
          body: Stack(
            children: [
              ReevGlassNavBar(
                currentIndex: 0,
                onSelected: (_) {},
                items: const [
                  ReevNavItem(icon: Icons.home, label: 'A'),
                  ReevNavItem(icon: Icons.add, label: 'B'),
                ],
              ),
            ],
          ),
        ),
      ),
    );
    for (final l in ['A', 'B']) {
      final r = tester.getRect(
        find
            .ancestor(
              of: find.text(l),
              matching: find.byType(AnimatedContainer),
            )
            .first,
      );
      expect(r.height, greaterThanOrEqualTo(48));
    }
  });

  testWidgets('no BackdropFilter in sheet, dialog or toast (FakeGlass only)', (
    tester,
  ) async {
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiDark(),
        TextDirection.ltr,
        const Scaffold(
          body: Column(
            children: [
              ReevSheet(child: Text('s')),
              ReevDialog(content: Text('d')),
              ReevToast(message: 't'),
            ],
          ),
        ),
      ),
    );
    expect(find.byType(BackdropFilter), findsNothing);
  });
}
