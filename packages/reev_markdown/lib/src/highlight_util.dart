import 'package:material_ui/material_ui.dart';
import 'package:highlight/highlight.dart' as hl;
import 'package:highlight/languages/all.dart' show allLanguages;

import 'theme.dart';

const _alias = {
  'ts': 'typescript',
  'tsx': 'typescript',
  'js': 'javascript',
  'jsx': 'javascript',
  'sh': 'bash',
  'shell': 'bash',
  'zsh': 'bash',
  'py': 'python',
  'rs': 'rust',
  'yml': 'yaml',
  'md': 'markdown',
  'html': 'xml',
  'svg': 'xml',
  'kt': 'kotlin',
  'golang': 'go',
  'c++': 'cpp',
  'cs': 'csharp',
  'rb': 'ruby',
  'jsonc': 'json',
  'toml': 'ini',
  'dockerfile': 'dockerfile',
  'patch': 'diff',
};

String? normalizeLang(String lang) {
  final l = lang.toLowerCase();
  if (l.isEmpty || l == 'text' || l == 'plain' || l == 'txt') return null;
  final n = _alias[l] ?? l;
  return allLanguages.containsKey(n) ? n : null;
}

/// Tokenise to spans. Returns null when the language is unknown (plain text).
TextSpan? highlightToSpan(String code, String lang, MdTheme theme) {
  final n = normalizeLang(lang);
  if (n == null) return null;
  try {
    final result = hl.highlight.parse(code, language: n);
    final nodes = result.nodes ?? const <hl.Node>[];
    return TextSpan(style: theme.mono, children: _convert(nodes, theme));
  } catch (_) {
    return null;
  }
}

Color? _colorFor(String? cls, MdTheme theme) {
  if (cls == null) return null;
  for (final part in cls.split(' ')) {
    final key = part.replaceFirst('hljs-', '');
    final c =
        theme.syntax[key] ??
        theme.syntax[const {
          'function': 'title',
          'class': 'title',
          'params': 'variable',
          'regexp': 'string',
          'subst': 'variable',
          'tag': 'keyword',
          'name': 'keyword',
          'selector-tag': 'keyword',
          'attribute': 'attr',
          'bullet': 'symbol',
          'addition': 'string',
          'deletion': 'keyword',
          'section': 'title',
          'doctag': 'keyword',
        }[key]];
    if (c != null) return c;
  }
  return null;
}

List<InlineSpan> _convert(List<hl.Node> nodes, MdTheme theme) {
  final out = <InlineSpan>[];
  for (final n in nodes) {
    if (n.value != null) {
      out.add(
        TextSpan(
          text: n.value,
          style: TextStyle(color: _colorFor(n.className, theme)),
        ),
      );
    } else if (n.children != null) {
      out.add(
        TextSpan(
          children: _convert(n.children!, theme),
          style: TextStyle(color: _colorFor(n.className, theme)),
        ),
      );
    }
  }
  return out;
}
