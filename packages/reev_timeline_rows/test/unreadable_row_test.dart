import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart' hide ReevQuotaBanner;
import 'package:reev_timeline_rows/reev_timeline_rows.dart';
import 'host.dart';

/// Reference: ConversationRowView.tsx:2116-2127 @82a618d4 dispatches
/// `case "unreadable": return <UnreadableRowView row={row} />`, and that view
/// (:258-281) draws a bordered line with an info icon and
/// conversation.row.unreadable. Returning null there was rejected on purpose:
/// a silent skip reads as a lost message.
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
  testWidgets('a row this build cannot read draws the card instead of a gap', (t) async {
    await t.pumpWidget(app(ReevConversationRowView(row: {'rowId': 7, 'kind': 'unreadable'})));
    expect(find.byKey(const Key('unreadable-row')), findsOneWidget);
    expect(find.text('This message requires a newer version of REEV'), findsOneWidget);
    expect(find.byIcon(Icons.info_outline), findsOneWidget);
  });

  testWidgets('the card reads in the app language', (t) async {
    await t.pumpWidget(app(ReevConversationRowView(row: {'rowId': 7, 'kind': 'unreadable'}), rtl: true));
    expect(find.text('هذه الرسالة تحتاج إصدارًا أحدث من REEV'), findsOneWidget);
  });

  testWidgets('the kind is one the dispatch declares', (t) async {
    expect(ReevConversationRowView.kinds, contains('unreadable'));
  });
}
