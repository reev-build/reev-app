import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_onboarding/reev_onboarding.dart';

Widget wrap(
  Widget child, {
  bool dark = true,
  Locale locale = const Locale('en'),
}) {
  return MaterialApp(
    theme: dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
    locale: locale,
    home: child,
  );
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  /// Desktop-class surface: the ported screens target desktop widths and the
  /// default 800x600 test surface pushes footer buttons off-screen.
  void useDesktopSurface(WidgetTester tester) {
    tester.view.physicalSize = const Size(1600, 1000);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
  }

  group('ReevWelcomeScreen', () {
    testWidgets('lists providers with z.ai first and region tags', (
      tester,
    ) async {
      useDesktopSurface(tester);
      await tester.pumpWidget(
        wrap(
          ReevWelcomeScreen(
            providers: const [
              ReevOAuthProvider(id: 'bigmodel', displayName: 'BigModel'),
              ReevOAuthProvider(id: 'zai', displayName: 'Z.ai'),
            ],
            status: ReevLoginStatus.idle,
            onStartLogin: (_) {},
            onCancelLogin: () {},
            onComplete: (_) {},
          ),
        ),
      );
      await tester.pumpAndSettle();
      final zai = find.text('Connect to Z.ai');
      final bigmodel = find.text('Connect to BigModel');
      expect(zai, findsOneWidget);
      expect(bigmodel, findsOneWidget);
      expect(
        tester.getTopLeft(zai).dy,
        lessThan(tester.getTopLeft(bigmodel).dy),
      );
      expect(find.text('Global'), findsOneWidget);
      expect(find.text('CN'), findsOneWidget);
    });

    testWidgets('use API key switches to the key form; empty key shows error', (
      tester,
    ) async {
      useDesktopSurface(tester);
      await tester.pumpWidget(
        wrap(
          ReevWelcomeScreen(
            providers: const [
              ReevOAuthProvider(id: 'zai', displayName: 'Z.ai'),
            ],
            status: ReevLoginStatus.idle,
            onStartLogin: (_) {},
            onCancelLogin: () {},
            onComplete: (_) {},
            onSaveApiKey: (_, __) async => null,
          ),
        ),
      );
      await tester.pumpAndSettle();
      await tester.tap(find.text('Use API key'));
      await tester.pumpAndSettle();
      expect(find.text('API Key'), findsOneWidget);
      expect(find.text('Enter API key'), findsOneWidget);
      // Continue is disabled while the field is empty.
      final continueButton = tester.widget<ReevButton>(
        find.widgetWithText(ReevButton, 'Continue'),
      );
      expect(continueButton.onPressed, isNull);
    });

    testWidgets('save success completes with apiKey reason', (tester) async {
      useDesktopSurface(tester);
      ReevLoginCompleteReason? reason;
      await tester.pumpWidget(
        wrap(
          ReevWelcomeScreen(
            providers: const [],
            status: ReevLoginStatus.idle,
            onStartLogin: (_) {},
            onCancelLogin: () {},
            onComplete: (r) => reason = r,
            onSaveApiKey: (_, __) async => null,
          ),
        ),
      );
      await tester.pumpAndSettle();
      await tester.tap(find.text('Use API key'));
      await tester.pumpAndSettle();
      await tester.enterText(find.byType(ReevTextField), 'sk-test-123');
      await tester.pumpAndSettle();
      await tester.tap(find.text('Continue'));
      await tester.pumpAndSettle();
      expect(reason, ReevLoginCompleteReason.apiKey);
    });

    testWidgets('a Save with nowhere to write the key is disabled, not a success',
        (tester) async {
      useDesktopSurface(tester);
      ReevLoginCompleteReason? reason;
      await tester.pumpWidget(
        wrap(
          ReevWelcomeScreen(
            providers: const [],
            status: ReevLoginStatus.idle,
            onStartLogin: (_) {},
            onCancelLogin: () {},
            onComplete: (r) => reason = r,
            // No onSaveApiKey: the form cannot store what the person types.
          ),
        ),
      );
      await tester.pumpAndSettle();
      await tester.tap(find.text('Use API key'));
      await tester.pumpAndSettle();
      await tester.enterText(find.byType(ReevTextField), 'sk-test-123');
      await tester.pumpAndSettle();
      // A full key field does not make Continue pressable when there is no
      // route for the key: reporting success here would discard it silently.
      final continueButton = tester.widget<ReevButton>(
        find.widgetWithText(ReevButton, 'Continue'),
      );
      expect(continueButton.onPressed, isNull);
      await tester.tap(find.text('Continue'));
      await tester.pumpAndSettle();
      expect(reason, isNull);
    });

    testWidgets('no sign-in in this build: the reference skip and nothing else',
        (tester) async {
      useDesktopSurface(tester);
      ReevLoginCompleteReason? reason;
      await tester.pumpWidget(
        wrap(
          ReevWelcomeScreen(
            providers: const [],
            status: ReevLoginStatus.idle,
            onStartLogin: (_) {},
            onCancelLogin: () {},
            onComplete: (r) => reason = r,
            signInAvailable: false,
          ),
        ),
      );
      await tester.pumpAndSettle();
      // No promise of providers "temporarily unavailable", no API-key form with
      // a Save that cannot work: the reference's own skip, recorded as skip.
      expect(find.text('Use API key'), findsNothing);
      expect(find.byType(ReevTextField), findsNothing);
      await tester.tap(find.text('Skip for now'));
      await tester.pumpAndSettle();
      expect(reason, ReevLoginCompleteReason.skip);
    });

    testWidgets('waiting state shows provider name and cancel', (tester) async {
      useDesktopSurface(tester);
      var cancelled = false;
      await tester.pumpWidget(
        wrap(
          ReevWelcomeScreen(
            providers: const [
              ReevOAuthProvider(id: 'zai', displayName: 'Z.ai'),
            ],
            status: ReevLoginStatus.waiting,
            pendingProviderId: 'zai',
            onStartLogin: (_) {},
            onCancelLogin: () => cancelled = true,
            onComplete: (_) {},
          ),
        ),
      );
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 100));
      expect(find.text('Waiting for Z.ai authentication...'), findsOneWidget);
      await tester.tap(find.text('Cancel'));
      expect(cancelled, isTrue);
    });

    testWidgets('error state shows retry and cancel', (tester) async {
      useDesktopSurface(tester);
      String? retried;
      await tester.pumpWidget(
        wrap(
          ReevWelcomeScreen(
            providers: const [
              ReevOAuthProvider(id: 'zai', displayName: 'Z.ai'),
            ],
            status: ReevLoginStatus.error,
            pendingProviderId: 'zai',
            errorText: 'network down',
            onStartLogin: (id) => retried = id,
            onCancelLogin: () {},
            onComplete: (_) {},
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.text('network down'), findsOneWidget);
      await tester.tap(find.text('Retry login'));
      expect(retried, 'zai');
    });
  });

  group('ReevOccupationOnboarding', () {
    testWidgets('walks the three steps and saves answers', (tester) async {
      useDesktopSurface(tester);
      ReevOnboardingAnswers? saved;
      var skipped = true;
      await tester.pumpWidget(
        wrap(
          ReevOccupationOnboarding(
            onSave: (answers, skip) async {
              saved = answers;
              skipped = skip;
              return true;
            },
            onClose: () {},
          ),
        ),
      );
      await tester.pumpAndSettle();

      // Step 0: default occupation is developer; continue to mode.
      expect(find.text('What do you do?'), findsOneWidget);
      await tester.tap(find.text('Next'));
      await tester.pumpAndSettle();

      // Step 1: pick office mode; memory+suggestions default on.
      expect(find.text('Choose your UI mode'), findsOneWidget);
      await tester.tap(find.text('Office mode'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Next'));
      await tester.pumpAndSettle();

      // Step 2: office mode shows the suggestions toggle.
      expect(find.text('Personalize your work assistant'), findsOneWidget);
      expect(find.text('Proactive suggestions'), findsOneWidget);
      await tester.tap(find.text('Get started'));
      await tester.pumpAndSettle();

      expect(saved, isNotNull);
      expect(skipped, isFalse);
      expect(saved!.occupation, ReevOccupation.developer);
      expect(saved!.mode, ReevInterfaceMode.office);
      expect(saved!.memory, isTrue);
      expect(saved!.suggestions, isTrue);
    });

    testWidgets('skip on step 0 clears the occupation answer', (tester) async {
      useDesktopSurface(tester);
      ReevOnboardingAnswers? saved;
      await tester.pumpWidget(
        wrap(
          ReevOccupationOnboarding(
            onSave: (answers, skip) async {
              saved = answers;
              return true;
            },
            onClose: () {},
          ),
        ),
      );
      await tester.pumpAndSettle();
      await tester.tap(find.text('Skip'));
      await tester.pumpAndSettle();
      // Now on step 1 (mode). Skip again -> step 2, mode null.
      expect(find.text('Choose your UI mode'), findsOneWidget);
      await tester.tap(find.text('Skip'));
      await tester.pumpAndSettle();
      expect(find.text('Personalize your work assistant'), findsOneWidget);
      // Coding-mode path hides proactive suggestions.
      expect(find.text('Proactive suggestions'), findsNothing);
      await tester.tap(find.text('Get started'));
      await tester.pumpAndSettle();
      expect(saved!.occupation, isNull);
      expect(saved!.mode, isNull);
    });

    testWidgets('save failure surfaces the inline error', (tester) async {
      useDesktopSurface(tester);
      await tester.pumpWidget(
        wrap(
          ReevOccupationOnboarding(
            onSave: (_, __) async => false,
            onClose: () {},
          ),
        ),
      );
      await tester.pumpAndSettle();
      await tester.tap(find.text('Next'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Next'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Get started'));
      await tester.pumpAndSettle();
      expect(find.text('Failed to save. Please try again.'), findsOneWidget);
    });
  });

  group('ReevMigrationOnboardingDialog', () {
    testWidgets(
      'welcome view opens the wizard; sessions step lists candidates',
      (tester) async {
        useDesktopSurface(tester);
        await tester.pumpWidget(
          wrap(
            const ReevMigrationOnboardingDialog(
              onStart: _noop,
              onFinish: _noop,
              onClose: _noop,
              candidates: [
                ReevWorkspaceCandidate(
                  workspacePath: '/home/a/project-one',
                  label: 'project-one',
                  sessionCount: 3,
                ),
                ReevWorkspaceCandidate(
                  workspacePath: '/home/a/project-two',
                  label: 'project-two',
                  sessionCount: 1,
                ),
              ],
            ),
          ),
        );
        await tester.pumpAndSettle();
        expect(find.text('First run setup'), findsOneWidget);
        await tester.tap(find.text('Migration Guide'));
        await tester.pumpAndSettle();
        expect(find.text('Sessions'), findsWidgets);
        expect(find.text('project-one'), findsOneWidget);
        expect(find.text('3 sessions'), findsOneWidget);
        // All workspaces start selected (web rule).
        expect(find.text('2 workspaces selected'), findsOneWidget);
      },
    );

    testWidgets('begin migration requires a selection', (tester) async {
      useDesktopSurface(tester);
      await tester.pumpWidget(
        wrap(
          const ReevMigrationOnboardingDialog(
            onStart: _noop,
            onFinish: _noop,
            onClose: _noop,
            candidates: [
              ReevWorkspaceCandidate(
                workspacePath: '/x',
                label: 'x',
                sessionCount: 1,
              ),
            ],
          ),
        ),
      );
      await tester.pumpAndSettle();
      await tester.tap(find.text('Migration Guide'));
      await tester.pumpAndSettle();
      // Clear selection, walk to the AGENTS.md step; Begin must be disabled.
      await tester.tap(find.text('Clear all'));
      await tester.pumpAndSettle();
      for (var i = 0; i < 4; i++) {
        await tester.tap(find.text('Continue'));
        await tester.pumpAndSettle();
      }
      final begin = tester.widget<ReevButton>(
        find.widgetWithText(ReevButton, 'Begin migration'),
      );
      expect(begin.onPressed, isNull);
    });

    testWidgets('finish step renders the summary cards', (tester) async {
      useDesktopSurface(tester);
      await tester.pumpWidget(
        wrap(
          ReevMigrationOnboardingDialog(
            onStart: _noop,
            onFinish: _noop,
            onClose: _noop,
            // A host with no import route passes nothing here and the wizard disables
            // Begin migration rather than lying about what pressing it does, so this
            // test has to supply the handler to reach the finish step at all.
            onBeginMigration: (_, __) {},
            candidates: [
              ReevWorkspaceCandidate(
                workspacePath: '/x',
                label: 'x',
                sessionCount: 2,
              ),
            ],
            execution: ReevMigrationExecution(
              finished: true,
              progress: 100,
              sessionImported: 5,
              sessionSkipped: 1,
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      await tester.tap(find.text('Migration Guide'));
      await tester.pumpAndSettle();
      for (var i = 0; i < 4; i++) {
        await tester.tap(find.text('Continue'));
        await tester.pumpAndSettle();
      }
      await tester.tap(find.text('Begin migration'));
      await tester.pumpAndSettle();
      expect(find.text('Migration complete'), findsOneWidget);
      expect(find.text('Session migration'), findsOneWidget);
      expect(find.text('AGENTS.md'), findsWidgets);
      expect(find.text('Start using Reev'), findsOneWidget);
    });
  });

  group('ReevCodingPlanEntryButton', () {
    testWidgets('gate loading disables, error retries, ready fires', (
      tester,
    ) async {
      var fired = 0;
      var retried = 0;
      await tester.pumpWidget(
        wrap(
          Column(
            children: [
              ReevCodingPlanEntryButton(
                label: 'Upgrade',
                status: ReevPurchaseGateStatus.loading,
                onPressed: () => fired++,
              ),
              ReevCodingPlanEntryButton(
                label: 'Upgrade',
                status: ReevPurchaseGateStatus.error,
                onPressed: () => fired++,
                onRetry: () => retried++,
              ),
              ReevCodingPlanEntryButton(
                label: 'Upgrade',
                status: ReevPurchaseGateStatus.ready,
                onPressed: () => fired++,
              ),
            ],
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.text('Loading plans…'), findsOneWidget);
      await tester.tap(find.text('Loading plans…'));
      expect(fired, 0);
      await tester.tap(find.text('Could not load plans. Retry'));
      expect(retried, 1);
      expect(fired, 0);
      await tester.tap(find.text('Upgrade'));
      expect(fired, 1);
    });

    testWidgets('shell shows the website fallback on load error', (
      tester,
    ) async {
      var opened = false;
      await tester.pumpWidget(
        wrap(
          ReevCodingPlanUpgradeDialogShell(
            onClose: () {},
            loadError: 'ERR_CONNECTION_FAILED',
            onOpenWebsite: () => opened = true,
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.text('Open website'), findsOneWidget);
      await tester.tap(find.text('Open website'));
      expect(opened, isTrue);
    });
  });
}

void _noop() {}
