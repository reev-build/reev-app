import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/side_pane_tabs.dart';
import 'package:reev_file_explorer/reev_file_explorer.dart';

/// The files pane's row menu, and the list that has to stay in step with it.
///
/// What the menu actually draws is asserted where the menu is built:
/// packages/reev_file_explorer/test/widget_test.dart opens the row menu and
/// checks the drawn items against the actions that have a destination.
///
/// Seven items once sat in that menu with nothing behind them: Open with, Open
/// in file manager and Add to chat did nothing at all, and the two copy items
/// did nothing either. They accumulated because nothing asserted that a drawn
/// item had a destination. [filesRowActions] is now that assertion's other
/// half: the map is the pane's whole list of handlers, and the coverage test
/// below fails the moment the explorer can emit an action the pane cannot
/// carry out.
const _file = TreeRow(
  node: TreeNode(
    path: '/ws/src/a.dart',
    name: 'a.dart',
    type: EntryType.file,
    depth: 0,
  ),
);

Map<RowMenuAction, Future<void> Function(TreeRow)> _recording(
    List<String> log) =>
    filesRowActions(
      onCreate: (p, {required bool isDir}) async =>
          log.add('create ${isDir ? 'dir' : 'file'} $p'),
      onRename: (r) async => log.add('rename ${r.path}'),
      onDelete: (r) async => log.add('delete ${r.path}'),
      onCopyPath: (r, {required bool absolute}) async =>
          log.add('copy ${absolute ? 'abs' : 'rel'} ${r.path}'),
    );

void main() {
  test('every row-menu action has a destination', () {
    final covered = {...treeHandledRowActions, ..._recording([]).keys};
    expect(
      covered,
      RowMenuAction.values.toSet(),
      reason: 'a drawn item with no handler is a dead control',
    );
  });

  test('the map routes each action to its own handler', () async {
    final log = <String>[];
    final h = _recording(log);
    for (final a in RowMenuAction.values) {
      await h[a]?.call(_file);
    }
    expect(log, [
      'copy abs /ws/src/a.dart',
      'copy rel /ws/src/a.dart',
      'rename /ws/src/a.dart',
      'delete /ws/src/a.dart',
      'create file /ws/src/a.dart',
      'create dir /ws/src/a.dart',
    ]);
  });
}
