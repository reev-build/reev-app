import 'package:flutter/widgets.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_screens/reev_screens.dart';
import 'package:reev_settings/reev_settings.dart';

/// Resolves a hub wire error to localized text: `reev.error.<CODE>` (or a
/// legacy bare code) goes through reev_screens' hubErrorMessage; anything
/// unmapped falls back to the hub's own message (never swallowed).
String hubErrorText(BuildContext context, Object error,
    {String? fallback, UsageBudget? budget}) {
  // The spending hard stop is a typed, user-facing state, not a raw string.
  final stop = BudgetExceeded.tryParse(error);
  // The error carries no amounts; they come from a budget.get row if given.
  if (stop != null) {
    return budgetExceededText(
        ReevL10n.of(context), budget == null ? stop : BudgetExceeded.from(budget));
  }
  final raw = error.toString();
  final code = _extractCode(raw);
  if (code != null) {
    final mapped = hubErrorMessage(ScreensL10n.of(context), code);
    if (mapped != null) return mapped;
  }
  return fallback ?? raw;
}

/// Pulls a `reev.error.<CODE>` token out of an error string; also accepts a
/// bare UPPER_SNAKE code when the whole message is the code.
String? _extractCode(String raw) {
  const marker = 'reev.error.';
  final at = raw.indexOf(marker);
  if (at >= 0) {
    final rest = raw.substring(at + marker.length);
    final end = rest.indexOf(RegExp(r'[^A-Z0-9_]'));
    return end < 0 ? rest : rest.substring(0, end);
  }
  final trimmed = raw.trim();
  if (RegExp(r'^[A-Z][A-Z0-9_]{2,}$').hasMatch(trimmed)) return trimmed;
  return null;
}

/// Code-based variant for command-ACK paths (reasonCode/status instead of a
/// thrown error). Unmapped codes fall back to [fallback].
String hubErrorCodeText(BuildContext context, String? code,
    {required String fallback}) {
  if (code != null && code.isNotEmpty) {
    final mapped = hubErrorMessage(ScreensL10n.of(context), code);
    if (mapped != null) return mapped;
  }
  return fallback;
}
