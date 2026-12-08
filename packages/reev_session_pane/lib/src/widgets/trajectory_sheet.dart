import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/strings.dart';
import '../logic/trajectory_model.dart';
import 'bidi.dart';

/// Reduced ModelTrajectory sheet: a read-only, chronological list of the
/// session's model calls. Tap a call for its detail; a plain text filter
/// narrows the list. No split panes, expansion menus or virtualization (the
/// original's ModelTrajectorySearch / highlight machinery is out of scope).
class ModelTrajectorySheet extends StatefulWidget {
  const ModelTrajectorySheet(
      {super.key, required this.records, this.truncated = false});

  final List<TrajectoryRecord> records;

  /// The answer this sheet was opened with was cut, so this list is not every call of the session:
  /// the per-turn ceiling stopped recording, the limit asked for kept only the newest, or the file
  /// bound rolled the oldest away. A sheet that showed 200 calls and said nothing would look
  /// complete and be partial, which is the one thing a diagnostic surface must not do. The sentence
  /// it draws says only what is true in all three cases, because they drop from different ends.
  final bool truncated;

  static Future<void> show(BuildContext context,
      {required List<TrajectoryRecord> records, bool truncated = false}) {
    return showReevSheet<void>(
      context: context,
      builder: (_) =>
          ModelTrajectorySheet(records: records, truncated: truncated),
    );
  }

  @override
  State<ModelTrajectorySheet> createState() => _ModelTrajectorySheetState();
}

class _ModelTrajectorySheetState extends State<ModelTrajectorySheet> {
  final TextEditingController _filter = TextEditingController();
  final Set<String> _open = {};

  @override
  void dispose() {
    _filter.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final items = resolveTrajectoryTimelineItems(widget.records);
    final query = _filter.text.trim().toLowerCase();
    final visible = query.isEmpty
        ? items
        : [
            for (final item in items)
              if (trajectorySearchText(item.record)
                  .toLowerCase()
                  .contains(query))
                item,
          ];
    final summary = summarizeTrajectoryRecords(widget.records);
    return ReevSheet(
      title: Text(s.t('modelTrajectoryTitle')),
      child: ConstrainedBox(
        constraints:
            BoxConstraints(maxHeight: MediaQuery.sizeOf(context).height * 0.7),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            ReevTextField(
              key: const Key('trajectory-filter'),
              controller: _filter,
              hint: s.t('modelTrajectorySearchPlaceholder'),
              onChanged: (_) => setState(() {}),
            ),
            const SizedBox(height: 8),
            _SummaryLine(summary: summary, callCount: widget.records.length),
            if (widget.truncated) ...[
              const SizedBox(height: 6),
              Text(
                s.t('modelTrajectoryTruncated'),
                key: const Key('trajectory-truncated'),
                style: context.typography.caption
                    .copyWith(color: context.colors.foregroundSubtle),
              ),
            ],
            const SizedBox(height: 8),
            Flexible(
              child: visible.isEmpty
                  ? TrajectoryEmptyState(
                      text: s.t('modelTrajectoryEmpty'),
                    )
                  : ListView.separated(
                      shrinkWrap: true,
                      itemCount: visible.length,
                      separatorBuilder: (_, __) => const SizedBox(height: 6),
                      itemBuilder: (_, i) => TrajectoryCallCard(
                        item: visible[i],
                        index: i,
                        open: _open.contains(visible[i].key),
                        onToggle: () => setState(() {
                          final key = visible[i].key;
                          if (!_open.remove(key)) _open.add(key);
                        }),
                      ),
                    ),
            ),
          ],
        ),
      ),
    );
  }
}

class _SummaryLine extends StatelessWidget {
  const _SummaryLine({required this.summary, required this.callCount});

  final ({int totalTokens, List<String> models}) summary;
  final int callCount;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final c = context.colors;
    final type = context.typography;
    final parts = <String>[
      s.trajSummaryCalls(callCount),
      ...summary.models,
      if (summary.totalTokens > 0)
        '${_grouped(summary.totalTokens)} · ${s.t('modelTrajectorySummaryTokens')}',
    ];
    return Text(
      parts.join(' · '),
      maxLines: 2,
      overflow: TextOverflow.ellipsis,
      style: type.xs.copyWith(color: c.foregroundSubtle),
    );
  }
}

String _grouped(int n) {
  final digits = n.toString();
  final buffer = StringBuffer();
  for (var i = 0; i < digits.length; i++) {
    if (i > 0 && (digits.length - i) % 3 == 0) buffer.write(',');
    buffer.write(digits[i]);
  }
  return buffer.toString();
}

/// One model call: header row, tap to reveal input + output.
class TrajectoryCallCard extends StatelessWidget {
  const TrajectoryCallCard({
    super.key,
    required this.item,
    required this.index,
    required this.open,
    required this.onToggle,
  });

  final TrajectoryTimelineItem item;
  final int index;
  final bool open;
  final VoidCallback onToggle;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final c = context.colors;
    final type = context.typography;
    final record = item.record;
    final mono = type.monoBase;
    return Material(
      color: open ? c.card : c.surface,
      borderRadius: BorderRadius.circular(10),
      child: InkWell(
        borderRadius: BorderRadius.circular(10),
        onTap: onToggle,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Row(
                children: [
                  Text('${index + 1}',
                      style: mono.copyWith(
                          fontSize: 11.5, color: c.foregroundSubtlest)),
                  const SizedBox(width: 8),
                  _SourceBadge(kind: record.callSourceKind),
                  const SizedBox(width: 8),
                  if (record.modelId != null)
                    Flexible(
                      child: Text(record.modelId!,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: mono.copyWith(
                              fontSize: 11.5, color: c.foregroundSubtle)),
                    ),
                  const Spacer(),
                  if (record.startedAt != null)
                    Text(formatTrajectoryClockTime(record.startedAt!),
                        style: mono.copyWith(
                            fontSize: 11.5, color: c.foregroundSubtlest)),
                  if (record.durationMs != null) ...[
                    const SizedBox(width: 6),
                    Text(formatTrajectoryDuration(record.durationMs!),
                        style: mono.copyWith(
                            fontSize: 11.5, color: c.foregroundSubtlest)),
                  ],
                  const SizedBox(width: 6),
                  Icon(
                    open ? Icons.keyboard_arrow_up : Icons.keyboard_arrow_down,
                    size: 16,
                    color: c.foregroundSubtle,
                  ),
                ],
              ),
              if (record.truncated ||
                  _finishKey(record.finishReason) != null ||
                  record.usage != null) ...[
                const SizedBox(height: 4),
                Row(
                  children: [
                    // A call the host cut to a cap says so on its own card: the
                    // answer-level notice is about how many calls are here, this one
                    // is about this call being shorter than what the model saw.
                    if (record.truncated)
                      _CutBadge(label: s.t('modelTrajectoryRecordCut')),
                    if (record.truncated &&
                        _finishKey(record.finishReason) != null)
                      const SizedBox(width: 6),
                    if (_finishKey(record.finishReason) != null)
                      Text(
                        s.t('modelTrajectoryFinish${_finishKey(record.finishReason)}'),
                        style: type.xs.copyWith(color: c.foregroundSubtlest),
                      ),
                    // The badges keep the right edge; the marker keeps its own
                    // width instead of being squeezed by the spacer.
                    const SizedBox(width: 8),
                    Expanded(
                      child: Align(
                        alignment: AlignmentDirectional.centerEnd,
                        child: TrajectoryUsageBadges(usage: record.usage),
                      ),
                    ),
                  ],
                ),
              ],
              if (open) ...[
                const SizedBox(height: 8),
                _SectionLabel(label: s.t('modelTrajectoryInputSection')),
                for (final message in item.inputMessages)
                  TrajectoryMessageView(message: message),
                if (item.inputMessages.isEmpty)
                  Text('—',
                      style: type.xs.copyWith(color: c.foregroundSubtlest)),
                if (record.responseMessage != null) ...[
                  const SizedBox(height: 6),
                  _SectionLabel(label: s.t('modelTrajectoryOutputSection')),
                  TrajectoryMessageView(message: record.responseMessage!),
                ],
              ],
            ],
          ),
        ),
      ),
    );
  }
}

String? _finishKey(String? reason) => switch (reason) {
      'stop' => 'Stop',
      'length' => 'Length',
      'toolCalls' => 'ToolCalls',
      'contentFilter' => 'ContentFilter',
      _ => null,
    };

/// The marker a cut call carries: same tag shape as the source badge, so it
/// reads as metadata about the call rather than as a label on it.
class _CutBadge extends StatelessWidget {
  const _CutBadge({required this.label});

  final String label;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final type = context.typography;
    return Container(
      key: const Key('trajectory-record-truncated'),
      padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 1),
      decoration: BoxDecoration(
        color: c.tag,
        borderRadius: BorderRadius.circular(6),
      ),
      child: Text(label,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: type.xs.copyWith(color: c.foregroundSubtle, fontSize: 10.5)),
    );
  }
}

class _SourceBadge extends StatelessWidget {
  const _SourceBadge({this.kind});

  final String? kind;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final c = context.colors;
    final type = context.typography;
    final key = switch (kind) {
      'main' => 'modelTrajectorySourceMain',
      'subagent' => 'modelTrajectorySourceSubagent',
      'compact' => 'modelTrajectorySourceCompact',
      'sidecar' => 'modelTrajectorySourceSidecar',
      'promptEnhance' => 'modelTrajectorySourcePromptEnhance',
      'sessionTitle' => 'modelTrajectorySourceSessionTitle',
      'targetCompletion' => 'modelTrajectorySourceTargetCompletion',
      _ => 'modelTrajectorySourceUnknown',
    };
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 1),
      decoration: BoxDecoration(
        color: c.tag,
        borderRadius: BorderRadius.circular(6),
      ),
      child: Text(s.t(key),
          maxLines: 1,
          style: type.xs.copyWith(color: c.foregroundSubtle, fontSize: 10.5)),
    );
  }
}

class _SectionLabel extends StatelessWidget {
  const _SectionLabel({required this.label, this.meta});

  final String label;
  final Widget? meta;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final type = context.typography;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 4),
      child: Row(
        children: [
          Flexible(
            child: Text(label,
                style: type.monoBase.copyWith(
                    fontSize: 11.5,
                    fontWeight: FontWeight.w500,
                    color: c.foregroundSubtle)),
          ),
          if (meta != null) ...[
            const SizedBox(width: 6),
            Flexible(child: meta!),
          ],
        ],
      ),
    );
  }
}

/// Role label (colored per ModelTrajectoryRoleStyles.ts) plus the message's
/// content parts.
class TrajectoryMessageView extends StatelessWidget {
  const TrajectoryMessageView({super.key, required this.message});

  final TrajectoryMessage message;

  Color _roleColor(BuildContext context) {
    final c = context.colors;
    final d = context.domainColors;
    return switch (message.role) {
      'system' => c.foregroundSubtle,
      'user' => d.trajectoryUser.withValues(alpha: 0.8),
      'assistant' => d.trajectoryAssistant.withValues(alpha: 0.8),
      'tool' => d.trajectoryToolResult.withValues(alpha: 0.8),
      _ => c.foregroundSubtle,
    };
  }

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final type = context.typography;
    final roleLabel = s.t(switch (message.role) {
      'system' => 'modelTrajectoryRoleSystem',
      'user' => 'modelTrajectoryRoleUser',
      'assistant' => 'modelTrajectoryRoleAssistant',
      'tool' => 'modelTrajectoryRoleTool',
      _ => 'modelTrajectoryRoleSystem',
    });
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(roleLabel,
              style: type.monoBase
                  .copyWith(fontSize: 11, color: _roleColor(context))),
          const SizedBox(height: 2),
          for (final part in message.parts)
            TrajectoryContentPartView(part: part),
        ],
      ),
    );
  }
}

/// Port of ContentPartView (ModelTrajectoryPaneDetails.tsx).
class TrajectoryContentPartView extends StatelessWidget {
  const TrajectoryContentPartView({super.key, required this.part});

  final TrajectoryPart part;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final c = context.colors;
    final type = context.typography;
    switch (part) {
      case TrajectoryTextPart(:final text):
        if (text.isEmpty) return const SizedBox.shrink();
        return Padding(
          padding: const EdgeInsets.only(bottom: 4),
          child: Text(text.trim(),
              style: type.sm.copyWith(color: c.foreground, height: 1.5)),
        );
      case TrajectoryReasoningPart(:final text):
        if (text.isEmpty) return const SizedBox.shrink();
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            _SectionLabel(label: s.t('modelTrajectoryReasoning')),
            Text(text,
                style: type.monoBase.copyWith(
                    fontSize: 12, color: c.foregroundSubtle, height: 1.5)),
          ],
        );
      case TrajectoryToolCallPart(
          :final toolCallId,
          :final toolName,
          :final input
        ):
        return _ToolPayload(
          label: '${s.t('modelTrajectoryToolCall')} · $toolName',
          id: toolCallId,
          payloadLabel: s.t('modelTrajectoryToolInput'),
          value: input,
        );
      case TrajectoryToolResultPart(
          :final toolCallId,
          :final toolName,
          :final output
        ):
        return _ToolPayload(
          label: toolName != null
              ? '${s.t('modelTrajectoryToolResult')} · $toolName'
              : s.t('modelTrajectoryToolResult'),
          id: toolCallId,
          payloadLabel: s.t('modelTrajectoryToolOutput'),
          value: output,
        );
      case TrajectoryImagePart(:final mediaType):
        return Text(
          '[image${mediaType != null ? ' · $mediaType' : ''}]',
          style: type.sm
              .copyWith(color: c.foregroundSubtle, fontStyle: FontStyle.italic),
        );
      case TrajectoryRawPart(:final raw):
        return _CodeBlock(value: formatTrajectoryValue(raw));
    }
  }
}

class _ToolPayload extends StatelessWidget {
  const _ToolPayload({
    required this.label,
    required this.payloadLabel,
    required this.value,
    this.id,
  });

  final String label;
  final String payloadLabel;
  final Object? value;
  final String? id;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final c = context.colors;
    final type = context.typography;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _SectionLabel(
          label: label,
          meta: id == null
              ? null
              : Text('${s.t('modelTrajectoryToolId')}: $id',
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: type.monoBase
                      .copyWith(fontSize: 10.5, color: c.foregroundSubtle)),
        ),
        Container(
          margin: const EdgeInsets.only(bottom: 4),
          padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
          decoration: BoxDecoration(
            color: c.card,
            border: Border.all(color: c.border),
            borderRadius: BorderRadius.circular(8),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(payloadLabel,
                  style: type.sm.copyWith(
                      color: c.foregroundSubtle, fontWeight: FontWeight.w500)),
              const SizedBox(height: 4),
              _CodeBlock(value: formatTrajectoryValue(value)),
            ],
          ),
        ),
      ],
    );
  }
}

class _CodeBlock extends StatelessWidget {
  const _CodeBlock({required this.value});

  final String value;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final type = context.typography;
    return Container(
      constraints: const BoxConstraints(maxHeight: 256),
      width: double.infinity,
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
      decoration: BoxDecoration(
        color: c.surface,
        borderRadius: BorderRadius.circular(6),
      ),
      child: SingleChildScrollView(
        child: LtrIsland(
          child: Text(
            value.isEmpty ? '—' : value,
            style: type.monoBase
                .copyWith(fontSize: 12, color: c.foreground, height: 1.5),
          ),
        ),
      ),
    );
  }
}

/// Port of UsageBadges: "in n  out m" as one mono chip.
class TrajectoryUsageBadges extends StatelessWidget {
  const TrajectoryUsageBadges({super.key, this.usage});

  final TrajectoryUsage? usage;

  @override
  Widget build(BuildContext context) {
    final usage = this.usage;
    if (usage == null) return const SizedBox.shrink();
    final s = PaneStrings.of(context);
    final c = context.colors;
    final type = context.typography;
    final parts = <String>[
      if (usage.inputTokens != null)
        s
            .t('modelTrajectoryUsageInput')
            .replaceAll('{count}', _grouped(usage.inputTokens!)),
      if (usage.outputTokens != null)
        s
            .t('modelTrajectoryUsageOutput')
            .replaceAll('{count}', _grouped(usage.outputTokens!)),
    ];
    if (parts.isEmpty) return const SizedBox.shrink();
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 1),
      decoration: BoxDecoration(
        border: Border.all(color: c.border),
        borderRadius: BorderRadius.circular(6),
      ),
      child: Text(parts.join('  '),
          style: type.monoBase
              .copyWith(fontSize: 10.5, color: c.foregroundSubtle)),
    );
  }
}

/// Port of EmptyState.
class TrajectoryEmptyState extends StatelessWidget {
  const TrajectoryEmptyState(
      {super.key, required this.text, this.detail, this.error = false});

  final String text;
  final String? detail;
  final bool error;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final type = context.typography;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 40),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(text,
              textAlign: TextAlign.center,
              style: type.base
                  .copyWith(color: error ? c.destructive : c.foregroundSubtle)),
          if (detail != null)
            Text(detail!,
                textAlign: TextAlign.center,
                style: type.monoBase
                    .copyWith(fontSize: 12, color: c.foregroundSubtlest)),
        ],
      ),
    );
  }
}
