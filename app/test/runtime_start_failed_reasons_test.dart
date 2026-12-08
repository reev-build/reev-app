import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show MaterialApp, Scaffold;
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/runtime_channel.dart' show HubStartFailure;
import 'package:reev_app/shell/runtime_start_failed.dart';
import 'package:reev_design/testing.dart';

/// The failure panel must never show a wire message as the reason. The raw
/// diagnostic is kept, because it is what a bug report needs, but it lives
/// behind a tap and the sentence above it comes from the kind.
const _raw = 'hub start failed: the runtime channel did not answer within 20s';

/// Arabic sentences, one per kind. Written out rather than read from the
/// generated class, so a wrong mapping cannot pass by comparing a string with
/// itself.
const _arByKind = {
  HubStartFailure.timedOut: 'لم يستجب المحرك المحلي في الوقت المتوقع.',
  HubStartFailure.failed: 'أبلغ المحرك المحلي عن خطأ أثناء التشغيل.',
  HubStartFailure.platform: 'رفض أندرويد تشغيل المحرك المحلي.',
  HubStartFailure.pluginMissing: 'هذه النسخة لا تحتوي على محرك محلي لتشغيله.',
  null: 'حدث ما منع تشغيل المحرك المحلي.',
};

Widget _panel(HubStartFailure? kind, Locale locale, {String raw = _raw}) =>
    MaterialApp(
      locale: locale,
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      home: Scaffold(
        body: RuntimeStartFailedPanel(
          reason: raw,
          failure: kind,
          onRetry: () {},
          onReset: () async {},
        ),
      ),
    );

/// Every string the panel draws right now.
List<String> _drawn(WidgetTester t) => [
      for (final e in find.byType(Text).evaluate())
        if ((e.widget as Text).data != null) (e.widget as Text).data!,
    ];

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('each kind draws its own Arabic sentence, and no Latin body text',
      (t) async {
    for (final entry in _arByKind.entries) {
      await t.pumpWidget(_panel(entry.key, const Locale('ar')));
      await t.pump();

      expect(find.text(entry.value), findsOneWidget,
          reason: 'kind ${entry.key} draws its own sentence');
      final body = _drawn(t);
      expect(body.where((s) => RegExp('[A-Za-z]').hasMatch(s)), isEmpty,
          reason: 'nothing Latin in the body for kind ${entry.key}: $body');
      expect(find.byKey(const Key('runtime-start-reason')), findsNothing,
          reason: 'the raw text is behind the disclosure');
    }
  });

  testWidgets('the raw diagnostic is one tap away and then readable', (t) async {
    await t.pumpWidget(_panel(HubStartFailure.timedOut, const Locale('ar')));
    await t.pump();

    await t.tap(find.byKey(const Key('runtime-details-toggle')));
    await t.pump();

    expect(find.byKey(const Key('runtime-start-reason')), findsOneWidget);
    expect(find.text(_raw), findsOneWidget, reason: 'the diagnostic is kept');
  });

  testWidgets('a kind with no sentence of its own falls back to the generic one',
      (t) async {
    // No kind recorded: the FFI path and any caller that only had a string.
    await t.pumpWidget(_panel(null, const Locale('en')));
    await t.pump();

    expect(find.text('Something stopped the local engine from starting.'),
        findsOneWidget);
    expect(find.textContaining('did not answer'), findsNothing,
        reason: 'the wire message is not the message');
  });
}
