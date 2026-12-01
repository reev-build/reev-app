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

  for (final dark in [true, false]) {
    for (final rtl in [false, true]) {
      final tag = '${dark ? 'dark' : 'light'}_${rtl ? 'ar' : 'en'}';

      testWidgets('golden welcome $tag', (tester) async {
        tester.view.physicalSize = const Size(1280, 800);
        tester.view.devicePixelRatio = 1;
        addTearDown(tester.view.reset);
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
          matchesGoldenFile('goldens/welcome_$tag.png'),
        );
      });

      testWidgets('golden occupation role step $tag', (tester) async {
        tester.view.physicalSize = const Size(1440, 900);
        tester.view.devicePixelRatio = 1;
        addTearDown(tester.view.reset);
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
          matchesGoldenFile('goldens/occupation_role_$tag.png'),
        );
      });

      testWidgets('golden occupation preferences step $tag', (tester) async {
        tester.view.physicalSize = const Size(1440, 900);
        tester.view.devicePixelRatio = 1;
        addTearDown(tester.view.reset);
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
        final nextLabel = rtl ? 'التالي' : 'Next';
        final prefsTitle = rtl
            ? 'خصّص مساعد عملك'
            : 'Personalize your work assistant';
        await tester.ensureVisible(find.text(nextLabel));
        await tester.pump();
        await tester.tap(find.text(nextLabel));
        await tester.pump();
        await tester.ensureVisible(find.text(nextLabel));
        await tester.pump();
        await tester.tap(find.text(nextLabel));
        await tester.pump();
        // FAIL-1 guard: fail loudly unless step 2 is actually on screen.
        expect(find.text(prefsTitle), findsOneWidget);
        await tester.ensureVisible(find.text(prefsTitle));
        await tester.pump();
        await expectLater(
          find.byType(ReevOccupationOnboarding),
          matchesGoldenFile('goldens/occupation_prefs_$tag.png'),
        );
      });

      testWidgets('golden migration wizard sessions $tag', (tester) async {
        tester.view.physicalSize = const Size(1280, 800);
        tester.view.devicePixelRatio = 1;
        addTearDown(tester.view.reset);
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
        await tester.tap(find.text(rtl ? 'دليل النقل' : 'Migration Guide'));
        await tester.pump();
        await expectLater(
          find.byType(ReevMigrationOnboardingDialog),
          matchesGoldenFile('goldens/wizard_sessions_$tag.png'),
        );
      });

      testWidgets('golden purchase fallback $tag', (tester) async {
        tester.view.physicalSize = const Size(1280, 800);
        tester.view.devicePixelRatio = 1;
        addTearDown(tester.view.reset);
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
          matchesGoldenFile('goldens/purchase_fallback_$tag.png'),
        );
      });
    }
  }
}
