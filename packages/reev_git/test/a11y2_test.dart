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

    List<String> spoken(WidgetTester t) {
      final out = <String>[];
      for (final n in t.semantics.simulatedAccessibilityTraversal()) {
        final l = n.label.trim();
        if (l.isNotEmpty) out.add(l);
      }
      return out;
    }

    void inOrder(List<String> got, List<Pattern> want) {
      var from = 0;
      for (final w in want) {
        final i = got.indexWhere((e) => e.contains(w), from);
        expect(i, isNonNegative, reason: 'missing/out of order: $w in $got');
        from = i + 1;
      }
    }

    testWidgets('screen reader order: graph rows $tag', (t) async {
      useSize(t);
      final h = t.ensureSemantics();
      late GitGraphController gc;
      await t.pumpWidget(
        wrap(
          Builder(
            builder: (ctx) {
              gc = GitGraphController(
                service: FakeGit(),
                workspacePath: ws,
                strings: GitStrings.of(ctx),
                toast: (_) {},
              );
              return GitGraphPane(controller: gc);
            },
          ),
        ),
      );
      await gc.loadInitial();
      await t.pumpAndSettle();
      // Each row reads as one composed label in visual order.
      inOrder(spoken(t), [
        'Merge branch fix',
        'إصلاح تخطيط RTL',
        'Add commit dialog',
        'Initial commit',
      ]);
      expect(t.takeException(), isNull);
      h.dispose();
    });

    testWidgets('screen reader order: large diff lines $tag', (t) async {
      useSize(t);
      final h = t.ensureSemantics();
      final big = List.generate(60, (i) => ' context $i').join('\n');
      final p =
          'diff --git a/a b/a\n@@ -1,2 +1,2 @@\n-old line\n+new line\n$big';
      final s = rtl ? GitStrings.ar : GitStrings.en;
      await t.pumpWidget(
        wrap(
          GitLargePatch(patch: p, strings: s),
        ),
      );
      await t.pumpAndSettle();
      final got = spoken(t);
      final addedKey = rtl ? 'سطر مضاف' : 'Added:';
      final removedKey = rtl ? 'سطر محذوف' : 'Removed:';
      inOrder(got, [
        '$removedKey${rtl ? ':' : ''} -old line'.replaceAll('  ', ' '),
        '$addedKey${rtl ? ':' : ''} +new line'.replaceAll('  ', ' '),
      ]);
      expect(t.takeException(), isNull);
      h.dispose();
    });

    testWidgets('screen reader: rich diff lines have a11y labels $tag', (
      t,
    ) async {
      useSize(t);
      final h = t.ensureSemantics();
      const diff = GitDiffResult(
        path: 'lib/main.dart',
        availability: GitDiffAvailability.patch,
        patch: patch,
      );
      final s = rtl ? GitStrings.ar : GitStrings.en;
      await t.pumpWidget(
        wrap(
          SingleChildScrollView(
            child: GitDiffBody(diff: diff, loading: false, strings: s),
          ),
        ),
      );
      await t.pumpAndSettle();
      final got = spoken(t);
      final removedKey = rtl ? 'سطر محذوف' : 'Removed:';
      final addedKey = rtl ? 'سطر مضاف' : 'Added:';
      inOrder(got, [removedKey, addedKey]);
      // Content of both lines is present in order.
      inOrder(got, ["print('a');", "print('b');"]);
      expect(t.takeException(), isNull);
      h.dispose();
    });

    testWidgets('screen reader order: commit dialog $tag', (t) async {
      useSize(t);
      final h = t.ensureSemantics();
      final g = FakeGit();
      late GitActionController ac;
      await t.pumpWidget(
        wrap(
          Builder(
            builder: (ctx) {
              ac = GitActionController(
                service: g,
                workspacePath: ws,
                strings: GitStrings.of(ctx),
                onRefreshGit: () {},
                toast: (_) {},
              );
              ac.updateSummary(summary);
              return Center(
                child: GitActionButton(
                  controller: ac,
                  service: g,
                  workspacePath: ws,
                  onRefreshGit: () {},
                ),
              );
            },
          ),
        ),
      );
      await ac.primaryPressed();
      await t.pumpAndSettle();
      final s = rtl ? GitStrings.ar : GitStrings.en;
      inOrder(spoken(t), [
        s.t('git.actionMenu.commitDialog.messagePlaceholder'),
        s.t('git.actionMenu.commitDialog.includeUnstaged'),
        s.t('git.actionMenu.commitDialog.action.commit'),
      ]);
      expect(t.takeException(), isNull);
      h.dispose();
    });

    testWidgets('notes sheet: list, jump, delete $tag', (t) async {
      useSize(t);
      final notes = GitReviewNotesController();
      notes.add(path: 'lib/main.dart', body: 'first', lineNumber: 3);
      notes.add(
        path: 'lib/main.dart',
        body: 'second',
        lineNumber: 7,
        lineContent: '+x',
      );
      notes.add(path: 'other.dart', body: 'not shown');
      var jumped = -1;
      await t.pumpWidget(
        wrap(
          Builder(
            builder: (ctx) => Center(
              child: ReevButton(
                label: 'open',
                onPressed: () => showGitReviewNotesSheet(
                  ctx,
                  notes: notes,
                  path: 'lib/main.dart',
                  onJump: (l) => jumped = l,
                ),
              ),
            ),
          ),
        ),
      );
      await t.tap(find.text('open'));
      await t.pumpAndSettle();
      final s = rtl ? GitStrings.ar : GitStrings.en;
      expect(find.text(s.reviewNotes(2)), findsOneWidget);
      expect(find.text('first'), findsOneWidget);
      expect(find.text('not shown'), findsNothing);
      // Jump: tapping the note pops the sheet and reports the line.
      await t.tap(find.text('first'));
      await t.pumpAndSettle();
      expect(jumped, 3);
      // Delete removes from the controller.
      await t.tap(find.text('open'));
      await t.pumpAndSettle();
      await t.tap(find.byTooltip(s.t('git.reviewNote.delete')).first);
      await t.pumpAndSettle();
      expect(notes.forPath('lib/main.dart').length, 1);
      expect(notes.forPath('lib/main.dart').single.body, 'second');
      expect(t.takeException(), isNull);
    });
  }
}
