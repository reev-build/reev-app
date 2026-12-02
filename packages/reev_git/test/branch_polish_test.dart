import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

void main() {
  for (final rtl in [false, true]) {
    final tag = rtl ? 'rtl' : 'ltr';
    Widget wrap(Widget w) => host(
      Directionality(
        textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
        child: w,
      ),
      rtl: rtl,
    );

    testWidgets('create branch: invalid names are explained and blocked $tag', (
      t,
    ) async {
      useSize(t);
      final s = rtl ? GitStrings.ar : GitStrings.en;
      final svc = FakeGit();
      final c = GitBranchSwitcherController(
        service: svc,
        workspacePath: ws,
        strings: s,
        onRefreshGit: () {},
        toast: (_) {},
      );
      c.setCreateDialogOpen(true);
      await t.pumpWidget(wrap(GitBranchCreateDialog(controller: c)));
      await t.pumpAndSettle();
      ReevButton confirm() => t.widget<ReevButton>(
        find.widgetWithText(
          ReevButton,
          s.t('git.branchSwitcher.createDialog.confirm'),
        ),
      );
      expect(confirm().onPressed, isNull, reason: 'empty name');
      for (final bad in ['a b', '-x', 'a..b', 'x/', 'x.lock', 'a~1']) {
        c.setCreateBranchName(bad);
        await t.pumpAndSettle();
        expect(confirm().onPressed, isNull, reason: bad);
        expect(
          find.text(s.t('git.branchSwitcher.error.invalidBranchName')),
          findsOneWidget,
          reason: bad,
        );
      }
      c.setCreateBranchName('feature/ok-1');
      await t.pumpAndSettle();
      expect(confirm().onPressed, isNotNull);
      expect(
        find.text(s.t('git.branchSwitcher.error.invalidBranchName')),
        findsNothing,
      );
      expect(t.takeException(), isNull);
    });

    testWidgets('branch search field is labelled and 44 high $tag', (t) async {
      useSize(t);
      final h = t.ensureSemantics();
      final s = rtl ? GitStrings.ar : GitStrings.en;
      await t.pumpWidget(
        wrap(
          Center(
            child: GitBranchSwitcher(
              service: FakeGit(),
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
      expect(
        find.bySemanticsLabel(s.t('git.branchSwitcher.searchPlaceholder')),
        findsWidgets,
      );
      expect(
        t.getSize(find.byType(TextField).first).height,
        greaterThanOrEqualTo(44),
      );
      h.dispose();
    });
  }
}
