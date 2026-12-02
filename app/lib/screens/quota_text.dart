import 'dart:ui' show Locale;

import 'package:intl/intl.dart';
import 'package:reev_l10n/reev_l10n.dart';

/// Resolves the original ConversationQuotaBanner copy (MESSAGE_IDS +
/// resolveMessageId in v4/ConversationQuotaBanner.tsx) from a snapshot
/// `quotaBanner` map. Returns null for an unknown kind.
String? quotaBannerText(ReevL10n r, Locale locale, Map<String, dynamic> b) {
  final model = '${b['modelName'] ?? ''}';
  final server = '${b['mcpServerName'] ?? ''}';
  final tokens = b['remainingTokens'];
  final remaining = tokens is num
      ? NumberFormat.compact(locale: locale.languageCode)
          .format(tokens)
      : '-';
  final pct = b['remainingPercent'];
  final percent = pct is num ? pct.clamp(0, 100).round() : 0;
  switch ('${b['kind']}') {
    case 'model-very-low':
      return switch ('${b['quotaPeriod']}') {
        'daily' => r.chatQuotaStartPlanBucketDailyLow(model, percent, remaining),
        'one_time' =>
          r.chatQuotaStartPlanBucketActivityLow(model, percent, remaining),
        _ => r.chatQuotaStartPlanModelVeryLow(model, percent, remaining),
      };
    case 'model-exhausted':
      return r.chatQuotaStartPlanModelExhausted(model);
    case 'daily-exhausted':
      return r.chatQuotaStartPlanDailyExhausted;
    case 'concurrent-limit':
      return '${b['concurrentLimitReason']}' == 'retry-exhausted-busy'
          ? r.chatQuotaStartPlanConcurrentLimitRetryExhausted
          : r.chatQuotaStartPlanConcurrentLimit;
    case 'provider-limited':
      final m = b['providerLimitedMessage'];
      return m is String && m.trim().isNotEmpty
          ? m.trim()
          : r.chatQuotaProviderLimited;
    case 'mcp-quota-exhausted':
      return r.chatQuotaMcpQuotaExhausted(server);
    case 'mcp-plan-required':
      return r.chatQuotaMcpCodingPlanRequired(server);
  }
  return null;
}

/// Upgrade action label (original upgradeActionLabelId default
/// chat.quota.action.upgrade); the hub may name another via `actionKind`.
String? quotaBannerActionLabel(ReevL10n r, Map<String, dynamic> b) {
  return switch ('${b['actionKind'] ?? ''}') {
    'upgrade' => r.chatQuotaActionUpgrade,
    'renew' => r.chatQuotaActionRenew,
    'switch-model' => r.chatQuotaActionSwitchModel,
    'switch-provider' => r.chatQuotaActionSwitchProvider,
    'refresh' => r.chatQuotaActionRefresh,
    _ => null,
  };
}
