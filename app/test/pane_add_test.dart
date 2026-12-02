import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/side_pane_tabs.dart';
import 'package:reev_file_explorer/reev_file_explorer.dart';

void main() {
  test('+ opens one reusable new-tab tab, never a phantom code viewer', () {
    final n = PaneTabsNotifier();
    n.add();
    n.add();
    expect(n.state.tabs.where((t) => t.id == 'new').length, 1);
    expect(n.state.activeId, 'new');
    final tab = n.state.tabs.firstWhere((t) => t.id == 'new');
    expect(tab.kind, PaneTabKind.other);
    // The strip renders it as a new-tab tab (icon + "New tab" fallback),
    // not the code-viewer fallback an untitled "other" tab used to get.
    expect(tab.toStrip().type, SidePaneTabType.newTab);
  });

  test('a titled other tab keeps the generic strip type', () {
    const tab = PaneTab('x', PaneTabKind.other, 'Something');
    expect(tab.toStrip().type, SidePaneTabType.other);
  });
}
