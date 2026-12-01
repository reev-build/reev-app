import 'package:flutter_test/flutter_test.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';

void main() {
  FlowComposerController make(String text, List<ReevComposerChip> chips) {
    final c = FlowComposerController(text: text);
    for (final ch in chips) {
      c.insertChip(ch, start: c.text.length, end: c.text.length);
    }
    return c;
  }

  test('file chip serializes to [name](./relative) with the path, not just the label', () {
    final c = make('look at ', [const ReevComposerChip(kind: ReevChipKind.file, label: 'main.dart', id: 'lib/main.dart')]);
    c.text += 'please';
    expect(serializeComposerMarkdown(c), 'look at [main.dart](./lib/main.dart) please');
    expect(c.plainText.contains('lib/'), isFalse); // draft text keeps the short form
  });

  test('absolute paths stay, directories end with a slash, brackets are escaped', () {
    final c = make('', [
      const ReevComposerChip(kind: ReevChipKind.file, label: 'a[1].md', id: '/abs/a[1].md'),
      const ReevComposerChip(kind: ReevChipKind.file, label: 'src', id: 'src/'),
    ]);
    expect(serializeComposerMarkdown(c), r'[a\[1\].md](/abs/a[1].md) [src](./src/) ');
  });

  test('skill with path, skill without path, command', () {
    final c = make('', [
      const ReevComposerChip(kind: ReevChipKind.skill, label: 'pdf', id: '/skills/pdf/SKILL.md'),
      const ReevComposerChip(kind: ReevChipKind.skill, label: 'bare', id: 'bare'),
      const ReevComposerChip(kind: ReevChipKind.command, label: 'compact', id: 'compact'),
    ]);
    expect(serializeComposerMarkdown(c), r'[$pdf](/skills/pdf/SKILL.md) $bare /compact ');
  });

  test('plain text without chips is unchanged (Arabic included)', () {
    final c = FlowComposerController(text: 'مرحبا @x هنا');
    expect(serializeComposerMarkdown(c), 'مرحبا @x هنا');
  });
}
