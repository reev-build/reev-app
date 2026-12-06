import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

void main() {
  testWidgets('the change menu draws only the rows that can act', (t) async {
    useSize(t);
    final c = GitRepositoryController(service: FakeGit(), workspacePath: ws);
    // The app's own wiring: it passes the open-file action and nothing else.
    await t.pumpWidget(
      host(
        GitPane(
          controller: c,
          // The app's real wiring: the clipboard factory plus open-file.
          actions: GitFileActions.clipboard(
            workspacePath: ws,
            onOpenFile: (_) {},
          ),
        ),
      ),
    );
    await c.refresh();
    await t.pumpAndSettle();

    await t.longPress(find.text('main.dart'));
    await t.pumpAndSettle();

    final s = GitStrings.en;
    // A row whose callback exists is drawn.
    expect(find.text(s.t('git.changeContext.openFile')), findsOneWidget);
    expect(find.text(s.t('fileActions.copyAbsolutePath')), findsOneWidget);
    // A row whose callback is absent is not drawn at all - not greyed, gone.
    // "Open in file manager" has no callback on this platform and cannot have
    // one, so its row and its string are both gone.
    expect(find.text('Open in file manager'), findsNothing);
    expect(find.text(s.t('git.changeContext.revealInFileTree')), findsNothing);
    expect(t.takeException(), isNull);
  });

  testWidgets('the reveal-in-tree row appears when the host supplies it', (
    t,
  ) async {
    useSize(t);
    final c = GitRepositoryController(service: FakeGit(), workspacePath: ws);
    final revealed = <String>[];
    await t.pumpWidget(
      host(
        GitPane(
          controller: c,
          actions: GitFileActions(
            onOpenFile: (_) {},
            revealInFileTree: (change) => revealed.add(change.path),
          ),
        ),
      ),
    );
    await c.refresh();
    await t.pumpAndSettle();

    await t.longPress(find.text('main.dart'));
    await t.pumpAndSettle();
    final row = find.text(GitStrings.en.t('git.changeContext.revealInFileTree'));
    expect(row, findsOneWidget);
    await t.tap(row);
    await t.pumpAndSettle();
    expect(revealed, isNotEmpty);
  });
}
