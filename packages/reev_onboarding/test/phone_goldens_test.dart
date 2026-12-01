import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_onboarding/reev_onboarding.dart';

Widget wrap(Widget child, {required bool dark, required bool rtl}) {
  // RTL is driven explicitly: material_ui is a full Material fork whose
  // widgets resolve only its own localizations, so the ar locale path is
  // replaced by Directionality + the Arabic strings scope. This still
  // exercises RTL layout, Arabic strings and the Arabic fonts.
  final effective = rtl
      ? Directionality(
          textDirection: TextDirection.rtl,
          child: ReevOnboardingStringsScope(
            strings: const ReevOnboardingStringsAr(),
            child: child,
          ),
        )
      : child;
  return MaterialApp(
    theme: dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
    home: effective,
  );
}

void main() {
  const providers = [
    ReevOAuthProvider(id: 'zai', displayName: 'Z.ai'),
    ReevOAuthProvider(id: 'bigmodel', displayName: 'BigModel'),
  ];
  const candidates = [
    ReevWorkspaceCandidate(
      workspacePath: '/home/user/projects/reev-app',
      label: 'reev-app',
      sessionCount: 12,
    ),
    ReevWorkspaceCandidate(
      workspacePath: '/home/user/projects/notes',
      label: 'notes',
      sessionCount: 2,
    ),
  ];
  const sizes = {
    '390x844': Size(390, 844),
    '412x915': Size(412, 915),
    '430x932': Size(430, 932),
  };

  for (final e in sizes.entries) {
    for (final dark in [true, false]) {
      for (final rtl in [false, true]) {
        if (!dark && e.key != '390x844') continue;
        final tag = '${e.key}_${dark ? 'dark' : 'light'}_${rtl ? 'ar' : 'en'}';
        void phone(WidgetTester t) {
          t.view.physicalSize = e.value * 2;
          t.view.devicePixelRatio = 2;
          addTearDown(t.view.reset);
        }

        testWidgets('phone welcome $tag', (tester) async {
          phone(tester);
          await tester.pumpWidget(
            wrap(
              ReevWelcomeScreen(
                providers: providers,
                status: ReevLoginStatus.idle,
                onStartLogin: (_) {},
                onCancelLogin: () {},
                onComplete: (_) {},
              ),
              dark: dark,
              rtl: rtl,
            ),
          );
          await tester.pump();
          await expectLater(
            find.byType(ReevWelcomeScreen),
            matchesGoldenFile('goldens/phone_welcome_$tag.png'),
          );
        });

        testWidgets('phone occupation role $tag', (tester) async {
          phone(tester);
          await tester.pumpWidget(
            wrap(
              ReevOccupationOnboarding(
                onSave: (_, __) async => true,
                onClose: () {},
              ),
              dark: dark,
              rtl: rtl,
            ),
          );
          await tester.pump();
          await expectLater(
            find.byType(ReevOccupationOnboarding),
            matchesGoldenFile('goldens/phone_occupation_role_$tag.png'),
          );
        });

        testWidgets('phone occupation role scrolled $tag', (tester) async {
          phone(tester);
          await tester.pumpWidget(
            wrap(
              ReevOccupationOnboarding(
                onSave: (_, __) async => true,
                onClose: () {},
              ),
              dark: dark,
              rtl: rtl,
            ),
          );
          await tester.pump();
          final cta = rtl ? '\u0627\u0644\u062a\u0627\u0644\u064a' : 'Next';
          await tester.ensureVisible(find.text(cta));
          await tester.pump();
          // CTA must be fully inside the viewport after scrolling.
          final r = tester.getRect(find.text(cta));
          expect(r.bottom, lessThanOrEqualTo(e.value.height));
          expect(r.top, greaterThanOrEqualTo(0));
          await expectLater(
            find.byType(ReevOccupationOnboarding),
            matchesGoldenFile(
              'goldens/phone_occupation_role_scrolled_$tag.png',
            ),
          );
        });

        testWidgets('phone occupation prefs $tag', (tester) async {
          phone(tester);
          await tester.pumpWidget(
            wrap(
              ReevOccupationOnboarding(
                onSave: (_, __) async => true,
                onClose: () {},
                initialMode: ReevInterfaceMode.office,
                initialMemory: true,
                initialSuggestions: true,
              ),
              dark: dark,
              rtl: rtl,
            ),
          );
          await tester.pump();
          final next = rtl ? '\u0627\u0644\u062a\u0627\u0644\u064a' : 'Next';
          final title = rtl
              ? '\u062e\u0635\u0651\u0635 \u0645\u0633\u0627\u0639\u062f \u0639\u0645\u0644\u0643'
              : 'Personalize your work assistant';
          for (var i = 0; i < 2; i++) {
            await tester.ensureVisible(find.text(next));
            await tester.pump();
            await tester.tap(find.text(next));
            await tester.pump();
          }
          expect(find.text(title), findsOneWidget);
          await expectLater(
            find.byType(ReevOccupationOnboarding),
            matchesGoldenFile('goldens/phone_occupation_prefs_$tag.png'),
          );
        });

        testWidgets('phone wizard sessions $tag', (tester) async {
          phone(tester);
          await tester.pumpWidget(
            wrap(
              ReevMigrationOnboardingDialog(
                onStart: () {},
                onFinish: () {},
                onClose: () {},
                candidates: candidates,
              ),
              dark: dark,
              rtl: rtl,
            ),
          );
          await tester.pump();
          await tester.tap(
            find.text(
              rtl
                  ? '\u062f\u0644\u064a\u0644 \u0627\u0644\u0646\u0642\u0644'
                  : 'Migration Guide',
            ),
          );
          await tester.pump();
          await expectLater(
            find.byType(ReevMigrationOnboardingDialog),
            matchesGoldenFile('goldens/phone_wizard_sessions_$tag.png'),
          );
        });

        testWidgets('phone purchase fallback $tag', (tester) async {
          phone(tester);
          await tester.pumpWidget(
            wrap(
              Scaffold(
                body: Center(
                  child: ReevCodingPlanUpgradeDialogShell(
                    onClose: () {},
                    loadError: 'ERR_CONNECTION_FAILED',
                    onOpenWebsite: () {},
                  ),
                ),
              ),
              dark: dark,
              rtl: rtl,
            ),
          );
          await tester.pump();
          await expectLater(
            find.byType(ReevCodingPlanUpgradeDialogShell),
            matchesGoldenFile('goldens/phone_purchase_fallback_$tag.png'),
          );
        });
      }
    }
  }
}
