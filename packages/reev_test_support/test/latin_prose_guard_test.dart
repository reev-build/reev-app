import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_test_support/testing.dart';

Widget _app(TextDirection dir, Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      home: Directionality(
        textDirection: dir,
        child: Scaffold(body: child),
      ),
    );

// The guard's own control. It exists to catch our prose drawn in English on an
// Arabic surface, so it must pass an Arabic frame, refuse an English one, and
// let the data that is meant to stay Latin through when it is named.
void main() {
  testWidgets('an Arabic frame passes', (t) async {
    await t.pumpWidget(_app(TextDirection.rtl, const Text('الإعدادات')));
    expectNoLatinProse(t, subject: find.byType(Scaffold));
  });

  testWidgets('English prose on an Arabic frame is refused', (t) async {
    await t.pumpWidget(_app(TextDirection.rtl, const Text('Settings')));
    expect(
      () => expectNoLatinProse(t, subject: find.byType(Scaffold)),
      throwsA(isA<TestFailure>()),
    );
  });

  testWidgets('a tool name is data, not prose, when it is on the allowlist',
      (t) async {
    await t.pumpWidget(_app(
        TextDirection.rtl, const Text('قراءة README.md بـ Read')));
    expectNoLatinProse(t,
        subject: find.byType(Scaffold), allow: const {'Read', 'README', 'md'});
    expect(
      () => expectNoLatinProse(t, subject: find.byType(Scaffold)),
      throwsA(isA<TestFailure>()),
      reason: 'without the allowlist the same frame is refused, so the '
          'allowlist is what let it through',
    );
  });
}
