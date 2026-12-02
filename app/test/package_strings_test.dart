import 'package:flutter/widgets.dart' show Locale;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/l10n/package_strings.dart';
import 'package:reev_l10n/reev_l10n.dart';

void main() {
  test('explorer strings come from the catalog in both locales', () {
    final en = explorerStringsOf(lookupReevL10n(const Locale('en')));
    final ar = explorerStringsOf(lookupReevL10n(const Locale('ar')));
    expect(en.dirTitle, 'Choose directory');
    expect(ar.dirTitle, 'اختيار مجلد');
    expect(en.viewerTruncated, 'Truncated');
    expect(ar.viewerTruncatedDetail('2 MB'), contains('2 MB'));
    expect(en.viewerTruncatedDetail('2 MB'), 'Showing the first 2 MB');
  });
  test('markdown labels: catalog where the reference has an id, package default otherwise', () {
    final en = mdLabelsOf(const Locale('en'));
    final ar = mdLabelsOf(const Locale('ar'));
    expect(en.wrap, 'Wrap lines');
    expect(en.copy, 'Copy code');
    expect(en.tableDownload, 'Download CSV');
    expect(ar.tableCopy, 'نسخ Markdown');
    expect(en.image, 'Image');
    expect(ar.image, 'صورة');
    expect(ar.openImage, 'فتح الصورة بملء الشاشة');
    expect(en.tableWrap, 'Toggle cell wrap');
  });
}
