/// Port of source/ui/src/mentions/mentionTypes.ts.
/// One candidate in the @/#/$ panels and one result group per category.
library;

enum MentionCategory {
  files,
  skills,
  commands,
  subagents,
  whiteboards,
  sessions,
  plugins
}

class MentionItemData {
  const MentionItemData({
    this.kind,
    this.path,
    this.relativePath,
    this.rootName,
    this.boardId,
    this.scope,
    this.source,
    this.model,
    this.pluginId,
    this.icon,
  });

  /// 'file' | 'directory' | 'whiteboard'.
  final String? kind;
  final String? path;
  final String? relativePath;

  /// Candidate display only; the canonical link never depends on root name.
  final String? rootName;
  final String? boardId;

  /// 'built-in' | 'workspace' | 'user' | 'plugin'.
  final String? scope;

  /// 'built-in' | 'user' | 'plugin'.
  final String? source;
  final String? model;

  /// Stable plugin identity (name@marketplace); the canonical link target.
  final String? pluginId;

  /// Plugin store listing icon; UI only, must be HTTPS validated before load.
  final String? icon;
}

class MentionItem {
  const MentionItem({
    required this.id,
    required this.category,
    required this.label,
    required this.description,
    required this.value,
    required this.markdown,
    this.keywords,
    this.data,
    this.displayLabel,
    this.disabled = false,
    this.disabledReason,
  });

  final String id;
  final MentionCategory category;
  final String label;
  final String description;
  final String value;

  /// Canonical markdown carrier written on send.
  final String markdown;
  final List<String>? keywords;
  final MentionItemData? data;

  /// Panel-only localized display name (e.g. plugin listing displayName).
  /// [label] stays the chip/markdown label so the composer chip and the
  /// message bubble (rebuilt from markdown) never diverge.
  final String? displayLabel;

  /// Fail-closed conflicts (V1 same-name plugin): visible, not selectable.
  final bool disabled;

  /// Shown in the row's weak-info slot when [disabled].
  final String? disabledReason;
}

class MentionGroup {
  const MentionGroup(
      {required this.id, required this.title, required this.items});
  final String id;
  final String title;
  final List<MentionItem> items;
}

/// Per-category provider result (title/empty text are localized by the host
/// or fall back to the pane strings).
class MentionCategoryResult {
  const MentionCategoryResult({
    this.items = const [],
    this.groups,
    this.loading = false,
    this.error,
    this.emptyText = '',
    this.title = '',
  });
  final List<MentionItem> items;
  final List<MentionGroup>? groups;
  final bool loading;
  final Object? error;
  final String emptyText;
  final String title;
}
