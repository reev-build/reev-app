import 'package:flutter_test/flutter_test.dart';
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
  for (final dir in TextDirection.values) {
    for (final scale in [1.0, 2.0]) {
      testWidgets('a11y guidelines composer $dir x$scale', (t) async {
        final h = t.ensureSemantics();
        t.view.physicalSize = const Size(800, 1600);
        t.view.devicePixelRatio = 1;
        addTearDown(t.view.reset);
        final c = ReevComposerController();
        addTearDown(c.dispose);
        await t.pumpWidget(
          _app(ReevTheme.zaiDark(), dir, _screen(dir, c), scale: scale),
        );
        await t.pump(const Duration(milliseconds: 400));
        await expectLater(t, meetsGuideline(androidTapTargetGuideline));
        await expectLater(t, meetsGuideline(iOSTapTargetGuideline));
        await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
        h.dispose();
      });
    }
  }

  testWidgets('compact button: 32dp visual, >=44dp hit box', (t) async {
    await t.pumpWidget(
      _app(
        ReevTheme.zaiDark(),
        TextDirection.ltr,
        Scaffold(
          body: Center(
            child: ReevButton(
              label: 'Retry',
              size: ReevButtonSize.compact,
              onPressed: () {},
            ),
          ),
        ),
      ),
    );
    final box = t.getSize(find.byType(ReevButton));
    expect(box.height, greaterThanOrEqualTo(44));
  });

  testWidgets('reduced motion: no scheduled frames after settle', (t) async {
    final c = ReevComposerController();
    addTearDown(c.dispose);
    await t.pumpWidget(
      _app(
        ReevTheme.zaiDark(),
        TextDirection.ltr,
        _screen(TextDirection.ltr, c),
      ),
    );
    await t.pump(const Duration(milliseconds: 50));
    // the uploading attachment spinner must be static under disableAnimations
    expect(t.binding.hasScheduledFrame, isFalse);
  });

  testWidgets('failed attachment is a live region', (t) async {
    final h = t.ensureSemantics();
    final c = ReevComposerController();
    addTearDown(c.dispose);
    await t.pumpWidget(
      _app(
        ReevTheme.zaiDark(),
        TextDirection.ltr,
        _screen(TextDirection.ltr, c),
      ),
    );

    expect(
      t
          .widgetList<Semantics>(find.byType(Semantics))
          .any(
            (s) =>
                s.properties.liveRegion == true &&
                (s.properties.label ?? '').contains('big.zip'),
          ),
      isTrue,
    );
    h.dispose();
  });
}
