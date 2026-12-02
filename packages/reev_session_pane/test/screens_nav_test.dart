import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

/// Launcher standing in for the shell: one entry per screen, pushed on the
/// root Navigator the way the shell will do it.
class _Launcher extends StatelessWidget {
  const _Launcher();
  @override
  Widget build(BuildContext context) {
    Widget btn(String k, Widget Function() b) => TextButton(
        key: Key(k),
        onPressed: () => Navigator.of(context).push(MaterialPageRoute<void>(builder: (_) => b())),
        child: Text(k));
    return Scaffold(
      body: Column(children: [
        btn('rewind', () => RewindScreen(source: MockRewindSource(), now: DateTime(2026, 12, 2, 10, 30))),
        btn('usage', () => UsageScreen(source: MockUsageSource())),
        btn('subagents', () => SubagentsScreen(source: MockSubagentSource())),
        btn('automations', () => AutomationsScreen(source: MockAutomationsSource(), now: DateTime(2026, 12, 2, 10, 30))),
      ]),
    );
  }
}

Widget _app({bool ar = false}) => MaterialApp(
      debugShowCheckedModeBanner: false,
      locale: Locale(ar ? 'ar' : 'en'),
      theme: ReevTheme.zaiLight(),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: const _Launcher(),
    );

void main() {
  for (final ar in [false, true]) {
    final tag = ar ? 'ar' : 'en';
    final title = {
      'rewind': ScreenStrings(ar ? 'ar' : 'en').t('rewindTitle'),
      'usage': ScreenStrings(ar ? 'ar' : 'en').t('usageTitle'),
      'subagents': ScreenStrings(ar ? 'ar' : 'en').t('subTitle'),
      'automations': ScreenStrings(ar ? 'ar' : 'en').t('autoTitle'),
    };
    final back = ScreenStrings(ar ? 'ar' : 'en').t('back');
    for (final k in title.keys) {
      testWidgets('nav: $k opens, shows title, back pops ($tag)', (t) async {
        t.view.physicalSize = const Size(412 * 2.75, 915 * 2.75);
        t.view.devicePixelRatio = 2.75;
        addTearDown(t.view.reset);
        await t.pumpWidget(_app(ar: ar));
        await t.tap(find.byKey(Key(k)));
        await t.pump(const Duration(milliseconds: 500)); await t.pump(const Duration(milliseconds: 500));
        expect(find.text(title[k]!), findsWidgets);
        expect(find.byKey(Key(k)), findsNothing, reason: 'launcher covered');
        await t.tap(find.byTooltip(back));
        await t.pump(const Duration(milliseconds: 500)); await t.pump(const Duration(milliseconds: 500));
        expect(find.byKey(Key(k)), findsOneWidget, reason: 'back returns to launcher');
      });
    }
  }

  testWidgets('nav: rewind turn tap opens the sheet, system back closes it, then screen', (t) async {
    t.view.physicalSize = const Size(412 * 2.75, 915 * 2.75);
    t.view.devicePixelRatio = 2.75;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app());
    await t.tap(find.byKey(const Key('rewind')));
    await t.pump(const Duration(milliseconds: 500)); await t.pump(const Duration(milliseconds: 500));
    await t.tap(find.text('Fix the login bug on Android'));
    await t.pump(const Duration(milliseconds: 500)); await t.pump(const Duration(milliseconds: 500));
    expect(find.byType(BottomSheet), findsOneWidget);
    await t.binding.handlePopRoute();
    await t.pump(const Duration(milliseconds: 500)); await t.pump(const Duration(milliseconds: 500));
    expect(find.byType(BottomSheet), findsNothing);
    expect(find.byKey(const Key('rewind')), findsNothing, reason: 'still on rewind screen');
    await t.binding.handlePopRoute();
    await t.pump(const Duration(milliseconds: 500)); await t.pump(const Duration(milliseconds: 500));
    expect(find.byKey(const Key('rewind')), findsOneWidget);
  });

  testWidgets('nav: automations inbox tab switches and returns', (t) async {
    t.view.physicalSize = const Size(412 * 2.75, 915 * 2.75);
    t.view.devicePixelRatio = 2.75;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app());
    await t.tap(find.byKey(const Key('automations')));
    await t.pump(const Duration(milliseconds: 500)); await t.pump(const Duration(milliseconds: 500));
    await t.tap(find.textContaining('Inbox'));
    await t.pump(const Duration(milliseconds: 500)); await t.pump(const Duration(milliseconds: 500));
    expect(find.textContaining('Needs approval'), findsWidgets);
    await t.tap(find.text('Automations').first);
    await t.pump(const Duration(milliseconds: 500)); await t.pump(const Duration(milliseconds: 500));
    expect(find.text('Run history', skipOffstage: false), findsWidgets);
  });

  // IME sketch: Arabic composition must not send, must not rewrite text, and
  // paragraph direction is decided once from the first strong character.
  for (final c in [(false, 'LTR'), (true, 'RTL')]) {
    testWidgets('composer IME: Arabic composing region (${c.$2} app)', (t) async {
      t.view.physicalSize = const Size(412 * 2.75, 915 * 2.75);
      t.view.devicePixelRatio = 2.75;
      addTearDown(t.view.reset);
      final sent = <String>[];
      await t.pumpWidget(MaterialApp(
        debugShowCheckedModeBanner: false,
        locale: Locale(c.$1 ? 'ar' : 'en'),
        theme: ReevTheme.zaiLight(),
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
        home: Scaffold(
            body: Align(
                alignment: Alignment.bottomCenter,
                child: Composer(
                  enabled: true,
                  running: false,
                  mode: ApprovalMode.normal,
                  onSend: (text, chips) async => sent.add(text),
                  onStop: () {},
                  onModeChanged: (_) {},
                ))),
      ));
      await t.tap(find.byType(EditableText));
      await t.pump();
      // Gboard-style: text with an active composing region on the last word.
      t.testTextInput.updateEditingValue(const TextEditingValue(
        text: 'مرحبا بالع',
        selection: TextSelection.collapsed(offset: 10),
        composing: TextRange(start: 6, end: 10),
      ));
      await t.pump();
      final ed = t.state<EditableTextState>(find.byType(EditableText));
      expect(ed.textEditingValue.text, 'مرحبا بالع', reason: 'composing text untouched');
      expect(ed.textEditingValue.composing, const TextRange(start: 6, end: 10));
      final send = find.bySemanticsLabel(RegExp('Send|إرسال'));
      await t.tap(send.first, warnIfMissed: false);
      await t.pump();
      expect(sent, isEmpty, reason: 'never send mid-composition');
      // Commit the composition, direction must stay RTL, then send.
      t.testTextInput.updateEditingValue(const TextEditingValue(
        text: 'مرحبا بالعالم',
        selection: TextSelection.collapsed(offset: 13),
      ));
      await t.pump();
      final dirBefore = t.widget<EditableText>(find.byType(EditableText)).textDirection;
      t.testTextInput.updateEditingValue(const TextEditingValue(
        text: 'مرحبا بالعالم hello',
        selection: TextSelection.collapsed(offset: 19),
      ));
      await t.pump();
      expect(t.widget<EditableText>(find.byType(EditableText)).textDirection, dirBefore,
          reason: 'direction decided once, not re-flipped per token');
      await t.tap(send.first, warnIfMissed: false);
      await t.pump();
      expect(sent, ['مرحبا بالعالم hello']);
    });
  }
}
