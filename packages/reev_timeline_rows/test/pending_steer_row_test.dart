// A steer waiting to be consumed renders as its own timeline row with a
// status label (reference: ConversationPendingGuideList - one row per pending
// item, never derived from a count). The row is proven here against fixture
// items because the engine does not carry the queue's items yet; when it
// does, the hookup is the row source and nothing in this file.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';
import 'host.dart';

Map<String, Object?> pendingRow({String label = ''}) => {
      'rowId': 1,
      'kind': 'userInput',
      'text': 'use postgres, not sqlite',
      'origin': 'realUser',
      'steerPending': true,
      if (label.isNotEmpty) 'steerPendingLabel': label,
    };

Widget host(Widget child, Locale locale) => hostApp(
      theme: ReevTheme.zaiDark(),
      locale: locale,
      home: Scaffold(body: SingleChildScrollView(child: child)),
    );

void main() {
  testWidgets('en: a pending steer shows the waiting label in a pill',
      (t) async {
    await t.pumpWidget(host(
        ReevUserInputRow(view: UserInputView(pendingRow())),
        const Locale('en')));
    expect(find.text('use postgres, not sqlite'), findsOneWidget);
    expect(find.text('Waiting to steer the current run…'), findsOneWidget);
    final pill = find.byKey(const Key('steer-pending-pill'));
    expect(pill, findsOneWidget);
    // A pill, not a bare tag: it has its own decorated surface.
    final box = t.widget<Container>(pill);
    expect(box.decoration, isA<BoxDecoration>());
  });

  testWidgets('ar: the label comes from the catalog, in Arabic', (t) async {
    await t.pumpWidget(host(
        ReevUserInputRow(view: UserInputView(pendingRow())),
        const Locale('ar')));
    expect(find.text('بانتظار توجيه الجولة الحالية…'), findsOneWidget);
    expect(find.byKey(const Key('steer-pending-pill')), findsOneWidget);
  });

  testWidgets('a consumed steer is the guided tag, not the pending pill',
      (t) async {
    await t.pumpWidget(host(
        ReevUserInputRow(
            view: UserInputView({
          'rowId': 2,
          'kind': 'userInput',
          'text': 'use postgres, not sqlite',
          'origin': 'realUser',
          'guided': true,
        })),
        const Locale('en')));
    // Consumed: the small "Guided" tag, and no pending pill at all.
    expect(find.text('Guided'), findsOneWidget);
    expect(find.byKey(const Key('steer-pending-pill')), findsNothing);
    expect(find.text('Waiting to steer the current run…'), findsNothing);
  });
}
