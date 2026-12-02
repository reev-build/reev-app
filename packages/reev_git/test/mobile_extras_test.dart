import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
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

    testWidgets('swipe stages a row $tag', (t) async {
      useSize(t);
      final calls = <String>[];
      final c = GitRepositoryController(service: FakeGit(), workspacePath: ws);
      await t.pumpWidget(
        wrap(
          GitPane(
            controller: c,
            actions: GitFileActions(
              onStageToggle: (ch, stage) =>
                  calls.add('${stage ? 'stage' : 'unstage'}:${ch.path}'),
            ),
          ),
        ),
      );
      await c.refresh();
      await t.pumpAndSettle();
      final row = find.byType(GitSwipeActionRow).first;
      expect(row, findsOneWidget);
      // startToEnd follows the text direction: right in LTR, left in RTL.
      await t.drag(row, Offset(rtl ? -300 : 300, 0));
      await t.pumpAndSettle();
      expect(calls.length, 1);
      expect(calls.first.startsWith('stage:'), isTrue);
      expect(
        find.byType(GitSwipeActionRow),
        findsWidgets,
        reason: 'row stays in the list',
      );
      expect(t.takeException(), isNull);
    });

    testWidgets('swipe mid-drag shows the label $tag', (t) async {
      useSize(t);
      final c = GitRepositoryController(service: FakeGit(), workspacePath: ws);
      await t.pumpWidget(
        wrap(
          GitPane(
            controller: c,
            actions: GitFileActions(onStageToggle: (_, _) {}),
          ),
        ),
      );
      await c.refresh();
      await t.pumpAndSettle();
      final g = await t.startGesture(
        t.getCenter(find.byType(GitSwipeActionRow).first),
      );
      await g.moveBy(Offset(rtl ? -30 : 30, 0));
      await t.pump();
      await g.moveBy(Offset(rtl ? -90 : 90, 0));
      await t.pump(const Duration(milliseconds: 50));
      await expectLater(
        find.byType(GitPane),
        matchesGoldenFile('goldens/swipe_$tag.png'),
      );
      await g.up();
      await t.pumpAndSettle();
    });

    testWidgets('checkpoint timeline $tag', (t) async {
      useSize(t);
      GitCheckpoint? restored;
      final h = t.ensureSemantics();
      await t.pumpWidget(
        wrap(
          SingleChildScrollView(
            child: GitCheckpointTimeline(
              selectedId: 'b',
              onRestore: (c) => restored = c,
              checkpoints: const [
                GitCheckpoint(
                  id: 'a',
                  label: 'Before refactor',
                  createdAtMs: 1764590000000,
                  fileCount: 3,
                  added: 40,
                  removed: 12,
                ),
                GitCheckpoint(
                  id: 'b',
                  label: 'نقطة قبل الإصلاح',
                  createdAtMs: 1764580000000,
                  fileCount: 1,
                  added: 2,
                  removed: 0,
                ),
                GitCheckpoint(
                  id: 'c',
                  label: 'Initial import',
                  createdAtMs: 1764570000000,
                  fileCount: 12,
                  added: 900,
                  removed: 0,
                ),
              ],
            ),
          ),
        ),
      );
      await t.pumpAndSettle();
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/checkpoints_$tag.png'),
      );
      await expectLater(t, meetsGuideline(androidTapTargetGuideline));
      await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
      await t.tap(find.text('Initial import'));
      expect(restored?.id, 'c');
      expect(t.takeException(), isNull);
      h.dispose();
    });
  }

  testWidgets('empty timeline', (t) async {
    await t.pumpWidget(
      host(GitCheckpointTimeline(checkpoints: const [], onRestore: (_) {})),
    );
    expect(find.text('No checkpoints yet.'), findsOneWidget);
  });
}
