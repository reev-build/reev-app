import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_test_support/testing.dart';

Widget _app(TextDirection dir, String text) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      home: Directionality(
        textDirection: dir,
        child: Scaffold(body: Text(text)),
      ),
    );

// The guard exists because a master cut from a run that fell back to English
// compares equal to itself. These three cases are the guard's own control: it
// must pass the Arabic render, and refuse both an English layout and an English
// string, or it would bless exactly the masters it is there to catch.
void main() {
  testWidgets('an Arabic render passes', (t) async {
    await t.pumpWidget(_app(TextDirection.rtl, 'الإعدادات'));
    expectArabicRender(t, subject: find.byType(Scaffold), text: 'الإعدادات');
  });

  testWidgets('an English layout is refused', (t) async {
    await t.pumpWidget(_app(TextDirection.ltr, 'الإعدادات'));
    expect(
      () => expectArabicRender(t,
          subject: find.byType(Scaffold), text: 'الإعدادات'),
      throwsA(isA<TestFailure>()),
      reason: 'the string is there, so only the direction assertion can refuse '
          'this, which is what a picture of the English layout looks like',
    );
  });

  testWidgets('an English string is refused on an Arabic layout', (t) async {
    await t.pumpWidget(_app(TextDirection.rtl, 'Settings'));
    expect(
      () => expectArabicRender(t,
          subject: find.byType(Scaffold), text: 'Settings'),
      throwsA(isA<TestFailure>()),
      reason: 'an English string proves nothing about the Arabic render',
    );
  });
}
