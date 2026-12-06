import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

Widget _host(Widget child, {bool reduceMotion = false}) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      home: Scaffold(
        body: Center(
          child: MediaQuery(
            data: MediaQueryData(disableAnimations: reduceMotion),
            child: child,
          ),
        ),
      ),
    );

/// The scale the child is actually painted at, read off the transform
/// ReevPressScale builds. A press that only changed a widget field would not
/// move this.
///
/// The fixture children are coloured on purpose: ReevPressScale defers hit
/// testing to its child, so an unpainted SizedBox would receive no pointer and
/// every assertion below would silently read 1.0.
double _paintedScale(WidgetTester t, Finder target) {
  final transform = t.widget<Transform>(
    find.descendant(of: find.byType(ReevPressScale), matching: find.byType(Transform)),
  );
  // The x scale, not getMaxScaleOnAxis: Transform.scale builds a diagonal
  // (s, s, 1) matrix, whose largest axis is the untouched z.
  return transform.transform.storage[0];
}

void main() {
  testWidgets('a held pointer scales the child to 0.95 and release restores 1',
      (t) async {
    await t.pumpWidget(_host(
      ReevPressScale(
        child: Container(key: const Key('target'), width: 48, height: 48, color: const Color(0xFF00FF00)),
      ),
    ));
    final target = find.byKey(const Key('target'));
    expect(_paintedScale(t, target), 1.0);

    final g = await t.startGesture(t.getCenter(target));
    await t.pump();
    expect(_paintedScale(t, target), closeTo(0.95, 0.001));

    await g.up();
    await t.pump();
    expect(_paintedScale(t, target), closeTo(1.0, 0.001));
  });

  testWidgets('a cancelled gesture restores the scale', (t) async {
    await t.pumpWidget(_host(
      ReevPressScale(
        child: Container(key: const Key('target'), width: 48, height: 48, color: const Color(0xFF00FF00)),
      ),
    ));
    final target = find.byKey(const Key('target'));
    final g = await t.startGesture(t.getCenter(target));
    await t.pump();
    expect(_paintedScale(t, target), closeTo(0.95, 0.001));
    await g.cancel();
    await t.pump();
    expect(_paintedScale(t, target), closeTo(1.0, 0.001));
  });

  testWidgets('an animated press takes the duration to arrive', (t) async {
    await t.pumpWidget(_host(
      ReevPressScale(
        duration: const Duration(milliseconds: 120),
        pressedScale: 0.90,
        child: Container(key: const Key('target'), width: 48, height: 48, color: const Color(0xFF00FF00)),
      ),
    ));
    final target = find.byKey(const Key('target'));
    final g = await t.startGesture(t.getCenter(target));
    await t.pump(); // builds the AnimatedScale at its start value
    await t.pump(const Duration(milliseconds: 60)); // part-way through
    final mid = _paintedScale(t, target);
    expect(mid, lessThan(1.0));
    expect(mid, greaterThan(0.90));
    await t.pump(const Duration(milliseconds: 200));
    expect(_paintedScale(t, target), closeTo(0.90, 0.001));
    await g.up();
    await t.pump();
    await t.pump(const Duration(milliseconds: 200));
    expect(_paintedScale(t, target), closeTo(1.0, 0.001));
  });

  testWidgets('reduced motion keeps the press and drops the transition',
      (t) async {
    await t.pumpWidget(_host(
      ReevPressScale(
        duration: const Duration(milliseconds: 120),
        child: Container(key: const Key('target'), width: 48, height: 48, color: const Color(0xFF00FF00)),
      ),
      reduceMotion: true,
    ));
    final target = find.byKey(const Key('target'));
    final g = await t.startGesture(t.getCenter(target));
    await t.pump();
    expect(_paintedScale(t, target), closeTo(0.95, 0.001));
    await g.up();
    await t.pump();
    expect(_paintedScale(t, target), closeTo(1.0, 0.001));
  });

  testWidgets('a disabled target does not scale', (t) async {
    await t.pumpWidget(_host(
      ReevPressScale(
        enabled: false,
        child: Container(key: const Key('target'), width: 48, height: 48, color: const Color(0xFF00FF00)),
      ),
    ));
    final target = find.byKey(const Key('target'));
    final g = await t.startGesture(t.getCenter(target));
    await t.pump();
    expect(_paintedScale(t, target), closeTo(1.0, 0.001));
    await g.up();
  });
}
