import 'dart:async';
import 'dart:io' show FileSystemException;

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/launch.dart';
import 'package:reev_app/main.dart' show LaunchPrefs, preframeLaunchPrefs;
import 'package:reev_app/shell/connection_store.dart';
import 'package:reev_state/reev_state.dart' show MemoryKvStore;

/// The splash exists because a cold start used to paint nothing until the
/// embedded hub answered (the runtime channel waits up to 20 s). These tests
/// pin the ordering - a frame first, the hub after - the language it shows, and
/// what it does when the launch fails.
void main() {
  LaunchReady ready() =>
      LaunchReady(repo: ConnectionRepository(MemoryKvStore(), embeddedLocal: false));

  Widget app(LaunchReady r) => Directionality(
      textDirection: TextDirection.ltr,
      child: Text('app ${r.connection == null}'));

  /// One pump is the first frame; the second lets the localizations delegate
  /// resolve. Never pumpAndSettle: the splash has a 250 ms elapsed ticker.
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
          boot: (_, __) {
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
          boot: (onPhase, __) {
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

  testWidgets('the splash shows the saved language, not the phone language',
      (t) async {
    // Phone is English (the test default); the app's saved language is Arabic.
    final boot = Completer<LaunchReady>();
    await mount(
        t,
        ReevLaunch(
          initialLocale: const Locale('ar'),
          boot: (_, __) => boot.future,
          readyBuilder: app,
        ));
    expect(find.text('جارٍ تجهيز البيانات المحلية'), findsOneWidget,
        reason: 'startupGlobalStarting in Arabic');
    expect(find.text('Preparing local data'), findsNothing);
  });

  testWidgets(
      'when the preference was unreadable first, the splash adopts it once',
      (t) async {
    final boot = Completer<LaunchReady>();
    void Function(Locale)? reportLocale;
    await mount(
        t,
        ReevLaunch(
          // No saved language before the first frame: the platform locale wins
          // until the boot can read the preference.
          initialLocale: null,
          boot: (_, onLocale) {
            reportLocale = onLocale;
            return boot.future;
          },
          readyBuilder: app,
        ));
    expect(find.text('Preparing local data'), findsOneWidget);
    reportLocale!(const Locale('ar'));
    // The locale change loads the other localization delegate: one more frame.
    await t.pump();
    await t.pump();
    expect(find.text('جارٍ تجهيز البيانات المحلية'), findsOneWidget);
    // Reporting the same language again does not rebuild into anything else.
    reportLocale!(const Locale('ar'));
    await t.pump();
    expect(find.text('جارٍ تجهيز البيانات المحلية'), findsOneWidget);
  });

  testWidgets('a failed start shows the reason and a retry that re-runs it',
      (t) async {
    var attempts = 0;
    await mount(
        t,
        ReevLaunch(
          boot: (_, __) async {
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

  testWidgets('an unreadable support directory fails visibly, with retry',
      (t) async {
    await mount(
        t,
        ReevLaunch(
          boot: (_, __) async => throw const FileSystemException(
              'Cannot open file', '/data/user/0/reev/reev_prefs.json'),
          readyBuilder: app,
        ));
    await t.pump();
    expect(find.text('Startup preparation failed'), findsOneWidget);
    expect(find.textContaining('Cannot open file'), findsOneWidget);
    expect(find.text('Retry'), findsOneWidget);
  });

  testWidgets('retry that succeeds hands over to the app', (t) async {
    var attempts = 0;
    await mount(
        t,
        ReevLaunch(
          boot: (_, __) async {
            attempts++;
            if (attempts == 1) throw StateError('first attempt failed');
            return ready();
          },
          readyBuilder: app,
        ));
    await t.pump();
    expect(find.text('Startup preparation failed'), findsOneWidget);
    await t.tap(find.text('Retry'));
    await t.pump();
    await t.pump();
    expect(find.text('app true'), findsOneWidget);
    expect(find.byType(LaunchSplash), findsNothing);
  });

  testWidgets('retry that fails twice stays failed and counted', (t) async {
    var attempts = 0;
    await mount(
        t,
        ReevLaunch(
          boot: (_, __) async {
            attempts++;
            throw StateError('attempt $attempts failed');
          },
          readyBuilder: app,
        ));
    await t.pump();
    await t.tap(find.text('Retry'));
    await t.pump();
    expect(attempts, 2);
    expect(find.text('Startup preparation failed'), findsOneWidget);
    expect(find.textContaining('attempt 2 failed'), findsOneWidget);
    expect(find.text('Retry'), findsOneWidget);
  });

  testWidgets('a rotation during the splash reflows without an exception',
      (t) async {
    final boot = Completer<LaunchReady>();
    t.view.physicalSize = const Size(1170, 2532);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    await mount(t,
        ReevLaunch(boot: (_, __) => boot.future, readyBuilder: app));
    expect(find.byType(LaunchSplash), findsOneWidget);
    t.view.physicalSize = const Size(2532, 1170); // landscape
    await t.pump();
    expect(t.takeException(), isNull);
    expect(find.byType(LaunchSplash), findsOneWidget);
    boot.complete(ready());
    await t.pump();
    await t.pump();
    expect(find.text('app true'), findsOneWidget);
  });

  testWidgets('ordering: the frame no longer waits for a slow hub', (t) async {
    // A hub that answers only after 600 ms of simulated time. Under the old
    // ordering main() awaited it before runApp, so no frame could exist before
    // it finished; under the new one the frame is painted at t=0.
    final boot = Completer<LaunchReady>();
    final clock = Stopwatch()..start();
    await t.pumpWidget(
        ReevLaunch(boot: (_, __) => boot.future, readyBuilder: app));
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
    expect(firstFrame, lessThan(const Duration(milliseconds: 600)));
  });

  // The two halves of the next case were each proven alone - a locale report
  // while the boot is pending, and a failed start on its own - so the seam
  // between them was the untested part: the callback lands, THEN the hub fails.
  testWidgets(
      'a language reported before a hub failure survives it, and retry re-runs the boot',
      (t) async {
    final boot = Completer<LaunchReady>();
    var boots = 0;
    void Function(Locale)? reportLocale;
    await mount(
        t,
        ReevLaunch(
          // No saved language before the first frame, so the platform locale
          // (English here) wins until the boot reports the preference.
          initialLocale: null,
          boot: (_, onLocale) {
            boots++;
            reportLocale = onLocale;
            return boot.future;
          },
          readyBuilder: app,
        ));
    expect(find.text('Preparing local data'), findsOneWidget);
    reportLocale!(const Locale('ar'));
    await t.pump();
    await t.pump();
    expect(find.text('جارٍ تجهيز البيانات المحلية'), findsOneWidget);
    // The hub fails after the language landed, not before it.
    boot.completeError(StateError('hub did not become ready within 20s'));
    await t.pump();
    await t.pump();
    expect(find.text('فشل تجهيز التشغيل'), findsOneWidget,
        reason: 'the failure is drawn in the language the callback set');
    expect(find.text('Startup preparation failed'), findsNothing,
        reason: 'the failure did not fall back to the phone language');
    expect(find.textContaining('hub did not become ready'), findsOneWidget);
    expect(find.text('إعادة المحاولة'), findsOneWidget);
    expect(find.text('Retry'), findsNothing);
    // Retry re-runs the boot, and the language is still the one the callback set.
    await t.tap(find.text('إعادة المحاولة'));
    await t.pump();
    expect(boots, 2, reason: 'retry re-runs the boot');
    await t.pump();
    await t.pump();
    expect(find.text('فشل تجهيز التشغيل'), findsOneWidget,
        reason: 'the second attempt failed the same way, still in Arabic');
  });

  // A saved language and a slow hub were each covered alone. This is both at
  // once, because a locale rebuild and a slow boot are the two things that can
  // interact on the first frame.
  testWidgets(
      'a saved Arabic language and a slow hub: the first frame is Arabic before the hub answers',
      (t) async {
    final boot = Completer<LaunchReady>();
    await t.pumpWidget(ReevLaunch(
      initialLocale: const Locale('ar'),
      boot: (_, __) => boot.future,
      readyBuilder: app,
    ));
    await t.pump();
    final arabic = find.text('جارٍ تجهيز البيانات المحلية');
    expect(arabic, findsOneWidget,
        reason: 'the first frame is in the saved language');
    expect(find.text('Preparing local data'), findsNothing);
    expect(Directionality.of(t.element(arabic)), TextDirection.rtl,
        reason: 'Arabic lays out right to left, not left to right');
    // 600 ms of hub silence, which also runs the 250 ms elapsed ticker twice:
    // those rebuilds must not drop the language.
    await t.pump(const Duration(milliseconds: 600));
    expect(find.text('app true'), findsNothing,
        reason: 'the hub is still starting; the frame did not wait for it');
    expect(arabic, findsOneWidget,
        reason: 'the ticker rebuild kept the saved language');
    expect(Directionality.of(t.element(arabic)), TextDirection.rtl);
    boot.complete(ready());
    await t.pump();
    await t.pump();
    expect(find.text('app true'), findsOneWidget);
  });

  // The pre-frame work is best effort on purpose: a throw in main() before
  // runApp leaves the user on the native launch window (a solid white item) with
  // no reason and no way forward, which is indistinguishable from a crash. These
  // execute the swallow with a throwing stub rather than reading for a try.
  group('pre-frame work never costs the frame', () {
    test('a throwing symbol load is caught, not thrown out of main()', () async {
      final p = await preframeLaunchPrefs(
        initSymbols: () async => throw StateError('symbols'),
        readPrefs: () async => LaunchPrefs(kv: MemoryKvStore()),
      );
      expect(p, isNull);
    });

    test('a throwing preference read is caught after the symbols loaded', () async {
      var symbols = 0;
      final p = await preframeLaunchPrefs(
        initSymbols: () async => symbols++,
        readPrefs: () async => throw StateError('prefs'),
      );
      expect(p, isNull);
      expect(symbols, 1,
          reason: 'the symbols load first; the read is what failed');
    });

    test('the happy path still hands the saved locale to the first frame',
        () async {
      final p = await preframeLaunchPrefs(
        initSymbols: () async {},
        readPrefs: () async =>
            LaunchPrefs(kv: MemoryKvStore(), locale: const Locale('ar')),
      );
      expect(p?.locale?.languageCode, 'ar');
    });
  });
}
