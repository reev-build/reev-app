import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart'
    show AlertDialog, FilledButton, Icons, MaterialApp, SelectableText, Theme;
import 'package:reev_design/reev_design.dart' show ReevButton, ReevColors, ReevSwitch;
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
    // Failure presentation: the localized reasons, not the raw errors.
    expect(
      find.text('Failed to connect to the MCP server. Try again later.'),
      findsOneWidget,
    );
    expect(
      find.text('You are not signed in. Sign in to Reev to use this MCP server.'),
      findsOneWidget,
    );
    expect(find.text('connection refused'), findsNothing);
    // The status reason rides the dot (reference ControlHintTooltip), not a
    // zero-size child inside the name row.
    expect(
      find.byTooltip('Failed to connect to the MCP server. Try again later.'),
      findsOneWidget,
    );
  });

  testWidgets('tile and status dot sit on the background, reference sizes',
      (t) async {
    final c = SettingsController.fixture()..mcpServers = _liveServers();
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: c),
      phone,
    );
    final colors = Theme.of(t.element(find.byType(SettingsPage)))
        .extension<ReevColors>()!;
    final tile = t.widget<Container>(
      find
          .ancestor(
            of: find.byIcon(Icons.cable).first,
            matching: find.byType(Container),
          )
          .first,
    );
    final deco = tile.decoration! as BoxDecoration;
    // bg-background on a bg-surface row: the tile has to read as a tile.
    expect(deco.color, colors.background);
    expect(deco.color, isNot(colors.surface));
    expect(tile.constraints!.maxWidth, 36); // size-9
    expect(deco.borderRadius, BorderRadius.circular(12)); // rounded-xl
  });

  testWidgets('failure: subtle reason, info button opens the raw error',
      (t) async {
    final c = SettingsController.fixture()..mcpServers = _liveServers();
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: c),
      phone,
    );
    final colors = Theme.of(t.element(find.byType(SettingsPage)))
        .extension<ReevColors>()!;
    final reason = t.widget<Text>(
      find.text('Failed to connect to the MCP server. Try again later.'),
    );
    // Reference: the reason is ordinary subtle text; red is the dot's alone.
    expect(reason.style?.color, colors.foregroundSubtle);
    expect(reason.style?.color, isNot(colors.destructive));
    // Reference: the raw error sits behind the info button, selectable.
    expect(find.text('connection refused'), findsNothing);
    await t.tap(find.byIcon(Icons.info_outline).first);
    await t.pumpAndSettle();
    expect(find.byType(SelectableText), findsOneWidget);
    expect(find.text('connection refused'), findsOneWidget);
    expect(find.text('Details'), findsOneWidget);
  });

  testWidgets('not-ready load state never reads as an empty page', (t) async {
    final c = SettingsController.fixture()
      ..mcpServers = const []
      ..mcpServersLoad = const LoadState(LoadPhase.loading);
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: c),
      phone,
    );
    expect(find.text('Loading...'), findsOneWidget);
    expect(find.text('No MCP servers installed'), findsNothing);
    expect(find.text('No MCP servers yet'), findsNothing);
  });

  testWidgets('failed load shows the error and retry, not an empty page',
      (t) async {
    var retried = 0;
    final c = SettingsController.fixture()
      ..mcpServers = const []
      ..mcpServersLoad = LoadState(
        LoadPhase.error,
        error: 'hub offline',
        retry: () async => retried++,
      );
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: c),
      phone,
    );
    expect(find.text('hub offline'), findsOneWidget);
    expect(find.text('No MCP servers installed'), findsNothing);
    await t.tap(find.text('Retry'));
    await t.pumpAndSettle();
    expect(retried, 1);
  });

  testWidgets('a refresh keeps the rows instead of blanking the page',
      (t) async {
    final c = SettingsController.fixture()
      ..mcpServers = _liveServers()
      ..mcpServersLoad = const LoadState(LoadPhase.loading);
    // Not pumpAt: the stale-content indicator animates, so the tree never
    // settles. Two frames are enough to lay the page out.
    t.view.physicalSize = phone;
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(
      settingsApp(section: SettingsSectionId.mcp, controller: c),
    );
    await t.pump(const Duration(milliseconds: 32));
    expect(find.byType(ReevSwitch), findsNWidgets(4));
    expect(find.text('Loading...'), findsNothing);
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
    // Reference install-empty copy, and the one real action: no dead Import.
    expect(find.text('No MCP servers installed'), findsOneWidget);
    expect(
      find.text('Add a server to connect its tools to Reev Agent.'),
      findsOneWidget,
    );
    expect(find.text('Add MCP server'), findsWidgets);
    expect(find.text('New MCP server'), findsNothing);
    expect(find.text('Import'), findsNothing);
  });

  testWidgets('import appears only with host wiring, and names what is on screen',
      (t) async {
    final c = SettingsController.fixture();
    Set<String>? seen;
    c.onMcpImport = (names) => seen = names;
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: c),
      phone,
    );
    // No servers yet, so the empty state is the place the action shows. Scoped
    // to the button: the header's overflow menu carries an "Import" item too,
    // and a bare finder would be ambiguous the moment that menu is open.
    await t.tap(find.widgetWithText(ReevButton, 'Import'));
    await t.pumpAndSettle();
    expect(seen, isEmpty);
  });

  testWidgets('delete confirm is destructive', (t) async {
    final c = SettingsController.fixture()..mcpServers = _liveServers();
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: c),
      phone,
    );
    await t.tap(find.text('github'));
    await t.pumpAndSettle();
    await t.ensureVisible(find.widgetWithText(SettingsPillButton, 'Delete'));
    await t.pumpAndSettle();
    await t.tap(find.widgetWithText(SettingsPillButton, 'Delete'));
    await t.pumpAndSettle();
    final colors = Theme.of(t.element(find.byType(AlertDialog)))
        .extension<ReevColors>()!;
    final confirm = t.widget<FilledButton>(
      find.widgetWithText(FilledButton, 'Delete server'),
    );
    expect(confirm.style?.backgroundColor?.resolve(<WidgetState>{}),
        colors.destructive);
  });

  testWidgets('JSON mode carries the reference paste hint', (t) async {
    final c = SettingsController.fixture()..mcpServers = _liveServers();
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.mcp, controller: c),
      phone,
    );
    await t.tap(find.text('Add MCP server'));
    await t.pumpAndSettle();
    await t.tap(find.text('JSON'));
    await t.pumpAndSettle();
    expect(find.textContaining('You can paste'), findsOneWidget);
    expect(find.textContaining('{"server-name": {...}}'), findsOneWidget);
    expect(find.textContaining('{"mcpServers"'), findsOneWidget);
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
