import 'host_services.dart';

/// One row of the context breakdown popup.
class ContextBreakdownRow {
  const ContextBreakdownRow({required this.key, this.tokens});
  final String key;

  /// null when the hub did not send a number for this source. The popup prints
  /// "unavailable" for those; it never prints a zero it was not given.
  final int? tokens;
}

/// The hub's `session/contextBreakdown` answer, reduced to what the popup draws.
///
/// Contract (reev-agent-core/src/engine.rs:3165-3193): estimatedTokens,
/// contextWindow, usedPct, compactAtTokens, messageCount, a `breakdown` object
/// with summary / memoryInstructions / messages / system / tools, and two
/// arrays saying which of those are counted in the estimate and which are not.
class ContextBreakdown {
  const ContextBreakdown({
    required this.estimatedTokens,
    required this.contextWindow,
    required this.compactAtTokens,
    required this.rows,
    required this.countedKeys,
    required this.outsideKeys,
    required this.messageCount,
  });
  final int estimatedTokens;
  final int contextWindow;
  final int? compactAtTokens;
  final List<ContextBreakdownRow> rows;
  final List<String> countedKeys;
  final List<String> outsideKeys;
  final int messageCount;

  /// True when the hub sent nothing we can draw.
  bool get isEmpty => rows.every((r) => r.tokens == null);
}

/// The reference draws seven sources. The engine publishes five; the other two
/// (meta_user_context, tool_prompt) have no counterpart in our assembly, so they
/// are drawn as unavailable rather than dropped - a missing row reads as "not
/// applicable", a dropped row reads as "we forgot".
const contextBreakdownOrder = <String>[
  'system',
  'tools',
  'memoryInstructions',
  'summary',
  'messages',
  'meta_user_context',
  'tool_prompt',
];

const contextBreakdownUnfilled = <String>{'meta_user_context', 'tool_prompt'};

/// Parses the RPC value. Returns null when the answer is not an object with a
/// breakdown, which the popup renders as the single "unavailable" line.
ContextBreakdown? parseContextBreakdown(Object? raw) {
  if (raw is! Map) return null;
  final b = raw['breakdown'];
  if (b is! Map) return null;
  int? n(Object? v) => v is num ? v.toInt() : null;
  final est = n(raw['estimatedTokens']);
  final win = n(raw['contextWindow']);
  if (est == null || win == null) return null;
  List<String> keys(Object? v) =>
      v is List ? [for (final e in v) if (e is String) e] : const [];
  return ContextBreakdown(
    estimatedTokens: est,
    contextWindow: win,
    compactAtTokens: n(raw['compactAtTokens']),
    messageCount: n(raw['messageCount']) ?? 0,
    countedKeys: keys(raw['countedInEstimate']),
    outsideKeys: keys(raw['outsideEstimate']),
    rows: [
      for (final k in contextBreakdownOrder)
        ContextBreakdownRow(
          key: k,
          tokens: contextBreakdownUnfilled.contains(k) ? null : n(b[k]),
        ),
    ],
  );
}

/// The tap path. Resolves the RPC ONCE, when the screen builds its config, and
/// closes over that function - never over a WidgetRef, which throws if the
/// widget is gone by the time the user's tap lands. A failed or malformed answer
/// returns null, which the popup draws as one "unavailable" line.
Future<ContextBreakdown?> Function() contextBreakdownFn(HostRpc? rpc, String sessionId) {
  return () async {
    if (rpc == null) return null;
    try {
      final res = await rpc('session/contextBreakdown', {'sessionId': sessionId});
      return parseContextBreakdown(res);
    } catch (_) {
      return null;
    }
  };
}
