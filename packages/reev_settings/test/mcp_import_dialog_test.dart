import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart'
    show GlobalMaterialLocalizations, Material, MaterialApp;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart' show ReevTheme;
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// The dialog is shown over the settings page but is not part of it, so it
/// carries its own app wrapper: the same theme and localizations the page uses,
/// which is what makes a missing string or colour extension fail here too.
Widget _host(Widget child) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: ReevL10n.supportedLocales,
      localizationsDelegates: [
        ReevL10n.delegate,
        ...GlobalMaterialLocalizations.delegates,
      ],
      home: Material(child: child),
    );

McpImportCandidate _cand(String name, {String source = 'agents'}) =>
    McpImportCandidate(
      name: name,
      config: {'command': 'npx', 'args': ['-y', name]},
      enabled: true,
      source: source,
    );

void main() {
  group('McpImportCandidate.fromRow (mcp-sync candidate shape)', () {
    test('drops a row the import could not write, and reads enabled', () {
      // No name, no config, a config that is not an object: the host answers
      // "failed" for each of these, so none of them is offered as a row.
      expect(McpImportCandidate.fromRow({'config': {'url': 'u'}}), isNull);
      expect(McpImportCandidate.fromRow({'name': 'a'}), isNull);
      expect(McpImportCandidate.fromRow({'name': 'a', 'config': []}), isNull);
      final k =
          McpImportCandidate.fromRow({'name': 'a', 'config': {'url': 'u'}});
      expect(k!.enabled, isTrue); // absent enabled means enabled
      expect(k.source, '');
      expect(k.config, {'url': 'u'});
      // A result row without a status cannot be drawn as imported or failed.
      expect(McpImportResult.fromRow({'name': 'a'}), isNull);
    });
  });

  testWidgets('picks candidates, imports the picked ones, shows the outcome',
      (t) async {
    List<String> asked = const [];
    await pumpAt(
      t,
      _host(McpImportDialog(
        loadCandidates: () async => [_cand('alpha'), _cand('beta')],
        importServers: (chosen) async {
          asked = [for (final k in chosen) k.name];
          return const [McpImportResult(name: 'alpha', status: 'synced')];
        },
      )),
      const Size(800, 900),
    );
    expect(find.text('alpha'), findsOneWidget);
    expect(find.text('beta'), findsOneWidget);
    expect(find.text('0/2 selected'), findsOneWidget);
    await t.tap(find.text('alpha'));
    await t.pumpAndSettle();
    expect(find.text('1/2 selected'), findsOneWidget);
    await t.tap(find.text('Import selected MCP servers'));
    await t.pumpAndSettle();
    // Only what was picked reaches the host.
    expect(asked, ['alpha']);
    expect(find.text('Imported'), findsOneWidget);
    expect(find.text('Done'), findsOneWidget);
  });

  testWidgets('a name already on screen is marked and cannot be picked',
      (t) async {
    await pumpAt(
      t,
      _host(McpImportDialog(
        existingNames: const {'alpha'},
        loadCandidates: () async => [_cand('alpha'), _cand('beta')],
        importServers: (chosen) async => const [],
      )),
      const Size(800, 900),
    );
    expect(find.text('Server exists'), findsOneWidget);
    // The count is over what can actually be imported: 1, not 2.
    expect(find.text('0/1 selected'), findsOneWidget);
    await t.tap(find.text('alpha'), warnIfMissed: false);
    await t.pumpAndSettle();
    expect(find.text('0/1 selected'), findsOneWidget);
    await t.tap(find.text('beta'));
    await t.pumpAndSettle();
    expect(find.text('1/1 selected'), findsOneWidget);
  });

  testWidgets('a failed row keeps the host reason on the row', (t) async {
    await pumpAt(
      t,
      _host(McpImportDialog(
        loadCandidates: () async => [_cand('alpha')],
        importServers: (chosen) async => const [
          McpImportResult(name: 'alpha', status: 'failed', error: 'missing config'),
        ],
      )),
      const Size(800, 900),
    );
    await t.tap(find.text('alpha'));
    await t.pumpAndSettle();
    await t.tap(find.text('Import selected MCP servers'));
    await t.pumpAndSettle();
    expect(find.text('Failed'), findsOneWidget);
    expect(find.text('missing config'), findsOneWidget);
  });

  testWidgets('a failed scan shows the host reason, not an empty list',
      (t) async {
    await pumpAt(
      t,
      _host(McpImportDialog(
        loadCandidates: () async => throw 'host unavailable',
        importServers: (chosen) async => const [],
      )),
      const Size(800, 900),
    );
    expect(find.textContaining('host unavailable'), findsOneWidget);
  });

  testWidgets('an empty scan says so', (t) async {
    await pumpAt(
      t,
      _host(McpImportDialog(
        loadCandidates: () async => const [],
        importServers: (chosen) async => const [],
      )),
      const Size(800, 900),
    );
    expect(
      find.textContaining('No importable MCP servers'),
      findsOneWidget,
    );
  });
}
