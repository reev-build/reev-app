import 'package:reev_design/reev_design.dart' show ReevButton;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_review/reev_review.dart';
import 'fake.dart';
import 'support.dart';

Future<ReviewController> loaded(
  FakeReview f, {
  void Function(UntrustedText)? onFix,
}) async {
  final c = ReviewController(
    service: f,
    turnId: 't1',
    sleep: (_) async {},
    onAskAgentToFix: onFix,
  );
  await c.load();
  return c;
}

Widget screen(ReviewController c, {bool rtl = false, double scale = 1}) => host(
  Builder(
    builder: (context) => Padding(
      padding: const EdgeInsets.all(12),
      child: Align(
        alignment: Alignment.topCenter,
        child: ReviewSummaryCard(
          controller: c,
          onReview: () => showReviewSheet(context, c),
          onCommit: () => showCommitSheet(context, c, onOpenPr: () {}),
          onRewind: () => showRewindSheet(context, c),
        ),
      ),
    ),
  ),
  rtl: rtl,
  scale: scale,
);

String L(String s) => '\u2066$s\u2069';

Future<void> pumpAll(WidgetTester t) async {
  await t.pump();
  await t.pump(const Duration(milliseconds: 400));
  await t.pump(const Duration(milliseconds: 400));
}

void main() {
  for (final rtl in [false, true]) {
    final tag = rtl ? 'rtl' : 'ltr';
    final s = ReviewStrings(rtl);

    testWidgets('summary card $tag', (t) async {
      useSize(t);
      final c = await loaded(FakeReview());
      await t.pumpWidget(screen(c, rtl: rtl));
      await pumpAll(t);
      expect(find.text(s.files(3)), findsOneWidget);
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/summary_$tag.png'),
      );
      expect(t.takeException(), isNull);
    });

    testWidgets('review sheet list, swipe, file page $tag', (t) async {
      useSize(t);
      final f = FakeReview();
      final c = await loaded(f);
      await t.pumpWidget(screen(c, rtl: rtl));
      await t.tap(find.text(s.t('review')));
      await pumpAll(t);
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/review_list_$tag.png'),
      );
      // swipe the first row toward the end side to reject... start side to accept
      final row = find.text(L('a.dart'));
      await t.drag(row, Offset(rtl ? -300 : 300, 0));
      await pumpAll(t);
      expect(c.decisionOf('lib/a.dart'), FileDecision.accepted);
      await t.drag(find.text(L('a.dart')), Offset(rtl ? 300 : -300, 0));
      await pumpAll(t);
      expect(c.decisionOf('lib/a.dart'), FileDecision.rejected);
      expect(f.calls, contains('apply:R:file'));
      // open file page
      await t.tap(find.text(L('a.dart')));
      await pumpAll(t);
      expect(find.text(s.t('undo')), findsWidgets);
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/review_file_$tag.png'),
      );
      expect(t.takeException(), isNull);
    });

    testWidgets('collapsed lock file holds the diff until asked $tag', (
      t,
    ) async {
      useSize(t);
      final f = FakeReview();
      final c = await loaded(f);
      await t.pumpWidget(screen(c, rtl: rtl));
      await t.tap(find.text(s.t('review')));
      await pumpAll(t);
      await t.tap(find.text(L('pubspec.lock')));
      await pumpAll(t);
      expect(find.text(s.t('loadDiff')), findsOneWidget);
      expect(f.calls.where((e) => e == 'diff:pubspec.lock'), isEmpty);
      await t.tap(find.text(s.t('loadDiff')));
      await pumpAll(t);
      expect(f.calls, contains('diff:pubspec.lock'));
    });

    testWidgets('stale file shows the banner $tag', (t) async {
      useSize(t);
      final f = FakeReview();
      final c = await loaded(f);
      await t.pumpWidget(screen(c, rtl: rtl));
      await t.tap(find.text(s.t('review')));
      await pumpAll(t);
      f.disk['lib/a.dart'] = 'agent-edit';
      await t.drag(find.text(L('a.dart')), Offset(rtl ? 300 : -300, 0));
      await pumpAll(t);
      expect(find.text(s.t('stale')), findsWidgets);
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/stale_$tag.png'),
      );
    });

    testWidgets('rewind sheet with conflicts $tag', (t) async {
      useSize(t);
      final f = FakeReview()
        ..conflicts = const [
          RestoreConflict('lib/a.dart', RestoreConflictKind.modifiedSince),
          RestoreConflict('lib/new.dart', RestoreConflictKind.createdSince),
        ];
      final c = await loaded(f);
      await t.pumpWidget(screen(c, rtl: rtl));
      await t.tap(find.text(s.t('rewind')));
      await pumpAll(t);
      expect(find.text(s.t('modifiedSince')), findsOneWidget);
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/rewind_$tag.png'),
      );
      await t.tap(find.text(s.t('rewindAll')));
      await pumpAll(t);
      expect(find.text(s.t('overwriteTitle')), findsOneWidget);
      expect(f.calls.where((e) => e.startsWith('restore')), isEmpty);
      await t.tap(find.text(s.t('cancel')).last);
      await pumpAll(t);
      expect(f.calls.where((e) => e.startsWith('restore')), isEmpty);
    });

    testWidgets(
      'commit sheet: editable message, secrets block, explicit commit $tag',
      (t) async {
        useSize(t);
        final f = FakeReview()
          ..secrets = const [
            SecretFinding(path: 'lib/b.dart', line: 3, kind: 'AWS key'),
          ];
        final c = await loaded(f);
        await t.pumpWidget(screen(c, rtl: rtl));
        await t.tap(find.text(s.t('commit')));
        await pumpAll(t);
        expect(find.textContaining('Add feature'), findsOneWidget);
        await t.enterText(find.byType(TextField).first, 'My own message');
        await pumpAll(t);
        expect(c.commitMessage, 'My own message');
        expect(find.text(s.t('secretsTitle')), findsOneWidget);
        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/commit_$tag.png'),
        );
        expect(f.calls.where((e) => e.startsWith('commit')), isEmpty);
        await t.tap(find.text(s.t('commitAnyway')));
        await pumpAll(t);
        expect(f.calls.where((e) => e.startsWith('commit')).length, 1);
        expect(c.committedHash, 'abc1234');
      },
    );

    testWidgets('pr sheet and ci chip $tag', (t) async {
      useSize(t);
      final f = FakeReview()
        ..ciQueue = [
          const CiStatus(
            state: CiState.failing,
            checkName: 'test',
            failedLogTail: 'error: boom\n  at x.dart:3',
          ),
        ];
      final c = await loaded(f);
      await c.prepareCommit();
      await t.pumpWidget(
        host(
          Builder(
            builder: (context) => Center(
              child: ReevButtonProbe(
                onTap: () =>
                    showPrSheet(context, c, base: 'main', head: 'feature/x'),
              ),
            ),
          ),
          rtl: rtl,
        ),
      );
      await t.tap(find.byType(ReevButtonProbe));
      await pumpAll(t);
      await t.tap(find.text(s.t('prOpen')));
      await pumpAll(t);
      expect(f.calls.any((e) => e.startsWith('pr:')), isTrue);
      expect(c.ci.state, CiState.failing);
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/pr_$tag.png'),
      );
      await t.tap(find.text(s.t('ciFailing')));
      await pumpAll(t);
      expect(find.text(s.t('askFix')), findsOneWidget);
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/ci_$tag.png'),
      );
    });
  }

  testWidgets('no token blocks the PR button', (t) async {
    useSize(t);
    final f = FakeReview()..token = false;
    final c = await loaded(f);
    await c.prepareCommit();
    await t.pumpWidget(
      host(
        Builder(
          builder: (context) => Center(
            child: ReevButtonProbe(
              onTap: () => showPrSheet(context, c, base: 'main', head: 'x'),
            ),
          ),
        ),
      ),
    );
    await t.tap(find.byType(ReevButtonProbe));
    await pumpAll(t);
    expect(
      find.text(const ReviewStrings(false).t('prNoToken')),
      findsOneWidget,
    );
    await t.tap(find.text('Open pull request'), warnIfMissed: false);
    expect(f.calls.any((e) => e.startsWith('pr:')), isFalse);
  });

  testWidgets('no git hides commit and warns', (t) async {
    useSize(t);
    final c = await loaded(FakeReview()..noGit = true);
    await t.pumpWidget(screen(c));
    await pumpAll(t);
    expect(find.text('Commit'), findsNothing);
    expect(find.textContaining('No git repo'), findsOneWidget);
  });

  for (final scale in [1.0, 2.0]) {
    testWidgets('a11y guidelines ${scale}x', (t) async {
      useSize(t);
      final h = t.ensureSemantics();
      final c = await loaded(FakeReview());
      await t.pumpWidget(screen(c, scale: scale));
      await pumpAll(t);
      await expectLater(t, meetsGuideline(iOSTapTargetGuideline));
      await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
      await t.tap(find.text('Review'));
      await pumpAll(t);
      await expectLater(t, meetsGuideline(iOSTapTargetGuideline));
      await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
      h.dispose();
    });
  }

  testWidgets('every InkWell is at least 44x44 (chip, back, rows)', (t) async {
    useSize(t);
    final c = await loaded(FakeReview());
    await t.pumpWidget(screen(c));
    await pumpAll(t);
    Future<void> check() async {
      for (final e in t.widgetList(find.byType(InkWell))) {
        final f = find.byWidget(e);
        // ReevButton owns its own 44px hit area around a smaller visual.
        if (find
            .ancestor(of: f, matching: find.byType(ReevButton))
            .evaluate()
            .isNotEmpty) {
          continue;
        }
        final r = t.getSize(f);
        expect(r.height, greaterThanOrEqualTo(44), reason: 'InkWell height');
        expect(r.width, greaterThanOrEqualTo(44), reason: 'InkWell width');
      }
    }

    await check();
    await t.tap(find.text('Review'));
    await pumpAll(t);
    await check();
  });

  for (final size in const [Size(390, 844), Size(412, 915), Size(430, 932)]) {
    testWidgets('no overflow rtl 2x at ${size.width}', (t) async {
      useSize(t, size);
      final c = await loaded(FakeReview());
      await t.pumpWidget(screen(c, rtl: true, scale: 2));
      await pumpAll(t);
      await t.tap(find.text('مراجعة'));
      await pumpAll(t);
      expect(t.takeException(), isNull);
    });
  }
}

class ReevButtonProbe extends StatelessWidget {
  const ReevButtonProbe({super.key, required this.onTap});
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) =>
      TextButton(onPressed: onTap, child: const Text('open'));
}
