// The bash-output tab, mounted the way the side pane mounts it, at the level
// the tab lives: a tab names a session and a work id, and it can be restored
// from a saved list before any session exists. That is the one path where the
// pane is built by something other than the row action, so it is the path that
// must render a gone state rather than throw.
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/session_pane_registry.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/side_pane_drawer.dart';
import 'package:reev_app/shell/side_pane_tabs.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

SessionPaneState _state(String output) => SessionPaneState(
      title: 't',
      rows: [
        ToolCallRow('tc1', toolName: 'bash', payload: {
          'workId': 'w1',
          'output': output,
        }),
      ],
    );

Widget _pane(SessionPaneRegistry registry) => ProviderScope(
      overrides: [
        activeWorkspacePathProvider.overrideWithValue('/w'),
        sessionPaneRegistryProvider.overrideWith((ref) => registry),
        hostRpcProvider.overrideWithValue(
          (method, params) async => <String, dynamic>{},
        ),
        paneTabsProvider.overrideWith((ref) {
          final n = PaneTabsNotifier();
          n.open(const PaneTab('bash.w1', PaneTabKind.bashOutput, 'pnpm dev',
              sessionId: 's1', workId: 'w1'));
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

  testWidgets('a tab whose session is gone says so and does not throw',
      (t) async {
    t.view.physicalSize = const Size(390 * 2, 844 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    await t.pumpWidget(_pane(SessionPaneRegistry()));
    await t.pumpAndSettle();
    expect(tester0(t), isNotNull);
    expect(find.text('Task or session is unavailable'), findsOneWidget);
  });

  testWidgets('the tab stops saying unavailable when its session opens',
      (t) async {
    // The case a plain read gets wrong: the tab exists before the session, so
    // "absent now" must not be reported as "absent forever".
    t.view.physicalSize = const Size(390 * 2, 844 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final registry = SessionPaneRegistry();
    await t.pumpWidget(_pane(registry));
    await t.pumpAndSettle();
    expect(find.text('Task or session is unavailable'), findsOneWidget);

    final live = ValueNotifier<SessionPaneState>(_state('hello output'));
    addTearDown(live.dispose);
    registry.register('s1', live);
    await t.pumpAndSettle();

    expect(find.text('Task or session is unavailable'), findsNothing);
    expect(find.textContaining('hello output'), findsWidgets);
  });
}

/// Guard against the async-localization trap: if the app has not loaded, the
/// assertions above would pass on an empty frame for the wrong reason.
Object? tester0(WidgetTester t) =>
    find.byType(WorkspaceSidePane).evaluate().isEmpty ? null : true;
