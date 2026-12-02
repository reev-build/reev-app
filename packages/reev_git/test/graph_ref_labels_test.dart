import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

class _LongRefGit extends FakeGit {
  @override
  Future<GitCommitGraphResult> getCommitGraph(
    String w, {
    int maxCount = 50,
    int skip = 0,
  }) async => const GitCommitGraphResult(
    commits: [
      GitCommitGraphCommit(
        hash: 'a1',
        parents: [],
        subject: 'Big feature',
        authorName: 'Ahmed',
        authoredAtMs: 1764586800000,
        refs: [GitCommitGraphRef(longBranch, GitCommitGraphRefKind.branch)],
      ),
    ],
    hasMore: false,
  );
}

void main() {
  for (final rtl in [false, true]) {
    final tag = rtl ? 'rtl' : 'ltr';
    Widget wrap(Widget w, {double scale = 1}) => host(
      Directionality(
        textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
        child: w,
      ),
      rtl: rtl,
      scale: scale,
    );

    testWidgets('graph row long ref: tooltip carries full name $tag', (
      t,
    ) async {
      useSize(t);
      late GitGraphController gc;
      await t.pumpWidget(
        wrap(
          Builder(
            builder: (ctx) {
              gc = GitGraphController(
                service: _LongRefGit(),
                workspacePath: ws,
                strings: GitStrings.of(ctx),
                toast: (_) {},
              );
              return GitGraphPane(controller: gc);
            },
          ),
          scale: 2,
        ),
      );
      await gc.loadInitial();
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
      // The chip stays one line in the fixed-height row, but a tooltip holds
      // the full name (hover on desktop, long-press on touch).
      final tip = find.byWidgetPredicate(
        (w) => w is Tooltip && w.message == longBranch,
      );
      expect(tip, findsOneWidget);
      await t.longPress(tip);
      await t.pumpAndSettle();
      expect(find.text(longBranch), findsWidgets);
      expect(t.takeException(), isNull);
    });

    testWidgets('commit detail ref chip wraps full name $tag', (t) async {
      useSize(t);
      const cm = GitCommitGraphCommit(
        hash: 'a1',
        parents: [],
        subject: 'Big feature',
        authorName: 'Ahmed',
        authoredAtMs: 1764586800000,
        refs: [GitCommitGraphRef(longBranch, GitCommitGraphRefKind.branch)],
      );
      await t.pumpWidget(
        wrap(
          SingleChildScrollView(
            child: GitGraphCommitDetail(commit: cm, strings: GitStrings.en),
          ),
          scale: 2,
        ),
      );
      await t.pumpAndSettle();
      // Full name rendered (wraps within the chip instead of clipping).
      expect(find.text(longBranch), findsOneWidget);
      expect(t.takeException(), isNull);
    });
  }
}
