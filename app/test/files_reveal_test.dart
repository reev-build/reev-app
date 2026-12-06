import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/side_pane_tabs.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_file_explorer/reev_file_explorer.dart';

/// A workspace with one nested file, so a reveal has something to open.
class _Source implements FileTreeDataSource {
  final reads = <String>[];
  @override
  Future<List<TreeNode>> readDirectory(String path, int childDepth) async {
    reads.add(path);
    return switch (path) {
      '/w' => [
        const TreeNode(path: '/w/lib', name: 'lib', type: EntryType.directory, depth: 0),
      ],
      '/w/lib' => [
        const TreeNode(path: '/w/lib/a.dart', name: 'a.dart', type: EntryType.file, depth: 1),
      ],
      _ => const [],
    };
  }

  @override
  Future<GitSnapshot> gitStatus() async =>
      const GitSnapshot(available: false, changes: [], ignoredPaths: []);
}

Widget _pane(_Source source) => ProviderScope(
  overrides: [
    activeWorkspacePathProvider.overrideWithValue('/w'),
    fileTreeSourceProvider.overrideWithValue(source),
    hostRpcProvider.overrideWithValue(null),
    paneTabsProvider.overrideWith((ref) {
      final n = PaneTabsNotifier();
      n.open(const PaneTab('files', PaneTabKind.files, ''));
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

  testWidgets('a reveal request opens the tree down to the file', (t) async {
    t.view.physicalSize = const Size(390 * 2, 844 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final source = _Source();
    await t.pumpWidget(_pane(source));
    await t.pumpAndSettle();

    // The nested file is not in the tree: its directory is collapsed.
    expect(find.text('a.dart'), findsNothing);

    final container = ProviderScope.containerOf(
      t.element(find.byType(WorkspaceSidePane)),
    );
    container.read(fileTreeRevealProvider.notifier).state = '/w/lib/a.dart';
    await t.pumpAndSettle();

    // The request opened lib/ and the file is now a row.
    expect(source.reads, contains('/w/lib'));
    expect(find.text('a.dart'), findsOneWidget);
    // And the request is consumed, so a rebuild does not re-fire it.
    expect(container.read(fileTreeRevealProvider), isNull);
  });
}
