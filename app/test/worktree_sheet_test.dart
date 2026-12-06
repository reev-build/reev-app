import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/side_pane_tabs.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_git/reev_git.dart';

/// Answers the worktree call and nothing else.
class _Hub {
  _Hub({this.fail = false});
  final bool fail;
  final calls = <String>[];

  Future<Object?> call(String method, Map<String, dynamic> params) async {
    calls.add(method);
    if (method.endsWith('/listWorktrees')) {
      if (fail) throw 'hub said no';
      return [
        {
          'path': '/w',
          'head': 'aaaaaaa1',
          'branch': 'main',
          'isMain': true,
          'isCurrent': true,
          'locked': false,
          'prunable': false,
        },
        {
          'path': '/w-feat',
          'head': 'bbbbbbb2',
          'branch': 'feat/x',
          'isMain': false,
          'isCurrent': false,
          'locked': false,
          'prunable': false,
        },
        {
          'path': '/w-lock',
          'head': 'ccccccc3',
          'branch': 'old',
          'isMain': false,
          'isCurrent': false,
          'locked': true,
          'prunable': false,
        },
      ];
    }
    if (method.endsWith('/removeWorktree')) return null;
    throw UnimplementedError(method);
  }
}

class _FakeGit extends RpcGitService {
  _FakeGit() : super((m, p) async => throw UnimplementedError(m));
}

Widget _pane(_Hub hub) => ProviderScope(
  overrides: [
    activeWorkspacePathProvider.overrideWithValue('/w'),
    gitServiceProvider.overrideWithValue(_FakeGit()),
    hostRpcProvider.overrideWithValue(hub.call),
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

  Future<void> phone(WidgetTester t) async {
    t.view.physicalSize = const Size(390 * 2, 844 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
  }

  testWidgets('the git header opens the worktree sheet and lists them', (
    t,
  ) async {
    await phone(t);
    final hub = _Hub();
    await t.pumpWidget(_pane(hub));
    await t.pumpAndSettle();
    expect(find.byType(GitWorktreeSheetBody), findsNothing);

    await t.tap(find.byKey(const Key('pane-gitWorktrees')));
    await t.pumpAndSettle();

    expect(find.byType(GitWorktreeSheetBody), findsOneWidget);
    expect(hub.calls, contains('host/git/listWorktrees'));
    // Every worktree is listed by its branch, main included.
    expect(find.textContaining('feat/x'), findsWidgets);
    expect(find.textContaining('main'), findsWidgets);
  });

  testWidgets('a failed worktree read says why and never claims there are none', (
    t,
  ) async {
    await phone(t);
    final hub = _Hub(fail: true);
    await t.pumpWidget(_pane(hub));
    await t.pumpAndSettle();

    await t.tap(find.byKey(const Key('pane-gitWorktrees')));
    await t.pumpAndSettle();

    expect(find.textContaining('hub said no'), findsOneWidget);
    // The empty state would read as "this repository has no other worktrees".
    expect(find.text(GitStrings.en.t('git.worktree.empty')), findsNothing);
  });
}
