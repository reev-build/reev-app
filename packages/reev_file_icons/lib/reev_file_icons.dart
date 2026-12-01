/// Port of the original `lib/fileDisplayHelpers.ts` + `lib/fileDisplay.tsx`:
/// file name / extension -> Material Icon Theme SVG name, with the same alias
/// tables, stem fallback and `document` fallback. Icons are the original SVGs.
library;

import 'package:flutter/widgets.dart';
import 'package:flutter_svg/flutter_svg.dart';
import 'bundled_icons.dart';

export 'bundled_icons.dart' show kBundledFileIcons;

const String kDefaultFileIconName = 'document';
const String kPackageName = 'reev_file_icons';

const Map<String, String> _fileNameAliases = {
  '.editorconfig': 'editorconfig',
  '.env': 'settings',
  '.gitattributes': 'git',
  '.gitignore': 'git',
  '.npmrc': 'npm',
  '.nvmrc': 'nodejs_alt',
  '.prettierrc': 'prettier',
  '.yarnrc': 'yarn',
  'babel.config': 'babel',
  'bun': 'lock',
  'bun.lock': 'lock',
  'cargo': 'rust',
  'cargo.lock': 'lock',
  'dockerfile': 'docker',
  'eslint': 'eslint',
  'eslint.config': 'eslint',
  'gemfile': 'gemfile',
  'jest': 'jest',
  'jest.config': 'jest',
  'makefile': 'makefile',
  'package-lock': 'lock',
  'pnpm-lock': 'lock',
  'readme': 'readme',
  'tsconfig': 'tsconfig',
  'vitest': 'vitest',
  'vitest.config': 'vitest',
  'yarn': 'yarn',
};

const Map<String, String> _extensionAliases = {
  'backup': 'document',
  'bash': 'console',
  'cjs': 'javascript',
  'cts': 'typescript',
  'css': 'css',
  'doc': 'word',
  'docx': 'word',
  'go': 'go',
  'html': 'html',
  'java': 'java',
  'jpeg': 'image',
  'jpg': 'image',
  'js': 'javascript',
  'jsx': 'react',
  'json': 'json',
  'jsonl': 'json',
  'mjs': 'javascript',
  'md': 'markdown',
  'm4a': 'audio',
  'm4v': 'video',
  'flac': 'audio',
  'mov': 'video',
  'mp3': 'audio',
  'mp4': 'video',
  'ogg': 'audio',
  'opus': 'audio',
  'mts': 'typescript',
  'pdf': 'pdf',
  'php': 'php',
  'png': 'image',
  'pptx': 'powerpoint',
  'py': 'python',
  'responses': 'json',
  'rs': 'rust',
  'sb': 'storybook',
  'sql': 'database',
  'sh': 'console',
  'snap': 'snapcraft',
  'svg': 'svg',
  'toml': 'toml',
  'ts': 'typescript',
  'tsx': 'react_ts',
  'txt': 'document',
  'wav': 'audio',
  'weba': 'audio',
  'webm': 'video',
  'xlsx': 'table',
  'yaml': 'yaml',
  'yml': 'yaml',
  'zsh': 'console',
};

String _normalizePath(String p) => p.replaceAll('\\', '/');

/// `resolveIconName`: the icon NAME the original asks for (it may have no SVG).
String resolveFileIconName(String filePath) {
  final n = _normalizePath(filePath);
  final slash = n.lastIndexOf('/');
  final leaf = slash == -1 ? n : n.substring(slash + 1);
  final lower = leaf.toLowerCase();
  final lastDot = leaf.lastIndexOf('.');
  final noExt = lastDot == -1 ? lower : lower.substring(0, lastDot);

  final candidates = <String>{lower, noExt};
  var stem = noExt;
  while (stem.contains('.')) {
    stem = stem.substring(0, stem.lastIndexOf('.'));
    if (stem.isNotEmpty) candidates.add(stem);
  }
  for (final c in candidates) {
    final a = _fileNameAliases[c];
    if (a != null) return a;
  }
  if (lastDot == -1) return kDefaultFileIconName;
  final ext = leaf.substring(lastDot + 1).toLowerCase();
  return _extensionAliases[ext] ?? ext;
}

/// Name that actually renders: directories use `folder`; a name with no SVG
/// falls back to `document` exactly like the original's onError chain.
String resolveFileIconAsset(String filePath, {bool isDirectory = false}) {
  final name = isDirectory ? 'folder' : resolveFileIconName(filePath);
  return kBundledFileIcons.contains(name) ? name : kDefaultFileIconName;
}

String fileIconAssetPath(String iconName) => 'assets/material-icons/$iconName.svg';

/// The original FileDisplayIcon: a 16px original SVG chosen by file type.
/// Use it everywhere a file or folder is listed (explorer, Read/Edit rows,
/// diff header, git UI, composer attachments, mention panel, code blocks).
class ReevFileIcon extends StatelessWidget {
  final String path;
  final bool isDirectory;
  final double size;
  const ReevFileIcon(
      {super.key, required this.path, this.isDirectory = false, this.size = 16});

  @override
  Widget build(BuildContext context) {
    final name = resolveFileIconAsset(path, isDirectory: isDirectory);
    return ExcludeSemantics(
      child: SvgPicture.asset(fileIconAssetPath(name),
          package: kPackageName, width: size, height: size),
    );
  }
}
