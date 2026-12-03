import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

List<GitCommitPreviewFile> _files(int n) => [
  for (var i = 0; i < n; i++)
    GitCommitPreviewFile(
      stagePath: 'lib/f$i.dart',
      repoRelativePath: 'lib/f$i.dart',
      workspaceRelativePath: 'lib/f$i.dart',
      kind: GitChangeKind.modified,
      added: i,
      removed: 1,
    ),
];

Future<void> _pump(WidgetTester t, int n) async {
  useSize(t);
  await t.pumpWidget(
    host(
      Builder(
        builder: (context) => Center(
          child: SizedBox(
            width: 420,
            child: GitAffectedFilesList(
              label: 'Files',
              count: '$n files',
              files: _files(n),
              strings: GitStrings.of(context),
            ),
          ),
        ),
      ),
    ),
  );
  await t.pumpAndSettle();
}

void main() {
  testWidgets('L: 500 affected files: capped at 224 and lazy', (t) async {
    await _pump(t, 500);
    expect(t.getSize(find.byKey(const Key('git-affected-files'))).height, 224);
    final built = find.byType(GitFileLabel).evaluate().length;
    // ignore: avoid_print
    print('AFFECTED_COUNT built rows: $built of 500');
    expect(built, lessThan(10));
    expect(built, greaterThan(0));
  });

  testWidgets('L: 3 affected files keep their content height', (t) async {
    await _pump(t, 3);
    expect(t.getSize(find.byKey(const Key('git-affected-files'))).height, 3 * 44 + 4);
    expect(find.byType(GitFileLabel).evaluate().length, 3);
    expect(find.text('+2'), findsOneWidget);
  });
}
