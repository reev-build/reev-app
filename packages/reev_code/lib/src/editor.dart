import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'editing.dart';
import 'models.dart';
import 'symbol_bar.dart';
import 'viewer.dart';

/// Controller that paints highlight spans into the text field. Spans come
/// from [spansFor] (sync, per line); the host feeds it from the cached hub
/// responses, or from [KeywordHighlighter] offline.
class HighlightingCodeController extends CodeEditorController {
  HighlightingCodeController({super.text, this.spansFor});
  List<CodeSpan> Function(String line)? spansFor;

  @override
  TextSpan buildTextSpan({
    required BuildContext context,
    TextStyle? style,
    required bool withComposing,
  }) {
    final f = spansFor;
    if (f == null || value.composing.isValid && withComposing) {
      return super.buildTextSpan(
        context: context,
        style: style,
        withComposing: withComposing,
      );
    }
    final lines = text.split('\n');
    final kids = <InlineSpan>[];
    for (var i = 0; i < lines.length; i++) {
      kids.add(buildCodeSpan(context, lines[i], f(lines[i])));
      if (i < lines.length - 1) kids.add(const TextSpan(text: '\n'));
    }
    return TextSpan(style: style, children: kids);
  }
}

/// Phone editor wrapper. Plain Flutter text input with the guard rails a code
/// editor needs: no autocorrect/suggestions/smart punctuation, auto-indent,
/// auto-close, symbol bar above the keyboard, line-number gutter, LTR code.
///
/// Good to roughly a few thousand lines. Past that the host should swap in a
/// virtualizing editor (re_editor was evaluated, see docs/EDITOR_EVALUATION.md)
/// behind the same [CodeEditorController] surface.
class ReevCodeEditor extends StatelessWidget {
  const ReevCodeEditor({
    super.key,
    required this.controller,
    this.focusNode,
    this.showSymbolBar = true,
    this.readOnly = false,
    this.onChanged,
  });
  final CodeEditorController controller;
  final FocusNode? focusNode;
  final bool showSymbolBar;
  final bool readOnly;
  final ValueChanged<String>? onChanged;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    return Directionality(
      textDirection: TextDirection.ltr,
      child: Column(
        children: [
          Expanded(
            child: SingleChildScrollView(
              padding: const EdgeInsetsDirectional.only(
                top: ReevSpacing.s1,
                bottom: ReevSpacing.s4,
              ),
              child: ListenableBuilder(
                listenable: controller,
                builder: (context, _) {
                  final n = '\n'.allMatches(controller.text).length + 1;
                  return Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Container(
                        width: 12.0 + n.toString().length.clamp(2, 7) * 8.0 + 8,
                        padding: const EdgeInsetsDirectional.only(
                          end: ReevSpacing.s2,
                        ),
                        alignment: AlignmentDirectional.topEnd,
                        child: Text(
                          [for (var i = 1; i <= n; i++) '$i'].join('\n'),
                          textAlign: TextAlign.end,
                          style: type.monoBase.copyWith(
                            color: colors.foregroundSubtlest,
                          ),
                        ),
                      ),
                      Expanded(
                        child: TextField(
                          controller: controller,
                          focusNode: focusNode,
                          readOnly: readOnly,
                          maxLines: null,
                          keyboardType: TextInputType.multiline,
                          autocorrect: false,
                          enableSuggestions: false,
                          smartDashesType: SmartDashesType.disabled,
                          smartQuotesType: SmartQuotesType.disabled,
                          textCapitalization: TextCapitalization.none,
                          inputFormatters: [
                            CodeEditingFormatter(indent: controller.indent),
                          ],
                          style: type.monoBase.copyWith(
                            color: colors.foreground,
                          ),
                          cursorColor: colors.brand,
                          decoration: const InputDecoration(
                            isDense: true,
                            border: InputBorder.none,
                            contentPadding: EdgeInsets.zero,
                          ),
                          onChanged: (v) {
                            controller.record();
                            onChanged?.call(v);
                          },
                        ),
                      ),
                    ],
                  );
                },
              ),
            ),
          ),
          if (showSymbolBar && !readOnly) CodeSymbolBar(controller: controller),
        ],
      ),
    );
  }
}
