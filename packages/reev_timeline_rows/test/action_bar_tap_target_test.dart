// The reply's action bar is drawn at the compact metrics the reference video
// measured (33dp tall, 28.3pt glyph pitch). Both are under the 44pt tap-target
// floor, so each control grows its hit and semantics rect while the visuals stay
// as measured. This fails if that wrapper goes away: the control's own box is
// 28.3x33, which is what a thumb would have to hit.
//
// The rect is asserted directly rather than through iOSTapTargetGuideline: that
// guideline does not flag this bar (it passes with the wrapper removed), so it
// would be a green that proves nothing.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart' hide ReevQuotaBanner;
import 'package:reev_timeline_rows/reev_timeline_rows.dart';

import 'host.dart';

void main() {
  testWidgets('the compact action bar keeps a 44pt target', (t) async {
    final h = t.ensureSemantics();
    await t.pumpWidget(hostApp(
      theme: ReevTheme.zaiLight(),
      home: Scaffold(
        body: ReevMessageActions(
          compact: true,
          copyText: 'the answer',
          onFork: () {},
          onSpeak: () {},
        ),
      ),
    ));
    await t.pump(const Duration(milliseconds: 300));
    expect(t.takeException(), isNull);
    for (final label in ['Copy', 'Fork', 'Read aloud']) {
      final rect = t.getSemantics(find.byTooltip(label)).rect;
      expect(rect.width, greaterThanOrEqualTo(44),
          reason: '$label is ${rect.width}x${rect.height}');
      expect(rect.height, greaterThanOrEqualTo(44),
          reason: '$label is ${rect.width}x${rect.height}');
    }
    h.dispose();
  });
}
