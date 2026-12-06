import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'context_usage.dart' show compactTokens;

/// Turns a hub source key into words a person reads: `memoryInstructions` ->
/// "Memory instructions", `meta_user_context` -> "Meta user context".
///
/// Source keys are wire identifiers, and a wire identifier on screen is a bug
/// that survives review because it looks like a label. So the label is a
/// required field on [ContextBreakdownRowView] rather than something the panel
/// can fall back to a key for, and this function is the only place a key is
/// allowed to become text. [ContextBreakdownRowView.humanized] uses it; a caller
/// with localized names passes those instead.
String contextBreakdownLabel(String key) {
  final words = key
      .replaceAll(RegExp(r'[_\-]+'), ' ')
      .replaceAllMapped(RegExp('([a-z0-9])([A-Z])'), (m) => '${m[1]} ${m[2]}')
      .trim()
      .replaceAll(RegExp(r'\s+'), ' ')
      .toLowerCase();
  if (words.isEmpty) return key;
  return words[0].toUpperCase() + words.substring(1);
}

/// One source row in the context breakdown. [tokens] is null when the hub did
/// not send a number for this source: the row then reads "unavailable", because
/// a zero we were not given would be a claim we cannot support. That is a
/// different statement from a source the hub reported as zero, which stays 0.
class ContextBreakdownRowView {
  const ContextBreakdownRowView({
    required this.key,
    required this.label,
    this.tokens,
  });

  /// The row from a key alone, labelled by [contextBreakdownLabel]. Use this
  /// only when there is no localized name for the source yet; the words it
  /// produces are readable, which is the worst case, not the target.
  factory ContextBreakdownRowView.humanized(String key, {int? tokens}) =>
      ContextBreakdownRowView(
        key: key,
        label: contextBreakdownLabel(key),
        tokens: tokens,
      );

  /// Wire identifier of the source. Used for keys and tests, never drawn.
  final String key;

  /// What the row reads. Required: a row cannot exist without words to show.
  final String label;
  final int? tokens;
}

/// Loads the rows when the popup opens. Null means the call failed; the panel
/// then shows one line and no numbers.
typedef ContextBreakdownLoad = Future<List<ContextBreakdownRowView>?> Function();

/// The breakdown under the context ring, in the reference's fixed order.
///
/// Two things this deliberately does NOT do:
/// - it never invents a number: a source the hub omitted reads "unavailable";
/// - it never presents itself as the same kind of fact as the ring. The ring's
///   number is provider-reported tokens for the request that was sent; these
///   rows come from session/contextBreakdown, which estimates locally at
///   chars/3. The caption says so, because a user comparing the two deserves to
///   know they are different claims.
class ContextBreakdownPanel extends StatelessWidget {
  const ContextBreakdownPanel({
    super.key,
    required this.rows,
    required this.unavailableLabel,
    required this.failedLabel,
    required this.estimateLabel,
    this.loading = false,
    this.failed = false,
  });
  final List<ContextBreakdownRowView> rows;
  final String unavailableLabel, failedLabel, estimateLabel;
  final bool loading, failed;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final subtle = type.sm.copyWith(color: colors.foregroundSubtle);
    if (failed) {
      return Text(failedLabel,
          key: const ValueKey('context-breakdown-failed'), style: subtle);
    }
    if (loading && rows.isEmpty) {
      return Text(estimateLabel,
          key: const ValueKey('context-breakdown-loading'),
          style: subtle.copyWith(color: colors.foregroundSubtle));
    }
    return Column(
      key: const ValueKey('context-breakdown'),
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        for (final r in rows)
          Padding(
            padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s1),
            child: Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                Flexible(child: Text(r.label, style: subtle)),
                const SizedBox(width: ReevSpacing.s3),
                Text(
                  r.tokens == null ? unavailableLabel : compactTokens(r.tokens!),
                  key: ValueKey('context-breakdown-${r.key}'),
                  textDirection: TextDirection.ltr,
                  style: type.sm.copyWith(
                    color: r.tokens == null ? colors.foregroundSubtle : colors.foreground,
                  ),
                ),
              ],
            ),
          ),
        const SizedBox(height: ReevSpacing.s2),
        Text(estimateLabel,
            key: const ValueKey('context-breakdown-estimate-note'),
            style: type.xs.copyWith(color: colors.foregroundSubtle)),
      ],
    );
  }
}

/// The one-line wiring surface: give it a loader, get a widget back. It fetches
/// when the popup opens (this is built inside the popup entry, so opening the
/// popup is what triggers it) and never at build time of the toolbar - a
/// breakdown cached from build time would be a stale number shown as a fresh
/// one.
class ContextBreakdownSlot extends StatefulWidget {
  const ContextBreakdownSlot({
    super.key,
    required this.load,
    required this.unavailableLabel,
    required this.failedLabel,
    required this.estimateLabel,
  });
  final ContextBreakdownLoad? load;
  final String unavailableLabel, failedLabel, estimateLabel;

  @override
  State<ContextBreakdownSlot> createState() => _ContextBreakdownSlotState();
}

class _ContextBreakdownSlotState extends State<ContextBreakdownSlot> {
  List<ContextBreakdownRowView>? _rows;
  bool _failed = false;
  bool _loading = true;

  @override
  void initState() {
    super.initState();
    final load = widget.load;
    if (load == null) {
      _loading = false;
      _failed = true;
      return;
    }
    load().then((rows) {
      if (!mounted) return;
      setState(() {
        _loading = false;
        _rows = rows;
        _failed = rows == null;
      });
    }).catchError((Object _) {
      if (!mounted) return;
      setState(() {
        _loading = false;
        _failed = true;
      });
    });
  }

  @override
  Widget build(BuildContext context) => ContextBreakdownPanel(
        rows: _rows ?? const [],
        unavailableLabel: widget.unavailableLabel,
        failedLabel: widget.failedLabel,
        estimateLabel: widget.estimateLabel,
        loading: _loading,
        failed: _failed,
      );
}
