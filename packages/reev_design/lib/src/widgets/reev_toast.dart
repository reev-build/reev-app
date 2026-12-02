import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_spacing.dart';
import 'reev_glass.dart';
import '../tokens/reev_legible.dart';

enum ReevToastKind { info, success, warning, destructive }

/// Toast body (FakeGlass, no blur). Status is carried by icon + text, never
/// by color alone. Announced as a polite live region.
class ReevToast extends StatelessWidget {
  const ReevToast({
    super.key,
    required this.message,
    this.kind = ReevToastKind.info,
    this.actionLabel,
    this.onAction,
  });

  final String message;
  final ReevToastKind kind;
  final String? actionLabel;
  final VoidCallback? onAction;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final glass = context.glass;
    final typography = context.typography;
    final highContrast = MediaQuery.maybeOf(context)?.highContrast ?? false;
    final (Color accent, IconData icon) = switch (kind) {
      ReevToastKind.info => (colors.brand, Icons.info_outline),
      ReevToastKind.success => (colors.success, Icons.check_circle_outline),
      ReevToastKind.warning => (
        reevLegibleOn(
          colors.warning,
          colors.toast,
          colors.foreground,
          min: 3.0,
        ),
        Icons.warning_amber_rounded,
      ),
      ReevToastKind.destructive => (colors.destructive, Icons.error_outline),
    };
    return Semantics(
      liveRegion: true,
      container: true,
      child: ReevOutsideShadow(
        radius: context.shape.x2lRadius,
        shadows: glass.headerShadow,
        child: Container(
          constraints: const BoxConstraints(
            minHeight: ReevSpacing.minTouchTarget,
            maxWidth: 480,
          ),
          padding: const EdgeInsetsDirectional.symmetric(
            horizontal: ReevSpacing.s3,
            vertical: ReevSpacing.s2,
          ),
          decoration: BoxDecoration(
            color: glass.surfaceFill(highContrast),
            borderRadius: context.shape.x2lRadius,
            border: Border.all(color: glass.surfaceBorder),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(icon, size: 20, color: accent),
              const SizedBox(width: ReevSpacing.s2),
              Flexible(
                child: Text(
                  message,
                  style: typography.base.copyWith(color: colors.foreground),
                ),
              ),
              if (actionLabel != null) ...[
                const SizedBox(width: ReevSpacing.s2),
                TextButton(
                  onPressed: onAction,
                  child: Text(
                    actionLabel!,
                    style: typography.base.copyWith(
                      color: colors.brand,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

/// Shows a toast in the root Overlay above the bottom inset. One at a time:
/// a new toast replaces the current one. Returns a handle to dismiss early.
class ReevToaster {
  ReevToaster._();
  static OverlayEntry? _entry;
  static Timer? _timer;

  static void show(
    BuildContext context, {
    required String message,
    ReevToastKind kind = ReevToastKind.info,
    String? actionLabel,
    VoidCallback? onAction,
    Duration duration = const Duration(seconds: 4),
  }) {
    dismiss();
    final overlay = Overlay.of(context, rootOverlay: true);
    final bottom =
        MediaQuery.viewPaddingOf(context).bottom +
        MediaQuery.viewInsetsOf(context).bottom;
    final glass = context.glass;
    final theme = Theme.of(context);
    final dir = Directionality.of(context);
    _entry = OverlayEntry(
      builder: (_) => Theme(
        data: theme,
        child: Directionality(
          textDirection: dir,
          child: PositionedDirectional(
            start: 16,
            end: 16,
            bottom: bottom + glass.headerHeight + 28,
            child: Align(
              child: ReevToast(
                message: message,
                kind: kind,
                actionLabel: actionLabel,
                onAction: () {
                  onAction?.call();
                  dismiss();
                },
              ),
            ),
          ),
        ),
      ),
    );
    overlay.insert(_entry!);
    _timer = Timer(duration, dismiss);
  }

  static void dismiss() {
    _timer?.cancel();
    _timer = null;
    _entry?.remove();
    _entry = null;
  }
}
