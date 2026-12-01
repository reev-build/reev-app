import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/user_input_card.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart' as rs;

rs.PendingInteraction _ask({bool sensitive = false, bool multi = false}) => rs.PendingInteraction.tryParse({
      'interactionId': 'u1',
      'kind': 'userInput',
      'createdAt': 1,
      'payload': {
        'kind': 'userInput',
        'toolName': 'AskUserQuestion',
        'prompt': 'Pick',
        'freeText': true,
        if (sensitive) 'sensitive': true,
        'questions': [
          {
            'question': 'Which framework?',
            'header': 'Framework',
            'multiSelect': multi,
            'options': [
              {'value': 'a', 'label': 'Alpha', 'description': 'first'},
              {'value': 'b', 'label': 'Beta'},
            ],
          },
        ],
      },
    })!;

rs.PendingInteraction _prompt({bool sensitive = false}) => rs.PendingInteraction.tryParse({
      'interactionId': 'u2',
      'kind': 'userInput',
      'createdAt': 1,
      'payload': {'kind': 'userInput', 'prompt': 'Enter the API token', 'freeText': true, if (sensitive) 'sensitive': true},
    })!;

void main() {
  setUpAll(loadReevTestFonts);

  Future<void> mount(WidgetTester t, rs.PendingInteraction i, void Function(UserInputAnswer) on,
      {String lang = 'en', double w = 390, double h = 844, double scale = 1}) async {
    t.view.physicalSize = Size(w * 2, h * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: Locale(lang),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      builder: (c, child) => MediaQuery(
          data: MediaQuery.of(c).copyWith(textScaler: TextScaler.linear(scale)), child: child!),
      home: Scaffold(
          body: Align(
              alignment: Alignment.bottomCenter,
              child: UserInputCard(interaction: i, onAnswer: (a) async => on(a)))),
    ));
    await t.pump();
  }

  testWidgets('single select answers by question text, submit disabled until picked', (t) async {
    UserInputAnswer? got;
    await mount(t, _ask(), (a) => got = a);
    await t.tap(find.byKey(const ValueKey('ui.submit')));
    await t.pump();
    expect(got, isNull);
    await t.tap(find.byKey(const ValueKey('ui.q0.b')));
    await t.pump();
    await t.tap(find.byKey(const ValueKey('ui.submit')));
    await t.pump();
    expect(got!.action, 'accept');
    expect(got!.content, {
      'answers': {'Which framework?': 'b'},
      'annotations': <String, dynamic>{}
    });
  });

  testWidgets('multi select joins answers', (t) async {
    UserInputAnswer? got;
    await mount(t, _ask(multi: true), (a) => got = a);
    await t.tap(find.byKey(const ValueKey('ui.q0.a')));
    await t.tap(find.byKey(const ValueKey('ui.q0.b')));
    await t.pump();
    await t.tap(find.byKey(const ValueKey('ui.submit')));
    await t.pump();
    expect((got!.content!['answers'] as Map)['Which framework?'], 'a, b');
  });

  testWidgets('free text for a question is its answer; decline sends decline', (t) async {
    UserInputAnswer? got;
    await mount(t, _ask(), (a) => got = a);
    await t.enterText(find.byKey(const ValueKey('ui.text.0')), 'Gamma');
    await t.pump();
    await t.tap(find.byKey(const ValueKey('ui.submit')));
    await t.pump();
    expect((got!.content!['answers'] as Map)['Which framework?'], 'Gamma');
    await t.tap(find.byKey(const ValueKey('ui.decline')));
    await t.pump();
    expect(got!.action, 'decline');
  });

  testWidgets('cancel X sends cancel and meets the 44px hit area', (t) async {
    UserInputAnswer? got;
    await mount(t, _ask(), (a) => got = a);
    final x = find.byKey(const ValueKey('ui.cancel'));
    expect(t.getSize(x).width, greaterThanOrEqualTo(44));
    expect(t.getSize(x).height, greaterThanOrEqualTo(44));
    await t.tap(x);
    await t.pump();
    expect(got!.action, 'cancel');
    expect(t.takeException(), isNull);
  });

  testWidgets('plain prompt sends freeText', (t) async {
    UserInputAnswer? got;
    await mount(t, _prompt(), (a) => got = a);
    await t.enterText(find.byKey(const ValueKey('ui.text')), 'hello');
    await t.pump();
    await t.tap(find.byKey(const ValueKey('ui.submit')));
    await t.pump();
    expect([got!.action, got!.freeText], ['accept', 'hello']);
  });

  testWidgets('sensitive input is obscured, no suggestions, and cleared on dispose', (t) async {
    await mount(t, _prompt(sensitive: true), (_) {});
    final f = t.widget<TextField>(find.byKey(const ValueKey('ui.text')));
    expect(f.obscureText, isTrue);
    expect(f.enableSuggestions, isFalse);
    expect(f.autocorrect, isFalse);
    expect(f.enableIMEPersonalizedLearning, isFalse);
    await t.enterText(find.byKey(const ValueKey('ui.text')), 'sk-secret');
    await t.pump();
    final ctl = f.controller!;
    await t.pumpWidget(const SizedBox());
    expect(ctl.text, isEmpty, reason: 'sensitive text must not outlive the card');
  });

  testWidgets('hit areas are at least 44px', (t) async {
    await mount(t, _ask(), (_) {});
    for (final k in ['ui.q0.a', 'ui.q0.b', 'ui.submit', 'ui.decline']) {
      final s = t.getSize(find.byKey(ValueKey(k)));
      expect(s.height, greaterThanOrEqualTo(44), reason: k);
    }
  });

  for (final lang in ['ar', 'en']) {
    for (final (w, h) in [(390.0, 844.0), (412.0, 915.0), (430.0, 932.0)]) {
      testWidgets('no overflow $lang ${w}x$h at 2.0x', (t) async {
        await mount(t, _ask(multi: true), (_) {}, lang: lang, w: w, h: h, scale: 2);
        expect(t.takeException(), isNull);
      });
    }
  }
}
