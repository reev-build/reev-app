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

  testWidgets('the shape follows the given now, on two different todays',
      (t) async {
    // The date boundary is the failure a later gate run cannot catch: a clock
    // pinned to today looks stable all evening and reds the next morning, when
    // the same instant stops being "today". Two nows over one instant is the
    // cheap way to hold that boundary still.
    //
    // The first test in this file compares parts because CLDR separates the time
    // from the period with a narrow no-break space in some locales. This one is
    // stricter on purpose: it normalises that separator on both sides and then
    // compares the label whole, so a wrong hour, a missing period or a leading
    // zero still fails. A contains() check would pass on "9:33 XPM", which reads
    // as coverage without being any.
    const en = Locale('en');
    final at = DateTime(2026, 1, 1, 21, 33);
    final sameDay = await _label(t, en, at: at, now: at.add(const Duration(minutes: 5)));
    final nextDay = await _label(t, en, at: at, now: at.add(const Duration(days: 1)));
    final nextYear = await _label(t, en, at: at, now: at.add(const Duration(days: 400)));
    expect(_plain(sameDay!), _plain('9:33 PM'));
    expect(_plain(nextDay!), contains('Yesterday'));
    expect(nextYear, isNot(equals(nextDay)),
        reason: 'a date more than a year back is not yesterday');
  });
}

/// U+202F (narrow no-break space) and U+00A0 (no-break space) both separate a
/// time from its period in CLDR. The label is compared whole, so the separator
/// is normalised on both sides rather than skipped: dropping the byte, keeping
/// every other character exact.
String _plain(String s) =>
    s.replaceAll('\u202F', ' ').replaceAll('\u00A0', ' ');
