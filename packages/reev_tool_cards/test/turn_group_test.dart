import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'support/strings.dart';

void main() {
  test('formatWorkDuration matches workDuration.ts', () {
    expect(formatWorkDuration(const Duration(milliseconds: 200)), '1 s');
    expect(formatWorkDuration(const Duration(seconds: 102)), '1 m 42 s');
    expect(formatWorkDuration(const Duration(minutes: 63)), '1 h 3 m');
    expect(formatWorkDuration(const Duration(seconds: 3600 + 62 * 1 + 5)), '1 h 1 m');
    expect(formatWorkDuration(const Duration(hours: 2)), '2 h');
  });
  testWidgets('Worked for 1s header collapses/expands body', (t) async {
    await t.pumpWidget(MaterialApp(
        theme: ReevTheme.zaiLight(),
        home: const Scaffold(
            body: TurnGroupHeader(
                l10n: const ToolStrings('en'),
                state: TurnState.worked,
                duration: Duration(seconds: 1),
                child: Text('inner')))));
    expect(find.textContaining('Worked for 1 s'), findsOneWidget);
    expect(find.text('inner'), findsNothing);
    await t.tap(find.textContaining('Worked for 1 s'));
    await t.pumpAndSettle();
    expect(find.text('inner'), findsOneWidget);
    await expectLater(find.byType(Scaffold), matchesGoldenFile('goldens/turn_header_open.png'));
  });
}
