import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/conflict_pane.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/side_pane_tabs.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_git/reev_git.dart';

const _path = '/w/lib/shell/repository.dart';

const _ours = '''  Future<void> refresh() async {
    final changes = await service.getChanges(workspacePath);
    notifyListeners();
  }''';

const _theirs = '''  Future<void> refresh() async {
    final changes = await service.getChanges(workspacePath, staged: true);
    if (mounted) notifyListeners();
  }''';

/// A hub that answers the four conflict methods the way the backend does.
class _Hub {
  _Hub({this.hunks = 1, this.fail = false});
  final int hunks;
  final bool fail;
  final calls = <String>[];

  Future<Object?> call(String method, Map<String, dynamic> params) async {
    calls.add(method);
    if (fail) throw 'hub said no';
    switch (method) {
      case 'host/git/listConflicts':
        return [
          {'path': _path, 'hunkCount': hunks, 'resolvedCount': 0},
        ];
      case 'host/git/getConflictHunks':
        return [
          for (var i = 0; i < hunks; i++)
            {
              'index': i,
              'oursText': _ours,
              'theirsText': _theirs,
              'oursLabel': 'HEAD',
              'theirsLabel': 'feature/side-pane',
            },
        ];
      case 'host/git/resolveHunk':
      case 'host/git/markResolved':
        return null;
    }
    throw UnimplementedError(method);
  }
}

class _FakeGit extends RpcGitService {
  _FakeGit() : super((m, p) async => throw UnimplementedError(m));
}

Widget _pane(_Hub hub, {PaneTab? tab}) => ProviderScope(
  overrides: [
    activeWorkspacePathProvider.overrideWithValue('/w'),
    gitServiceProvider.overrideWithValue(_FakeGit()),
    hostRpcProvider.overrideWithValue(hub.call),
    paneTabsProvider.overrideWith((ref) {
      final n = PaneTabsNotifier();
      n.open(tab ?? const PaneTab('review', PaneTabKind.review, 'Git'));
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

GitFileChange _change(GitChangeSectionId section) => GitFileChange(
  path: _path,
  repoRelativePath: 'lib/shell/repository.dart',
  workspaceRelativePath: 'lib/shell/repository.dart',
  kind: GitChangeKind.modified,
  section: section,
);

void main() {
  setUpAll(loadReevTestFonts);

  Future<void> phone(WidgetTester t) async {
    t.view.physicalSize = const Size(390 * 2, 844 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
  }

  test(
    'a conflicted change opens the conflict tab, a normal change its diff',
    () {
      final conflicted = tabForChange(_change(GitChangeSectionId.conflicted));
      final modified = tabForChange(_change(GitChangeSectionId.unstaged));

      expect(conflicted.kind, PaneTabKind.conflict);
      expect(conflicted.id, 'conflict:$_path');
      expect(modified.kind, PaneTabKind.diff);
      expect(modified.id, 'diff:unstaged:$_path');
    },
  );

  testWidgets('the conflict tab shows both sides of the conflict', (t) async {
    await phone(t);
    final hub = _Hub();
    await t.pumpWidget(_pane(hub, tab: PaneTab.conflict(_path)));
    await t.pumpAndSettle();

    expect(find.byType(ConflictPane), findsOneWidget);
    expect(hub.calls, contains('host/git/getConflictHunks'));
    expect(find.text('Ours'), findsOneWidget);
    expect(find.text('Theirs'), findsOneWidget);
    // The real bytes on both sides, not a placeholder.
    expect(find.textContaining('staged: true'), findsOneWidget);
    // Ours alone carries this exact call; theirs passes `staged: true`.
    expect(find.textContaining('getChanges(workspacePath);'), findsOneWidget);
    // Nothing is resolved yet, so the action cannot act.
    final mark = t.widget<ReevButton>(
      find.widgetWithText(ReevButton, 'Mark resolved'),
    );
    expect(mark.onPressed, isNull);
  });

  testWidgets('choosing a side then resolving closes the tab', (t) async {
    await phone(t);
    final hub = _Hub();
    await t.pumpWidget(_pane(hub, tab: PaneTab.conflict(_path)));
    await t.pumpAndSettle();

    await t.tap(find.widgetWithText(ReevButton, 'Use both'));
    await t.pumpAndSettle();
    expect(hub.calls, contains('host/git/resolveHunk'));

    final mark = t.widget<ReevButton>(
      find.widgetWithText(ReevButton, 'Mark resolved'),
    );
    expect(mark.onPressed, isNotNull);
    await t.tap(find.widgetWithText(ReevButton, 'Mark resolved'));
    await t.pumpAndSettle();

    expect(hub.calls, contains('host/git/markResolved'));
    // The tab closed: the user lands back on the git pane.
    expect(find.byType(ConflictPane), findsNothing);
  });

  testWidgets('a file with no hunks says it cannot be resolved here', (
    t,
  ) async {
    await phone(t);
    final hub = _Hub(hunks: 0);
    await t.pumpWidget(_pane(hub, tab: PaneTab.conflict(_path)));
    await t.pumpAndSettle();

    expect(find.byKey(const Key('conflict-no-hunks')), findsOneWidget);
    expect(find.text('This file cannot be resolved here.'), findsOneWidget);
    // No action is offered for a file nothing can resolve.
    expect(find.widgetWithText(ReevButton, 'Mark resolved'), findsNothing);
  });

  testWidgets('a failed read says why and never claims there are none', (
    t,
  ) async {
    await phone(t);
    final hub = _Hub(fail: true);
    await t.pumpWidget(_pane(hub, tab: PaneTab.conflict(_path)));
    await t.pumpAndSettle();

    expect(find.textContaining('hub said no'), findsOneWidget);
    expect(find.text('No conflicts.'), findsNothing);
    expect(find.text('This file cannot be resolved here.'), findsNothing);
  });
}
