import 'package:flutter_test/flutter_test.dart';
import 'package:reev_file_explorer/reev_file_explorer.dart';

import 'fixtures.dart';

void main() {
  test('revealFile opens the ancestors and selects the file', () async {
    final src = FakeSource();
    final c = FileTreeController(workspacePath: ws, source: src);
    await c.init();

    // A file three directories down is not reachable until they are loaded.
    expect(src.reads, isNot(contains('$ws/packages/ui/src')));
    expect(c.selectedPath, isNull);

    await c.revealFile('$ws/packages/ui/src/GitPane.tsx');

    // Every directory between the root and the file was read, in order.
    expect(src.reads, contains('$ws/packages'));
    expect(src.reads, contains('$ws/packages/ui'));
    expect(src.reads, contains('$ws/packages/ui/src'));
    expect(c.expanded, containsAll(['$ws/packages', '$ws/packages/ui', '$ws/packages/ui/src']));
    // And the file is the selection, so the row renders as current.
    expect(c.selectedPath, '$ws/packages/ui/src/GitPane.tsx');
  });

  test('revealFile outside the root selects without opening anything', () async {
    final src = FakeSource();
    final c = FileTreeController(workspacePath: ws, source: src);
    await c.init();
    final before = List<String>.from(src.reads);

    await c.revealFile('/tmp/somewhere/else.txt');

    // No directory outside the workspace is read, and the path still becomes
    // the current one so the tree and the caller agree.
    expect(src.reads, before);
    expect(c.selectedPath, '/tmp/somewhere/else.txt');
  });
}
