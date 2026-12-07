/// WorkflowAskSettingsParts.tsx + WorkflowAskSettingsLines.tsx: the
/// confirmation window's two run settings as sentences whose values are
/// controls — "Subagents run on [model ▾] [thinking ▾]" and
/// "At most [- 4 +] subagents at once · default 13".
///
/// The model line has both of the original's branches. Without a catalog
/// (`selectable` false) it renders the non-selectable sentence — it says
/// what will happen, never offers a control the agent could not serve.
/// With a catalog (the host passes one built by
/// buildWorkflowSettingsModelCatalog) the sentence's value becomes the
/// ModelConfigSelect / ThoughtLevelCycleControl chips of
/// ask_model_chips.dart; a selected model the loaded catalog no longer
/// lists blocks Allow (onBlockedChange) until the user picks another — the
/// same rule as the settings popover's Apply.
///
/// Untouched values sit quietly in the sentence; a changed line goes
/// medium-weight and grows a "· was X ↺" tail whose ↺ returns the line to
/// its start. The draft lives here and reaches PermissionDialog via
/// onContentChange (it puts it in the Allow reply's `content`); the parent
/// remounts by requestId, nothing follows inputs with effects.
library;

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../../l10n/strings.dart';
import '../../logic/subagent_model_label.dart';
import '../../logic/thought_levels.dart';
import '../../logic/workflow_ask_settings.dart';
import '../../logic/workflow_input.dart';
import '../../logic/workflow_run_settings.dart';
import '../../logic/workflow_settings_model_choices.dart';
import 'ask_model_chips.dart';
import 'card_chrome.dart';
import 'lucide_icons.dart';

/// The line's wrap contract: flex-wrap items-center gap-x-1.5 gap-y-1,
/// min-h-6, text-ui-sm foregroundSubtle.
class _AskLine extends StatelessWidget {
  const _AskLine(
      {required this.testId, required this.changed, required this.children});

  final String testId;
  final bool changed;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    return ConstrainedBox(
      constraints: const BoxConstraints(minHeight: 24),
      child: Wrap(
        key: Key(testId),
        spacing: 6,
        runSpacing: 4,
        crossAxisAlignment: WrapCrossAlignment.center,
        children: children,
      ),
    );
  }
}

/// WorkflowAskWasTail: "· was X ↺", only on a changed line; ↺ returns the
/// line to its start. The button is icon-only: the tooltip names it (spec:
/// "Back to the proposed value").
class WorkflowAskWasTail extends StatelessWidget {
  const WorkflowAskWasTail({
    super.key,
    required this.disabled,
    required this.onReset,
    required this.testId,
    required this.value,
  });

  final bool disabled;
  final VoidCallback onReset;
  final String testId;
  final String value;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final t = context.typography;
    final c = context.colors;
    final resetLabel = s.t('chatPermissionWorkflowSettingsReset');
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Flexible(
          child: Text(
            '· ${s.tf('chatPermissionWorkflowSettingsWas', {'value': value})}',
            key: Key('$testId-was'),
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: t.sm.copyWith(color: c.foregroundSubtlest),
          ),
        ),
        const SizedBox(width: 2),
        GhostIconButton(
          key: Key('$testId-reset'),
          tooltip: resetLabel,
          boxSize: 20,
          onTap: disabled ? null : onReset,
          child: LucideIcon(LucideGlyph.undo2,
              size: 12, color: c.foregroundSubtlest),
        ),
      ],
    );
  }
}

/// WorkflowAskBoundLine: "At most [- 4 +] subagents at once · default 13".
/// The default concurrency only writes "· default N" and judges "= default";
/// it is not the stepper's cap.
class WorkflowAskBoundLine extends StatefulWidget {
  const WorkflowAskBoundLine({
    super.key,
    required this.bound,
    required this.changed,
    required this.disabled,
    required this.initial,
    required this.onChange,
    required this.onReset,
    this.defaultConcurrency,
  });

  final int? bound;
  final bool changed;
  final int? defaultConcurrency;
  final bool disabled;
  final int? initial;
  final ValueChanged<int> onChange;
  final VoidCallback onReset;

  @override
  State<WorkflowAskBoundLine> createState() => _WorkflowAskBoundLineState();
}

class _WorkflowAskBoundLineState extends State<WorkflowAskBoundLine> {
  late final TextEditingController _controller =
      TextEditingController(text: widget.bound?.toString() ?? '');

  @override
  void didUpdateWidget(WorkflowAskBoundLine old) {
    super.didUpdateWidget(old);
    final want = widget.bound?.toString() ?? '';
    if (_controller.text != want) {
      _controller.value = TextEditingValue(
        text: want,
        selection: TextSelection.collapsed(offset: want.length),
      );
    }
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final t = context.typography;
    final c = context.colors;
    final bound = widget.bound;
    final String? tail = widget.defaultConcurrency == null
        ? (bound == null
            ? s.t('chatPermissionWorkflowSettingsLimitNone')
            : null)
        : bound == widget.defaultConcurrency
            ? s.t('chatToolCallWorkflowRunSettingsLimitAtDefault')
            : s.tf('chatToolCallWorkflowRunSettingsLimitDefault',
                {'n': '${widget.defaultConcurrency}'});
    final initialText = widget.initial == null
        ? s.t('chatPermissionWorkflowSettingsLimitNone')
        : '${widget.initial}';
    final inputStyle = t.monoBase.copyWith(
      fontSize: t.sm.fontSize,
      fontWeight: widget.changed ? FontWeight.w500 : null,
      color: c.foreground,
      fontFeatures: const [FontFeature.tabularFigures()],
    );
    return _AskLine(
      testId: 'workflow-permission-settings-bound',
      changed: widget.changed,
      children: [
        Text(s.t('chatPermissionWorkflowSettingsLimitLead'),
            style: t.sm.copyWith(color: c.foregroundSubtle)),
        // InputGroup (h-6 w-auto shrink-0): INFERRED chrome — input-group.tsx
        // is absent from every drop; ported as the ask-chip vocabulary
        // (rounded-md border + surface).
        Container(
          height: 24,
          decoration: BoxDecoration(
            color: c.surface,
            border: Border.all(color: c.border),
            borderRadius: BorderRadius.circular(6),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              GhostIconButton(
                key: const Key('workflow-permission-settings-bound-decrease'),
                tooltip: s.t('chatToolCallWorkflowRunSettingsLimitDecrease'),
                boxSize: 20,
                onTap: widget.disabled || bound == null || bound <= 1
                    ? null
                    : () => widget
                        .onChange(clampWorkflowRunSettingsBound(bound - 1)),
                child: LucideIcon(LucideGlyph.minus,
                    size: 12, color: c.foregroundSubtle),
              ),
              SizedBox(
                width: 30,
                height: 24,
                child: Center(
                  child: TextField(
                    key: const Key('workflow-permission-settings-bound-value'),
                    controller: _controller,
                    enabled: !widget.disabled,
                    keyboardType: TextInputType.number,
                    textAlign: TextAlign.center,
                    style: inputStyle,
                    decoration: const InputDecoration.collapsed(hintText: '—'),
                    onChanged: (v) {
                      final parsed = int.tryParse(v);
                      if (parsed != null) {
                        widget.onChange(clampWorkflowRunSettingsBound(parsed));
                      }
                    },
                  ),
                ),
              ),
              GhostIconButton(
                key: const Key('workflow-permission-settings-bound-increase'),
                tooltip: s.t('chatToolCallWorkflowRunSettingsLimitIncrease'),
                boxSize: 20,
                onTap: widget.disabled || bound == null
                    ? null
                    : () => widget
                        .onChange(clampWorkflowRunSettingsBound(bound + 1)),
                child: LucideIcon(LucideGlyph.plus,
                    size: 12, color: c.foregroundSubtle),
              ),
            ],
          ),
        ),
        Text(s.t('chatPermissionWorkflowSettingsLimitTrail'),
            style: t.sm.copyWith(color: c.foregroundSubtle)),
        if (tail != null)
          Text('· $tail',
              key: const Key('workflow-permission-settings-bound-tail'),
              style: t.sm.copyWith(color: c.foregroundSubtlest)),
        if (widget.changed)
          WorkflowAskWasTail(
            disabled: widget.disabled,
            onReset: widget.onReset,
            testId: 'workflow-permission-settings-bound',
            value: initialText,
          ),
      ],
    );
  }
}

/// WorkflowAskPlainSettings: the plain-text conditional lines when the
/// block is absent (old agent): only the fields the call set, model above,
/// bound below, text-ui-xs subtlest. Same order as the adjustable pair so
/// both window generations read as the same thing. The model says its
/// resolved name; the canonical string only goes in the tooltip.
class WorkflowAskPlainSettings extends StatelessWidget {
  const WorkflowAskPlainSettings({
    super.key,
    this.maxConcurrency,
    this.scriptNamesModels = false,
    this.subagentModel,
  });

  final int? maxConcurrency;

  /// The script names models for some subagents: the model sentence says
  /// "by default" (it no longer speaks for every subagent).
  final bool scriptNamesModels;

  /// The resolved model words; the tooltip carries the canonical string.
  final ({String text, String tooltip})? subagentModel;

  @override
  Widget build(BuildContext context) {
    if (maxConcurrency == null && subagentModel == null) {
      return const SizedBox.shrink();
    }
    final s = PaneStrings.of(context);
    final t = context.typography;
    final c = context.colors;
    final style = t.xs.copyWith(color: c.foregroundSubtlest);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (subagentModel != null)
          Padding(
            padding: const EdgeInsets.only(bottom: 4),
            child: Tooltip(
              message: subagentModel!.tooltip,
              child: Text(
                s.tf(
                  scriptNamesModels
                      ? 'chatPermissionWorkflowSubagentModelDefault'
                      : 'chatPermissionWorkflowSubagentModel',
                  {'model': subagentModel!.text},
                ),
                key: const Key('workflow-permission-subagent-model'),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: style,
              ),
            ),
          ),
        if (maxConcurrency != null)
          Text(
            s.wfMaxConcurrency(maxConcurrency!),
            key: const Key('workflow-permission-max-concurrency'),
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: style,
          ),
      ],
    );
  }
}

/// WorkflowAskSettings: the model sentence plus the bound sentence. The
/// model sentence offers the picker chips exactly when the host's catalog
/// can serve them (selectable = adjustable.subagentModel && !noCatalog);
/// otherwise it renders the original's `!selectable` sentence, verbatim.
class WorkflowAskSettings extends StatefulWidget {
  const WorkflowAskSettings({
    super.key,
    required this.adjustable,
    required this.disabled,
    required this.input,
    required this.choices,
    required this.scriptNamesModels,
    this.hasSessionModel = false,
    this.onBlockedChange,
    this.onContentChange,
  });

  final WorkflowAdjustableSettings adjustable;
  final bool disabled;

  /// The confirmation window's tool input (the CLI resolveInput-normalized
  /// one).
  final Object? input;

  /// The model choices surface. A no-catalog snapshot keeps the model
  /// sentence non-selectable; a real catalog (the host's registry) turns
  /// its value into the picker chips.
  final WorkflowSettingsModelChoices<ThoughtLevelOption> choices;
  final bool scriptNamesModels;

  /// The selected model is still unavailable after the catalog loaded:
  /// Allow waits for the user to pick another (the original's
  /// onBlockedChange, the one effect the window has).
  final ValueChanged<bool>? onBlockedChange;

  /// `scope.sessionModel !== undefined`: the session model's name is known,
  /// so the session entry carries its name + badge.
  final bool hasSessionModel;

  final ValueChanged<WorkflowAskSettingsContent?>? onContentChange;

  @override
  State<WorkflowAskSettings> createState() => _WorkflowAskSettingsState();
}

class _WorkflowAskSettingsState extends State<WorkflowAskSettings> {
  /// The start is fixed at mount: the parent remounts by requestId and one
  /// request's input never changes.
  late final WorkflowRunSettingsDraft _initial =
      initialWorkflowAskSettingsDraft(
          widget.input, widget.adjustable.defaultConcurrency);
  late WorkflowRunSettingsDraft _draft = _initial;
  bool? _lastBlocked;

  @override
  void initState() {
    super.initState();
    _reportBlocked();
  }

  @override
  void didUpdateWidget(covariant WorkflowAskSettings oldWidget) {
    super.didUpdateWidget(oldWidget);
    _reportBlocked();
  }

  bool get _blocked {
    final selectable =
        widget.adjustable.subagentModel && !widget.choices.noCatalog;
    return selectable && widget.choices.describe(_draft.model).unavailable;
  }

  /// The window's only effect: the blocked flag depends on the async model
  /// list, not on one user gesture, so it is reported when it settles, not
  /// chased per render.
  void _reportBlocked() {
    final blocked = _blocked;
    if (blocked == _lastBlocked) return;
    _lastBlocked = blocked;
    final callback = widget.onBlockedChange;
    if (callback == null) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) callback(blocked);
    });
  }

  void _update(WorkflowRunSettingsDraft next) {
    setState(() => _draft = next);
    _reportBlocked();
    widget.onContentChange?.call(workflowAskSettingsContent(
        _initial, next, widget.adjustable.defaultConcurrency));
  }

  ({String text, String? tooltip}) _labelOf(WorkflowRunSettingsModel model) {
    final canonical = workflowRunSettingsModelCanonical(model);
    final choices = widget.choices;
    if (model is SessionSettingsModel || canonical == null) {
      // When the session model's name cannot be read, the name itself IS
      // "session model"; stacking the same word as a badge helps nobody.
      return (
        text: widget.hasSessionModel
            ? '${choices.sessionModelName} · ${choices.sessionBadge}'
            : choices.sessionModelName,
        tooltip: null,
      );
    }
    final label = describeWorkflowSubagentModel(
      canonical,
      WorkflowSubagentModelDeps(
        formatMessage: choices.formatMessage,
        providerName: choices.providerName,
      ),
    );
    return (
      text: workflowSubagentModelText(choices.formatMessage, label),
      tooltip: workflowSubagentModelTooltip(choices.formatMessage, label),
    );
  }

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final t = context.typography;
    final c = context.colors;
    final changed = workflowAskSettingsChangedLines(
        _initial, _draft, widget.adjustable.defaultConcurrency);
    final model = _draft.model;
    final choices = widget.choices;
    // selectable = adjustable.subagentModel && !choices.noCatalog: only a
    // served catalog turns the sentence's value into a control.
    final selectable = widget.adjustable.subagentModel && !choices.noCatalog;
    final lead = s.t(widget.scriptNamesModels
        ? 'chatPermissionWorkflowSettingsModelLeadDefault'
        : 'chatPermissionWorkflowSettingsModelLead');
    final Widget modelLine;
    if (selectable) {
      final face = choices.describe(model);
      final tooltip = _labelOf(model).tooltip;
      final thought = face.thoughtOption;
      modelLine = _AskLine(
        testId: 'workflow-permission-settings-model',
        changed: changed.model,
        children: [
          Text(lead, style: t.sm.copyWith(color: c.foregroundSubtle)),
          WorkflowAskModelChip(
            triggerLabel: face.triggerLabel,
            leadingItems: [choices.sessionModelItem],
            groups: choices.groups,
            normalizedValue: face.value,
            onValueChange: (value) =>
                _update(_draft.copyWith(model: choices.pick(value, model))),
            badge: model is SessionSettingsModel
                ? WorkflowAskBadge(label: choices.sessionBadge)
                : face.unavailable
                    ? WorkflowAskBadge(
                        label: s.t(
                            'chatToolCallWorkflowRunSettingsModelUnavailable'),
                        warning: true,
                      )
                    : null,
            changed: changed.model,
            disabled: widget.disabled || choices.loading,
            tooltip: tooltip,
          ),
          // The thought chip belongs to a concrete model with levels; the
          // session model's levels are the session's own business.
          if (thought != null && model is ConcreteSettingsModel)
            WorkflowAskThoughtChip(
              option: thought,
              changed: changed.model,
              disabled: widget.disabled,
              onValueChange: (level) {
                if (level != model.level) {
                  _update(_draft.copyWith(
                      model: ConcreteSettingsModel(
                          providerId: model.providerId,
                          modelId: model.modelId,
                          level: level)));
                }
              },
            ),
          if (changed.model)
            WorkflowAskWasTail(
              disabled: widget.disabled,
              onReset: () => _update(_draft.copyWith(model: _initial.model)),
              testId: 'workflow-permission-settings-model',
              value: _labelOf(_initial.model).text,
            ),
        ],
      );
    } else {
      modelLine = _AskLine(
        testId: 'workflow-permission-settings-model',
        changed: changed.model,
        children: [
          if (model is SessionSettingsModel) ...[
            Text(
              s.t(widget.scriptNamesModels
                  ? 'chatPermissionWorkflowSettingsModelNoCatalogDefault'
                  : 'chatPermissionWorkflowSettingsModelNoCatalog'),
              style: t.sm.copyWith(color: c.foregroundSubtle),
            ),
            Text(
              '· ${s.t('chatPermissionWorkflowSettingsModelNoCatalogReason')}',
              style: t.sm.copyWith(color: c.foregroundSubtlest),
            ),
          ] else ...[
            Builder(builder: (context) {
              final current = _labelOf(model);
              final text = Text(
                '$lead ${current.text}',
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: t.sm.copyWith(
                  color: c.foregroundSubtle,
                  fontWeight: changed.model ? FontWeight.w500 : null,
                ),
              );
              return current.tooltip == null
                  ? text
                  : Tooltip(message: current.tooltip!, child: text);
            }),
          ],
        ],
      );
    }
    return Column(
      key: const Key('workflow-permission-settings'),
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        modelLine,
        const SizedBox(height: 4),
        WorkflowAskBoundLine(
          bound: _draft.bound,
          changed: changed.bound,
          defaultConcurrency: widget.adjustable.defaultConcurrency,
          disabled: widget.disabled,
          initial: _initial.bound,
          onChange: (bound) => _update(_draft.copyWith(bound: () => bound)),
          onReset: () => _update(_draft.copyWith(bound: () => _initial.bound)),
        ),
      ],
    );
  }
}
