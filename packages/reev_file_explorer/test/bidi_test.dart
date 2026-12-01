import 'package:flutter_test/flutter_test.dart';
import 'package:reev_file_explorer/reev_file_explorer.dart';

void main() {
  test('isolateFileName isolates extension only for Arabic names', () {
    expect(isolateFileName('README.md'), 'README.md');
    expect(isolateFileName('ملاحظات.md'), 'ملاحظات\u200E.md\u200E');
    expect(isolateFileName('.gitignore'), '.gitignore');
  });
  test('isolatePathSegments isolates each Arabic segment', () {
    expect(isolatePathSegments('/home/u/مستندات/a.md'), '/home/u/\u2068مستندات\u2069/a.md');
  });
  test('hasRtlChars', () {
    expect(hasRtlChars('abc'), isFalse);
    expect(hasRtlChars('abc م'), isTrue);
  });
}
