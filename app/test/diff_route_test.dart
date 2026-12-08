import 'support.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/app.dart';
import 'package:material_ui/material_ui.dart' show Icons;
import 'package:reev_app/router.dart';
import 'package:reev_app/screens/diff_screen.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/shell/side_pane_tabs.dart';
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

/// Only getDiff is real: anything else this route asks for is a call the
/// screen has no business making, and it fails loudly instead of faking.
class _FakeGit implements GitService {
  final calls = <String>[];

  @override
  Future<GitDiffResult> getDiff(String w, String p, GitChangeSourceId s) async {
    calls.add('${s.name}:$p');
    return GitDiffResult(
      path: p,
      availability: GitDiffAvailability.patch,
      patch: _patch,
    );
  }

  @override
  dynamic noSuchMethod(Invocation i) =>
      throw UnimplementedError('${i.memberName} is not used by the diff route');
}

void main() {
  setUpAll(loadReevTestFonts);

  /// Mounts the real app at /diff/<path>. The link is the only thing a diff
  /// route carries, so the test enters through the router the way a user does.
  Future<_FakeGit> mount(WidgetTester t, {String? workspace}) async {
    t.view.physicalSize = const Size(390 * 3, 844 * 3);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    final git = _FakeGit();
    final c = ProviderContainer(overrides: [
      localeProvider.overrideWith((_) => const Locale('en')),
      ...fakeTransportOverrides(),
      if (workspace != null)
        activeWorkspacePathProvider.overrideWithValue(workspace),
      gitServiceProvider.overrideWithValue(git),
    ]);
    addTearDown(c.dispose);
    await t.pumpWidget(UncontrolledProviderScope(
      container: c,
      child: ReevApp(
        router: buildRouter(
          initialLocation: Routes.diff('/w/lib/main.dart'),
        ),
      ),
    ));
    await t.pump(const Duration(milliseconds: 400));
    await t.pumpAndSettle();
    return git;
  }

  testWidgets('the diff route reads the linked file and draws its patch',
      (t) async {
    final git = await mount(t, workspace: '/w');

    expect(git.calls, ['unstaged:/w/lib/main.dart'],
        reason: 'the route asked git for the linked file, working tree');
    expect(find.byType(ReevRichDiffView), findsOneWidget,
        reason: 'the real viewer drew the patch, not a placeholder');
  });

  testWidgets('a diff link that lands as the first screen can still leave it',
      (t) async {
    await mount(t, workspace: '/w');

    // No page under this one to pop to, so the screen offers the way home
    // itself; the system back button would leave the app.
    final close = find.byIcon(Icons.close);
    expect(close, findsOneWidget, reason: 'a landing diff link gets a way out');

    await t.tap(close);
    await t.pumpAndSettle();
    expect(find.byType(DiffScreen), findsNothing, reason: 'close goes home');
  });

  testWidgets('with no workspace the route says so instead of drawing a blank',
      (t) async {
    final git = await mount(t);

    expect(git.calls, isEmpty,
        reason: 'no workspace means there is no diff to ask for');
    expect(find.text('No active workspace'), findsOneWidget);
  });
}
