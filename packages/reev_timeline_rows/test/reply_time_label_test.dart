// The reply timestamp follows the reader's clock, not a hard-coded 12-hour one.
//
// Reference: v4/messageTimeLabel.ts `resolveHourDigits` reads the locale's hour
// cycle from Intl.DateTimeFormat and pads the hour only where the locale uses a
// 24-hour clock (h11/h12 -> numeric, everything else -> 2-digit). Forcing a
// 12-hour clock printed "2:05 PM" to every reader, including the ones whose
// locale says "14:05".
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';

/// The label replyTimeLabel renders for [at], in [locale], with [now] fixed so
/// the test does not depend on the wall clock. Read out of a built context, so
/// this is the string the row would actually draw.
Future<String?> _label(WidgetTester t, Locale locale,
    {required DateTime at, required DateTime now}) async {
  String? out;
  await t.pumpWidget(MaterialApp(
    locale: locale,
    supportedLocales: const [Locale('en'), Locale('de'), Locale('ar')],
    localizationsDelegates: const [...GlobalMaterialLocalizations.delegates],
    home: Builder(builder: (ctx) {
      out = replyTimeLabel(ctx, at.millisecondsSinceEpoch, now: now);
      return const SizedBox.shrink();
    }),
  ));
  return out;
}

void main() {
  final now = DateTime(2026, 12, 8, 18, 0);
  final at = DateTime(2026, 12, 8, 14, 5);

  testWidgets('a 12-hour locale reads 2:05 PM', (t) async {
    // CLDR separates the time from the period with a narrow no-break space in
    // some locales, so compare the parts rather than the exact spacing.
    final en = await _label(t, const Locale('en'), at: at, now: now);
    expect(en, contains('2:05'));
    expect(en, contains('PM'));
    expect(en, isNot(contains('14:05')));
  });

  testWidgets('a 24-hour locale reads 14:05', (t) async {
    expect(await _label(t, const Locale('de'), at: at, now: now), '14:05');
  });

  testWidgets('yesterday keeps its word and the locale clock', (t) async {
    final y = DateTime(2026, 12, 7, 14, 5);
    final de = await _label(t, const Locale('de'), at: y, now: now);
    expect(de, contains('14:05'));
    expect(de, isNot(contains('PM')));
  });
}
