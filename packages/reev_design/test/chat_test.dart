import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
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
      ).copyWith(textScaler: TextScaler.linear(scale), disableAnimations: true),
      child: Directionality(textDirection: dir, child: child!),
    ),
    home: home,
  );
}

Widget _chatScreen(TextDirection dir, ReevComposerController ctrl) {
  final ar = dir == TextDirection.rtl;
  String t(String en, String a) => ar ? a : en;
  return Scaffold(
    body: Stack(
      children: [
        Column(
          children: [
            Expanded(
              child: ReevTimeline(
                topPadding: ReevGlass.zaiLight.headerSpace + 20,
                jumpToLatestLabel: t('Latest', 'الأحدث'),
                itemCount: 4,
                idAt: (i) => 'r$i',
                itemBuilder: (c, i) => switch (i) {
                  0 => ReevUserBubble(
                    text: t(
                      'Fix the login bug in the app please',
                      'أصلح مشكلة تسجيل الدخول في التطبيق من فضلك',
                    ),
                    attachments: const [
                      ReevChip(kind: ReevChipKind.file, label: 'login.dart'),
                    ],
                  ),
                  1 => ReevReasoningRow(
                    label: t('Thinking', 'تفكير'),
                    text: t(
                      'The token is read before it is saved.',
                      'يتم قراءة الرمز قبل حفظه.',
                    ),
                    streaming: true,
                    initiallyExpanded: true,
                  ),
                  2 => ReevTurnGroup(
                    summary: t('Worked for 5 steps', 'عمل في 5 خطوات'),
                    children: const [Text('step')],
                  ),
                  _ => Text(
                    t(
                      'Done. I fixed the order of calls.',
                      'تم. أصلحت ترتيب الاستدعاءات.',
                    ),
                  ),
                },
              ),
            ),
            Padding(
              padding: const EdgeInsets.all(12),
              child: ReevComposer(
                controller: ctrl,
                hint: t('Message REEV', 'راسل ريف'),
                sendLabel: t('Send', 'إرسال'),
                stopLabel: t('Stop', 'إيقاف'),
                attachLabel: t('Attach', 'إرفاق'),
                onSend: () {},
                toolbar: [
                  ReevButton(
                    label: t('Model', 'النموذج'),
                    variant: ReevButtonVariant.ghost,
                  ),
                ],
              ),
            ),
          ],
        ),
        const ReevGlassHeader(title: Text('REEV')),
      ],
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
        testWidgets('chat $tn $dn x$scale', (tester) async {
          tester.view.physicalSize = const Size(390 * 2, 844 * 2);
          tester.view.devicePixelRatio = 2;
          addTearDown(tester.view.reset);
          final ctrl = ReevComposerController();
          ctrl.insertChip(
            const ReevComposerChip(kind: ReevChipKind.file, label: 'main.dart'),
          );
          ctrl.text =
              '${ctrl.text}${dir == TextDirection.rtl ? 'اشرح هذا' : 'explain this'}';
          await tester.pumpWidget(
            _app(theme, dir, _chatScreen(dir, ctrl), scale: scale),
          );
          await tester.pump();
          expect(tester.takeException(), isNull);
          await expectLater(
            find.byType(MaterialApp),
            matchesGoldenFile('goldens/chat_${tn}_${dn}_x$scale.png'),
          );
          ctrl.dispose();
        });
      }
    }
  }

  group('ReevComposerController', () {
    test('chip is one code unit; plainText expands; chips list in order', () {
      final c = ReevComposerController(text: 'see ');
      c.selection = const TextSelection.collapsed(offset: 4);
      c.insertChip(
        const ReevComposerChip(kind: ReevChipKind.file, label: 'a.dart'),
      );
      c.insertChip(
        const ReevComposerChip(kind: ReevChipKind.command, label: 'plan'),
      );
      expect(c.text.length, 4 + 2 + 2);
      expect(c.plainText, 'see @a.dart /plan ');
      expect(c.chips.map((e) => e.label), ['a.dart', 'plan']);
    });

    test('backspace-style deletion removes whole chip', () {
      final c = ReevComposerController();
      c.insertChip(
        const ReevComposerChip(kind: ReevChipKind.skill, label: 'review'),
      );
      // text = chip + space; delete the single chip code unit.
      c.text = c.text.substring(1);
      expect(c.chips, isEmpty);
      expect(c.plainText, ' ');
    });

    test(
      'active token detection: @ and \$ after whitespace, / only at line start',
      () {
        final c = ReevComposerController(text: 'open @ma');
        c.selection = const TextSelection.collapsed(offset: 8);
        var t = c.activeToken()!;
        expect((t.trigger, t.query, t.start, t.end), ('@', 'ma', 5, 8));
        c.text = r'open $re';
        c.selection = const TextSelection.collapsed(offset: 8);
        t = c.activeToken()!;
        expect((t.trigger, t.query), (r'$', 're'));
        c.text = 'hello';
        c.selection = const TextSelection.collapsed(offset: 5);
        expect(c.activeToken(), isNull);
        // Slash commands trigger only at the start of a line.
        c.text = 'run /pl';
        c.selection = const TextSelection.collapsed(offset: 7);
        expect(c.activeToken(), isNull);
        c.text = '/pl';
        c.selection = const TextSelection.collapsed(offset: 3);
        t = c.activeToken()!;
        expect((t.trigger, t.query), ('/', 'pl'));
        c.text = 'one\n/tw';
        c.selection = const TextSelection.collapsed(offset: 7);
        t = c.activeToken()!;
        expect((t.trigger, t.query), ('/', 'tw'));
        c.text = '@ab cd';
        c.selection = const TextSelection.collapsed(offset: 6);
        expect(c.activeToken(), isNull);
      },
    );

    test('Arabic text and RTL query tokens work', () {
      final c = ReevComposerController(text: 'افتح @ملف');
      c.selection = TextSelection.collapsed(offset: c.text.length);
      expect(c.activeToken()!.query, 'ملف');
    });
  });

  group('ReevComposer', () {
    Widget composer(
      ReevComposerController c, {
      VoidCallback? onSend,
      bool running = false,
      VoidCallback? onStop,
    }) => _app(
      ReevTheme.zaiDark(),
      TextDirection.ltr,
      Scaffold(
        body: Align(
          alignment: Alignment.bottomCenter,
          child: ReevComposer(
            controller: c,
            hint: 'Message',
            sendLabel: 'Send',
            stopLabel: 'Stop',
            attachLabel: 'Attach',
            onSend: onSend,
            onStop: onStop,
            running: running,
            suggestionsFor: (trig, q) => [
              if (trig == '@')
                const ReevSuggestion(
                  chip: ReevComposerChip(
                    kind: ReevChipKind.file,
                    label: 'main.dart',
                  ),
                  subtitle: 'lib/main.dart',
                ),
            ],
          ),
        ),
      ),
    );

    testWidgets('send disabled when empty, enabled with text, fires once', (
      tester,
    ) async {
      final c = ReevComposerController();
      var sent = 0;
      await tester.pumpWidget(composer(c, onSend: () => sent++));
      await tester.tap(find.bySemanticsLabel('Send'));
      expect(sent, 0);
      await tester.enterText(find.byType(TextField), 'hi');
      await tester.pump();
      await tester.tap(find.bySemanticsLabel('Send'));
      expect(sent, 1);
    });

    testWidgets('running shows Stop and calls onStop', (tester) async {
      final c = ReevComposerController(text: 'x');
      var stopped = false;
      await tester.pumpWidget(
        composer(c, running: true, onStop: () => stopped = true),
      );
      await tester.tap(find.bySemanticsLabel('Stop'));
      expect(stopped, isTrue);
    });

    testWidgets('typing @ shows suggestion; picking inserts atomic chip', (
      tester,
    ) async {
      final c = ReevComposerController();
      await tester.pumpWidget(composer(c));
      await tester.enterText(find.byType(TextField), 'open @ma');
      await tester.pump();
      expect(find.text('lib/main.dart'), findsOneWidget);
      await tester.tap(find.text('lib/main.dart'));
      await tester.pump();
      expect(c.chips.single.label, 'main.dart');
      expect(c.plainText, 'open @main.dart ');
      expect(find.text('lib/main.dart'), findsNothing);
    });

    testWidgets(
      'input font >= 16 (iOS/Android zoom-safe) and Enter is newline',
      (tester) async {
        final c = ReevComposerController();
        await tester.pumpWidget(composer(c));
        final tf = tester.widget<TextField>(find.byType(TextField));
        expect(tf.style!.fontSize, greaterThanOrEqualTo(16));
        expect(tf.keyboardType, TextInputType.multiline);
        expect(tf.textInputAction, TextInputAction.newline);
      },
    );

    testWidgets('no BackdropFilter in composer or suggestions', (tester) async {
      final c = ReevComposerController();
      await tester.pumpWidget(composer(c));
      await tester.enterText(find.byType(TextField), '@a');
      await tester.pump();
      expect(find.byType(BackdropFilter), findsNothing);
    });
  });

  group('ReevTimeline', () {
    Widget tl(int n, ScrollController sc, {String Function(int)? id}) => _app(
      ReevTheme.zaiLight(),
      TextDirection.ltr,
      Scaffold(
        body: ReevTimeline(
          controller: sc,
          jumpToLatestLabel: 'Latest',
          itemCount: n,
          idAt: id ?? (i) => 'r$i',
          itemBuilder: (c, i) => SizedBox(height: 100, child: Text('row $i')),
        ),
      ),
    );

    testWidgets('lazy: builds only visible rows of a 2000-row timeline', (
      tester,
    ) async {
      final sc = ScrollController();
      await tester.pumpWidget(tl(2000, sc));
      await tester.pump();
      final built = tester.widgetList(find.textContaining('row ')).length;
      expect(built, lessThan(30));
    });

    testWidgets('sticks to bottom when new rows arrive while attached', (
      tester,
    ) async {
      final sc = ScrollController();
      await tester.pumpWidget(tl(30, sc));
      await tester.pump();
      await tester.pump();
      expect(sc.position.extentAfter, lessThan(1));
      await tester.pumpWidget(tl(31, sc));
      await tester.pump();
      await tester.pump();
      expect(sc.position.extentAfter, lessThan(1));
    });

    testWidgets('detaches on user scroll up, shows pill, pill re-attaches', (
      tester,
    ) async {
      final sc = ScrollController();
      await tester.pumpWidget(tl(30, sc));
      await tester.pump();
      await tester.pump();
      await tester.drag(find.byType(CustomScrollView), const Offset(0, 400));
      await tester.pump();
      expect(find.text('Latest'), findsOneWidget);
      final before = sc.position.extentAfter;
      await tester.pumpWidget(tl(31, sc));
      await tester.pump();
      await tester.pump();
      expect(
        sc.position.extentAfter,
        greaterThanOrEqualTo(before),
        reason: 'must not yank the user while detached',
      );
      await tester.tap(find.text('Latest'));
      await tester.pumpAndSettle();
      expect(sc.position.extentAfter, lessThan(1));
      expect(find.text('Latest'), findsNothing);
    });

    testWidgets('row state survives an insert at the top (ValueKey ids)', (
      tester,
    ) async {
      final sc = ScrollController();
      final ids = ['a', 'b'];
      Widget build() => _app(
        ReevTheme.zaiLight(),
        TextDirection.ltr,
        Scaffold(
          body: ReevTimeline(
            controller: sc,
            jumpToLatestLabel: 'Latest',
            itemCount: ids.length,
            idAt: (i) => ids[i],
            itemBuilder: (c, i) =>
                ReevReasoningRow(label: 'L-${ids[i]}', text: 'body-${ids[i]}'),
          ),
        ),
      );
      await tester.pumpWidget(build());
      await tester.tap(find.text('L-b'));
      await tester.pump();
      expect(find.text('body-b'), findsOneWidget);
      ids.insert(0, 'z');
      await tester.pumpWidget(build());
      await tester.pump();
      expect(
        find.text('body-b'),
        findsOneWidget,
        reason: 'expanded state kept for row b',
      );
    });
  });

  testWidgets('reasoning row and turn group expose expanded semantics', (
    tester,
  ) async {
    final h = tester.ensureSemantics();
    await tester.pumpWidget(
      _app(
        ReevTheme.zaiDark(),
        TextDirection.ltr,
        const Scaffold(
          body: Column(
            children: [
              ReevReasoningRow(label: 'Thinking', text: 'secret'),
              ReevTurnGroup(
                summary: "Worked for 3 steps",
                children: [Text("inner")],
              ),
            ],
          ),
        ),
      ),
    );
    expect(find.text('secret'), findsNothing);
    expect(find.text('inner'), findsNothing);
    await tester.tap(find.text('Thinking'));
    await tester.tap(find.text('Worked for 3 steps'));
    await tester.pump();
    expect(find.text('secret'), findsOneWidget);
    expect(find.text('inner'), findsOneWidget);
    h.dispose();
  });
}
