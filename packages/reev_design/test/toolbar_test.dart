import 'package:flutter_test/flutter_test.dart';

import 'sweep.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

Widget _app(
  ThemeData theme,
  TextDirection dir,
  Widget home, {
  double scale = 1,
  bool reduce = true,
}) {
  return MaterialApp(
    theme: theme,
    debugShowCheckedModeBanner: false,
    builder: (context, child) => MediaQuery(
      data: MediaQuery.of(context).copyWith(
        textScaler: TextScaler.linear(scale),
        disableAnimations: reduce,
      ),
      child: Directionality(textDirection: dir, child: child!),
    ),
    home: home,
  );
}

Widget _screen(TextDirection dir, ReevComposerController c) {
  final ar = dir == TextDirection.rtl;
  String t(String en, String a) => ar ? a : en;
  return Scaffold(
    body: Align(
      alignment: Alignment.bottomCenter,
      child: Padding(
        padding: const EdgeInsets.all(12),
        child: ReevComposer(
          controller: c,
          hint: t('Message REEV', 'راسل ريف'),
          sendLabel: t('Send', 'إرسال'),
          stopLabel: t('Stop', 'إيقاف'),
          attachLabel: t('Attach', 'إرفاق'),
          onSend: () {},
          attachments: ReevAttachmentStrip(
            removeLabel: t('Remove', 'إزالة'),
            failedLabel: t('failed', 'فشل'),
            onRemove: (_) {},
            attachments: const [
              ReevAttachment(
                id: '1',
                name: 'screen.png',
                isImage: true,
                uploading: true,
              ),
              ReevAttachment(id: '2', name: 'notes.md'),
              ReevAttachment(id: '3', name: 'big.zip', failed: true),
            ],
          ),
          toolbar: [
            ReevSelectMenu<int>(
              semanticLabel: t('Model', 'النموذج'),
              selected: 1,
              onSelected: (_) {},
              options: [
                ReevOption(value: 0, label: 'GLM-4.6'),
                ReevOption(value: 1, label: t('Sonnet', 'سونيت')),
              ],
            ),
            ReevThoughtSlider(
              semanticLabel: t('Thinking', 'التفكير'),
              levels: ar
                  ? ['إيقاف', 'منخفض', 'متوسط', 'عالٍ']
                  : ['Off', 'Low', 'Medium', 'High'],
              index: 2,
              onChanged: (_) {},
            ),
          ],
        ),
      ),
    ),
  );
}

void main() {
  for (final (tn, theme) in [
    ('light', ReevTheme.zaiLight()),
    ('dark', ReevTheme.zaiDark()),
  ]) {
    for (final (dn, dir) in [
      ('ltr', TextDirection.ltr),
      ('rtl', TextDirection.rtl),
    ]) {
      for (final scale in [1.0, 2.0]) {
        testWidgets('toolbar $tn $dn x$scale', (tester) async {
          tester.view.physicalSize = const Size(390 * 2, 500 * 2);
          tester.view.devicePixelRatio = 2;
          addTearDown(tester.view.reset);
          final c = ReevComposerController(
            text: dir == TextDirection.rtl ? 'مرحبا' : 'hello',
          );
          await tester.pumpWidget(
            _app(theme, dir, _screen(dir, c), scale: scale),
          );
          await tester.pump();
          expect(tester.takeException(), isNull);
          await expectLater(
            find.byType(MaterialApp),
            matchesGoldenFile('goldens/toolbar_${tn}_${dn}_x$scale.png'),
          );
          c.dispose();
        });
      }
    }
  }

  testWidgets('select menu: shows current, check on selected, selects', (
    tester,
  ) async {
    int? got;
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiDark(),
        TextDirection.ltr,
        Scaffold(
          body: Center(
            child: ReevSelectMenu<int>(
              semanticLabel: 'Model',
              selected: 1,
              onSelected: (v) => got = v,
              options: const [
                ReevOption(value: 0, label: 'Alpha', subtitle: 'fast'),
                ReevOption(value: 1, label: 'Beta'),
              ],
            ),
          ),
        ),
      ),
    );
    expect(find.text('Beta'), findsOneWidget);
    expect(
      tester.getSize(find.byType(ReevSelectMenu<int>)).height,
      greaterThanOrEqualTo(48),
    );
    await tester.tap(find.byType(ReevSelectMenu<int>));
    await tester.pumpAndSettle();
    expect(find.byIcon(Icons.check), findsOneWidget);
    await tester.tap(find.text('Alpha'));
    await tester.pumpAndSettle();
    expect(got, 0);
  });

  testWidgets('select menu semantics label includes current value', (
    tester,
  ) async {
    final h = tester.ensureSemantics();
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiDark(),
        TextDirection.ltr,
        Scaffold(
          body: Center(
            child: ReevSelectMenu<int>(
              semanticLabel: 'Model',
              selected: 0,
              onSelected: (_) {},
              options: const [ReevOption(value: 0, label: 'Alpha')],
            ),
          ),
        ),
      ),
    );
    expect(find.bySemanticsLabel('Model: Alpha'), findsOneWidget);
    h.dispose();
  });

  testWidgets('thought slider reports steps and shows level text', (
    tester,
  ) async {
    int idx = 0;
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiLight(),
        TextDirection.ltr,
        Scaffold(
          body: Center(
            child: StatefulBuilder(
              builder: (c, set) => ReevThoughtSlider(
                semanticLabel: 'Thinking',
                levels: const ['Off', 'Low', 'High'],
                index: idx,
                onChanged: (v) => set(() => idx = v),
              ),
            ),
          ),
        ),
      ),
    );
    expect(find.text('Off'), findsOneWidget);
    await tester.tapAt(
      tester.getTopRight(find.byType(Slider)) + const Offset(-20, 24),
    );
    await tester.pump();
    expect(idx, 2);
    expect(find.text('High'), findsOneWidget);
  });

  testWidgets('thought slider RTL: high end is on the left', (tester) async {
    int idx = 0;
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiLight(),
        TextDirection.rtl,
        Scaffold(
          body: Center(
            child: StatefulBuilder(
              builder: (c, set) => ReevThoughtSlider(
                semanticLabel: 'T',
                levels: const ['a', 'b', 'c'],
                index: idx,
                onChanged: (v) => set(() => idx = v),
              ),
            ),
          ),
        ),
      ),
    );
    await tester.tapAt(
      tester.getTopLeft(find.byType(Slider)) + const Offset(20, 24),
    );
    await tester.pump();
    expect(idx, 2);
  });

  testWidgets(
    'attachment strip: remove target >= 48dp, failed has text semantics',
    (tester) async {
      ReevAttachment? removed;
      final h = tester.ensureSemantics();
      await tester.pumpWidget(
        _app(
          ReevTheme.zaiDark(),
          TextDirection.ltr,
          Scaffold(
            body: ReevAttachmentStrip(
              removeLabel: 'Remove',
              failedLabel: 'failed',
              onRemove: (a) => removed = a,
              attachments: const [
                ReevAttachment(id: 'x', name: 'big.zip', failed: true),
              ],
            ),
          ),
        ),
      );
      expect(
        find.bySemanticsLabel(RegExp('big\\.zip, failed')),
        findsOneWidget,
      );
      final r = tester.getSize(find.bySemanticsLabel('Remove big.zip'));
      expect(r.width, greaterThanOrEqualTo(48));
      await tester.tap(find.byIcon(Icons.close));
      await tester.pump();
      expect(removed?.id, 'x');
      h.dispose();
    },
  );

  testWidgets('empty attachment strip takes no space', (tester) async {
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiDark(),
        TextDirection.ltr,
        const Scaffold(
          body: ReevAttachmentStrip(
            attachments: [],
            onRemove: _noop,
            removeLabel: 'r',
            failedLabel: 'f',
          ),
        ),
      ),
    );
    expect(tester.getSize(find.byType(ReevAttachmentStrip)), Size.zero);
  });

  testWidgets('composer wires content insertion only when handler is given', (
    tester,
  ) async {
    final c = ReevComposerController();
    Widget mk({ValueChanged<KeyboardInsertedContent>? cb}) => _app(
      ReevTheme.zaiDark(),
      TextDirection.ltr,
      Scaffold(
        body: ReevComposer(
          controller: c,
          hint: 'h',
          sendLabel: 's',
          stopLabel: 'x',
          attachLabel: 'a',
          onContentInserted: cb,
        ),
      ),
    );
    await tester.pumpWidget(mk());
    expect(
      tester
          .widget<TextField>(find.byType(TextField))
          .contentInsertionConfiguration,
      isNull,
    );
    await tester.pumpWidget(mk(cb: (_) {}));
    final cfg = tester
        .widget<TextField>(find.byType(TextField))
        .contentInsertionConfiguration!;
    expect(cfg.allowedMimeTypes, contains('image/png'));
  });

  testWidgets(
    'bottom dock: swaps content, keeps one child after transition, instant when reduced',
    (tester) async {
      Widget dock(String id) => _app(
        ReevTheme.zaiLight(),
        TextDirection.ltr,
        Scaffold(
          body: Align(
            alignment: Alignment.bottomCenter,
            child: ReevBottomDock(dockId: id, child: Text('dock-$id')),
          ),
        ),
      );
      await tester.pumpWidget(dock('composer'));
      expect(find.text('dock-composer'), findsOneWidget);
      await tester.pumpWidget(dock('permission'));
      await tester.pump();
      expect(find.text('dock-composer'), findsNothing);
      expect(find.text('dock-permission'), findsOneWidget);
    },
  );

  motionOnTestWidgets('bottom dock animates (slide+fade) when motion is on', (
    tester,
  ) async {
    Widget dock(String id) => _app(
      ReevTheme.zaiLight(),
      TextDirection.ltr,
      Scaffold(
        body: Align(
          alignment: Alignment.bottomCenter,
          child: ReevBottomDock(dockId: id, child: Text('dock-$id')),
        ),
      ),
      reduce: false,
    );
    await tester.pumpWidget(dock('a'));
    await tester.pumpWidget(dock('b'));
    await tester.pump(const Duration(milliseconds: 60));
    expect(find.text('dock-a'), findsOneWidget);
    expect(find.text('dock-b'), findsOneWidget);
    await tester.pumpAndSettle();
    expect(find.text('dock-a'), findsNothing);
  });

  testWidgets('no BackdropFilter in toolbar pieces', (tester) async {
    final c = ReevComposerController();
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiDark(),
        TextDirection.ltr,
        _screen(TextDirection.ltr, c),
      ),
    );
    expect(find.byType(BackdropFilter), findsNothing);
  });
}

void _noop(ReevAttachment a) {}
