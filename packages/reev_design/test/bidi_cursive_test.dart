import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';

void main() {
  group('hasCursiveLetters', () {
    test('Arabic letters are cursive', () {
      expect(hasCursiveLetters('المهام'), isTrue);
      expect(hasCursiveLetters('قسم PROJECTS فرعي'), isTrue);
    });
    test('Latin, digits and punctuation are not', () {
      expect(hasCursiveLetters('PROJECTS'), isFalse);
      expect(hasCursiveLetters('Chats 42'), isFalse);
      expect(hasCursiveLetters(''), isFalse);
    });
    test('Arabic-Indic digits alone do not count (they do not join)', () {
      // Pure digits/punctuation: letterSpacing harms nothing.
      expect(hasCursiveLetters('١٢٣'), isFalse);
    });
  });
}
