import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

const _en = ReevGenUiLabels(
  confirmTitle: 'Send this message?',
  confirmLabel: 'Send',
  cancelLabel: 'Cancel',
  errorLabel: 'This widget could not be shown',
);
const _ar = ReevGenUiLabels(
  confirmTitle: 'إرسال هذه الرسالة؟',
  confirmLabel: 'إرسال',
  cancelLabel: 'إلغاء',
  errorLabel: 'تعذر عرض هذه الأداة',
);

Widget _host(
  Widget child, {
  ThemeData? theme,
  TextDirection dir = TextDirection.ltr,
  double scale = 1.0,
}) => MediaQuery(
  data: MediaQueryData(
    size: const Size(390, 760),
    disableAnimations: true,
    textScaler: TextScaler.linear(scale),
  ),
  child: MaterialApp(
    theme: theme ?? ReevTheme.zaiDark(),
    home: Directionality(
      textDirection: dir,
      child: Scaffold(
        body: SafeArea(
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(12),
            child: child,
          ),
        ),
      ),
    ),
  ),
);

const _formEn = {
  'version': 1,
  'type': 'form',
  'children': [
    {'type': 'text', 'text': 'Plan your week', 'style': 'title'},
    {'type': 'text', 'text': 'Pick one and add a note.', 'style': 'caption'},
    {
      'type': 'choice',
      'id': 'plan',
      'label': 'Plan',
      'options': [
        {'value': 'a', 'label': 'Basic'},
        {'value': 'b', 'label': 'Pro'},
      ],
    },
    {
      'type': 'choice',
      'id': 'days',
      'label': 'Days',
      'multi': true,
      'options': [
        {'value': 'm', 'label': 'Mon'},
        {'value': 't', 'label': 'Tue'},
      ],
    },
    {'type': 'input', 'id': 'note', 'label': 'Note', 'hint': 'Optional'},
    {
      'type': 'list',
      'items': ['Review goldens', 'Ship the slim'],
    },
    {
      'type': 'table',
      'columns': ['Task', 'Status'],
      'rows': [
        ['Goldens', 'Done'],
        ['Banner', 'Queued'],
      ],
    },
    {'type': 'button', 'label': 'Summarize', 'message': 'Summarize my week'},
  ],
  'submit': {'label': 'Send'},
};

const _formAr = {
  'version': 1,
  'type': 'form',
  'children': [
    {'type': 'text', 'text': 'خطط لأسبوعك', 'style': 'title'},
    {'type': 'text', 'text': 'اختر واحدا وأضف ملاحظة.', 'style': 'caption'},
    {
      'type': 'choice',
      'id': 'plan',
      'label': 'الخطة',
      'options': [
        {'value': 'a', 'label': 'الأساسية'},
        {'value': 'b', 'label': 'المتقدمة'},
      ],
    },
    {'type': 'input', 'id': 'note', 'label': 'ملاحظة', 'hint': 'اختياري'},
    {
      'type': 'list',
      'items': ['مراجعة اللقطات', 'إرسال الحزمة'],
    },
    {
      'type': 'table',
      'columns': ['المهمة', 'الحالة'],
      'rows': [
        ['اللقطات', 'تم'],
        ['الشريط', 'في الانتظار'],
      ],
    },
    {'type': 'button', 'label': 'تلخيص', 'message': 'لخص أسبوعي'},
  ],
  'submit': {'label': 'إرسال'},
};

void _tall(WidgetTester t) {
  t.view.physicalSize = const Size(390, 1500);
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
}

void main() {
  group('gen-ui behavior (schema INFERRED)', () {
    setUp(() {});
    testWidgets('button needs a confirm; cancel sends nothing', (t) async {
      _tall(t);
      final sent = <String>[];
      await t.pumpWidget(
        _host(ReevGenUiBlock(schema: _formEn, labels: _en, onAction: sent.add)),
      );
      await t.tap(find.text('Summarize'));
      await t.pumpAndSettle();
      expect(find.text('Send this message?'), findsOneWidget);
      expect(find.text('Summarize my week'), findsOneWidget);
      expect(sent, isEmpty);
      await t.tap(find.text('Cancel'));
      await t.pumpAndSettle();
      expect(sent, isEmpty);
      await t.tap(find.text('Summarize'));
      await t.pumpAndSettle();
      await t.tap(find.widgetWithText(ReevButton, 'Send').last);
      await t.pumpAndSettle();
      expect(sent, ['Summarize my week']);
    });

    testWidgets('form submit composes values, shown verbatim in confirm', (
      t,
    ) async {
      _tall(t);
      final sent = <String>[];
      await t.pumpWidget(
        _host(ReevGenUiBlock(schema: _formEn, labels: _en, onAction: sent.add)),
      );
      await t.tap(find.text('Pro'));
      await t.tap(find.text('Mon'));
      await t.enterText(find.byType(TextField), 'ship it');
      await t.tap(find.widgetWithText(ReevButton, 'Send'));
      await t.pumpAndSettle();
      expect(sent, isEmpty);
      expect(find.text('Plan: Pro\nDays: Mon\nNote: ship it'), findsOneWidget);
      await t.tap(find.widgetWithText(ReevButton, 'Send').last);
      await t.pumpAndSettle();
      expect(sent, ['Plan: Pro\nDays: Mon\nNote: ship it']);
    });

    testWidgets('empty form sends nothing and opens no dialog', (t) async {
      _tall(t);
      await t.pumpWidget(
        _host(
          ReevGenUiBlock(
            schema: _formEn,
            labels: _en,
            onAction: (_) => fail('sent'),
          ),
        ),
      );
      await t.tap(find.widgetWithText(ReevButton, 'Send'));
      await t.pumpAndSettle();
      expect(find.text('Send this message?'), findsNothing);
    });

    for (final bad in <Object>[
      'not json',
      {'type': 'script', 'src': 'x'},
      {'type': 'text', 'text': ''},
      {
        'type': 'form',
        'children': [
          {'type': 'text', 'text': 'x', 'url': 'https://e.com'},
          {'type': 'link', 'href': 'https://e.com'},
        ],
        'submit': {'label': 's'},
      },
      {
        'type': 'form',
        'children': [
          for (var i = 0; i < 61; i++) {'type': 'text', 'text': 'x'},
        ],
        'submit': {'label': 's'},
      },
      {'type': 'text', 'text': 'x' * 2001},
    ]) {
      testWidgets('malformed or over-cap schema shows the error: $bad', (
        t,
      ) async {
        await t.pumpWidget(
          _host(
            ReevGenUiBlock(
              schema: bad,
              labels: _en,
              onAction: (_) => fail('sent'),
            ),
          ),
        );
        expect(find.text('This widget could not be shown'), findsOneWidget);
      });
    }

    testWidgets('unknown extra keys such as url are ignored, never opened', (
      t,
    ) async {
      await t.pumpWidget(
        _host(
          ReevGenUiBlock(
            schema: const {
              'type': 'text',
              'text': 'hello',
              'url': 'https://e.com',
            },
            labels: _en,
            onAction: (_) => fail('sent'),
          ),
        ),
      );
      expect(find.text('hello'), findsOneWidget);
    });

    testWidgets('long message is capped at maxMessageLength', (t) async {
      _tall(t);
      final sent = <String>[];
      await t.pumpWidget(
        _host(
          ReevGenUiBlock(
            schema: {'type': 'button', 'label': 'Go', 'message': 'y' * 1500},
            labels: _en,
            onAction: sent.add,
          ),
        ),
      );
      // single button has no form wrapper: root is a button node
      await t.tap(find.text('Go'));
      await t.pumpAndSettle();
      await t.tap(find.widgetWithText(ReevButton, 'Send').last);
      await t.pumpAndSettle();
      expect(sent.single.length, ReevGenUiBlock.maxMessageLength);
    });
  });

  group('gen-ui goldens', () {
    for (final (tn, theme) in [
      ('light', ReevTheme.zaiLight()),
      ('dark', ReevTheme.zaiDark()),
    ]) {
      for (final (dn, dir, schema, labels, title) in [
        ('ltr', TextDirection.ltr, _formEn, _en, 'From Week planner'),
        ('rtl', TextDirection.rtl, _formAr, _ar, 'من مخطط الأسبوع'),
      ]) {
        for (final scale in [1.0, 2.0]) {
          testWidgets('gen-ui $tn $dn x$scale', (t) async {
            t.view.physicalSize = const Size(390, 1500);
            t.view.devicePixelRatio = 1;
            addTearDown(t.view.reset);
            await t.pumpWidget(
              _host(
                ReevGenUiBlock(
                  schema: schema,
                  labels: labels,
                  title: title,
                  onAction: (_) {},
                ),
                theme: theme,
                dir: dir,
                scale: scale,
              ),
            );
            await t.pump();
            expect(t.takeException(), isNull);
            await expectLater(
              find.byType(ReevGenUiBlock),
              matchesGoldenFile('goldens/genui_${tn}_${dn}_x$scale.png'),
            );
          });
        }
      }
    }
  });
}
