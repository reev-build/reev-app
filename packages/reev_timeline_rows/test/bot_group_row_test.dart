// Bot-group rows on screen: the sender label and the topic-history pill.
//
// A row with no bot-group source must render exactly as before - no label, and
// the file chip still shows the file name - because that is every row the app
// renders today; the host does not write the field yet.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/gen/app_localizations_ar.dart';
import 'package:reev_l10n/gen/app_localizations_en.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';

Widget app(Widget child, {bool rtl = false}) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      debugShowCheckedModeBanner: false,
      locale: Locale(rtl ? 'ar' : 'en'),
      localizationsDelegates: ReevL10n.localizationsDelegates,
      supportedLocales: ReevL10n.supportedLocales,
      home: Scaffold(
        body: Directionality(
          textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
          child: child,
        ),
      ),
    );

Map<String, dynamic> _row(Map<String, dynamic> extra) => {
      'rowId': 7,
      'kind': 'userInput',
      'origin': 'realUser',
      'text': 'the message',
      ...extra,
    };

Map<String, dynamic> _source({String senderName = 'Sara'}) => {
      'kind': 'botGroup',
      'provider': 'feishu',
      'botId': 'cli_a1',
      'chatId': 'oc_77',
      'threadId': 'omt_12',
      'senderId': 'ou_9f2c1a',
      'senderName': senderName,
      'messageId': 'om_root',
    };

void main() {
  testWidgets('a plain user row shows no sender label', (tester) async {
    await tester.pumpWidget(app(ReevConversationRowView(row: _row({}))));
    expect(find.textContaining('Feishu'), findsNothing);
    expect(find.text('the message'), findsOneWidget);
  });

  testWidgets('a bot-group row shows the platform and the sender',
      (tester) async {
    await tester.pumpWidget(
        app(ReevConversationRowView(row: _row({'source': _source()}))));
    expect(find.text('Feishu · Sara'), findsOneWidget);
    expect(find.text('the message'), findsOneWidget);
  });

  testWidgets('a sender with no name falls back to the id tail', (tester) async {
    await tester.pumpWidget(app(ReevConversationRowView(
        row: _row({'source': _source(senderName: '')}))));
    expect(find.text('Feishu · 9f2c1a'), findsOneWidget);
  });

  testWidgets('the topic-history attachment reads as a pill with its count',
      (tester) async {
    await tester.pumpWidget(app(ReevConversationRowView(
        row: _row({
      'source': _source(),
      'attachments': [
        {'fileName': 'topic-history.md', 'sourceKind': 'topic-history', 'messageCount': 12},
      ],
    }))));
    expect(find.text('Topic history · 12 messages'), findsOneWidget);
    expect(find.textContaining('topic-history.md'), findsNothing);
  });

  // The Arabic wording is asserted against the generated catalog rather than
  // through a widget: this package's harness has no Material delegate for ar,
  // and the string is the catalog's to own, not the widget's.
  test('the Arabic pill wording comes from the catalog', () {
    expect(ReevL10nAr().chatAttachmentsTopicHistory(3), contains('سجل الموضوع'));
    expect(ReevL10nEn().chatAttachmentsTopicHistory(3), 'Topic history · 3 messages');
  });

  testWidgets('an ordinary file attachment still shows its file name',
      (tester) async {
    await tester.pumpWidget(app(ReevConversationRowView(
        row: _row({
      'source': _source(),
      'attachments': [
        {'filename': 'login.dart'},
      ],
    }))));
    expect(find.textContaining('login.dart'), findsOneWidget);
    expect(find.textContaining('Topic history'), findsNothing);
  });
}
