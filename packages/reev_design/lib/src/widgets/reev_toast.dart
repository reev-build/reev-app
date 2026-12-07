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
    this.onDismiss,
    this.dismissLabel = 'Close',
  });

  final String message;
  final ReevToastKind kind;
  final String? actionLabel;
  final VoidCallback? onAction;

  /// Closes this toast by hand. Null renders no close control, which is the
  /// reference's `dismissible` gate (toast.tsx:370-381 @82a618d4);
  /// [ReevToaster] always supplies one.
  final VoidCallback? onDismiss;

  /// Accessible name of the close control (reference `dismissLabel`).
  final String dismissLabel;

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
              // Reference per-toast close control (toast.tsx:370-381): an X
              // with an accessible name, so a message can be dismissed by
              // hand instead of waiting out its timer.
              if (onDismiss != null) ...[
                const SizedBox(width: ReevSpacing.s2),
                Semantics(
                  button: true,
                  label: dismissLabel,
                  excludeSemantics: true,
                  child: Material(
                    type: MaterialType.transparency,
                    child: InkWell(
                      onTap: onDismiss,
                      borderRadius: context.shape.xlRadius,
                      child: Padding(
                        padding: const EdgeInsets.all(ReevSpacing.s1),
                        child: Icon(
                          Icons.close,
                          size: 18,
                          color: colors.foregroundSubtle,
                        ),
                      ),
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

/// Shows toasts in the root Overlay above the bottom inset.
///
/// The reference keeps a list, not one slot (toast.tsx:136-165 @82a618d4):
/// each toast owns its timer and its close control, a new message joins the
/// stack instead of wiping the one before it, and a message that carries a
/// [dedupeKey] replaces the earlier toast with the same key rather than
/// piling up (`upsertToastItem`, toast.tsx:53-56).
class ReevToaster {
  ReevToaster._();

  static final List<_ReevToastItem> _items = [];
  static OverlayEntry? _host;
  static int _nextId = 0;

  /// Shows [message] and returns its id, so a caller can dismiss just this
  /// toast. [dedupeKey] replaces a toast already showing under the same key: a
  /// save retried three times says one thing, not three.
  static int show(
    BuildContext context, {
    required String message,
    ReevToastKind kind = ReevToastKind.info,
    String? actionLabel,
    VoidCallback? onAction,
    String? dedupeKey,
    String dismissLabel = 'Close',
    Duration duration = const Duration(seconds: 4),
  }) {
    final id = _nextId++;
    if (dedupeKey != null) {
      for (final old in _items.where((i) => i.dedupeKey == dedupeKey).toList()) {
        old.timer?.cancel();
        _items.remove(old);
      }
    }
    final item = _ReevToastItem(
      id: id,
      message: message,
      kind: kind,
      actionLabel: actionLabel,
      onAction: onAction,
      dedupeKey: dedupeKey,
      dismissLabel: dismissLabel,
      theme: Theme.of(context),
      dir: Directionality.of(context),
    );
    item.timer = Timer(duration, () => dismiss(id));
    _items.add(item);
    if (_host == null) {
      final overlay = Overlay.of(context, rootOverlay: true);
      _host = OverlayEntry(builder: _stack);
      overlay.insert(_host!);
    } else {
      _host!.markNeedsBuild();
    }
    return id;
  }

  /// Dismisses the toast [id], or every toast when no id is given.
  static void dismiss([int? id]) {
    if (id == null) {
      for (final it in _items) {
        it.timer?.cancel();
      }
      _items.clear();
    } else {
      final i = _items.indexWhere((it) => it.id == id);
      if (i < 0) return;
      _items[i].timer?.cancel();
      _items.removeAt(i);
    }
    if (_items.isEmpty) {
      _host?.remove();
      _host = null;
    } else {
      _host?.markNeedsBuild();
    }
  }

  static Widget _stack(BuildContext context) {
    final bottom = MediaQuery.viewPaddingOf(context).bottom +
        MediaQuery.viewInsetsOf(context).bottom +
        context.glass.headerHeight +
        28;
    return PositionedDirectional(
      start: 16,
      end: 16,
      bottom: bottom,
      child: Align(
        alignment: Alignment.bottomCenter,
        child: ConstrainedBox(
          // A stack of messages may outgrow the room above the field; the
          // reference's four stacks scroll with the page, this one scrolls in
          // place instead of overflowing.
          constraints: BoxConstraints(
            maxHeight: MediaQuery.sizeOf(context).height * 0.45,
          ),
          child: ListView.builder(
            shrinkWrap: true,
            padding: EdgeInsets.zero,
            itemCount: _items.length,
            itemBuilder: (_, i) {
              final it = _items[i];
              return Padding(
                padding: EdgeInsetsDirectional.only(
                  top: i == 0 ? 0 : ReevSpacing.s2,
                ),
                child: Theme(
                  data: it.theme,
                  child: Directionality(
                    textDirection: it.dir,
                    child: Align(
                      child: Material(
                        type: MaterialType.transparency,
                        child: ReevToast(
                          message: it.message,
                          kind: it.kind,
                          actionLabel: it.actionLabel,
                          onAction: it.actionLabel == null
                              ? null
                              : () {
                                  it.onAction?.call();
                                  dismiss(it.id);
                                },
                          onDismiss: () => dismiss(it.id),
                          dismissLabel: it.dismissLabel,
                        ),
                      ),
                    ),
                  ),
                ),
              );
            },
          ),
        ),
      ),
    );
  }
}

class _ReevToastItem {
  _ReevToastItem({
    required this.id,
    required this.message,
    required this.kind,
    required this.theme,
    required this.dir,
    required this.dismissLabel,
    this.actionLabel,
    this.onAction,
    this.dedupeKey,
  });

  final int id;
  final String message;
  final ReevToastKind kind;
  final ThemeData theme;
  final TextDirection dir;
  final String dismissLabel;
  final String? actionLabel;
  final VoidCallback? onAction;
  final String? dedupeKey;
  Timer? timer;
}
