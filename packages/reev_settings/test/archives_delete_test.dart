import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show Icons;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// The archive row menu's Delete used to be inert: the item was rendered and
/// onSelected handled only 'unarchive', so a destructive entry read as done and
/// changed nothing. These pin the three states it can be in - wired, refused,
/// and absent when the app has no route - so an inert item fails here.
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

  Future<void> openMenu(WidgetTester t) async {
    await t.tap(find.byIcon(Icons.more_horiz).first);
    await t.pumpAndSettle();
  }

  testWidgets('Delete asks for that session and drops its row', (t) async {
    final asked = <String>[];
    final c = archivedController()
      ..onArchivedDelete = (id) async {
        asked.add(id);
        return null;
      };
    await open(t, c);
    await openMenu(t);
    await t.tap(find.text('Delete'));
    await t.pumpAndSettle();
    await t.tap(find.text('Delete').last); // the confirm's own button
    await t.pumpAndSettle();

    expect(asked, ['a1'], reason: 'the menu must delete the row it belongs to');
    expect(find.text('Fix login redirect'), findsNothing);
    expect(find.text('Migrate settings to Flutter'), findsOneWidget);
    expect(realException(t), isNull);
  });

  testWidgets('cancelling the confirm sends nothing and keeps the row',
      (t) async {
    final asked = <String>[];
    final c = archivedController()
      ..onArchivedDelete = (id) async {
        asked.add(id);
        return null;
      };
    await open(t, c);
    await openMenu(t);
    await t.tap(find.text('Delete'));
    await t.pumpAndSettle();

    // The row's title is in the prompt, so the question names what it purges.
    expect(find.text('Fix login redirect'), findsWidgets);
    await t.tap(find.text('Cancel'));
    await t.pumpAndSettle();

    expect(asked, isEmpty);
    expect(find.text('Fix login redirect'), findsOneWidget);
    expect(find.text('Migrate settings to Flutter'), findsOneWidget);
    expect(realException(t), isNull);
  });

  testWidgets('a refused delete keeps the row and says why', (t) async {
    final c = archivedController()
      ..onArchivedDelete = (id) async => 'the host refused';
    await open(t, c);
    await openMenu(t);
    await t.tap(find.text('Delete'));
    await t.pumpAndSettle();
    await t.tap(find.text('Delete').last); // the confirm's own button
    await t.pumpAndSettle();

    expect(find.text('Fix login redirect'), findsOneWidget);
    expect(find.textContaining('the host refused'), findsOneWidget);
    // The refusal also raises a toast; let its timer expire inside the test.
    await t.pump(const Duration(seconds: 8));
    expect(realException(t), isNull);
  });

  testWidgets('with no delete route the menu does not offer it', (t) async {
    await open(t, archivedController());
    await openMenu(t);

    expect(find.text('Delete'), findsNothing);
    expect(find.text('Unarchive'), findsOneWidget);
    expect(realException(t), isNull);
  });
}
