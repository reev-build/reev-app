import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'strings.dart';
import 'views.dart';

ReevBadgeStatus _toolBadge(String s) => switch (s) {
      'success' => ReevBadgeStatus.success,
      'error' => ReevBadgeStatus.destructive,
      'pendingApproval' => ReevBadgeStatus.warning,
      'cancelled' => ReevBadgeStatus.idle,
      _ => ReevBadgeStatus.progress,
    };

Widget _card(BuildContext context, {required Widget child}) {
  final colors = context.colors;
  return Container(
    width: double.infinity,
    padding: const EdgeInsetsDirectional.symmetric(horizontal: ReevSpacing.s3, vertical: ReevSpacing.s2),
    decoration: BoxDecoration(
      color: colors.card,
      borderRadius: context.shape.lgRadius,
      border: Border.all(color: colors.cardBorder),
    ),
    child: child,
  );
}

/// toolCall fallback card (the per-tool renderers live in the tool-call
/// track and plug in through [rendererFor]). Header: tool name + status
/// badge; body (tap to expand): input, output or error.
class ReevToolCallRow extends StatefulWidget {
  const ReevToolCallRow({super.key, required this.view, this.rendererFor});
  final ToolCallView view;
  final Widget? Function(BuildContext, ToolCallView)? rendererFor;
  @override
  State<ReevToolCallRow> createState() => _ReevToolCallRowState();
}

class _ReevToolCallRowState extends State<ReevToolCallRow> {
  // Reference ToolLayout: auto-open while running, auto-collapse once on
  // the running -> complete edge; manual toggles after that are kept.
  bool _open = false;
  bool _wasRunning = false;

  @override
  void initState() {
    super.initState();
    _wasRunning = widget.view.status == 'running';
    _open = _wasRunning;
  }

  @override
  void didUpdateWidget(ReevToolCallRow old) {
    super.didUpdateWidget(old);
    final running = widget.view.status == 'running';
    if (_wasRunning && !running && _open) {
      setState(() => _open = false);
    }
    _wasRunning = running;
  }

  @override
  Widget build(BuildContext context) {
    final custom = widget.rendererFor?.call(context, widget.view);
    if (custom != null) return custom;
    final v = widget.view;
    final colors = context.colors;
    final t = ReevRowStrings.of(context);
    final mono = context.typography.monoBase.copyWith(color: colors.foregroundSubtle);
    final detail = v.errorMessage ?? v.outputText;
    return _card(
      context,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          InkWell(
            onTap: () => setState(() => _open = !_open),
            child: ConstrainedBox(
              constraints: const BoxConstraints(minHeight: ReevSpacing.minTouchTarget - 16),
              child: Row(children: [
                Icon(Icons.build_outlined, size: 16, color: colors.foregroundSubtle),
                const SizedBox(width: ReevSpacing.s2),
                Expanded(
                  child: Text(v.toolName,
                      style: context.typography.base.copyWith(color: colors.foreground, fontWeight: FontWeight.w600)),
                ),
                const SizedBox(width: ReevSpacing.s2),
                ReevBadge(status: _toolBadge(v.status), label: t('chat.row.tool.status.${v.status}')),
                Icon(_open ? Icons.expand_less : Icons.expand_more, size: 18, color: colors.foregroundSubtle),
              ]),
            ),
          ),
          // Reference ToolCallBlocks/fallback: a failed tool shows the
          // failure reason on the collapsed surface, not only on expand.
          if (!_open &&
              (v.status == 'failed' || v.status == 'error') &&
              v.errorMessage != null &&
              v.errorMessage!.isNotEmpty)
            Padding(
              padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s1),
              child: Text(
                v.errorMessage!.split('\n').first,
                maxLines: 2,
                overflow: TextOverflow.ellipsis,
                style: context.typography.sm.copyWith(color: colors.destructive),
              ),
            ),
          if (_open) ...[
            if (v.inputText.isNotEmpty) Text(v.inputText, style: mono),
            if (detail != null && detail.isNotEmpty)
              Padding(
                padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s1),
                child: Text(detail,
                    style: mono.copyWith(color: v.errorMessage != null ? colors.destructive : colors.foregroundSubtle)),
              ),
          ],
        ],
      ),
    );
  }
}

/// artifact card: file icon, name, "TYPE · N bytes".
class ReevArtifactRow extends StatelessWidget {
  const ReevArtifactRow({super.key, required this.view});
  final ArtifactView view;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = ReevRowStrings.of(context);
    return _card(
      context,
      child: Row(children: [
        Icon(Icons.insert_drive_file_outlined, size: 16, color: colors.foregroundSubtle),
        const SizedBox(width: ReevSpacing.s2),
        Expanded(
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text('\u2066${view.displayName}\u2069',
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: context.typography.base.copyWith(color: colors.foreground)),
            Text('\u2066${view.artifactType.toUpperCase()}\u2069 · \u2068${t.size(view.sizeBytes)}\u2069',
                style: context.typography.sm.copyWith(color: colors.foregroundSubtle)),
          ]),
        ),
      ]),
    );
  }
}

/// subagent: the original keeps only a muted fallback summary line (the
/// paired Agent/Task tool row owns drill-down).
class ReevSubagentRow extends StatelessWidget {
  const ReevSubagentRow({super.key, required this.view});
  final SubagentView view;
  @override
  Widget build(BuildContext context) {
    final t = ReevRowStrings.of(context);
    final tail = view.summaryText.isEmpty ? '' : ' — ${view.summaryText}';
    return Text(
      '${view.subagentType} · ${t('chat.row.subagent.${view.status}')}$tail',
      style: context.typography.sm.copyWith(color: context.colors.foregroundSubtle),
    );
  }
}

/// hookInvocation: collapsed "Hooks · PreToolUse · N · state"; expands to
/// one line per execution with source and outcome.
class ReevHookInvocationRow extends StatefulWidget {
  const ReevHookInvocationRow({super.key, required this.view});
  final HookInvocationView view;
  @override
  State<ReevHookInvocationRow> createState() => _ReevHookInvocationRowState();
}

class _ReevHookInvocationRowState extends State<ReevHookInvocationRow> {
  bool _open = false;
  String _state(ReevRowStrings t, String state, String? outcome) {
    final k = switch (outcome) {
      'blocked' => 'blocked',
      'failed' => 'failed',
      'cancelled' => 'cancelled',
      'timed_out' => 'timedOut',
      _ => state == 'running' ? 'running' : state == 'failed' ? 'failed' : 'completed',
    };
    return t('chat.hooks.state.$k');
  }

  @override
  Widget build(BuildContext context) {
    final v = widget.view;
    final colors = context.colors;
    final t = ReevRowStrings.of(context);
    final sub = context.typography.sm.copyWith(color: colors.foregroundSubtle);
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      InkWell(
        onTap: () => setState(() => _open = !_open),
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: ReevSpacing.minTouchTarget),
          child: Row(children: [
            Icon(Icons.webhook_outlined, size: 16, color: colors.foregroundSubtle),
            const SizedBox(width: ReevSpacing.s2),
            Expanded(
              child: Text(
                '${t('chat.hooks.label')} · \u2066${v.eventName}\u2069 · ${v.hookCount} · ${_state(t, v.state, null)}',
                style: sub,
              ),
            ),
            if (v.state == 'running') const ReevWorkingDot(),
            Icon(_open ? Icons.expand_less : Icons.expand_more, size: 18, color: colors.foregroundSubtle),
          ]),
        ),
      ),
      if (_open)
        for (final e in v.executions)
          Padding(
            padding: const EdgeInsetsDirectional.only(start: ReevSpacing.s5, bottom: ReevSpacing.s1),
            child: Text(
              '${e.displayName} · ${t('chat.hooks.source.${e.sourceKind}')} · ${_state(t, e.state, e.outcome)}'
              '${e.blockReason != null ? ' — ${e.blockReason}' : ''}',
              style: sub,
            ),
          ),
    ]);
  }
}
