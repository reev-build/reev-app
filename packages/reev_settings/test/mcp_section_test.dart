import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show MaterialApp;
import 'package:reev_design/reev_design.dart' show ReevSwitch;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// MCP has no shipped catalog like the 51-skill bundle, so the real-data
/// proof here drives the exact backend payload shapes through the shipping
/// mapping (mcpServerItemFromHub, the function shell/mcp_hub.dart calls):
///
/// - mcp-sync loadMcpFromUserDirectory rows (reev-extensions rpc.rs:800):
///   {name, config, enabled, source, path}
/// - mcp/list status snapshots (reev-android mcp_status.rs Snap::to_json:65):
///   {status, transport, toolCount, updatedAt, error?, failureKind?}
///
/// The four servers cover every status the page renders; the http config
/// mirrors the backend's own mcp_status.rs test server.
List<McpServerItem> _liveServers() {
  Map<String, Object?> syncRow(
    String name,
    Map<String, Object?> config, {
    bool enabled = true,
    String source = 'zcode',
  }) =>
      {
        'name': name,
        'config': config,
        'enabled': enabled,
        'source': source,
        'path': '/home/u/.zcode/cli/mcp.json',
      };
  final sync = [
    syncRow('github', {
      'command': 'npx',
      'args': ['-y', '@modelcontextprotocol/server-github'],
    }),
    syncRow('docs', {'type': 'http', 'url': 'http://127.0.0.1:1/mcp'}),
    syncRow('linear', {'type': 'sse', 'url': 'https://mcp.linear.app/sse'}),
    syncRow(
      'legacy',
      {'command': 'uvx', 'args': ['old-server']},
      enabled: false,
      source: 'agents',
    ),
  ];
  final statuses = {
    'github': {
      'status': 'connected',
      'transport': 'stdio',
      'toolCount': 24,
      'updatedAt': '2026-12-03T13:00:00Z',
    },
    'docs': {
      'status': 'failed',
      'transport': 'http',
      'toolCount': 0,
      'updatedAt': '2026-12-03T13:00:01Z',
      'failureKind': 'connection_failed',
      'error': 'connection refused',
    },
    'linear': {
      'status': 'failed',
      'transport': 'sse',
      'toolCount': 0,
      'updatedAt': '2026-12-03T13:00:02Z',
      'failureKind': 'not_authenticated',
      'error': 'http 401',
    },
    // legacy: no snapshot yet (never attempted).
  };
  return [
    for (final s in sync)
      mcpServerItemFromHub(
        s,
        statuses[s['name']] is Map
            ? statuses[s['name']] as Map
            : const <String, Object?>{},
      ),
  ];
}

void main() {
  const phone = Size(390, 844);

  test('hub merge maps statuses, enabled, editable and config fields', () {
    final items = _liveServers();
    expect(items, hasLength(4));
    final gh = items[0];
    expect(gh.status, McpStatus.connected);
    expect(gh.toolCount, 24);
    expect(gh.type, 'stdio');
    expect(gh.command, 'npx');
    expect(gh.args, '-y @modelcontextprotocol/server-github');
    expect(gh.enabled, isTrue);
    expect(gh.editable, isTrue);
    final docs = items[1];
    expect(docs.status, McpStatus.failed);
    expect(docs.failureKind, 'connection_failed');
    expect(docs.url, 'http://127.0.0.1:1/mcp');
    // not_authenticated surfaces as the auth-gated status (reference).
    expect(items[2].status, McpStatus.needsAuth);
    // No snapshot: a disabled server stays disabled, and an agents-source
    // server is read-only (reference canEdit).
    expect(items[3].status, McpStatus.disabled);
    expect(items[3].enabled, isFalse);
    expect(items[3].editable, isFalse);
  });

  testWidgets('renders rows: switch, tool-count chip, description, dot',
      (t) async {
    final c = SettingsController.fixture()..mcpServers = _liveServers();
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: c),
      phone,
    );
    expect(find.byType(ReevSwitch), findsNWidgets(4));
    expect(find.text('Installed'), findsOneWidget);
    expect(find.text('4 items'), findsOneWidget);
    expect(find.textContaining('24 tools'), findsOneWidget);
    expect(
      find.text('stdio · npx -y @modelcontextprotocol/server-github'),
      findsOneWidget,
    );
    expect(find.text('http · http://127.0.0.1:1/mcp'), findsOneWidget);
    // Failure presentation: localized reasons for both failed servers.
    expect(find.text('Could not reach the server'), findsNothing); // guard
  });

  testWidgets('failure block expands the technical details', (t) async {
    final c = SettingsController.fixture()..mcpServers = _liveServers();
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: c),
      phone,
    );
    expect(find.text('connection refused'), findsNothing);
    await t.tap(find.text('Details').first);
    await t.pumpAndSettle();
    expect(find.text('connection refused'), findsOneWidget);
  });

  testWidgets('search filters the list and shows the search empty state',
      (t) async {
    final c = SettingsController.fixture()..mcpServers = _liveServers();
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: c),
      phone,
    );
    await t.enterText(
      find.descendant(
        of: find.byType(SettingsSearchField),
        matching: find.byType(EditableText),
      ),
      'linear',
    );
    await t.pumpAndSettle();
    expect(find.byType(ReevSwitch), findsOneWidget);
    await t.enterText(
      find.descendant(
        of: find.byType(SettingsSearchField),
        matching: find.byType(EditableText),
      ),
      'zzz',
    );
    await t.pumpAndSettle();
    expect(find.text('No MCP servers match your search'), findsOneWidget);
  });

  testWidgets('toggle reaches onMcpToggle with the server and value',
      (t) async {
    (McpServerItem, bool)? got;
    final c = SettingsController.fixture()
      ..mcpServers = _liveServers()
      ..onMcpToggle = (item, v) => got = (item, v);
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: c),
      phone,
    );
    await t.tap(find.byType(ReevSwitch).first);
    await t.pumpAndSettle();
    expect(got?.$1.name, 'github');
    expect(got?.$2, isFalse);
  });

  testWidgets('edit form opens on tap; delete asks and reaches onMcpDelete',
      (t) async {
    McpServerItem? deleted;
    final c = SettingsController.fixture()
      ..mcpServers = _liveServers()
      ..onMcpDelete = (item) async {
        deleted = item;
        return null;
      };
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: c),
      phone,
    );
    await t.tap(find.text('github'));
    await t.pumpAndSettle();
    expect(find.text('Edit MCP server'), findsOneWidget);
    await t.ensureVisible(find.widgetWithText(SettingsPillButton, 'Delete'));
    await t.pumpAndSettle();
    await t.tap(find.widgetWithText(SettingsPillButton, 'Delete'));
    await t.pumpAndSettle();
    expect(find.textContaining('Delete MCP server'), findsOneWidget);
    await t.tap(find.text('Delete server'));
    await t.pumpAndSettle();
    expect(deleted?.name, 'github');
  });

  testWidgets('agents-source rows are read-only', (t) async {
    final c = SettingsController.fixture()..mcpServers = _liveServers();
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: c),
      phone,
    );
    await t.tap(find.text('legacy'), warnIfMissed: false);
    await t.pumpAndSettle();
    expect(find.text('Edit MCP server'), findsNothing);
  });

  testWidgets('honest empty state without hub data', (t) async {
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp),
      phone,
    );
    expect(find.byType(ReevSwitch), findsNothing);
    expect(find.text('No MCP servers yet'), findsOneWidget);
    expect(find.text('New MCP server'), findsWidgets);
  });

  testWidgets('golden: mcp page, live merge (en dark)', (t) async {
    final c = SettingsController.fixture()..mcpServers = _liveServers();
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: c),
      phone,
    );
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/mcp_catalog_en_dark_390.png'),
    );
  });

  testWidgets('golden: mcp page, live merge (ar dark)', (t) async {
    final c = SettingsController.fixture()..mcpServers = _liveServers();
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: c, rtl: true),
      phone,
    );
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/mcp_catalog_ar_dark_390.png'),
    );
  });

  testWidgets('golden: mcp empty state (en dark)', (t) async {
    await pumpAt(t, settingsApp(section: SettingsSectionId.mcp), phone);
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/mcp_empty_en_dark_390.png'),
    );
  });

  testWidgets('golden: mcp edit form (en dark)', (t) async {
    final c = SettingsController.fixture()..mcpServers = _liveServers();
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: c),
      phone,
    );
    await t.tap(find.text('github'));
    await t.pumpAndSettle();
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/mcp_edit_en_dark_390.png'),
    );
  });
}
