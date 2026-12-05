import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show TextField;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// The archive list gained a search field, using the reference's own
/// archives.search / archives.clearSearch / archives.noResults strings.
/// These prove the filter is wired to the list, that a search with no hit is
/// told apart from an empty archive, and that clearing restores every row.
void main() {
  const phone = Size(390, 844);

  SettingsController archivedController() => SettingsController.fixture()
    ..archived = const [
      ArchivedSession(
        id: 'a1',
        title: 'Fix login redirect',
        archivedAt: '2026-11-20',
      ),
      ArchivedSession(
        id: 'a2',
        title: 'Migrate settings to Flutter',
        archivedAt: '2026-11-25',
      ),
    ];

  Future<void> open(WidgetTester t, SettingsController c) => pumpAt(
    t,
    settingsApp(section: SettingsSectionId.archives, controller: c),
    phone,
  );

  testWidgets('typing filters the archived rows', (t) async {
    await open(t, archivedController());
    expect(find.text('Fix login redirect'), findsOneWidget);
    expect(find.text('Migrate settings to Flutter'), findsOneWidget);

    await t.enterText(find.byType(TextField), 'login');
    await t.pumpAndSettle();

    expect(find.text('Fix login redirect'), findsOneWidget);
    expect(find.text('Migrate settings to Flutter'), findsNothing);
    expect(realException(t), isNull);
  });

  testWidgets('the match is case-insensitive and matches mid-title', (t) async {
    await open(t, archivedController());
    await t.enterText(find.byType(TextField), 'FLUTTER');
    await t.pumpAndSettle();

    expect(find.text('Migrate settings to Flutter'), findsOneWidget);
    expect(find.text('Fix login redirect'), findsNothing);
    expect(realException(t), isNull);
  });

  testWidgets('a search with no hit says so, not the empty archive', (t) async {
    await open(t, archivedController());
    await t.enterText(find.byType(TextField), 'nothing like this');
    await t.pumpAndSettle();

    expect(find.text('No matching archived sessions'), findsOneWidget);
    expect(find.text('No archived sessions'), findsNothing);
    expect(find.text('Fix login redirect'), findsNothing);
    expect(realException(t), isNull);
  });

  testWidgets('clearing the query brings every row back', (t) async {
    await open(t, archivedController());
    await t.enterText(find.byType(TextField), 'login');
    await t.pumpAndSettle();
    expect(find.text('Migrate settings to Flutter'), findsNothing);

    await t.enterText(find.byType(TextField), '');
    await t.pumpAndSettle();

    expect(find.text('Fix login redirect'), findsOneWidget);
    expect(find.text('Migrate settings to Flutter'), findsOneWidget);
    expect(realException(t), isNull);
  });

  testWidgets('the clear button empties the query, restores the list', (t) async {
    await open(t, archivedController());
    await t.enterText(find.byType(TextField), 'login');
    await t.pumpAndSettle();
    expect(find.text('Migrate settings to Flutter'), findsNothing);

    await t.tap(find.byTooltip('Clear search'));
    await t.pumpAndSettle();

    expect(find.text('Fix login redirect'), findsOneWidget);
    expect(find.text('Migrate settings to Flutter'), findsOneWidget);
    expect(realException(t), isNull);
  });

  testWidgets('filtering leaves the auto-archive settings alone', (t) async {
    final c = archivedController()
      ..taskAutoArchive = true
      ..taskAutoArchiveDays = 7;
    await open(t, c);

    await t.enterText(find.byType(TextField), 'login');
    await t.pumpAndSettle();

    // setState rebuilds the section; the values it did not edit must survive.
    expect(c.taskAutoArchive, isTrue);
    expect(c.taskAutoArchiveDays, 7);
    expect(realException(t), isNull);
  });

  testWidgets('an empty archive: empty state, no search field', (t) async {
    final c = SettingsController.fixture()..archived = const [];
    await open(t, c);

    expect(find.byType(TextField), findsNothing);
    expect(find.text('No archived sessions'), findsOneWidget);
    expect(find.text('No matching archived sessions'), findsNothing);
    expect(realException(t), isNull);
  });
}
