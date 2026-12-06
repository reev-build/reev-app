import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/code_pane.dart';
import 'package:reev_app/shell/diff_pane.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/side_pane_tabs.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_code/reev_code.dart';
import 'package:reev_diff_viewer/reev_diff_viewer.dart';
import 'package:reev_git/reev_git.dart';

const _patch = '''diff --git a/lib/main.dart b/lib/main.dart
index 111..222 100644
--- a/lib/main.dart
+++ b/lib/main.dart
@@ -1,3 +1,4 @@
 void main() {
-  print('a');
+  print('b');
+  print('c');
 }
''';

/// A git service that answers the one call the diff tab makes, and fails
/// loudly on any other.
class _FakeGit extends RpcGitService {
  _FakeGit() : super((m, p) async => throw UnimplementedError(m));

  @override
  Future<GitDiffResult> getDiff(
    String w,
    String p,
    GitChangeSourceId s,
  ) async => GitDiffResult(
    path: p,
    availability: GitDiffAvailability.patch,
    patch: _patch,
  );
}

const _path = '/w/lib/main.dart';

GitFileChange _change() => const GitFileChange(
  path: _path,
  repoRelativePath: 'lib/main.dart',
  workspaceRelativePath: 'lib/main.dart',
  kind: GitChangeKind.modified,
  section: GitChangeSectionId.unstaged,
  added: 2,
  removed: 1,
);

Widget _pane({required PaneTab? tab}) => ProviderScope(
  overrides: [
    activeWorkspacePathProvider.overrideWithValue('/w'),
    gitServiceProvider.overrideWithValue(_FakeGit()),
    // The code tab reads the file through the host file channel.
    hostRpcProvider.overrideWithValue(
      (method, params) async => <String, dynamic>{
        'path': params['path'],
        'content': 'void main() {\n  print(1);\n}\n',
        'offset': 0,
        'bytesRead': 26,
        'totalBytes': 26,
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

  testWidgets('a diff tab renders the file\'s diff, not the path as text', (
    t,
  ) async {
    await phone(t);
    await t.pumpWidget(_pane(tab: PaneTab.diff(_change())));
    await t.pumpAndSettle();

    expect(find.byType(DiffPane), findsOneWidget);
    expect(find.byType(ReevRichDiffView), findsOneWidget);
    // The stub this replaces printed the raw path in the pane.
    expect(find.text(_path), findsNothing);
    // The strip names the tab after the file, not after the path.
    // The strip names the tab, and the pane's own header names the file.
    expect(find.text('main.dart'), findsNWidgets(2));
  });

  testWidgets('a diff tab with no path shows the workspace stub, not an '
      'empty diff', (t) async {
    await phone(t);
    await t.pumpWidget(
      _pane(tab: const PaneTab('diff:none', PaneTabKind.diff, 'Diff')),
    );
    await t.pumpAndSettle();

    expect(find.byType(DiffPane), findsNothing);
  });

  testWidgets('the diff tab opens the same file in the code viewer', (t) async {
    await phone(t);
    await t.pumpWidget(_pane(tab: PaneTab.diff(_change())));
    await t.pumpAndSettle();
    expect(find.byType(CodePane), findsNothing);

    await t.tap(find.byKey(const Key('pane-diffViewCode')));
    await t.pumpAndSettle();

    expect(find.byType(CodePane), findsOneWidget);
    expect(find.byType(ReevCodeViewer), findsOneWidget);
  });
}
