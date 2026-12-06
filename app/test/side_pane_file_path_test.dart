// PaneTab.code takes an absolute path and nothing downstream resolves a
// relative one (code_pane.dart:30-31, files.rs:605-609: the backend stats the
// string as given). Tool input carries whatever the model wrote, so the join to
// the session's workspace root happens once, here, and a relative path with no
// root opens nothing rather than a tab that can only fail.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/side_pane_tabs.dart';

void main() {
  test('an absolute path is passed through untouched', () {
    expect(absoluteFilePath('/ws/lib/a.dart', '/ws'), '/ws/lib/a.dart');
    expect(absoluteFilePath('/other/place.dart', '/ws'), '/other/place.dart');
  });

  test('a relative path is joined to the workspace root', () {
    expect(absoluteFilePath('lib/a.dart', '/ws'), '/ws/lib/a.dart');
    expect(absoluteFilePath('./lib/a.dart', '/ws'), '/ws/lib/a.dart');
    expect(absoluteFilePath('lib/a.dart', '/ws/'), '/ws/lib/a.dart');
  });

  test('a relative path with no root to join to opens nothing', () {
    expect(absoluteFilePath('lib/a.dart', ''), isNull);
  });

  test('an empty path opens nothing', () {
    expect(absoluteFilePath('', '/ws'), isNull);
    expect(absoluteFilePath('   ', '/ws'), isNull);
  });

  test('a windows drive path is already absolute', () {
    expect(absoluteFilePath(r'C:\ws\lib\a.dart', '/ws'), r'C:\ws\lib\a.dart');
  });
}
