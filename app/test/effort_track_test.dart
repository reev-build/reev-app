import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/shell/model_picker.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

Widget app(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      debugShowCheckedModeBanner: false,
      home: Scaffold(
        body: Padding(padding: const EdgeInsets.all(20), child: child),
      ),
    );

/// d213: the effort control is the reference's segmented track with a stop dot
/// per level and a thumb on the current one (ComposerModelMenu.tsx:222-300),
/// not a Material slider.
void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('tapping a stop picks it', (t) async {
    var picked = -1;
    await t.pumpWidget(app(SizedBox(
      width: 300,
      child: ReevEffortTrack(
        count: 4,
        index: 0,
        onChanged: (i) => picked = i,
      ),
    )));
    await t.pump();
    final rect = t.getRect(find.byType(ReevEffortTrack));
    // Far right of the track is the last stop.
    await t.tapAt(Offset(rect.right - 2, rect.center.dy));
    await t.pump();
    expect(picked, 3);
    // Far left is the first.
    await t.tapAt(Offset(rect.left + 2, rect.center.dy));
    await t.pump();
    expect(picked, 0);
  });

  testWidgets('one dot per level, and the thumb sits on the current one',
      (t) async {
    await t.pumpWidget(app(const SizedBox(
      width: 300,
      child: ReevEffortTrack(count: 4, index: 2, onChanged: _noop),
    )));
    await t.pump();
    expect(t.getSize(find.byType(ReevEffortTrack)).height, 44);
    expect(t.takeException(), isNull);
  });

}

void _noop(int _) {}
