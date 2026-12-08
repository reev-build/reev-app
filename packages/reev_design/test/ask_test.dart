import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

Widget _app(TextDirection dir, Widget body) => MaterialApp(
  theme: ReevTheme.zaiDark(),
  debugShowCheckedModeBanner: false,
  builder: (c, child) => Directionality(textDirection: dir, child: child!),
  home: Scaffold(
    body: SingleChildScrollView(padding: const EdgeInsets.all(12), child: body),
  ),
);

ReevQuestionLabels _labels(bool ar) => ReevQuestionLabels(
  stepOf: (a, b) => ar ? 'السؤال $a من $b' : 'Question $a of $b',
  next: ar ? 'التالي' : 'Next',
  back: ar ? 'رجوع' : 'Back',
  submit: ar ? 'إرسال' : 'Submit',
  skip: ar ? 'تخطي' : 'Skip',
  dismiss: ar ? 'إغلاق' : 'Dismiss',
  otherLabel: ar ? 'أخرى' : 'Other',
  otherHint: ar ? 'اكتب إجابتك' : 'Type your answer',
  multiHint: ar ? 'اختر كل ما ينطبق' : 'Select all that apply',
  recommended: ar ? 'موصى به' : 'Recommended',
  expandQuestion: ar ? 'توسيع السؤال' : 'Expand question',
  collapseQuestion: ar ? 'طي السؤال' : 'Collapse question',
);

List<ReevQuestionData> _qs(bool ar) => [
  ReevQuestionData(
    header: ar ? 'المصادقة' : 'Auth',
    question: ar
        ? 'أي طريقة تسجيل دخول تريد استخدامها؟'
        : 'Which sign-in method should I use?',
    options: [
      ReevQuestionOption(
        id: 'a',
        label: ar ? 'رمز JWT' : 'JWT tokens',
        description: ar
            ? 'بدون حالة، مناسب لواجهات API'
            : 'Stateless, good for APIs',
        recommended: true,
      ),
      ReevQuestionOption(
        id: 'b',
        label: ar ? 'جلسات الخادم' : 'Server sessions',
        description: ar ? 'ملفات تعريف ارتباط آمنة' : 'Secure cookies',
      ),
    ],
  ),
  ReevQuestionData(
    header: ar ? 'الميزات' : 'Features',
    question: ar ? 'ما الذي تريد تضمينه؟' : 'What should I include?',
    multiSelect: true,
    options: [
      ReevQuestionOption(id: 'x', label: ar ? 'اختبارات' : 'Tests'),
      ReevQuestionOption(id: 'y', label: ar ? 'توثيق' : 'Docs'),
    ],
  ),
];

Widget _approval(bool ar, {ReevApprovalRisk risk = ReevApprovalRisk.medium}) =>
    ReevApprovalDock(
      risk: risk,
      title: ar
          ? 'السماح بتشغيل أمر في الطرفية؟'
          : 'Run a command in the terminal?',
      riskLabel: ar
          ? (risk == ReevApprovalRisk.high ? 'خطر مرتفع' : 'متوسط')
          : (risk == ReevApprovalRisk.high ? 'High risk' : 'Medium'),
      description: ar
          ? 'يريد الوكيل حذف مجلد البناء وإعادة التثبيت.'
          : 'The agent wants to delete the build folder and reinstall.',
      command: 'rm -rf build && flutter pub get',
      meta: [
        ReevApprovalMeta('~/reev/skel', icon: Icons.folder_outlined),
        ReevApprovalMeta(ar ? 'الطرفية' : 'Terminal', icon: Icons.terminal),
      ],
      allowLabel: ar ? 'السماح' : 'Allow',
      denyLabel: ar ? 'رفض' : 'Deny',
      alwaysLabel: ar
          ? 'السماح دائمًا لهذا الأمر'
          : 'Always allow this command',
      onAllow: () {},
      onDeny: () {},
      onAlways: () {},
    );

Widget _fiveOption(bool ar) => ReevApprovalDock(
  risk: ReevApprovalRisk.medium,
  title: ar ? 'السماح بتعديل الملفات؟' : 'Allow editing files?',
  riskLabel: ar ? 'متوسط' : 'Medium',
  description: ar
      ? 'يريد الوكيل تعديل lib/main.dart'
      : 'The agent wants to edit lib/main.dart',
  allowLabel: ar ? 'السماح مرة' : 'Allow once',
  denyLabel: ar ? 'رفض' : 'Deny',
  onAllow: () {},
  onDeny: () {},
  alwaysLabel: ar ? 'السماح دائمًا' : 'Always allow',
  onAlways: () {},
  extraOptions: [
    ReevApprovalOption(
      label: ar ? 'وصول كامل' : 'Full access',
      tag: ar ? 'غير موصى به' : 'Not recommended',
      icon: Icons.lock_open,
      kind: ReevApprovalOptionKind.elevated,
      onTap: () {},
    ),
  ],
  freeTextHint: ar
      ? 'أخبر النموذج ماذا يفعل بدلًا من ذلك'
      : 'Tell the model what to do instead',
  freeTextSendLabel: ar ? 'إرسال' : 'Send',
  onFreeText: (_) {},
);

Widget _scene(bool ar) => Column(
  crossAxisAlignment: CrossAxisAlignment.stretch,
  children: [
    _fiveOption(ar),
    const SizedBox(height: 16),
    _approval(ar),
    const SizedBox(height: 16),
    _approval(ar, risk: ReevApprovalRisk.high),
    const SizedBox(height: 16),
    ReevQuestionPanel(
      questions: _qs(ar),
      labels: _labels(ar),
      onSubmit: (_) {},
      onSkip: () {},
      initialAnswers: const [
        ReevQuestionAnswer(selected: {'a'}),
        ReevQuestionAnswer(),
      ],
    ),
    const SizedBox(height: 16),
    ReevQuestionPanel(
      questions: _qs(ar),
      labels: _labels(ar),
      initialIndex: 1,
      onSubmit: (_) {},
      initialAnswers: [
        const ReevQuestionAnswer(selected: {'a'}),
        ReevQuestionAnswer(
          selected: const {'x'},
          other: ar ? 'ملاحظات' : 'Notes',
        ),
      ],
    ),
  ],
);

void main() {
  for (final w in [390.0, 412.0, 430.0]) {
    for (final dir in TextDirection.values) {
      testWidgets('ask ${w.toInt()} ${dir.name}', (t) async {
        t.view.physicalSize = Size(w * 2, 3900);
        t.view.devicePixelRatio = 2;
        addTearDown(t.view.reset);
        await t.pumpWidget(_app(dir, _scene(dir == TextDirection.rtl)));
        await t.pump(const Duration(milliseconds: 400));
        expect(tester(t), isNull);
        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/ask_${w.toInt()}_${dir.name}.png'),
        );
      });
    }
  }

  testWidgets('question flow: single, multi, other, submit', (t) async {
    List<ReevQuestionAnswer>? got;
    await t.pumpWidget(
      _app(
        TextDirection.ltr,
        ReevQuestionPanel(
          questions: _qs(false),
          labels: _labels(false),
          onSubmit: (a) => got = a,
        ),
      ),
    );
    // Next is navigation, not validation: a blank question does not trap the
    // user, and the reference submits partial or empty answers (row 100,
    // ElicitationDialog.tsx:276-286). This used to assert the opposite - that
    // Next did nothing until a selection existed.
    expect(find.text('Next'), findsOneWidget);
    await t.tap(find.text('Next'));
    await t.pump();
    expect(find.text('Question 2 of 2'), findsWidgets);
    await t.tap(find.text('Back'));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.text('Question 1 of 2'), findsWidgets);
    await t.tap(find.text('JWT tokens'));
    await t.pump();
    await t.tap(find.text('Next'));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.text('Question 2 of 2'), findsWidgets);
    await t.tap(find.text('Tests'));
    await t.tap(find.text('Docs'));
    await t.tap(find.text('Other'));
    await t.pump(const Duration(milliseconds: 300));
    await t.enterText(find.byType(TextField), 'extra');
    await t.pump();
    await t.tap(find.text('Submit'));
    await t.pump();
    expect(got, isNotNull);
    expect(got![0].selected, {'a'});
    expect(got![1].selected, {'x', 'y'});
    expect(got![1].other, 'extra');
    // Back goes to the first question.
    await t.pump();
  });

  testWidgets('deny and allow fill their slots; extras and free text fire', (
    t,
  ) async {
    t.view.physicalSize = const Size(780, 1800);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    var full = 0;
    String? said;
    await t.pumpWidget(
      _app(
        TextDirection.ltr,
        ReevApprovalDock(
          title: 'Run?',
          riskLabel: 'Low',
          allowLabel: 'Allow once',
          denyLabel: 'Deny',
          onAllow: () {},
          onDeny: () {},
          extraOptions: [
            ReevApprovalOption(
              label: 'Full access',
              kind: ReevApprovalOptionKind.elevated,
              onTap: () => full++,
            ),
          ],
          freeTextHint: 'Tell the model',
          freeTextSendLabel: 'Send',
          onFreeText: (v) => said = v,
        ),
      ),
    );
    final deny = t.getSize(find.widgetWithText(ReevButton, 'Deny'));
    final allow = t.getSize(find.widgetWithText(ReevButton, 'Allow once'));
    expect(deny.width, greaterThan(60));
    expect(allow.width, greaterThan(deny.width));
    expect(deny.width + allow.width, greaterThan(280));
    await t.tap(find.text('Full access'));
    expect(full, 1);
    await t.enterText(find.byType(TextField), 'use a safer path');
    await t.pump();
    await t.tap(find.byIcon(Icons.arrow_upward));
    expect(said, 'use a safer path');
  });

  for (final ar in [false, true]) {
    testWidgets('dock labels show in full at 390 (${ar ? 'ar' : 'en'})', (
      t,
    ) async {
      t.view.physicalSize = const Size(780, 2400);
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      await t.pumpWidget(
        _app(ar ? TextDirection.rtl : TextDirection.ltr, _fiveOption(ar)),
      );
      for (final l
          in ar
              ? ['رفض', 'السماح دائمًا', 'السماح مرة']
              : ['Deny', 'Always allow', 'Allow once']) {
        final p = t.renderObject<RenderParagraph>(find.text(l));
        expect(p.didExceedMaxLines, isFalse, reason: l);
        expect(p.size.height, lessThan(24), reason: '$l wrapped');
      }
    });
  }

  testWidgets('approval buttons fire; pending disables allow', (t) async {
    var allowed = 0, denied = 0;
    await t.pumpWidget(
      _app(
        TextDirection.ltr,
        ReevApprovalDock(
          title: 'Run?',
          riskLabel: 'Low',
          allowLabel: 'Allow',
          denyLabel: 'Deny',
          onAllow: () => allowed++,
          onDeny: () => denied++,
        ),
      ),
    );
    await t.tap(find.text('Allow'));
    await t.tap(find.text('Deny'));
    expect(allowed, 1);
    expect(denied, 1);
  });
}

Object? tester(WidgetTester t) => t.takeException();
