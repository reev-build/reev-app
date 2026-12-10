// A tool row's status pill reads its word from the string table, and the table
// falls back to the id (strings.dart:21). So a status the wire really emits but
// the table does not carry puts "chat.row.tool.status.awaitingApproval" on the
// pill where a person should read a state. awaitingApproval is emitted at
// backend/crates/reev-protocol/src/v4_bridge.rs:288 and treated as a waiting
// state at app/lib/screens/state_session_controller.dart:2592.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';
import 'host.dart';

Widget app(Widget child, {bool rtl = false}) => hostApp(
      theme: ReevTheme.zaiLight(),
      locale: Locale(rtl ? 'ar' : 'en'),
      builder: (context, c) => MediaQuery(
        data: MediaQuery.of(context).copyWith(disableAnimations: true),
        child: Directionality(
          textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
          child: c!,
        ),
      ),
      home: Scaffold(
        body: Align(
          alignment: Alignment.topCenter,
          child: SizedBox(width: 390, child: SingleChildScrollView(child: child)),
        ),
      ),
    );

RowMap row(String status) => {
      'rowId': 7,
      'kind': 'toolCall',
      'toolName': 'WebFetch',
      'toolCallId': 'c1',
      'status': status,
    };

Future<void> pumpRow(WidgetTester t, String status, {bool rtl = false}) async {
  await t.pumpWidget(app(ReevToolCallRow(view: ToolCallView(row(status))), rtl: rtl));
  await t.pump();
}

void main() {
  testWidgets('awaitingApproval reads as a state in English', (t) async {
    await pumpRow(t, 'awaitingApproval');
    expect(find.text('Awaiting approval'), findsOneWidget);
    expect(find.textContaining('chat.row.tool.status'), findsNothing);
  });

  testWidgets('awaitingApproval reads as a state in Arabic', (t) async {
    await pumpRow(t, 'awaitingApproval', rtl: true);
    expect(find.text('بانتظار الموافقة'), findsOneWidget);
    expect(find.textContaining('chat.row.tool.status'), findsNothing);
  });

  // The control: the fallback this row exists for is real, and this test can
  // see it. Without this, a green awaitingApproval case cannot be told apart
  // from a row that never consults the table at all.
  testWidgets('a status the table does not carry draws its key', (t) async {
    await pumpRow(t, 'someUnlistedStatus');
    expect(find.textContaining('chat.row.tool.status.someUnlistedStatus'), findsOneWidget);
  });

  // pendingApproval was already covered; pinned here so the two waiting states
  // cannot drift apart again without a red test.
  testWidgets('pendingApproval keeps its own word', (t) async {
    await pumpRow(t, 'pendingApproval');
    expect(find.text('Needs approval'), findsOneWidget);
  });
}
