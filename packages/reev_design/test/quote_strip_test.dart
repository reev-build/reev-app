import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

void main() {
  testWidgets('a quote chip removes itself and reports which one', (t) async {
    final removed = <String>[];
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Scaffold(
        body: ReevQuoteStrip(
          removeLabelFor: (name) => 'Remove $name',
          onRemove: (q) => removed.add(q.id),
          quotes: const [
            ReevQuote(id: 'q1', label: 'the refresh token was stale'),
            ReevQuote(id: 'q2', label: 'another passage'),
          ],
        ),
      ),
    ));
    expect(find.text('the refresh token was stale'), findsOneWidget);
    await t.tap(find.byKey(const ValueKey('quote-remove-q2')));
    expect(removed, ['q2']);
  });

  testWidgets('no quotes draws nothing', (t) async {
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Scaffold(
        body: ReevQuoteStrip(onRemove: (_) {}, quotes: const []),
      ),
    ));
    expect(find.byType(IconButton), findsNothing);
  });
}
