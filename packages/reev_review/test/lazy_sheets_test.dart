import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart' show ReevButton, ReevPillRow;
import 'package:reev_review/reev_review.dart';
import 'fake.dart';
import 'support.dart';
import 'widget_test.dart' show loaded, pumpAll;

class FakeReviewManyFiles extends FakeReview {
  FakeReviewManyFiles(this.n);
  final int n;
  @override
  Future<TurnSummary> turnSummary(String turnId) async => TurnSummary(
        turnId: turnId,
        files: [
          for (var i = 0; i < n; i++)
            ReviewFile(
              path: 'lib/f$i.dart',
              kind: ReviewFileKind.modified,
              added: 1,
              removed: 0,
              hash: 'h$i',
            ),
        ],
      );
}

void main() {
  testWidgets('rewind sheet: 2000 conflicts build a screen of rows',
      (t) async {
    final f = FakeReview()
      ..conflicts = [
        for (var i = 0; i < 2000; i++)
          RestoreConflict('lib/c$i.dart', RestoreConflictKind.modifiedSince),
      ];
    final c = await loaded(f);
    await t.pumpWidget(host(
      Builder(
        builder: (ctx) => ReevButton(
          label: 'open',
          onPressed: () => showRewindSheet(ctx, c),
        ),
      ),
    ));
    await t.tap(find.text('open'));
    await pumpAll(t);
    final rows = find.byType(ReevPillRow).evaluate().length;
    expect(rows, lessThan(40), reason: '$rows rows built for 2000 conflicts');
    expect(find.textContaining('c1999'), findsNothing);
  });

  testWidgets('commit sheet: 2000 files build a screen of rows', (t) async {
    final c = await loaded(FakeReviewManyFiles(2000));
    c.setCommitMessage('msg');
    await t.pumpWidget(host(
      Builder(
        builder: (ctx) => ReevButton(
          label: 'open',
          onPressed: () => showCommitSheet(ctx, c, onOpenPr: () {}),
        ),
      ),
    ));
    await t.tap(find.text('open'));
    await pumpAll(t);
    final rows = find.byType(ReevPillRow).evaluate().length;
    expect(rows, lessThan(40), reason: '$rows rows built for 2000 files');
    expect(find.textContaining('f0.dart'), findsOneWidget);
    expect(find.textContaining('f1999'), findsNothing);
    // The message field above the list still builds.
    expect(find.byType(TextField), findsOneWidget);
  });

  testWidgets('commit sheet: few files all build (content-sized)', (t) async {
    final c = await loaded(FakeReviewManyFiles(3));
    c.setCommitMessage('msg');
    await t.pumpWidget(host(
      Builder(
        builder: (ctx) => ReevButton(
          label: 'open',
          onPressed: () => showCommitSheet(ctx, c, onOpenPr: () {}),
        ),
      ),
    ));
    await t.tap(find.text('open'));
    await pumpAll(t);
    expect(find.byType(ReevPillRow), findsNWidgets(3));
  });
}
