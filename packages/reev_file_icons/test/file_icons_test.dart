import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_file_icons/reev_file_icons.dart';

void main() {
  group('resolveFileIconName (port of resolveIconName)', () {
    final cases = {
      'main.py': 'python',
      '/ws/lib/app.dart': 'dart',
      'a.ts': 'typescript',
      'a.tsx': 'react_ts',
      'a.jsx': 'react',
      'a.js': 'javascript',
      'a.mjs': 'javascript',
      'data.json': 'json',
      'README.md': 'readme',
      'notes.md': 'markdown',
      'Dockerfile': 'docker',
      '.gitignore': 'git',
      'package-lock.json': 'lock',
      'tsconfig.json': 'tsconfig',
      'tsconfig.base.json': 'tsconfig',
      'vitest.config.ts': 'vitest',
      '.env.local': 'settings',
      'Cargo.lock': 'lock',
      'Cargo.toml': 'rust',
      'main.rs': 'rust',
      'run.sh': 'console',
      'a.docx': 'word',
      'a.xlsx': 'table',
      'a.pptx': 'powerpoint',
      'a.pdf': 'pdf',
      'a.png': 'image',
      'a.mp3': 'audio',
      'a.mov': 'video',
      'a.sql': 'database',
      'x.yml': 'yaml',
      'a.tsx.snap': 'snapcraft',
      'LICENSE': 'document',
      r'C:\proj\Main.PY': 'python',
      'weird.xyz': 'xyz',
    };
    cases.forEach((path, name) {
      test(path, () => expect(resolveFileIconName(path), name));
    });
  });

  test('assets: fallback to document when no SVG, folder for dirs', () {
    expect(resolveFileIconAsset('weird.xyz'), 'document');
    expect(resolveFileIconAsset('main.py'), 'python');
    expect(resolveFileIconAsset('src', isDirectory: true), 'folder');
    expect(resolveFileIconAsset('LICENSE'), 'document');
  });

  test('every alias target resolves to a bundled SVG or intentionally falls back', () {
    const targets = ['python', 'typescript', 'react_ts', 'react', 'javascript', 'json',
      'markdown', 'readme', 'docker', 'git', 'lock', 'tsconfig', 'vitest', 'settings', 'rust',
      'console', 'word', 'table', 'powerpoint', 'pdf', 'image', 'audio', 'video', 'database',
      'yaml', 'folder', 'document', 'dart'];
    final missing = targets.where((t) => !kBundledFileIcons.contains(t)).toList();
    expect(missing, isEmpty);
  });

  testWidgets('sheet', (t) async {
    const files = [
      'main.py', 'app.dart', 'a.ts', 'a.tsx', 'a.js', 'a.jsx', 'data.json', 'README.md',
      'notes.md', 'Dockerfile', '.gitignore', 'package-lock.json', 'tsconfig.json',
      'vitest.config.ts', 'main.rs', 'Cargo.toml', 'index.html', 'style.css', 'a.png',
      'a.mp3', 'a.mp4', 'a.pdf', 'a.docx', 'a.xlsx', 'a.pptx', 'a.sql', 'run.sh', 'a.yaml',
      'Makefile', '.env.local', 'a.go', 'A.java', 'a.php', 'a.svg', 'a.toml', 'LICENSE',
      'weird.xyz',
    ];
    await t.binding.setSurfaceSize(const Size(430, 560));
    addTearDown(() => t.binding.setSurfaceSize(null));
    await t.pumpWidget(MaterialApp(
        debugShowCheckedModeBanner: false,
        theme: ReevTheme.zaiDark(),
        home: Scaffold(
            body: Padding(
                padding: const EdgeInsets.all(12),
                child: Wrap(spacing: 10, runSpacing: 10, children: [
                  for (final f in files)
                    SizedBox(
                        width: 126,
                        child: Row(children: [
                          ReevFileIcon(path: f),
                          const SizedBox(width: 6),
                          Expanded(
                              child: Text(f,
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                  style: const TextStyle(fontSize: 11))),
                        ])),
                  const SizedBox(
                      width: 126,
                      child: Row(children: [
                        ReevFileIcon(path: 'src', isDirectory: true),
                        SizedBox(width: 6),
                        Text('src/', style: TextStyle(fontSize: 11)),
                      ])),
                ])))));
    await t.pumpAndSettle();
    await expectLater(find.byType(Scaffold), matchesGoldenFile('goldens/file_icon_sheet.png'));
  });
}
