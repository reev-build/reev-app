import 'package:flutter_test/flutter_test.dart';
import 'package:reev_code/reev_code.dart';

void main() {
  test('the select offers exactly six themes', () {
    expect(codePalettes.length, 6);
    expect(
      codePalettes.keys,
      containsAll([
        'GitHub Light',
        'GitHub Dark',
        'Solarized Light',
        'Solarized Dark',
        'One Dark Pro',
        'Dracula',
      ]),
    );
  });

  test('every stored name maps to the reference\'s own shiki id', () {
    expect(codePaletteFor('GitHub Light')!.id, 'github-light');
    expect(codePaletteFor('GitHub Dark')!.id, 'github-dark');
    expect(codePaletteFor('Solarized Light')!.id, 'solarized-light');
    expect(codePaletteFor('Solarized Dark')!.id, 'solarized-dark');
    expect(codePaletteFor('One Dark Pro')!.id, 'one-dark-pro');
    expect(codePaletteFor('Dracula')!.id, 'dracula');
  });

  test('Dracula is our label on purpose: upstream calls it Dracula Theme', () {
    final dracula = codePaletteFor('Dracula')!;
    expect(dracula.label, 'Dracula');
    expect(dracula.id, 'dracula');
  });

  test('a name we do not ship repaints nothing', () {
    expect(codePaletteFor(null), isNull);
    expect(codePaletteFor('Dracula Theme'), isNull);
    expect(codePaletteFor(''), isNull);
  });

  test('the mode picks the half it is told to, never the other one', () {
    expect(
      codePaletteForMode(
        light: 'Solarized Light',
        dark: 'Dracula',
        isDark: false,
      ).id,
      'solarized-light',
    );
    expect(
      codePaletteForMode(
        light: 'Solarized Light',
        dark: 'Dracula',
        isDark: true,
      ).id,
      'dracula',
    );
  });

  test('an unset or unknown half falls back to that half\'s default', () {
    expect(
      codePaletteForMode(light: null, dark: null, isDark: false).id,
      'github-light',
    );
    expect(
      codePaletteForMode(light: null, dark: null, isDark: true).id,
      'github-dark',
    );
    expect(
      codePaletteForMode(light: 'Nope', dark: 'Nope', isDark: true).id,
      'github-dark',
    );
  });

  test('the themes are on the side of the app they belong to', () {
    expect(codePaletteFor('GitHub Light')!.dark, isFalse);
    expect(codePaletteFor('Solarized Light')!.dark, isFalse);
    for (final name in ['GitHub Dark', 'Solarized Dark', 'One Dark Pro', 'Dracula']) {
      expect(codePaletteFor(name)!.dark, isTrue, reason: name);
    }
  });

  test('a kind the theme does not style is marked, not hidden', () {
    // GitHub Light and Dark style neither entity.name.type nor
    // entity.name.function, so both cells are editor.foreground.
    expect(codePaletteFor('GitHub Light')!.typeFromFallback, isTrue);
    expect(codePaletteFor('GitHub Light')!.functionFromFallback, isTrue);
    expect(codePaletteFor('GitHub Dark')!.typeFromFallback, isTrue);
    expect(codePaletteFor('Dracula')!.variableFromFallback, isTrue);
    // Solarized and One Dark Pro style every kind we read.
    expect(codePaletteFor('Solarized Dark')!.typeFromFallback, isFalse);
    expect(codePaletteFor('One Dark Pro')!.functionFromFallback, isFalse);
    expect(codePaletteFor('One Dark Pro')!.variableFromFallback, isFalse);
  });

  test('every token kind takes its own colour from the palette', () {
    final p = codePaletteFor('One Dark Pro')!;
    expect(codePaletteColor(p, CodeTokenKind.plain), p.foreground);
    expect(codePaletteColor(p, CodeTokenKind.punctuation), p.foreground);
    expect(codePaletteColor(p, CodeTokenKind.operator), p.foreground);
    expect(codePaletteColor(p, CodeTokenKind.keyword), p.keyword);
    expect(codePaletteColor(p, CodeTokenKind.string), p.string);
    expect(codePaletteColor(p, CodeTokenKind.comment), p.comment);
    expect(codePaletteColor(p, CodeTokenKind.number), p.number);
    expect(codePaletteColor(p, CodeTokenKind.type), p.type);
    expect(codePaletteColor(p, CodeTokenKind.function), p.function);
    expect(codePaletteColor(p, CodeTokenKind.variable), p.variable);
  });
}
