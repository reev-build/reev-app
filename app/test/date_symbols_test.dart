import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:intl/intl.dart';
import 'package:reev_app/l10n/date_symbols.dart';

void main() {
  // KEEP THIS TEST FIRST. It measures intl before anything in this file
  // initializes it: the state the app used to boot into, where every documented
  // date helper in reev_l10n throws on its first call. Without it the next test
  // shows only that a format works, not that initDateSymbols is what made it
  // work, and it would pass just as happily with the call deleted. If this
  // starts failing, something outside this file began initializing intl.
  test('control: intl has no Arabic symbols until something loads them', () {
    expect(
      () => DateFormat('d MMMM y', 'ar').format(DateTime(2026, 12, 2)),
      throwsA(predicate((e) =>
          e.toString().contains('Locale data has not been initialized'))),
    );
  });

  test('initDateSymbols makes both of the app\'s locales formattable', () async {
    await initDateSymbols();
    expect(DateFormat('d MMMM y', 'ar').format(DateTime(2026, 12, 2)),
        '2 ديسمبر 2026');
    expect(DateFormat.jm('ar').format(DateTime(2026, 12, 2, 17, 5)), '5:05 م');
    expect(DateFormat('d MMMM y', 'en').format(DateTime(2026, 12, 2)),
        '2 December 2026');
  });

  // The behaviour above is the app's only if the app calls it, and a widget test
  // that pumps the app cannot see a missing startup line: the test process has
  // whatever the test initialized. This reads the entry point instead, which is
  // what catches the call being dropped.
  test('main() loads the symbols before it builds the app', () {
    final main = File('lib/main.dart').readAsStringSync();
    final init = main.indexOf('await initDateSymbols()');
    final runApp = main.indexOf('runApp(ReevLaunch(');
    expect(init, greaterThan(-1),
        reason: 'main() must await initDateSymbols(): without it every '
            'DateFormat call for a non-en_US locale throws.');
    expect(runApp, greaterThan(-1), reason: 'main() must still build the app');
    expect(init, lessThan(runApp),
        reason: 'the call has to land before runApp, or the first frame can '
            'format a date before the symbols exist.');
  });

  // The other half of that call: it must not be able to take the app down. A
  // throw out of main() means runApp is never called, and the user is left on
  // the native launch window - a solid white item - with no reason and no way
  // forward. Same reason this file reads the entry point: a widget test cannot
  // see a missing try in main().
  test('main() guards its pre-frame work, so a throw cannot skip runApp', () {
    final src = File('lib/main.dart').readAsStringSync();
    final body = src.substring(src.indexOf('Future<void> main() async {'));
    final init = body.indexOf('await initDateSymbols()');
    final runApp = body.indexOf('runApp(ReevLaunch(');
    expect(init, greaterThan(-1));
    expect(runApp, greaterThan(init));
    final guard = body.lastIndexOf('try {', init);
    final caught = body.indexOf('} catch (e) {', init);
    expect(guard, greaterThan(-1),
        reason: 'the symbol load is not inside a try, so a throw escapes main()');
    expect(caught, greaterThan(init),
        reason: 'the try around the symbol load has no catch');
    expect(caught, lessThan(runApp),
        reason: 'the guard has to finish before the frame is built');
  });
}
