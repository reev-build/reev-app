import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart' hide ReevQuotaBanner;
import 'package:reev_timeline_rows/reev_timeline_rows.dart';
import 'host.dart';

/// Reference: ConversationRowView.tsx:1793-1798 @82a618d4 renders
/// `worktreeCreated` as WorktreeCreatedMarker (not a divider), and
/// WorktreeOutputBlock.tsx draws a collapsed button with
/// git.managedWorktree.created.title plus a chevron when there is output,
/// expanding to the git output. Our projection used to drop the marker.
const _output = 'HEAD is now at 9e6d2f7\nPreparing worktree\n';

RowMap _row(String output) => {
      'rowId': 4,
      'kind': 'timelineMarker',
      'lane': 'assistantWork',
      'marker': {
        'type': 'worktreeCreated',
        'path': '/workspace/worktrees/3f2a/source',
        'sha': '9e6d2f72d4',
        'ref': 'origin/main',
        'output': output,
      },
    };

Widget app(Widget child, {bool rtl = false}) => hostApp(
      theme: ReevTheme.zaiLight(),
      locale: Locale(rtl ? 'ar' : 'en'),
      builder: (context, c) => Directionality(
        textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
        child: c!,
      ),
      home: Scaffold(body: child),
    );

void main() {
  testWidgets('the created-worktree row is visible and starts collapsed', (t) async {
    await t.pumpWidget(app(ReevConversationRowView(row: _row(_output))));
    expect(find.byKey(const Key('worktree-created-marker')), findsOneWidget);
    expect(find.text('Worktree created'), findsOneWidget);
    expect(find.byKey(const Key('worktree-created-output')), findsNothing);
    expect(find.textContaining('HEAD is now at'), findsNothing);
  });

  testWidgets('tapping the row shows the git output', (t) async {
    await t.pumpWidget(app(ReevConversationRowView(row: _row(_output))));
    await t.tap(find.text('Worktree created'));
    await t.pump();
    expect(find.byKey(const Key('worktree-created-output')), findsOneWidget);
    expect(find.text(_output), findsOneWidget);
    await t.tap(find.text('Worktree created'));
    await t.pump();
    expect(find.byKey(const Key('worktree-created-output')), findsNothing);
  });

  testWidgets('an empty output is not expandable', (t) async {
    await t.pumpWidget(app(ReevConversationRowView(row: _row('   '))));
    expect(find.text('Worktree created'), findsOneWidget);
    await t.tap(find.text('Worktree created'));
    await t.pump();
    expect(find.byKey(const Key('worktree-created-output')), findsNothing);
  });

  testWidgets('the row reads in the app language', (t) async {
    await t.pumpWidget(app(ReevConversationRowView(row: _row(_output)), rtl: true));
    expect(find.text('تم إنشاء شجرة العمل'), findsOneWidget);
  });
}
