import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

const _cap = Key('cap');

Widget _app(TextDirection dir, {required bool expanded}) => RepaintBoundary(
      key: _cap,
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        debugShowCheckedModeBanner: false,
        home: Directionality(
          textDirection: dir,
          child: Scaffold(
            backgroundColor: const Color(0xFF111111),
            body: Center(
              child: SizedBox(
                width: 300,
                child: ReevSidebarProjectHeader(
                  name: dir == TextDirection.rtl ? 'تطبيق ريف' : 'reev-app',
                  count: 2,
                  expanded: expanded,
                  onToggle: () {},
                ),
              ),
            ),
          ),
        ),
      ),
    );

/// The direction the header's chevron actually paints, from the settled frame.
Future<AxisDirection> _paintedChevron(WidgetTester t) async {
  final icon = find.descendant(
      of: find.byType(AnimatedRotation), matching: find.byType(Icon));
  final box = t.getRect(icon).inflate(2);
  final boundary = t.renderObject<RenderRepaintBoundary>(find.byKey(_cap));
  late ByteData frame;
  late int width;
  await t.runAsync(() async {
    final image = await boundary.toImage();
    frame = (await image.toByteData(format: ui.ImageByteFormat.rawRgba))!;
    width = image.width;
  });
  return glyphPointsIn(frame, width, box);
}

void main() {
  // Both directions in one file, settled frames only: the pair is the control on
  // the measurement, and the animation is never what is measured. The glyph is a
  // down chevron, which is symmetric, so the turn sign is the whole of the
  // behaviour here and a fixed sign points it the same way in both directions.
  for (final dir in TextDirection.values) {
    final ar = dir == TextDirection.rtl;
    testWidgets(
        '${ar ? 'ar' : 'en'}: a collapsed project header points along the reading direction',
        (t) async {
      await t.pumpWidget(_app(dir, expanded: false));
      await t.pump(const Duration(milliseconds: 400));
      expect(await _paintedChevron(t),
          ar ? AxisDirection.left : AxisDirection.right,
          reason: 'closed, the header opens forwards, so the chevron points '
              '${ar ? 'left' : 'right'} in ${ar ? 'Arabic' : 'English'}');
    });
  }
}
