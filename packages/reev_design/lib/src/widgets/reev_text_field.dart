import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_spacing.dart';

/// P0 text field (design-system-foundations 5.1). Focused border uses
/// inputBorderFocused; the visible focus state is required because the web
/// suppresses focus rings globally, which Flutter must not copy.
///
/// `textDirection` stays null so the field auto-detects direction from the
/// typed text (RTL rule 7).
class ReevTextField extends StatelessWidget {
  const ReevTextField({
    super.key,
    this.controller,
    this.hint,
    this.obscureText = false,
    this.mobileInputSafe = true,
    this.onChanged,
    this.onSubmitted,
    this.maxLines = 1,
  });

  final TextEditingController? controller;
  final String? hint;
  final bool obscureText;

  /// When true the input font is fixed at 16 so the OS never auto-zooms
  /// (web: mobile-input-safe). Set false for non-primary fields.
  final bool mobileInputSafe;
  final ValueChanged<String>? onChanged;
  final ValueChanged<String>? onSubmitted;
  final int? maxLines;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    final shape = context.shape;
    OutlineInputBorder border(Color c, [double w = 1]) => OutlineInputBorder(
      borderRadius: shape.lgRadius,
      borderSide: BorderSide(color: c, width: w),
    );
    return TextField(
      controller: controller,
      obscureText: obscureText,
      onChanged: onChanged,
      onSubmitted: onSubmitted,
      maxLines: maxLines,
      style: (mobileInputSafe ? typography.mobileInputSafe : typography.base)
          .copyWith(color: colors.foreground),
      decoration: InputDecoration(
        hintText: hint,
        hintStyle: typography.base.copyWith(color: colors.foregroundSubtle),
        filled: true,
        fillColor: colors.input,
        isDense: true,
        // 48dp minimum field height (Android a11y tap target).
        constraints: const BoxConstraints(minHeight: 48),
        contentPadding: const EdgeInsetsDirectional.symmetric(
          horizontal: ReevSpacing.s3,
          vertical: ReevSpacing.s3,
        ),
        enabledBorder: border(colors.inputBorder),
        focusedBorder: border(colors.inputBorderFocused, 2),
        errorBorder: border(colors.destructive),
        focusedErrorBorder: border(colors.destructive, 2),
      ),
    );
  }
}
