import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_spacing.dart';
import 'reev_button.dart';
import 'reev_glass.dart';

/// Dialog surface (FakeGlass, no blur). Scrollable, keyboard-inset aware
/// (Dialog handles viewInsets), barrier black@45% (foundations 5.6 gap: the
/// value was not extracted from the web; 45% is the midpoint of the stated
/// 40-50% range and is logged as an assumption).
class ReevDialog extends StatelessWidget {
  const ReevDialog({
    super.key,
    this.title,
    required this.content,
    this.actions,
    this.semanticLabel,
  });

  /// Spoken dialog name (TalkBack announces it when the dialog opens).
  final String? semanticLabel;
  final Widget? title;
  final Widget content;
  final List<Widget>? actions;

  static const barrierColor = Color(0x73000000);

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final glass = context.glass;
    final shape = context.shape;
    final typography = context.typography;
    final highContrast = MediaQuery.maybeOf(context)?.highContrast ?? false;
    return Semantics(
      scopesRoute: true,
      namesRoute: true,
      explicitChildNodes: true,
      label: semanticLabel,
      child: Dialog(
        backgroundColor: const Color(0x00000000),
        elevation: 0,
        insetPadding: const EdgeInsets.symmetric(horizontal: 24, vertical: 24),
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 420),
          child: ReevOutsideShadow(
            radius: shape.x3lRadius,
            shadows: glass.headerShadow,
            child: DecoratedBox(
              decoration: BoxDecoration(
                color: glass.surfaceFill(highContrast),
                borderRadius: shape.x3lRadius,
                border: Border.all(color: glass.surfaceBorder),
              ),
              child: Padding(
                padding: const EdgeInsetsDirectional.all(ReevSpacing.s4),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    if (title != null)
                      DefaultTextStyle(
                        style: typography.xl.copyWith(
                          color: colors.foreground,
                          fontWeight: FontWeight.w700,
                        ),
                        child: title!,
                      ),
                    if (title != null) const SizedBox(height: ReevSpacing.s3),
                    Flexible(
                      child: SingleChildScrollView(
                        child: DefaultTextStyle(
                          style: typography.base.copyWith(
                            color: colors.foregroundSubtle,
                          ),
                          child: content,
                        ),
                      ),
                    ),
                    if (actions != null) ...[
                      const SizedBox(height: ReevSpacing.s4),
                      Wrap(
                        alignment: WrapAlignment.end,
                        spacing: ReevSpacing.s2,
                        runSpacing: ReevSpacing.s2,
                        children: actions!,
                      ),
                    ],
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

Future<T?> showReevDialog<T>({
  required BuildContext context,
  required WidgetBuilder builder,
  bool barrierDismissible = true,
}) => showDialog<T>(
  context: context,
  barrierDismissible: barrierDismissible,
  barrierColor: ReevDialog.barrierColor,
  builder: builder,
);

/// Confirm dialog. Returns true on confirm, false on cancel, null if
/// dismissed. Rule (foundations 5.6): a destructive confirm is never the
/// default focus; focus starts on Cancel.
Future<bool?> showReevConfirm({
  required BuildContext context,
  required String title,
  required String message,
  required String confirmLabel,
  required String cancelLabel,
  bool destructive = false,
}) {
  return showReevDialog<bool>(
    context: context,
    builder: (ctx) => ReevDialog(
      semanticLabel: title,
      title: Text(title),
      content: Text(message),
      actions: [
        ReevButton(
          label: cancelLabel,
          variant: ReevButtonVariant.ghost,
          autofocus: destructive,
          onPressed: () => Navigator.of(ctx).pop(false),
        ),
        ReevButton(
          label: confirmLabel,
          variant: destructive
              ? ReevButtonVariant.destructive
              : ReevButtonVariant.primary,
          autofocus: !destructive,
          onPressed: () => Navigator.of(ctx).pop(true),
        ),
      ],
    ),
  );
}
