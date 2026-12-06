import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/git_screen.dart';
import 'package:reev_app/shell/graph_pane.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/side_pane_tabs.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_git/reev_git.dart';

/// Answers the commit graph and nothing else; every other call fails the way
/// the unconnected service does, so the git pane beside it still behaves.
class _FakeGit extends RpcGitService {
  _FakeGit(this.graph)
    : super((method, params) async => throw UnimplementedError(method));
  final Future<GitCommitGraphResult> Function() graph;

  @override
  Future<GitCommitGraphResult> getCommitGraph(
    String w, {
    int maxCount = 50,
    int skip = 0,
  }) => graph();
}

const _graph = GitCommitGraphResult(
  commits: [
    GitCommitGraphCommit(
      hash: 'aaa1111',
      parents: ['bbb2222'],
      subject: 'feat: the graph draws its lanes',
      authorName: 'Ahmed',
      authoredAtMs: 1767000000000,
    ),
    GitCommitGraphCommit(
      hash: 'bbb2222',
      parents: ['ccc3333'],
      subject: 'docs: the commit under it',
      authorName: 'Ahmed',
      authoredAtMs: 1766900000000,
    ),
    GitCommitGraphCommit(
      hash: 'ccc3333',
      subject: 'feat: the root of the lane',
      authorName: 'Ahmed',
      authoredAtMs: 1766800000000,
    ),
  ],
);

Widget _app(Widget child) => ProviderScope(
  child: MaterialApp(
    theme: ReevTheme.zaiDark(),
    locale: const Locale('en'),
    supportedLocales: AppL10n.supportedLocales,
    localizationsDelegates: AppL10n.delegates,
    home: Scaffold(body: child),
  ),
);

Widget _pane(RpcGitService service) => ProviderScope(
  overrides: [
    activeWorkspacePathProvider.overrideWithValue('/w'),
    gitServiceProvider.overrideWithValue(service),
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

  testWidgets('the git header opens the graph tab and its lanes are painted', (
    t,
  ) async {
    await phone(t);
    await t.pumpWidget(_pane(_FakeGit(() async => _graph)));
    await t.pumpAndSettle();
    expect(find.byType(GraphPane), findsNothing);

    await t.tap(find.byKey(const Key('pane-gitGraph')));
    await t.pumpAndSettle();

    expect(find.byType(GraphPane), findsOneWidget);
    expect(find.byType(GitGraphPane), findsOneWidget);
    // The tab names the graph, so the pane does not repeat it in a header.
    expect(find.text('Git Graph'), findsOneWidget);
    expect(find.textContaining('the graph draws its lanes'), findsWidgets);
    // The lanes are a painter, not decoration: without it the graph is a
    // table with an empty first column.
    final painted = t
        .widgetList<CustomPaint>(find.byType(CustomPaint))
        .any((w) => w.painter is GitGraphPainter);
    expect(painted, isTrue);
  });

  testWidgets('the git header fits its branch trigger beside both actions', (
    t,
  ) async {
    // The pane is 0.88 of the screen, so 320 is the narrowest real width.
    // Before the trigger shrink-wrapped to its content it took its whole
    // 220px max width here and the branch trigger overflowed the row.
    t.view.physicalSize = const Size(320 * 2, 844 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    await t.pumpWidget(
      _app(
        GitScreen(
          workspacePath: '/w',
          onOpenHistory: () {},
          onOpenGraph: () {},
        ),
      ),
    );
    await t.pump(const Duration(milliseconds: 400));

    expect(t.takeException(), isNull);
    expect(find.byKey(const Key('pane-gitHistory')), findsOneWidget);
    expect(find.byKey(const Key('pane-gitGraph')), findsOneWidget);
    // The branch trigger keeps a usable share of the row.
    expect(t.getSize(find.byType(GitBranchSwitcher)).width, greaterThan(120));
  });

  testWidgets('a failed graph read says why instead of showing no commits', (
    t,
  ) async {
    await phone(t);
    await t.pumpWidget(
      _app(
        GraphPane(
          workspacePath: '/w',
          service: _FakeGit(() async => throw 'hub said no'),
        ),
      ),
    );
    await t.pumpAndSettle();

    expect(find.textContaining('hub said no'), findsOneWidget);
    // The empty state would read as "this repository has no commits".
    expect(find.textContaining('No commits'), findsNothing);
  });

  testWidgets('an empty repository says it has no commits', (t) async {
    await phone(t);
    await t.pumpWidget(
      _app(
        GraphPane(
          workspacePath: '/w',
          service: _FakeGit(
            () async => const GitCommitGraphResult(commits: []),
          ),
        ),
      ),
    );
    await t.pumpAndSettle();

    expect(find.text('No commits'), findsOneWidget);
  });
}
