import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_bidi.dart';
import '../tokens/reev_spacing.dart';
import '../tokens/reev_legible.dart';

/// P0 text field (design-system-foundations 5.1). Focused border uses
/// inputBorderFocused; the visible focus state is required because the web
/// suppresses focus rings globally, which Flutter must not copy.
///
/// Direction follows the typed text (RTL rule 7): the first strong
/// character of the content picks LTR or RTL, so an English sentence typed
/// into an Arabic UI still renders left-to-right. An empty field (or text
/// with no strong character) keeps the ambient direction, which keeps the
/// localized hint aligned.
class ReevTextField extends StatefulWidget {
  const ReevTextField({
    super.key,
    this.controller,
    this.focusNode,
    this.autofocus = false,
    this.hint,
    this.obscureText = false,
    this.mobileInputSafe = true,
    this.onChanged,
    this.onSubmitted,
    this.maxLines = 1,
    this.cursorOpacityAnimates,
  });

  final TextEditingController? controller;
  final FocusNode? focusNode;
  final bool autofocus;
  final String? hint;
  final bool obscureText;

  /// When true the input font is fixed at 16 so the OS never auto-zooms
  /// (web: mobile-input-safe). Set false for non-primary fields.
  final bool mobileInputSafe;
  final ValueChanged<String>? onChanged;
  final ValueChanged<String>? onSubmitted;
  final int? maxLines;

  /// Golden tests pass false so the caret does not blink mid-capture.
  /// null keeps the TextField default (blink on).
  final bool? cursorOpacityAnimates;

  @override
  State<ReevTextField> createState() => _ReevTextFieldState();
}

class _ReevTextFieldState extends State<ReevTextField> {
  TextEditingController? _owned;
  TextEditingController get _ctl =>
      widget.controller ?? (_owned ??= TextEditingController());

  /// null = ambient direction (empty field, or no strong character yet).
  TextDirection? _dir;

  static TextDirection? _dirFor(String text) =>
      text.isEmpty ? null : firstStrongDirection(text);

  @override
  void initState() {
    super.initState();
    _dir = _dirFor(_ctl.text);
    _ctl.addListener(_sync);
  }

  @override
  void didUpdateWidget(ReevTextField old) {
    super.didUpdateWidget(old);
    if (old.controller != widget.controller) {
      (old.controller ?? _owned)?.removeListener(_sync);
      _dir = _dirFor(_ctl.text);
      _ctl.addListener(_sync);
    }
  }

  @override
  void dispose() {
    _ctl.removeListener(_sync);
    _owned?.dispose();
    super.dispose();
  }

  void _sync() {
    final d = _dirFor(_ctl.text);
    if (d != _dir) setState(() => _dir = d);
  }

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
      controller: _ctl,
      focusNode: widget.focusNode,
      autofocus: widget.autofocus,
      obscureText: widget.obscureText,
      onChanged: widget.onChanged,
      onSubmitted: widget.onSubmitted,
      maxLines: widget.maxLines,
      textDirection: _dir,
      cursorOpacityAnimates: widget.cursorOpacityAnimates,
      style:
          (widget.mobileInputSafe
                  ? typography.mobileInputSafe
                  : typography.base)
              .copyWith(color: colors.foreground),
      decoration: InputDecoration(
        hintText: widget.hint,
        hintStyle: typography.base.copyWith(
          color: reevLegibleText(
            colors.foregroundSubtle,
            colors.input,
            colors.foreground,
          ),
        ),
        filled: true,
        fillColor: colors.input,
        isDense: true,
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
