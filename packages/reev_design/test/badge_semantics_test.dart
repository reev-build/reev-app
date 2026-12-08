import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// English labels, so the announced string below is readable in the test.
final _labels = ReevSubagentsLabels(
  activeTitle: 'Active subagents',
  settingsTitle: 'Context management',
  thresholdTitle: 'Context threshold',
  thresholdHint:
      'The chosen action runs when a run reaches this share of its window.',
  actionTitle: 'At the threshold',
  compactTitle: 'Compact early',
  compactBody: 'The agent summarizes its context and continues in place.',
  handoffTitle: 'Close and hand off',
  handoffBody: 'The agent closes and a new subagent starts with a summary.',
  offTitle: 'Off',
  offBody: 'No automatic action at the threshold.',
  maxDepthTitle: 'Max nesting depth',
  maxDepthHint: 'How many levels of subagents may nest.',
  decreaseLabel: 'Decrease',
  increaseLabel: 'Increase',
  stopLabel: 'Stop',
  handoffLabel: 'Hand off',
  stopConfirmTitle: 'Stop this subagent?',
  stopConfirmBody: (n) => '\$n stops now and cannot resume where it left off.',
  stopConfirmAction: 'Stop',
  stopConfirmCancel: 'Cancel',
  contextLabel: 'Context used',
  tokensCaption: 'Tokens',
  overThreshold: 'Over threshold',
  stateRunning: 'Running',
  stateStopping: 'Stopping',
  stateStopped: 'Stopped',
  stateHandedOff: 'Handed off',
  stateDone: 'Done',
  stateFailed: 'Failed',
  emptyTitle: 'No active subagents',
  errorTitle: 'Could not load subagents',
  retryLabel: 'Retry',
  offlineLabel: 'Offline',
  formatPercent: (p) => '$p%',
  formatNumber: (n) => '$n',
);

/// One running run over its threshold, so the card carries both badges.
const _run = ReevSubagentRun(
  id: 'r1',
  name: 'Deploy v2.1',
  state: ReevRunState.running,
  contextPct: 62,
  tokensLabel: '124k / 200k',
);

Widget _host(Widget child) => MaterialApp(
  theme: ReevTheme.zaiLight(),
  debugShowCheckedModeBanner: false,
  home: Directionality(
    textDirection: TextDirection.ltr,
    child: Scaffold(body: SafeArea(child: child)),
  ),
);

/// The bidi isolates the card puts around numbers, removed so an assertion can
/// name the words a screen reader says.
String _plain(String s) => s.replaceAll(RegExp(r'[\u202A-\u202E\u2066-\u2069]'), '');

void main() {
  testWidgets('a badge announces its label once', (t) async {
    final h = t.ensureSemantics();
    await t.pumpWidget(
      _host(
        const Center(
          child: ReevBadge(status: ReevBadgeStatus.progress, label: 'Running'),
        ),
      ),
    );
    expect(t.getSemantics(find.byType(ReevBadge)).label, 'Running');
    h.dispose();
  });

  testWidgets('a badge merged into a row contributes its label once', (t) async {
    final h = t.ensureSemantics();
    await t.pumpWidget(
      _host(
        const Center(
          child: MergeSemantics(
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Text('Deploy v2.1'),
                SizedBox(width: 8),
                ReevBadge(
                  status: ReevBadgeStatus.warning,
                  label: 'Over threshold',
                ),
              ],
            ),
          ),
        ),
      ),
    );
    final label = _plain(t.getSemantics(find.byType(MergeSemantics)).label);
    expect('Over threshold'.allMatches(label).length, 1);
    expect(label, 'Deploy v2.1\nOver threshold');
    h.dispose();
  });

  testWidgets('a run card announces its state and its warning once', (t) async {
    final h = t.ensureSemantics();
    await t.pumpWidget(
      _host(
        ReevSubagentsPage(
          state: ReevViewState.content,
          labels: _labels,
          policy: const ReevSubagentPolicy(),
          runs: const [_run],
          onStop: (_) {},
          onHandoff: (_) {},
          onPolicyChanged: (_) {},
          onRetry: () {},
        ),
      ),
    );
    await t.pumpAndSettle();
    final cards = find.bySemanticsLabel(RegExp('Context used'));
    expect(cards, findsOneWidget);
    final label = _plain(t.getSemantics(cards.first).label);
    // A screen reader said "Running running" and "Over threshold over
    // threshold" on every card while the badge announced itself twice.
    expect('Running'.allMatches(label).length, 1, reason: label);
    expect('Over threshold'.allMatches(label).length, 1, reason: label);
    // The whole announced string, in order: what a screen reader says for one
    // card. Named exactly so a duplicate word anywhere in the card fails here.
    expect(
      label,
      'Deploy v2.1\nRunning\nOver threshold\n62%\nContext used\n'
      'Tokens 124k / 200k',
    );
    h.dispose();
  });
}
