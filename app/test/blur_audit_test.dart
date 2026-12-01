import 'support.dart';
import 'dart:ui' as ui;
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/app.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/shell/app_state.dart';

// Blur budget: real BackdropFilter only on header + bottom nav, sigma <= 12.
// Also fails on any BackdropFilter anywhere outside those (count cap = 2 per screen).
const maxBlur = 2;
const maxSigma = 12.0;

class BlurAudit {
  BlurAudit(this.count, this.maxSigma, this.owners);
  final int count;
  final double maxSigma;
  final List<String> owners;

  /// Walks the element tree counting BackdropFilter (also catches ImageFilter blur).
  static BlurAudit scan(Element root) {
    var n = 0;
    var maxS = 0.0;
    final owners = <String>[];
    void visit(Element e) {
      final w = e.widget;
      if (w is BackdropFilter) {
        n++;
        final s = _sigma(w.filter!);
        if (s > maxS) maxS = s;
        owners.add(_ancestorKey(e));
      }
      e.visitChildren(visit);
    }
    visit(root);
    return BlurAudit(n, maxS, owners);
  }

  // ImageFilter.toString() looks like "ImageFilter.blur(12.0, 12.0, clamp)".
  static double _sigma(ui.ImageFilter f) {
    final m = RegExp(r'blur\(([\d.]+),\s*([\d.]+)').firstMatch(f.toString());
    if (m == null) return double.nan;
    final a = double.parse(m.group(1)!), b = double.parse(m.group(2)!);
    return a > b ? a : b;
  }

  static String _ancestorKey(Element e) {
    var name = 'unknown';
    e.visitAncestorElements((a) {
      final t = a.widget.runtimeType.toString();
      if (!t.startsWith('_') && !const {'Builder', 'KeyedSubtree', 'Padding', 'Container'}.contains(t)) {
        name = t;
        if (t.startsWith('Reev')) return false;
      }
      return true;
    });
    return name;
  }
}


void main() {
  for (final loc in ['ar', 'en']) {
    for (final route in [Routes.home, Routes.settings, Routes.session('s1')]) {
      testWidgets('blur budget $route $loc', (t) async {
        await t.pumpWidget(ProviderScope(
          overrides: [localeProvider.overrideWith((_) => Locale(loc)), ...fakeTransportOverrides()],
          child: ReevApp(router: buildRouter(initialLocation: route)),
        ));
        await t.pump(const Duration(milliseconds: 600));
        final a = BlurAudit.scan(t.element(find.byType(ReevApp)));
        // ignore: avoid_print
        print('BLUR $route $loc count=${a.count} maxSigma=${a.maxSigma} owners=${a.owners}');
        expect(a.count, lessThanOrEqualTo(maxBlur));
        if (a.count > 0) expect(a.maxSigma, lessThanOrEqualTo(maxSigma));
      });
    }
  }
}
