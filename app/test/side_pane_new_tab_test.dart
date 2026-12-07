// The plus button opens a new-tab launcher, not an empty tab: the reference
// renders a launcher page there (AnimatedSidePanePanel.tsx:857 @82a618d4,
// `<NewTabLauncher>`), and our own launcher widget existed in the session pane
// package unused. This mounts the real side pane on that tab.
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/side_pane_drawer.dart';
import 'package:reev_app/shell/side_pane_tabs.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/reev_session_pane.dart' as pane;

Widget _pane({PaneTab? tab}) => ProviderScope(
      overrides: [
        activeWorkspacePathProvider.overrideWithValue('/w'),
        hostRpcProvider.overrideWithValue(
          (method, params) async => <String, dynamic>{
            'path': params['path'],
            'content': '',
            'offset': 0,
            'bytesRead': 0,
            'totalBytes': 0,
            'truncated': false,
            'isBinary': false,
            'revision': 'r1',
          },
        ),
        paneTabsProvider.overrideWith((ref) {
          final n = PaneTabsNotifier();
          if (tab != null) n.open(tab);
          return n;
        }),
      ],
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: const Locale('en'),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        home: const Scaffold(body: WorkspaceSidePane()),
      ),
    );

void main() {
  setUpAll(loadReevTestFonts);

  Future<void> phone(WidgetTester t) async {
    t.view.physicalSize = const Size(390 * 2, 844 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
  }

  testWidgets('an untitled new tab renders the launcher, not a stub',
      (t) async {
    await phone(t);
    await t.pumpWidget(
        _pane(tab: const PaneTab('new', PaneTabKind.other, '')));
    await t.pumpAndSettle();
    expect(find.byType(pane.NewTabLauncher), findsOneWidget);
    // The kinds we can open are offered by their ids.
    for (final id in ['files', 'review', 'terminal', 'browser']) {
      expect(find.byKey(Key('launcher-tab-$id')), findsOneWidget,
          reason: id);
    }
    // One chrome row: the pane's own tab strip. The launcher's top bar
    // repeats the strip's close, add and expand buttons, so it is off.
    // The strip's own two round buttons (fullscreen, close pane).
    expect(find.byType(PaneRoundButton), findsNWidgets(2));
    expect(find.byKey(const Key('new-tab-pill')), findsNothing);
    expect(find.byKey(const Key('tab-list-button')), findsNothing);
    expect(find.byKey(const Key('page-close-button')), findsNothing);
    // The browser row carries the browser's name. It used to carry the
    // web-view title ("Interactive preview"), which ellipsized at 390.
    expect(find.text('Browser'), findsOneWidget);
    expect(find.textContaining('Interactive'), findsNothing);
  });

  testWidgets('picking a row opens that pane and leaves the launcher',
      (t) async {
    await phone(t);
    await t.pumpWidget(
        _pane(tab: const PaneTab('new', PaneTabKind.other, '')));
    await t.pumpAndSettle();
    // Drive the launcher's own callback: this asserts the wiring the shell
    // supplies (open that kind, leave the launcher), not hit-testing.
    final launcher =
        t.widget<pane.NewTabLauncher>(find.byType(pane.NewTabLauncher));
    expect(launcher.onOpenTab, isNotNull);
    launcher.onOpenTab!('files');
    await t.pumpAndSettle();
    final ctx = t.element(find.byType(WorkspaceSidePane));
    final tabs = ProviderScope.containerOf(ctx).read(paneTabsProvider);
    expect(tabs.tabs.map((e) => e.kind), contains(PaneTabKind.files));
    expect(tabs.activeId, 'files');
    expect(find.byType(pane.NewTabLauncher), findsNothing);
  });
}
