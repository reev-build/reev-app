import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show Icons;
import 'package:reev_design/testing.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

const _cap = Key('cap');

const _p = ProviderItem(
  id: 'p1',
  name: 'Mine',
  status: ProviderStatus.connected,
  baseUrl: 'https://a.example/v1',
  models: ['m1'],
);

/// The direction the advanced row's closed arrow actually paints, from the
/// frame, because the glyph it uses (keyboard_arrow_*) carries no
/// matchTextDirection: the constant says nothing about which way it ends up
/// pointing.
Future<AxisDirection> _paintedArrow(WidgetTester t) async {
  final box =
      t.getRect(find.byKey(const ValueKey('model-advanced-chevron'))).inflate(2);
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
  // Both directions in one test file, on the same row: the pair is the control,
  // since a measurement stuck on one answer fails the other.
  for (final rtl in [false, true]) {
    final name = rtl ? 'ar' : 'en';
    testWidgets('$name: the advanced row arrow points along the reading direction',
        (t) async {
      final c = SettingsController.fixture()..providers = const [_p];
      await pumpAt(
        t,
        RepaintBoundary(
          key: _cap,
          child: settingsApp(
            section: SettingsSectionId.modelProvider,
            controller: c,
            rtl: rtl,
          ),
        ),
        const Size(1200, 2400),
      );
      await t.tap(find.byIcon(Icons.tune).last);
      await t.pumpAndSettle();
      // The row starts collapsed, which is the state the arrow lives in: open,
      // it draws a down arrow and says nothing about reading direction.
      expect(find.byKey(const ValueKey('model-advanced-chevron')), findsOneWidget);
      expect(await _paintedArrow(t), rtl ? AxisDirection.left : AxisDirection.right,
          reason: 'collapsed, the row opens forwards, so the arrow points '
              '${rtl ? 'left' : 'right'} in ${rtl ? 'Arabic' : 'English'}');
    });
  }
}
