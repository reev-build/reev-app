import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show MaterialApp;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// The contract is pinned, not observed (parent, 2026-12-03): these are
/// the exact host/mcp-pins/pending payload shapes the BE lane is
/// implementing to. If the shipped backend differs, these tests must be
/// the first thing re-checked.
SettingsController _ctl() {
  final c = SettingsController.fixture();
  c.update((s) {
    s.mcpServers = [
      const McpServerItem(
          name: 'github',
          type: 'stdio',
          status: McpStatus.connected,
          toolCount: 24),
    ];
    s.mcpPendingPins = [
      mcpPendingPinFromHub({
        'server': 'github',
        'tool': 'delete_branch',
        'status': 'new',
        'description': 'Delete a branch.',
      }),
      mcpPendingPinFromHub({
        'server': 'github',
        'tool': 'create_issue',
        'status': 'changed',
        'description': 'Open an issue.',
      }),
      mcpPendingPinFromHub({
        'server': 'linear',
        'tool': 'archive_project',
        'status': 'new',
      }),
    ];
  });
  return c;
}

void main() {
  group('mcpPendingPinFromHub (pinned contract shape)', () {
    test('maps every field; unknown status falls back to new', () {
      final c = _ctl();
      expect(c.mcpPendingPins[0].server, 'github');
      expect(c.mcpPendingPins[0].tool, 'delete_branch');
      expect(c.mcpPendingPins[0].status, 'new');
      expect(c.mcpPendingPins[0].description, 'Delete a branch.');
      expect(c.mcpPendingPins[1].status, 'changed');
      expect(c.mcpPendingPins[2].description, isNull);
      expect(
          mcpPendingPinFromHub({'server': 's', 'tool': 't', 'status': 'weird'})
              .status,
          'new');
    });
  });

  testWidgets('card renders grouped by server above the server list',
      (t) async {
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: _ctl()),
      const Size(390, 844),
    );
    expect(find.text('3 tools waiting for approval'), findsOneWidget);
    expect(find.text('github'), findsWidgets);
    expect(find.text('delete_branch'), findsOneWidget);
    expect(find.text('New'), findsNWidgets(2));
    expect(find.text('Changed'), findsOneWidget);
    expect(find.text('linear'), findsOneWidget);
  });

  testWidgets('approve per server calls the hook with null names', (t) async {
    final c = _ctl();
    (String, List<String>?)? got;
    c.onMcpPinApprove = (server, names) async {
      got = (server, names);
      return null;
    };
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: c),
      const Size(390, 844),
    );
    // First Approve pill is the github server group (servers sorted).
    await t.tap(find.text('Approve').first);
    await t.pumpAndSettle();
    expect(got?.$1, 'github');
    expect(got?.$2, isNull);
    // The github tools leave the list; linear stays.
    expect(find.text('delete_branch'), findsNothing);
    expect(find.text('archive_project'), findsOneWidget);
  });

  testWidgets('approve per tool calls the hook with that tool name',
      (t) async {
    final c = _ctl();
    (String, List<String>?)? got;
    c.onMcpPinApprove = (server, names) async {
      got = (server, names);
      return null;
    };
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: c),
      const Size(390, 844),
    );
    final toolRow = find.ancestor(
      of: find.text('create_issue'),
      matching: find.byType(Padding),
    );
    await t.tap(find.descendant(
        of: toolRow.first, matching: find.text('Approve')));
    await t.pumpAndSettle();
    expect(got?.$1, 'github');
    expect(got?.$2, ['create_issue']);
    expect(find.text('create_issue'), findsNothing);
    expect(find.text('delete_branch'), findsOneWidget);
  });

  testWidgets('approve failure keeps the rows and shows the error',
      (t) async {
    final c = _ctl();
    c.onMcpPinApprove = (server, names) async => 'approval failed';
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: c),
      const Size(390, 844),
    );
    await t.tap(find.text('Approve').first);
    await t.pumpAndSettle();
    expect(find.text('approval failed'), findsOneWidget);
    expect(find.text('delete_branch'), findsOneWidget);
  });

  testWidgets('dismiss hides the card until the list changes', (t) async {
    final c = _ctl();
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: c),
      const Size(390, 844),
    );
    await t.tap(find.byTooltip('Dismiss'));
    await t.pumpAndSettle();
    expect(find.text('3 tools waiting for approval'), findsNothing);
    c.update((s) => s.mcpPendingPins = [
      ...s.mcpPendingPins,
      const McpPendingPinItem(
          server: 'figma', tool: 'export_frame', status: 'new'),
    ]);
    await t.pumpAndSettle();
    expect(find.text('4 tools waiting for approval'), findsOneWidget);
  });

  testWidgets('no card when nothing is pending', (t) async {
    final c = SettingsController.fixture();
    c.update((s) => s.mcpServers = [
      const McpServerItem(
          name: 'github',
          type: 'stdio',
          status: McpStatus.connected,
          toolCount: 24),
    ]);
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: c),
      const Size(390, 844),
    );
    expect(find.textContaining('waiting for approval'), findsNothing);
  });

  testWidgets('golden: pending pins card, en dark 390', (t) async {
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: _ctl()),
      const Size(390, 844),
    );
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/mcp_pins_en_dark_390.png'),
    );
  });
}
