import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

void main() {
  group('ReevAttachmentStrip compact', () {
    testWidgets('44dp strip scrolls sideways; remove fires; failed live', (
      t,
    ) async {
      final h = t.ensureSemantics();
      var removed = 0;
      final atts = [
        for (var i = 0; i < 12; i++)
          ReevAttachment(id: '$i', name: 'file$i.txt'),
        const ReevAttachment(id: 'x', name: 'big.zip', failed: true),
      ];
      await t.pumpWidget(
        MaterialApp(
          theme: ReevTheme.zaiDark(),
          home: Scaffold(
            body: Center(
              child: ReevAttachmentStrip(
                attachments: atts,
                onRemove: (_) => removed++,
                removeLabel: 'Remove',
                failedLabel: 'upload failed',
                compact: true,
              ),
            ),
          ),
        ),
      );
      // Fixed 44dp height no matter how many attachments.
      expect(t.getSize(find.byType(ReevAttachmentStrip)).height, 44);
      // Sideways scroll: the last items are not built until dragged over.
      expect(find.text('file11.txt'), findsNothing);
      await t.drag(find.byType(ListView), const Offset(-1600, 0));
      await t.pumpAndSettle();
      expect(find.text('file11.txt'), findsOneWidget);
      // Failure is exposed as a live region with the reason, not color only.
      final failed = t.widget<Semantics>(
        find.byWidgetPredicate(
          (w) => w is Semantics && w.properties.liveRegion == true,
        ),
      );
      expect(failed.properties.label, contains('big.zip'));
      expect(failed.properties.label, contains('upload failed'));
      // Remove control is a labeled, activatable button and fires.
      expect(
        find.byWidgetPredicate(
          (w) =>
              w is Semantics &&
              w.properties.button == true &&
              w.properties.label == 'Remove big.zip',
        ),
        findsOneWidget,
      );
      await t.tap(find.byIcon(Icons.close).last);
      expect(removed, 1);
      h.dispose();
    });
  });
}
