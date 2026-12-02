import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_file_explorer/reev_file_explorer.dart';

import 'fixtures.dart';

const en = ExplorerStrings.en;

void main() {
  testWidgets('tree row exposes long-press (context menu) to assistive tech', (t) async {
    final h = t.ensureSemantics();
    final picked = <RowMenuAction>[];
    await t.pumpWidget(host(
      FileTreeRowView(
        row: const TreeRow(node: TreeNode(path: '/ws/a.dart', name: 'a.dart', type: EntryType.file, depth: 0)),
        strings: en,
        onMenuAction: (r, a) => picked.add(a),
      ),
      theme: lightTheme(),
      width: 320,
      height: 80,
    ));
    final datas = [
      for (final e in find.bySemanticsLabel('a.dart').evaluate())
        t.getSemantics(find.byElementPredicate((x) => x == e)).getSemanticsData()
    ];
    expect(datas.any((d) => d.hasAction(SemanticsAction.tap)), isTrue);
    expect(datas.any((d) => d.hasAction(SemanticsAction.longPress)), isTrue,
        reason: 'menu unreachable by TalkBack/VoiceOver otherwise');
    // performing the action opens the popup menu
    t.semantics.performAction(find.semantics.byLabel('a.dart').first, SemanticsAction.longPress);
    await t.pumpAndSettle();
    expect(find.byType(PopupMenuItem<RowMenuAction>), findsWidgets);
    h.dispose();
  });

  testWidgets('side pane tab chip and bar buttons meet the 48dp tap target', (t) async {
    final h = t.ensureSemantics();
    await t.pumpWidget(host(
      SidePaneTabTrigger(
        tab: const SidePaneTab(id: 't1', type: SidePaneTabType.other, title: 'Notes'),
        strings: en,
        active: true,
        onActivate: () {},
        onClose: () {},
      ),
      theme: lightTheme(),
      width: 320,
      height: 80,
    ));
    // Visual height stays small (tab strip); MinHitTarget grows only the
    // hit/semantics rect, so the guideline measures >= 48dp.
    await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
    h.dispose();
  });

  testWidgets('side pane tab exposes long-press (tab menu) to assistive tech', (t) async {
    final h = t.ensureSemantics();
    await t.pumpWidget(host(
      SidePaneTabTrigger(
        tab: const SidePaneTab(id: 't1', type: SidePaneTabType.other, title: 'Notes'),
        strings: en,
        active: true,
        onActivate: () {},
        onClose: () {},
      ),
      theme: lightTheme(),
      width: 320,
      height: 80,
    ));
    final data = t.getSemantics(find.bySemanticsLabel(RegExp('Notes')).first).getSemanticsData();
    expect(data.hasAction(SemanticsAction.longPress), isTrue);
    h.dispose();
  });

  for (final scale in [1.0, 2.0]) {
    testWidgets('file tree labelled tap targets x$scale', (t) async {
      final h = t.ensureSemantics();
      final c = await buildController(source: FakeSource(), expand: false);
      await t.pumpWidget(host(
        FileTree(controller: c, strings: en),
        theme: lightTheme(),
        scale: scale,
        width: 320,
        height: 600,
      ));
      await t.pump();
      await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
      h.dispose();
    });
  }
}
