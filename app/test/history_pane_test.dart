import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/history_pane.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_git/reev_git.dart';

class _FakeGit implements GitService {
  _FakeGit(this.graph);
  final Future<GitCommitGraphResult> Function() graph;
  var calls = 0;

  @override
  Future<GitCommitGraphResult> getCommitGraph(
    String w, {
    int maxCount = 50,
    int skip = 0,
  }) {
    calls++;
    return graph();
  }

  @override
  dynamic noSuchMethod(Invocation i) =>
      throw UnimplementedError('${i.memberName} is not used by history');
}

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

  Future<void> phone(WidgetTester t) async {
    t.view.physicalSize = const Size(390 * 2, 844 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
  }

  testWidgets('commits render as the history', (t) async {
    await phone(t);
    await t.pumpWidget(
      _app(
        HistoryPane(
          workspacePath: '/w',
          service: _FakeGit(
            () async => const GitCommitGraphResult(
              commits: [
                GitCommitGraphCommit(
                  hash: 'abc1234',
                  subject: 'feat: the diff pane renders a real patch',
                ),
              ],
            ),
          ),
        ),
      ),
    );
    await t.pumpAndSettle();

    expect(find.textContaining('the diff pane renders'), findsOneWidget);
  });

  testWidgets('a failed read says why instead of showing an empty history', (
    t,
  ) async {
    await phone(t);
    await t.pumpWidget(
      _app(
        HistoryPane(
          workspacePath: '/w',
          service: _FakeGit(() async => throw 'hub said no'),
        ),
      ),
    );
    await t.pumpAndSettle();

    expect(find.textContaining('hub said no'), findsOneWidget);
    // The empty state is the shape this must never take: it would read as
    // "this repository has no commits".
    expect(find.textContaining('No commits yet'), findsNothing);
    expect(find.textContaining('does not have commit history'), findsNothing);
  });

  testWidgets('an empty repository says it is empty', (t) async {
    await phone(t);
    await t.pumpWidget(
      _app(
        HistoryPane(
          workspacePath: '/w',
          service: _FakeGit(
            () async => const GitCommitGraphResult(commits: []),
          ),
        ),
      ),
    );
    await t.pumpAndSettle();

    expect(find.text('No commits yet.'), findsOneWidget);
  });
}
