import 'support.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/side_pane_drawer.dart';
import 'package:reev_app/shell/side_pane_tabs.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart' show Scaffold;
import 'package:reev_app/app.dart';
import 'package:reev_app/screens/active_composer_base.dart'
    show activeComposerBaseProvider;
import 'package:reev_state/reev_state.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/shell/slots.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_test_support/testing.dart';

Future<(GoRouter, ProviderContainer)> pump(WidgetTester t,
    {String loc = Routes.home, String lang = 'ar', ReevSlots slots = const ReevSlots()}) async {
  final r = buildRouter(initialLocation: loc);
  final c = ProviderContainer(
      overrides: [
      localeProvider.overrideWith((_) => Locale(lang)), ...fakeTransportOverrides()]);
  addTearDown(c.dispose);
  await t.pumpWidget(UncontrolledProviderScope(
      container: c, child: ReevApp(router: r, slots: slots)));
  await t.pump();
    await t.pump(const Duration(milliseconds: 400));
  return (r, c);
}

Finder btn(String k) => find.byKey(ValueKey('hdr.$k'));

/// The most a shell master may differ from its render, as a fraction of the
/// image's pixels (what GoldenFileComparator.diffPercent reports: 0.0001 is
/// 0.01%).
///
/// This is the home screen and the side pane: the first frame a person sees,
/// with the composer, the suggestions and the header controls on it. At the
/// framework default of 0.01 a whole header control could move or vanish and
/// the compare would still pass, so these compare through the shared
/// `BoundedGolden` and print their percentage on every compare.
const double shellGoldenTolerance = 0.0001;

void main() {
  setUpAll(loadReevTestFonts);
  setUpAll(() => useBoundedGolden('test/shell_test.dart',
      tolerance: shellGoldenTolerance));

  testWidgets('Arabic default, RTL, no tab bar', (t) async {
    await pump(t);
    final ctx = t.element(find.byType(Scaffold).first);
    expect(Directionality.of(ctx), TextDirection.rtl);
    expect(ctx.r.settingsTitle, 'الإعدادات');
  });

  testWidgets('three header controls (no terminal); sidebar and side pane toggle', (t) async {
    final (_, c) = await pump(t, lang: 'en');
    for (final l in [
      'sidebar', 'newTask', 'sidePane',
    ]) {
      expect(btn(l), findsOneWidget, reason: l);
    }
    await t.tap(btn('sidebar'));
    await t.pump(const Duration(milliseconds: 300));
    expect(c.read(chromeProvider).sidebar, isTrue);
    // Overlay scrim covers the controls: tapping outside closes it.
    await t.tapAt(const Offset(780, 300));
    await t.pump(const Duration(milliseconds: 300));
    expect(c.read(chromeProvider).sidebar, isFalse);
    await t.tap(btn('sidePane'));
    await t.pump(const Duration(milliseconds: 300));
    expect(c.read(chromeProvider).sidePane, isTrue);
    expect(c.read(chromeProvider).sidebar, isFalse);
  });

  testWidgets('header carries the terminal button (slot 3, old-app order)', (t) async {
    await pump(t, lang: 'en');
    expect(btn('terminal'), findsOneWidget);
  });

  for (final rtl in [false, true]) {
    final name = rtl ? 'ar' : 'en';
    // Original: swipe toward the left edge opens the side pane (LTR);
    // mirrored in RTL. Starts in the top 32%, horizontal-dominant, >=56px.
    testWidgets('swipe toward end edge in top zone opens side pane $name', (t) async {
      final (_, c) = await pump(t, lang: name);
      final dir = rtl ? 1.0 : -1.0;
      await t.dragFrom(const Offset(200, 120), Offset(dir * 90, 6));
      await t.pump();
      await t.pump(const Duration(milliseconds: 350));
      expect(c.read(chromeProvider).sidePane, isTrue);
      // Swipe back toward the start edge closes it (>35% of drawer width).
      await t.dragFrom(Offset(rtl ? 200 : 600, 400), Offset(-dir * 260, 4));
      await t.pump();
      await t.pump(const Duration(milliseconds: 350));
      expect(c.read(chromeProvider).sidePane, isFalse);
    });

    testWidgets('swipe below the top zone or too short does nothing $name', (t) async {
      final (_, c) = await pump(t, lang: name);
      final dir = rtl ? 1.0 : -1.0;
      await t.dragFrom(const Offset(200, 600), Offset(dir * 120, 4));
      await t.pump();
      await t.pump(const Duration(milliseconds: 350));
      expect(c.read(chromeProvider).sidePane, isFalse);
      await t.dragFrom(const Offset(200, 120), Offset(dir * 30, 2));
      await t.pump();
      await t.pump(const Duration(milliseconds: 350));
      expect(c.read(chromeProvider).sidePane, isFalse);
      await t.dragFrom(const Offset(200, 120), Offset(dir * 60, 90));
      await t.pump();
      await t.pump(const Duration(milliseconds: 350));
      expect(c.read(chromeProvider).sidePane, isFalse);
    });
  }

  testWidgets('pane controls: 44px hits, fullscreen toggles, close works', (t) async {
    final (_, c) = await pump(t, lang: 'en');
    c.read(chromeProvider.notifier).toggleSidePane();
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    for (final k in ['paneFullscreen', 'paneClose']) {
      final sz = t.getSize(find.byKey(Key('pane-$k')));
      expect(sz.width, greaterThanOrEqualTo(44));
      expect(sz.height, greaterThanOrEqualTo(44));
    }
    await t.tap(find.byKey(const Key('pane-paneFullscreen')));
    await t.pump(const Duration(milliseconds: 50));
    expect(c.read(paneFullscreenProvider), isTrue);
    await t.tap(find.byKey(const Key('pane-paneClose')));
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    expect(c.read(chromeProvider).sidePane, isFalse);
    expect(c.read(paneFullscreenProvider), isFalse);
  });

  testWidgets('short drag springs back, long drag closes the pane', (t) async {
    final (_, c) = await pump(t, lang: 'en');
    c.read(chromeProvider.notifier).toggleSidePane();
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    await t.timedDragFrom(const Offset(600, 500), const Offset(40, 0),
        const Duration(milliseconds: 600));
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    expect(c.read(chromeProvider).sidePane, isTrue);
    await t.timedDragFrom(const Offset(600, 500), const Offset(200, 0),
        const Duration(milliseconds: 600));
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    expect(c.read(chromeProvider).sidePane, isFalse);
  });

  for (final lang in ['en', 'ar']) {
    testWidgets('side pane tab strip: open, add, close, reopen $lang', (t) async {
      final (_, c) = await pump(t, lang: lang);
      c.read(chromeProvider.notifier).toggleSidePane();
      await t.pump();
      await t.pump(const Duration(milliseconds: 400));
      final tabs = c.read(paneTabsProvider.notifier);
      expect(c.read(paneTabsProvider).tabs.map((e) => e.kind), [PaneTabKind.files]);
      tabs.open(const PaneTab('terminal', PaneTabKind.terminal, 'T'));
      await t.pump();
      expect(c.read(paneTabsProvider).activeId, 'terminal');
      tabs.add();
      await t.pump();
      expect(c.read(paneTabsProvider).tabs.length, 3);
      tabs.close('terminal');
      await t.pump();
      expect(c.read(paneTabsProvider).closed.single.id, 'terminal');
      tabs.open(c.read(paneTabsProvider).closed.single);
      await t.pump();
      expect(c.read(paneTabsProvider).closed, isEmpty);
      tabs.closeAll();
      await t.pump();
      expect(c.read(paneTabsProvider).activeId, isNull);
      expect(t.takeException(), isNull);
    });
  }

  for (final lang in ['ar', 'en']) {
    for (final sz in const [Size(390, 844), Size(412, 915), Size(430, 932)]) {
      testWidgets('side pane open: no overflow at 2.0x $lang ${sz.width}x${sz.height}', (t) async {
        t.view.physicalSize = Size(sz.width * 3, sz.height * 3);
        t.view.devicePixelRatio = 3;
        t.platformDispatcher.textScaleFactorTestValue = 2.0;
        addTearDown(t.view.reset);
        addTearDown(t.platformDispatcher.clearAllTestValues);
        final (_, c) = await pump(t, lang: lang);
        c.read(chromeProvider.notifier).toggleSidePane();
        await t.pump();
        await t.pump(const Duration(milliseconds: 400));
        expect(t.takeException(), isNull);
        if (sz.width == 390) {
          t.platformDispatcher.textScaleFactorTestValue = 1.0;
          await t.pump();
          await expectLater(find.byType(ReevApp),
              matchesGoldenFile('goldens/side_pane_${lang}_390x844_1x.png'));
          t.platformDispatcher.textScaleFactorTestValue = 2.0;
          await t.pump();
          await expectLater(find.byType(ReevApp),
              matchesGoldenFile('goldens/side_pane_${lang}_390x844_2x.png'));
        }
      });
    }
  }

  testWidgets('pushed routes hide the floating home controls', (t) async {
    for (final loc in [Routes.diff('a.txt'), Routes.subagents]) {
      await pump(t, lang: 'en', loc: loc);
      for (final k in ['sidebar', 'newTask', 'sidePane']) {
        expect(btn(k), findsNothing, reason: '$loc hdr.$k');
      }
    }
  });

  testWidgets('new task closes overlays', (t) async {
    final (_, c) = await pump(t, lang: 'en');
    c.read(chromeProvider.notifier).toggleSidebar();
    await t.pump();
    expect(c.read(chromeProvider).sidebar, isTrue);
    await t.tap(btn('newTask'));
    await t.pump(const Duration(milliseconds: 300));
    expect(c.read(chromeProvider).sidebar, isFalse);
  });

  testWidgets('settings route hides shell controls (page has its own header)', (t) async {
    await pump(t, lang: 'en', loc: Routes.settings);
    expect(btn('terminal'), findsNothing);
  });

  testWidgets('session route hides shell controls', (t) async {
    await pump(t, lang: 'en', loc: Routes.session('s1'));
    expect(btn('terminal'), findsNothing);
  });

  for (final l in ['ar', 'en']) {
    testWidgets('home golden $l', (t) async {
      t.view.physicalSize = const Size(390 * 3, 844 * 3);
      t.view.devicePixelRatio = 3;
      addTearDown(t.view.reset);
      await pump(t, lang: l);
      await expectLater(find.byType(ReevApp), matchesGoldenFile('goldens/home_$l.png'));
    });
  }

  testWidgets('header new task on home clears the draft and resets the composer',
      (t) async {
    final (_, c) = await pump(t, lang: 'en');
    const scope = ComposerScope('mobile', 'host', null);
    c.read(activeComposerBaseProvider.notifier).state = (
      workspace: const WorkspaceKey('/w'),
      scope: scope,
    );
    c.read(composerDraftProvider(scope).notifier).setText('draft text');
    final kept = c.read(composerDraftProvider(scope)).modelSelection;
    expect(c.read(homeDraftResetProvider), 0);
    await t.tap(btn('newTask'));
    await t.pump();
    final d = c.read(composerDraftProvider(scope));
    expect(d.text, '');
    // Mode/model selection survive the reset.
    expect(d.modelSelection, kept);
    expect(c.read(homeDraftResetProvider), 1);
  });
}
