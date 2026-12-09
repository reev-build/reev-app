// Visual record for rows 103, 125 and 126: the header's three affordances
// (folder, title, ellipsis) and the task list expanded in place, LTR and RTL.
// Left on the pane's own row for now: its 2 shot masters are cut on the gate.

import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

Widget app(SessionPaneController c, Locale locale, SessionPaneHost h) =>
    MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      locale: locale,
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: SessionPane(controller: c,
        host: h,
        headerStyle: const PaneHeaderStyle(centerTitleGroup: true),
      ),
    );

SessionPaneHost headerHost() => SessionPaneHost(
      onToggleSidebar: () {},
      onNewTask: () {},
      onOpenWorkspace: () {},
      onRenameTask: () {},
      onTaskActions: () {},
      onToggleTerminal: () {},
      onToggleSidePane: () {},
    );

void main() {
  // en uses the English fixture; ar uses the package's Arabic one, so an RTL
  // frame cannot show our prose in English (englishFixture's modelChange label
  // is a hardcoded string; the Arabic fixture has no such row).
  for (final (name, locale, fixture) in [
    ('en', const Locale('en'), englishFixture()),
    ('ar', const Locale('ar'), arabicFixture()),
  ]) {
    testWidgets('header and inline task list $name', (t) async {
      t.view.physicalSize = const Size(390, 844);
      t.view.devicePixelRatio = 1.0;
      addTearDown(t.view.reset);
      await t.pumpWidget(
          app(FixtureController(fixture), locale, headerHost()));
      await t.pump();
      await expectLater(find.byType(SessionPane),
          matchesGoldenFile('shots/parity_103_125_126_header_$name.png'));
      await t.tap(find.byKey(const Key('tasks-toggle')));
      await t.pump();
      await expectLater(find.byType(SessionPane),
          matchesGoldenFile('shots/parity_103_125_126_tasks_open_$name.png'));
    });
  }
}
