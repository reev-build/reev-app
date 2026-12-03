import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/page_transitions.dart';

void main() {
  for (final rtl in [false, true]) {
    testWidgets('page change slides in ${rtl ? 'RTL' : 'LTR'} (shell route)',
        (t) async {
      final router = GoRouter(
        routes: [
          ShellRoute(
            builder: (c, s, child) => Stack(children: [Positioned.fill(child: child)]),
            routes: [
              slideRoute(path: '/', builder: (c, s) => const Text('A', key: Key('a'))),
              slideRoute(path: '/b', builder: (c, s) => const Text('B', key: Key('b'))),
            ],
          ),
        ],
      );
      await t.pumpWidget(MaterialApp.router(
                                routerConfig: router,
        builder: (c, child) => Directionality(
          textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
          child: child!,
        ),
      ));
      await t.pumpAndSettle();
      router.go('/b');
      await t.pump();
      await t.pump(const Duration(milliseconds: 100));
      final x = t.getTopLeft(find.byKey(const Key('b'))).dx;
      final w = t.view.physicalSize.width / t.view.devicePixelRatio;
      // Mid-transition: B is partway in (not at 0, not fully off screen).
      expect(rtl ? x < 0 : x > 0, isTrue, reason: 'x=$x w=$w');
      expect(x.abs() < w, isTrue, reason: 'x=$x w=$w');
      await t.pumpAndSettle();
      expect(t.getTopLeft(find.byKey(const Key('b'))).dx, 0);
    });
  }
}
