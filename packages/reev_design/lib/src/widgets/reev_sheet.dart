import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_spacing.dart';
import 'reev_glass.dart';

/// Bottom sheet surface: FakeGlass (no blur), 20dp top radius on compact
/// widths (foundations 5.1 / styles.css 3372). Scrollable, keyboard-inset
/// aware, drag handle, back button dismisses (route default).
class ReevSheet extends StatelessWidget {
  const ReevSheet({super.key, this.title, required this.child, this.actions});

  final Widget? title;
  final Widget child;
  final List<Widget>? actions;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final glass = context.glass;
    final shape = context.shape;
    final typography = context.typography;
    final highContrast = MediaQuery.maybeOf(context)?.highContrast ?? false;
    final compact = MediaQuery.sizeOf(context).width < 600;
    final r = Radius.circular(compact ? shape.sheetCompact : shape.x3l);
    final BorderRadiusGeometry radius = BorderRadiusDirectional.only(
      topStart: r,
      topEnd: r,
    );
    final media = MediaQuery.of(context);
    final bottomInset = media.padding.bottom;
    return Semantics(
      scopesRoute: true,
      namesRoute: true,
      explicitChildNodes: true,
      child: Padding(
        padding: EdgeInsets.only(bottom: media.viewInsets.bottom),
        child: ConstrainedBox(
          constraints: BoxConstraints(maxHeight: media.size.height * 0.9),
          child: ReevOutsideShadow(
            radius: radius.resolve(Directionality.of(context)),
            shadows: glass.headerShadow,
            child: DecoratedBox(
              decoration: BoxDecoration(
                color: glass.surfaceFill(highContrast),
                borderRadius: radius,
                border: Border.all(color: glass.surfaceBorder),
              ),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Center(
                    child: Container(
                      margin: const EdgeInsets.only(top: 8, bottom: 4),
                      width: 36,
                      height: 4,
                      decoration: BoxDecoration(
                        color: colors.resizeHandle,
                        borderRadius: BorderRadius.circular(shape.full),
                      ),
                    ),
                  ),
                  if (title != null)
                    Padding(
                      padding: const EdgeInsetsDirectional.fromSTEB(
                        ReevSpacing.s4,
                        ReevSpacing.s2,
                        ReevSpacing.s4,
                        0,
                      ),
                      child: DefaultTextStyle(
                        style: typography.lg.copyWith(
                          color: colors.foreground,
                          fontWeight: FontWeight.w700,
                        ),
                        child: title!,
                      ),
                    ),
                  Flexible(
                    child: SingleChildScrollView(
                      // The actions row pads the bottom inset itself. Without
                      // actions, the last row would sit under the home
                      // indicator on a gesture-nav phone, so the scroll
                      // content carries it instead.
                      padding: EdgeInsetsDirectional.fromSTEB(
                        ReevSpacing.s4,
                        ReevSpacing.s4,
                        ReevSpacing.s4,
                        ReevSpacing.s4 + (actions == null ? bottomInset : 0),
                      ),
                      child: DefaultTextStyle(
                        style: typography.base.copyWith(
                          color: colors.foreground,
                        ),
                        // A Material ancestor, so a ListTile inside a sheet
                        // paints its ink on the sheet instead of tripping
                        // "ListTile background color or ink splashes may be
                        // invisible" against the DecoratedBox above it.
                        child: Material(
                          type: MaterialType.transparency,
                          child: child,
                        ),
                      ),
                    ),
                  ),
                  if (actions != null)
                    Padding(
                      padding: EdgeInsetsDirectional.fromSTEB(
                        ReevSpacing.s4,
                        0,
                        ReevSpacing.s4,
                        ReevSpacing.s4 + bottomInset,
                      ),
                      child: Wrap(
                        alignment: WrapAlignment.end,
                        spacing: ReevSpacing.s2,
                        runSpacing: ReevSpacing.s2,
                        children: actions!,
                      ),
                    ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Shows a [ReevSheet]; returns the typed value popped by the sheet.
Future<T?> showReevSheet<T>({
  required BuildContext context,
  required WidgetBuilder builder,
  bool isDismissible = true,
}) {
  return showModalBottomSheet<T>(
    context: context,
    isScrollControlled: true,
    isDismissible: isDismissible,
    backgroundColor: const Color(0x00000000),
    elevation: 0,
    barrierColor: const Color(0x66000000),
    builder: builder,
  );
}
