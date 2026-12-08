import 'package:material_ui/material_ui.dart';

/// The glyph the code block header shows before the language name.
///
/// The reference puts a file-type icon before the label and derives it from a
/// filename it also displays: language -> canonical filename
/// (packages/ui/src/components/ai-elements/code-block.tsx:74-111, e.g.
/// `dart` would be `main.dart`) and then filename -> icon by extension
/// (packages/ui/src/lib/fileDisplay.tsx:126/130, default document icon at :67).
///
/// We draw no filename, so the second step would be machinery for something we
/// never show. This is the honest one-step equivalent: language -> icon, with
/// the reference's `code.<lang>` fallback expressed as a default. The gap is
/// deliberate and recorded in the commit that added this: the reference has
/// per-extension icons because it shows a filename, we have per-language icons
/// because we show only a language.
///
/// Material icons are this app's own iconography - there is no file-icon set in
/// reev_design, and every icon in the tree is a Material one chosen at the call
/// site - so this map is consistent with the app rather than a foreign set
/// pasted into it.
IconData reevCodeLangIcon(String lang) {
  final l = lang.trim().toLowerCase();
  switch (l) {
    case 'dart':
      return Icons.flutter_dash;
    case 'js':
    case 'javascript':
    case 'jsx':
    case 'mjs':
    case 'cjs':
    case 'ts':
    case 'tsx':
    case 'typescript':
      return Icons.javascript;
    case 'html':
      return Icons.html;
    case 'css':
      return Icons.css;
    case 'sh':
    case 'bash':
    case 'zsh':
    case 'shell':
    case 'console':
      return Icons.terminal;
    case 'json':
    case 'yaml':
    case 'yml':
    case 'toml':
    case 'sql':
      return Icons.data_object;
    case 'md':
    case 'markdown':
      return Icons.description_outlined;
    default:
      return Icons.code;
  }
}
