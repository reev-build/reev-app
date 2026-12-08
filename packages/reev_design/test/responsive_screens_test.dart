import 'dart:ui' show DisplayFeature, DisplayFeatureState, DisplayFeatureType;

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

// Responsive pass: the three main screens (session/chat, settings/appearance,
// onboarding/ask) at tablet and foldable sizes with large font scales
// (1.5x, 2.0), LTR and RTL. Asserts no overflow and pins goldens.

const _hinge = DisplayFeature(
  bounds: Rect.fromLTWH(336, 0, 24, 841),
  type: DisplayFeatureType.hinge,
  state: DisplayFeatureState.postureHalfOpened,
);

const _configs = <String, (Size, double, List<DisplayFeature>)>{
  'tablet_x1.5': (Size(800, 1280), 1.5, []),
  'fold_x2.0': (Size(696, 841), 2.0, [_hinge]),
};

Widget _app(
  Widget home, {
  required TextDirection dir,
  required double scale,
  List<DisplayFeature> features = const [],
}) {
  return MaterialApp(
    theme: ReevTheme.zaiDark(),
    debugShowCheckedModeBanner: false,
    builder: (context, child) => MediaQuery(
      data: MediaQuery.of(context).copyWith(
        textScaler: TextScaler.linear(scale),
        disableAnimations: true,
        displayFeatures: features,
      ),
      child: Directionality(textDirection: dir, child: child!),
    ),
    home: home,
  );
}

void _view(WidgetTester t, Size s) {
  t.view.physicalSize = s * 2;
  t.view.devicePixelRatio = 2;
  addTearDown(t.view.reset);
}

// ---- session / chat ----

Widget _chatScreen(bool ar) {
  String t(String en, String a) => ar ? a : en;
  return Scaffold(
    body: Stack(
      children: [
        ReevSafeSides(
          child: ReevReadableWidth(
            child: Column(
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
                          ReevChip(
                            kind: ReevChipKind.file,
                            label: 'login.dart',
                          ),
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
                  padding: const EdgeInsets.all(ReevSpacing.s3),
                  child: ReevComposer(
                    controller: ReevComposerController(),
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
          ),
        ),
        const ReevGlassHeader(title: Text('REEV')),
      ],
    ),
  );
}

// ---- settings / appearance ----

ReevAppearanceLabels _appearanceLabels(bool ar) => ReevAppearanceLabels(
  title: ar ? 'المظهر' : 'Appearance',
  theme: ar ? 'السمة' : 'Theme',
  dark: ar ? 'داكنة' : 'Dark',
  light: ar ? 'فاتحة' : 'Light',
  highContrast: ar ? 'تباين عالٍ' : 'High contrast',
  highContrastHint: ar
      ? 'ألوان وحدود أوضح لسهولة القراءة'
      : 'Stronger colors and borders for easier reading',
  fontSize: ar ? 'حجم الخط' : 'Font size',
  fontSizeHint: ar
      ? 'يُضاف إلى حجم الخط في النظام'
      : 'Applied on top of the system font size',
  density: ar ? 'الكثافة' : 'Density',
  compact: ar ? 'مضغوطة' : 'Compact',
  comfortable: ar ? 'مريحة' : 'Comfortable',
  spacious: ar ? 'واسعة' : 'Spacious',
  preview: ar ? 'معاينة' : 'Preview',
  previewUser: ar ? 'اصلح الاختبار الفاشل' : 'Fix the failing test',
  previewReply: ar
      ? 'عدّلت الملف config.json وجميع الاختبارات تنجح الآن.'
      : 'Updated config.json and all tests pass now.',
  selected: ar ? 'محدد' : 'Selected',
  themeName: (s) => s.name(ar),
);

Widget _appearanceScreen(bool ar) => Scaffold(
  body: ReevSafeSides(
    child: ReevReadableWidth(
      child: ReevAppearanceScreen(
        value: const ReevAppearance(themeId: 'zai-dark'),
        onChanged: (_) {},
        labels: _appearanceLabels(ar),
      ),
    ),
  ),
);

// ---- onboarding / ask ----

ReevQuestionLabels _questionLabels(bool ar) => ReevQuestionLabels(
  stepOf: (a, b) => ar ? 'السؤال $a من $b' : 'Question $a of $b',
  next: ar ? 'التالي' : 'Next',
  back: ar ? 'رجوع' : 'Back',
  submit: ar ? 'إرسال' : 'Submit',
  dismiss: ar ? 'إغلاق' : 'Dismiss',
  skip: ar ? 'تخطي' : 'Skip',
  otherLabel: ar ? 'أخرى...' : 'Other...',
  otherHint: ar ? 'اكتب إجابتك...' : 'Type your answer...',
  multiHint: ar ? 'اختر كل ما ينطبق' : 'Select all that apply',
  recommended: ar ? 'موصى به' : 'Recommended',
  expandQuestion: ar ? 'توسيع السؤال' : 'Expand question',
  collapseQuestion: ar ? 'طي السؤال' : 'Collapse question',
);

Widget _askScreen(bool ar) => Scaffold(
  body: ReevSafeSides(
    child: ReevReadableWidth(
      child: SingleChildScrollView(
        padding: const EdgeInsets.all(ReevSpacing.s3),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            ReevQuestionPanel(
              questions: [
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
                      description: ar
                          ? 'ملفات تعريف ارتباط آمنة'
                          : 'Secure cookies',
                    ),
                  ],
                ),
              ],
              labels: _questionLabels(ar),
              onSubmit: (_) {},
              onSkip: () {},
            ),
            const SizedBox(height: ReevSpacing.s4),
            ReevApprovalDock(
              risk: ReevApprovalRisk.medium,
              title: ar
                  ? 'السماح بتشغيل أمر في الطرفية؟'
                  : 'Run a command in the terminal?',
              riskLabel: ar ? 'متوسط' : 'Medium',
              description: ar
                  ? 'يريد الوكيل حذف مجلد البناء وإعادة التثبيت.'
                  : 'The agent wants to delete the build folder and reinstall.',
              command: 'rm -rf build && flutter pub get',
              meta: [
                ReevApprovalMeta('~/reev/skel', icon: Icons.folder_outlined),
                ReevApprovalMeta(
                  ar ? 'الطرفية' : 'Terminal',
                  icon: Icons.terminal,
                ),
              ],
              allowLabel: ar ? 'السماح' : 'Allow',
              denyLabel: ar ? 'رفض' : 'Deny',
              alwaysLabel: ar
                  ? 'السماح دائمًا لهذا الأمر'
                  : 'Always allow this command',
              onAllow: () {},
              onDeny: () {},
              onAlways: () {},
            ),
          ],
        ),
      ),
    ),
  ),
);

void main() {
  final screens = <String, Widget Function(bool ar)>{
    'chat': _chatScreen,
    'appearance': _appearanceScreen,
    'ask': _askScreen,
  };

  screens.forEach((screen, build) {
    _configs.forEach((config, c) {
      for (final dir in TextDirection.values) {
        testWidgets('resp $screen $config ${dir.name}', (t) async {
          final (size, scale, features) = c;
          _view(t, size);
          final ar = dir == TextDirection.rtl;
          await t.pumpWidget(
            _app(build(ar), dir: dir, scale: scale, features: features),
          );
          await t.pump(const Duration(milliseconds: 400));
          expect(t.takeException(), isNull);
          await expectLater(
            find.byType(MaterialApp),
            matchesGoldenFile(
              'goldens/resp_${screen}_${config}_${dir.name}.png',
            ),
          );
        });
      }
    });
  });
}
