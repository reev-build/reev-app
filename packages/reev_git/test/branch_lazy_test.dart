import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

class _ManyBranches extends FakeGit {
  @override
  Future<GitLocalBranchListResult> getLocalBranches(String w) async =>
      GitLocalBranchListResult(
        headRefType: GitHeadRefType.branch,
        currentBranchName: 'branch-0',
        branches: [
          for (var i = 0; i < 500; i++)
            GitLocalBranch(name: 'branch-$i', isCurrent: i == 0),
        ],
      );
}

Future<void> _open(WidgetTester t, FakeGit svc) async {
  useSize(t);
  await t.pumpWidget(
    host(
      Center(
        child: GitBranchSwitcher(
          service: svc,
          workspacePath: ws,
          summary: summary,
          dirtyFileCount: 0,
          onRefreshGit: () {},
        ),
      ),
    ),
  );
  await t.tap(find.byType(GitBranchSwitcher));
  await t.pumpAndSettle();
}

void main() {
  testWidgets('L: 500 branches: list capped at 288 and lazy', (t) async {
    await _open(t, _ManyBranches());
    final built = find.byType(ReevPillRow).evaluate().length;
    // ignore: avoid_print
    print('BRANCH_COUNT built rows: $built of 500');
    expect(built, greaterThan(0));
    expect(built, lessThan(40));
    expect(t.getSize(find.byType(ReevLazyShrinkList)).height, 288);
  });

  testWidgets('L: short branch list keeps its content height', (t) async {
    await _open(t, FakeGit());
    expect(find.byType(ReevPillRow).evaluate().length, 3);
    expect(t.getSize(find.byType(ReevLazyShrinkList)).height, lessThan(288));
  });
}
