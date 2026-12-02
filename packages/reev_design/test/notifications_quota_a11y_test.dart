import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// A11y for notifications, model picker, hook list (delta 12). UNRUN.
Widget _app(Widget c) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      debugShowCheckedModeBanner: false,
      home: Scaffold(body: SingleChildScrollView(child: c)),
    );

void main() {
  testWidgets('notification row: spoken status+title+time, tap action', (t) async {
    final h = t.ensureSemantics();
    String? opened;
    await t.pumpWidget(_app(ReevNotificationList(
      onOpen: (id) => opened = id,
      notifications: const [ReevNotification(id: 'n1', title: 'Approve push', body: 'main', timeLabel: '2m', kind: ReevNotificationKind.approval, statusLabel: 'Unread, needs approval')],
    )));
    final label = find.bySemanticsLabel('Unread, needs approval. Approve push. main. 2m');
    expect(label, findsOneWidget);
    expect(t.getSemantics(label).getSemanticsData().hasAction(SemanticsAction.tap), isTrue);
    t.semantics.tap(find.semantics.byLabel(RegExp('^Unread, needs approval')));
    expect(opened, 'n1');
    h.dispose();
  });

  testWidgets('model picker: current is selected, restricted is disabled', (t) async {
    final h = t.ensureSemantics();
    await t.pumpWidget(_app(ReevModelPickerList(models: const [
      ReevModelOption(id: 'a', name: 'Alpha', state: ReevModelState.current),
      ReevModelOption(id: 'b', name: 'Beta', state: ReevModelState.restricted, reasonLabel: 'Pro only'),
    ], onSelect: (_) {})));
    final a = t.getSemantics(find.bySemanticsLabel('Alpha')).getSemanticsData();
    expect(a.hasFlag(SemanticsFlag.isSelected), isTrue);
    final b = t.getSemantics(find.bySemanticsLabel('Beta. Pro only')).getSemanticsData();
    expect(b.hasFlag(SemanticsFlag.hasEnabledState), isTrue);
    expect(b.hasFlag(SemanticsFlag.isEnabled), isFalse);
    h.dispose();
  });

  testWidgets('hook edit button names its hook; row targets are 48dp', (t) async {
    final h = t.ensureSemantics();
    await t.pumpWidget(_app(ReevHookList(
      editLabel: 'Edit', onEdit: (_) {}, onToggle: (_) {},
      hooks: const [ReevHook(id: 'h1', event: 'PreToolUse', command: 'lint.sh'), ReevHook(id: 'h2', event: 'Stop', command: 'x')],
    )));
    expect(find.bySemanticsLabel('Edit, PreToolUse'), findsOneWidget);
    expect(find.bySemanticsLabel('Edit, Stop'), findsOneWidget);
    await expectLater(t, meetsGuideline(androidTapTargetGuideline));
    await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
    h.dispose();
  });
}
