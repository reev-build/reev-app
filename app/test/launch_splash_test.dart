import 'dart:async';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/launch.dart';
import 'package:reev_app/shell/connection_store.dart';
import 'package:reev_state/reev_state.dart' show MemoryKvStore;

/// The splash exists because a cold start used to paint nothing until the
/// embedded hub answered (the runtime channel waits up to 20 s). These tests
/// pin the ordering - a frame first, the hub after - and that the splash says
/// where the launch actually is.
void main() {
  LaunchReady ready() =>
      LaunchReady(repo: ConnectionRepository(MemoryKvStore(), embeddedLocal: false));

  Widget app(LaunchReady r) => Directionality(
      textDirection: TextDirection.ltr,
      child: Text('app ${r.connection == null}'));

  /// One pump is the first frame; the second lets the localizations delegate
  /// resolve so the splash text is there. Never pumpAndSettle: the splash has
  /// a 250 ms elapsed ticker that never stops while it is on screen.
  Future<void> mount(WidgetTester t, Widget w) async {
    await t.pumpWidget(w);
    await t.pump();
  }

  testWidgets('the first frame paints while the hub is still starting',
      (t) async {
    final boot = Completer<LaunchReady>();
    var booted = 0;
    await mount(
        t,
        ReevLaunch(
          boot: (_) {
            booted++;
            return boot.future;
          },
          readyBuilder: app,
        ));
    expect(find.byType(LaunchSplash), findsOneWidget);
    expect(find.text('app true'), findsNothing);
    expect(booted, 1, reason: 'the boot started without blocking the frame');
  });

  testWidgets('the splash reports the step the launch is on', (t) async {
    final boot = Completer<LaunchReady>();
    void Function(LaunchPhase)? report;
    await mount(
        t,
        ReevLaunch(
          boot: (onPhase) {
            report = onPhase;
            return boot.future;
          },
          readyBuilder: app,
        ));
    expect(find.text('Preparing local data'), findsOneWidget);
    report!(LaunchPhase.startingServices);
    await t.pump();
    expect(find.text('Starting Reev'), findsOneWidget);
    expect(find.text('Preparing local data'), findsNothing);
  });

  testWidgets('a failed start shows the reason and a retry that re-runs it',
      (t) async {
    var attempts = 0;
    await mount(
        t,
        ReevLaunch(
          boot: (_) async {
            attempts++;
            throw StateError('hub did not become ready within 20s');
          },
          readyBuilder: app,
        ));
    await t.pump();
    expect(find.text('Startup preparation failed'), findsOneWidget);
    expect(find.textContaining('hub did not become ready'), findsOneWidget);
    expect(find.text('app true'), findsNothing);
    await t.tap(find.text('Retry'));
    await t.pump();
    expect(attempts, 2, reason: 'retry re-runs the boot');
  });

  testWidgets('a ready launch hands over to the app', (t) async {
    final boot = Completer<LaunchReady>();
    await mount(t,
        ReevLaunch(boot: (_) => boot.future, readyBuilder: app));
    expect(find.byType(LaunchSplash), findsOneWidget);
    boot.complete(ready());
    await t.pump();
    expect(find.text('app true'), findsOneWidget);
    expect(find.byType(LaunchSplash), findsNothing);
  });

  testWidgets('ordering: the frame no longer waits for a slow hub', (t) async {
    // A hub that answers only after 600 ms of simulated time. Under the old
    // ordering main() awaited it before runApp, so no frame could exist before
    // it finished; under the new one the frame is painted at t=0.
    final boot = Completer<LaunchReady>();
    final clock = Stopwatch()..start();
    await t.pumpWidget(ReevLaunch(boot: (_) => boot.future, readyBuilder: app));
    final firstFrame = clock.elapsed;
    // Printed so the number is in the test log, not just in an assertion.
    // ignore: avoid_print
    print('harness: first frame after ${firstFrame.inMicroseconds} us, '
        'hub still unstarted');
    await t.pump();
    expect(find.byType(LaunchSplash), findsOneWidget);
    await t.pump(const Duration(milliseconds: 600));
    expect(find.text('app true'), findsNothing,
        reason: 'the hub is still starting; the frame did not wait for it');
    boot.complete(ready());
    await t.pump();
    await t.pump();
    expect(find.text('app true'), findsOneWidget);
    // Real elapsed time in the harness: the first frame is painted without
    // advancing the clock at all.
    expect(firstFrame, lessThan(const Duration(milliseconds: 600)));
  });
}
