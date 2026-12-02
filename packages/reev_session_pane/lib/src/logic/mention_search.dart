/// Port of source/ui/src/mentions/mentionSearch.ts: display caps, group
/// visibility, and the two/three-level fuzzy scoring used by every mention
/// provider.
library;

import 'mention_types.dart';

/// Safety-net cap for virtualized display. Large enough to never feel
/// "incomplete", small enough to keep fuzzy-sort memory in check for
/// enormous monorepos.
const mentionDisplayCap = 1000;
const mentionDefaultGroupPreviewLimit = 3;
const mentionFilesOnlyDefaultPreviewLimit = 10;

bool hasMentionQuery(String query) => query.trim().isNotEmpty;

/// No query: cap the group preview; with a query there is no limit.
int? getMentionGroupLimitForQuery(String query,
        [int defaultLimit = mentionDefaultGroupPreviewLimit]) =>
    hasMentionQuery(query) ? null : defaultLimit;

class MentionResultGroup<T> {
  const MentionResultGroup({
    required this.id,
    required this.title,
    required this.items,
    this.loading = false,
    this.errorText,
    this.emptyText = '',
  });
  final String id;
  final String title;
  final List<T> items;
  final bool loading;
  final String? errorText;
  final String emptyText;
}

/// Only groups with something to show: loading, error, or items.
List<MentionResultGroup<T>> buildVisibleMentionGroups<T>(
        List<MentionResultGroup<T>> groups) =>
    groups
        .where((g) => g.loading || g.errorText != null || g.items.isNotEmpty)
        .toList();

// Han queries only get prefix/substring levels: per-character subsequence
// matching is too broad for CJK (「浏器」 would hit 「浏览器操作」); Han users
// expect contiguous substring hits. Latin queries keep subsequence level.
final _hanQueryRe = RegExp(r'\p{Script=Han}', unicode: true);

/// Null when no match. Lower is better: prefix < substring < subsequence.
int? scoreFuzzyMatch(String text, String query) {
  final t = text.trim().toLowerCase();
  final q = query.trim().toLowerCase();

  if (t.isEmpty) return null;
  if (q.isEmpty) return 0;

  if (t.startsWith(q)) return t.length - q.length;

  final substringIndex = t.indexOf(q);
  if (substringIndex != -1) return 100 + substringIndex;

  if (_hanQueryRe.hasMatch(q)) return null;

  var score = 200;
  var searchStart = 0;
  for (final char in q.split('')) {
    final foundIndex = t.indexOf(char, searchStart);
    if (foundIndex == -1) return null;
    score += foundIndex - searchStart;
    searchStart = foundIndex + 1;
  }
  return score + (t.length - q.length);
}

List<T> sortScoredItems<T>(
    List<T> items, int? Function(T) getScore, String Function(T) getLabel) {
  final scored = <(int index, T item, int score)>[];
  for (var i = 0; i < items.length; i++) {
    final score = getScore(items[i]);
    if (score != null) scored.add((i, items[i], score));
  }
  scored.sort((l, r) {
    if (l.$3 != r.$3) return l.$3.compareTo(r.$3);
    if (l.$1 != r.$1) return l.$1.compareTo(r.$1);
    return getLabel(l.$2).compareTo(getLabel(r.$2));
  });
  return [for (final s in scored) s.$2];
}

List<MentionItem> filterMentionItems(List<MentionItem> items, String query) =>
    filterMentionItemsWithOptions(items, query);

List<MentionItem> _applyLimit(List<MentionItem> items, int? limit) {
  if (limit == null) return items;
  final safe = limit < 0 ? 0 : limit;
  return items.length <= safe ? items : items.sublist(0, safe);
}

/// Directories sort after files in the no-query default preview.
int _defaultMentionItemPriority(MentionItem item) =>
    item.category == MentionCategory.files && item.data?.kind == 'directory'
        ? 1
        : 0;

List<MentionItem> _sortDefaultMentionItems(List<MentionItem> items) {
  final indexed = <(int, MentionItem)>[
    for (var i = 0; i < items.length; i++) (i, items[i])
  ];
  indexed.sort((l, r) {
    final p = _defaultMentionItemPriority(l.$2)
        .compareTo(_defaultMentionItemPriority(r.$2));
    return p != 0 ? p : l.$1.compareTo(r.$1);
  });
  return [for (final e in indexed) e.$2];
}

/// [limit] defaults to [mentionDisplayCap]; [requireQuery] hides the full
/// list behind a query (used by skills inside the slash panel path).
List<MentionItem> filterMentionItemsWithOptions(
  List<MentionItem> items,
  String query, {
  int? limit,
  bool requireQuery = false,
}) {
  final effectiveLimit = limit ?? mentionDisplayCap;
  final normalizedQuery = query.trim();
  if (normalizedQuery.isEmpty) {
    // The @ panel enters here the moment it opens. Returning the full file
    // list on an empty query made large workspaces render thousands of rows.
    return requireQuery
        ? const []
        : _applyLimit(_sortDefaultMentionItems(items), effectiveLimit);
  }

  return _applyLimit(
    sortScoredItems<MentionItem>(
      items,
      (item) {
        final labelScore = scoreFuzzyMatch(item.label, normalizedQuery);
        // Plugin long descriptions are display-only; subsequence matching
        // would drag unrelated candidates into the search.
        final descriptionScore = item.category == MentionCategory.plugins
            ? null
            : scoreFuzzyMatch(item.description, normalizedQuery);
        final valueScore = scoreFuzzyMatch(item.value, normalizedQuery);
        var keywordScore = 1 << 62;
        for (final keyword in item.keywords ?? const <String>[]) {
          final s = scoreFuzzyMatch(keyword, normalizedQuery);
          if (s != null && s + 300 < keywordScore) keywordScore = s + 300;
        }
        var best = 1 << 62;
        if (labelScore != null && labelScore < best) best = labelScore;
        if (valueScore != null && valueScore + 25 < best)
          best = valueScore + 25;
        if (descriptionScore != null && descriptionScore + 100 < best) {
          best = descriptionScore + 100;
        }
        if (keywordScore < best) best = keywordScore;
        return best == 1 << 62 ? null : best;
      },
      (item) => item.label,
    ),
    effectiveLimit,
  );
}
