import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'editing.dart';
import 'strings.dart';

/// Key row that sits above the keyboard. Keys are 44x44 hit areas, the row
/// scrolls horizontally, and the order of the keys is fixed (code order, not
/// mirrored in RTL: the arrows are physical left/right).
class CodeSymbolBar extends StatelessWidget {
  const CodeSymbolBar({super.key, required this.controller});
  final CodeEditorController controller;

  static const _keys = <(CodeSymbol, String, IconData?)>[
    (CodeSymbol.tab, '', Icons.keyboard_tab),
    (CodeSymbol.esc, 'esc', null),
    (CodeSymbol.left, '', Icons.keyboard_arrow_left),
    (CodeSymbol.down, '', Icons.keyboard_arrow_down),
    (CodeSymbol.up, '', Icons.keyboard_arrow_up),
    (CodeSymbol.right, '', Icons.keyboard_arrow_right),
    (CodeSymbol.paren, '( )', null),
    (CodeSymbol.bracket, '[ ]', null),
    (CodeSymbol.brace, '{ }', null),
    (CodeSymbol.quote, "' '", null),
    (CodeSymbol.dquote, '" "', null),
    (CodeSymbol.slash, '/', null),
    (CodeSymbol.undo, '', Icons.undo),
    (CodeSymbol.redo, '', Icons.redo),
  ];

  String _label(CodeStrings s, CodeSymbol k) => switch (k) {
    CodeSymbol.tab => s.t('tab'),
    CodeSymbol.esc => s.t('esc'),
    CodeSymbol.left => s.t('left'),
    CodeSymbol.right => s.t('right'),
    CodeSymbol.up => s.t('up'),
    CodeSymbol.down => s.t('down'),
    CodeSymbol.undo => s.t('undo'),
    CodeSymbol.redo => s.t('redo'),
    CodeSymbol.paren => '()',
    CodeSymbol.bracket => '[]',
    CodeSymbol.brace => '{}',
    CodeSymbol.quote => "''",
    CodeSymbol.dquote => '""',
    CodeSymbol.slash => '/',
  };

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    final s = CodeStrings.of(context);
    return Directionality(
      textDirection: TextDirection.ltr,
      child: Semantics(
        container: true,
        label: s.t('symbols'),
        child: Container(
          height: 48,
          decoration: BoxDecoration(
            color: colors.surface,
            border: Border(top: BorderSide(color: colors.border)),
          ),
          child: ListenableBuilder(
            listenable: controller,
            builder: (context, _) => ListView(
              scrollDirection: Axis.horizontal,
              padding: const EdgeInsets.symmetric(horizontal: ReevSpacing.s1),
              children: [
                for (final (k, text, icon) in _keys)
                  Builder(
                    builder: (context) {
                      final enabled = k == CodeSymbol.undo
                          ? controller.canUndo
                          : k == CodeSymbol.redo
                          ? controller.canRedo
                          : true;
                      final fg = enabled
                          ? colors.foreground
                          : colors.foregroundSubtlest;
                      return Semantics(
                        button: true,
                        enabled: enabled,
                        label: _label(s, k),
                        excludeSemantics: true,
                        child: ReevFocusRing(
                          child: InkWell(
                            borderRadius: context.shape.fullRadius,
                            onTap: enabled ? () => controller.apply(k) : null,
                            child: ConstrainedBox(
                              constraints: const BoxConstraints(
                                minWidth: 44,
                                minHeight: 44,
                              ),
                              child: Center(
                                child: Padding(
                                  padding: const EdgeInsets.symmetric(
                                    horizontal: 8,
                                  ),
                                  child: icon != null
                                      ? Icon(icon, size: 20, color: fg)
                                      : Text(
                                          text,
                                          style: t.monoBase.copyWith(color: fg),
                                        ),
                                ),
                              ),
                            ),
                          ),
                        ),
                      );
                    },
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
