/// Workflow permission surfaces, ported from the originals:
/// WorkflowPermissionHoles and WorkflowPermissionBlock
/// (WorkflowPermissionBlock.tsx), plus the workflow string table.
library;

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/strings.dart';
import '../logic/subagent_model_label.dart';
import '../logic/thought_levels.dart';
import '../logic/timeline_summary.dart';
import '../logic/workflow_graph.dart';
import '../logic/workflow_ask_settings.dart'
    show WorkflowAskSettingsContent;
import '../logic/workflow_input.dart';
import '../logic/workflow_settings_model_choices.dart';
import '../logic/timeline_holes.dart';
import '../logic/timeline_model.dart';
import 'bidi.dart';
import 'workflow_timeline/ask_settings.dart';
import 'workflow_timeline/card_chrome.dart';
import 'workflow_timeline/lucide_icons.dart';
import 'workflow_timeline/workflow_timeline.dart';

/// One open hole on the workflow timeline (causalityGraph.holes[]).
class WorkflowPermissionHole {
  const WorkflowPermissionHole({required this.siteId, required this.name});
  final String siteId;
  final String name;
}

/// Original WorkflowPermissionHoles: open holes as chips (pen icon + name;
/// type stays off the UI) plus the pause note. Absent entirely with no
/// holes.
class WorkflowPermissionHoles extends StatelessWidget {
  const WorkflowPermissionHoles({super.key, required this.holes});
  final List<WorkflowPermissionHole> holes;

  @override
  Widget build(BuildContext context) {
    if (holes.isEmpty) return const SizedBox.shrink();
    final s = PaneStrings.of(context);
    final colors = context.colors;
    return Wrap(
      key: const Key('workflow-permission-holes'),
      crossAxisAlignment: WrapCrossAlignment.center,
      spacing: 8,
      runSpacing: 4,
      children: [
        Text(s.t('wfHolesLabel'),
            style:
                TextStyle(fontSize: 12, color: colors.foregroundSubtlest)),
        for (final hole in holes)
          Tooltip(
            message: hole.name,
            child: Container(
              key: Key('workflow-permission-hole-${hole.siteId}'),
              height: 24,
              padding: const EdgeInsets.symmetric(horizontal: 8),
              decoration: BoxDecoration(
                color: colors.surface,
                borderRadius: BorderRadius.circular(6),
                border: Border.all(color: colors.border),
              ),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  LucideIcon(LucideGlyph.pen,
                      size: 14, color: colors.foregroundSubtle),
                  const SizedBox(width: 6),
                  Flexible(
                    child: Text(hole.name,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                            fontSize: 12, color: colors.foreground)),
                  ),
                ],
              ),
            ),
          ),
        Text(s.t('wfHolesNote'),
            style:
                TextStyle(fontSize: 12, color: colors.foregroundSubtlest)),
      ],
    );
  }
}

/// The pane's decomposed permission request: the fields
/// WorkflowPermissionBlock reads off ZCodePermissionRequest. The pane has
/// no request object; the host passes requestId, the raw tool input, the
/// display gate fields and the tool-name matchers directly.
class WorkflowPermissionRequest {
  const WorkflowPermissionRequest({
    required this.requestId,
    this.input,
    this.displayKind,
    this.causalityGraph,
    this.displayPayload,
    this.kind,
    this.title,
  });

  final String requestId;

  /// The raw tool input record (request.raw).
  final Object? input;

  /// request.display?.kind ('create_workflow' gates the timeline).
  final String? displayKind;

  /// request.display?.causalityGraph.
  final WorkflowGraph? causalityGraph;

  /// The raw display payload record (request.display), passed through
  /// verbatim; the pane parses it with parseCreateWorkflowDisplay
  /// (create_workflow_display.dart) for the result card.
  final Object? displayPayload;

  /// Wire tool name / kind / title for the amend and fill matchers.
  final String? kind;
  final String? title;
}

/// FormatMessage over the pane string tables for the timeline summary and
/// subagent-model layers: dotted ids route through [paneMessageKey]; the
/// ICU plural ids (card.phases / card.holes) route through the CLDR tables.
String workflowPermissionFormatMessage(PaneStrings s, String id,
    [Map<String, Object>? values]) {
  final key = paneMessageKey(id);
  final count = values?['count'];
  if (count is String &&
      (key == 'chatToolCallWorkflowCardPhases' ||
          key == 'chatToolCallWorkflowCardHoles')) {
    final n = int.tryParse(count.replaceAll(',', '').trim());
    if (n != null) return s.plural(key, n);
  }
  if (values == null) return s.t(key);
  return s.tf(key, values.map((k, v) => MapEntry(k, '$v')));
}

/// Original WorkflowPermissionBlock: header (title question + name +
/// phases detail, no actions) + open holes + amend lineage + settings
/// (plain vs adjustable) + saved-source badge + timeline + script
/// collapsible. No permission actions in this block; it is the read side.
class WorkflowPermissionBlock extends StatefulWidget {
  const WorkflowPermissionBlock({
    super.key,
    required this.request,
    this.settingsDisabled = false,
    this.onSettingsChange,
    this.modelCatalog,
    this.sessionModel,
    this.onSettingsBlockedChange,
  });

  final WorkflowPermissionRequest request;

  /// Original permission.answered: binds the settings fields after the
  /// request is answered. The pane has no answer flow; hosts pass true.
  final bool settingsDisabled;

  /// Original onContentChange (nullable draft): the adjustable settings'
  /// draft, or null on reset; the host merges it into the tool input.
  final ValueChanged<WorkflowAskSettingsContent?>? onSettingsChange;

  /// The host's registry model catalog (build one with
  /// buildWorkflowSettingsModelCatalog). While it is null the adjustable
  /// model line stays the non-selectable sentence: never offer a picker
  /// the agent could not serve.
  final WorkflowSettingsModelCatalog<ThoughtLevelOption>? modelCatalog;

  /// The session's current model (the "session model" entry's name).
  final ({String providerId, String modelId})? sessionModel;

  /// The picked model is still unavailable after the catalog loaded: Allow
  /// waits for another pick (the original's onBlockedChange).
  final ValueChanged<bool>? onSettingsBlockedChange;

  @override
  State<WorkflowPermissionBlock> createState() =>
      _WorkflowPermissionBlockState();
}

class _WorkflowPermissionBlockState extends State<WorkflowPermissionBlock> {
  late bool _scriptOpen;
  late bool _openBasisHasGraph;

  bool get _hasGraph =>
      widget.request.displayKind == 'create_workflow' &&
      (widget.request.causalityGraph?.steps.isNotEmpty ?? false);

  @override
  void initState() {
    super.initState();
    _openBasisHasGraph = _hasGraph;
    // Original useState(!hasGraph): open only when there is no timeline.
    _scriptOpen = !_hasGraph;
  }

  @override
  void didUpdateWidget(covariant WorkflowPermissionBlock oldWidget) {
    super.didUpdateWidget(oldWidget);
    // Original useEffect reset keyed on [hasGraph, requestId].
    if (oldWidget.request.requestId != widget.request.requestId ||
        _hasGraph != _openBasisHasGraph) {
      _openBasisHasGraph = _hasGraph;
      _scriptOpen = !_hasGraph;
    }
  }

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final input = widget.request.input;
    final amend = isAmendWorkflowToolCall(
        kind: widget.request.kind, title: widget.request.title, raw: input);
    final hole = readWorkflowHoleTarget(input);
    final fill = !amend &&
        hole != null &&
        isFillWorkflowHoleToolCall(
            kind: widget.request.kind, title: widget.request.title, raw: input);
    final scriptText = readWorkflowScript(input);
    final workflowName = readWorkflowName(input);
    final saved = readWorkflowSaved(input);
    // Original: amendTarget = amend ? readWorkflowAmendTarget(raw) : void 0
    // (a fill input also carries run_id; the lineage row is amend-only).
    final amendTarget = amend ? readWorkflowAmendTarget(input) : null;
    final predecessor = readWorkflowAmendPredecessor(input);
    final scriptInherited = readWorkflowAmendScriptInherited(input);
    final maxConcurrency = readWorkflowMaxConcurrency(input);
    final subagentModelRaw = readWorkflowSubagentModel(input);
    final adjustable = readWorkflowAdjustableSettings(input);
    final namesModels = workflowScriptNamesModels(input);

    final graph = _hasGraph ? widget.request.causalityGraph : null;
    String format(String id, [Map<String, Object>? values]) =>
        workflowPermissionFormatMessage(s, id, values);

    // The pane graph model carries hole siteIds without names (pared-down
    // display.holes), so labels fall back to the siteId.
    final HoleLabels? labels = graph?.holes == null
        ? null
        : {for (final h in graph!.holes!) h.siteId: h.siteId};
    WorkflowTimelineModel? model;
    if (graph != null) {
      if (fill && hole.holeId != null) {
        final whole = buildWorkflowTimeline(graph, null, labels);
        model = narrowTimelineToFill(whole, hole.holeId!) ?? whole;
      } else {
        model = buildWorkflowTimeline(graph, null, labels);
      }
    }
    final detail =
        model != null ? workflowPhasesDetail(format, model, graph!) : null;
    final describedLabel = subagentModelRaw != null
        ? describeWorkflowSubagentModel(
            subagentModelRaw,
            WorkflowSubagentModelDeps(formatMessage: format),
          )
        : null;
    final described = describedLabel == null
        ? null
        : (
            text: workflowSubagentModelText(format, describedLabel),
            tooltip: workflowSubagentModelTooltip(format, describedLabel),
          );
    final livePredecessor = predecessor != null &&
        isWorkflowAmendPredecessorLive(predecessor);

    final fallback = s.t('wfTcWorkflowFallbackName');
    final titleText =
        fill ? s.t('wfHoleTitle') : amend ? s.t('wfAmendTitle') : s.t('wfTitle');
    final nameText = fill
        ? (hole.name ?? hole.holeId ?? fallback)
        : (workflowName ?? fallback);

    return Padding(
      key: const Key('workflow-permission-block'),
      padding: const EdgeInsets.only(top: 8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          WorkflowCardHeader(
            kind: titleText,
            name: nameText,
            detail: detail,
            expanded: true,
          ),
          if (graph?.holes != null && graph!.holes!.isNotEmpty)
            WorkflowPermissionHoles(holes: [
              for (final h in graph.holes!)
                WorkflowPermissionHole(siteId: h.siteId, name: h.siteId),
            ]),
          if (amendTarget != null)
            _WorkflowAmendLineage(
              target: amendTarget,
              scriptInherited: scriptInherited,
              live: livePredecessor,
            ),
          if (adjustable == null)
            WorkflowAskPlainSettings(
              maxConcurrency: maxConcurrency,
              scriptNamesModels: namesModels,
              subagentModel: described,
            )
          else
            WorkflowAskSettings(
              key: ValueKey('workflow-ask-${widget.request.requestId}'),
              // Without a host catalog the adjustable model line stays the
              // non-selectable sentence; with one it takes the input's own
              // subagent_model flag.
              adjustable: widget.modelCatalog == null
                  ? WorkflowAdjustableSettings(
                      subagentModel: false,
                      defaultConcurrency: adjustable.defaultConcurrency,
                    )
                  : adjustable,
              disabled: widget.settingsDisabled,
              input: input,
              choices: WorkflowSettingsModelChoices<ThoughtLevelOption>(
                formatMessage: format,
                catalog: widget.modelCatalog ??
                    const WorkflowSettingsModelCatalog<ThoughtLevelOption>(
                        ready: true),
                sessionModel: widget.sessionModel,
              ),
              scriptNamesModels: namesModels,
              hasSessionModel: widget.sessionModel != null,
              onBlockedChange: widget.onSettingsBlockedChange,
              onContentChange: widget.onSettingsChange,
            ),
          if (saved != null) WorkflowSavedSourceBadge(saved: saved),
          if (model != null)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 4),
              child: WorkflowTimeline(model: model),
            ),
          if (scriptText != null)
            _WorkflowScriptCollapsible(
              open: _scriptOpen,
              onChanged: (v) => setState(() => _scriptOpen = v),
              scriptText: scriptText,
            ),
        ],
      ),
    );
  }
}

/// The amend lineage row: "Amends NAME [. scriptUnchanged]
/// [. still running, will be stopped]".
class _WorkflowAmendLineage extends StatelessWidget {
  const _WorkflowAmendLineage({
    required this.target,
    required this.scriptInherited,
    required this.live,
  });
  final String target;
  final bool scriptInherited;
  final bool live;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final colors = context.colors;
    final typo = context.typography;
    return Wrap(
      key: const Key('workflow-amend-lineage'),
      spacing: 8,
      runSpacing: 2,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        Text(s.t('wfAmends'),
            style: typo.xs.copyWith(color: colors.foregroundSubtlest)),
        Tooltip(
          message: target,
          child: Text(target,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: typo.monoBase
                  .copyWith(fontSize: 12, color: colors.foregroundSubtlest)),
        ),
        if (scriptInherited)
          Text('\u00B7 ${s.t('wfAmendsScriptUnchanged')}',
              style: typo.xs.copyWith(color: colors.foregroundSubtlest)),
        if (live)
          Text('\u00B7 ${s.t('wfAmendsRunning')}',
              style: typo.xs.copyWith(
                  color: colors.warning, fontWeight: FontWeight.w500)),
      ],
    );
  }
}

/// Original SavedSourceBadge: badge label + saved workflow name, optional
/// path, and the saved args as a key/value grid.
class WorkflowSavedSourceBadge extends StatelessWidget {
  const WorkflowSavedSourceBadge({super.key, required this.saved});
  final WorkflowSavedSource saved;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final colors = context.colors;
    final typo = context.typography;
    final scope =
        saved.scope == 'project' ? s.t('wfSavedScopeProject') : saved.scope;
    final badge =
        scope == null ? s.t('wfSavedBadge') : '${s.t('wfSavedBadge')} \u00B7 $scope';
    final args = saved.args.entries.toList();
    return Container(
      key: const Key('workflow-saved-source'),
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
      decoration: BoxDecoration(
        color: colors.surface,
        border: Border.all(color: colors.border),
        borderRadius: BorderRadius.circular(8),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Text(badge,
                  style: typo.sm.copyWith(
                      color: colors.foregroundSubtle,
                      fontWeight: FontWeight.w500)),
              const SizedBox(width: 8),
              Flexible(
                child: Tooltip(
                  message: saved.path ?? saved.name,
                  child: Text(saved.name,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: typo.monoBase.copyWith(
                          fontSize: 14, color: colors.foregroundSubtlest)),
                ),
              ),
            ],
          ),
          if (saved.path != null) ...[
            const SizedBox(height: 6),
            Tooltip(
              message: saved.path!,
              child: Text(saved.path!,
                  key: const Key('workflow-saved-source-path'),
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: typo.monoBase
                      .copyWith(fontSize: 12, color: colors.foregroundSubtlest)),
            ),
          ],
          if (args.isNotEmpty) ...[
            const SizedBox(height: 6),
            Table(
              key: const Key('workflow-saved-source-args'),
              columnWidths: const {
                0: IntrinsicColumnWidth(),
                1: FlexColumnWidth(),
              },
              defaultVerticalAlignment: TableCellVerticalAlignment.top,
              children: [
                for (final e in args)
                  TableRow(children: [
                    Padding(
                      padding: const EdgeInsetsDirectional.only(end: 12),
                      child: Text(e.key,
                          style: typo.monoBase.copyWith(
                              fontSize: 14,
                              color: colors.foregroundSubtlest)),
                    ),
                    Text(formatWorkflowArgValue(e.value),
                        style: typo.monoBase.copyWith(
                            fontSize: 14, color: colors.foregroundSubtle)),
                  ]),
              ],
            ),
          ],
        ],
      ),
    );
  }
}

/// Original Collapsible around the script: a subtle trigger row and the
/// code block below while open. The open state lives on the block (reset
/// per requestId + hasGraph).
class _WorkflowScriptCollapsible extends StatelessWidget {
  const _WorkflowScriptCollapsible({
    required this.open,
    required this.onChanged,
    required this.scriptText,
  });
  final bool open;
  final ValueChanged<bool> onChanged;
  final String scriptText;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final colors = context.colors;
    final typo = context.typography;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        InkWell(
          key: const Key('workflow-script-toggle'),
          onTap: () => onChanged(!open),
          child: Padding(
            padding: const EdgeInsets.symmetric(vertical: 2),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                AnimatedRotation(
                  turns: open ? 0.25 : 0,
                  duration: const Duration(milliseconds: 150),
                  child: LucideIcon(LucideGlyph.chevronRight,
                      size: 14, color: colors.foregroundSubtlest),
                ),
                const SizedBox(width: 4),
                Text(open ? s.t('wfHideScript') : s.t('wfShowScript'),
                    style: typo.xs.copyWith(
                        color: colors.foregroundSubtlest,
                        fontWeight: FontWeight.w500)),
              ],
            ),
          ),
        ),
        if (open)
          Padding(
            padding: const EdgeInsets.only(top: 6),
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxHeight: 288),
              child: SingleChildScrollView(
                key: const Key('workflow-script-scroll'),
                child: _WorkflowScriptCodeBlock(scriptText: scriptText),
              ),
            ),
          ),
      ],
    );
  }
}

/// Original ai-elements CodeBlock container (rounded-xl bg-background,
/// p-2 pt-0 pb-3) with a line-numbered mono body. INFERRED: the original
/// syntax highlighter (code-viewer.tsx) was absent from every source
/// drop, so the body is plain line-numbered mono text without syntax
/// highlighting; 12px mono at 1.45 line height.
class _WorkflowScriptCodeBlock extends StatelessWidget {
  const _WorkflowScriptCodeBlock({required this.scriptText});
  final String scriptText;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typo = context.typography;
    final lines = scriptText.split('\n');
    TextStyle lineStyle(Color color) =>
        typo.monoBase.copyWith(fontSize: 12, height: 1.45, color: color);
    return LtrIsland(
      child: Container(
        key: const Key('workflow-script-code'),
        padding: const EdgeInsets.fromLTRB(8, 0, 8, 12),
        decoration: BoxDecoration(
          color: colors.background,
          borderRadius: BorderRadius.circular(12),
        ),
        child: SingleChildScrollView(
          scrollDirection: Axis.horizontal,
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Column(
                crossAxisAlignment: CrossAxisAlignment.end,
                children: [
                  for (var i = 0; i < lines.length; i++)
                    Text('${i + 1}',
                        softWrap: false,
                        style: lineStyle(colors.foregroundSubtlest)),
                ],
              ),
              const SizedBox(width: 8),
              Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  for (final line in lines)
                    Text(line.isEmpty ? ' ' : line,
                        softWrap: false,
                        style: lineStyle(colors.foregroundSubtle)),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}
