import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_screens/reev_screens.dart';

Future<ScreensL10n> load(String loc) => ScreensL10n.delegate.load(Locale(loc));

void main() {
  test('en + ar only', () {
    expect(ScreensL10n.supportedLocales.map((l) => l.languageCode).toSet(), {'en', 'ar'});
  });
  test('Arabic file-count plural has six distinct-enough forms', () async {
    final l = await load('ar');
    expect(l.rewindFilesWillChange(0), 'لن يُستعاد أي ملف');
    expect(l.rewindFilesWillChange(1), 'سيُستعاد ملف واحد');
    expect(l.rewindFilesWillChange(2), 'سيُستعاد ملفان');
    expect(l.rewindFilesWillChange(3), 'ستُستعاد 3 ملفات');
    expect(l.rewindFilesWillChange(11), 'سيُستعاد 11 ملفًا');
    expect(l.rewindFilesWillChange(100), 'سيُستعاد 100 ملف');
    final e = await load('en');
    expect(e.rewindFilesWillChange(1), '1 file will be restored');
    expect(e.rewindFilesWillChange(2), '2 files will be restored');
  });
  test('String placeholders are bidi-isolated in Arabic, plain in English', () async {
    final ar = await load('ar');
    final en = await load('en');
    expect(ar.automationsEditTooltip('Nightly build'), contains('\u2068Nightly build\u2069'));
    expect(en.automationsEditTooltip('Nightly build'), 'Edit Nightly build');
    // One isolate around the whole run, sign inside: the sign belongs to the
    // number it signs, so a commit that pushes it back outside the isolate
    // (drawing the plus to the paragraph direction) fails on this line.
    expect(ar.rewindLines(12, 3), '\u2068+12 -3\u2069');
  });
  test('Western digits in Arabic turn label', () async {
    final ar = await load('ar');
    expect(ar.rewindTurn(7), 'الدورة 7');
  });
  test('terminalExited / tableSaved isolate placeholders in Arabic, apostrophes survive in English', () async {
    final ar = await load('ar');
    final en = await load('en');
    expect(ar.terminalExitedWithCode('1'), 'انتهت العملية (الرمز \u20681\u2069)');
    expect(en.terminalExitedWithCode('1'), 'Process exited (code 1)');
    expect(ar.tableSaved('a.csv'), 'تم حفظ \u2068a.csv\u2069');
    expect(en.tableSaved('a.csv'), 'Saved a.csv');
    expect(en.connectRelayUnsupported, contains("aren't"));
    expect(en.connectRelayUnsupported, contains("server's"));
  });
}
