import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// A11y checks for the new screen kits (usage, rewind, subagents). UNRUN.
Widget _app(
  Widget child, {
  double scale = 1,
  TextDirection dir = TextDirection.ltr,
}) => MaterialApp(
  debugShowCheckedModeBanner: false,
  theme: ReevTheme.zaiDark(),
  builder: (c, w) => MediaQuery(
    data: MediaQuery.of(
      c,
    ).copyWith(textScaler: TextScaler.linear(scale), disableAnimations: true),
    child: Directionality(textDirection: dir, child: w!),
  ),
  home: Scaffold(body: SingleChildScrollView(child: child)),
);

void main() {
  testWidgets('usage chart: each bar is readable (label + value)', (t) async {
    final h = t.ensureSemantics();
    await t.pumpWidget(
      _app(
        const ReevUsageBarChart(
          barLabel: 'Daily cost',
          days: [
            ReevUsageDay(label: 'Mon', value: 1, valueLabel: r'$1.20'),
            ReevUsageDay(label: 'Tue', value: 2, valueLabel: r'$2.40'),
          ],
        ),
      ),
    );
    await t.pumpAndSettle();
    expect(find.bySemanticsLabel(RegExp(r'Mon, \$1\.20')), findsOneWidget);
    expect(find.bySemanticsLabel(RegExp(r'Tue, \$2\.40')), findsOneWidget);
    h.dispose();
  });

  testWidgets(
    'rewind timeline: status is spoken, selected exposed, tap works, 44 rect',
    (t) async {
      final h = t.ensureSemantics();
      int? picked;
      await t.pumpWidget(
        _app(
          ReevTurnTimeline(
            onSelect: (i) => picked = i,
            turns: const [
              ReevTurn(
                title: 'Fix bug',
                timeLabel: '2m ago',
                statusLabel: 'Done',
              ),
              ReevTurn(
                title: 'Add tests',
                timeLabel: 'now',
                status: ReevTurnStatus.current,
                statusLabel: 'Current',
                selected: true,
              ),
              ReevTurn(
                title: 'Deploy',
                timeLabel: '',
                status: ReevTurnStatus.failed,
                statusLabel: 'Failed',
              ),
            ],
          ),
        ),
      );
      await t.pump();
      final n = t.getSemantics(
        find.bySemanticsLabel(RegExp('Add tests, Current')),
      );
      final d = n.getSemanticsData();
      expect(d.hasFlag(SemanticsFlag.isSelected), isTrue);
      expect(d.hasFlag(SemanticsFlag.isButton), isTrue);
      expect(n.rect.height, greaterThanOrEqualTo(44));
      t.semantics.tap(find.semantics.byLabel(RegExp('Fix bug, Done')));
      expect(picked, 0);
      expect(find.bySemanticsLabel(RegExp('Deploy, Failed')), findsOneWidget);
      h.dispose();
    },
  );

  testWidgets(
    'restore list: one checkbox node per file (no duplicate), checked state exposed',
    (t) async {
      final h = t.ensureSemantics();
      final toggled = <int>[];
      await t.pumpWidget(
        _app(
          ReevRestoreDryRunList(
            changeLabels: const (added: 'A', modified: 'M', deleted: 'D'),
            onToggle: toggled.add,
            files: const [
              ReevRestoreFile(
                path: 'lib/a.dart',
                change: ReevRestoreChange.modified,
                linesLabel: '+2 -1',
              ),
              ReevRestoreFile(
                path: 'lib/b.dart',
                change: ReevRestoreChange.added,
                selected: false,
              ),
            ],
          ),
        ),
      );
      final a = t.getSemantics(find.bySemanticsLabel(RegExp('lib/a.dart')));
      expect(
        a.getSemanticsData().hasFlag(SemanticsFlag.hasCheckedState),
        isTrue,
      );
      expect(a.getSemanticsData().hasFlag(SemanticsFlag.isChecked), isTrue);
      final b = t.getSemantics(find.bySemanticsLabel(RegExp('lib/b.dart')));
      expect(b.getSemanticsData().hasFlag(SemanticsFlag.isChecked), isFalse);
      expect(find.byType(Checkbox).evaluate().length, 2);
      t.semantics.tap(find.semantics.byLabel(RegExp('lib/b.dart')));
      expect(toggled, [1]);
      h.dispose();
    },
  );

  testWidgets(
    'subagent tree: chevron is a labelled button with expanded state; cancel has tooltip',
    (t) async {
      final h = t.ensureSemantics();
      await t.pumpWidget(
        _app(
          ReevSubagentTree(
            statusLabels: const (
              queued: 'Queued',
              running: 'Running',
              done: 'Done',
              failed: 'Failed',
              canceled: 'Canceled',
            ),
            cancelLabel: 'Cancel',
            onCancel: (_) {},
            roots: const [
              ReevSubagent(
                id: 'p',
                name: 'Planner',
                status: ReevSubagentStatus.running,
                children: [
                  ReevSubagent(
                    id: 'c',
                    name: 'Coder',
                    detail: 'editing main.dart',
                    status: ReevSubagentStatus.queued,
                  ),
                ],
              ),
            ],
          ),
        ),
      );
      await t.pump();
      final chev = t
          .getSemantics(find.bySemanticsLabel('Planner').first)
          .getSemanticsData();
      expect(chev.hasFlag(SemanticsFlag.hasExpandedState), isTrue);
      expect(chev.hasFlag(SemanticsFlag.isExpanded), isTrue);
      expect(find.text('Coder'), findsOneWidget);
      t.semantics.tap(find.semantics.byLabel('Planner').first);
      await t.pump();
      expect(find.text('Coder'), findsNothing);
      expect(find.byTooltip('Cancel'), findsWidgets);
      h.dispose();
    },
  );

  for (final dir in TextDirection.values) {
    testWidgets('kits meet tap-target + labelled guidelines @2x ${dir.name}', (
      t,
    ) async {
      final h = t.ensureSemantics();
      await t.pumpWidget(
        _app(
          Column(
            children: [
              ReevTurnTimeline(
                onSelect: (_) {},
                turns: const [
                  ReevTurn(title: 'T', timeLabel: 'x', statusLabel: 'Done'),
                ],
              ),
              ReevSubagentTree(
                statusLabels: const (
                  queued: 'Queued',
                  running: 'Running',
                  done: 'Done',
                  failed: 'Failed',
                  canceled: 'Canceled',
                ),
                cancelLabel: 'Cancel',
                onCancel: (_) {},
                roots: const [
                  ReevSubagent(
                    id: 'p',
                    name: 'P',
                    status: ReevSubagentStatus.running,
                    children: [ReevSubagent(id: 'c', name: 'C')],
                  ),
                ],
              ),
            ],
          ),
          scale: 2,
          dir: dir,
        ),
      );
      await t.pump();
      await expectLater(t, meetsGuideline(iOSTapTargetGuideline));
      await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
      h.dispose();
    });
  }
}
