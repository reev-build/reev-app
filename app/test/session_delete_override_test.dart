// Deleting a task must take the row out of the sidebar.
//
// Device report 22:12 Dec 5: deleting a task left it in the list. The hub
// admits deleteSession (engine closeSession) but nothing re-pushes the sessions
// index, and the list reads only that index - so an admitted delete changed
// nothing on screen. Pin and archive already solved this with an acknowledged
// override; delete had none.
//
// This test pins the mechanism, not the sheet: a row carrying the acknowledged
// `deleted` flag is hidden from the list, and a row without it is not. It does
// not drive the context menu; that path is unverified by a test.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/sidebar/connected_sidebar.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

Map<String, dynamic> _row(String id, {bool archived = false}) => {
      'sessionId': id,
      'title': 'Task $id',
      'lastActivityAt': 1000,
      'status': 'idle',
      'archived': archived,
    };

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('an acknowledged delete hides the row, a plain row stays',
      (t) async {
    late BuildContext ctx;
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      home: Builder(builder: (c) {
        ctx = c;
        return const SizedBox();
      }),
    ));
    await t.pump();

    final plain = taskOf(_row('s1'), ctx);
    expect(plain.archived, isFalse, reason: 'a normal row is listed');

    // What the index says plus what we know the hub acknowledged.
    final afterDelete =
        taskOf(withFlagOverrides({'s1': {'deleted': true}}, _row('s1')), ctx);
    expect(afterDelete.archived, isTrue,
        reason: 'the deleted row must be hidden the way an archived one is');

    // The override is per session: deleting one task must not hide another.
    final other = taskOf(
        withFlagOverrides({'s1': {'deleted': true}}, _row('s2')), ctx);
    expect(other.archived, isFalse);

    // An archived session that is then deleted must not reappear in Archives.
    final archivedAndDeleted = withFlagOverrides(
        {'s1': {'deleted': true}}, _row('s1', archived: true));
    expect(archivedAndDeleted['deleted'], isTrue);
    expect(archivedAndDeleted['archived'], isTrue);
  });
}
