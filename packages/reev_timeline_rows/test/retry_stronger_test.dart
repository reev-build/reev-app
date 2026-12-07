import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart' hide ReevQuotaBanner;
import 'package:reev_timeline_rows/reev_timeline_rows.dart';
import 'host.dart';

/// Row 78: retry with a stronger model. The reference draws it in the reply's
/// own complete-only action bar (ConversationAssistantTextActions `onRetry`,
/// v4/ConversationRowView.tsx:1726 @82a618d4). Ours never drew it at all: the
/// target came from AssistantTextRow.timeLabel, which nothing in production
/// sets. These tests fail if the entry goes missing again, and if it shows up
/// on a reply that is still streaming or that the host did not pick.
Widget app(Widget child) => hostApp(
      theme: ReevTheme.zaiLight(),
      locale: const Locale('en'),
      home: Scaffold(body: child),
    );

Map<String, Object?> reply(String state) =>
    {'rowId': 7, 'kind': 'assistantText', 'text': 'the answer', 'state': state};

void main() {
  testWidgets('a complete reply offers retry with a stronger model',
      (t) async {
    final asked = <int>[];
    await t.pumpWidget(app(ReevConversationRowView(
      row: reply('complete'),
      retryStrongerRowId: 7,
      onRetryStrongerAssistant: asked.add,
    )));
    expect(find.byKey(const ValueKey('message-retry-stronger')), findsOneWidget);
    await t.tap(find.byKey(const ValueKey('message-retry-stronger')));
    expect(asked, [7], reason: 'the tap names the row it retries');
  });

  testWidgets('a streaming reply offers no retry', (t) async {
    await t.pumpWidget(app(ReevConversationRowView(
      row: reply('streaming'),
      retryStrongerRowId: 7,
      onRetryStrongerAssistant: (_) {},
    )));
    expect(find.byKey(const ValueKey('message-retry-stronger')), findsNothing);
  });

  testWidgets('a reply the host did not pick offers no retry', (t) async {
    await t.pumpWidget(app(ReevConversationRowView(
      row: reply('complete'),
      retryStrongerRowId: 9,
      onRetryStrongerAssistant: (_) {},
    )));
    expect(find.byKey(const ValueKey('message-retry-stronger')), findsNothing);
  });

  testWidgets('a host that supplies no retry gets none', (t) async {
    await t.pumpWidget(app(ReevConversationRowView(row: reply('complete'))));
    expect(find.byKey(const ValueKey('message-retry-stronger')), findsNothing);
  });
}
