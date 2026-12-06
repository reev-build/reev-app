import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/diff_pane.dart';
import 'package:reev_app/shell/side_pane_tabs.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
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

/// Only getDiff is real: a call to anything else is a call this pane has no
/// business making, and it fails loudly rather than returning a fake.
class _FakeGit implements GitService {
  _FakeGit(this.onDiff);
  final Future<GitDiffResult> Function(String path, GitChangeSourceId source)
  onDiff;
  final calls = <String>[];

  @override
  Future<GitDiffResult> getDiff(String w, String p, GitChangeSourceId s) {
    calls.add('${s.name}:$p');
    return onDiff(p, s);
  }

  @override
  dynamic noSuchMethod(Invocation i) =>
      throw UnimplementedError('${i.memberName} is not used by the diff pane');
}

GitFileChange _change(
  GitChangeSectionId section, {
  String path = 'lib/main.dart',
}) => GitFileChange(
  path: '/w/$path',
  repoRelativePath: path,
  workspaceRelativePath: path,
  kind: GitChangeKind.modified,
  section: section,
  isStaged: section == GitChangeSectionId.staged,
);

Widget _app(Widget child, {Locale locale = const Locale('en')}) =>
    ProviderScope(
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: locale,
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

  testWidgets('a changed file renders its patch, read from the source it '
      'came from', (t) async {
    await phone(t);
    final git = _FakeGit(
      (p, s) async => GitDiffResult(
        path: p,
        availability: GitDiffAvailability.patch,
        patch: _patch,
      ),
    );
    await t.pumpWidget(
      _app(
        DiffPane(
          path: '/w/lib/main.dart',
          changeSource: GitChangeSourceId.staged,
          workspacePath: '/w',
          service: git,
        ),
      ),
    );
    await t.pumpAndSettle();

    expect(find.byType(ReevRichDiffView), findsOneWidget);
    expect(git.calls, ['staged:/w/lib/main.dart']);
  });

  testWidgets('a binary diff says so instead of drawing an empty patch', (
    t,
  ) async {
    await phone(t);
    final git = _FakeGit(
      (p, s) async =>
          GitDiffResult(path: p, availability: GitDiffAvailability.binary),
    );
    await t.pumpWidget(
      _app(
        DiffPane(
          path: '/w/logo.png',
          changeSource: GitChangeSourceId.unstaged,
          workspacePath: '/w',
          service: git,
        ),
      ),
    );
    await t.pumpAndSettle();

    expect(find.text('Binary diff preview is unavailable'), findsOneWidget);
  });

  testWidgets('a failed read is an error with a retry that re-reads', (
    t,
  ) async {
    await phone(t);
    var attempt = 0;
    final git = _FakeGit((p, s) async {
      if (++attempt == 1) throw 'hub refused the diff';
      return GitDiffResult(
        path: p,
        availability: GitDiffAvailability.patch,
        patch: _patch,
      );
    });
    await t.pumpWidget(
      _app(
        DiffPane(
          path: '/w/lib/main.dart',
          changeSource: GitChangeSourceId.unstaged,
          workspacePath: '/w',
          service: git,
        ),
      ),
    );
    await t.pumpAndSettle();

    expect(find.text('Could not load Git changes'), findsOneWidget);
    expect(find.textContaining('hub refused the diff'), findsOneWidget);
    expect(find.byType(ReevRichDiffView), findsNothing);

    await t.tap(find.text('Retry'));
    await t.pumpAndSettle();

    expect(find.byType(ReevRichDiffView), findsOneWidget);
    expect(find.text('Could not load Git changes'), findsNothing);
    expect(git.calls.length, 2);
  });

  test('a diff tab is keyed by file and source, so the same file focuses '
      'instead of stacking', () {
    final tab = PaneTab.diff(_change(GitChangeSectionId.staged));
    expect(tab.kind, PaneTabKind.diff);
    expect(tab.id, 'diff:staged:/w/lib/main.dart');
    expect(tab.title, 'main.dart');
    expect(tab.path, '/w/lib/main.dart');
    expect(tab.changeSource, GitChangeSourceId.staged);
  });

  test('untracked and conflicted files read the working tree', () {
    expect(
      gitSourceForSection(GitChangeSectionId.untracked),
      GitChangeSourceId.unstaged,
    );
    expect(
      gitSourceForSection(GitChangeSectionId.conflicted),
      GitChangeSourceId.unstaged,
    );
    expect(
      gitSourceForSection(GitChangeSectionId.branch),
      GitChangeSourceId.branch,
    );
    expect(
      gitSourceForSection(GitChangeSectionId.lastTurn),
      GitChangeSourceId.lastTurn,
    );
  });
}
