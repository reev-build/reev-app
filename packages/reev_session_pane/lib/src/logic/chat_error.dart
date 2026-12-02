/// ChatErrorBanner logic, ported verbatim from the original
/// ui/src/ChatErrorBanner.tsx. The remote-connection formatting is ported in
/// remote_connection_error.dart (remoteConnectionPresentationErrors.ts);
/// the request-verification check is inert: the reference drop's
/// errors.js stub returns undefined/false for every request-verification
/// read, so the default below is the plain-code business table.
library;

import 'remote_connection_error.dart';

/// The banner's error shape (original: ZCodeUiError).
class PaneUiError {
  const PaneUiError({this.code, required this.message, this.detail, this.traceId});
  final String? code;
  final String message;
  final String? detail;
  final String? traceId;
}

/// Historical snapshots persist a stale model-unavailable hint; only that
/// residue is suppressed (original comment: current send/draft errors must
/// still show).
const historicalModelUnavailableMessages = [
  '历史任务使用的模型已不可用',
  'The model used by this historical task is no longer available',
];

/// Codes whose UI copy comes from l10n, never from the service-layer message
/// (cross-process fallback, wrong language).
const localizedErrorCodes = {
  'TASK_OWNED_BY_OTHER_HOST',
  'STALE_TASK_OWNER_COMMAND',
  'NO_ACTIVE_TASK_OWNER',
  'OWNER_COMMAND_FAILED',
  'MEDIA_BUDGET_CURRENT_ATTACHMENT_TOO_LARGE',
  'MEDIA_BUDGET_CURRENT_IMAGE_TOO_LARGE',
  'MEDIA_BUDGET_CURRENT_VIDEO_TOO_LARGE',
  'ZCODE_RUNTIME_MODEL_UNAVAILABLE',
  'ZCODE_BIGMODEL_TEAM_PLAN_MEMBER_REQUIRED',
};

const _modelConfigMissingCodes = {
  'model_config_missing',
  'MODEL_CONFIG_MISSING',
  'ModelConfigMissing',
};

/// Structured-code-only check (original: do not match on readable messages,
/// wrapped UNKNOWN/SEND_FAILED errors could contain the same text).
bool isModelConfigMissingError(PaneUiError error) =>
    error.code != null && _modelConfigMissingCodes.contains(error.code);

/// Parses the Claude Code unknown-command message (verbatim regex).
({String command, String? args})? parseClaudeUnknownCommandMessage(
    String message) {
  final match = RegExp(r'Claude Code 未知命令\s+(\S+?)(?:（参数：([^）]+)）)?。')
      .firstMatch(message);
  if (match == null) return null;
  final args = match.group(2)?.trim();
  return (
    command: match.group(1)!,
    args: args == null || args.isEmpty ? null : args,
  );
}

typedef PaneErrorTranslator = String Function(String key,
    [Map<String, String>? values]);

/// Verbatim from lib/providerBusinessError.ts.
const suspiciousEmptyModelResultMessage =
    'Model returned no text, no tool calls, and no usage before completing the turn.';

/// Original isSuspiciousEmptyModelResultMessage.
bool isSuspiciousEmptyModelResultMessage(String? message) =>
    message != null &&
    (message.contains(suspiciousEmptyModelResultMessage) ||
        message.contains('Model returned no text'));

/// Verbatim PROVIDER_BUSINESS_ERROR_MESSAGE_IDS, keyed to pane l10n keys.
const providerBusinessErrorMessageKeys = {
  '1006': 'errBiz1006',
  '1005': 'errBiz1005',
  '3006': 'errBiz3006',
  '3002': 'errBiz3002',
  '3001': 'errBiz3001',
  '3007': 'errBiz3007',
  '3008': 'errBiz3008',
  '3009': 'errBiz3009',
  '3010': 'errBiz3010',
  '3102': 'errBiz3102',
  '2007': 'errBiz2007',
  '429': 'errBiz429',
};

/// Default provider-business mapping (original:
/// resolveRequestVerificationBusinessCode ?? resolveOffPeakTicketExpired...
/// ?? code). The drop's request-security-edition/errors.js is a stub
/// (resolveRequestVerificationBusinessCode always returns undefined), so the
/// request-verification rewrite never fires and this default is verbatim.
String? defaultProviderBusinessMessageKey(String? code, String message) =>
    providerBusinessErrorMessageKeys[code];

/// Default remote seam (original: getRemoteConnectionFailureCode +
/// formatRemoteConnectionError with only fallback + reasonCode). Returns null
/// when the error carries no structured remote code.
String? defaultRemoteFailureMessage(PaneUiError error, PaneErrorTranslator t) {
  final remoteCode = getRemoteConnectionFailureCode(
      code: error.code, message: error.message);
  if (remoteCode == null) return null;
  return formatRemoteConnectionError(t,
      fallback: error.message, reasonCode: remoteCode);
}

/// Resolves the banner's display message, in the original's call order:
/// remote connection failure -> model-config-missing -> Claude unknown
/// command -> provider business code -> suspicious empty result ->
/// localized code -> raw message.
///
/// [remoteFailureMessage] defaults to the ported
/// remoteConnectionPresentationErrors classifier; the override stays for
/// hosts carrying a RemoteTarget (wsl/docker title variants).
/// [providerBusinessMessageKey] stands in for
/// resolveRequestVerificationBusinessCode / resolveOffPeakTicketExpired…
/// + getProviderBusinessErrorMessageId. Both return null when N/A.
String resolveChatErrorDisplayMessage(
  PaneUiError error,
  PaneErrorTranslator t, {
  String modelConfigTarget = 'local',
  String? Function(PaneUiError error)? remoteFailureMessage,
  String? Function(String? code, String message)? providerBusinessMessageKey,
  bool Function(String message)? suspiciousEmptyModelResult,
}) {
  final remote =
      (remoteFailureMessage ?? (e) => defaultRemoteFailureMessage(e, t))
          .call(error);
  if (remote != null) return remote;
  if (isModelConfigMissingError(error)) {
    return t(modelConfigTarget == 'remote'
        ? 'errRemoteNoModel'
        : 'errNoModel');
  }
  if (error.code == 'CLAUDE_UNKNOWN_COMMAND') {
    final parsed = parseClaudeUnknownCommandMessage(error.message);
    if (parsed == null) return error.message;
    return parsed.args != null
        ? t('errClaudeUnknownCommandArgs',
            {'command': parsed.command, 'args': parsed.args!})
        : t('errClaudeUnknownCommand', {'command': parsed.command});
  }
  final businessKey = (providerBusinessMessageKey ??
      defaultProviderBusinessMessageKey)(error.code, error.message);
  if (businessKey != null) return t(businessKey);
  if ((suspiciousEmptyModelResult ?? isSuspiciousEmptyModelResultMessage)(
      error.message)) {
    return t('errSuspiciousEmpty');
  }
  final code = error.code;
  return code != null && localizedErrorCodes.contains(code)
      ? t('errCode_$code')
      : error.message;
}

/// Original shouldSuppressChatErrorBanner.
bool shouldSuppressChatErrorBanner(PaneUiError error) =>
    error.code == 'ZCODE_RUNTIME_MODEL_UNAVAILABLE' &&
    historicalModelUnavailableMessages.any(error.message.contains);

/// Original buildErrorCopyText: heading, summary, trace id, detail.
String buildErrorCopyText(
  PaneErrorTranslator t, {
  required String message,
  String? detail,
  String? traceId,
}) {
  return [
    t('errCopyHeading'),
    '',
    t('errCopySummary'),
    message,
    '',
    if (traceId != null) t('errCopyTraceId', {'traceId': traceId}),
    if (detail != null)
      ['', t('errCopyDetail'), detail].join('\n'),
  ].join('\n');
}
