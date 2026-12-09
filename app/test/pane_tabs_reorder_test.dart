import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/side_pane_tabs.dart';

/// Row 114: the strip's drag ends in one call on the notifier, and the notifier
/// moves the tab to where the other one sits - the copy's splice
/// (reorderSidePaneTab, workspaceSidePane.ts:2399-2420 @ REEV archive
/// 2026-12-01, copy c7735821). The active tab is not touched: reordering is not
/// activation, and a drag that also switched the pane would be a different row.
void main() {
  PaneTab tab(String id) => PaneTab(id, PaneTabKind.other, id);

  PaneTabsNotifier threeTabs() => PaneTabsNotifier()
    ..open(tab('a'))
    ..open(tab('b'))
    ..open(tab('c'));

  List<String> ids(PaneTabsNotifier n) => [for (final t in n.state.tabs) t.id];

  test('to the far end and back, with the active tab left alone', () {
    final n = threeTabs()..activate('b');
    expect(ids(n), ['files', 'a', 'b', 'c']);

    n.reorder('files', 'c');
    expect(ids(n), ['a', 'b', 'c', 'files']);
    expect(n.state.activeId, 'b');

    n.reorder('files', 'a');
    expect(ids(n), ['files', 'a', 'b', 'c']);
    expect(n.state.activeId, 'b');
  });

  test('a move onto itself or onto an unknown id changes nothing', () {
    final n = threeTabs();
    final before = ids(n);
    n.reorder('a', 'a');
    n.reorder('a', 'nope');
    n.reorder('nope', 'a');
    expect(ids(n), before);
    expect(n.state.activeId, 'c');
  });

  test('a single-tab strip survives a reorder call', () {
    final n = PaneTabsNotifier();
    n.reorder('files', 'files');
    expect(ids(n), ['files']);
    expect(n.state.activeId, 'files');
  });
}
