import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

void main() {
  test('formatWorkDuration matches workDuration.ts', () {
    expect(formatWorkDuration(const Duration(milliseconds: 200)), '1 s');
    expect(formatWorkDuration(const Duration(seconds: 102)), '1 m 42 s');
    expect(formatWorkDuration(const Duration(minutes: 63)), '1 h 3 m');
    expect(formatWorkDuration(const Duration(seconds: 3600 + 62 * 1 + 5)), '1 h 1 m');
    expect(formatWorkDuration(const Duration(hours: 2)), '2 h');
  });
  for (final ar in [false, true])
    testWidgets('Worked header collapses/expands body ${ar ? 'ar' : 'en'}', (t) async {
      final word = ar ? 'عمل لمدة' : 'Worked for';
      await t.pumpWidget(MaterialApp(
          debugShowCheckedModeBanner: false,
          theme: ReevTheme.zaiLight(),
          home: Directionality(
              textDirection: ar ? TextDirection.rtl : TextDirection.ltr,
              child: Scaffold(
                  body: TurnGroupHeader(
                      state: TurnState.worked,
                      duration: const Duration(seconds: 1),
                      l10n: ToolStrings(ar ? 'ar' : 'en'),
                      barTitle: ar ? 'قراءة main.dart' : 'Read main.dart',
                      child: const Text('inner'))))));
      expect(find.textContaining(word), findsWidgets);
      expect(find.text('inner'), findsNothing);
      await t.tap(find.textContaining(word).first);
      await t.pumpAndSettle();
      expect(find.text('inner'), findsOneWidget);
      await expectLater(find.byType(Scaffold),
          matchesGoldenFile('goldens/turn_header_open_${ar ? 'ar' : 'en'}.png'));
    });
}
