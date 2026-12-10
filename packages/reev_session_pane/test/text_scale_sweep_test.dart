// Text-scale / high-contrast overflow sweep. Any RenderFlex overflow or build error
// surfaces as a test exception. Reusable pattern: copy sweep() into other packages.

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart' as tc;

import 'support/shipped_rows.dart';

// Overflows owned by other packages: flutter_math_fork formula line in the
// markdown renderer (transcript, x3) and ReevQuestionPanel in reev_design (x2+).
bool _knownOverflow(String screen, double scale) =>
    (screen == 'transcript' && scale >= 3) || (screen == 'question dock' && scale >= 2);

const _scales = [1.0, 1.5, 2.0, 3.0]; // 200% = WCAG 1.4.4 / Android max; 3.0 ~ iOS AX sizes

Widget _app(SessionPaneState st,
    {required bool rtl, required double scale, required bool hc, bool dark = false}) {
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
    locale: rtl ? const Locale('ar') : const Locale('en'),
    supportedLocales: const [Locale('en'), Locale('ar')],
    localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
    builder: (ctx, child) => MediaQuery(
      data: MediaQuery.of(ctx).copyWith(
          textScaler: TextScaler.linear(scale), highContrast: hc, boldText: hc),
      child: Directionality(
          textDirection: rtl ? TextDirection.rtl : TextDirection.ltr, child: child!),
    ),
    home: SessionPane(rowBuilder: shippedRowBuilder(), controller: FixtureController(st)),
  );
}

void main() {
  final screens = <String, SessionPaneState Function(bool rtl)>{
    'english/arabic transcript': (rtl) => rtl ? arabicFixture() : englishFixture(),
    'tools': (rtl) => toolsFixture(rtl: rtl),
    'tools running': (rtl) => toolsFixture(rtl: rtl, running: true),
    'states': (rtl) => statesFixture(rtl: rtl),
    'transcript': (rtl) => transcriptFixture(rtl: rtl),
    'question dock': (rtl) => SessionPaneState(
        title: 'q', modelLabel: 'm', question: rtl ? fixtureQuestionAr : fixtureQuestionEn),
    'permission dock': (rtl) => SessionPaneState(
          title: 'p', modelLabel: 'm',
          permission: PermissionPrompt('p1',
              subject: rtl ? 'ملف الإعدادات الطويل.dart' : 'a_very_long_settings_file_name.dart',
              detail: rtl ? 'lib/src/إعدادات' : 'lib/src/settings/deep/path',
              command: 'flutter test --coverage',
              options: [
                PermissionOption('yes', rtl ? 'نعم' : 'Yes'),
                PermissionOption('always', rtl ? 'نعم دائما لهذا المشروع' : 'Yes, always for this project'),
                PermissionOption('no', rtl ? 'لا' : 'No', destructive: true),
                PermissionOption('free', rtl ? 'أخبر النموذج بالبديل' : 'Tell the model what to do', freeText: true),
              ])),
    'queue + paused': (rtl) => SessionPaneState(
          title: 'q', modelLabel: 'm', queuePaused: true,
          rows: const [
            UserInputRow('u1', text: 'hello'),
            QueuedInputRow('q1', text: 'a long queued message that has to wrap onto several lines at large text sizes'),
            QueuedInputRow('q2', text: 'second'),
          ]),
  };
  for (final e in screens.entries) {
    for (final rtl in [false, true]) {
      for (final scale in _scales) {
        for (final hc in [false, true]) {
          testWidgets('${e.key} ${rtl ? 'rtl' : 'ltr'} x$scale ${hc ? 'highContrast' : 'normal'}', skip: _knownOverflow(e.key, scale), (t) async {
            t.view.physicalSize = const Size(412, 915); // phone, the tightest layout
            t.view.devicePixelRatio = 1.0;
            addTearDown(t.view.reset);
            await t.pumpWidget(_app(e.value(rtl), rtl: rtl, scale: scale, hc: hc));
            await t.pump(const Duration(milliseconds: 300));
            expect(t.takeException(), isNull);
            // An assertion about overflow cannot see content disappear. This
            // header was once made to pass every scale by drawing the status
            // word alone, with the tool name and the command gone, and the
            // sweep was green on that frame - so the sweep also says the header
            // still names the tool and still draws the name.
            final cards = t.widgetList<tc.ToolCard>(find.byType(tc.ToolCard)).toList();
            if (e.key == 'tools running') {
              expect(cards, isNotEmpty,
                  reason: 'this scene mounts tool cards at every scale');
            }
            for (final card in cards) {
              expect(card.spec.kindLabel.trim(), isNotEmpty,
                  reason: 'the header still names the tool at x$scale');
              expect(find.text(card.spec.kindLabel), findsWidgets,
                  reason: 'the kind label is drawn, not only held in the spec, '
                      'at x$scale');
            }
          });
        }
      }
    }
  }
}
