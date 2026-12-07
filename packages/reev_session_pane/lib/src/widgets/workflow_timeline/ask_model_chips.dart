/// ModelConfigSelect + ThoughtLevelCycleControl, scoped to the workflow
/// confirmation window's sentence chips (WorkflowAskSettingsLines.tsx,
/// verified against zai-org/ZCode v4.0.0). What the window uses is a small
/// slice of the originals, and only that slice is ported:
///
/// - Model chip: ghost trigger (label [+ badge] + chevron), dropdown with
///   the "session model" leading item, a separator, then one labelled group
///   per provider. The original nests providers in submenus
///   (DropdownMenuSub); Flutter has no anchored cascading menu on mobile,
///   so groups render as its `directItems` branch (label + items inline).
///   INFERRED presentation, same picks. No composer merge, no guide bubble,
///   no footer actions, no connection-options header, no pending state:
///   none of those reach the window's call site.
/// - Thought chip: select-mode dropdown of the model's reasoning levels
///   (the window never uses cycle mode). Re-picking the CURRENT level fires
///   onValueChange too: the original needs a separate onCurrentValueCommit
///   arm/flush only because Radix Select swallows a same-value pick; a
///   popup pick is explicit, so one callback covers both.
library;

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../../l10n/strings.dart';
import '../../logic/thought_levels.dart';
import '../../logic/workflow_settings_model_choices.dart';
import 'lucide_icons.dart';

/// WORKFLOW_ASK_CHIP_CLASS_NAME: h-6 min-w-0 max-w-[260px] gap-1 rounded-md
/// border border-transparent bg-surface pl-[7px] pr-1 text-ui-sm; hover and
/// open show the border and the input background.
class _AskChipShell extends StatelessWidget {
  const _AskChipShell({
    required this.child,
    this.open = false,
    this.hovered = false,
  });

  final Widget child;
  final bool open;
  final bool hovered;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final active = open || hovered;
    return Container(
      height: 24,
      padding: const EdgeInsetsDirectional.only(start: 7, end: 4),
      decoration: BoxDecoration(
        color: active ? c.input : c.surface,
        borderRadius: BorderRadius.circular(6),
        border:
            Border.all(color: active ? c.borderHover : const Color(0x00000000)),
      ),
      child: child,
    );
  }
}

/// MODEL_CONFIG_SELECT_BADGE_CLASS_NAME: rounded-full bg-surface px-1 py-px
/// text-ui-xs font-medium text-foreground-subtle.
class WorkflowAskBadge extends StatelessWidget {
  const WorkflowAskBadge(
      {super.key, required this.label, this.warning = false});

  final String label;

  /// The "unavailable" badge: same chip, text-warning.
  final bool warning;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    return Container(
      padding:
          const EdgeInsetsDirectional.symmetric(horizontal: 4, vertical: 1),
      decoration: BoxDecoration(
        color: c.surface,
        borderRadius: BorderRadius.circular(999),
      ),
      child: Text(
        label,
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: t.xs.copyWith(
          fontWeight: FontWeight.w500,
          color: warning ? c.warning : c.foregroundSubtle,
          height: 1.2,
        ),
      ),
    );
  }
}

/// The model chip: ModelConfigSelect as the window calls it (leadingItems =
/// the session-model entry, showManageModelsAction off, isItemLocked never).
class WorkflowAskModelChip extends StatefulWidget {
  const WorkflowAskModelChip({
    super.key,
    required this.triggerLabel,
    required this.leadingItems,
    required this.groups,
    required this.normalizedValue,
    required this.onValueChange,
    this.badge,
    this.changed = false,
    this.disabled = false,
    this.tooltip,
  });

  final String triggerLabel;
  final List<ModelSelectGroupItem> leadingItems;
  final List<ModelSelectGroup> groups;
  final String normalizedValue;
  final ValueChanged<String> onValueChange;

  /// Session-model or "unavailable" badge after the label.
  final Widget? badge;
  final bool changed;
  final bool disabled;
  final String? tooltip;

  @override
  State<WorkflowAskModelChip> createState() => _WorkflowAskModelChipState();
}

class _WorkflowAskModelChipState extends State<WorkflowAskModelChip> {
  bool _open = false;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    Widget chip = _AskChipShell(
      open: _open,
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          // max-w-[260px] on the chip label; the chip hugs its content (a
          // Flexible inside the sentence's Wrap would stretch to full
          // width, so the cap is a ConstrainedBox).
          ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 260),
            child: Text(
              widget.triggerLabel,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: t.sm.copyWith(
                color: c.foreground,
                fontWeight: widget.changed ? FontWeight.w500 : null,
              ),
            ),
          ),
          if (widget.badge != null) ...[
            const SizedBox(width: 4),
            widget.badge!,
          ],
          const SizedBox(width: 4),
          LucideIcon(LucideGlyph.chevronDown,
              size: 12, color: c.foregroundSubtle),
        ],
      ),
    );
    if (widget.disabled) {
      return widget.tooltip == null
          ? chip
          : Tooltip(message: widget.tooltip!, child: chip);
    }
    return PopupMenuButton<String>(
      key: const Key('workflow-permission-settings-model-trigger'),
      tooltip: widget.tooltip ?? '',
      onSelected: widget.onValueChange,
      onOpened: () => setState(() => _open = true),
      onCanceled: () => setState(() => _open = false),
      color: const Color(0x00000000),
      elevation: 0,
      padding: EdgeInsets.zero,
      constraints: BoxConstraints(
        minWidth: 192,
        maxWidth: (MediaQuery.sizeOf(context).width - 32).clamp(192, 520),
      ),
      itemBuilder: (_) => [
        _ModelMenuEntry(
          leadingItems: widget.leadingItems,
          groups: widget.groups,
          normalizedValue: widget.normalizedValue,
        ),
      ],
      child: chip,
    );
  }
}

class _ModelMenuEntry extends PopupMenuEntry<String> {
  const _ModelMenuEntry({
    required this.leadingItems,
    required this.groups,
    required this.normalizedValue,
  });

  final List<ModelSelectGroupItem> leadingItems;
  final List<ModelSelectGroup> groups;
  final String normalizedValue;

  static const double _itemHeight = 32;
  static const double _labelHeight = 24;
  static const double _dividerHeight = 9;

  double get _contentHeight {
    var h = 12.0; // popup padding
    if (leadingItems.isNotEmpty) {
      h += leadingItems.length * _itemHeight;
      if (groups.isNotEmpty) h += _dividerHeight;
    }
    for (var i = 0; i < groups.length; i++) {
      final g = groups[i];
      if (g.label != null) h += _labelHeight;
      h += g.items.length * _itemHeight;
      if (i < groups.length - 1) h += _dividerHeight;
    }
    return h;
  }

  /// max-h-72 of the original menu; longer catalogs scroll inside.
  @override
  double get height => _contentHeight.clamp(0, 288);

  @override
  bool represents(String? value) => value == normalizedValue;

  @override
  State<_ModelMenuEntry> createState() => _ModelMenuEntryState();
}

class _ModelMenuEntryState extends State<_ModelMenuEntry> {
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;

    Widget itemRow(ModelSelectGroupItem item) {
      final selected = item.value == widget.normalizedValue;
      return InkWell(
        key: Key('workflow-ask-model-item:${item.value}'),
        onTap: () => Navigator.pop(context, item.value),
        child: ConstrainedBox(
          constraints:
              const BoxConstraints(minHeight: _ModelMenuEntry._itemHeight),
          child: Padding(
            padding: const EdgeInsetsDirectional.only(start: 8, end: 8),
            child: Row(
              children: [
                Flexible(
                  child: Text(
                    item.name,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: t.base.copyWith(color: c.foreground),
                  ),
                ),
                if (item.badgeLabel != null) ...[
                  const SizedBox(width: 6),
                  WorkflowAskBadge(label: item.badgeLabel!),
                ],
                if (selected) ...[
                  const SizedBox(width: 8),
                  LucideIcon(LucideGlyph.check,
                      size: 16, color: c.foregroundSubtle),
                ],
              ],
            ),
          ),
        ),
      );
    }

    final rows = <Widget>[
      for (final item in widget.leadingItems) itemRow(item),
      if (widget.leadingItems.isNotEmpty && widget.groups.isNotEmpty)
        Divider(
            height: _ModelMenuEntry._dividerHeight,
            thickness: 1,
            color: c.popoverBorder),
      for (var i = 0; i < widget.groups.length; i++) ...[
        if (i > 0)
          Divider(
              height: _ModelMenuEntry._dividerHeight,
              thickness: 1,
              color: c.popoverBorder),
        if (widget.groups[i].label != null)
          Container(
            height: _ModelMenuEntry._labelHeight,
            padding: const EdgeInsetsDirectional.only(start: 8, end: 8),
            alignment: AlignmentDirectional.centerStart,
            child: Text(
              widget.groups[i].label!,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: t.sm.copyWith(color: c.foregroundSubtlest),
            ),
          ),
        for (final item in widget.groups[i].items) itemRow(item),
      ],
    ];

    return SizedBox(
      height: widget.height,
      child: Padding(
        padding: const EdgeInsets.all(6),
        child: Container(
          decoration: BoxDecoration(
            color: c.menu,
            borderRadius: BorderRadius.circular(8),
            border: Border.all(color: c.popoverBorder),
          ),
          clipBehavior: Clip.antiAlias,
          child: SingleChildScrollView(
            padding: const EdgeInsetsDirectional.symmetric(vertical: 4),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: rows,
            ),
          ),
        ),
      ),
    );
  }
}

/// The thought-level chip: ThoughtLevelCycleControl in select mode, as the
/// window calls it (showInvalidCurrentValue on, no cycle mode, no composer
/// collapse states, no focus restore).
class WorkflowAskThoughtChip extends StatefulWidget {
  const WorkflowAskThoughtChip({
    super.key,
    required this.option,
    required this.onValueChange,
    this.changed = false,
    this.disabled = false,
  });

  final ThoughtLevelOption option;

  /// Fires for every pick, including re-picking the current level (the
  /// original's onCurrentValueCommit role; see the library doc).
  final ValueChanged<String> onValueChange;
  final bool changed;
  final bool disabled;

  @override
  State<WorkflowAskThoughtChip> createState() => _WorkflowAskThoughtChipState();
}

class _WorkflowAskThoughtChipState extends State<WorkflowAskThoughtChip> {
  bool _open = false;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final c = context.colors;
    final t = context.typography;
    final entries = widget.option.entries;
    if (entries.isEmpty) return const SizedBox.shrink();

    final currentValue = widget.option.currentValue;
    final selectedIndex = entries.indexWhere((e) => e.value == currentValue);
    final valid = selectedIndex >= 0;
    // showInvalidCurrentValue: a value the model no longer offers shows raw.
    final showInvalid = !valid && currentValue.trim().isNotEmpty;
    final currentEntry =
        valid ? entries[selectedIndex < 0 ? 0 : selectedIndex] : entries[0];
    final isFixed = entries.length == 1 && valid;
    final label = showInvalid
        ? currentValue
        : valid
            ? currentEntry.label
            : s.t('chatToolbarThoughtLevelPlaceholder');
    final tooltip = s.t('chatToolbarThoughtLevelTooltip');

    Widget shell({required bool interactive}) => _AskChipShell(
          open: _open,
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              LucideIcon(LucideGlyph.brain, size: 12, color: c.foreground),
              const SizedBox(width: 4),
              ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 260),
                child: Text(
                  label,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: t.sm.copyWith(
                    color: c.foreground,
                    fontWeight: widget.changed ? FontWeight.w500 : null,
                  ),
                ),
              ),
              if (interactive) ...[
                const SizedBox(width: 4),
                LucideIcon(LucideGlyph.chevronDown,
                    size: 12, color: c.foregroundSubtle),
              ],
            ],
          ),
        );

    // A single-level model has nothing to switch: the fixed chip keeps the
    // icon + word, drops the chevron, and takes no tap (the original's
    // data-thought-level-fixed branch).
    if (isFixed || widget.disabled) {
      return Tooltip(
        message: tooltip,
        child: Semantics(
          label: label,
          child: shell(interactive: false),
        ),
      );
    }

    return PopupMenuButton<String>(
      key: const Key('workflow-permission-settings-thought-trigger'),
      tooltip: tooltip,
      onSelected: widget.onValueChange,
      onOpened: () => setState(() => _open = true),
      onCanceled: () => setState(() => _open = false),
      color: const Color(0x00000000),
      elevation: 0,
      padding: EdgeInsets.zero,
      constraints: const BoxConstraints(minWidth: 160, maxWidth: 280),
      itemBuilder: (_) => [
        _ThoughtMenuEntry(entries: entries, currentValue: currentValue),
      ],
      child: shell(interactive: true),
    );
  }
}

class _ThoughtMenuEntry extends PopupMenuEntry<String> {
  const _ThoughtMenuEntry({required this.entries, required this.currentValue});

  final List<ThoughtLevelEntry> entries;
  final String currentValue;

  static const double _itemHeight = 32;

  @override
  double get height => (entries.length * _itemHeight + 12).clamp(0, 288);

  @override
  bool represents(String? value) => value == currentValue;

  @override
  State<_ThoughtMenuEntry> createState() => _ThoughtMenuEntryState();
}

class _ThoughtMenuEntryState extends State<_ThoughtMenuEntry> {
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    return SizedBox(
      height: widget.height,
      child: Padding(
        padding: const EdgeInsets.all(6),
        child: Container(
          decoration: BoxDecoration(
            color: c.menu,
            borderRadius: BorderRadius.circular(8),
            border: Border.all(color: c.popoverBorder),
          ),
          clipBehavior: Clip.antiAlias,
          child: SingleChildScrollView(
            padding: const EdgeInsetsDirectional.symmetric(vertical: 4),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (final entry in widget.entries)
                  InkWell(
                    key: Key('workflow-ask-thought-item:${entry.value}'),
                    onTap: () => Navigator.pop(context, entry.value),
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(
                          minHeight: _ThoughtMenuEntry._itemHeight),
                      child: Padding(
                        padding:
                            const EdgeInsetsDirectional.only(start: 8, end: 8),
                        child: Row(
                          children: [
                            Expanded(
                              child: Text(
                                entry.label,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: t.base.copyWith(color: c.foreground),
                              ),
                            ),
                            if (entry.value == widget.currentValue) ...[
                              const SizedBox(width: 8),
                              LucideIcon(LucideGlyph.check,
                                  size: 16, color: c.foregroundSubtle),
                            ],
                          ],
                        ),
                      ),
                    ),
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
