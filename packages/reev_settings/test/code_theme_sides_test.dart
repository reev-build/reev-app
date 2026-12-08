import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

void main() {
  test('each select offers only its own side', () {
    expect(codeLightThemeOptions, ['GitHub Light', 'Solarized Light']);
    expect(codeDarkThemeOptions, [
      'GitHub Dark',
      'Solarized Dark',
      'One Dark Pro',
      'Dracula',
    ]);
    for (final v in codeDarkThemeOptions) {
      expect(codeLightThemeOptions, isNot(contains(v)));
    }
  });

  test('a value from the other side is coerced, never handed to the select', () {
    expect(coerceLightCodeTheme('Dracula'), 'GitHub Light');
    expect(coerceLightCodeTheme('One Dark Pro'), 'GitHub Light');
    expect(coerceDarkCodeTheme('Solarized Light'), 'GitHub Dark');
    expect(coerceDarkCodeTheme('nonsense'), 'GitHub Dark');
  });

  test('a value on its own side is left alone', () {
    expect(coerceLightCodeTheme('Solarized Light'), 'Solarized Light');
    expect(coerceDarkCodeTheme('Dracula'), 'Dracula');
  });

  test('the combined list still has all six', () {
    expect(codeThemeOptions.length, 6);
    expect(codeThemeOptions, containsAll(codeLightThemeOptions));
    expect(codeThemeOptions, containsAll(codeDarkThemeOptions));
  });
}
