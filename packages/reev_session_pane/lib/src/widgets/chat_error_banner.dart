/// ChatErrorBanner, ported from ui/src/ChatErrorBanner.tsx: single-line
/// truncated summary, Set-models / Details / Copy / Report / Reconnect /
/// Retry / Dismiss actions. Details open a sheet on mobile (the original
/// moved the inline expand to a dialog for scroll stability).
library;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/strings.dart';
import '../logic/chat_error.dart';
import 'min_hit_target.dart';

class ChatErrorBanner extends StatelessWidget {
  const ChatErrorBanner({
    super.key,
    required this.error,
    this.onRetry,
    this.retryDisabled = false,
    this.onDismiss,
    this.onOpenModelSettings,
    this.onReconnect,
    this.onReportIssue,
    this.modelConfigTarget = 'local',
    this.isRemoteConnectionFailure = false,
    this.remoteFailureMessage,
    this.providerBusinessMessageKey,
    this.suspiciousEmptyModelResult,
  });

  final PaneUiError error;
  final VoidCallback? onRetry;
  final bool retryDisabled;
  final VoidCallback? onDismiss;
  final VoidCallback? onOpenModelSettings;

  /// Original: shown instead of Retry on remote connection failures.
  final VoidCallback? onReconnect;

  /// Original: opens the feedback form prefilled with the error context.
  final VoidCallback? onReportIssue;

  /// 'local' | 'remote' (original ChatErrorBannerModelConfigTarget).
  final String modelConfigTarget;

  /// Host tells the banner the error is a remote connection failure
  /// (getRemoteConnectionFailureCode != null in the original).
  final bool isRemoteConnectionFailure;

  /// Host seams for libs pending in the source drop; see chat_error.dart.
  final String? Function(PaneUiError error)? remoteFailureMessage;
  final String? Function(String? code, String message)? providerBusinessMessageKey;
  final bool Function(String message)? suspiciousEmptyModelResult;

  @override
  Widget build(BuildContext context) {
    if (shouldSuppressChatErrorBanner(error)) return const SizedBox.shrink();
    final s = PaneStrings.of(context);
    final colors = context.colors;
    String t(String key, [Map<String, String>? values]) => s.tf(key, values);
    final message = resolveChatErrorDisplayMessage(
      error,
      t,
      modelConfigTarget: modelConfigTarget,
      remoteFailureMessage: remoteFailureMessage,
      providerBusinessMessageKey:
          providerBusinessMessageKey ?? defaultProviderBusinessMessageKey,
      suspiciousEmptyModelResult:
          suspiciousEmptyModelResult ?? isSuspiciousEmptyModelResultMessage,
    );
    final modelConfigMissing = isModelConfigMissingError(error);
    final hookBlocked = error.code == 'fault.runtime.hookBlocked';

    return Center(
      child: Container(
        key: const Key('chat-error-banner'),
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
        decoration: BoxDecoration(
          color: colors.surface,
          borderRadius: BorderRadius.circular(12),
          border: Border.all(color: colors.border),
        ),
        child: Wrap(
          crossAxisAlignment: WrapCrossAlignment.center,
          spacing: 8,
          runSpacing: 8,
          children: [
            if (!modelConfigMissing)
              ConstrainedBox(
                constraints: const BoxConstraints(minWidth: 120),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Icon(
                      hookBlocked
                          ? Icons.anchor_outlined
                          : Icons.info_outline,
                      key: Key(hookBlocked
                          ? 'chat-error-hook-icon'
                          : 'chat-error-info-icon'),
                      size: 16,
                      color: colors.foreground,
                    ),
                    const SizedBox(width: 8),
                    Flexible(
                      child: Text(
                        message,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                            fontSize: 13,
                            fontWeight: FontWeight.w500,
                            color: colors.foreground),
                      ),
                    ),
                  ],
                ),
              )
            else
              const SizedBox.shrink(),
            if (modelConfigMissing && onOpenModelSettings != null)
              MinHitTarget(
                child: TextButton.icon(
                  key: const Key('chat-error-set-models'),
                  onPressed: onOpenModelSettings,
                  icon: const Icon(Icons.settings_outlined, size: 14),
                  label: Text(s.t('errSetModels')),
                ),
              ),
            if (!modelConfigMissing && error.detail != null)
              MinHitTarget(
                child: TextButton(
                  key: const Key('chat-error-details'),
                  onPressed: () => _showDetails(context, message),
                  child: Text(s.t('errExpandDetails')),
                ),
              ),
            if (!modelConfigMissing)
              MinHitTarget(
                child: TextButton.icon(
                  key: const Key('chat-error-copy'),
                  onPressed: () => _copy(context, message),
                  icon: const Icon(Icons.copy_outlined, size: 14),
                  label: Text(s.t('errCopyFull')),
                ),
              ),
            if (!modelConfigMissing && onReportIssue != null)
              MinHitTarget(
                child: TextButton(
                  key: const Key('chat-error-feedback'),
                  onPressed: onReportIssue,
                  child: Text(s.t('errFeedback')),
                ),
              ),
            if (isRemoteConnectionFailure && onReconnect != null)
              MinHitTarget(
                child: TextButton(
                  key: const Key('chat-error-reconnect'),
                  onPressed: onReconnect,
                  child: Text(s.t('remoteReconnect')),
                ),
              )
            else if (!modelConfigMissing && onRetry != null)
              MinHitTarget(
                child: TextButton(
                  key: const Key('chat-error-retry'),
                  onPressed: retryDisabled ? null : onRetry,
                  child: Text(s.t('errRetry')),
                ),
              ),
            if (onDismiss != null)
              MinHitTarget(
                child: IconButton(
                  key: const Key('chat-error-dismiss'),
                  tooltip: s.t('errDismiss'),
                  icon: const Icon(Icons.close, size: 16),
                  onPressed: onDismiss,
                ),
              ),
          ],
        ),
      ),
    );
  }

  void _showDetails(BuildContext context, String message) {
    final s = PaneStrings.of(context);
    final colors = context.colors;
    showReevSheet<void>(
      context: context,
      builder: (sheetContext) => ReevSheet(
        title: Text(message, softWrap: true),
        child: ConstrainedBox(
          constraints: BoxConstraints(
              maxHeight: MediaQuery.sizeOf(context).height * 0.6),
          child: SingleChildScrollView(
            child: Container(
              width: double.infinity,
              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
              decoration: BoxDecoration(
                color: colors.surface,
                borderRadius: BorderRadius.circular(12),
                border: Border.all(color: colors.border),
              ),
              child: Text(
                error.detail ?? '',
                style: TextStyle(
                    fontSize: 13, color: colors.foregroundSubtle),
              ),
            ),
          ),
        ),
        actions: [
          ReevButton(
            label: s.t('errCollapseDetails'),
            variant: ReevButtonVariant.ghost,
            onPressed: () => Navigator.of(sheetContext).pop(),
          ),
        ],
      ),
    );
  }

  Future<void> _copy(BuildContext context, String message) async {
    final s = PaneStrings.of(context);
    final messengerContext = context;
    try {
      await Clipboard.setData(ClipboardData(
          text: buildErrorCopyText(
        (key, [values]) => s.tf(key, values),
        message: message,
        detail: error.detail,
        traceId: error.traceId,
      )));
      if (messengerContext.mounted) {
        ReevToaster.show(messengerContext, message: s.t('errCopyCopied'));
      }
    } catch (copyError) {
      if (messengerContext.mounted) {
        ReevToaster.show(messengerContext,
            message: s.tf('errCopyFailed', {'error': copyError.toString()}));
      }
    }
  }
}
