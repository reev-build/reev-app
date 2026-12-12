import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_app/screens/onboarding_gate.dart';
import 'package:reev_app/shell/connection.dart';
import 'package:reev_app/shell/connection_store.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_onboarding/reev_onboarding.dart';
import 'package:reev_state/reev_state.dart' show KvStore, MemoryKvStore, kvStoreProvider;

/// First run, in the reference's order: WelcomeScreen (Root.tsx:50), then
/// OccupationOnboarding (Root.tsx:72), then the app - the direct-connect form.
/// The gate hands control back to the widget it was given, and in the real app
/// that widget is the router, which is unchanged by this patch.
Widget host(KvStore kv, {Widget child = const Text('THE APP')}) =>
    ProviderScope(
      overrides: [kvStoreProvider.overrideWithValue(kv)],
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        home: Scaffold(body: OnboardingGate(child: child)),
      ),
    );

/// The migration dialog is the one step that does not fit a 390-wide phone: it
/// overflows by 251px there, which is a finding in its own right and not this
/// patch's to fix. Its own tests pump it on a desktop surface, so this one does
/// too, and the assertion here is about which step runs, not about layout.
Future<void> desktop(WidgetTester t) async {
  t.view.physicalSize = const Size(1600, 1000);
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
}

Future<void> phone(WidgetTester t) async {
  t.view.physicalSize = const Size(390, 844);
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
}

const _answers = ReevOnboardingAnswers(
  occupation: ReevOccupation.developer,
  mode: ReevInterfaceMode.coding,
  memory: false,
  suggestions: false,
  migration: false,
);

void main() {
  testWidgets('a fresh install lands on the welcome screen', (t) async {
    await phone(t);
    await t.pumpWidget(host(MemoryKvStore()));
    await t.pumpAndSettle();
    expect(find.byType(ReevWelcomeScreen), findsOneWidget);
    expect(find.text('THE APP'), findsNothing);
  });

  testWidgets('the welcome step leads to the occupation step, by its own buttons',
      (t) async {
    await phone(t);
    final kv = MemoryKvStore();
    await t.pumpWidget(host(kv));
    await t.pumpAndSettle();
    // The real path a person takes in a build with no sign-in: the reference's
    // own skip action, which it accepts as an answer ("skip").
    await t.tap(find.text('Skip for now'));
    await t.pumpAndSettle();
    expect(find.byType(ReevOccupationOnboarding), findsOneWidget);
    expect(find.byType(ReevWelcomeScreen), findsNothing);
    expect(kv.getItem(onboardingWelcomeKey), '1');
    expect(kv.getItem(onboardingWelcomeReasonKey), 'skip');
  });

  testWidgets('the welcome step offers no sign-in this build cannot perform',
      (t) async {
    await phone(t);
    await t.pumpWidget(host(MemoryKvStore()));
    await t.pumpAndSettle();
    // No provider warning about a temporary outage, no API-key form with a Save
    // that has nowhere to write: the one action is the reference's own skip.
    expect(find.text('Use API key'), findsNothing);
    expect(find.text('Skip for now'), findsOneWidget);
    expect(find.byType(TextField), findsNothing);
  });

  testWidgets('a legacy install that finished the old dialog is not asked again',
      (t) async {
    await phone(t);
    final kv = MemoryKvStore()..setItem(onboardingDoneKey, '1');
    await t.pumpWidget(host(kv));
    await t.pumpAndSettle();
    // The latch the migration dialog has written since it shipped. He installs
    // over a configured app, so this is the shape that reaches his phone.
    expect(find.text('THE APP'), findsOneWidget);
    expect(find.byType(ReevWelcomeScreen), findsNothing);
    expect(kv.getItem(onboardingWelcomeKey), '1');
  });

  testWidgets('an install with a saved host is configured, latch or not',
      (t) async {
    await phone(t);
    final kv = MemoryKvStore();
    ConnectionRepository(kv).save(HubConnection(
      uri: Uri.parse('ws://h:1'),
      token: 'tok',
      clientId: 'app-1',
    ));
    await t.pumpWidget(host(kv));
    await t.pumpAndSettle();
    expect(find.text('THE APP'), findsOneWidget);
    expect(find.byType(ReevWelcomeScreen), findsNothing);
  });

  testWidgets('the occupation step hands over to the app', (t) async {
    await phone(t);
    final kv = MemoryKvStore();
    await t.pumpWidget(host(kv));
    await t.pumpAndSettle();
    t.widget<ReevWelcomeScreen>(find.byType(ReevWelcomeScreen))
        .onComplete(ReevLoginCompleteReason.skip);
    await t.pumpAndSettle();
    final occupation =
        t.widget<ReevOccupationOnboarding>(find.byType(ReevOccupationOnboarding));
    expect(await occupation.onSave(_answers, false), isTrue);
    await t.pumpAndSettle();
    // The gate is done: the child - the router, and so the connect form - draws.
    expect(find.text('THE APP'), findsOneWidget);
    expect(find.byType(ReevOccupationOnboarding), findsNothing);
    expect(kv.getItem(onboardingOccupationValueKey), 'developer');
  });

  testWidgets('an install that answered everything goes straight to the app',
      (t) async {
    await phone(t);
    final kv = MemoryKvStore();
    kv.setItem(onboardingWelcomeKey, '1');
    kv.setItem(onboardingOccupationKey, '1');
    kv.setItem(onboardingDoneKey, '1');
    await t.pumpWidget(host(kv));
    await t.pumpAndSettle();
    expect(find.text('THE APP'), findsOneWidget);
    expect(find.byType(ReevWelcomeScreen), findsNothing);
  });

  testWidgets('the migration dialog runs only for the person who asked for it',
      (t) async {
    await desktop(t);
    final kv = MemoryKvStore();
    kv.setItem(onboardingWelcomeKey, '1');
    await t.pumpWidget(host(kv));
    await t.pumpAndSettle();
    // Answers that asked for a migration: the dialog this gate has always
    // hosted is the last step, over the app rather than instead of it.
    final occupation =
        t.widget<ReevOccupationOnboarding>(find.byType(ReevOccupationOnboarding));
    await occupation.onSave(
      const ReevOnboardingAnswers(
        occupation: ReevOccupation.developer,
        mode: ReevInterfaceMode.coding,
        memory: true,
        suggestions: true,
        migration: true,
      ),
      false,
    );
    await t.pumpAndSettle();
    expect(find.byType(ReevMigrationOnboardingDialog), findsOneWidget);
    expect(kv.getItem(onboardingWantsMigrationKey), '1');
    expect(kv.getItem(onboardingDoneKey), isNull);
  });

  testWidgets('answers that did not ask for a migration skip the dialog',
      (t) async {
    await phone(t);
    final kv = MemoryKvStore();
    kv.setItem(onboardingWelcomeKey, '1');
    await t.pumpWidget(host(kv));
    await t.pumpAndSettle();
    final occupation =
        t.widget<ReevOccupationOnboarding>(find.byType(ReevOccupationOnboarding));
    await occupation.onSave(_answers, false);
    await t.pumpAndSettle();
    expect(find.byType(ReevMigrationOnboardingDialog), findsNothing);
    expect(find.text('THE APP'), findsOneWidget);
    expect(kv.getItem(onboardingWantsMigrationKey), '0');
  });
}
