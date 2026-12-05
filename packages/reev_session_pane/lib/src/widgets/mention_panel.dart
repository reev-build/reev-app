import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Shared suggestion panel for the @ / # / $ mention triggers and the /
/// slash picker (reference: screen recording of the old app, t=147.5-155.5s,
/// 382x850 px measured on a 360pt screen, 1px = 0.94pt, +-1pt). All four
/// panels share one chrome, only the data source and the search-hint string
/// differ: full-width #101010 card (no border, r15.1pt) directly above the
/// composer; section labels 10.4pt w600 ls1.2 #878787; option rows 33pt
/// pitch with inline name 13.2pt w600 #E0E0E0 + description 10.8pt #6E6E6E
/// (disabled #666/#555); selected row bg #1C1C1C r7.5pt; footer ALWAYS
/// visible (even with an active query): 1px #1A1A1A divider, search icon,
/// hint 11.8pt #6E6E6E (wraps 2 lines), and a circular jump-to-bottom
/// button (#1C1C1C, arrow #9A9A9A). Measured row pitch 33pt is below the
/// 44pt touch target the previous port used; flagged as an a11y tradeoff.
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

class PromptSuggestionPanel extends StatefulWidget {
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

  /// Option rows constructed since process start. Exposed so a test can prove
  /// that a long list builds only the rows it lays out.
  @visibleForTesting
  static int builtRows = 0;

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
  State<PromptSuggestionPanel> createState() => _PromptSuggestionPanelState();
}

class _PromptSuggestionPanelState extends State<PromptSuggestionPanel> {
  /// Rows up to which the list shrink-wraps to its content. Past this the
  /// content is taller than the panel anyway, so hugging buys nothing.
  static const int _hugLimit = 12;

  final ScrollController _scroll = ScrollController();

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final title = widget.title;
    final sections = widget.sections;
    final selectedIndex = widget.selectedIndex;
    final hasActiveQuery = widget.hasActiveQuery;
    final onSelect = widget.onSelect;
    final description = widget.description;
    final emptyText = widget.emptyText;
    final c = context.colors;
    final showHeaders =
        sections.length > 1 || sections.any((s) => s.showHeader);
    // Flatten options across sections for index-based selection. The rows are
    // held as builders, not widgets: the panel sits under a 273pt max height,
    // so only a handful of them are ever laid out, and constructing every
    // option row on every keystroke was the cost this removes.
    var flat = 0;
    final rows = <Widget Function()>[];
    void add(Widget Function() build) => rows.add(() {
          PromptSuggestionPanel.builtRows++;
          return build();
        });
    for (final section in sections) {
      if (showHeaders && section.title.trim().isNotEmpty) {
        add(() => Padding(
          key: Key('suggestion-section-${section.id}'),
          padding: const EdgeInsets.fromLTRB(17.9, 11.3, 17.9, 7.5),
          child: Align(
            alignment: AlignmentDirectional.centerStart,
            child: Text(section.title.toUpperCase(),
                maxLines: 1,
                style: const TextStyle(
                    fontSize: 10.4,
                    fontWeight: FontWeight.w600,
                    letterSpacing: 1.2,
                    color: Color(0xFF878787))),
          ),
        ));
      }
      if (section.errorText != null) {
        add(() => _StatusRow(
            key: Key('suggestion-status-${section.id}'),
            text: section.errorText!,
            color: c.destructiveSurfaceForeground,
            background: c.destructiveSurface));
      } else if (section.loading) {
        add(() => _StatusRow(
          key: Key('suggestion-status-${section.id}'),
          text: section.loadingText ?? section.emptyText,
          color: c.foregroundSubtle,
          lead: const Icon(Icons.auto_awesome,
              size: 13, color: Color(0xFF7A7A7A)),
        ));
      } else if (section.options.isEmpty) {
        add(() => _StatusRow(
            key: Key('suggestion-status-${section.id}'),
            text: section.emptyText,
            color: c.foregroundSubtlest));
      } else {
        for (final option in section.options) {
          final flatIndex = flat++;
          add(() => _OptionRow(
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
      // A short list hugs its content; past the point where it can no longer
      // fit the panel's 273pt, the shrink wrap is dropped so the list is a
      // real lazy viewport instead of a viewport that has to lay every row
      // out to know its own extent.
      body = ListView.builder(
        controller: _scroll,
        shrinkWrap: rows.length <= _hugLimit,
        padding: const EdgeInsets.symmetric(horizontal: 4, vertical: 3),
        itemCount: rows.length,
        itemBuilder: (_, i) => rows[i](),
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
          constraints: const BoxConstraints(maxHeight: 273),
          clipBehavior: Clip.antiAlias,
          decoration: BoxDecoration(
            color: const Color(0xFF101010),
            borderRadius: BorderRadius.circular(15.1),
          ),
          child: Column(mainAxisSize: MainAxisSize.min, children: [
            Flexible(child: body),
            if (description.isNotEmpty) ...[
              const Divider(
                  height: 1, thickness: 1, color: Color(0xFF1A1A1A)),
              Padding(
                padding:
                    const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
                child: Row(children: [
                  const Icon(Icons.search,
                      size: 12.2, color: Color(0xFF6E6E6E)),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(description,
                        style: const TextStyle(
                            fontSize: 11.8, color: Color(0xFF6E6E6E))),
                  ),
                  InkWell(
                      key: const Key('suggestion-jump-bottom'),
                      onTap: () => _scroll.animateTo(
                          _scroll.position.maxScrollExtent,
                          duration: const Duration(milliseconds: 150),
                          curve: Curves.easeOut),
                      borderRadius: BorderRadius.circular(12.2),
                      child: Container(
                        width: 24.5,
                        height: 24.5,
                        decoration: BoxDecoration(
                            color: const Color(0xFF1C1C1C),
                            borderRadius: BorderRadius.circular(12.2)),
                        child: const Icon(Icons.arrow_downward,
                            size: 13, color: Color(0xFF9A9A9A)),
                      ),
                    ),
                ]),
              ),
            ],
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
          child: Container(
              constraints: const BoxConstraints(minHeight: 33),
              decoration: BoxDecoration(
                color: selected ? const Color(0xFF1C1C1C) : null,
                borderRadius: BorderRadius.circular(7.5),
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
                          fontSize: 13.2,
                          fontWeight: FontWeight.w600,
                          color: disabled
                              ? const Color(0xFF666666)
                              : const Color(0xFFE0E0E0))),
                ),
                if (description.isNotEmpty) ...[
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(description,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                            fontSize: 10.8,
                            color: disabled
                                ? const Color(0xFF555555)
                                : const Color(0xFF6E6E6E))),
                  ),
                ],
              ]),
            ),
          ),
      ),
    );
  }
}
