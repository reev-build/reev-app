import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart' show formatCount;

import '../l10n/app_localization.dart';
import '../shell/subagents_hub.dart';

/// Subagents page: active runs + context policy editor, backed by
/// `host/subagent-runs/*` (see shell/subagents_hub.dart).
class SubagentsScreen extends ConsumerWidget {
  const SubagentsScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final r = context.r;
    final s = ref.watch(subagentRunsProvider);
    final labels = subagentsLabels(r);
    final runs = s.runs
        .map((d) => ReevSubagentRun(
              id: d.id,
              name: d.name,
              state: d.state,
              contextPct: d.contextPct,
              tokensLabel: formatCount(d.tokens),
              depth: d.depth,
              costLabel: d.costLabel,
              turnsLabel: formatCount(d.turns),
              updatedLabel: d.updatedLabel,
              overrideLabel: d.overrideLabel,
            ))
        .toList();
    return Scaffold(
      backgroundColor: context.colors.background,
      appBar: AppBar(title: Text(r.subagentsPageActiveTitle)),
      body: SafeArea(
        child: ReevSubagentsPage(
          state: s.view,
          labels: labels,
          policy: s.policy,
          runs: runs,
          offline: s.offline,
          onStop: (id) => ref.read(subagentRunsProvider.notifier).stop(id),
          onHandoff: (id) =>
              ref.read(subagentRunsProvider.notifier).handoff(id),
          onPolicyChanged: (p) =>
              ref.read(subagentRunsProvider.notifier).setPolicy(p),
          onRetry: () => ref.read(subagentRunsProvider.notifier).refresh(),
        ),
      ),
    );
  }
}
