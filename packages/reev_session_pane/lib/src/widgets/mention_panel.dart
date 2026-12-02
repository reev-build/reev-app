import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Shared suggestion panel for the @ / # / $ mention triggers and the /
/// slash picker. Port of mentions/components/MentionPanel.tsx: rounded-2xl
/// bordered menu surface, section headers only when more than one group (or
/// a session group under `#`), loading / error / empty status rows, hint
/// footer while the query is empty, and a selected row that follows keyboard
/// navigation. Rows are 44px for touch (the original 34px row is pointer
/// sized); max height 224 like the original max-h-56.
class PromptSuggestionOption {
  const PromptSuggestionOption({
    required this.id,
    required this.label,
    this.description = '',
    this.disabled = false,
    this.disabledReason,
    this.icon,
  });
  final String id;
  final String label;
  final String description;
  final bool disabled;
  final String? disabledReason;
  final IconData? icon;
}

class PromptSuggestionSection {
  const PromptSuggestionSection({
    required this.id,
    required this.title,
    this.options = const [],
    this.emptyText = '',
    this.loadingText,
    this.loading = false,
    this.errorText,
    this.showHeader = false,
  });
  final String id;
  final String title;
  final List<PromptSuggestionOption> options;
  final String emptyText;
  final String? loadingText;
  final bool loading;
  final String? errorText;

  /// `#` session groups show the project name even as the only section.
  final bool showHeader;
}

class PromptSuggestionPanel extends StatelessWidget {
  const PromptSuggestionPanel({
    super.key,
    required this.title,
    required this.trigger,
    required this.sections,
    required this.selectedIndex,
    required this.hasActiveQuery,
    required this.onSelect,
    this.description = '',
    this.emptyText = '',
  });

  final String title;

  /// '@' | '#' | '$' | '/'; exposed for tests and a11y.
  final String trigger;
  final List<PromptSuggestionSection> sections;
  final int selectedIndex;
  final bool hasActiveQuery;
  final void Function(int flatIndex) onSelect;

  /// Hint footer shown only while the query is empty.
  final String description;

  /// Whole-panel empty text shown only with an active query.
  final String emptyText;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final showHeaders =
        sections.length > 1 || sections.any((s) => s.showHeader);
    // Flatten options across sections for index-based selection.
    var flat = 0;
    final rows = <Widget>[];
    for (final section in sections) {
      if (showHeaders && section.title.trim().isNotEmpty) {
        rows.add(Padding(
          key: Key('suggestion-section-${section.id}'),
          padding: const EdgeInsets.symmetric(horizontal: 12),
          child: SizedBox(
            height: 32,
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              child: Text(section.title.toUpperCase(),
                  maxLines: 1,
                  style: TextStyle(
                      fontSize: 13,
                      fontWeight: FontWeight.w600,
                      letterSpacing: 0.6,
                      color: c.foregroundSubtle)),
            ),
          ),
        ));
      }
      if (section.errorText != null) {
        rows.add(_StatusRow(
            key: Key('suggestion-status-${section.id}'),
            text: section.errorText!,
            color: c.destructiveSurfaceForeground,
            background: c.destructiveSurface));
      } else if (section.loading) {
        rows.add(_StatusRow(
          key: Key('suggestion-status-${section.id}'),
          text: section.loadingText ?? section.emptyText,
          color: c.foregroundSubtle,
          lead: SizedBox(
              width: 14,
              height: 14,
              child: CircularProgressIndicator(
                  strokeWidth: 1.5, color: c.foregroundSubtle)),
        ));
      } else if (section.options.isEmpty) {
        rows.add(_StatusRow(
            key: Key('suggestion-status-${section.id}'),
            text: section.emptyText,
            color: c.foregroundSubtlest));
      } else {
        for (final option in section.options) {
          final flatIndex = flat++;
          rows.add(_OptionRow(
            key: Key('suggestion-option-${option.id}'),
            option: option,
            selected: flatIndex == selectedIndex,
            onTap: option.disabled ? null : () => onSelect(flatIndex),
          ));
        }
      }
    }

    final Widget body;
    if (rows.isNotEmpty) {
      body = ListView(
        shrinkWrap: true,
        padding: const EdgeInsets.symmetric(horizontal: 4, vertical: 3),
        children: rows,
      );
    } else if (hasActiveQuery && emptyText.isNotEmpty) {
      body = Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
        child: Text(emptyText,
            style: TextStyle(fontSize: 13, color: c.foregroundSubtlest)),
      );
    } else {
      body = const SizedBox.shrink();
    }

    return Padding(
      padding: const EdgeInsets.fromLTRB(8, 0, 8, 4),
      child: Semantics(
        container: true,
        label: title,
        liveRegion: sections.any((s) => s.loading || s.errorText != null),
        child: Container(
          constraints: const BoxConstraints(maxHeight: 224),
          clipBehavior: Clip.antiAlias,
          decoration: BoxDecoration(
            color: c.menu,
            border: Border.all(color: c.border),
            borderRadius: BorderRadius.circular(16),
          ),
          child: Column(mainAxisSize: MainAxisSize.min, children: [
            Flexible(child: body),
            if (!hasActiveQuery && description.isNotEmpty)
              Padding(
                padding:
                    const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
                child: Row(children: [
                  Icon(Icons.info_outline, size: 16, color: c.foreground),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(description,
                        style:
                            TextStyle(fontSize: 13, color: c.foregroundSubtle)),
                  ),
                ]),
              ),
          ]),
        ),
      ),
    );
  }
}

class _StatusRow extends StatelessWidget {
  const _StatusRow(
      {super.key,
      required this.text,
      required this.color,
      this.lead,
      this.background});
  final String text;
  final Color color;
  final Widget? lead;
  final Color? background;
  @override
  Widget build(BuildContext context) {
    final row = Row(children: [
      if (lead != null) ...[lead!, const SizedBox(width: 8)],
      Expanded(
          child: Text(text,
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
              style: TextStyle(fontSize: 13, color: color))),
    ]);
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 4, vertical: 1),
      child: Container(
        decoration: background == null
            ? null
            : BoxDecoration(
                color: background, borderRadius: BorderRadius.circular(12)),
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
        child: row,
      ),
    );
  }
}

class _OptionRow extends StatelessWidget {
  const _OptionRow(
      {super.key, required this.option, required this.selected, this.onTap});
  final PromptSuggestionOption option;
  final bool selected;
  final VoidCallback? onTap;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final disabled = option.disabled;
    final description = disabled && option.disabledReason != null
        ? option.disabledReason!
        : option.description;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 1),
      child: Semantics(
        button: true,
        enabled: !disabled,
        selected: selected,
        label: description.isEmpty
            ? option.label
            : '${option.label}, $description',
        child: InkWell(
          borderRadius: BorderRadius.circular(12),
          onTap: onTap,
          child: Opacity(
            opacity: disabled ? 0.5 : 1,
            child: Container(
              constraints: const BoxConstraints(minHeight: 44),
              decoration: BoxDecoration(
                color: selected ? c.selected : null,
                borderRadius: BorderRadius.circular(12),
              ),
              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 4),
              child: Row(children: [
                if (option.icon != null) ...[
                  Icon(option.icon, size: 16, color: c.foreground),
                  const SizedBox(width: 8),
                ],
                Flexible(
                  child: Text(option.label,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: TextStyle(
                          fontSize: 13,
                          fontWeight: FontWeight.w500,
                          color: c.foreground)),
                ),
                if (description.isNotEmpty) ...[
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(description,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                            fontSize: 12, color: c.foregroundSubtlest)),
                  ),
                ],
              ]),
            ),
          ),
        ),
      ),
    );
  }
}
