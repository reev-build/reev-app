// The seam between the two halves of "Reveal in file tree": a long-press on a
// real git change row has to end with the Files tab open on that file, with its
// directory opened to reach it. The halves are covered on their own elsewhere
// (packages/reev_git/test/context_menu_test.dart for the menu rows,
// app/test/files_reveal_test.dart for a reveal request reaching the tree); this
// test starts at the row a user presses and stops at the selected row.
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/side_pane_tabs.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_file_explorer/reev_file_explorer.dart';
import 'package:reev_git/reev_git.dart';

import 'git_fakes.dart';

/// The workspace the git change and the tree both point at: one nested file,
/// so the reveal has a collapsed directory to open.
class _Source implements FileTreeDataSource {
  final reads = <String>[];

  @override
  Future<List<TreeNode>> readDirectory(String path, int childDepth) async {
    reads.add(path);
    return switch (path) {
      '/w' => [
        const TreeNode(
          path: '/w/lib',
          name: 'lib',
          type: EntryType.directory,
          depth: 0,
        ),
      ],
      '/w/lib' => [
        const TreeNode(
          path: '/w/lib/a.dart',
          name: 'a.dart',
          type: EntryType.file,
          depth: 1,
        ),
      ],
      _ => const [],
    };
  }

  @override
  Future<GitSnapshot> gitStatus() async =>
      const GitSnapshot(available: false, changes: []);
}

Widget _pane(FakeGitService git, _Source source) => ProviderScope(
  overrides: [
    activeWorkspacePathProvider.overrideWithValue('/w'),
    gitServiceProvider.overrideWithValue(git),
    fileTreeSourceProvider.overrideWithValue(source),
    hostRpcProvider.overrideWithValue(null),
    // Start on the git tab, the way the side pane does when review is open.
    paneTabsProvider.overrideWith((ref) {
      final n = PaneTabsNotifier();
      n.open(const PaneTab('review', PaneTabKind.review, 'Git'));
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

  testWidgets('long-pressing a change row reveals that file in the Files tab', (
    t,
  ) async {
    t.view.physicalSize = const Size(390 * 2, 844 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);

    final source = _Source();
    final git = FakeGitService(unstaged: [fakeGitChange('lib/a.dart')]);
    await t.pumpWidget(_pane(git, source));
    await t.pumpAndSettle();

    // The git tab is live and shows the row a user would press.
    expect(find.byType(GitChangeHeader), findsOneWidget);
    expect(git.calls, contains('refresh'));

    final container = ProviderScope.containerOf(
      t.element(find.byType(WorkspaceSidePane)),
    );
    expect(container.read(paneTabsProvider).activeId, 'review');
    // The file is not in the tree yet: its directory is collapsed, so nothing
    // is open and nothing is selected.
    expect(source.reads, isNot(contains('/w/lib')));
    expect(_treeRow(t, '/w/lib/a.dart'), isNull);

    await t.longPress(find.byType(GitChangeHeader));
    await t.pumpAndSettle();
    await t.tap(find.text('Reveal in file tree'));
    await t.pumpAndSettle();

    // The Files tab took over.
    expect(container.read(paneTabsProvider).activeId, 'files');
    // Its directory was opened to reach it (a selected row inside a collapsed
    // directory is a row nobody can see).
    expect(source.reads, contains('/w/lib'));
    final row = _treeRow(t, '/w/lib/a.dart');
    expect(row, isNotNull, reason: 'the revealed file has no row in the tree');
    // And it is the selected row.
    expect(row!.selected, isTrue);
    // The request is consumed, so a rebuild does not re-fire it.
    expect(container.read(fileTreeRevealProvider), isNull);
  });
}

/// The tree row for [path], or null when the tree has not built one.
FileTreeRowView? _treeRow(WidgetTester t, String path) {
  for (final e in find.byType(FileTreeRowView).evaluate()) {
    final w = e.widget as FileTreeRowView;
    if (w.row.path == path) return w;
  }
  return null;
}
