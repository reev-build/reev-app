// Rows 125 and 126 (reev-frontend-parity-141): the chat header must reach the
// task actions, and the title must be the rename affordance rather than a
// second workspace button.
//
// Reference (zai-org/ZCode @82a618d4):
// - WorkspaceHeaderSections.tsx:583-600 - an Ellipsis button opens
//   TaskActionMenuContent (pin, rename, archive, mark unread, restart, copy ...).
// - WorkspaceHeaderSections.tsx:468-560 - the workspace/git facts live in their
//   own popover behind the folder button; the title names the task.
//
// Before this change our grouped chip carried `onTap: host.onOpenWorkspace`, so
// tapping the title swapped the pane, and there was no more/ellipsis action at
// all. These tests pin the split.
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/shipped_rows.dart';

Widget host(SessionPaneController c, SessionPaneHost h,
    {Locale locale = const Locale('en'), PaneHeaderStyle? style}) {
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: ReevTheme.zaiDark(),
    locale: locale,
    supportedLocales: const [Locale('en'), Locale('ar')],
    localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
    home: SessionPane(rowBuilder: shippedRowBuilder(), controller: c, host: h, headerStyle: style),
  );
}

void tester(WidgetTester t) {
  t.view.physicalSize = const Size(412, 915);
  t.view.devicePixelRatio = 1.0;
  addTearDown(t.view.reset);
}

void main() {
  const grouped = PaneHeaderStyle(centerTitleGroup: true);

  testWidgets('title tap renames the task; it no longer opens the workspace',
      (t) async {
    tester(t);
    var rename = 0, workspace = 0;
    await t.pumpWidget(host(
        FixtureController(englishFixture()),
        SessionPaneHost(
          onOpenWorkspace: () => workspace++,
          onRenameTask: () => rename++,
        ),
        style: grouped));
    await t.tap(find.byKey(const Key('hdr-title')));
    expect(rename, 1);
    expect(workspace, 0,
        reason: 'the title names the task; the folder button is the workspace');
    // The workspace facts keep their own entry point beside it.
    await t.tap(find.byKey(const Key('hdr-workspace')));
    expect(workspace, 1);
  });

  testWidgets('a host with no rename callback leaves the title inert',
      (t) async {
    tester(t);
    var workspace = 0;
    await t.pumpWidget(host(FixtureController(englishFixture()),
        SessionPaneHost(onOpenWorkspace: () => workspace++),
        style: grouped));
    expect(find.byKey(const Key('hdr-title')), findsNothing);
    await t.tap(find.byKey(const Key('session-title')));
    expect(workspace, 0,
        reason: 'the title must never fall back to navigation');
  });

  testWidgets('the header reaches the task actions through its more button',
      (t) async {
    tester(t);
    var more = 0;
    await t.pumpWidget(host(FixtureController(englishFixture()),
        SessionPaneHost(onTaskActions: () => more++),
        style: grouped));
    expect(find.byKey(const Key('hdr-more')), findsOneWidget);
    await t.tap(find.byKey(const Key('hdr-more')));
    expect(more, 1);
  });

  testWidgets('no more button when the host offers no task actions', (t) async {
    tester(t);
    await t.pumpWidget(host(
        FixtureController(englishFixture()), const SessionPaneHost(),
        style: grouped));
    expect(find.byKey(const Key('hdr-more')), findsNothing);
  });

  testWidgets('more button keeps its place under RTL', (t) async {
    tester(t);
    var more = 0;
    await t.pumpWidget(host(FixtureController(englishFixture()),
        SessionPaneHost(onTaskActions: () => more++, onNewTask: () {}),
        style: grouped, locale: const Locale('ar')));
    expect(find.byKey(const Key('hdr-more')), findsOneWidget);
    await t.tap(find.byKey(const Key('hdr-more')));
    expect(more, 1);
    // Directional layout: the ellipsis sits at the trailing (left) edge in RTL.
    final moreX = t.getCenter(find.byKey(const Key('hdr-more'))).dx;
    final newX = t.getCenter(find.byKey(const Key('hdr-new'))).dx;
    expect(moreX, lessThan(newX));
  });
}
