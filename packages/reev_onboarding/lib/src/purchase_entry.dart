import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'onboarding_strings.dart';

/// Plan-inventory gate status shared by every purchase entry point
/// (web: useCodingPlanEntryGate over CodingPlanEntryInventory).
enum ReevPurchaseGateStatus { loading, ready, error }

/// CodingPlanEntryButton port: every purchase entry shares one inventory
/// query. While loading the button is disabled with the loading label; on
/// error the button becomes a retry and never fires the purchase action.
class ReevCodingPlanEntryButton extends StatelessWidget {
  const ReevCodingPlanEntryButton({
    super.key,
    required this.label,
    required this.status,
    this.onPressed,
    this.onRetry,
    this.bypassGate = false,
    this.variant = ReevButtonVariant.primary,
    this.icon,
  });

  final String label;
  final ReevPurchaseGateStatus status;
  final VoidCallback? onPressed;
  final VoidCallback? onRetry;

  /// True for entries that skip the shared inventory gate (web: bypassGate).
  final bool bypassGate;
  final ReevButtonVariant variant;
  final Widget? icon;

  @override
  Widget build(BuildContext context) {
    final s = ReevOnboardingStrings.of(context);
    final effective = bypassGate ? ReevPurchaseGateStatus.ready : status;
    final effectiveLabel = switch (effective) {
      ReevPurchaseGateStatus.ready => label,
      ReevPurchaseGateStatus.loading => s.purchaseEntryLoading,
      ReevPurchaseGateStatus.error => s.purchaseEntryRetry,
    };
    return ReevButton(
      label: effectiveLabel,
      icon: icon,
      variant: variant,
      onPressed: switch (effective) {
        ReevPurchaseGateStatus.ready => onPressed,
        ReevPurchaseGateStatus.loading => null,
        ReevPurchaseGateStatus.error => onRetry,
      },
    );
  }
}

/// CodingPlanUpgradeDialog shell port. The original opens an embedded
/// webview pointed at the store website; the app only owns the chrome:
/// a loading state, a load-error fallback that directs the user to the
/// website (the web deliberately has no legacy dialog fallback), and the
/// close affordance. The webview body itself is host-supplied.
class ReevCodingPlanUpgradeDialogShell extends StatelessWidget {
  const ReevCodingPlanUpgradeDialogShell({
    super.key,
    required this.onClose,
    this.loading = false,
    this.loadError,
    this.onOpenWebsite,
    this.webview,
    this.title,
  });

  final VoidCallback onClose;

  /// True while the embedded page is loading.
  final bool loading;

  /// Webview load/crash failure description; shows the website fallback.
  final String? loadError;

  /// Opens the store website externally (fallback path).
  final VoidCallback? onOpenWebsite;

  /// Host-supplied webview body (e.g. a platform webview widget).
  final Widget? webview;

  final String? title;

  @override
  Widget build(BuildContext context) {
    final s = ReevOnboardingStrings.of(context);
    final colors = context.colors;
    final typography = context.typography;

    return Dialog(
      backgroundColor: colors.background,
      insetPadding: const EdgeInsets.all(24),
      shape: RoundedRectangleBorder(borderRadius: context.shape.x3lRadius),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 960),
        child: SizedBox(
          height: 640,
          child: Column(
            children: [
              ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 48),
                child: Padding(
                  padding: const EdgeInsetsDirectional.symmetric(
                    horizontal: ReevSpacing.s4,
                    vertical: 4,
                  ),
                  child: Row(
                    children: [
                      Expanded(
                        child: Semantics(
                          header: true,
                          child: Text(
                            title ?? s.purchaseDialogTitle,
                            maxLines: 2,
                            overflow: TextOverflow.ellipsis,
                            style: typography.base.copyWith(
                              color: colors.foreground,
                              fontWeight: FontWeight.w500,
                            ),
                          ),
                        ),
                      ),
                      if (loading)
                        SizedBox(
                          width: 16,
                          height: 16,
                          child: CircularProgressIndicator(
                            strokeWidth: 2,
                            color: colors.foregroundSubtle,
                          ),
                        ),
                      IconButton(
                        tooltip: s.cancel,
                        onPressed: onClose,
                        icon: const Icon(Icons.close, size: 16),
                        color: colors.foregroundSubtle,
                      ),
                    ],
                  ),
                ),
              ),
              Divider(height: 1, color: colors.border),
              Expanded(
                child: loadError != null
                    ? Center(
                        child: ConstrainedBox(
                          constraints: const BoxConstraints(maxWidth: 420),
                          child: Column(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              ReevBanner(
                                kind: ReevBannerKind.warning,
                                message: s.purchaseLoadErrorGoToWebsite,
                              ),
                              const SizedBox(height: ReevSpacing.s4),
                              ReevButton(
                                label: s.purchaseOpenWebsite,
                                icon: const Icon(
                                  Icons.open_in_new,
                                  size: 16,
                                  textDirection: TextDirection.ltr,
                                ),
                                onPressed: onOpenWebsite,
                              ),
                            ],
                          ),
                        ),
                      )
                    : Stack(
                        fit: StackFit.expand,
                        children: [
                          webview ?? const SizedBox.shrink(),
                          if (loading)
                            Center(
                              child: SizedBox(
                                width: 24,
                                height: 24,
                                child: CircularProgressIndicator(
                                  strokeWidth: 2,
                                  color: colors.foregroundSubtle,
                                ),
                              ),
                            ),
                        ],
                      ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
