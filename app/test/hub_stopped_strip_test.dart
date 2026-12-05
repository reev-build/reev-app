// A hub the user stopped must say so, and offer Start - not look like a
// connection that is being retried. Device report: Stop in the notification
// led to the lost strip, four seconds of retries and a silent restart, so Stop
// appeared to do nothing.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/connection_supervisor.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

Widget _wrap(Widget child, {String lang = 'en'}) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: Locale(lang),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      debugShowCheckedModeBanner: false,
      home: Scaffold(body: child),
    );

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('says the hub is stopped and what that costs', (t) async {
    await t.pumpWidget(_wrap(HubStoppedStrip(onStart: () {})));
    await t.pump();
    expect(find.byKey(const Key('hub-stopped-strip')), findsOneWidget);
    expect(find.text('The hub is stopped, so nothing runs until you start it.'),
        findsOneWidget);
    expect(find.text('Start'), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  testWidgets('Start is the one action and it fires', (t) async {
    var starts = 0;
    await t.pumpWidget(_wrap(HubStoppedStrip(onStart: () => starts++)));
    await t.pump();
    await t.tap(find.byKey(const Key('hub-stopped-start')));
    expect(starts, 1);
  });

  testWidgets('Arabic renders with the service wording, not a coined term',
      (t) async {
    await t.pumpWidget(_wrap(HubStoppedStrip(onStart: () {}), lang: 'ar'));
    await t.pump();
    expect(find.text('الخدمة متوقفة، فلن يعمل أي شيء حتى تشغّلها.'),
        findsOneWidget);
    expect(find.text('تشغيل'), findsOneWidget);
    expect(t.takeException(), isNull);
  });
}
