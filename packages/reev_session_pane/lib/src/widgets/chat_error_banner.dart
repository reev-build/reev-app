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
        // One row: info, the truncated message, then the actions (reference
        // ChatErrorBanner.tsx:283-349 @82a618d4 keeps Details, Copy and the dismiss X on
        // the message's own line; a second action row doubled the card's
        // height and made it the loudest thing on the screen).
        child: Row(
          children: [
            if (!modelConfigMissing) ...[
              Icon(
                hookBlocked ? Icons.anchor_outlined : Icons.info_outline,
                key: Key(hookBlocked
                    ? 'chat-error-hook-icon'
                    : 'chat-error-info-icon'),
                size: 16,
                color: colors.foreground,
              ),
              const SizedBox(width: 8),
            ],
            // The message takes the room the actions leave (reference: flex-1
            // min-w-0 truncate) and never wraps.
            Expanded(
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
            if (modelConfigMissing && onOpenModelSettings != null)
              _BannerAction(
                key: const Key('chat-error-set-models'),
                icon: Icons.settings_outlined,
                label: s.t('errSetModels'),
                onPressed: onOpenModelSettings,
              ),
            if (!modelConfigMissing && error.detail != null)
              _BannerAction(
                key: const Key('chat-error-details'),
                label: s.t('errExpandDetails'),
                onPressed: () => _showDetails(context, message),
              ),
            // Deliberate divergence from the reference's text-labelled
            // actions: at 390dp three text actions left the message about
            // fifteen characters, and a banner that cannot say what failed is
            // decoration. Copy and Retry are icon-only and Details is one short
            // word, so the line keeps most of the width. Do not "restore
            // parity" here without a phone-width render to prove the message
            // still reads.
            if (!modelConfigMissing)
              _BannerAction(
                key: const Key('chat-error-copy'),
                icon: Icons.copy_outlined,
                label: s.t('errCopyFull'),
                iconOnly: true,
                onPressed: () => _copy(context, message),
              ),
            if (!modelConfigMissing && onReportIssue != null)
              _BannerAction(
                key: const Key('chat-error-feedback'),
                label: s.t('errFeedback'),
                onPressed: onReportIssue,
              ),
            if (isRemoteConnectionFailure && onReconnect != null)
              _BannerAction(
                key: const Key('chat-error-reconnect'),
                label: s.t('remoteReconnect'),
                onPressed: onReconnect,
              )
            else if (!modelConfigMissing && onRetry != null)
              // Icon-only for the same reason Copy is: a second word in this
              // row pushed the one-line summary down to "The request para...".
              // The word stays as the tooltip and the semantics label, so it
              // is still announced; a circular arrow is what it looks like.
              _BannerAction(
                key: const Key('chat-error-retry'),
                icon: Icons.refresh,
                label: s.t('errRetry'),
                iconOnly: true,
                onPressed: retryDisabled ? null : onRetry,
              ),
            if (onDismiss != null)
              MinHitTarget(
                child: IconButton(
                  key: const Key('chat-error-dismiss'),
                  tooltip: s.t('errDismiss'),
                  visualDensity: VisualDensity.compact,
                  icon: const Icon(Icons.close, size: 16),
                  onPressed: onDismiss,
                ),
              ),
          ],
        ),
      ),
    );
  }

  /// A text action in the banner's single row: compact height, same 44dp hit
  /// target as every other action here.
  static Widget _BannerAction({
    required Key key,
    required String label,
    required VoidCallback? onPressed,
    IconData? icon,
    bool iconOnly = false,
  }) {
    const style = TextStyle(fontSize: 13);
    if (iconOnly) {
      return MinHitTarget(
        child: IconButton(
          key: key,
          tooltip: label,
          iconSize: 16,
          visualDensity: VisualDensity.compact,
          onPressed: onPressed,
          icon: Icon(icon ?? Icons.more_horiz),
        ),
      );
    }
    final child = Text(label, style: style);
    return MinHitTarget(
      child: TextButton(
        key: key,
        style: TextButton.styleFrom(
            padding: const EdgeInsets.symmetric(horizontal: 8),
            visualDensity: VisualDensity.compact,
            tapTargetSize: MaterialTapTargetSize.shrinkWrap),
        onPressed: onPressed,
        child: icon == null
            ? child
            : Row(mainAxisSize: MainAxisSize.min, children: [
                Icon(icon, size: 14),
                const SizedBox(width: 4),
                child,
              ]),
      ),
    );
  }

  /// Divergence from the reference, on purpose: ChatErrorBanner.tsx opens a
  /// Dialog with the body in a scrollable <pre>; on a phone the pane's sheet is
  /// this app's idiom for the same content, so the sheet stands in for it. The
  /// body is still shown verbatim, monospace, scrollable, and only from here.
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
