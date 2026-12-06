// The git tab's first frame. A host that answers `refresh` and `getChanges`
// must render its changes; the pane may only claim "Git is not available on
// this device" after the host said so, never because nothing was asked yet.
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/git_screen.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_git/reev_git.dart';

import 'git_fakes.dart';

Widget _app(Widget child) => ProviderScope(
  child: MaterialApp(
    theme: ReevTheme.zaiDark(),
    locale: const Locale('en'),
    supportedLocales: AppL10n.supportedLocales,
    localizationsDelegates: AppL10n.delegates,
    home: Scaffold(body: child),
  ),
);

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('a live service renders its changes on mount', (t) async {
    t.view.physicalSize = const Size(390 * 2, 844 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);

    final git = FakeGitService();
    await t.pumpWidget(
      _app(GitScreen(workspacePath: fakeGitWorkspace, service: git)),
    );
    // One pump lets the mount-time refresh resolve, the next rebuilds.
    await t.pump();
    await t.pump();

    expect(git.calls, contains('refresh'));
    expect(find.byType(GitChangeHeader), findsOneWidget);
    expect(find.text('main.dart'), findsOneWidget);
    expect(find.text('Git is not available on this device'), findsNothing);
  });
}
