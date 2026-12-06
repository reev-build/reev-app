import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// The project header with one project, so the host tag is the only variable.
Widget _app(TextDirection dir, String tag) => MaterialApp(
  theme: ReevTheme.zaiDark(),
  debugShowCheckedModeBanner: false,
  builder: (c, child) => Directionality(textDirection: dir, child: child!),
  home: Scaffold(
    body: SizedBox(
      width: 300,
      child: ReevSidebarGroupedList(
        projects: [
          ReevSidebarProjectData(
            id: 'p1',
            name: 'otlobx-backend',
            hostTag: tag,
            tasks: const [],
          ),
        ],
        collapsedProjectIds: const {},
        onNewChat: (_) {},
        onMore: (_) {},
        newChatLabel: 'New chat',
        moreLabel: 'More',
        projectsLabel: 'Projects',
        chatsLabel: 'Chats',
        looseTasks: const [],
      ),
    ),
  ),
);

void main() {
  // A host tag is a machine name, usually Latin, and its ellipsis has to fall
  // at the end of the word. Inheriting the header's RTL put it at the start
  // ("...work-m"), which reads as a different name.
  testWidgets('a Latin host tag keeps LTR in an RTL header', (t) async {
    await t.pumpWidget(_app(TextDirection.rtl, 'work-mac'));
    expect(t.widget<Text>(find.text('work-mac')).textDirection, TextDirection.ltr);
  });

  testWidgets('a Latin host tag stays LTR in an LTR header', (t) async {
    await t.pumpWidget(_app(TextDirection.ltr, 'work-mac'));
    expect(t.widget<Text>(find.text('work-mac')).textDirection, TextDirection.ltr);
  });

  testWidgets('an Arabic host tag follows its own direction', (t) async {
    await t.pumpWidget(_app(TextDirection.rtl, 'خادم'));
    expect(t.widget<Text>(find.text('خادم')).textDirection, TextDirection.rtl);
  });
}
